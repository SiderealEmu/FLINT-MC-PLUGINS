//! The smoke over the Hearth. It climbs from the fire and drifts over the land toward the
//! spawn, over the heads of whoever is looking for the fire: who walks against the wind
//! comes to it. It is made of puffs that are in the world as models are, because the game's
//! own smoke is sent to nobody farther than 32 blocks from it, and Bedrock draws it shorter
//! still.

use crate::land::flat;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

const TAG: &str = "saga_smoke";
/// Blocks from one puff to the next, and how far they go in a second.
const GAP: f64 = 2.2;
const SPEED: f64 = 2.4;
/// Ticks between two moves; the games glide in between.
const STRIDE: u64 = 4;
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

/// What a puff looks like after so much of its way: small over the fire, large over the
/// land, and full of holes before it is gone.
fn look(n: i64, s: f64, length: f64) -> &'static str {
    let b = hash(n, 4) < 0.5;
    let pick = |x, y| if b { x } else { y };
    match (s, length - s) {
        (_, ..8.0) => pick("saga:smoke_small_a", "saga:smoke_small_b"),
        (..7.0, _) => pick("saga:smoke_small_a", "saga:smoke_small_b"),
        (_, ..22.0) => pick("saga:smoke_thin_a", "saga:smoke_thin_b"),
        (..18.0, _) => pick("saga:smoke_middle_a", "saga:smoke_middle_b"),
        _ => pick("saga:smoke_large_a", "saga:smoke_large_b"),
    }
}

struct Puff {
    entity: i32,
    look: &'static str,
    y: f64,
    /// The top of the land or the trees under it.
    top: Option<f64>,
}

pub struct Smoke {
    /// How far the first puff there ever was has come.
    gone: f64,
    /// The wind to the spawn first, then those to players who strayed, with who they are.
    strays: Vec<(String, Wind, u32)>,
    next: u32,
    puffs: HashMap<(u32, i64), Puff>,
    /// What is no part of it.
    other: HashSet<i32>,
}

fn top(at: &Location) -> Option<f64> {
    let b = at.block();
    server::is_loaded(b).then(|| server::highest_block(b.dimension, b.x, b.z)).flatten().map(|y| y as f64 + 1.0)
}

fn puff(model: &str, at: Location, n: i64) -> Result<i32, String> {
    let id = server::spawn_model(model, at, ModelPose::new(0.0, (n.rem_euclid(4) * 90) as f32))?;
    if let Err(e) = server::merge_entity_data(id, &format!("{{Tags:[\"{TAG}\"],teleport_duration:{STRIDE},view_range:3.0f}}")) {
        server::remove_entity(id);
        return Err(e);
    }
    // A slow tumble. One that does not turn is smoke all the same.
    let _ = server::spin_model(id, ModelAxis::Y, if n % 2 == 0 { 0.6 } else { -0.6 });
    Ok(id)
}

impl Smoke {
    pub fn new() -> Smoke {
        Smoke { gone: 10_000.0, strays: Vec::new(), next: 1, puffs: HashMap::new(), other: HashSet::new() }
    }

    /// Every beat. `seekers` are looking for the fire; the others only see it if they are near.
    pub fn beat(&mut self, now: u64, fire: Option<Location>, players: &[Player], seekers: &HashSet<String>) {
        let Some(fire) = fire else { return self.clear() };
        if !(now / 2).is_multiple_of(STRIDE / 2) {
            return;
        }
        self.gone += SPEED * STRIDE as f64 / 20.0;
        let round = now / STRIDE;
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
        let mut kept: HashSet<(u32, i64)> = HashSet::new();
        for (id, w) in &winds {
            let length = w.length();
            let first = ((self.gone - length) / GAP).ceil() as i64;
            for n in first..=(self.gone / GAP) as i64 {
                let s = self.gone - n as f64 * GAP;
                let (x, up, z) = drift(w, n, s);
                let at = fire.offset(x, 0.0, z);
                if !there.iter().any(|p| flat(&at, &p.location) < SHOWN) {
                    continue;
                }
                let old = self.puffs.get(&(*id, n));
                // What is under it is looked up now and then, not all at once.
                let under = match old {
                    Some(o) if !(round + n as u64).is_multiple_of(6) => o.top,
                    _ => top(&at),
                };
                let Some(under) = under else { continue };
                let (far, straight) = bend(s);
                let blown = (far / 60.0).min(1.0);
                let rise = fire.y + 4.0 + up;
                let over = under + ABOVE + up - straight;
                let want = (rise + (over - rise) * blown).max(if far > 6.0 { under + 7.0 } else { rise });
                // It goes over a hill in time, but not with a jump.
                let y = old.map_or(want, |o| if far > 0.0 { o.y + (want - o.y).clamp(-0.35, 0.35) } else { want });
                let to = Location { y, yaw: 0.0, pitch: 0.0, ..at };
                let look = look(n, s, length);
                let key = (*id, n);
                match self.puffs.get_mut(&key) {
                    Some(p) if p.look == look => {
                        server::teleport(p.entity, to);
                        (p.y, p.top) = (y, Some(under));
                        kept.insert(key);
                    }
                    _ => {
                        if let Ok(entity) = puff(look, to, n) {
                            if let Some(old) = self.puffs.insert(key, Puff { entity, look, y, top: Some(under) }) {
                                server::remove_entity(old.entity);
                            }
                            kept.insert(key);
                        }
                    }
                }
            }
        }
        // A wind that has turned takes its smoke away bit by bit.
        let turned = |k: &(u32, i64)| winds.iter().all(|(id, _)| *id != k.0);
        let mut hurry = 2;
        for (_, p) in self.puffs.extract_if(|k, _| {
            if kept.contains(k) {
                return false;
            }
            if turned(k) {
                hurry -= 1;
                return hurry >= 0;
            }
            true
        }) {
            server::remove_entity(p.entity);
        }
        if round.is_multiple_of(50) {
            self.sweep(&there);
        }
    }

    /// Under trees nobody sees the sky: there a little of it blows past low down.
    pub fn wisps(&self, fire: &Location, p: &Player, second: u64) {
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
            let _ = server::spawn_particle("minecraft:campfire_cosy_smoke", at, 0, Vec3::new(-dx, 0.15, -dz), 0.07, Some(p.id));
        }
    }

    /// Takes away puffs that the world kept from the time before.
    fn sweep(&mut self, players: &[&Player]) {
        let ours: HashSet<i32> = self.puffs.values().map(|p| p.entity).collect();
        let mut seen = HashSet::new();
        for p in players {
            for e in server::entities_near(p.location, SHOWN + 24.0) {
                if e.kind != "minecraft:item_display" || ours.contains(&e.id) || !seen.insert(e.id) || self.other.contains(&e.id) {
                    continue;
                }
                if server::entity_data(e.id).is_some_and(|d| d.contains(&format!("\"{TAG}\""))) {
                    server::remove_entity(e.id);
                } else {
                    self.other.insert(e.id);
                }
            }
        }
        if self.other.len() > 4000 {
            self.other.clear();
        }
    }

    pub fn clear(&mut self) {
        for (_, p) in self.puffs.drain() {
            server::remove_entity(p.entity);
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
    fn there_are_not_too_many_puffs() {
        assert!(2.0 * SHOWN / GAP + (CLIMB + BEND) / GAP < 86.0);
    }
}
