//! What happens on the server besides the fights: places found, seals touched, the gear's
//! powers, maps and commands.

use panels::{Body, Card, Panel, Panels, Press, Tone};
use crate::config::Config;
use crate::fight::{Burst, By, Fight, Then, hostile, particles, sound, towards, up};
use crate::foes::{self, Element, FOES};
use crate::list::PLACES;
use crate::places::{self, GROUPS, Group};
use crate::rng::Rng;
use crate::mend::Mender;
use crate::works::Works;
use crate::{files, gear, works};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// Ticks between two beats of the plugin.
const BEAT: u32 = 2;
pub const ADMIN: &str = "landmarks.admin";

pub struct Landmarks {
    config: Config,
    fight: Fight,
    beat: u64,
    /// Who wears the whole relic set.
    clad: HashSet<i32>,
    /// Whether Flint tells of damage to players: only while somebody wears that set.
    hears_falls: bool,
    /// The place each player's pathfinder is set to.
    ways: HashMap<i32, usize>,
    panels: Panels,
    /// The pathfinder's page each player has open: a group, or none for the list of groups.
    shows: HashMap<i32, Option<Group>>,
    works: Works,
    mender: Mender,
    rng: Rng,
    /// Where lodestones stand in the land in play, as Flint tells (`on_followed_blocks`): any may be a seal.
    lodestones: HashSet<BlockPos>,
}

/// Blocks that do something of their own when they are used.
fn has_a_use(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    let id = id.strip_prefix("minecraft:").unwrap_or(id);
    ["chest", "barrel", "door", "gate", "button", "lever", "table", "furnace", "smoker", "anvil", "bed", "shulker_box", "hopper", "dispenser", "dropper", "crafter", "stand", "lectern", "grindstone", "loom", "stonecutter", "beacon", "anchor", "bell", "cauldron", "pot", "jukebox", "shelf", "sign"]
        .iter()
        .any(|w| id.ends_with(w))
}

/// Clicks and dug blocks matter with our own things in the hand, and with anything at all (`all`)
/// only while there is a lodestone somewhere that may be a seal.
fn hear_clicks(all: bool) -> Result<(), String> {
    server::hear_with("on_interact", if all { &[] } else { &["landmarks:*"] })?;
    server::hear_with("on_block_break", if all { &[] } else { &["landmarks:kings_pick"] })
}

impl Plugin for Landmarks {
    fn content() -> Content {
        let mut c = panels::content(Content::new(), "landmarks", &[], &panels::looks::FIELD);
        for i in gear::items() {
            c = c.item(i);
        }
        for r in gear::recipes() {
            c = c.recipe(r);
        }
        for f in FOES {
            c = c.mob(f.mob());
        }
        let world = match Config::load() {
            Ok(config) => config.world,
            Err(e) => {
                log(LogLevel::Warn, &format!("{e}; places are made as if it said nothing"));
                Config::default().world
            }
        };
        for l in gear::loot() {
            c = c.loot(l);
        }
        for (path, bytes) in files::FILES {
            c = c.world_file(path, *bytes);
        }
        let townsfolk = server::plugins().iter().any(|p| p.id == "townsfolk");
        for (path, text) in places::sets(&world, townsfolk) {
            c = c.world_file(&path, text);
        }
        c
    }

    fn enable() -> Result<Landmarks, String> {
        worlds::storage(&["mark/", "mended/", "blessed/", "asleep/"]);
        let config = Config::load()?;
        permission::declare(ADMIN, "Summon bosses and champions, place seals, locate landmarks, and reload config", 2)?;
        Command::new("landmarks")
            .description("Open your Landmarks journal or run admin commands")
            .usage("/landmarks [journal] | boss <name> | champion <name> | seal <boss> | locate <place> | clear | reload")
            .register()?;
        server::schedule(BEAT, BEAT);
        let mut rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        let own = Rng::new(rng.next());
        let plugin = Landmarks { fight: Fight::new(config.bosses.clone(), rng), config, beat: 0, clad: HashSet::new(), hears_falls: false, ways: HashMap::new(), panels: Panels::default(), shows: HashMap::new(), works: Works::new(), mender: Mender::default(), rng: own, lodestones: HashSet::new() };
        server::follow_blocks(&["minecraft:lodestone"], false)?;
        hear_clicks(false)?;
        // Falls matter only to those in the whole set (`look_at_players`).
        server::hear("on_damage", false)?;
        plugin.tell_maps();
        Ok(plugin)
    }

    fn disable(&mut self) {
        self.fight.stop();
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.panels.forget(player.id);
        self.fight.quit(player.id);
        self.clad.remove(&player.id);
        self.ways.remove(&player.id);
        self.mender.quit(player.id);
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if topic == "maps:ready" {
            self.tell_maps();
        }
        if topic == "create:glue_lost" && from == "create" && let Some(answer) = works::mend(&payload) {
            server::publish("create:mend", &answer);
        }
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        let any = !self.lodestones.is_empty();
        for b in blocks {
            match b.news {
                BlockNews::Here | BlockNews::Turned => self.lodestones.insert(b.pos),
                BlockNews::Gone | BlockNews::Away => self.lodestones.remove(&b.pos),
            };
        }
        if any == self.lodestones.is_empty()
            && let Err(e) = hear_clicks(!any)
        {
            log(LogLevel::Warn, &format!("the seals may not hear who touches them: {e}"));
        }
        Outcome::Allow
    }

    // ---------- places ----------

    fn on_advancement(&mut self, player: Player, advancement: String, _title: Option<String>) -> Outcome {
        if let Some(place) = advancement.strip_prefix("landmarks:found/").and_then(places::named) {
            self.found(&player, place);
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, player: Player, pos: BlockPos, block: String) -> Outcome {
        if player.game_mode != GameMode::Creative && self.fight.is_seal(pos, &block).is_some() {
            player.send_action_bar("§7The seal does not move.");
            return Outcome::Cancel;
        }
        if player.held_item.as_ref().is_some_and(|i| i.id == "landmarks:kings_pick") && !player.sneaking {
            dig_around(&player, pos, &block);
        }
        Outcome::Allow
    }

    fn on_chunk_load(&mut self, _chunk: ChunkPos, _new: bool) -> Outcome {
        self.works.fresh = true;
        Outcome::Allow
    }

    // ---------- fights ----------

    fn on_damage(&mut self, player: Player, _amount: f32, cause: String, _attacker: Option<i32>) -> DamageOutcome {
        if cause == "minecraft:fall" && self.clad.contains(&player.id) {
            particles("minecraft:cloud", &player.location, 12, 0.5, 0.05);
            return DamageOutcome::Cancel;
        }
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.fight.hurt(&entity, amount, &cause, attacker)
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        self.fight.fallen(&entity, killer);
        Outcome::Allow
    }

    // ---------- gear ----------

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let own = item.as_ref().is_some_and(|i| i.id.starts_with("landmarks:"));
        // A compass is for the stone itself, and who sneaks wants to build.
        let touches = hand == Hand::MainHand && !player.sneaking && item.as_ref().is_none_or(|i| i.id != "minecraft:compass");
        if !own && !touches {
            return Outcome::Allow;
        }
        let clicked = block.map(server::get_block);
        if let Some(pos) = block.filter(|_| touches && clicked.as_deref() == Some("minecraft:lodestone"))
            && self.fight.touch_seal(&player, pos)
        {
            return Outcome::Cancel;
        }
        let Some(item) = item else { return Outcome::Allow };
        let Some(name) = item.id.strip_prefix("landmarks:") else { return Outcome::Allow };
        if clicked.as_deref().is_some_and(has_a_use) || server::item_cooldown(player.id, &item.id) > 0 {
            return Outcome::Allow;
        }
        let Some(rest) = self.power(&player, name) else { return Outcome::Allow };
        let _ = server::set_item_cooldown(player.id, &item.id, rest);
        if !matches!(name, "pathfinder" | "feather_charm" | "delvers_lamp") {
            let _ = server::wear_item(player.id, hand, 2);
        }
        Outcome::Cancel
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    // ---------- the beat ----------

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        let now = server::current_tick();
        let round = self.beat % 50 == 25;
        let players = if round || self.fight.needs_players(self.beat, now) { server::online_players() } else { Vec::new() };
        self.fight.beat(self.beat, now, &players);
        if self.beat.is_multiple_of(20) {
            self.look_at_players(&players);
            // Now and then without new land too: an operator may have placed a building.
            self.works.fresh |= self.beat.is_multiple_of(200);
            self.works.look(&self.config.moving, &mut self.rng);
        }
        if round {
            self.mender.look(&players, now);
        }
        Outcome::Allow
    }

    // ---------- commands ----------

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let [] | ["journal"] = args[..] {
            match sender.player() {
                Some(p) => journal(p),
                None => server::reply("Only players keep a journal."),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou may only read your journal: /landmarks");
            return Outcome::Allow;
        }
        match args[..] {
            [what @ ("boss" | "champion" | "seal"), name] => {
                let Some(p) = sender.player() else {
                    server::reply("Only players can do that.");
                    return Outcome::Allow;
                };
                let bosses = what != "champion";
                let Some(foe) = foes::named(name).filter(|f| FOES[*f].is_boss() == bosses) else {
                    server::reply(&format!("§cThere are: {}", names(bosses).join(", ")));
                    return Outcome::Allow;
                };
                if what == "seal" {
                    let at = p.block_pos().next(p.facing()).next(p.facing());
                    let _ = server::set_block(at, FOES[foe].mark.unwrap_or("minecraft:stone"));
                    let _ = server::set_block(at.offset(0, 1, 0), "minecraft:lodestone");
                    server::reply(&format!("Placed {} seal at {} {} {}. Interact with it once as an operator to activate.", FOES[foe].name, at.x, at.y + 1, at.z));
                } else {
                    self.fight.wake(foe, p.block_pos(), &server::online_players());
                    server::reply(&format!("Summoned {}.", FOES[foe].name));
                }
            }
            ["locate", name] => {
                let Some(place) = places::named(name) else {
                    server::reply("§cUnknown landmark. Use tab-complete to list valid names.");
                    return Outcome::Allow;
                };
                let from = sender.player().map_or(Location::new(0.0, 64.0, 0.0), |p| p.location);
                match find(&from, place) {
                    Some((x, z)) => server::reply(&format!("{} is at {x:.0} ~ {z:.0} ({:.0} blocks away).", PLACES[place].name, (x - from.x).hypot(z - from.z))),
                    None => server::reply(&format!("No {} found nearby.", PLACES[place].name)),
                }
            }
            ["clear"] => {
                self.fight.search(&server::online_players());
                let n = self.fight.clear();
                server::reply(&if n == 1 { "Despawned 1 active boss.".to_string() } else { format!("Despawned {n} active bosses.") });
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.fight.rules = c.bosses.clone();
                    self.config = c;
                    server::reply("Reloaded config.toml. Worldgen settings apply after restart.");
                }
                Err(e) => server::reply(&format!("§cReload failed: {e}")),
            },
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (all, last): (Vec<&str>, &str) = match args[..] {
            [last] if admin => (vec!["journal", "boss", "champion", "seal", "locate", "clear", "reload"], last),
            [last] => (vec!["journal"], last),
            ["boss" | "seal", last] if admin => (names(true), last),
            ["champion", last] if admin => (names(false), last),
            ["locate", last] if admin => (PLACES.iter().map(|p| p.id).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).map(str::to_string).collect())
    }
}

// ---------- small things that need no state ----------

fn names(bosses: bool) -> Vec<&'static str> {
    FOES.iter().filter(|f| f.is_boss() == bosses).map(|f| f.id).collect()
}

fn in_group(g: Group) -> Vec<usize> {
    (0..PLACES.len()).filter(|i| PLACES[*i].group == g).collect()
}

/// Which places a player has found.
fn found_by(p: &Player) -> HashSet<String> {
    storage::get(&format!("found/{}", p.uuid)).unwrap_or_default().split(',').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// The nearest place of a kind.
fn find(from: &Location, place: usize) -> Option<(f64, f64)> {
    let ask = format!("execute in minecraft:overworld positioned {:.1} {:.1} {:.1} run locate structure landmarks:{}", from.x, from.y, from.z, PLACES[place].id);
    server::run_command(&ask).iter().find_map(|a| places::located(a))
}

/// The king's pick digs the eight blocks around the one that was dug, on the side that was
/// looked at.
fn dig_around(p: &Player, pos: BlockPos, block: &str) {
    let hardness = |b: &str| server::get_block_info(b).filter(|i| i.tool == Some(ToolKind::Pickaxe) && i.hardness >= 0.0).map(|i| i.hardness);
    let Some(own) = hardness(block) else { return };
    let face = p.target_block(8.0).filter(|b| b.pos == pos).map(|b| b.face);
    let level = face.map_or(p.location.pitch.abs() > 50.0, |f| matches!(f, Direction::Up | Direction::Down));
    let along_x = match face {
        Some(Direction::East | Direction::West) => false,
        Some(Direction::North | Direction::South) => true,
        _ => matches!(p.facing(), Direction::North | Direction::South),
    };
    let mut dug = 0u16;
    for a in -1..=1 {
        for b in -1..=1 {
            let at = match (level, along_x) {
                (true, _) => pos.offset(a, 0, b),
                (_, true) => pos.offset(a, b, 0),
                _ => pos.offset(0, b, a),
            };
            if at == pos {
                continue;
            }
            // Nothing much harder than what was dug, and nothing that holds things.
            let there = server::get_block(at);
            if !has_a_use(&there) && !there.starts_with("minecraft:lodestone") && !there.contains("spawner") && hardness(&there).is_some_and(|h| h <= own + 2.0) && claims::player(&p.uuid, at) && server::break_block(at, p.game_mode != GameMode::Creative) {
                dug += 1;
            }
        }
    }
    if dug > 0 {
        let _ = server::wear_item(p.id, Hand::MainHand, dug.div_ceil(2));
    }
}

fn journal(p: &Player) {
    let found = found_by(p);
    let n = PLACES.iter().filter(|q| found.contains(q.id)).count();
    // No colour codes: Java's book screen draws a hard shadow behind any text after one.
    let mut book = Book::new("Journal of Landmarks", "Landmarks").page(&format!(
        "Landmarks\n\nThings somebody built, and left.\n\nFound: {n} of {}\n\nIn nine of them something sleeps under a seal of lodestone. Touch the seal to wake it.",
        PLACES.len()
    ));
    for g in GROUPS {
        let all = in_group(g);
        for (k, some) in all.chunks(10).enumerate() {
            let mut page = if k == 0 { format!("{}\n{} of {}\n\n", g.title(), all.iter().filter(|i| found.contains(PLACES[**i].id)).count(), all.len()) } else { format!("{}\n\n\n", g.title()) };
            for i in some {
                page += &if found.contains(PLACES[*i].id) { format!("+ {}\n", PLACES[*i].name) } else { "- ???\n".to_string() };
            }
            book = book.page(page.trim_end());
        }
    }
    for f in FOES {
        let beaten = storage::get_as::<u32>(&format!("beaten/{}/{}", p.uuid, f.id)).unwrap_or(0);
        // Champions are a surprise until they are beaten; of the bosses there is talk.
        if f.is_boss() || beaten > 0 {
            book = book.page(&format!("{}\n\n{}\n\nBeaten: {beaten}", f.name, f.about));
        }
    }
    for q in PLACES.iter().filter(|q| found.contains(q.id)) {
        book = book.page(&format!("{}\n{}\n\n{}", q.name, q.size.title(), q.about));
    }
    if let Err(e) = p.show_book(&book) {
        server::reply(&format!("§cThe journal cannot be shown: {e}"));
    }
}


fn mark_said(key: &str, place: usize, l: &str) -> Option<String> {
    let mut w = l.split(' ').filter_map(|n| n.parse::<i32>().ok());
    let (x, y, z) = (w.next()?, w.next()?, w.next()?);
    let p = &PLACES[place];
    let (icon, colour) = match (p.boss.is_some(), p.group) {
        (true, _) => ("skull", "red"),
        (_, Group::Wayside) => ("dot", "yellow"),
        (_, Group::Land) => ("tower", "orange"),
        (_, Group::Sea) => ("flag", "blue"),
        (_, Group::Sky) => ("star", "cyan"),
        (_, Group::Under) => ("mine", "brown"),
    };
    let name = p.name.replace('"', "'");
    Some(format!("{{\"id\":\"{key}\",\"name\":\"{name}\",\"world\":\"overworld\",\"x\":{x},\"y\":{y},\"z\":{z},\"icon\":\"{icon}\",\"color\":\"{colour}\"}}"))
}

impl Landmarks {
    // ---------- places ----------

    fn found(&self, p: &Player, place: usize) {
        let q = &PLACES[place];
        let mut found = found_by(p);
        if !found.insert(q.id.to_string()) {
            return;
        }
        let mut all: Vec<&str> = found.iter().map(String::as_str).collect();
        all.sort_unstable();
        let _ = storage::set(&format!("found/{}", p.uuid), all.join(","));
        if self.config.players.titles {
            // Names are too wide for the big line of some screens.
            if !titles::show(p, &format!("§e{}", q.name), "§6Discovered") {
                p.send_title("§6Discovered", &format!("§e{}", q.name));
            }
            p.send_action_bar(&format!("§7{}", q.about));
            server::play_sound("minecraft:block.amethyst_block.chime", p.location, 1.0, 0.6, Some(p.id));
            if PLACES.iter().all(|q| found.contains(q.id)) {
                p.send_message("§6You have found every landmark there is.");
            }
        }
        if p.location.dimension == Dimension::Overworld {
            self.mark(place, p.location.block());
        }
    }

    /// Remember where a place is, and put it on the maps, once for each.
    fn mark(&self, place: usize, at: BlockPos) {
        let id = PLACES[place].id;
        let known = storage::keys(&format!("mark/{id}/"));
        let near = |k: &String| {
            let mut w = k.rsplit('/').next().unwrap_or("").split(' ').filter_map(|n| n.parse::<i32>().ok());
            matches!((w.next(), w.next()), (Some(x), Some(z)) if (x - at.x).abs() < 160 && (z - at.z).abs() < 160)
        };
        if known.iter().any(near) {
            return;
        }
        let key = format!("mark/{id}/{} {}", at.x, at.z);
        let spot = format!("{} {} {}", at.x, at.y, at.z);
        let _ = storage::set(&key, &spot);
        if self.config.players.maps && let Some(said) = mark_said(&key, place, &spot) {
            server::publish("maps:marker", &said);
        }
    }

    fn tell_maps(&self) {
        if !self.config.players.maps {
            return;
        }
        for key in storage::keys("mark/") {
            let place = key.split('/').nth(1).and_then(places::named);
            if let Some(said) = place.and_then(|p| mark_said(&key, p, &storage::get(&key)?)) {
                server::publish("maps:marker", &said);
            }
        }
    }

    // ---------- the gear's powers ----------

    /// Use a weapon or tool that has a power. Gives the ticks it rests, or none when this
    /// item has no power of its own.
    fn power(&mut self, p: &Player, name: &str) -> Option<u32> {
        let now = server::current_tick();
        let here = p.location;
        let yaw = (here.yaw as f64).to_radians();
        let ahead = (-yaw.sin(), yaw.cos());
        let by = By::Player(p.id);
        let burst = |due, at, to, damage, element, then| Burst { due, at, from: 0.0, to, damage, element, then, by };
        Some(match name {
            "stonefist" => {
                self.fight.bursts.push(burst(now, here, 5.5, 9.0, Element::Stone, Then::Nothing));
                for e in server::entities_near(here, 5.5).iter().filter(|e| hostile(e) && !self.fight.is_live(e.id)) {
                    server::add_velocity(e.id, Vec3::new(0.0, 0.75, 0.0));
                }
                particles("minecraft:explosion", &here, 5, 2.0, 0.0);
                160
            }
            "hollow_edge" => {
                let eyes = p.eyes();
                let d = eyes.direction();
                // As far as a wall, or right up to whom it meets.
                let reach = server::raycast(eyes, d, 12.0, RayStops::BLOCKS | RayStops::ENTITIES, Some(p.id)).map_or(12.0, |h| h.distance - 0.8);
                // The farthest place on the way there that somebody can stand or hang in.
                let to = (2..=(reach.max(0.0) * 2.0) as u32).rev().map(|k| k as f64 / 2.0).find_map(|k| {
                    let l = eyes.offset(d.x * k, d.y * k - 1.2, d.z * k);
                    let clear = |l: &Location| server::get_block_info(&server::get_block(l.block())).is_some_and(|i| !i.solid);
                    (clear(&l) && clear(&up(&l, 1.0))).then_some(Location { yaw: here.yaw, pitch: here.pitch, ..l })
                });
                let Some(to) = to else {
                    p.send_action_bar("§7There is no way through.");
                    return Some(5);
                };
                particles("minecraft:reverse_portal", &up(&here, 1.0), 40, 0.4, 0.1);
                p.teleport(to);
                particles("minecraft:reverse_portal", &up(&to, 1.0), 40, 0.4, 0.1);
                sound("minecraft:entity.enderman.teleport", to, 0.8, 1.3);
                self.fight.bursts.push(burst(now + 2, to, 2.8, 6.0, Element::Void, Then::Nothing));
                70
            }
            "sunlance" => {
                self.beam(p);
                100
            }
            "frostfang" => {
                self.fight.row(here, ahead, 0.0, 7, now, 1.8, 7.0, Element::Frost, by);
                sound("minecraft:block.glass.break", here, 1.0, 1.2);
                110
            }
            "thornwhip" => {
                self.fight.bursts.push(burst(now, here, 6.0, 5.0, Element::Root, Then::Hold));
                140
            }
            "stormcaller" => {
                let eyes = p.eyes();
                let far = RayStops::BLOCKS | RayStops::ENTITIES;
                let Some(hit) = server::raycast(eyes, eyes.direction(), 40.0, far, Some(p.id)) else {
                    p.send_action_bar("§7Nothing there to strike.");
                    return Some(5);
                };
                let at = match &hit.target {
                    RayTarget::Entity(e) => e.location,
                    RayTarget::Block(_) => Location { dimension: here.dimension, ..Location::new(hit.x, hit.y, hit.z) },
                };
                self.fight.bursts.push(burst(now, at, 3.0, 11.0, Element::Storm, Then::Flash));
                140
            }
            "tidecaller" => {
                self.fight.bursts.push(burst(now, here, 7.0, 6.0, Element::Tide, Then::Throw));
                for k in 0..24 {
                    let a = k as f64 * TAU / 24.0;
                    particles("minecraft:falling_water", &here.offset(a.cos() * 4.0, 1.0, a.sin() * 4.0), 4, 0.6, 0.1);
                }
                130
            }
            "gladius" => {
                server::add_velocity(p.id, Vec3::new(ahead.0 * 1.5, 0.25, ahead.1 * 1.5));
                self.fight.row(here, ahead, 0.0, 4, now, 1.8, 9.0, Element::Steel, by);
                90
            }
            "feather_charm" => {
                server::add_velocity(p.id, Vec3::new(ahead.0 * 0.3, 1.25, ahead.1 * 0.3));
                p.add_effect("minecraft:slow_falling", 8, 0);
                particles("minecraft:gust", &up(&here, 0.3), 3, 0.5, 0.1);
                sound("minecraft:entity.breeze.jump", here, 0.8, 1.2);
                160
            }
            "delvers_lamp" => {
                p.add_effect("minecraft:night_vision", 90, 0);
                for e in server::entities_near(here, 32.0).iter().filter(|e| hostile(e)) {
                    server::add_effect(e.id, &Effect::new("minecraft:glowing", 15, 0));
                }
                particles("minecraft:glow", &up(&here, 1.2), 40, 1.5, 0.1);
                sound("minecraft:block.beacon.activate", here, 0.6, 1.6);
                400
            }
            "pathfinder" => {
                match self.ways.get(&p.id).copied().filter(|_| !p.sneaking) {
                    Some(place) => {
                        point(p, place);
                        return Some(60);
                    }
                    None => self.show_groups(p),
                }
                5
            }
            _ => return None,
        })
    }

    /// The sunlance: through every monster on the line, up to the first wall.
    fn beam(&mut self, p: &Player) {
        let eyes = p.eyes();
        let d = eyes.direction();
        let reach = server::raycast(eyes, d, 26.0, RayStops::BLOCKS, Some(p.id)).map_or(26.0, |h| h.distance);
        let mut k = 1.0;
        while k < reach {
            particles("minecraft:flame", &eyes.offset(d.x * k, d.y * k - 0.2, d.z * k), 2, 0.05, 0.01);
            particles("minecraft:end_rod", &eyes.offset(d.x * k, d.y * k - 0.2, d.z * k), 1, 0.02, 0.0);
            k += 0.7;
        }
        for e in server::entities_near(eyes.offset(d.x * reach / 2.0, d.y * reach / 2.0, d.z * reach / 2.0), reach / 2.0 + 2.0).iter().filter(|e| hostile(e)) {
            let (x, y, z) = (e.location.x - eyes.x, e.location.y + 0.9 - eyes.y, e.location.z - eyes.z);
            let along = x * d.x + y * d.y + z * d.z;
            let off = (x * x + y * y + z * z - along * along).max(0.0).sqrt();
            if along > 0.0 && along < reach + 1.0 && off < 1.4 {
                server::damage(e.id, 12.0, Some(p.id));
                server::set_on_fire(e.id, 100);
            }
        }
        sound("minecraft:entity.blaze.shoot", p.location, 0.8, 1.4);
    }

    fn show_groups(&mut self, p: &Player) {
        let found = found_by(p);
        let rows = GROUPS.iter().map(|g| {
            let all = in_group(*g);
            let n = all.iter().filter(|i| found.contains(PLACES[**i].id)).count();
            Card::new("flint_panels:compass", g.title()).item(g.icon()).value(&format!("Discovered {n}/{}", all.len())).tone(if n == all.len() { Tone::Green } else { Tone::Grey })
        });
        let mut panel = Panel::new("Pathfinder", Body::Rows(rows.collect()));
        panel.note = "Choose a landmark category".into();
        self.open(p, panel, None);
    }

    fn show_places(&mut self, p: &Player, g: Group) {
        let found = found_by(p);
        let rows = in_group(g).into_iter().map(|i| {
            let q = &PLACES[i];
            let been = found.contains(q.id);
            let card = Card::new("flint_panels:compass", q.name).item(q.icon).value(if been { "Discovered" } else { "Undiscovered" });
            card.tone(if been { Tone::Green } else { Tone::Grey }).about(&format!("§6{}", q.size.title())).about(&format!("§7{}", q.about))
        });
        let mut panel = Panel::new(g.title(), Body::Rows(rows.collect()));
        panel.note = "Select a landmark to track".into();
        panel.foot = vec![Some(Card::new("flint_panels:left", "Back"))];
        self.open(p, panel, Some(g));
    }

    fn open(&mut self, p: &Player, panel: Panel, shows: Option<Group>) {
        match self.panels.show(p, panel) {
            Ok(()) => drop(self.shows.insert(p.id, shows)),
            Err(e) => log(LogLevel::Warn, &format!("the pathfinder cannot open: {e}")),
        }
    }

    fn pressed(&mut self, p: &Player, press: Press) {
        let Some(shown) = self.shows.remove(&p.id) else { return };
        match (shown, press) {
            (None, Press::Card(n)) if n < GROUPS.len() => self.show_places(p, GROUPS[n]),
            (Some(g), Press::Card(n)) => {
                let Some(place) = in_group(g).get(n).copied() else { return };
                self.ways.insert(p.id, place);
                p.send_action_bar(&format!("§6Tracking: §e{}", PLACES[place].name));
                server::play_sound("minecraft:item.lodestone_compass.lock", p.location, 0.8, 1.2, Some(p.id));
            }
            (Some(_), Press::Foot(_)) => self.show_groups(p),
            _ => {}
        }
    }

    // ---------- players ----------

    fn look_at_players(&mut self, players: &[Player]) {
        for p in players {
            let worn = server::inventory(p.id);
            if gear::full_set(worn.get(36..40).unwrap_or(&[])) {
                self.clad.insert(p.id);
                p.add_effect("minecraft:resistance", 5, 0);
            } else {
                self.clad.remove(&p.id);
            }
            if p.held_item.as_ref().is_some_and(|i| i.id == "landmarks:tidecaller") {
                p.add_effect("minecraft:water_breathing", 5, 0);
            }
        }
        let worn = !self.clad.is_empty();
        if worn != self.hears_falls {
            match server::hear("on_damage", worn) {
                Ok(()) => self.hears_falls = worn,
                Err(e) => log(LogLevel::Warn, &format!("the relic set may not soften falls: {e}")),
            }
        }
    }
}

/// Tell which way a place lies.
fn point(p: &Player, place: usize) {
    let l = &p.location;
    let title = PLACES[place].name;
    if l.dimension != Dimension::Overworld {
        return p.send_action_bar("§7Pathfinder only works in the Overworld.");
    }
    let Some((x, z)) = find(l, place) else {
        return p.send_action_bar(&format!("§7No {title} found nearby."));
    };
    let away = (x - l.x).hypot(z - l.z);
    if away < 32.0 {
        let where_to = match PLACES[place].group {
            Group::Sky => "above you",
            Group::Under => "below you",
            _ => "right here",
        };
        p.send_action_bar(&format!("§6{title}§7: {where_to}."));
    } else {
        p.send_action_bar(&format!("§6{title}§7: §e{away:.0}§7 blocks §e{}§7 (sneak-use to switch).", places::bearing(x - l.x, z - l.z)));
    }
    let (dx, dz) = towards(l, &Location { x, z, ..*l });
    for k in 1..=8 {
        let at = p.eyes().offset(dx * k as f64 * 0.6, -0.2, dz * k as f64 * 0.6);
        let _ = server::spawn_particle("minecraft:end_rod", at, 1, Vec3::new(0.0, 0.0, 0.0), 0.0, Some(p.id));
    }
    server::play_sound("minecraft:item.lodestone_compass.lock", *l, 0.8, 1.0, Some(p.id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chests_open_and_stones_do_not() {
        assert!(has_a_use("minecraft:chest[facing=north]") && has_a_use("minecraft:oak_door[half=lower]"));
        assert!(!has_a_use("minecraft:stone") && !has_a_use("minecraft:polished_blackstone"));
    }

    #[test]
    fn marks_are_what_the_maps_want() {
        let said = mark_said("mark/hunters_camp/1 2", places::named("hunters_camp").unwrap(), "1 70 2").unwrap();
        let v: toml::Value = toml::from_str(&format!("a = {}", said.replace("\":", "\"="))).unwrap();
        assert_eq!(v["a"]["name"].as_str(), Some("Hunter's Camp"));
        assert_eq!(v["a"]["y"].as_integer(), Some(70));
        assert!(mark_said("x", 0, "1 2").is_none());
    }

    #[test]
    fn menus_have_room() {
        assert!(GROUPS.iter().all(|g| in_group(*g).len() <= 54));
    }
}
