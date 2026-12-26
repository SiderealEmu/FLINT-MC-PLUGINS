//! What a volcano throws high into the air: clots of lava, and now and then a rock as large as a house. They are models
//! that glide along their arc, put up in the way of the smoke, so that they are seen from as far as that.

use crate::rng::Rng;
use crate::smoke::{Drawn, Plume};
use flint_plugin::prelude::*;

/// What falls gets faster by so much each tick. (Less than the game's own things: they are large.)
const FALLS: f64 = 0.036;
/// It glides so many ticks at a time, and comes down in the last of them.
const STEP: u64 = 8;
/// Not more clots than this are in the air.
const MOST: usize = 160;
/// How long the smoke behind a rock is there.
const TRAIL: u64 = 36;

const CLOTS: [&str; 3] = ["caldera:smoke_clot_a_ember", "caldera:smoke_clot_b_ember", "caldera:smoke_clot_c_ember"];
const TRAILS: [&str; 4] = ["caldera:smoke_lump_a_ash", "caldera:smoke_embers_a_ember", "caldera:smoke_lump_c_ash", "caldera:smoke_lump_d_ash"];

/// The way of something thrown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub from: [f64; 3],
    pub speed: [f64; 3],
}

impl Arc {
    pub fn at(&self, age: f64) -> [f64; 3] {
        let [a, b] = [self.from, self.speed];
        [a[0] + b[0] * age, a[1] + b[1] * age - FALLS / 2.0 * age * age, a[2] + b[2] * age]
    }

    /// The one that comes to a place after so many ticks.
    pub fn to(from: [f64; 3], to: [f64; 3], ticks: f64) -> Arc {
        let mut speed = [0, 1, 2].map(|i| (to[i] - from[i]) / ticks);
        speed[1] += FALLS / 2.0 * ticks;
        Arc { from, speed }
    }

    /// The upward speed that takes it so high.
    pub fn leap(high: f64) -> f64 {
        (2.0 * FALLS * high).sqrt()
    }

    /// When and where it meets the ground on its way down.
    fn meets(&self, ground: impl Fn(f64, f64) -> Option<f64>, lowest: f64) -> (f64, [f64; 3]) {
        let mut age = (self.speed[1] / FALLS).max(0.0);
        loop {
            let at = self.at(age);
            if at[1] <= ground(at[0], at[2]).unwrap_or(lowest).max(lowest) {
                return (age, at);
            }
            age += 2.0;
        }
    }
}

struct Seen {
    group: u32,
    /// The model, and for a rock what glows in it.
    entities: [Option<i32>; 2],
    stands: [f64; 3],
    /// It has been told a second place, and may glide (see `Plume::beat`).
    settled: bool,
}

struct Piece {
    arc: Arc,
    born: u64,
    /// So many ticks it flies.
    flies: u64,
    ends: [f64; 3],
    size: f64,
    /// It turns about this axis, so far each tick.
    axis: [f64; 2],
    spin: f64,
    boulder: bool,
    n: usize,
    moved: u64,
    seen: Vec<Seen>,
}

impl Piece {
    fn turn(&self, age: f64) -> [f64; 4] {
        let (sin, cos) = (self.spin * age / 2.0).sin_cos();
        [self.axis[0] * sin, 0.0, self.axis[1] * sin, cos]
    }

    fn at(&self, age: u64) -> [f64; 3] {
        if age >= self.flies { self.ends } else { self.arc.at(age as f64) }
    }
}

/// Something came down.
#[derive(Clone, Copy, Debug)]
pub struct Landed {
    pub at: [f64; 3],
    pub size: f64,
    pub boulder: bool,
}

#[derive(Default)]
pub struct Flung {
    pieces: Vec<Piece>,
    trail: Vec<(u64, i32)>,
    made: usize,
}

impl Flung {
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty() && self.trail.is_empty()
    }

    fn add(&mut self, now: u64, arc: Arc, (flies, ends): (f64, [f64; 3]), size: f64, boulder: bool, rng: &mut Rng) {
        let (sin, cos) = rng.within(0.0, std::f64::consts::TAU).sin_cos();
        let spin = if boulder { 0.06 } else { rng.within(0.03, 0.09) };
        self.made += 1;
        self.pieces.push(Piece { arc, born: now, flies: (flies as u64).max(STEP), ends, size, axis: [sin, cos], spin, boulder, n: self.made, moved: 0, seen: Vec::new() });
    }

    /// A clot of lava leaps up. It comes down where the ground is.
    pub fn clot(&mut self, now: u64, dimension: Dimension, arc: Arc, lowest: f64, size: f64, rng: &mut Rng) {
        if self.pieces.len() < MOST {
            let ground = |x: f64, z: f64| server::highest_block(dimension, x.floor() as i32, z.floor() as i32).map(|y| y as f64 + 1.0);
            self.add(now, arc, arc.meets(ground, lowest), size, false, rng);
        }
    }

    /// A rock flies to a place, which it reaches after so many ticks.
    pub fn boulder(&mut self, now: u64, from: [f64; 3], to: [f64; 3], ticks: f64, size: f64, rng: &mut Rng) {
        self.add(now, Arc::to(from, to, ticks), (ticks, to), size, true, rng);
    }

    /// Everything flies on. What has come down is told.
    pub fn beat(&mut self, now: u64, plume: &mut Plume) -> Vec<Landed> {
        self.trail.retain(|(until, id)| {
            let stays = now < *until;
            if !stays {
                server::remove_entity(*id);
            }
            stays
        });
        let mut landed = Vec::new();
        let groups: Vec<(u32, bool)> = plume.groups.iter().map(|g| (g.id, g.far)).collect();
        let crowded = groups.len() > 3;
        for p in &mut self.pieces {
            let age = now - p.born;
            if age >= p.flies {
                landed.push(Landed { at: p.ends, size: p.size, boulder: p.boulder });
                continue;
            }
            p.seen.retain(|s| {
                let there = groups.iter().any(|g| g.0 == s.group);
                if !there {
                    s.entities.iter().flatten().for_each(|e| _ = server::remove_entity(*e));
                }
                there
            });
            let here = p.at(age);
            for (n, &(group, far)) in groups.iter().enumerate() {
                if p.seen.iter().any(|s| s.group == group) || (far || crowded) && !p.boulder && p.n % 2 == 1 {
                    continue;
                }
                let turn = p.turn(age as f64);
                let size = p.size * if far && !p.boulder { 1.35 } else { 1.0 };
                let (model, glow) = if p.boulder { ("caldera:smoke_great_boulder_rock", 9) } else { (CLOTS[p.n % 3], 15) };
                let Some((body, stands)) = plume.show(n, here, &Drawn { model, turn, size, glow }) else { continue };
                let glows = if p.boulder { plume.show(n, here, &Drawn { model: "caldera:smoke_great_glow_ember", turn, size, glow: 15 }) } else { None };
                p.seen.push(Seen { group, entities: [Some(body), glows.map(|g| g.0)], stands, settled: false });
                // (It begins to glide with the next beat: its game has to know it first.)
                p.moved = p.moved.max(now + 1);
            }
            if p.boulder {
                for n in 0..groups.len() {
                    let turn = [0.0, 0.0, 0.0, 1.0];
                    if let Some((puff, _)) = plume.show(n, here.map(|v| v.floor() + 0.5), &Drawn { model: TRAILS[(now / 4 % 4) as usize], turn, size: p.size * 0.5, glow: 15 }) {
                        self.trail.push((now + TRAIL, puff));
                    }
                }
            }
            if now < p.moved {
                continue;
            }
            p.moved = now + STEP;
            // (The last part is as short as it has to be.)
            let then = (age + STEP).min(p.flies);
            let (to, turn, here_turn) = (p.at(then), p.turn(then as f64), p.turn(age as f64));
            for s in &mut p.seen {
                let Some(g) = plume.groups.iter().find(|g| g.id == s.group) else { continue };
                let size = p.size * if g.far && !p.boulder { 1.35 } else { 1.0 };
                if !s.settled {
                    s.settled = true;
                    p.moved = now + 1;
                    s.entities.iter().flatten().for_each(|e| g.glide(*e, here, s.stands, Some(here_turn), size, 0));
                    continue;
                }
                s.entities.iter().flatten().for_each(|e| g.glide(*e, to, s.stands, Some(turn), size, then - age));
            }
        }
        self.pieces.retain(|p| {
            let flies = now - p.born < p.flies;
            if !flies {
                p.seen.iter().flat_map(|s| s.entities).flatten().for_each(|e| _ = server::remove_entity(e));
            }
            flies
        });
        landed
    }

    pub fn clear(&mut self) {
        self.pieces.drain(..).flat_map(|p| p.seen).flat_map(|s| s.entities).flatten().for_each(|e| _ = server::remove_entity(e));
        self.trail.drain(..).for_each(|t| _ = server::remove_entity(t.1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rock_comes_to_its_place() {
        let a = Arc::to([0.0, 180.0, 0.0], [150.0, 70.0, -40.0], 130.0);
        let end = a.at(130.0);
        assert!((0..3).all(|i| (end[i] - [150.0, 70.0, -40.0][i]).abs() < 1e-6), "{end:?}");
        let top = (0..130).map(|t| a.at(t as f64)[1]).fold(0.0, f64::max);
        assert!(top > 195.0 && top < 240.0, "it flies over the rim: {top}");
    }

    #[test]
    fn a_clot_leaps_so_high_and_meets_the_ground() {
        let a = Arc { from: [0.0, 100.0, 0.0], speed: [0.3, Arc::leap(40.0), 0.0] };
        // A slope that falls by one block in one.
        let (age, at) = a.meets(|x, _| Some(100.0 - x), 60.0);
        let top = (0..200).map(|t| a.at(t as f64)[1]).fold(0.0, f64::max);
        assert!((top - 140.0).abs() < 0.1, "{top}");
        assert!(age > 90.0 && (at[1] - (100.0 - at[0])).abs() < 4.0, "{age} {at:?}");
        // Where no ground is known it ends as well.
        assert!(a.meets(|_, _| None, 60.0).0 > age);
    }
}
