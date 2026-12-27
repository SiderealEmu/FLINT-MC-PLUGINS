//! Who stands where. Everybody is there for those players only whose story has them there, so
//! two players in different chapters see different people. Nobody is kept by the world: they
//! are put up again whenever somebody comes near.

use crate::guard::{rest, rouse};
use crate::land::{facing, flat, footing};
use crate::story::Person;
use crate::works::Toil;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use std::collections::{HashMap, HashSet};

/// From how far one sees them.
const SEEN: f64 = 72.0;
/// How near somebody has to come to be looked at.
pub const WATCHES: f32 = 9.0;

struct Standing {
    entity: i32,
    uuid: String,
    at: Location,
    seen: Vec<String>,
    marked: Vec<String>,
    /// Where they still have to walk, the next place last.
    way: Vec<Location>,
    /// They work on a house.
    toils: bool,
    /// They go to their place by themselves, and are put there then.
    due: Option<u64>,
}

/// How long somebody may take for the way to their place, in ticks.
const WALK: u64 = 160;

impl Standing {
    /// Sends them where they belong.
    fn go_back(&mut self, person: &str, now: u64) {
        rouse(self.entity, dress(person).first().map_or("minecraft:air", |d| d.1));
        let _ = server::walk_to(self.entity, Vec3::new(self.at.x, self.at.y, self.at.z), 1.0);
        self.toils = false;
        self.due = Some(now + WALK);
    }
}

/// Somebody who should be somewhere, for one player.
pub struct Wish {
    pub person: String,
    pub at: Location,
    pub player: String,
    /// They have something to say.
    pub marked: bool,
    /// They are new here, and come walking.
    pub comes: bool,
}

#[derive(Default)]
pub struct People {
    /// By person and place, since players can be in different chapters.
    here: HashMap<(String, (i32, i32, i32)), Standing>,
    /// Where in the world's own places people stand, once somebody came there.
    pub spots: HashMap<String, Location>,
    dancing: HashSet<String>,
    /// Who stands in a ring, and where in it.
    ring: HashMap<String, Location>,
}

fn write(l: &Location) -> String {
    format!("{} {} {} {} {}", dims::code(l.dimension), l.x, l.y, l.z, l.yaw)
}

fn read(text: &str) -> Option<Location> {
    let mut w = text.split(' ').map(|n| n.parse::<f64>().ok());
    let d = dims::from_code(w.next()?? as u8);
    Some(Location { dimension: d, x: w.next()??, y: w.next()??, z: w.next()??, yaw: w.next()?? as f32, pitch: 0.0 })
}

impl People {
    pub fn load() -> People {
        let spots = storage::keys("spot/").into_iter().filter_map(|k| Some((k["spot/".len()..].to_string(), read(&storage::get(&k)?)?))).collect();
        People { spots, ..People::default() }
    }

    /// Somebody stands here from now on.
    pub fn settle(&mut self, key: &str, at: Location) {
        if let Err(e) = storage::set(&format!("spot/{key}"), write(&at)) {
            log(LogLevel::Warn, &format!("where {key} stands cannot be saved: {e}"));
        }
        self.spots.insert(key.into(), at);
    }

    /// The places where people stood were in another world.
    pub fn forget(&mut self) {
        self.clear();
        for k in self.spots.drain() {
            storage::delete(&format!("spot/{}", k.0));
        }
    }

    /// Who an entity is.
    pub fn who(&self, entity: i32) -> Option<&str> {
        self.here.iter().find(|(_, s)| s.entity == entity).map(|(k, _)| k.0.as_str())
    }

    /// Who just stands there, and where: nobody who comes walking, dances or stands in a ring.
    pub fn free(&self) -> Vec<(i32, &str, Location)> {
        self.here.iter().filter(|(k, s)| s.way.is_empty() && s.due.is_none() && !self.dancing.contains(&k.0) && !self.ring.contains_key(&k.0)).map(|(k, s)| (s.entity, k.0.as_str(), s.at)).collect()
    }

    pub fn seen_by(&self, entity: i32, player: &str) -> bool {
        self.here.values().any(|s| s.entity == entity && s.seen.iter().any(|p| p == player))
    }

    /// Puts up who is missing, takes away whom nobody sees.
    pub fn arrange(&mut self, wishes: Vec<Wish>, players: &[Player], look: &dyn Fn(&str) -> Option<Person>) {
        let mut want: HashMap<(String, (i32, i32, i32)), (Location, Vec<String>, Vec<String>, bool)> = HashMap::new();
        for w in wishes {
            let near = players.iter().any(|p| p.uuid == w.player && p.location.dimension == w.at.dimension && p.location.distance(&w.at) < SEEN);
            if !near {
                continue;
            }
            let b = w.at.block();
            let e = want.entry((w.person, (b.x, b.y, b.z))).or_insert((w.at, Vec::new(), Vec::new(), false));
            e.3 |= w.comes;
            if w.marked {
                e.2.push(w.player.clone());
            }
            e.1.push(w.player);
        }
        // Whoever has another place in the same village goes there.
        let now = server::current_tick();
        let moved: Vec<_> = self.here.keys().filter(|k| !want.contains_key(*k)).cloned().collect();
        for old in moved {
            let at = self.here[&old].at;
            let new = want.iter().find(|(k, w)| k.0 == old.0 && !self.here.contains_key(*k) && w.0.dimension == at.dimension && flat(&w.0, &at) < 48.0).map(|(k, w)| (k.clone(), w.0));
            if let Some((k, to)) = new
                && let Some(mut s) = self.here.remove(&old)
            {
                s.at = to;
                s.way.clear();
                s.go_back(&k.0, now);
                self.here.insert(k, s);
            }
        }
        let gone: Vec<_> = self.here.iter().filter(|(k, s)| !want.contains_key(*k) || server::entity_by_uuid(&s.uuid).is_none()).map(|(k, _)| k.clone()).collect();
        for k in gone {
            if let Some(s) = self.here.remove(&k)
                && let Some(e) = server::entity_by_uuid(&s.uuid)
            {
                server::remove_entity(e.id);
            }
        }
        for (k, (at, mut seen, mut marked, comes)) in want {
            seen.sort();
            marked.sort();
            if let Some(s) = self.here.get_mut(&k) {
                if s.seen != seen {
                    let _ = server::set_seen_by(s.entity, Some(&seen));
                    s.seen = seen;
                }
                s.marked = marked;
                continue;
            }
            if !server::is_loaded(at.block()) {
                continue;
            }
            let Some(p) = look(&k.0) else { continue };
            let npc = Npc::new(&format!("§e{}", p.name)).described(&p.line).skin(NpcSkin::Custom(p.id.clone())).watching(WATCHES);
            // Not if they would drop out of the sky where somebody stands.
            let mut way = if comes { path(&at) } else { Vec::new() };
            match npc.spawn(way.pop().unwrap_or(at)) {
                Ok(e) => {
                    let _ = server::set_seen_by(e.id, Some(&seen));
                    let _ = e.set_saved(false);
                    for (slot, item) in dress(&p.id) {
                        let _ = server::set_equipment(e.id, slot, Some(&ItemStack::new(item, 1)), Some(0.0));
                    }
                    self.here.insert(k, Standing { entity: e.id, uuid: e.uuid, at, seen, marked, way, toils: false, due: None });
                }
                Err(e) => log(LogLevel::Warn, &format!("{} cannot stand there: {e}", p.name)),
            }
        }
    }

    /// Those who come go on a step. Every beat.
    pub fn walk(&mut self, beat: u64, now: u64) {
        for (k, s) in &mut self.here {
            if let Some(due) = s.due {
                if now >= due || beat.is_multiple_of(5) && server::get_entity(s.entity).is_none_or(|e| e.location.distance(&s.at) < 1.2) {
                    server::teleport(s.entity, s.at);
                    rest(s.entity, &k.0);
                    s.due = None;
                }
            } else if let Some(l) = s.way.pop() {
                server::teleport(s.entity, l);
            } else if self.dancing.contains(&k.0) {
                // Each at a pace of their own, and none of them well.
                let a = beat as f64 * (0.22 + (k.0.len() % 4) as f64 * 0.07);
                let l = self.ring.get(&k.0).unwrap_or(&s.at).offset(a.sin() * 0.7, (a * 2.0).sin().abs() * 0.3, (a * 0.5).sin() * 0.7);
                server::teleport(s.entity, Location { yaw: ((a * 1.3).to_degrees() % 360.0) as f32, ..l });
            }
        }
    }

    /// Those who have a house to build are at it; `fights` says who has something better to do.
    /// Once a second.
    pub fn toil(&mut self, busy: &HashMap<String, Toil>, fights: &dyn Fn(i32) -> bool, now: u64) {
        for (k, s) in &mut self.here {
            if !s.way.is_empty() || s.due.is_some() || self.dancing.contains(&k.0) || self.ring.contains_key(&k.0) {
                if std::mem::take(&mut s.toils) {
                    rest(s.entity, &k.0);
                }
                continue;
            }
            if fights(s.entity) {
                s.toils = false;
                continue;
            }
            let Some(t) = busy.get(&k.0).filter(|t| t.stand.dimension == s.at.dimension && flat(&t.stand, &s.at) < 48.0) else {
                if s.toils {
                    s.go_back(&k.0, now);
                }
                continue;
            };
            if !s.toils {
                rouse(s.entity, t.house.tool);
                s.toils = true;
            }
            let Some(e) = server::get_entity(s.entity) else { continue };
            if e.location.distance(&t.stand) > 3.0 {
                let _ = server::walk_to(s.entity, Vec3::new(t.stand.x, t.stand.y, t.stand.z), 1.0);
            } else {
                let _ = server::swing_arm(s.entity, Hand::MainHand);
            }
            let _ = server::look_at(s.entity, Vec3::new(t.at.x, t.at.y, t.at.z));
        }
    }

    /// Who stands in a ring from now on.
    pub fn gather(&mut self, ring: HashMap<String, Location>) {
        for (k, s) in &self.here {
            match (self.ring.get(&k.0), ring.get(&k.0)) {
                (None, Some(l)) if l.dimension == s.at.dimension && l.distance(&s.at) < 90.0 => {
                    server::teleport(s.entity, *l);
                }
                (Some(_), None) => {
                    server::teleport(s.entity, s.at);
                }
                _ => {}
            }
        }
        self.ring = ring;
    }

    /// Who dances from now on. The others go back to where they stood.
    pub fn dance(&mut self, who: HashSet<String>) {
        for (k, s) in &self.here {
            if self.dancing.contains(&k.0) && !who.contains(&k.0) {
                server::teleport(s.entity, s.at);
            }
        }
        self.dancing = who;
    }

    /// A sign over those who have something to say, for whom they have it.
    pub fn marks(&self, players: &[Player]) {
        for s in self.here.values().filter(|s| !s.marked.is_empty()) {
            let at = if s.toils || s.due.is_some() { server::get_entity(s.entity).map_or(s.at, |e| e.location) } else { s.at };
            for p in players.iter().filter(|p| s.marked.contains(&p.uuid) && p.location.dimension == s.at.dimension && p.location.distance(&at) < 32.0) {
                for k in 0..4 {
                    let _ = server::spawn_particle("minecraft:wax_on", at.offset(0.0, 2.75 + k as f64 * 0.16, 0.0), 1, Vec3::new(0.02, 0.0, 0.02), 0.0, Some(p.id));
                }
            }
        }
    }

    pub fn clear(&mut self) {
        for (_, s) in self.here.drain() {
            if let Some(e) = server::entity_by_uuid(&s.uuid) {
                server::remove_entity(e.id);
            }
        }
    }
}

/// How far off those who are new begin to walk, and how far they get in a beat.
const FROM: f64 = 26.0;
const STEP: f64 = 0.38;

/// A way over open ground to a place, the last step first. Empty where there is none.
fn path(to: &Location) -> Vec<Location> {
    let mut best: Vec<Location> = Vec::new();
    for k in 0..12 {
        let a = k as f64 * std::f64::consts::TAU / 12.0;
        let mut way = vec![*to];
        let mut at = *to;
        let mut gone = 0.0;
        while gone < FROM {
            gone += STEP;
            let l = to.offset(a.sin() * gone, at.y - to.y, a.cos() * gone);
            // As steep as one can walk.
            let Some(f) = footing(&l, 1) else { break };
            at = Location { x: l.x, y: f.y, z: l.z, yaw: facing(&l, to), pitch: 0.0, ..*to };
            way.push(at);
        }
        if way.len() > best.len() {
            best = way;
        }
    }
    // A few steps would only look odd.
    if best.len() as f64 * STEP > 7.0 { best } else { Vec::new() }
}

/// What somebody holds.
pub fn dress(person: &str) -> Vec<(EquipmentSlot, &'static str)> {
    use EquipmentSlot::{MainHand, OffHand};
    match person {
        "maren" => vec![(MainHand, "minecraft:writable_book")],
        "nell" => vec![(MainHand, "minecraft:wooden_shovel"), (OffHand, "minecraft:bowl")],
        "brannoc" => vec![(MainHand, "minecraft:mace")],
        "tobin" => vec![(MainHand, "minecraft:filled_map")],
        "wren" => vec![(MainHand, "minecraft:bow")],
        "aldous" => vec![(MainHand, "minecraft:iron_shovel"), (OffHand, "minecraft:lantern")],
        "corvin" => vec![(MainHand, "minecraft:book")],
        "ines" => vec![(MainHand, "minecraft:spyglass")],
        "isk" => vec![(MainHand, "minecraft:golden_sword")],
        "petrik" => vec![(MainHand, "minecraft:fishing_rod")],
        _ => Vec::new(),
    }
}
