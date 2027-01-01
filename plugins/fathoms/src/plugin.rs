//! What happens on the server: places found, bells rung, the gear in players' hands, trade, maps
//! and commands. What each of those does is in the other files.

use panels::{Body, Card, Panel, Panels, Press, Tone};
use crate::config::{self, Config};
use crate::creatures::{self, CREATURES};
use crate::dive::Dive;
use crate::fight::Fight;
use crate::foes::{self, FOES};
use crate::life::Life;
use crate::list::PLACES;
use crate::places;
use crate::rng::Rng;
use crate::world::*;
use crate::{files, gear, waters};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use std::collections::HashMap;

/// Ticks between two beats of the plugin.
const BEAT: u32 = 2;
pub const ADMIN: &str = "fathoms.admin";
/// Who sells at the Sea Market.
const TRADER: &str = "fathoms:pearlmonger";
const BELL: &str = "minecraft:bell";
const AIR_BELL: &str = "fathoms:air_bell";
const OYSTERS: &str = "fathoms:oyster_bed";
/// The advancements for swimming below these heights.
const DEPTHS: [(f64, &str); 3] = [(45.0, "deep/twilight"), (20.0, "deep/midnight"), (0.0, "deep/abyss")];

pub struct Fathoms {
    config: Config,
    fight: Fight,
    life: Life,
    dive: Dive,
    beat: u64,
    /// Somebody came or changed clothes since the last beat.
    news: bool,
    /// The sonar's screens.
    panels: Panels,
    /// The deepest of `DEPTHS` each player was told of.
    deepest: HashMap<i32, usize>,
    /// Whether the server tells of blocks being placed: only from a click with an air bell to the next beat.
    hears_places: bool,
}

fn trader() -> CustomMob {
    CustomMob::new("pearlmonger", "Pearlmonger", "minecraft:villager").person(include_bytes!("../assets/pearlmonger.png")).health(40.0).speed(0.3)
}

/// What the Pearlmonger takes and gives.
fn offers() -> Vec<TradeOffer> {
    let pearls = |n| gear::stack("pearl", n);
    let of = |wants: ItemStack, gives: ItemStack| TradeOffer { wants, also: None, gives, uses: 0, max_uses: None, experience: false, villager_experience: 0, price_multiplier: 0.0 };
    vec![
        of(pearls(1), ItemStack::new("minecraft:emerald", 2)),
        of(gear::stack("black_pearl", 1), ItemStack::new("minecraft:diamond", 3)),
        of(gear::stack("ambergris", 1), ItemStack::new("minecraft:emerald", 24)),
        of(gear::stack("shark_tooth", 4), pearls(1)),
        of(pearls(3), gear::stack("bottle_note", 1)),
        of(pearls(2), gear::stack("harpoon", 8)),
        of(pearls(4), gear::stack("diving_helmet", 1)),
        of(pearls(3), gear::stack("diving_flippers", 1)),
        of(pearls(6), gear::stack("sonar", 1)),
        of(pearls(8), gear::stack("sea_scooter", 1)),
        of(pearls(5), gear::stack("air_bell", 2)),
        of(pearls(10), ItemStack::new("minecraft:heart_of_the_sea", 1)),
        of(gear::stack("black_pearl", 2), gear::stack("abyssal_ingot", 4)),
    ]
}

/// What others click on, dig and build costs nothing: only our own things matter, bells, and the
/// blocks that a boss's bell hangs over.
fn hear_little() -> Result<(), String> {
    server::hear_with("on_interact", &["fathoms:*"])?;
    server::hear_on("on_interact", &[BELL])?;
    server::hear_on("on_block_break", &dug_that_matters())?;
    server::hear("on_block_place", false)
}

fn dug_that_matters() -> Vec<&'static str> {
    [BELL, AIR_BELL, OYSTERS].into_iter().chain(FOES.iter().filter_map(|f| f.mark)).collect()
}

impl Plugin for Fathoms {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Fathoms").can_use("wildlands", "*").can_use("landmarks", "*")
    }

    fn content() -> Content {
        let mut c = panels::content(Content::new(), crate::ID, &[], &panels::looks::SEA);
        for i in gear::items() {
            c = c.item(i);
        }
        for b in gear::blocks() {
            c = c.block(b);
        }
        for r in gear::recipes() {
            c = c.recipe(r);
        }
        for l in gear::land() {
            c = c.land(l);
        }
        for l in gear::loot() {
            c = c.loot(l);
        }
        for m in CREATURES.iter().map(|m| m.mob()).chain(FOES.iter().map(|f| f.mob())).chain([foes::arm(), trader()]) {
            c = c.mob(m);
        }
        let world = match Config::load() {
            Ok(config) => config.world,
            Err(e) => {
                log(LogLevel::Warn, &format!("{e}; the sea is made as if it said nothing"));
                config::World::default()
            }
        };
        for (path, bytes) in files::FILES {
            c = c.world_file(path, *bytes);
        }
        let all = server::plugins();
        let there = |id: &str| all.iter().any(|p| p.id == id);
        let landmarks = places::Landmarks::of(all.iter().find(|p| p.id == "landmarks").map(|p| p.version.as_str()));
        for (path, text) in places::sets(&world, landmarks, there("townsfolk")) {
            c = c.world_file(&path, text);
        }
        let wildlands = there("wildlands");
        for (path, text) in waters::ground(wildlands) {
            c = if path.starts_with("minecraft/") { c.merge_world_file(&path, text) } else { c.world_file(&path, text) };
        }
        // Where Wildlands is, it lays our biomes itself.
        if !wildlands && world.biomes {
            c = c.merge_world_file("minecraft/dimension/overworld.json", waters::dimension());
        }
        c
    }

    fn enable() -> Result<Fathoms, String> {
        worlds::storage(&["bell/", "mark/", "blessed/", "asleep/"]);
        let config = Config::load()?;
        permission::declare(ADMIN, "Wake bosses, bring sea creatures, look for places, change the plugin's settings", 2)?;
        Command::new("fathoms")
            .description("Your logbook of the sea; for operators also its bosses and creatures")
            .usage("/fathoms [logbook] | boss <name> | champion <name> | creature <name> | locate <place> | clear | reload")
            .register()?;
        server::schedule(BEAT, BEAT);
        let mut rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        let mut other = || Rng::new(rng.next());
        let plugin = Fathoms {
            fight: Fight::new(config.bosses.clone(), other()),
            life: Life::new(config.life.clone(), other()),
            dive: Dive::new(config.players.clone(), other()),
            config,
            beat: 0,
            news: true,
            panels: Panels::default(),
            deepest: HashMap::new(),
            hears_places: false,
        };
        hear_little()?;
        plugin.tell_maps();
        server::publish(peril::ASK, "");
        Ok(plugin)
    }

    fn disable(&mut self) {
        self.fight.stop();
    }

    fn on_join(&mut self, _player: Player) -> Outcome {
        self.news = true;
        Outcome::Allow
    }

    fn on_wear(&mut self, player: Player, _slot: EquipmentSlot, _item: Option<ItemStack>, _was: Option<ItemStack>) -> Outcome {
        self.dive.dressed(player.id);
        self.news = true;
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        // What they lost when they died, `on_wear` does not tell.
        self.dive.dressed(player.id);
        self.news = true;
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.panels.forget(player.id);
        self.fight.quit(player.id);
        self.dive.quit(player.id);
        self.deepest.remove(&player.id);
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic == peril::TOPIC {
            self.life.peril.hear(&payload);
        }
        if topic == "maps:ready" {
            self.tell_maps();
        }
        Outcome::Allow
    }

    // ---------- the beat ----------

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        self.listen_for_places(false);
        let now = server::current_tick();
        // Everybody, when there is something to look at or gear to look up (after `dressed`); most
        // beats only move those who swim with it.
        let all = self.beat.is_multiple_of(5) | std::mem::take(&mut self.news) || self.fight.is_due(now);
        let players = if all { server::online_players() } else { self.dive.moving() };
        self.fight.beat(self.beat, now, &players);
        self.dive.swim(now, &players);
        if self.beat.is_multiple_of(5) {
            let under: Vec<bool> = players.iter().map(under_water).collect();
            self.life.beat(now, &players, &under);
            self.dive.breathe(now, &players, &under);
            if self.beat.is_multiple_of(20) {
                for (p, _) in players.iter().zip(&under).filter(|(_, under)| **under) {
                    self.sound_out(p);
                }
            }
        }
        Outcome::Allow
    }

    // ---------- places ----------

    fn on_advancement(&mut self, player: Player, advancement: String, _title: Option<String>) -> Outcome {
        if let Some(place) = advancement.strip_prefix("fathoms:found/").and_then(places::named) {
            self.found(&player, place);
        }
        Outcome::Allow
    }

    fn on_place_found(&mut self, request: u32, found: Option<FoundPlace>) -> Outcome {
        if let Some((place, at)) = self.dive.answered(request, found) {
            self.mark(place, at.offset(8, 0, 8));
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, player: Player, pos: BlockPos, block: String) -> Outcome {
        let creative = player.game_mode == GameMode::Creative;
        if !creative {
            // The bell, and the block it hangs over.
            let above = pos.offset(0, 1, 0);
            let hangs = || foes::called_by(&block).and_then(|_| self.fight.is_bell(above, &server::get_block(above)));
            if self.fight.is_bell(pos, &block).or_else(hangs).is_some() {
                player.send_action_bar("§7It does not move.");
                return Outcome::Cancel;
            }
        }
        match block.as_str() {
            AIR_BELL => self.dive.bell_gone(pos),
            OYSTERS if !creative => self.dive.oysters(&player, pos),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_block_place(&mut self, _player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        if block == AIR_BELL {
            self.dive.bell_placed(pos);
        }
        Outcome::Allow
    }

    // ---------- fights and animals ----------

    fn on_damage(&mut self, player: Player, _amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        if self.dive.shrugs_off(&player, attacker) { DamageOutcome::Cancel } else { DamageOutcome::Allow }
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        if entity.kind == TRADER {
            return if cause == "minecraft:generic_kill" { DamageOutcome::Allow } else { DamageOutcome::Cancel };
        }
        let now = server::current_tick();
        let player = attacker.and_then(server::get_player);
        if let Some(p) = &player {
            self.dive.struck(p, &entity, &cause, now);
            self.life.hurt(&entity, now);
        }
        self.fight.hurt(&entity, amount, &cause, attacker)
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        self.fight.fallen(&entity, killer);
        if let (Some(c), Some(p)) = (creatures::of(&entity.kind), killer.and_then(server::get_player)) {
            did(&p.uuid, &format!("kill/{}", c.id));
        }
        Outcome::Allow
    }

    fn on_tame(&mut self, player: Player, entity: Entity) -> Outcome {
        if let Some(c) = creatures::of(&entity.kind) {
            self.life.keep(entity.id);
            did(&player.uuid, &format!("tame/{}", c.id));
        }
        Outcome::Allow
    }

    fn on_target(&mut self, mob: Entity, target: Entity) -> Outcome {
        // The crew of a place does not fight the golems it is made like, nor each other.
        let ours = |e: &Entity| foes::of(&e.kind).is_some() || e.kind == foes::ARM || creatures::of(&e.kind).is_some_and(|c| c.is_monster());
        if ours(&mob) && ours(&target) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_effect(&mut self, _player: Player, effect: Effect, source: Option<i32>) -> Outcome {
        // Ours are made like dolphins, but do not lend their speed.
        let ours = || source.and_then(server::get_entity).is_some_and(|e| e.kind.starts_with("fathoms:"));
        if effect.id == "minecraft:dolphins_grace" && ours() { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_projectile_hit(&mut self, projectile: Entity, _shooter: Option<i32>, hit: ProjectileHit) -> Outcome {
        self.dive.landed(&projectile, &hit, &mut self.fight, server::current_tick());
        Outcome::Allow
    }

    // ---------- things in the hand ----------

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if let Some(pos) = block
            && hand == Hand::MainHand
            && !player.sneaking
            && server::get_block(pos).starts_with(BELL)
            && self.fight.ring(&player, pos)
        {
            return Outcome::Cancel;
        }
        let Some(item) = item else { return Outcome::Allow };
        let Some(name) = item.id.strip_prefix("fathoms:") else { return Outcome::Allow };
        // A block is placed by a click with it, right after this.
        if name == "air_bell" {
            self.listen_for_places(true);
        }
        if name == "sea_scooter" {
            self.dive.starts_scooter(player.id);
        }
        if block.map(server::get_block).as_deref().is_some_and(panels::answers_clicks) {
            return Outcome::Allow;
        }
        if server::item_cooldown(player.id, &item.id) > 0 {
            return if matches!(name, "sonar" | "bottle_note" | "depth_charge") { Outcome::Cancel } else { Outcome::Allow };
        }
        if name == "sonar" && player.sneaking {
            self.choose(&player);
            let _ = server::set_item_cooldown(player.id, &item.id, 5);
            return Outcome::Cancel;
        }
        let now = server::current_tick();
        let Some(rest) = self.dive.power(&player, name, &mut self.fight, now) else { return Outcome::Allow };
        let _ = server::set_item_cooldown(player.id, &item.id, rest);
        if matches!(name, "harpoon_gun" | "volt_spear" | "maw_lash" | "moon_sceptre") {
            let _ = server::wear_item(player.id, hand, if name == "harpoon_gun" { 1 } else { 2 });
        }
        Outcome::Cancel
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        if entity.kind == TRADER {
            if hand == Hand::MainHand
                && let Err(e) = player.open_trades("Sea Market", &offers())
            {
                log(LogLevel::Warn, &format!("the Pearlmonger has nothing to show: {e}"));
            }
            return Outcome::Cancel;
        }
        let held = player.held_item.as_ref().map_or("", |i| i.id.as_str());
        if hand == Hand::MainHand && self.life.feed(&player, &entity, held) {
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    // ---------- commands ----------

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let [] | ["logbook"] = args[..] {
            match sender.player() {
                Some(p) => logbook(p),
                None => server::reply("Only players keep a logbook."),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou may only read your logbook: /fathoms");
            return Outcome::Allow;
        }
        match args[..] {
            [what @ ("boss" | "champion" | "creature"), name] => {
                let Some(p) = sender.player() else {
                    server::reply("Only players can do that.");
                    return Outcome::Allow;
                };
                if !names(what).contains(&name) {
                    server::reply(&format!("§cThere are: {}", names(what).join(", ")));
                } else if what == "creature" {
                    let to = p.eyes().direction();
                    let at = p.eyes().offset(to.x * 5.0, to.y * 5.0, to.z * 5.0);
                    match server::spawn_entity(&format!("fathoms:{name}"), at, None) {
                        Ok(_) => server::reply(&format!("{} is here.", creatures::named(name).map_or(name, |c| c.name))),
                        Err(e) => server::reply(&format!("§cIt could not come: {e}")),
                    }
                } else if let Some(foe) = foes::named(name) {
                    self.fight.wake(foe, p.block_pos(), &server::online_players());
                    server::reply(&format!("{} is here.", FOES[foe].name));
                }
            }
            ["locate", name] => {
                let Some(place) = places::named(name) else {
                    server::reply("§cThere is no such place. Tab lists them.");
                    return Outcome::Allow;
                };
                let from = sender.player().map_or(Location::new(0.0, 60.0, 0.0), |p| p.location);
                let ask = format!("execute in minecraft:overworld positioned {:.1} {:.1} {:.1} run locate structure fathoms:{}", from.x, from.y, from.z, PLACES[place].id);
                for line in server::run_command(&ask) {
                    server::reply(&line);
                }
            }
            ["clear"] => {
                self.fight.search(&server::online_players());
                let n = self.fight.clear();
                server::reply(&if n == 1 { "Sent 1 boss back to sleep.".to_string() } else { format!("Sent {n} bosses back to sleep.") });
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.fight.rules = c.bosses.clone();
                    self.life.rules = c.life.clone();
                    self.dive.rules = c.players.clone();
                    self.config = c;
                    server::reply("Read config.toml again. [world] counts from the next start.");
                }
                Err(e) => server::reply(&format!("§cNothing changed: {e}")),
            },
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (all, last): (Vec<&str>, &str) = match args[..] {
            [last] if admin => (vec!["logbook", "boss", "champion", "creature", "locate", "clear", "reload"], last),
            [last] => (vec!["logbook"], last),
            [what @ ("boss" | "champion" | "creature"), last] if admin => (names(what), last),
            ["locate", last] if admin => (PLACES.iter().map(|p| p.id).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).map(str::to_string).collect())
    }
}

fn names(what: &str) -> Vec<&'static str> {
    match what {
        "creature" => CREATURES.iter().map(|c| c.id).collect(),
        _ => FOES.iter().filter(|f| f.is_boss() == (what == "boss")).map(|f| f.id).collect(),
    }
}

fn logbook(p: &Player) {
    let found = places::found_by(&p.uuid);
    let n = PLACES.iter().filter(|q| found.contains(q.id)).count();
    // No colour codes: Java's book screen draws a hard shadow behind any text after one.
    let mut book = Book::new("Logbook", "Fathoms").page(&format!(
        "Fathoms\n\nMost of the world is under water. Few have looked.\n\nPlaces found: {n} of {}\n\nIn two of them hangs a bell. Whoever rings it should have air to spare.",
        PLACES.len()
    ));
    let mut page = String::from("Places\n\n");
    for q in PLACES {
        page += &if found.contains(q.id) { format!("+ {}\n", q.name) } else { "- ???\n".to_string() };
    }
    book = book.page(page.trim_end());
    for f in FOES {
        let beaten = storage::get_as::<u32>(&format!("beaten/{}/{}", p.uuid, f.id)).unwrap_or(0);
        // The champion is a surprise until it is beaten; of the bosses there is talk.
        if f.is_boss() || beaten > 0 {
            book = book.page(&format!("{}\n\n{}\n\nBeaten: {beaten}", f.name, f.about));
        }
    }
    for q in PLACES.iter().filter(|q| found.contains(q.id)) {
        book = book.page(&format!("{}\n{}\n\n{}", q.name, q.size.title(), q.about));
    }
    if let Err(e) = p.show_book(&book) {
        server::reply(&format!("§cThe logbook cannot be shown: {e}"));
    }
}

fn mark_said(key: &str, place: usize, l: &str) -> Option<String> {
    let mut w = l.split(' ').filter_map(|n| n.parse::<i32>().ok());
    let (x, y, z) = (w.next()?, w.next()?, w.next()?);
    let p = &PLACES[place];
    let (icon, colour) = if p.boss.is_some() { ("skull", "red") } else { ("flag", "blue") };
    let name = p.name.replace('"', "'");
    Some(format!("{{\"id\":\"{key}\",\"name\":\"{name}\",\"world\":\"overworld\",\"x\":{x},\"y\":{y},\"z\":{z},\"icon\":\"{icon}\",\"color\":\"{colour}\"}}"))
}

impl Fathoms {
    /// Hear of placed blocks, or no longer.
    fn listen_for_places(&mut self, on: bool) {
        if self.hears_places != on && server::hear("on_block_place", on).is_ok() {
            self.hears_places = on;
        }
    }

    /// Tell somebody under water how deep they are, the first time.
    fn sound_out(&mut self, p: &Player) {
        if p.location.dimension != Dimension::Overworld || !fights(p) {
            return;
        }
        let was = self.deepest.get(&p.id).copied().unwrap_or(0);
        let now = DEPTHS.iter().filter(|d| p.location.y < d.0).count();
        if now <= was {
            return;
        }
        self.deepest.insert(p.id, now);
        for (_, id) in &DEPTHS[was..now] {
            let key = format!("dived/{}/{id}", p.uuid);
            if storage::get(&key).is_none() {
                let _ = storage::set(&key, "1");
                let _ = p.grant_advancement(&format!("fathoms:{id}"));
                did(&p.uuid, id);
            }
        }
    }

    fn found(&self, p: &Player, place: usize) {
        let q = &PLACES[place];
        let mut found = places::found_by(&p.uuid);
        if !found.insert(q.id.to_string()) {
            return;
        }
        let mut all: Vec<&str> = found.iter().map(String::as_str).collect();
        all.sort_unstable();
        let _ = storage::set(&format!("found/{}", p.uuid), all.join(","));
        did(&p.uuid, &format!("found/{}", q.id));
        if self.config.players.titles {
            // Names are too wide for the big line of some screens.
            if !titles::show(p, &format!("§b{}", q.name), "§3Discovered") {
                p.send_title("§3Discovered", &format!("§b{}", q.name));
            }
            p.send_action_bar(&format!("§7{}", q.about));
            server::play_sound("minecraft:block.conduit.activate", p.location, 1.0, 0.8, Some(p.id));
            if PLACES.iter().all(|q| found.contains(q.id)) {
                p.send_message("§bYou have found every kind of place the sea has.");
            }
        }
        if p.location.dimension == Dimension::Overworld {
            self.mark(place, p.location.block());
        }
    }

    /// Remember where a place is, and put it on the maps, once for each.
    fn mark(&self, place: usize, at: BlockPos) {
        let id = PLACES[place].id;
        let near = |k: &String| {
            let mut w = k.rsplit('/').next().unwrap_or("").split(' ').filter_map(|n| n.parse::<i32>().ok());
            matches!((w.next(), w.next()), (Some(x), Some(z)) if (x - at.x).abs() < 100 && (z - at.z).abs() < 100)
        };
        if storage::keys(&format!("mark/{id}/")).iter().any(near) {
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

    /// The sonar's list of places.
    fn choose(&mut self, p: &Player) {
        let found = places::found_by(&p.uuid);
        let nearest = Card::new("flint_panels:find", "Nearest Landmark").item("minecraft:nautilus_shell").value("Track closest site").tone(Tone::Gold);
        let places = PLACES.iter().map(|q| {
            let been = found.contains(q.id);
            let card = Card::new("flint_panels:compass", q.name).item(q.icon).value(if been { "Discovered" } else { "Undiscovered" });
            card.tone(if been { Tone::Green } else { Tone::Grey }).about(&format!("§6{}", q.size.title())).about(&format!("§7{}", q.about))
        });
        let mut panel = Panel::new("Sonar", Body::Rows([nearest].into_iter().chain(places).collect()));
        panel.note = "Select a landmark to track".into();
        panel.right = format!("{}/{}", PLACES.iter().filter(|q| found.contains(q.id)).count(), PLACES.len());
        if let Err(e) = self.panels.show(p, panel) {
            log(LogLevel::Warn, &format!("the sonar cannot show its places: {e}"));
        }
    }

    fn pressed(&mut self, p: &Player, press: Press) {
        let Press::Card(n) = press else { return };
        let name = match n.checked_sub(1) {
            Some(n) if n < PLACES.len() => {
                self.dive.ways.insert(p.id, n);
                PLACES[n].name
            }
            _ => {
                self.dive.ways.remove(&p.id);
                "nearest landmark"
            }
        };
        p.send_action_bar(&format!("§bSonar tracking: §e{name}"));
        server::play_sound("minecraft:block.note_block.bell", p.location, 0.7, 1.4, Some(p.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_under_the_bells_are_heard_of() {
        let heard = dug_that_matters();
        for f in FOES.iter().filter(|f| f.is_boss()) {
            assert!(heard.contains(&f.mark.expect("each boss has a bell")), "{}", f.id);
        }
    }
}
