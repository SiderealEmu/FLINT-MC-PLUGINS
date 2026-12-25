//! The smoke over the Hearth. It climbs from the fire and goes over the land toward the
//! spawn, over the heads of whoever is looking for the fire: who walks against the wind
//! comes to it. It is made of lumps of black blocks, and it moves as blocks would: a lump is
//! here, and then it bursts into crumbs and is there, two blocks on. At night embers glow in
//! it, or nobody would see black smoke in a black sky. (The game's own smoke is
//! sent to nobody farther than 32 blocks from it, and Bedrock draws it shorter still.)

use crate::land::{Watch, flat};
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

const TAG: &str = "saga_smoke";
/// Blocks of its way from one lump to the next.
const GAP: f64 = 2.5;
/// Ticks between two looks at it.
const STRIDE: u64 = 4;
/// After how many of those a lump goes on, and how far. Not all of them do it at once.
const REST: u64 = 4;
const HOP: f64 = 2.0;
/// How far it climbs straight up, and over how much of its way it then bends over.
const CLIMB: f64 = 14.0;
const BEND: f64 = 26.0;
/// How far from a player it is shown.
const SHOWN: f64 = 72.0;
/// How far one may stray from under it before it blows somewhere else, to them.
const STRAY: f64 = 34.0;
/// How far it goes on past the one it blows to.
const PAST: f64 = 44.0;
/// How far it drifts when nobody is looking for the fire.
const SHORT: f64 = 60.0;
/// How high above the trees it drifts, far from the fire.
const ABOVE: f64 = 13.0;

/// So many lumps go on at each look, however slow the server is.
const FEW: usize = 6;
/// If more than this have to, they leave no crumbs. (One player's smoke has some 60 in all.)
const MANY: usize = 70;

/// So many smokes are gone through at each look.
const AT_ONCE: usize = 6;

/// How much of a smoke there is in a crowd: how far from a player it is shown, and which lumps,
/// one in so many. All lumps are entities, which cost a server and the players' games something
/// even while they rest: some 60 for a player who is alone.
const THICK: [(f64, i64); 3] = [(SHOWN, 1), (56.0, 1), (56.0, 2)];

/// Which of those it is next, by how many lumps there are. (Thinner from 500 and 700 on. What
/// is left then is well above what makes it thicker again, so that it does not go back and forth.)
fn thickness(lumps: usize, is: usize) -> usize {
    match is {
        0 if lumps > 500 => 1,
        1 if lumps > 700 => 2,
        1 if lumps < 340 => 0,
        2 if lumps < 280 => 1,
        _ => is,
    }
}

/// Which way it blows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wind {
    x: f64,
    z: f64,
    /// How far over the land it goes.
    reach: f64,
}

impl Wind {
    fn to(fire: &Location, l: &Location, past: f64) -> Wind {
        let d = flat(fire, l);
        let (x, z) = if d < 1.0 { (1.0, 0.0) } else { ((l.x - fire.x) / d, (l.z - fire.z) / d) };
        Wind { x, z, reach: d + past }
    }

    /// How far a place is from under the smoke.
    fn off(&self, fire: &Location, l: &Location) -> f64 {
        let (dx, dz) = (l.x - fire.x, l.z - fire.z);
        let along = (dx * self.x + dz * self.z).clamp(0.0, self.reach);
        (dx - self.x * along).hypot(dz - self.z * along)
    }

    fn length(&self) -> f64 {
        self.reach + CLIMB + BEND / 2.0
    }
}

/// After so much of its way: how far from the fire a puff is over the land, and how high.
fn bend(s: f64) -> (f64, f64) {
    let u = (s - CLIMB).clamp(0.0, BEND);
    let far = u * u / (2.0 * BEND);
    (far + (s - CLIMB - BEND).max(0.0), s.min(CLIMB) + u - far)
}

/// A number from 0 to 1 that always is the same for the same puff.
fn hash(n: i64, salt: u64) -> f64 {
    let mut x = (n as u64 ^ salt.rotate_left(40)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (x >> 40) as f64 / (1u64 << 24) as f64
}

/// Where puff `n` is after so much of its way, from the fire: over the land and up.
fn drift(w: &Wind, n: i64, s: f64) -> (f64, f64, f64) {
    let (far, up) = bend(s);
    // It widens, and winds a little.
    let wide = 0.5 + 3.2 * (far / 40.0).min(1.0) + 0.05 * s.min(CLIMB);
    let side = (s / 15.0).sin() * 3.0 * (far / 30.0).min(1.0) + (hash(n, 1) - 0.5) * 2.0 * wide;
    let turn = s / 5.0 + hash(n, 2);
    let swirl = 0.5 * (1.0 - (far / 10.0).min(1.0));
    (w.x * far - w.z * side + turn.cos() * swirl, up + (hash(n, 3) - 0.5) * wide, w.z * far + w.x * side + turn.sin() * swirl)
}

/// How far lump `n` has come after so many looks: it goes from place to place.
fn come(round: u64, n: i64) -> f64 {
    ((round as i64 + n * 7).div_euclid(REST as i64)) as f64 * HOP - n as f64 * GAP - (n * 7) as f64 / REST as f64 * HOP
}

/// What a lump looks like after so much of its way: small over the fire, large over the
/// land, and small again before it is gone.
fn look(n: i64, s: f64, length: f64) -> &'static str {
    macro_rules! of {
        ($shape:literal, $side:literal) => {
            [concat!("saga:smoke_", $shape, "_a_", $side), concat!("saga:smoke_", $shape, "_b_", $side), concat!("saga:smoke_", $shape, "_c_", $side), concat!("saga:smoke_", $shape, "_d_", $side)]
        };
    }
    let four = match (s, length - s) {
        (_, ..10.0) => of!("small", "ash"),
        (..7.0, _) => of!("small", "soot"),
        (_, ..26.0) => of!("middle", "ash"),
        (..20.0, _) => of!("middle", "soot"),
        _ => of!("large", "dark"),
    };
    four[n.rem_euclid(4) as usize]
}

/// The embers that fly with lump `n` at night: close to the fire with each, farther on with
/// every other.
fn embers(n: i64, s: f64, every: i64) -> Option<&'static str> {
    let three = ["saga:smoke_embers_a_ember", "saga:smoke_embers_b_ember", "saga:smoke_embers_c_ember"];
    (s < 30.0 && every == 1 || n % (2 * every) == 0).then(|| three[n.rem_euclid(3) as usize])
}

/// Which part of the way of the smoke somebody at a place could see, as the least and the most of it.
fn span(w: &Wind, fire: &Location, l: &Location) -> Option<(f64, f64)> {
    let along = ((l.x - fire.x) * w.x + (l.z - fire.z) * w.z).clamp(0.0, w.reach);
    // (It strays from its middle by some blocks, and climbs before it goes anywhere.)
    (w.off(fire, l) < SHOWN + 10.0).then(|| (along - SHOWN - 10.0, along + SHOWN + 10.0 + CLIMB + BEND))
}

/// The first smoke somebody at a place is under, or the one to the spawn.
fn under(winds: &[(u32, Wind)], fire: &Location, l: &Location) -> u32 {
    winds.iter().find(|(_, w)| w.off(fire, l) < STRAY).map_or(0, |w| w.0)
}

/// A lump that has to go on, or to appear.
struct Hop {
    key: (u32, i64),
    s: f64,
    length: f64,
    to: Location,
    cell: (i32, i32, i32),
    y: f64,
    top: f64,
    /// For how many looks it has been where it is; the most there is if it is new.
    waited: u64,
}

struct Puff {
    entity: i32,
    ember: Option<i32>,
    at: (i32, i32, i32),
    y: f64,
    /// The top of the land or the trees under it.
    top: Option<f64>,
    /// The look at which it came here.
    since: u64,
}

pub struct Smoke {
    /// The wind to the spawn first, then those to players who strayed, with who they are.
    strays: Vec<(String, Wind, u32)>,
    next: u32,
    puffs: HashMap<(u32, i64), Puff>,
    /// What is left where a lump has just been, and since when.
    crumbs: Vec<(u64, i32)>,
    /// What is no part of it.
    other: HashSet<i32>,
    /// Which of `THICK` it is now.
    thick: usize,
    /// How high the land and its trees are, by squares of four blocks, and when that was looked up.
    tops: HashMap<(i32, i32), (u64, Option<f64>)>,
    /// Where is still to be looked for what the world kept, one place at each look.
    unswept: Vec<crowd::Ball>,
    moulds: Moulds,
}

fn top(at: &Location) -> Option<f64> {
    let b = at.block();
    server::is_loaded(b).then(|| server::highest_block(b.dimension, b.x, b.z)).flatten().map(|y| y as f64 + 1.0)
}

impl Puff {
    fn remove(&self) {
        server::remove_entity(self.entity);
        self.ember.map(server::remove_entity);
    }
}

/// `key:{...}` out of an entity's data, or nothing if it is not there.
fn part<'d>(data: &'d str, key: &str) -> Option<&'d str> {
    let from = data.find(&format!(",{key}:{{"))? + 1;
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

/// The data of the lumps there were, by model and quarter turn. To put up a model and then change
/// its data costs a server half as much again as to put it up with all of them at once, and
/// this is done some hundred times a second.
#[derive(Default)]
struct Moulds(HashMap<(&'static str, i64), String>);

impl Moulds {
    fn puff(&mut self, model: &'static str, at: Location, n: i64, glows: bool) -> Result<i32, String> {
        let turn = n.rem_euclid(4);
        if let Some(data) = self.0.get(&(model, turn)) {
            let id = server::spawn_entity("minecraft:item_display", at, Some(data))?;
            let _ = server::set_saved(id, false);
            return Ok(id);
        }
        let id = server::spawn_model(model, at, ModelPose::new(0.0, (turn * 90) as f32))?;
        let light = if glows { ",brightness:{sky:15,block:15}" } else { "" };
        let more = format!("Tags:[\"{TAG}\"],view_range:3.0f{light}");
        if let Some(d) = server::entity_data(id)
            && let (Some(item), Some(turned)) = (part(&d, "item"), part(&d, "transformation"))
        {
            self.0.insert((model, turn), format!("{{{more},{item},{turned}}}"));
        }
        if let Err(e) = server::merge_entity_data(id, &format!("{{{more}}}")) {
            server::remove_entity(id);
            return Err(e);
        }
        let _ = server::set_saved(id, false);
        Ok(id)
    }
}

impl Smoke {
    pub fn new() -> Smoke {
        Smoke { crumbs: Vec::new(), strays: Vec::new(), next: 1, puffs: HashMap::new(), other: HashSet::new(), unswept: Vec::new(), thick: 0, tops: HashMap::new(), moulds: Moulds::default() }
    }

    /// Whether something happens to it in this tick.
    pub fn due(now: u64) -> bool {
        (now / 2).is_multiple_of(STRIDE / 2)
    }

    /// Every beat. `seekers` are looking for the fire; the others only see it if they are near.
    pub fn beat(&mut self, now: u64, fire: Option<Location>, players: &[Player], seekers: &HashSet<String>, dark: bool) {
        let Some(fire) = fire else { return self.clear() };
        if !Smoke::due(now) {
            return;
        }
        let round = now / STRIDE;
        let watch = Watch::start();
        self.crumbs.retain(|(since, id)| {
            if now < since + 6 {
                return true;
            }
            server::remove_entity(*id);
            false
        });
        let there: Vec<&Player> = players.iter().filter(|p| p.location.dimension == fire.dimension).collect();
        let seeking: Vec<&&Player> = there.iter().filter(|p| seekers.contains(&p.uuid)).collect();
        let spawn = server::spawn_location();
        let mut home = Wind::to(&fire, &spawn, PAST);
        if seeking.is_empty() {
            home.reach = SHORT;
        }
        // Whoever is not under it gets a wind of their own.
        self.strays.retain(|(who, w, _)| seeking.iter().any(|p| p.uuid == *who && w.off(&fire, &p.location) < STRAY && home.off(&fire, &p.location) > STRAY * 0.6));
        for p in &seeking {
            let l = &p.location;
            if home.off(&fire, l) >= STRAY && self.strays.iter().all(|(_, w, _)| w.off(&fire, l) >= STRAY) {
                self.strays.push((p.uuid.clone(), Wind::to(&fire, l, PAST), self.next));
                self.next += 1;
            }
        }
        let winds: Vec<(u32, Wind)> = std::iter::once((0, home)).chain(self.strays.iter().map(|s| (s.2, s.1))).collect();
        // With many of them only some are gone through at each look: their lumps rest longer.
        let share = 1 + (winds.len() / AT_ONCE) as u64;
        self.thick = thickness(self.puffs.len(), self.thick);
        let (shown, every) = THICK[self.thick];
        let turn = |id: u32| (round + id as u64).is_multiple_of(share);
        let mut kept: HashSet<(u32, i64)> = HashSet::new();
        let mut hops: Vec<Hop> = Vec::new();
        for (id, w) in winds.iter().filter(|w| turn(w.0)) {
            let length = w.length();
            // In a crowd everybody is shown only the one they are under, and not all that pass by.
            let shown_to: Vec<&Player> = there.iter().copied().filter(|p| self.thick == 0 || under(&winds, &fire, &p.location) == *id).collect();
            let spans: Vec<(f64, f64)> = shown_to.iter().filter_map(|p| span(w, &fire, &p.location)).collect();
            // One comes after the other at `GAP` and an offset of its own.
            let each = GAP;
            let newest = (round as f64 * HOP / REST as f64 / each).ceil() as i64 + 1;
            for n in newest - (length / each) as i64 - 3..=newest {
                let s = come(round, n);
                if n % every != 0 || !(0.0..length).contains(&s) || !spans.iter().any(|(a, b)| (*a..=*b).contains(&s)) {
                    continue;
                }
                let (x, up, z) = drift(w, n, s);
                let at = fire.offset(x, 0.0, z);
                if !shown_to.iter().any(|p| flat(&at, &p.location) < shown) {
                    continue;
                }
                let old = self.puffs.get(&(*id, n));
                // What is under it is looked up now and then, not all at once.
                let under = match old {
                    Some(o) if !(round / share + n as u64).is_multiple_of(6) => o.top,
                    // (Those that are still to come ask for the same land again and again.)
                    _ => {
                        let cell = (at.x.floor() as i32 >> 2, at.z.floor() as i32 >> 2);
                        match self.tops.get(&cell).filter(|t| t.0 + 24 > round) {
                            Some(t) => t.1,
                            None => {
                                let y = top(&at);
                                self.tops.insert(cell, (round, y));
                                y
                            }
                        }
                    }
                };
                let Some(under) = under else { continue };
                let (far, straight) = bend(s);
                let blown = (far / 60.0).min(1.0);
                let rise = fire.y + 4.0 + up;
                let over = under + ABOVE + up - straight;
                let want = (rise + (over - rise) * blown).max(if far > 6.0 { under + 7.0 } else { rise });
                // It goes over a hill in time.
                let y = old.map_or(want, |o| if far > 0.0 { o.y + (want - o.y).clamp(-0.35 * share as f64, 0.35 * share as f64) } else { want });
                // Blocks keep to the grid.
                let cell = (at.x.floor() as i32, y.round() as i32, at.z.floor() as i32);
                let key = (*id, n);
                kept.insert(key);
                // (New ones first, or whoever comes into a crowd would never see any.)
                let mut waited = u64::MAX;
                if let Some(p) = self.puffs.get_mut(&key) {
                    (p.y, p.top) = (y, Some(under));
                    waited = round.saturating_sub(p.since);
                    // One whose turn it was, and that had to wait, goes as soon as it can.
                    if (round as i64 + n * 7).rem_euclid(REST as i64) != 0 && waited <= REST || p.at == cell {
                        continue;
                    }
                }
                let to = Location { x: cell.0 as f64 + 0.5, y: cell.1 as f64 + 0.5, z: cell.2 as f64 + 0.5, yaw: 0.0, pitch: 0.0, ..at };
                hops.push(Hop { key, s, length, to, cell, y, top: under, waited });
            }
        }
        // Many players who are lost in different places have a smoke each, and all of that is too
        // much for a server: what is new appears, whatever waited longest goes on, and the rest when there is time.
        hops.sort_by_key(|h| std::cmp::Reverse(h.waited));
        let crowded = hops.len() > MANY;
        for (done, h) in hops.iter().enumerate() {
            if done >= FEW && watch.is_over() {
                break;
            }
            self.hop(h, now, round, dark, !crowded);
        }
        // A wind that has turned takes its smoke away bit by bit.
        let turned = |k: &(u32, i64)| winds.iter().all(|(id, _)| *id != k.0);
        // (Of many at once more, or they would pile up.)
        let mut hurry = (self.puffs.keys().filter(|k| turned(k)).count() / 40).max(2) as i32;
        for (_, p) in self.puffs.extract_if(|k, _| {
            if kept.contains(k) || !turn(k.0) && !turned(k) {
                return false;
            }
            if turned(k) {
                hurry -= 1;
                return hurry >= 0;
            }
            true
        }) {
            p.remove();
        }
        if round.is_multiple_of(50) {
            self.tops.retain(|_, t| t.0 + 24 > round);
            let places: Vec<Location> = there.iter().map(|p| p.location).collect();
            self.unswept = crowd::balls(&places, SHOWN + 24.0);
        }
        if let Some(b) = self.unswept.pop() {
            self.sweep(&b);
        }
    }

    /// Takes a lump to its next place. `bursts`: it leaves crumbs behind.
    fn hop(&mut self, h: &Hop, now: u64, round: u64, dark: bool, bursts: bool) {
        let n = h.key.1;
        let Ok(entity) = self.moulds.puff(look(n, h.s, h.length), h.to, n, false) else { return };
        let ember = embers(n, h.s, THICK[self.thick].1).filter(|_| dark).and_then(|m| self.moulds.puff(m, h.to, n, true).ok());
        let Some(old) = self.puffs.insert(h.key, Puff { entity, ember, at: h.cell, y: h.y, top: Some(h.top), since: round }) else { return };
        old.remove();
        if bursts {
            let was = Location { x: old.at.0 as f64 + 0.5, y: old.at.1 as f64 + 0.5, z: old.at.2 as f64 + 0.5, ..h.to };
            if let Ok(c) = self.moulds.puff(if n % 2 == 0 { "saga:smoke_crumbs_a_dark" } else { "saga:smoke_crumbs_b_dark" }, was, n / 2, false) {
                self.crumbs.push((now, c));
            }
        }
    }

    /// Under trees nobody sees the sky: there a little of it blows past low down.
    pub fn wisps(&self, fire: &Location, p: &Player, second: u64, dark: bool) {
        let d = flat(fire, &p.location);
        if d < 12.0 || p.location.dimension != fire.dimension {
            return;
        }
        let (dx, dz) = ((fire.x - p.location.x) / d, (fire.z - p.location.z) / d);
        for k in 0..3 {
            let n = second as i64 * 3 + k;
            let (ahead, side) = (5.0 + 9.0 * hash(n, 5), 7.0 * (hash(n, 6) - 0.5));
            let at = p.location.offset(dx * ahead - dz * side, 1.2 + 1.6 * hash(n, 7), dz * ahead + dx * side);
            // (With a count of 0 the spread is the way it flies.)
            let kind = if dark && k == 0 { "minecraft:small_flame" } else { "minecraft:large_smoke" };
            let _ = server::spawn_particle(kind, at, 0, Vec3::new(-dx, 0.15, -dz), 0.07, Some(p.id));
        }
    }

    /// Takes away puffs that the world kept from the time before.
    fn sweep(&mut self, b: &crowd::Ball) {
        let ours: HashSet<i32> = self.puffs.values().flat_map(|p| std::iter::once(p.entity).chain(p.ember)).chain(self.crumbs.iter().map(|c| c.1)).collect();
        for e in server::entities_near(b.middle, b.radius) {
            if e.kind != "minecraft:item_display" || ours.contains(&e.id) || self.other.contains(&e.id) {
                continue;
            }
            if server::entity_data(e.id).is_some_and(|d| d.contains(&format!("\"{TAG}\""))) {
                server::remove_entity(e.id);
            } else {
                self.other.insert(e.id);
            }
        }
        if self.other.len() > 4000 {
            self.other.clear();
        }
    }

    pub fn clear(&mut self) {
        for (_, p) in self.puffs.drain() {
            p.remove();
        }
        for (_, id) in self.crumbs.drain(..) {
            server::remove_entity(id);
        }
        self.strays.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, z: f64) -> Location {
        Location::in_dimension(Dimension::Overworld, x, 64.0, z)
    }

    #[test]
    fn it_climbs_first_and_then_blows_to_the_spawn() {
        let w = Wind::to(&at(0.0, 0.0), &at(300.0, 0.0), PAST);
        assert_eq!(bend(CLIMB), (0.0, CLIMB));
        let mut last = (0.0, 0.0);
        for k in 1..=(w.length() as i32) {
            let b = bend(k as f64);
            assert!(b.0 >= last.0 && b.1 >= last.1, "it never goes back");
            // No faster at one place than at another.
            assert!((b.0 - last.0).hypot(b.1 - last.1) <= 1.001);
            last = b;
        }
        assert!((last.0 - w.reach).abs() < 1.5);
        let (x, _, z) = drift(&w, 7, CLIMB + BEND / 2.0 + 300.0);
        assert!((x - 300.0).abs() < 1.0 && z.abs() < 8.0, "{x} {z}");
    }

    #[test]
    fn whoever_strays_is_known() {
        let w = Wind::to(&at(0.0, 0.0), &at(200.0, 0.0), PAST);
        assert!(w.off(&at(0.0, 0.0), &at(100.0, 10.0)) < STRAY);
        assert!(w.off(&at(0.0, 0.0), &at(100.0, 90.0)) > STRAY);
        assert!(w.off(&at(0.0, 0.0), &at(-90.0, 0.0)) > STRAY, "behind the fire");
        // One who gets a wind of their own is under it.
        let l = at(-90.0, 40.0);
        assert!(Wind::to(&at(0.0, 0.0), &l, PAST).off(&at(0.0, 0.0), &l) < 0.01);
    }

    #[test]
    fn parts_of_data_are_found() {
        let data = r#"{Air:300s,glow_color_override:-1,item:{components:{"a:b":{"c:d":1}},count:1,id:"x:y"},item_display:"none",transformation:{scale:[1.0f,1.0f,1.0f]},width:0.0f}"#;
        assert_eq!(part(data, "item"), Some(r#"item:{components:{"a:b":{"c:d":1}},count:1,id:"x:y"}"#));
        assert_eq!(part(data, "transformation"), Some("transformation:{scale:[1.0f,1.0f,1.0f]}"));
        assert_eq!(part(data, "brightness"), None);
        assert_eq!(part("{Air:300s,item:{", "item"), None);
    }

    #[test]
    fn whoever_is_near_sees_all_of_it() {
        let (fire, w) = (at(0.0, 0.0), Wind::to(&at(0.0, 0.0), &at(300.0, 0.0), PAST));
        for l in [at(0.0, 5.0), at(-60.0, 0.0), at(150.0, 60.0), at(300.0, 0.0), at(390.0, 20.0), at(150.0, 200.0)] {
            for k in 0..(w.length() as i64 * 2) {
                let (x, _, z) = drift(&w, k, k as f64 / 2.0);
                if flat(&fire.offset(x, 0.0, z), &l) < SHOWN {
                    let (a, b) = span(&w, &fire, &l).unwrap();
                    assert!((a..=b).contains(&(k as f64 / 2.0)), "{} {} at {}", l.x, l.z, k / 2);
                }
            }
        }
        assert!(span(&w, &fire, &at(150.0, 200.0)).is_none());
    }

    #[test]
    fn there_are_not_too_many_puffs() {
        assert!(2.0 * SHOWN / GAP + (CLIMB + BEND) / GAP < 86.0);
        // However many there are, it settles.
        for all in 1..3000 {
            let lumps = |is: usize| (all as f64 * THICK[is].0 / SHOWN) as usize / THICK[is].1 as usize;
            let mut is = 0;
            for _ in 0..4 {
                is = thickness(lumps(is), is);
            }
            assert_eq!(thickness(lumps(is), is), is, "{all}");
        }
        assert_eq!((thickness(60, 0), thickness(480, 0)), (0, 0));
    }
}
