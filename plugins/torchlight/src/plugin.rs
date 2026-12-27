//! Who carries light, and who is shown it.
//!
//! Now and then the plugin looks round the players for what gives light; between those looks it only
//! asks where those few things are. A light stands in the block of air (or still water) where its
//! carrier's eyes are, or beside it.

use crate::choose::{self, Lamp, Light};
use crate::config::{self, Config};
use crate::crowd;
use crate::glow;
use crate::quick::{Map, Set};
use flint_plugin::prelude::*;
use flint_plugin::{Structure, config_text, storage, warn};
use std::collections::HashSet;

/// Ticks between two looks for new things that glow.
const LOOK: u64 = 10;
/// Ticks that what a mob holds, and what is known of a place, are remembered.
const HOLDS: u64 = 100;
const KNOWS: u64 = 10;
/// Lamps of one ship.
const LAMPS: usize = 24;
/// Blocks shown as entities (ships are made of them) that are read in one look.
const READS: usize = 150;
/// Players who stand together are looked round once.
const TOGETHER: f64 = 24.0;
/// Fainter lights than this are not worth a player's while.
const FAINT: u8 = 2;

pub struct Torchlight {
    cfg: Config,
    now: u64,
    /// Those who do not want it.
    off: HashSet<String>,
    /// How bright an item is, and whether it is an open flame.
    items: Map<String, Shine>,
    /// Light a block of a ship gives, by its state.
    blocks: Map<String, u8>,
    /// What players have in the other hand and on the head, by their ids.
    extra: Map<i32, Vec<Shine>>,
    /// What glows and is no player, by its id.
    things: Map<i32, Thing>,
    holds: Map<i32, Held>,
    /// How many more blocks shown as entities may be read in this look.
    reads: usize,
    ships: Map<i32, Ship>,
    places: Map<BlockPos, Place>,
    /// Whom a player with a light is hidden from, as pairs of who looks and who is hidden.
    hidden: Set<(i32, i32)>,
    /// What each player was told last.
    told: Map<i32, Vec<(BlockPos, u8)>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shine {
    level: u8,
    flame: bool,
}

/// What a mob holds, or which block an entity shows, and until when that is taken for true.
#[derive(Clone)]
struct Held {
    until: u64,
    shines: Vec<Shine>,
    /// Where its light is, from its feet.
    off: [f64; 3],
}

struct Thing {
    at: Location,
    /// Where its light is, from its feet.
    off: [f64; 3],
    shines: Vec<Shine>,
    /// Looks since it last moved.
    rests: u8,
    /// When that look was.
    looked: u64,
}

struct Ship {
    /// How many blocks it had when its lamps were counted, and when to count again.
    blocks: u32,
    again: u64,
    lamps: Vec<Lamp>,
}

/// What a light needs to know of a place.
#[derive(Clone, Copy)]
struct Place {
    until: u64,
    /// Whether a light can stand there.
    open: bool,
    wet: bool,
    /// How light it is there without us.
    lit: u8,
}

/// How bright it is with all of these, in water or not.
fn brightest(shines: &[Shine], wet: bool) -> u8 {
    shines.iter().filter(|s| !(wet && s.flame)).map(|s| s.level).max().unwrap_or(0)
}

fn off_key(uuid: &str) -> String {
    format!("off/{uuid}")
}

/// What `/lights` does for somebody who has them off or on.
fn wanted(args: &[&str], off: bool) -> Result<bool, &'static str> {
    match args {
        [] | ["toggle"] => Ok(off),
        ["on"] => Ok(true),
        ["off"] => Ok(false),
        _ => Err("Use /lights, /lights on or /lights off."),
    }
}

impl Torchlight {
    fn shine(&mut self, id: &str) -> Shine {
        if let Some(s) = self.items.get(id) {
            return *s;
        }
        let own = self.cfg.item_light.get(id).copied();
        let level = own.or_else(|| glow::item(id)).unwrap_or_else(|| server::get_block_info(id).map_or(0, |b| b.light));
        let s = Shine { level: if level < FAINT { 0 } else { level }, flame: self.cfg.water && glow::is_flame(id) };
        self.items.insert(id.into(), s);
        s
    }

    fn shines(&mut self, items: impl IntoIterator<Item = Option<ItemStack>>) -> Vec<Shine> {
        items.into_iter().flatten().map(|i| self.shine(&i.id)).filter(|s| s.level > 0).collect()
    }

    fn mob_light(&self, kind: &str) -> u8 {
        if !self.cfg.mobs {
            return 0;
        }
        self.cfg.mob_light.get(kind).copied().unwrap_or_else(|| glow::mob(kind))
    }

    /// What a player has in the other hand and on the head.
    fn look_at(&mut self, p: &Player) {
        let mut all = server::inventory(p.id);
        let mut slot = |i: usize| all.get_mut(i).and_then(Option::take);
        let worn = [slot(39), slot(40)];
        let shines = self.shines(worn);
        self.extra.insert(p.id, shines);
    }

    /// What a mob holds and has on the head.
    fn in_hands(&mut self, id: i32) -> Vec<Shine> {
        if let Some(h) = self.holds.get(&id).filter(|h| h.until > self.now) {
            return h.shines.clone();
        }
        let held = server::equipment(id).into_iter().enumerate().filter(|(i, _)| matches!(i, 0 | 1 | 5)).map(|(_, item)| item);
        let shines = self.shines(held);
        // (Not all in the same tick again.)
        self.holds.insert(id, Held { until: self.now + HOLDS + (id as u64 % 10) * LOOK, shines: shines.clone(), off: [0.0; 3] });
        shines
    }

    /// The block that an entity shows. None: it is not read yet.
    fn shown_block(&mut self, e: &Entity) -> Option<Held> {
        if let Some(h) = self.holds.get(&e.id).filter(|h| h.until > self.now) {
            return Some(h.clone());
        }
        self.reads = self.reads.checked_sub(1)?;
        let shown = server::entity_data(e.id).and_then(|d| glow::display(&d));
        let level = shown.as_ref().map_or(0, |(block, _)| self.block_light(block));
        let shines = if level >= FAINT { vec![Shine { level, flame: false }] } else { Vec::new() };
        // (What it shows seldom changes.)
        let held = Held { until: self.now + 4 * HOLDS + (e.id as u64 % 40) * LOOK, shines, off: shown.map_or([0.0; 3], |s| s.1) };
        self.holds.insert(e.id, held.clone());
        Some(held)
    }

    fn block_light(&mut self, state: &str) -> u8 {
        if let Some(l) = self.blocks.get(state) {
            return *l;
        }
        let level = server::get_block_info(state).map_or(0, |i| i.light);
        self.blocks.insert(state.into(), level);
        level
    }

    /// Takes something into account that glows, or does not any more.
    fn consider(&mut self, e: &Entity) {
        let mut shines = Vec::new();
        let mut off = [0.0, 0.9, 0.0];
        if let Some(stack) = &e.item {
            off[1] = 0.2;
            if self.cfg.items {
                shines.push(self.shine(&stack.id));
            }
        } else if e.kind == "minecraft:block_display" {
            let Some(held) = self.cfg.ships.then(|| self.shown_block(e)).flatten() else { return };
            (shines, off) = (held.shines, held.off);
        } else if glow::is_body(&e.kind) {
            shines.push(Shine { level: self.mob_light(&e.kind), flame: false });
            if self.cfg.fire && server::fire_ticks(e.id) > 0 {
                shines.push(Shine { level: 15, flame: true });
            }
            // (Whatever has no health holds nothing either.)
            if self.cfg.hands && e.max_health > 0.0 {
                shines.extend(self.in_hands(e.id));
            }
        }
        shines.retain(|s| s.level > 0);
        // (An item that only some see may have something else that shows it to everybody.)
        if shines.is_empty() || e.item.is_none() && server::seen_by(e.id).is_some() {
            self.things.remove(&e.id);
            return;
        }
        let rests = self.things.get(&e.id).filter(|t| t.at == e.location).map_or(0, |t| t.rests.saturating_add(1));
        self.things.insert(e.id, Thing { at: e.location, off, shines, rests, looked: self.now });
    }

    /// Looks round all players for what glows.
    fn look(&mut self, players: &[Player]) {
        let mut seen: Set<i32> = Set::default();
        self.reads = READS;
        let places: Vec<Location> = players.iter().map(|p| p.location).collect();
        let groups = crowd::groups(&places, TOGETHER);
        // (Groups near each other have the same things around them, which the server would copy for each.)
        let widest = groups.iter().map(|g| g.1).fold(0.0, f64::max);
        for ball in crowd::balls(&places, self.cfg.reach + widest) {
            for e in server::entities_near(ball.middle, ball.radius) {
                let near = |(middle, more): &(Location, f64)| middle.distance(&e.location) <= self.cfg.reach + more;
                if e.kind != "minecraft:player" && groups.iter().any(near) && seen.insert(e.id) {
                    self.consider(&e);
                }
            }
        }
        self.things.retain(|id, _| seen.contains(id));
        self.holds.retain(|id, _| seen.contains(id));
        let now = self.now;
        self.places.retain(|_, p| p.until > now);
    }

    fn count_lamps(&mut self, id: i32, s: &Structure) {
        let mut all = Vec::new();
        for b in server::structure_blocks(id) {
            let level = self.block_light(&b.block);
            if level >= FAINT {
                all.push(([b.x, b.y, b.z], level));
            }
        }
        self.ships.insert(id, Ship { blocks: s.blocks, again: self.now + 200 + id as u64 % 40, lamps: choose::lamps(all, LAMPS) });
    }

    /// Which ships and machines are near, and what lamps they have.
    fn look_for_ships(&mut self, players: &[Player]) {
        let there = server::structures();
        let ids: Set<i32> = there.iter().copied().collect();
        self.ships.retain(|id, _| ids.contains(id));
        for id in there {
            let Some(s) = server::get_structure(id) else { continue };
            // (Where its middle is. A long ship reaches farther.)
            if !players.iter().any(|p| p.location.distance(&s.at) < self.cfg.reach + 32.0) {
                self.ships.remove(&id);
            } else if self.ships.get(&id).is_none_or(|k| k.blocks != s.blocks || k.again <= self.now) {
                self.count_lamps(id, &s);
            }
        }
    }

    fn place(&mut self, pos: BlockPos) -> Place {
        if let Some(p) = self.places.get(&pos).filter(|p| p.until > self.now) {
            return *p;
        }
        let block = server::get_block(pos);
        let air = matches!(block.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air");
        let fluid = if air { None } else { server::get_fluid(pos).filter(|f| f.id == "minecraft:water") };
        let still = block.starts_with("minecraft:water") && fluid.as_ref().is_some_and(|f| f.source);
        let place = Place { until: self.now + KNOWS, open: air || still, wet: fluid.is_some(), lit: server::light(pos).map_or(15, |l| l.now) };
        self.places.insert(pos, place);
        place
    }

    /// The light of something that shines at `at`. None: it is out, there is no room for it, or it is as
    /// light there already.
    fn light(&mut self, at: &Location, shines: &[Shine], of: Option<i32>) -> Option<Light> {
        let mid = BlockPos::in_dimension(at.dimension, at.x.floor() as i32, at.y.floor() as i32, at.z.floor() as i32);
        let here = self.place(mid);
        let level = brightest(shines, here.wet);
        if level == 0 {
            return None;
        }
        for dy in [0, -1, 1] {
            let pos = mid.offset(0, dy, 0);
            let p = if dy == 0 { here } else { self.place(pos) };
            if p.open {
                return (p.lit < level).then_some(Light { pos, level, of });
            }
        }
        None
    }

    /// Everything that gives light now.
    fn lights(&mut self, players: &[Player]) -> Vec<Light> {
        let mut out = Vec::new();
        for p in players.iter().filter(|p| p.game_mode != GameMode::Spectator && p.health > 0.0) {
            let mut shines = Vec::new();
            if self.cfg.hands {
                shines.extend(p.held_item.as_ref().map(|i| self.shine(&i.id)));
                shines.extend(self.extra.get(&p.id).into_iter().flatten());
            }
            if self.cfg.fire && server::fire_ticks(p.id) > 0 {
                shines.push(Shine { level: 15, flame: true });
            }
            if shines.iter().any(|s| s.level > 0) {
                let eyes = server::eye_location(p.id).unwrap_or(p.location);
                out.extend(self.light(&eyes, &shines, Some(p.id)));
            }
        }
        let mut things = std::mem::take(&mut self.things);
        things.retain(|id, t| {
            // (What lies still is looked at when all is.)
            if t.rests < 3 && t.looked != self.now {
                let Some(e) = server::get_entity(*id) else { return false };
                t.at = e.location;
            }
            out.extend(self.light(&t.at.offset(t.off[0], t.off[1], t.off[2]), &t.shines, None));
            true
        });
        self.things = things;
        let mut ships = std::mem::take(&mut self.ships);
        ships.retain(|id, ship| {
            if ship.lamps.is_empty() {
                return true;
            }
            let Some(s) = server::get_structure(*id) else { return false };
            for (at, level) in &ship.lamps {
                let p = choose::turned(&s.at, &s.turn, *at);
                let at = Location { x: p.x, y: p.y, z: p.z, ..s.at };
                out.extend(self.light(&at, &[Shine { level: *level, flame: false }], None));
            }
            true
        });
        self.ships = ships;
        choose::thin(out)
    }

    fn tick(&mut self) {
        self.now = server::current_tick();
        let players = server::online_players();
        let step = self.now / self.cfg.every as u64;
        let looks = (LOOK / self.cfg.every as u64).max(1);
        if players.is_empty() || players.iter().all(|p| self.off.contains(&p.uuid)) {
            self.things.clear();
            self.ships.clear();
            self.places.clear();
        } else {
            if step % looks == 0 {
                self.look(&players);
            }
            if self.cfg.ships && step % (looks * 2) == looks / 2 {
                self.look_for_ships(&players);
            }
            if self.cfg.hands {
                for p in &players {
                    // (Each in a turn of their own.)
                    if !self.extra.contains_key(&p.id) || (step + p.id as u64) % looks == 0 {
                        self.look_at(p);
                    }
                }
            }
        }
        let lights = if players.iter().all(|p| self.off.contains(&p.uuid)) { Vec::new() } else { self.lights(&players) };
        // (In a tick without any of the other looks.)
        if step % (looks * 2) == looks * 2 - 1 {
            self.see_who_hides(&players, &lights);
        }
        for p in &players {
            let list = if self.off.contains(&p.uuid) {
                Vec::new()
            } else {
                choose::for_player(&lights, p.id, &p.location, self.cfg.reach, self.cfg.most, |who| !self.hidden.contains(&(p.id, who)))
            };
            self.tell(p, list);
        }
    }

    fn see_who_hides(&mut self, players: &[Player], lights: &[Light]) {
        self.hidden.clear();
        for who in lights.iter().filter_map(|l| l.of) {
            for p in players.iter().filter(|p| p.id != who && !server::can_see(p.id, who)) {
                self.hidden.insert((p.id, who));
            }
        }
    }

    fn tell(&mut self, p: &Player, list: Vec<(BlockPos, u8)>) {
        let told = self.told.entry(p.id).or_default();
        if *told == list {
            return;
        }
        if let Err(e) = p.show_lights(list.iter().copied()) {
            warn!("{} is shown no lights: {e}", p.name);
        }
        *told = list;
    }
}

impl Plugin for Torchlight {
    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("lights").description("See light from torches in hands, or not").usage("/lights [on | off]").register()?;
        server::schedule(1, cfg.every);
        let off = storage::keys("off/").into_iter().filter_map(|k| k.strip_prefix("off/").map(Into::into)).collect();
        Ok(Torchlight {
            cfg,
            now: server::current_tick(),
            off,
            items: Map::default(),
            blocks: Map::default(),
            extra: Map::default(),
            things: Map::default(),
            holds: Map::default(),
            reads: 0,
            ships: Map::default(),
            places: Map::default(),
            hidden: Set::default(),
            told: Map::default(),
        })
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick();
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.told.remove(&player.id);
        self.extra.remove(&player.id);
        Outcome::Allow
    }

    /// The two hands' items change places.
    fn on_swap_hands(&mut self, player: Player) -> Outcome {
        self.extra.remove(&player.id);
        Outcome::Allow
    }

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        if glow::is_quick(&entity.kind) && !self.told.is_empty() {
            self.consider(&entity);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            server::reply("Only a player sees lights.");
            return Outcome::Allow;
        };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let shown = match wanted(&args, self.off.contains(&p.uuid)) {
            Ok(shown) => shown,
            Err(why) => {
                server::reply(why);
                return Outcome::Allow;
            }
        };
        let key = off_key(&p.uuid);
        if shown {
            storage::delete(&key);
            self.off.remove(&p.uuid);
            server::reply("§aTorches in hands, burning mobs and the like light up what is around. §f/lights§a turns it off again.");
        } else {
            if let Err(e) = storage::set(&key, "1") {
                warn!("cannot save that {} wants no lights: {e}", p.name);
            }
            self.off.insert(p.uuid.clone());
            server::reply("§7You no longer see light from what moves. §f/lights§7 brings it back.");
        }
        Outcome::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_puts_out_flames_only() {
        let (torch, lamp) = (Shine { level: 14, flame: true }, Shine { level: 10, flame: false });
        assert_eq!((brightest(&[torch, lamp], false), brightest(&[torch, lamp], true), brightest(&[torch], true)), (14, 10, 0));
    }

    #[test]
    fn the_command_turns_it_over_or_says_which() {
        assert_eq!((wanted(&[], true), wanted(&[], false)), (Ok(true), Ok(false)));
        assert_eq!((wanted(&["on"], false), wanted(&["off"], true)), (Ok(true), Ok(false)));
        assert!(wanted(&["dim"], false).is_err());
    }
}
