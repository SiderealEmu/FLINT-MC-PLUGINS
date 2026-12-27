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
use std::fmt::Write;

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
const CLIMBS: u64 = 16;
const SPREADS: u64 = 28;
/// What has been up for so long only glides on, so many ticks at a time.
const HOPS: f64 = 90.0;
const GLIDES: u64 = 60;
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
    /// How many ticks it takes to get most of the way to the side, and by how much it grows there.
    pub slow: f64,
    pub swells: f64,
}

impl Way {
    pub fn new(steam: bool, high: f64, climbs: f64, stays: f64, rng: &mut Rng) -> Way {
        Way { high, climbs, out: 0.0, wide: 0.0, stays, size: 1.0, steam, turn: rng.within(0.0, TAU), slow: 110.0, swells: 0.3 }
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
        let spread = 1.0 - (-over / self.slow).exp();
        let far = from + self.wide * spread;
        let turn = self.turn + up * 1.6;
        // The wind takes hold of it higher up.
        let blown = age * up * 0.6;
        [turn.cos() * far + wind.0 * blown, self.high * up + 5.0 * spread, turn.sin() * far + wind.1 * blown]
    }

    fn size_at(&self, age: f64) -> f64 {
        let up = (age / self.climbs).min(1.0);
        let spread = 1.0 - (-(age - self.climbs).max(0.0) / self.slow).exp();
        // It gets less before it is gone.
        let left = ((self.lasts() - age) / 70.0).clamp(0.3, 1.0);
        self.size * (0.72 + 0.38 * up + self.swells * spread) * left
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
    /// Where the entity itself is, and what it is a model of.
    stands: [f64; 3],
    model: &'static str,
    /// It has been told its place a second time, and may glide.
    settled: bool,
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

pub struct Group {
    pub id: u32,
    middle: Location,
    who: Vec<String>,
    pub far: bool,
    /// The height of the crater.
    crater: f64,
}

/// What is farther off than the first of these is drawn nearer, and as much smaller, but never nearer than what is in
/// front of it: it looks the same, and the haze at the end of what a player's game shows does not swallow it. All of it
/// is less than the sum of both away.
const CLEAR: f64 = 90.0;
const HAZE: f64 = 60.0;

impl Group {
    /// Where something is drawn for them, and by how much smaller.
    fn drawn(&self, at: [f64; 3]) -> ([f64; 3], f64) {
        let m = [self.middle.x, self.middle.y, self.middle.z];
        let way = [0, 1, 2].map(|i| at[i] - m[i]);
        let far = way[0].hypot(way[1]).hypot(way[2]);
        // (Below the rim the mountain may be in front of it.)
        if far <= CLEAR || at[1] < self.crater + 14.0 {
            return (at, 1.0);
        }
        let part = (CLEAR + HAZE * (1.0 - (-(far - CLEAR) / 250.0).exp())) / far;
        ([0, 1, 2].map(|i| m[i] + way[i] * part), part)
    }

    /// Has a model they see glide on to a place, which it reaches in so many ticks.
    /// (`turn`: only if it turns on its way.)
    pub fn glide(&self, entity: i32, at: [f64; 3], stands: [f64; 3], turn: Option<[f64; 4]>, size: f64, ticks: u64) {
        let (at, part) = self.drawn(at);
        let _ = server::merge_entity_data(entity, &glides(at, stands, turn, size * part, ticks));
    }
}

#[derive(Default)]
pub struct Plume {
    lumps: Vec<Lump>,
    crumbs: Vec<(u64, i32)>,
    pub groups: Vec<Group>,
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
pub struct Drawn {
    pub model: &'static str,
    /// The way it is turned, as a quaternion.
    pub turn: [f64; 4],
    pub size: f64,
    /// How much light of blocks falls on it.
    pub glow: i32,
}

/// So many quarters of a right angle about the upright axis.
fn turned(n: i64) -> [f64; 4] {
    let (sin, cos) = (n as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
    [0.0, sin, 0.0, cos]
}

/// `[1.5f,-2f]`: numbers as entity data, with so many digits after the point at most. (Hundreds of these are written each
/// tick, for which Rust's own way is slow, and each needless digit takes the server time to read.)
fn numbers(out: &mut String, all: &[f64], digits: u32) {
    let one = 10_i64.pow(digits);
    out.push('[');
    for (i, v) in all.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        // (Rounded by hand: that is quicker than `round` here.)
        let n = (v * one as f64 + if *v < 0.0 { -0.5 } else { 0.5 }) as i64;
        if n < 0 {
            out.push('-');
        }
        let (mut whole, mut rest) = (n.unsigned_abs() / one as u64, n.unsigned_abs() % one as u64);
        let mut text = [0; 20];
        let mut from = text.len();
        while whole > 0 || from == text.len() {
            from -= 1;
            text[from] = b'0' + (whole % 10) as u8;
            whole /= 10;
        }
        text[from..].iter().for_each(|c| out.push(*c as char));
        let mut place = one as u64 / 10;
        if rest > 0 {
            out.push('.');
        }
        while rest > 0 {
            out.push((b'0' + (rest / place) as u8) as char);
            rest %= place;
            place /= 10;
        }
        out.push('f');
    }
    out.push(']');
}

/// What is in `transformation:{...}` when a model is drawn at a place by an entity that stands elsewhere. Without `turn` it
/// stays turned as it is. (A new one has to be told its `right_rotation` as well, which never changes.)
fn transformation(out: &mut String, at: [f64; 3], stands: [f64; 3], turn: Option<[f64; 4]>, size: f64) {
    out.push_str("translation:");
    numbers(out, &[0, 1, 2].map(|i| at[i] - stands[i]), 2);
    out.push_str(",scale:");
    numbers(out, &[size; 3], 2);
    if let Some(turn) = turn {
        out.push_str(",left_rotation:");
        numbers(out, &turn, 4);
    }
}

/// Entity data by which a model that is there glides on, in so many ticks from now.
fn glides(at: [f64; 3], stands: [f64; 3], turn: Option<[f64; 4]>, size: f64, ticks: u64) -> String {
    let mut out = String::with_capacity(192);
    let _ = write!(out, "{{start_interpolation:0,interpolation_duration:{ticks},transformation:{{");
    transformation(&mut out, at, stands, turn, size);
    out.push_str("}}");
    out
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
                    self.groups.push(Group { id: self.named, middle: *l, who: Vec::new(), far: off > NEAR, crater: crater.y });
                    self.groups.last_mut().unwrap()
                }
            };
            g.who.push(p.uuid.clone());
        }
        self.groups.retain(|g| !g.who.is_empty());
    }

    /// Puts a model up so that a group sees it at a place.
    fn put(items: &mut HashMap<&'static str, String>, g: &Group, at: [f64; 3], d: &Drawn) -> Result<(i32, [f64; 3]), String> {
        let m = &g.middle;
        let (at, part) = g.drawn(at);
        let size = d.size * part;
        let way = [at[0] - m.x, at[1] - m.y, at[2] - m.z];
        let part = (REACH / way[0].hypot(way[2]).hypot(way[1])).min(1.0);
        let mut stands = Location { x: m.x + way[0] * part, y: m.y + way[1] * part, z: m.z + way[2] * part, yaw: 0.0, pitch: 0.0, ..*m };
        if !server::is_loaded(stands.block()) {
            stands = Location { yaw: 0.0, pitch: 0.0, ..*m };
        }
        // Bedrock draws it as light as it is where its own entity stands, half the size of the model below the display.
        // In the ground that is black.
        let b = stands.block();
        if let Some(ground) = server::highest_block(b.dimension, b.x, b.z) {
            stands.y = stands.y.max(ground as f64 + 2.0 + size / 2.0);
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
        let from = [stands.x, stands.y, stands.z];
        let mut data = format!("{{view_range:64f,brightness:{{sky:15,block:{}}},{item},transformation:{{right_rotation:[0f,0f,0f,1f],", d.glow);
        transformation(&mut data, at, from, Some(d.turn), size);
        data.push_str("}}");
        let id = server::spawn_entity("minecraft:item_display", stands, Some(&data))?;
        let _ = server::set_saved(id, false);
        let _ = server::set_seen_by(id, Some(&g.who));
        Ok((id, from))
    }

    /// The same for the group with this number, for other things than smoke: the entity, and where it stands.
    pub fn show(&mut self, group: usize, at: [f64; 3], d: &Drawn) -> Option<(i32, [f64; 3])> {
        Self::put(&mut self.items, self.groups.get(group)?, at, d).ok()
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
        self.gather(&crater, players);
        if self.lumps.is_empty() {
            return;
        }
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
            let glides = age > l.way.climbs + HOPS;
            let every = if age < l.way.climbs { CLIMBS } else if glides { GLIDES } else { SPREADS };
            l.next = now + if l.hops == 0 { 4 * (1 + l.n as u64 % 3) } else { every };
            // What glides is told where it is to be when it moves on again.
            let then = if glides { (age + every as f64).min(l.way.lasts()) } else { age };
            let to = l.way.at(then, wind);
            // Blocks keep to the grid.
            let to = [crater.x + to[0], crater.y + to[1], crater.z + to[2]].map(|v| v.floor() + 0.5);
            // (No two of one size, or sides that lie in one another would flicker.)
            let size = l.way.size_at(then) * (0.9 + 0.2 * (l.n as f64 * 0.618).fract());
            let looks = l.way.look(age)[(l.n % 4) as usize];
            let (up, was, had) = (to[1] - crater.y, l.at, l.size);
            // The lava lights it from below.
            let low = (1.0 - up / 70.0).max(0.0);
            let glow = if l.way.steam { 0 } else { ((15.0 * low) as i32).max(if dark { 4 } else { 0 }) };
            let (mut settles, mut stays) = (false, false);
            for g in &self.groups {
                let far = g.far || crowded;
                let old = l.shown.iter().position(|s| s.group == g.id);
                if far && (l.n % 2 == 1 && !l.way.steam || !glides && old.is_some() && !l.hops.is_multiple_of(share)) {
                    continue;
                }
                let size = size * if far && !l.way.steam { 1.4 } else { 1.0 };
                if let Some(s) = old.map(|i| &mut l.shown[i]).filter(|s| glides && s.model == looks) {
                    // Bedrock's game takes the second place it hears of for the first way of a model. One it has not drawn
                    // yet would come flying from where its entity stands. So the second is where it is already, at once.
                    let (to, size, every) = if s.settled { (to, size, every) } else { (was.map(|v| v + 0.1), had * if far { 1.4 } else { 1.0 }, 0) };
                    settles |= !s.settled;
                    s.settled = true;
                    g.glide(s.entity, to, s.stands, None, size, every);
                    if let Some(e) = s.ember {
                        g.glide(e, to, s.stands, None, size, every);
                    }
                    continue;
                }
                // (What gets another look stays where it was, and glides on the next time.)
                stays |= glides && l.hops > 0;
                let to = if glides && l.hops > 0 { was } else { to };
                let Ok((entity, stands)) = Self::put(&mut self.items, g, to, &Drawn { model: looks, turn: turned(l.n / 4 % 4), size, glow }) else { continue };
                let hot = !l.way.steam && if low > 0.0 { l.n % 4 < 2 } else { dark && (l.n % 4 == 0 || l.n % 6 == 1) };
                let ember = hot.then(|| Self::put(&mut self.items, g, to, &Drawn { model: EMBERS[(l.n % 3) as usize], turn: turned(l.n % 4), size, glow: 15 }).ok()).flatten().map(|e| e.0);
                if let Some(i) = old {
                    remove(l.shown.swap_remove(i));
                    if !far
                        && !glides
                        && !l.way.steam
                        && l.n % 2 == 0
                        && let Ok((c, _)) = Self::put(&mut self.items, g, was, &Drawn { model: BURST[(l.n / 2 % 2) as usize], turn: turned(l.hops as i64 % 4), size: had, glow })
                    {
                        self.crumbs.push((now, c));
                    }
                }
                l.shown.push(Shown { group: g.id, entity, ember, stands, model: looks, settled: false });
            }
            // Those who are no longer there, or somewhere else.
            for i in (0..l.shown.len()).rev() {
                if self.groups.iter().all(|g| g.id != l.shown[i].group) {
                    remove(l.shown.swap_remove(i));
                }
            }
            if settles {
                // (With the next beat it sets out.)
                l.next = now + 4;
                l.hops += 1;
                continue;
            }
            (l.at, l.size) = (if stays { was } else { to }, size);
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
    fn far_smoke_is_drawn_nearer() {
        let g = Group { id: 1, middle: Location::new(0.0, 60.0, 0.0), who: Vec::new(), far: true, crater: 150.0 };
        let far = |d: f64| {
            let (at, part) = g.drawn([d, 250.0, 0.0]);
            assert!((at[1] - 60.0 - 190.0 * part).abs() < 1e-9 && (at[0] - d * part).abs() < 1e-9, "it is on the same line");
            at[0].hypot(at[1] - 60.0)
        };
        assert!((1..60).all(|i| far(i as f64 * 10.0) > far(i as f64 * 10.0 - 10.0)), "what is behind stays behind");
        assert!(far(600.0) < CLEAR + HAZE);
        assert_eq!(g.drawn([400.0, 120.0, 0.0]), ([400.0, 120.0, 0.0], 1.0));
    }

    #[test]
    fn it_gets_less_before_it_is_gone() {
        let w = way(&mut Rng::new(4));
        assert!(w.size_at(w.lasts() - 1.0) < w.size_at(w.lasts() - 100.0) * 0.6);
        assert_eq!((w.look(1.0), w.look(200.0), w.look(480.0)), (SOOT, DARK, ASH));
    }

    #[test]
    fn numbers_are_written_short() {
        let text = |all: &[f64], digits| {
            let mut out = String::new();
            numbers(&mut out, all, digits);
            out
        };
        assert_eq!(text(&[1.5, -2.0, 0.0, -0.001, 10.05, 120.996], 2), "[1.5f,-2f,0f,0f,10.05f,121f]");
        assert_eq!(text(&[0.70711, -0.00012, 1.0], 4), "[0.7071f,-0.0001f,1f]");
        // They say what Rust's own way says.
        let mut rng = Rng::new(9);
        for _ in 0..20_000 {
            let v = rng.within(-300.0, 300.0);
            for digits in [2, 4] {
                let t = text(&[v], digits);
                assert_eq!(t[1..t.len() - 2].parse::<f32>().unwrap(), format!("{v:.0$}", digits as usize).parse::<f32>().unwrap(), "{v}");
            }
        }
        assert_eq!(glides([1.0, 2.0, 3.0], [0.0, 2.5, 3.0], None, 4.0, 60), "{start_interpolation:0,interpolation_duration:60,transformation:{translation:[1f,-0.5f,0f],scale:[4f,4f,4f]}}");
    }

    #[test]
    fn items_are_found_in_data() {
        assert_eq!(item(r#"{Air:300s,item:{components:{"a:b":{"c:d":1}},id:"x:y"},w:0f}"#), Some(r#"item:{components:{"a:b":{"c:d":1}},id:"x:y"}"#));
        assert_eq!(item("{Air:300s}"), None);
    }
}
