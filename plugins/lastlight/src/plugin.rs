//! What happens on the server besides the fights: lands and places found, creatures, the
//! gear's powers, maps and commands.

use panels::{Body, Card, Panel, Panels, Press, Tone};
use crate::beasts::{self, ELITES, Elite, Trick};
use crate::config::Config;
use crate::fight::{Burst, By, Fight, Online, Then, count_of, fights, hostile, particles, sound, towards, up};
use crate::foes::{self, Element, FOES};
use crate::land::{self, LANDS};
use crate::list::PLACES;
use crate::places::{self, Group};
use crate::rng::Rng;
use crate::{blocks, files, gear};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, PlaceKind, log, storage};
use std::collections::{HashMap, HashSet, VecDeque};

/// Ticks between two beats of the plugin.
const BEAT: u32 = 2;
pub const ADMIN: &str = "lastlight.admin";
/// Beats between two looks at the players, and between two leaps of the riftstalkers.
const LOOK: u64 = 10;
const LEAP: u64 = 30;
/// How near somebody a riftstalker has to be to leap.
const NEAR: f64 = 18.0;
/// The most blocks a starmetal pick digs at once.
const VEIN: usize = 32;
/// Ticks until the starmetal set throws somebody out of the void again.
const REST: u64 = 6000;
/// The most monsters remembered at once for what their blows do.
const STRIKERS: usize = 512;

/// Why somebody waits to hear where a place is.
enum Ask {
    Compass(i32),
    /// An operator, or the console.
    Command(Option<i32>),
}

pub struct Lastlight {
    config: Config,
    fight: Fight,
    beat: u64,
    /// Who wears the whole starmetal set.
    clad: HashSet<i32>,
    /// Whose armour has been looked at since it last changed.
    looked: HashSet<i32>,
    /// Where each player last stood on firm ground.
    safe: HashMap<i32, Location>,
    /// When the set may save each of them again, and who flies on a starhook until when.
    rested: HashMap<i32, u64>,
    hooked: HashMap<i32, u64>,
    /// The land and the known place each player is in.
    lands: HashMap<i32, String>,
    within: HashMap<i32, String>,
    /// The place each player's compass is set to.
    ways: HashMap<i32, usize>,
    panels: Panels,
    asked: HashMap<u32, (usize, Location, Ask)>,
    /// What the monsters that struck somebody are, as they strike again and again.
    strikers: HashMap<i32, Striker>,
    /// Where lodestones stand in the land in play, as Flint tells (`on_followed_blocks`): any may be a seal.
    lodestones: HashSet<BlockPos>,
}

/// What matters of a monster when it strikes.
#[derive(Clone, Copy)]
struct Striker {
    husher: bool,
    elite: Option<&'static Elite>,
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
    server::hear_with("on_interact", if all { &[] } else { &["lastlight:*"] })?;
    server::hear_with("on_block_break", if all { &[] } else { &["lastlight:star_pick"] })
}

/// Tell the campaign (and whoever else listens) what a player did.
pub fn did(p: &Player, what: &str, amount: u32) {
    server::publish("saga:did", &format!("{} lastlight:{what} {amount}", p.uuid));
}

impl Plugin for Lastlight {
    fn content() -> Content {
        let mut c = panels::content(Content::new(), "lastlight", &[], &panels::looks::ENDER);
        let world = match Config::load() {
            Ok(config) => config.world,
            Err(e) => {
                log(LogLevel::Warn, &format!("{e}; the new End is made as if it said nothing"));
                Config::default().world
            }
        };
        for b in blocks::blocks() {
            c = c.block(b);
        }
        for i in gear::items() {
            c = c.item(i);
        }
        for r in gear::recipes() {
            c = c.recipe(r);
        }
        for m in beasts::mobs(world.new_end) {
            c = c.mob(m);
        }
        for f in FOES {
            c = c.mob(f.mob());
        }
        for l in gear::loot(world.new_end) {
            c = c.loot(l);
        }
        if !world.new_end {
            return c;
        }
        for (path, bytes) in files::FILES {
            // Of the game's own files, the End's is changed and the tags are added to.
            c = if path.starts_with("minecraft/dimension/") { c.merge_world_file(path, *bytes) } else { c.world_file(path, *bytes) };
        }
        for (path, text) in places::sets(&world) {
            c = c.world_file(&path, text);
        }
        c
    }

    fn enable() -> Result<Lastlight, String> {
        worlds::storage(&["mark/", "blessed/", "asleep/"]);
        let config = Config::load()?;
        permission::declare(ADMIN, "Wake bosses and champions, build seals, look for places, change the plugin's settings", 2)?;
        Command::new("lastlight")
            .description("Your journal of the End; for operators also its bosses and monsters")
            .usage("/lastlight [journal] | boss <name> | champion <name> | seal <boss> | elite <name> | locate <place> | clear | reload")
            .register()?;
        server::schedule(BEAT, BEAT);
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        let plugin = Lastlight {
            fight: Fight::new(config.bosses.clone(), rng),
            config,
            beat: 0,
            clad: HashSet::new(),
            looked: HashSet::new(),
            safe: HashMap::new(),
            rested: HashMap::new(),
            hooked: HashMap::new(),
            lands: HashMap::new(),
            within: HashMap::new(),
            ways: HashMap::new(),
            panels: Panels::default(),
            asked: HashMap::new(),
            strikers: HashMap::new(),
            lodestones: HashSet::new(),
        };
        server::follow_blocks(&["minecraft:lodestone"], false)?;
        hear_clicks(false)?;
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
        self.looked.remove(&player.id);
        self.safe.remove(&player.id);
        self.rested.remove(&player.id);
        self.hooked.remove(&player.id);
        self.lands.remove(&player.id);
        self.within.remove(&player.id);
        self.ways.remove(&player.id);
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        match topic.as_str() {
            "maps:ready" => self.tell_maps(),
            "biometitles:ready" if self.config.world.new_end => server::publish("biometitles:biome", &land::told()),
            _ => {}
        }
        Outcome::Allow // Who answers `Unhandled` is not asked again.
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
        if let Some(place) = advancement.strip_prefix("lastlight:found/").and_then(places::named) {
            self.found(&player, place);
        }
        Outcome::Allow
    }

    fn on_place_found(&mut self, request: u32, found: Option<flint_plugin::FoundPlace>) -> Outcome {
        let Some((place, from, why)) = self.asked.remove(&request) else { return Outcome::Unhandled };
        let at = found.map(|f| (f.pos.x as f64, f.pos.z as f64));
        match why {
            Ask::Compass(player) => {
                if let Some(p) = server::get_player(player) {
                    point(&p, place, at);
                }
            }
            Ask::Command(who) => {
                let said = match at {
                    Some((x, z)) => format!("{} is at {x:.0} ~ {z:.0}, {:.0} blocks away.", PLACES[place].name, (x - from.x).hypot(z - from.z)),
                    None => format!("There is no {} anywhere near.", PLACES[place].name),
                };
                match who {
                    Some(id) => server::send_message(id, &said),
                    None => log(LogLevel::Info, &said),
                }
            }
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, player: Player, pos: BlockPos, block: String) -> Outcome {
        if player.game_mode != GameMode::Creative && self.fight.is_seal(pos, &block).is_some() {
            player.send_action_bar("§7The seal does not move.");
            return Outcome::Cancel;
        }
        if player.held_item.as_ref().is_some_and(|i| i.id == "lastlight:star_pick") && !player.sneaking {
            dig_vein(&player, pos, &block);
        }
        Outcome::Allow
    }

    // ---------- creatures ----------

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        if !beasts::may_be(&entity.kind) || !self.fight.rng.chance(self.config.creatures.elite_chance) {
            return Outcome::Allow;
        }
        if matches!(server::spawn_reason(entity.id).as_deref(), Some("natural" | "chunk_generation"))
            && let Some(e) = beasts::elite_for(&entity.kind, &server::biome(entity.location.block()))
        {
            self.raise(&entity, e);
        }
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        let Some(kind) = entity.kind.strip_prefix("lastlight:") else { return Outcome::Allow };
        let held = server::inventory(player.id);
        let holds = |id: &str| if hand == Hand::MainHand { player.held_item.as_ref().is_some_and(|i| i.id == id) } else { held.get(40).and_then(Option::as_ref).is_some_and(|i| i.id == id) };
        let give = |name: &str, count: u8| {
            let item = gear::stack(name, count);
            if player.give_stack(&item).is_err() {
                let _ = server::drop_item(&item, player.location);
            }
        };
        let now = server::game_time();
        let ready = entity.data("rest").and_then(|t| t.parse::<u64>().ok()).is_none_or(|t| t <= now);
        match kind {
            "lanternmoth" if holds("minecraft:glass_bottle") => {
                if !ready {
                    player.send_action_bar("§7It has no honey left for now.");
                } else if player.game_mode == GameMode::Creative || server::take_item(player.id, "minecraft:glass_bottle", 1) > 0 {
                    give("moth_honey", 1);
                    let _ = entity.set_data("rest", &(now + 6000).to_string());
                    sound("minecraft:block.beehive.drip", entity.location, 1.0, 1.2);
                    particles("minecraft:wax_on", &up(&entity.location, 0.4), 8, 0.3, 0.1);
                }
                Outcome::Cancel
            }
            "stargrazer" if holds("minecraft:shears") => {
                if !ready {
                    player.send_action_bar("§7Its wool has to grow back first.");
                } else {
                    give("void_silk", self.fight.rng.between(1, 3));
                    let _ = server::wear_item(player.id, hand, 1);
                    let _ = entity.set_data("rest", &(now + 6000).to_string());
                    sound("minecraft:entity.sheep.shear", entity.location, 1.0, 0.9);
                }
                Outcome::Cancel
            }
            // They are no allays: what is held out to them is not theirs to keep.
            "lanternmoth" | "drifter" => Outcome::Cancel,
            _ => Outcome::Allow,
        }
    }

    // ---------- fights ----------

    fn on_damage(&mut self, player: Player, _amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        match cause.as_str() {
            "minecraft:out_of_world" if fights(&player) && self.out_of_the_void(&player) => return DamageOutcome::Cancel,
            "minecraft:fall" if self.hooked.get(&player.id).is_some_and(|t| *t > server::current_tick()) => {
                self.hooked.remove(&player.id);
                return DamageOutcome::Cancel;
            }
            "minecraft:mob_attack" | "minecraft:mob_attack_no_aggro" => {}
            _ => return DamageOutcome::Allow,
        }
        let Some(a) = attacker.and_then(|id| self.striker(id)) else { return DamageOutcome::Allow };
        if a.husher {
            player.add_effect("minecraft:darkness", 4, 0);
        }
        for t in a.elite.map_or(&[][..], |e| e.tricks) {
            if let Trick::Hit(effect, seconds, level) = *t {
                player.add_effect(effect, seconds, level);
            }
        }
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        if cause == "minecraft:player_attack"
            && elite_of(&entity).is_some_and(|e| e.tricks.contains(&Trick::Thorns))
            && let Some(p) = attacker.and_then(server::get_player)
        {
            server::damage(p.id, (amount * 0.2).clamp(0.5, 3.0), None);
            particles("minecraft:enchanted_hit", &up(&entity.location, 0.8), 8, 0.4, 0.1);
        }
        self.fight.hurt(&entity, amount, &cause, attacker)
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        if self.fight.fallen(&entity, killer) {
            return Outcome::Allow;
        }
        let Some(e) = elite_of(&entity) else { return Outcome::Allow };
        let at = entity.location;
        if e.tricks.contains(&Trick::Burst) {
            sound("minecraft:block.respawn_anchor.charge", at, 1.0, 1.4);
            self.fight.bursts.push(Burst { due: server::current_tick() + 26, at, from: 0.0, to: 3.2, damage: 7.0, element: Element::Star, then: Then::Nothing, by: By::Foe(entity.id) });
        }
        let Some(killer) = killer.and_then(server::get_player) else { return Outcome::Allow };
        let _ = server::drop_item(&gear::stack("raw_star", self.fight.rng.between(1, 2)), up(&at, 0.4));
        if self.fight.rng.chance(0.15) {
            let _ = server::drop_item(&gear::stack("void_feather", 1), up(&at, 0.4));
        }
        let _ = server::spawn_entity("minecraft:experience_orb", up(&at, 0.4), Some("{Value:20s}"));
        for p in server::online_players().iter().filter(|p| p.id == killer.id || (p.location.dimension == at.dimension && p.location.distance(&at) < 24.0)) {
            did(p, &format!("elite/{}", e.id), 1);
        }
        Outcome::Allow
    }

    // ---------- gear ----------

    fn on_wear(&mut self, player: Player, _slot: EquipmentSlot, _item: Option<ItemStack>, _was: Option<ItemStack>) -> Outcome {
        self.looked.remove(&player.id);
        Outcome::Allow
    }

    // What is lost or kept through a death, `on_wear` does not tell.
    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        self.looked.remove(&player.id);
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        self.looked.remove(&player.id);
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        // A compass is for the stone itself, and who sneaks wants to build.
        let touches = hand == Hand::MainHand && !player.sneaking && item.as_ref().is_none_or(|i| i.id != "minecraft:compass");
        if let Some(pos) = block.filter(|pos| touches && self.lodestones.contains(pos))
            && self.fight.touch_seal(&player, pos)
        {
            return Outcome::Cancel;
        }
        let Some(item) = item else { return Outcome::Allow };
        let Some(name) = item.id.strip_prefix("lastlight:") else { return Outcome::Allow };
        if name == "starfall_bow" && player.game_mode != GameMode::Creative && !has_arrow(&player) {
            return Outcome::Cancel;
        }
        if block.is_some_and(|pos| has_a_use(&server::get_block(pos))) || server::item_cooldown(player.id, &item.id) > 0 {
            return Outcome::Allow;
        }
        let Some(rest) = self.power(&player, name) else { return Outcome::Allow };
        let _ = server::set_item_cooldown(player.id, &item.id, rest);
        if !matches!(name, "star_compass" | "starhook") {
            let _ = server::wear_item(player.id, hand, 2);
        }
        Outcome::Cancel
    }

    fn on_item_release(&mut self, player: Player, item: ItemStack, hand: Hand, ticks: u32, _finished: bool) -> Outcome {
        if item.id != "lastlight:starfall_bow" || ticks < 4 {
            return Outcome::Allow;
        }
        let power = (ticks as f32 / 20.0).min(1.0);
        if player.game_mode != GameMode::Creative && ARROWS.iter().all(|a| server::take_item(player.id, a, 1) == 0) {
            return Outcome::Allow;
        }
        match player.shoot(&Shot::new("minecraft:arrow", 3.2 * power).damage(9.0 * power).no_pickup()) {
            Ok(arrow) => {
                let _ = server::set_data(DataHolder::Entity(arrow), "star", Some(if power > 0.9 { "full" } else { "weak" }));
                server::add_effect(arrow, &Effect::new("minecraft:glowing", 10, 0));
                sound("minecraft:entity.arrow.shoot", player.location, 1.0, 1.2);
                let _ = server::wear_item(player.id, hand, 1);
            }
            Err(e) => log(LogLevel::Warn, &format!("the starfall bow does not shoot: {e}")),
        }
        Outcome::Allow
    }

    fn on_projectile_hit(&mut self, projectile: Entity, shooter: Option<i32>, _hit: ProjectileHit) -> Outcome {
        if projectile.kind != "minecraft:arrow" {
            return Outcome::Allow;
        }
        let Some(power) = projectile.data("star") else { return Outcome::Allow };
        if let Some(by) = shooter.map(By::Player) {
            let (to, damage) = if power == "full" { (3.2, 6.0) } else { (1.8, 2.0) };
            // A moment later, or whom the arrow hit would not feel it.
            self.fight.bursts.push(Burst { due: server::current_tick() + 11, at: projectile.location, from: 0.0, to, damage, element: Element::Star, then: Then::Nothing, by });
        }
        projectile.remove();
        Outcome::Allow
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
        let online = Online::default();
        self.fight.beat(self.beat, server::current_tick(), &online);
        // Each in a beat of its own, and none in one in which the bosses act.
        if self.beat % LOOK == 2 {
            self.look_at_players(online.all());
        }
        if self.beat % LEAP == 17 && count_of("riftstalker") != Some(0) {
            self.leap(online.all());
        }
        Outcome::Allow
    }

    // ---------- commands ----------

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let [] | ["journal"] = args[..] {
            match sender.player() {
                Some(p) => journal(p),
                None => server::reply("Only players can open a journal."),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou don't have permission for that subcommand. Run /lastlight to open your journal.");
            return Outcome::Allow;
        }
        match args[..] {
            [what @ ("boss" | "champion" | "seal"), name] => {
                let Some(p) = sender.player() else {
                    server::reply("This command can only be run by a player.");
                    return Outcome::Allow;
                };
                let bosses = what != "champion";
                let Some(foe) = foes::named(name).filter(|f| FOES[*f].is_boss() == bosses) else {
                    server::reply(&format!("§cAvailable: {}", names(bosses).join(", ")));
                    return Outcome::Allow;
                };
                if what == "seal" {
                    let at = p.block_pos().next(p.facing()).next(p.facing());
                    let _ = server::set_block(at, FOES[foe].mark.unwrap_or("minecraft:stone"));
                    let _ = server::set_block(at.offset(0, 1, 0), "minecraft:lodestone");
                    server::reply(&format!("Placed {} seal at {} {} {}. Interact once as an operator to activate.", FOES[foe].name, at.x, at.y + 1, at.z));
                } else {
                    self.fight.wake(foe, p.block_pos(), &server::online_players());
                    server::reply(&format!("Summoned {}.", FOES[foe].name));
                }
            }
            ["elite", name] => {
                let Some(p) = sender.player() else {
                    server::reply("This command can only be run by a player.");
                    return Outcome::Allow;
                };
                let Some(e) = beasts::elite(name) else {
                    server::reply(&format!("§cAvailable: {}", ELITES.iter().map(|e| e.id).collect::<Vec<_>>().join(", ")));
                    return Outcome::Allow;
                };
                match server::spawn_entity(e.from, p.location, None).map(server::get_entity) {
                    Ok(Some(mob)) => {
                        self.raise(&mob, e);
                        server::reply(&format!("Summoned {}.", e.name));
                    }
                    _ => server::reply("§cFailed to spawn elite here."),
                }
            }
            ["locate", name] => {
                let Some(place) = places::named(name) else {
                    server::reply("§cUnknown landmark. Use tab-complete to list valid names.");
                    return Outcome::Allow;
                };
                let end = Location { dimension: Dimension::TheEnd, ..Location::new(0.0, 64.0, 0.0) };
                let from = sender.player().map(|p| p.location).filter(|l| l.dimension == Dimension::TheEnd).unwrap_or(end);
                if let Err(e) = self.look_for(place, from, Ask::Command(sender.player().map(|p| p.id))) {
                    server::reply(&format!("§c{e}"));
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
            [last] if admin => (vec!["journal", "boss", "champion", "seal", "elite", "locate", "clear", "reload"], last),
            [last] => (vec!["journal"], last),
            ["boss" | "seal", last] if admin => (names(true), last),
            ["champion", last] if admin => (names(false), last),
            ["elite", last] if admin => (ELITES.iter().map(|e| e.id).collect(), last),
            ["locate", last] if admin => (PLACES.iter().map(|p| p.id).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).map(str::to_string).collect())
    }
}

// ---------- small things that need no state ----------

const ARROWS: [&str; 3] = ["minecraft:arrow", "minecraft:spectral_arrow", "minecraft:tipped_arrow"];

fn has_arrow(p: &Player) -> bool {
    server::inventory(p.id).iter().flatten().any(|s| ARROWS.contains(&s.id.as_str()))
}

fn names(bosses: bool) -> Vec<&'static str> {
    FOES.iter().filter(|f| f.is_boss() == bosses).map(|f| f.id).collect()
}

fn elite_of(e: &Entity) -> Option<&'static Elite> {
    if !beasts::may_be(&e.kind) {
        return None;
    }
    beasts::elite(&e.data("elite")?)
}

/// What a player has found: of the places (`found`) or of the lands (`lands`).
fn list_of(what: &str, p: &Player) -> HashSet<String> {
    storage::get(&format!("{what}/{}", p.uuid)).unwrap_or_default().split(',').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Write down something new. False when it was known.
fn note(what: &str, p: &Player, id: &str) -> bool {
    let mut all = list_of(what, p);
    if !all.insert(id.to_string()) {
        return false;
    }
    let mut all: Vec<&str> = all.iter().map(String::as_str).collect();
    all.sort_unstable();
    let _ = storage::set(&format!("{what}/{}", p.uuid), all.join(","));
    true
}

/// Dig what is of the same ore as the block that was dug, and touches it.
fn dig_vein(p: &Player, pos: BlockPos, block: &str) {
    let id = |b: &str| b.split('[').next().unwrap_or(b).to_string();
    // The same ore in stone and in deepslate is one vein.
    let ore = |b: &str| Some(id(b).replace("deepslate_", "")).filter(|b| b.ends_with("_ore") || b.ends_with(":ancient_debris"));
    let Some(own) = ore(block) else { return };
    let mut seen = HashSet::from([(pos.x, pos.y, pos.z)]);
    let mut next = VecDeque::from([pos]);
    let mut dug = 0u16;
    while let Some(at) = next.pop_front() {
        for k in 0..27 {
            let q = at.offset(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
            if (dug as usize) < VEIN && seen.insert((q.x, q.y, q.z)) && ore(&server::get_block(q)).as_ref() == Some(&own) && claims::player(&p.uuid, q) && server::break_block(q, p.game_mode != GameMode::Creative) {
                dug += 1;
                next.push_back(q);
            }
        }
    }
    if dug > 0 {
        let _ = server::wear_item(p.id, Hand::MainHand, dug);
    }
}

fn journal(p: &Player) {
    let (found, lands) = (list_of("found", p), list_of("lands", p));
    let count = |all: &HashSet<String>, ids: &mut dyn Iterator<Item = &str>| ids.filter(|i| all.contains(*i)).count();
    // No colour codes: Java's book screen draws a hard shadow behind any text after one.
    let mut book = Book::new("Journal of the Last Light", "Lastlight").page(&format!(
        "Lastlight\n\nBeyond the dragon there is more than anyone told you.\n\nLands: {} of {}\nPlaces: {} of {}\n\nIn three of the places something sleeps under a seal of lodestone. Touch the seal to wake it.",
        count(&lands, &mut LANDS.iter().map(|l| l.0)),
        LANDS.len(),
        count(&found, &mut PLACES.iter().map(|p| p.id)),
        PLACES.len()
    ));
    let list = |title: &str, all: &[(bool, &str)]| {
        let lines: Vec<String> = all.iter().map(|(known, name)| if *known { format!("+ {name}") } else { "- ???".to_string() }).collect();
        format!("{title}\n\n{}", lines.join("\n"))
    };
    let all_lands: Vec<(bool, &str)> = LANDS.iter().map(|l| (lands.contains(l.0), l.1)).collect();
    let all_places: Vec<(bool, &str)> = PLACES.iter().map(|q| (found.contains(q.id), q.name)).collect();
    book = book.page(&list("The lands", &all_lands));
    for (k, some) in all_places.chunks(8).enumerate() {
        book = book.page(&list(if k == 0 { "The places" } else { "More places" }, some));
    }
    for f in FOES {
        let beaten = storage::get_as::<u32>(&format!("beaten/{}/{}", p.uuid, f.id)).unwrap_or(0);
        // A boss is talked about once its place is found, a champion once it is beaten.
        if beaten > 0 || PLACES.iter().any(|q| q.boss == Some(f.id) && found.contains(q.id)) {
            book = book.page(&format!("{}\n\n{}\n\nBeaten: {beaten}", f.name, f.about));
        }
    }
    for l in LANDS.iter().filter(|l| lands.contains(l.0)) {
        book = book.page(&format!("{}\n\n{}", l.1, l.3));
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
        (_, Group::Land) => ("tower", "purple"),
        (_, Group::Sky) => ("star", "cyan"),
        (_, Group::Under) => ("mine", "brown"),
    };
    let name = p.name.replace('"', "'");
    Some(format!("{{\"id\":\"{key}\",\"name\":\"{name}\",\"world\":\"the_end\",\"x\":{x},\"y\":{y},\"z\":{z},\"icon\":\"{icon}\",\"color\":\"{colour}\"}}"))
}

/// Tell which way a place lies.
fn point(p: &Player, place: usize, found: Option<(f64, f64)>) {
    let (l, title) = (&p.location, PLACES[place].name);
    let Some((x, z)) = found else {
        return p.send_action_bar(&format!("§7The needle finds no {title} anywhere near."));
    };
    let away = (x - l.x).hypot(z - l.z);
    if away < 32.0 {
        let where_to = match PLACES[place].group {
            Group::Sky => "above you",
            Group::Under => "below you",
            _ => "right here",
        };
        p.send_action_bar(&format!("§6{title}§7: it is {where_to}."));
    } else {
        p.send_action_bar(&format!("§6{title}§7: §e{away:.0}§7 blocks to the §e{}§7. Sneak to choose another.", places::bearing(x - l.x, z - l.z)));
    }
    let (dx, dz) = towards(l, &Location { x, z, ..*l });
    for k in 1..=8 {
        let at = p.eyes().offset(dx * k as f64 * 0.6, -0.2, dz * k as f64 * 0.6);
        let _ = server::spawn_particle("minecraft:end_rod", at, 1, Vec3::new(0.0, 0.0, 0.0), 0.0, Some(p.id));
    }
}

impl Lastlight {
    // ---------- places ----------

    fn found(&mut self, p: &Player, place: usize) {
        let q = &PLACES[place];
        did(p, &format!("found/{}", q.id), 1);
        self.within.insert(p.id, q.id.to_string());
        if !note("found", p, q.id) {
            return;
        }
        if self.config.players.titles {
            // Names are too wide for the big line of some screens.
            if !titles::show(p, &format!("§d{}", q.name), "§5Discovered") {
                p.send_title("§5Discovered", &format!("§d{}", q.name));
            }
            p.send_action_bar(&format!("§7{}", q.about));
            server::play_sound("minecraft:block.amethyst_block.chime", p.location, 1.0, 0.6, Some(p.id));
            let all = list_of("found", p);
            if PLACES.iter().all(|q| all.contains(q.id)) {
                p.send_message("§dYou have found every place beyond the dragon.");
            }
        }
        if p.location.dimension == Dimension::TheEnd {
            self.mark(place, p.location.block());
        }
    }

    /// Remember where a place is, and put it on the maps, once for each.
    fn mark(&self, place: usize, at: BlockPos) {
        let id = PLACES[place].id;
        if marked(at, 160).iter().any(|(_, p)| *p == place) {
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

    /// Ask the server for the nearest place of a kind; `on_place_found` hears of it.
    fn look_for(&mut self, place: usize, from: Location, why: Ask) -> Result<(), String> {
        let request = server::find_place(from.block(), PlaceKind::Structure, &format!("lastlight:{}", PLACES[place].id))?;
        self.asked.insert(request, (place, from, why));
        Ok(())
    }

    // ---------- creatures ----------

    /// What struck somebody. The server is asked only at its first blow.
    fn striker(&mut self, id: i32) -> Option<Striker> {
        if let Some(known) = self.strikers.get(&id) {
            return Some(*known);
        }
        let e = server::get_entity(id)?;
        let striker = Striker { husher: e.kind == "lastlight:husher", elite: elite_of(&e) };
        if self.strikers.len() >= STRIKERS {
            self.strikers.clear();
        }
        self.strikers.insert(id, striker);
        Some(striker)
    }

    fn raise(&mut self, mob: &Entity, e: &'static Elite) {
        // Another plugin made something of it already.
        if server::get_entity(mob.id).is_none_or(|m| m.name.is_some()) {
            return;
        }
        match server::merge_entity_data(mob.id, &e.data(self.config.creatures.strength)) {
            Ok(_) => {
                let _ = mob.set_data("elite", e.id);
                self.strikers.remove(&mob.id);
            }
            Err(problem) => log(LogLevel::Warn, &format!("no {}: {problem}", e.name)),
        }
    }

    /// Riftstalkers do not run all the way: now and then one is suddenly behind you.
    fn leap(&mut self, players: &[Player]) {
        let hunted: Vec<&Player> = players.iter().filter(|p| fights(p)).collect();
        let places: Vec<Location> = hunted.iter().map(|p| p.location).collect();
        let mut seen = HashSet::new();
        let mut stalkers: Vec<Entity> = crowd::balls(&places, NEAR)
            .into_iter()
            .flat_map(|b| server::entities_near(b.middle, b.radius))
            .filter(|e| e.kind == "lastlight:riftstalker" && e.health > 0.0 && seen.insert(e.id))
            .collect();
        for p in hunted {
            for e in &mut stalkers {
                let far = e.location.distance(&p.location);
                if !(6.0..=NEAR).contains(&far) || !self.fight.rng.chance(0.3) {
                    continue;
                }
                let yaw = (p.location.yaw as f64).to_radians();
                let Some(to) = self.fight.ground.footing(&p.location.offset(yaw.sin() * 3.0, 0.0, -yaw.cos() * 3.0)) else { continue };
                particles("minecraft:reverse_portal", &up(&e.location, 0.8), 30, 0.4, 0.1);
                server::teleport(e.id, Location { yaw: p.location.yaw, pitch: 0.0, ..to });
                e.location = to;
                particles("minecraft:reverse_portal", &up(&to, 0.8), 30, 0.4, 0.1);
                sound("minecraft:entity.enderman.teleport", to, 0.8, 0.7);
            }
        }
    }

    // ---------- the gear's powers ----------

    /// Somebody fell out of the world. True when something brought them back.
    fn out_of_the_void(&mut self, p: &Player) -> bool {
        let now = server::current_tick();
        let Some(safe) = self.safe.get(&p.id).copied().filter(|s| s.dimension == p.location.dimension) else { return false };
        let set = self.clad.contains(&p.id) && self.rested.get(&p.id).is_none_or(|t| *t <= now);
        if set {
            self.rested.insert(p.id, now + REST);
            p.send_action_bar("§bThe void throws you back.");
        } else if server::take_item(p.id, "lastlight:void_feather", 1) > 0 {
            p.send_action_bar("§5The feather brings you back, and is gone.");
        } else {
            return false;
        }
        server::set_velocity(p.id, Vec3::new(0.0, 0.0, 0.0));
        p.teleport(Location { yaw: p.location.yaw, pitch: p.location.pitch, ..up(&safe, 0.2) });
        p.add_effect("minecraft:slow_falling", 3, 0);
        self.hooked.insert(p.id, now + 60);
        particles("minecraft:reverse_portal", &up(&safe, 1.0), 60, 0.6, 0.2);
        sound("minecraft:item.totem.use", safe, 0.7, 1.4);
        true
    }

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
            "dawnbreaker" => {
                let eyes = p.eyes();
                let Some(hit) = server::raycast(eyes, eyes.direction(), 40.0, RayStops::BLOCKS | RayStops::ENTITIES, Some(p.id)) else {
                    p.send_action_bar("§7Nothing there for a star to fall on.");
                    return Some(5);
                };
                let at = match &hit.target {
                    RayTarget::Entity(e) => e.location,
                    RayTarget::Block(_) => Location { dimension: here.dimension, ..Location::new(hit.x, hit.y, hit.z) },
                };
                for k in 0..24 {
                    particles("minecraft:end_rod", &up(&at, k as f64 * 0.8), 2, 0.1, 0.01);
                }
                sound("minecraft:entity.firework_rocket.launch", at, 1.0, 0.6);
                self.fight.bursts.push(burst(now + 6, at, 3.6, 14.0, Element::Star, Then::Nothing));
                130
            }
            "prismblade" => {
                for turn in [-0.5, -0.25, 0.0, 0.25, 0.5] {
                    self.fight.row(here, ahead, turn, 5, now, 1.5, 7.0, Element::Glass, by);
                }
                sound("minecraft:block.amethyst_cluster.break", here, 1.2, 0.8);
                110
            }
            "unwriter" => {
                self.fight.bursts.push(burst(now, here, 6.0, 8.0, Element::Hush, Then::Hold));
                sound("minecraft:entity.warden.sonic_boom", here, 0.6, 1.6);
                140
            }
            "herders_crook" => {
                for e in server::entities_near(here, 14.0).iter().filter(|e| hostile(e) && !self.fight.is_live(e.id)) {
                    let d = e.location.distance(&here);
                    let (x, z) = towards(&e.location, &here);
                    let v = (d * 0.16).min(1.8);
                    server::set_velocity(e.id, Vec3::new(x * v, 0.35, z * v));
                    server::add_effect(e.id, &Effect::new("minecraft:slowness", 4, 1));
                    particles("minecraft:soul", &up(&e.location, 1.0), 6, 0.3, 0.05);
                }
                sound("minecraft:entity.skeleton_horse.ambient", here, 1.0, 1.3);
                120
            }
            "starhook" => {
                let eyes = p.eyes();
                let d = eyes.direction();
                let Some(hit) = server::raycast(eyes, d, 36.0, RayStops::BLOCKS, Some(p.id)) else {
                    p.send_action_bar("§7Nothing there to hold on to.");
                    return Some(5);
                };
                let v = (hit.distance * 0.13).clamp(0.6, 2.8);
                server::set_velocity(p.id, Vec3::new(d.x * v, d.y * v + 0.3, d.z * v));
                self.hooked.insert(p.id, now + 80);
                let mut k = 1.0;
                while k < hit.distance {
                    particles("minecraft:electric_spark", &eyes.offset(d.x * k, d.y * k - 0.3, d.z * k), 1, 0.02, 0.0);
                    k += 0.8;
                }
                sound("minecraft:entity.fishing_bobber.retrieve", here, 1.0, 0.8);
                25
            }
            "star_compass" => {
                if here.dimension != Dimension::TheEnd {
                    p.send_action_bar("§7Star Compass only works in the End.");
                    return Some(20);
                }
                let Some(place) = self.ways.get(&p.id).copied().filter(|_| !p.sneaking) else {
                    self.show_places(p);
                    return Some(5);
                };
                if let Err(e) = self.look_for(place, here, Ask::Compass(p.id)) {
                    p.send_action_bar(&format!("§7{e}"));
                }
                40
            }
            _ => return None,
        })
    }

    fn show_places(&mut self, p: &Player) {
        let found = list_of("found", p);
        let rows = PLACES.iter().map(|q| {
            let been = found.contains(q.id);
            let card = Card::new("flint_panels:compass", q.name).item(q.icon).value(if been { "Discovered" } else { "Undiscovered" });
            card.tone(if been { Tone::Green } else { Tone::Grey }).about(&format!("§d{}", q.size.title())).about(&format!("§7{}", q.about))
        });
        let mut panel = Panel::new("Star Compass", Body::Rows(rows.collect()));
        panel.note = "Select a landmark to track".into();
        panel.right = format!("{}/{}", PLACES.iter().filter(|q| found.contains(q.id)).count(), PLACES.len());
        if let Err(e) = self.panels.show(p, panel) {
            log(LogLevel::Warn, &format!("the star compass cannot open: {e}"));
        }
    }

    fn pressed(&mut self, p: &Player, press: Press) {
        let Press::Card(n) = press else { return };
        let Some(q) = PLACES.get(n) else { return };
        self.ways.insert(p.id, n);
        p.send_action_bar(&format!("§6Tracking: §e{}", q.name));
        server::play_sound("minecraft:item.lodestone_compass.lock", p.location, 0.8, 1.2, Some(p.id));
    }

    // ---------- players ----------

    fn look_at_players(&mut self, players: &[Player]) {
        for p in players {
            let at = p.location.block();
            // Somebody who just came is not waited for: asking after land would make it now.
            if server::light(at).is_none() {
                continue;
            }
            if server::on_ground(p.id) && self.fight.ground.holds(&server::get_block(at.offset(0, -1, 0))) {
                self.safe.insert(p.id, p.location);
            }
            // All their items come over for four of them, so only when those are others (`on_wear`).
            if self.looked.insert(p.id) {
                if gear::full_set(server::inventory(p.id).get(36..40).unwrap_or(&[])) {
                    self.clad.insert(p.id);
                } else {
                    self.clad.remove(&p.id);
                }
            }
            if self.clad.contains(&p.id) {
                p.add_effect("minecraft:night_vision", 15, 0);
            }
            if p.location.dimension != Dimension::TheEnd {
                self.lands.remove(&p.id);
                self.within.remove(&p.id);
                continue;
            }
            // Back in a place that somebody found before.
            match marked(at, 40).first().map(|(id, _)| id.clone()) {
                Some(id) if self.within.get(&p.id) != Some(&id) => {
                    if list_of("found", p).contains(&id) {
                        did(p, &format!("found/{id}"), 1);
                    }
                    self.within.insert(p.id, id);
                }
                None => drop(self.within.remove(&p.id)),
                _ => {}
            }
            let biome = server::biome(at);
            if self.lands.get(&p.id) == Some(&biome) {
                continue;
            }
            if let Some(i) = land::named(&biome) {
                self.enter(p, i);
            }
            self.lands.insert(p.id, biome);
        }
    }

    /// Somebody came into a land.
    fn enter(&self, p: &Player, i: usize) {
        let (id, name, colour, about) = LANDS[i];
        did(p, &format!("found/{id}"), 1);
        if !note("lands", p, id) || !self.config.players.titles {
            return;
        }
        // The Biome Titles plugin shows every biome's name, these too (`on_message`).
        if !server::plugins().iter().any(|p| p.id == "biometitles") {
            p.send_title(&format!("{colour}{name}"), &format!("§7{about}"));
            server::play_sound("minecraft:block.amethyst_block.chime", p.location, 1.0, 0.6, Some(p.id));
        }
        if list_of("lands", p).len() == LANDS.len() {
            p.send_message("§dYou have seen every land beyond the dragon.");
        }
    }
}

/// The places somebody found within so many blocks: their ids and which they are.
fn marked(at: BlockPos, far: i32) -> Vec<(String, usize)> {
    storage::keys("mark/")
        .iter()
        .filter_map(|k| {
            let mut w = k.split('/').skip(1);
            let id = w.next()?;
            let mut n = w.next()?.split(' ').filter_map(|n| n.parse::<i32>().ok());
            let (x, z) = (n.next()?, n.next()?);
            ((x - at.x).abs() < far && (z - at.z).abs() < far).then_some(())?;
            Some((id.to_string(), places::named(id)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_are_told_in_their_words() {
        let said = mark_said("mark/waylight/4 -9", places::named("waylight").unwrap(), "4 70 -9").unwrap();
        assert!(said.contains("\"world\":\"the_end\",\"x\":4,\"y\":70,\"z\":-9") && said.contains("The Waylight"));
        assert!(mark_said("x", 0, "4 70").is_none());
    }

    #[test]
    fn chests_and_doors_come_before_powers() {
        assert!(has_a_use("minecraft:chest[facing=north]") && has_a_use("minecraft:chiseled_bookshelf") && !has_a_use("minecraft:end_stone"));
    }
}
