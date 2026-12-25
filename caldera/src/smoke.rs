//! The smoke of a volcano: lumps of dark blocks, as somebody would build smoke, made the way of the smoke over the
//! Hearth in the plugin Saga. A lump is here, and then it bursts into crumbs and is there, some blocks on. It climbs out
//! of the crater, and what gets to the top spreads out. Embers glow in it.
//!
//! The lumps are item displays, which no game is sent from farther than 160 blocks. So each stands near those who are to
//! see it, on the line to where it is seen, and is only drawn farther off. Players who are close together share theirs.

use crate::rng::Rng;
use flint_plugin::prelude::*;
use std::collections::HashMap;
use std::f64::consts::TAU;

/// So far away smoke is seen, if the player's game shows anything there.
pub const SEEN: f64 = 500.0;
/// Those farther from the crater than this get half the lumps, larger, which move half as often and leave no crumbs.
const NEAR: f64 = 150.0;
/// Players so close to where the first of them was share their lumps, and how far they may go from there.
const JOIN: f64 = 36.0;
const LEAVE: f64 = 52.0;
/// No lump stands farther than this from the middle of its players.
const REACH: f64 = 64.0;
/// Ticks from one place to the next: on its way up, and when it spreads out.
const CLIMBS: u64 = 12;
const SPREADS: u64 = 28;
/// How long crumbs are there.
const CRUMBS: u64 = 8;

macro_rules! kinds {
    ($($name:ident $shape:literal $side:literal $($k:literal)*;)*) => {
        $(const $name: &[&str] = &[$(concat!("caldera:smoke_", $shape, "_", $k, "_", $side)),*];)*
    };
}
kinds! {
    SOOT "lump" "soot" "a" "b" "c" "d";
    DARK "lump" "dark" "a" "b" "c" "d";
    ASH "lump" "ash" "a" "b" "c" "d";
    PALE "small" "pale" "a" "b" "c" "d";
    BURST "crumbs" "dark" "a" "b";
    EMBERS "embers" "ember" "a" "b" "c";
}

/// How a lump goes its way.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// How high it gets above the crater, and in how many ticks.
    pub high: f64,
    pub climbs: f64,
    /// How far from the middle it comes out, and how far it goes when it is up.
    pub out: f64,
    pub wide: f64,
    /// How long it then stays.
    pub stays: f64,
    /// How large its blocks are.
    pub size: f64,
    /// Steam is pale and has no embers.
    pub steam: bool,
    /// The side it goes to.
    pub turn: f64,
}

impl Way {
    pub fn new(steam: bool, high: f64, climbs: f64, stays: f64, rng: &mut Rng) -> Way {
        Way { high, climbs, out: 0.0, wide: 0.0, stays, size: 1.0, steam, turn: rng.within(0.0, TAU) }
    }

    fn lasts(&self) -> f64 {
        self.climbs + self.stays
    }

    /// Where it is at an age, from the middle of the crater.
    fn at(&self, age: f64, wind: (f64, f64)) -> [f64; 3] {
        let up = (age / self.climbs).min(1.0);
        let over = (age - self.climbs).max(0.0);
        // The column is narrowest a little above the crater.
        let from = self.out * (1.0 - 0.45 * (up * 4.0).min(1.0) + 0.8 * up * up);
        let spread = 1.0 - (-over / 110.0).exp();
        let far = from + self.wide * spread;
        let turn = self.turn + up * 1.6;
        // The wind takes hold of it higher up.
        let blown = age * up * 0.6;
        [turn.cos() * far + wind.0 * blown, self.high * up + 5.0 * spread, turn.sin() * far + wind.1 * blown]
    }

    fn size_at(&self, age: f64) -> f64 {
        let up = (age / self.climbs).min(1.0);
        let spread = 1.0 - (-(age - self.climbs).max(0.0) / 110.0).exp();
        // It gets less before it is gone.
        let left = ((self.lasts() - age) / 70.0).clamp(0.45, 1.0);
        self.size * (0.72 + 0.38 * up + 0.3 * spread) * left
    }

    fn look(&self, age: f64) -> &'static [&'static str] {
        match (self.steam, age / self.climbs) {
            (true, _) => PALE,
            (_, ..0.45) => SOOT,
            _ if self.lasts() - age < 90.0 => ASH,
            _ => DARK,
        }
    }
}

/// What some players see of a lump: the number of these players, the lump, the embers in it.
struct Shown {
    group: u32,
    entity: i32,
    ember: Option<i32>,
}

struct Lump {
    n: i64,
    way: Way,
    born: u64,
    /// When it moves on, and how often it has.
    next: u64,
    hops: u64,
    at: [f64; 3],
    size: f64,
    shown: Vec<Shown>,
}

struct Group {
    id: u32,
    middle: Location,
    who: Vec<String>,
    far: bool,
}

#[derive(Default)]
pub struct Plume {
    lumps: Vec<Lump>,
    crumbs: Vec<(u64, i32)>,
    groups: Vec<Group>,
    /// The item of each model, as entity data. (To put up an entity with all of its data at once costs a server far less
    /// than to change it afterwards.)
    items: HashMap<&'static str, String>,
    made: i64,
    named: u32,
    due: f64,
}

/// `item:{...}` out of an entity's data.
fn item(data: &str) -> Option<&str> {
    let from = data.find(",item:{").or_else(|| data.find("{item:{"))? + 1;
    let mut deep = 0;
    for (i, c) in data[from..].char_indices() {
        match c {
            '{' => deep += 1,
            '}' if deep == 1 => return Some(&data[from..=from + i]),
            '}' => deep -= 1,
            _ => {}
        }
    }
    None
}

fn remove(s: Shown) {
    server::remove_entity(s.entity);
    s.ember.map(server::remove_entity);
}

/// What a model is drawn like.
struct Drawn {
    model: &'static str,
    turns: i64,
    size: f64,
    /// How much light of blocks falls on it.
    glow: i32,
}

impl Plume {
    pub fn is_empty(&self) -> bool {
        self.lumps.is_empty()
    }

    /// `much` more lumps are to come. Those that are whole are made by `way`.
    pub fn more(&mut self, now: u64, much: f64, mut way: impl FnMut() -> Way) {
        self.due += much;
        while self.due >= 1.0 {
            self.due -= 1.0;
            self.made += 1;
            self.lumps.push(Lump { n: self.made, way: way(), born: now, next: now, hops: 0, at: [0.0; 3], size: 0.0, shown: Vec::new() });
        }
    }

    /// Who is to see it: everybody in a group with those near them.
    fn gather(&mut self, crater: &Location, players: &[Player]) {
        for g in &mut self.groups {
            g.who.clear();
        }
        for p in players {
            let l = &p.location;
            let off = (l.x - crater.x).hypot(l.z - crater.z);
            if off > SEEN || l.dimension != crater.dimension {
                continue;
            }
            // (They stay with those they are with.)
            let g = match self.groups.iter().position(|g| g.middle.distance(l) < if g.who.is_empty() { LEAVE } else { JOIN }) {
                Some(n) => &mut self.groups[n],
                None => {
                    self.named += 1;
                    self.groups.push(Group { id: self.named, middle: *l, who: Vec::new(), far: off > NEAR });
                    self.groups.last_mut().unwrap()
                }
            };
            g.who.push(p.uuid.clone());
        }
        self.groups.retain(|g| !g.who.is_empty());
    }

    /// Puts a model up so that a group sees it at a place.
    fn put(items: &mut HashMap<&'static str, String>, g: &Group, at: [f64; 3], d: &Drawn) -> Result<i32, String> {
        let m = &g.middle;
        let way = [at[0] - m.x, at[1] - m.y, at[2] - m.z];
        let part = (REACH / way[0].hypot(way[2]).hypot(way[1])).min(1.0);
        let mut stands = Location { x: m.x + way[0] * part, y: m.y + way[1] * part, z: m.z + way[2] * part, yaw: 0.0, pitch: 0.0, ..*m };
        if part < 1.0 {
            let b = stands.block();
            if !server::is_loaded(b) {
                stands = Location { yaw: 0.0, pitch: 0.0, ..*m };
            } else if let Some(ground) = server::highest_block(b.dimension, b.x, b.z) {
                // (Bedrock draws it as light as it is there, so never inside a hill.)
                stands.y = stands.y.max(ground as f64 + 2.0);
            }
        }
        let item = match items.get(d.model) {
            Some(i) => i,
            None => {
                let id = server::spawn_model(d.model, stands, ModelPose::new(0.0, 0.0))?;
                let data = server::entity_data(id);
                server::remove_entity(id);
                let found = data.as_deref().and_then(item).ok_or("a model has no item")?.to_string();
                items.entry(d.model).or_insert(found)
            }
        };
        let (sin, cos) = (d.turns as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
        let size = d.size;
        let data = format!(
            "{{view_range:64f,brightness:{{sky:15,block:{}}},{item},transformation:{{translation:[{:.2}f,{:.2}f,{:.2}f],left_rotation:[0f,{sin:.4}f,0f,{cos:.4}f],scale:[{size:.2}f,{size:.2}f,{size:.2}f],right_rotation:[0f,0f,0f,1f]}}}}",
            d.glow,
            at[0] - stands.x,
            at[1] - stands.y,
            at[2] - stands.z
        );
        let id = server::spawn_entity("minecraft:item_display", stands, Some(&data))?;
        let _ = server::set_saved(id, false);
        let _ = server::set_seen_by(id, Some(&g.who));
        Ok(id)
    }

    /// Goes on with all of it. `wind`: blocks a tick.
    pub fn beat(&mut self, now: u64, crater: Location, wind: (f64, f64), players: &[Player]) {
        self.crumbs.retain(|(since, id)| {
            let stays = now < since + CRUMBS;
            if !stays {
                server::remove_entity(*id);
            }
            stays
        });
        if self.lumps.is_empty() {
            return;
        }
        self.gather(&crater, players);
        let dark = (13500..22500).contains(&(server::time_of_day() % 24000));
        // Many groups: what they see moves on less often.
        let share = 2 * (1 + self.groups.len() as u64 / 4);
        let crowded = self.groups.len() > 3;
        for l in &mut self.lumps {
            if l.next > now {
                continue;
            }
            let age = (now - l.born) as f64;
            if age >= l.way.lasts() {
                l.shown.drain(..).for_each(remove);
                l.next = u64::MAX;
                continue;
            }
            // (Not all at once.)
            let every = if age < l.way.climbs { CLIMBS } else { SPREADS };
            l.next = now + if l.hops == 0 { 4 * (1 + l.n as u64 % 3) } else { every };
            let to = l.way.at(age, wind);
            // Blocks keep to the grid.
            let to = [crater.x + to[0], crater.y + to[1], crater.z + to[2]].map(|v| v.floor() + 0.5);
            // (No two of one size, or sides that lie in one another would flicker.)
            let size = l.way.size_at(age) * (0.9 + 0.2 * (l.n as f64 * 0.618).fract());
            let looks = l.way.look(age);
            let (up, was, had) = (to[1] - crater.y, l.at, l.size);
            // The lava lights it from below.
            let low = (1.0 - up / 70.0).max(0.0);
            let glow = if l.way.steam { 0 } else { ((15.0 * low) as i32).max(if dark { 4 } else { 0 }) };
            for g in &self.groups {
                let far = g.far || crowded;
                let old = l.shown.iter().position(|s| s.group == g.id);
                if far && (l.n % 2 == 1 && !l.way.steam || old.is_some() && !l.hops.is_multiple_of(share)) {
                    continue;
                }
                let size = size * if far && !l.way.steam { 1.4 } else { 1.0 };
                let Ok(entity) = Self::put(&mut self.items, g, to, &Drawn { model: looks[(l.n % 4) as usize], turns: l.n / 4 % 4, size, glow }) else { continue };
                let hot = !l.way.steam && if low > 0.0 { l.n % 4 < 2 } else { dark && (l.n % 4 == 0 || l.n % 6 == 1) };
                let ember = hot.then(|| Self::put(&mut self.items, g, to, &Drawn { model: EMBERS[(l.n % 3) as usize], turns: l.n % 4, size, glow: 15 }).ok()).flatten();
                if let Some(i) = old {
                    remove(l.shown.swap_remove(i));
                    if !far
                        && !l.way.steam
                        && l.n % 2 == 0
                        && let Ok(c) = Self::put(&mut self.items, g, was, &Drawn { model: BURST[(l.n / 2 % 2) as usize], turns: l.hops as i64 % 4, size: had, glow })
                    {
                        self.crumbs.push((now, c));
                    }
                }
                l.shown.push(Shown { group: g.id, entity, ember });
            }
            // Those who are no longer there, or somewhere else.
            for i in (0..l.shown.len()).rev() {
                if self.groups.iter().all(|g| g.id != l.shown[i].group) {
                    remove(l.shown.swap_remove(i));
                }
            }
            (l.at, l.size) = (to, size);
            l.hops += 1;
        }
        self.lumps.retain(|l| l.next != u64::MAX);
    }

    pub fn clear(&mut self) {
        self.lumps.drain(..).flat_map(|l| l.shown).for_each(remove);
        self.crumbs.drain(..).for_each(|c| _ = server::remove_entity(c.1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(rng: &mut Rng) -> Way {
        Way { out: 7.0, wide: 60.0, size: 4.0, ..Way::new(false, 125.0, 170.0, 320.0, rng) }
    }

    #[test]
    fn it_climbs_and_then_spreads() {
        let mut rng = Rng::new(3);
        let w = way(&mut rng);
        let far = |a: f64| {
            let p = w.at(a, (0.0, 0.0));
            (p[0].hypot(p[2]), p[1])
        };
        let mut last = far(0.0);
        for a in 1..w.lasts() as i32 {
            let p = far(a as f64);
            assert!(p.1 >= last.1, "it never sinks");
            assert!((p.0 - last.0).abs() < 1.0 && p.1 - last.1 < 1.0, "it does not jump at {a}");
            last = p;
        }
        assert!(far(60.0).0 < 9.0 && far(170.0).0 < 14.0, "the column is narrow");
        assert!(last.0 > 60.0 && last.1 > 125.0, "{last:?}");
    }

    #[test]
    fn it_gets_less_before_it_is_gone() {
        let w = way(&mut Rng::new(4));
        assert!(w.size_at(w.lasts() - 1.0) < w.size_at(w.lasts() - 100.0) * 0.6);
        assert_eq!((w.look(1.0), w.look(200.0), w.look(480.0)), (SOOT, DARK, ASH));
    }

    #[test]
    fn items_are_found_in_data() {
        assert_eq!(item(r#"{Air:300s,item:{components:{"a:b":{"c:d":1}},id:"x:y"},w:0f}"#), Some(r#"item:{components:{"a:b":{"c:d":1}},id:"x:y"}"#));
        assert_eq!(item("{Air:300s}"), None);
    }
}
