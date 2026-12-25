//! How a sound gets from where it is made to an ear.
//!
//! Three things are worked out from the blocks around the listener: what comes straight through the
//! walls between the two, the shortest way through the air (a sound from another room comes from its
//! door), and what the walls around the listener give back, for which rays are sent out that bounce.

use crate::land::{C, Land, P, VIEW, block, len, sub};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// So many decibels are a wall. Less is a fence, a few leaves, a corner that is just grazed.
pub const WALL: f32 = 2.5;

/// Neighbours of a cell and how far off they are, in tenths of a block.
const AROUND: [(C, u32); 26] = {
    let mut all = [([0; 3], 0); 26];
    let (mut i, mut n) = (0, 0);
    while n < 27 {
        let c = [n % 3 - 1, n / 9 - 1, n / 3 % 3 - 1];
        let off = c[0] * c[0] + c[1] * c[1] + c[2] * c[2];
        if off > 0 {
            all[i] = (c, [10, 14, 17][off as usize - 1]);
            i += 1;
        }
        n += 1;
    }
    all
};

/// As many places are looked at for a way through the air. Who does not find one by then has a long way.
const LOOKED_AT: usize = 3000;

/// What looking for ways needs, kept so that it is not made each time.
pub struct Finder {
    /// By cell: the search it was last seen in, how far it is, and where one comes from.
    seen: Vec<u32>,
    far: Vec<u32>,
    before: Vec<u32>,
    search: u32,
    ahead: BinaryHeap<Reverse<(u32, u32)>>,
}

impl Default for Finder {
    fn default() -> Self {
        Finder { seen: vec![0; VIEW], far: vec![0; VIEW], before: vec![0; VIEW], search: 0, ahead: BinaryHeap::new() }
    }
}

impl Finder {
    /// How far it is from an ear to a point through the air, and the last place on the way there that the
    /// ear still sees. None: there is no way, or none that is short enough.
    pub fn way(&mut self, land: &Land, ear: P, p: P, longest: f64) -> Option<(f64, P)> {
        let (start, goal) = (block(ear), block(p));
        let (first, last) = (land.index(start)?, land.index(goal)?);
        self.search += 1;
        self.ahead.clear();
        let left = |c: C| {
            let d = c.iter().zip(goal).map(|(a, b)| ((a - b) * (a - b)) as f64).sum::<f64>();
            (d.sqrt() * 9.9) as u32
        };
        self.seen[first] = self.search;
        self.far[first] = 0;
        self.before[first] = u32::MAX;
        self.ahead.push(Reverse((left(start), first as u32)));
        let longest = (longest * 10.0) as u32;
        let mut looked = 0;
        loop {
            let Reverse((guess, i)) = self.ahead.pop()?;
            let (i, c) = (i as usize, land.cell(i as usize));
            if i == last {
                break;
            }
            let d = self.far[i];
            if guess > d + left(c) {
                continue; // a shorter way there was found since
            }
            looked += 1;
            if looked > LOOKED_AT {
                return None;
            }
            for (by, more) in &AROUND {
                let to = [c[0] + by[0], c[1] + by[1], c[2] + by[2]];
                let Some(j) = land.index(to) else { continue };
                let far = d + more;
                if self.seen[j] == self.search && far >= self.far[j] || j != last && !land.open(to) {
                    continue;
                }
                // Not between two blocks that touch only at an edge.
                let beside = |k: usize| {
                    let mut side = c;
                    side[k] += by[k];
                    land.open(side)
                };
                if *more > 10 && !(0..3).all(|k| by[k] == 0 || beside(k)) {
                    continue;
                }
                let guess = far + left(to);
                if guess > longest {
                    continue;
                }
                (self.seen[j], self.far[j], self.before[j]) = (self.search, far, i as u32);
                self.ahead.push(Reverse((guess, j as u32)));
            }
        }
        let middle = |i: usize| land.cell(i).map(|v| v as f64 + 0.5);
        let mut i = last;
        let mut seen = i;
        while self.before[i] != u32::MAX {
            seen = i;
            if land.clear(ear, middle(i)) {
                break;
            }
            i = self.before[i] as usize;
        }
        // Along the cells the way is a little longer than it is: up to the opening it is straight.
        let rest = (self.far[last] - self.far[seen]) as f64 / 10.0;
        Some((len(sub(middle(seen), ear)) + rest * 0.96, middle(seen)))
    }
}

/// What the walls round a listener do.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Room {
    /// Seconds until a clap has died away.
    pub rings: f64,
    /// Blocks from wall to wall, on average.
    pub wide: f64,
    /// How much of a sound stays in it, 0 (a field) to 1 (no way out).
    pub shut: f64,
    /// Places on its walls that give much back.
    pub walls: Vec<P>,
}

const RAYS: usize = 48;
const BOUNCES: usize = 6;
/// A ray that meets nothing for so long is gone.
const GONE: f64 = 40.0;

/// Sends out rays that bounce off what they meet.
pub fn room(land: &Land, ear: P) -> Room {
    let (mut way_all, mut hits, mut swallowed, mut gone) = (0.0, 0.0, 0.0, 0.0);
    let mut walls = Vec::new();
    for i in 0..RAYS {
        // Evenly over a ball.
        let y = 1.0 - (2 * i + 1) as f64 / RAYS as f64;
        let turn = i as f64 * 2.399_963_229_7;
        let r = (1.0 - y * y).sqrt();
        let (mut at, mut way) = (ear, [r * turn.cos(), y, r * turn.sin()]);
        let mut left = 1.0;
        for bounce in 0..BOUNCES {
            let mut met = None;
            land.walk(at, way, GONE, |_, s, near, _, axis| {
                if s.open || near == 0.0 {
                    return false;
                }
                met = Some((s, near, axis));
                true
            });
            let Some((s, near, axis)) = met else {
                // Out into the open: all of it is lost.
                way_all += GONE * left;
                swallowed += left;
                hits += left;
                gone += left;
                break;
            };
            way_all += near * left;
            hits += left;
            swallowed += left * s.swallows as f64;
            left *= 1.0 - s.swallows as f64;
            for k in 0..3 {
                at[k] += way[k] * (near - 1e-4);
            }
            // (Not the floor and the ceiling right there.)
            if bounce == 0 && s.swallows < 0.3 && near > 1.5 && y.abs() < 0.8 {
                walls.push(at);
            }
            way[axis] = -way[axis];
        }
    }
    let wide = way_all / hits;
    // Sabine's formula: a room's volume by its walls is a quarter of the way between them. (The air
    // itself takes a little, and uneven walls some more.)
    Room { rings: 0.0403 * wide / (swallowed / hits + 0.04), wide, shut: (1.0 - gone / RAYS as f64).max(0.0), walls }
}

/// Something to play for a listener: from where, how loud it is to be at the ear (1 is as loud as a sound
/// can be), and how many ticks later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub from: P,
    pub loud: f64,
    pub after: u32,
}

/// What becomes of one sound for one listener.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Hearing {
    /// It is heard like this in place of how the game has it.
    pub instead: Option<Play>,
    /// What comes back from the walls.
    pub echoes: Vec<Play>,
    /// How loud the hum of the room is that a knock leaves behind.
    pub hum: f64,
}

/// What comes back from the walls of a cave carries on much farther.
const RING_REACH: f64 = 40.0;
pub const FAINT: f64 = 0.02;
/// However thick the wall, so much of a sound is left: who listens for a monster still hears it.
const LEFT: f64 = 0.25;

fn fades(d: f64, reach: f64) -> f64 {
    let left = 1.0 - d / reach;
    if left > 0.0 { left } else { 0.0 }
}

/// Where a sound in the middle of a block comes out: at the side of it that is open to the listener.
fn surface(land: &Land, ear: P, p: P) -> P {
    if land.open(block(p)) {
        return p;
    }
    let sides = AROUND.iter().filter(|(_, d)| *d == 10).filter_map(|(by, _)| {
        let c = block(p);
        let there = [c[0] + by[0], c[1] + by[1], c[2] + by[2]];
        let out = [p[0] + by[0] as f64 * 0.6, p[1] + by[1] as f64 * 0.6, p[2] + by[2] as f64 * 0.6];
        land.open(there).then_some(out)
    });
    sides.min_by(|a, b| len(sub(*a, ear)).total_cmp(&len(sub(*b, ear)))).unwrap_or(p)
}

/// The straight way to a sound, if there is a wall in it: what it loses there.
pub fn walled(land: &Land, ear: P, p: P) -> Option<(P, f32)> {
    let p = surface(land, ear, p);
    let lost = land.between(ear, p);
    if lost < WALL {
        return None;
    }
    // (Steps are heard at the feet: what only hides those is no wall.)
    let lost = lost.min(land.between(ear, [p[0], p[1] + 0.7, p[2]]));
    (lost >= WALL).then_some((p, lost))
}

/// What is to be heard at `ear` of a sound made at `p` that is `volume` loud there and carries for
/// `reach` blocks. `wall` is what `walled` says, and `way` the way round it, if one is known.
pub fn hear(room: &Room, ear: P, p: P, volume: f64, reach: f64, wall: Option<f32>, way: Option<(f64, P)>) -> Hearing {
    let mut out = Hearing::default();
    let volume = if volume < 1.0 { volume } else { 1.0 };
    let d = len(sub(p, ear));
    let plain = fades(d, reach);
    // How much of it is in the listener's room.
    let far_reach = if reach > RING_REACH { reach } else { RING_REACH };
    let mut here = fades(d, far_reach);
    if let Some(lost) = wall {
        let mut through = 10f64.powf(-(lost - WALL) as f64 / 30.0);
        if through < LEFT {
            through = LEFT;
        }
        let through = plain * through;
        let round = way.map(|(far, seen)| {
            // How sharply it turns at the opening.
            let (a, b) = (sub(seen, ear), sub(p, seen));
            let along = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (len(a) * len(b)).max(1e-6);
            let bend = (1.0 - along) / 2.0;
            (seen, fades(far, reach * 1.6) * (1.0 - 0.45 * bend), fades(far, far_reach) * (0.75 - 0.35 * bend))
        });
        // Only one of the two is played: each may pick another of a sound's recordings.
        let (from, loud) = match round {
            Some((seen, loud, _)) if loud > through * 0.8 => (seen, (loud * loud + through * through).sqrt().min(plain)),
            _ => (p, through),
        };
        here = (here * 0.15).max(round.map_or(0.0, |r| r.2));
        out.instead = Some(Play { from, loud: loud * volume, after: 0 });
    }
    let rings = room.rings * room.shut;
    if rings > 0.25 && !room.walls.is_empty() {
        let cave = rings > 1.2 && room.wide > 5.0;
        let strong = if cave { rings / 2.5 } else { rings / 0.8 }.min(1.0) * room.shut * here * volume;
        // (Sound takes a tick for 17 blocks; a little more makes it easier to hear.)
        let first = ((room.wide / 8.0) as u32).clamp(2, 5);
        let back: &[(u32, f64)] = if cave { &[(1, 0.34), (2, 0.2), (3, 0.11)] } else { &[(0, 0.17)] };
        // From another wall each time, and for each place where a sound is made.
        let c = block(p);
        let from = (c[0].wrapping_mul(31) ^ c[2].wrapping_mul(17) ^ c[1]).unsigned_abs() as usize;
        for (k, (n, loud)) in back.iter().enumerate() {
            let play = Play { from: room.walls[(from + k * 11) % room.walls.len()], loud: strong * loud, after: (first * n).max(1) };
            if play.loud > FAINT {
                out.echoes.push(play);
            }
        }
        out.hum = if cave { strong } else { 0.0 };
    }
    out
}

/// Both games let a sound fade evenly to nothing over so many blocks.
const FADE: f64 = 16.0;

/// Where to play something, and at what volume, so that it is as loud at the ear as it is to be: as far
/// off as that lets it be, so that it stays in its place when the listener turns and walks on.
pub fn placed(ear: P, play: &Play) -> (P, f64) {
    let way = sub(play.from, ear);
    let far = len(way);
    let loud = if play.loud < 1.0 { play.loud } else { 1.0 };
    let most = (FADE * (1.0 - loud)).min(14.0);
    let near = if far < most { far } else { most };
    let at = if far < 1e-3 { ear } else { [0, 1, 2].map(|i| ear[i] + way[i] / far * near) };
    (at, loud / (1.0 - near / FADE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::tests::land;

    /// A box of stone from 0 to `size`, hollow, with what `inside` says in it, in stone all round.
    fn cave(ear: P, size: C, inside: impl Fn(C) -> u8) -> Land {
        land(ear, |c| if c.iter().zip(size).any(|(v, s)| *v <= 0 || *v >= s - 1) { 1 } else { inside(c) })
    }
    fn heard(l: &Land, ear: P, p: P) -> Hearing {
        let wall = walled(l, ear, p);
        let way = wall.and_then(|(p, _)| Finder::default().way(l, ear, p, 32.0));
        hear(&room(l, ear), ear, p, 1.0, 16.0, wall.map(|w| w.1), way)
    }

    /// Two rooms with a wall two thick between them at z 8 and 9, open at x 10 and 11.
    fn two_rooms(ear: P, wall: u8, opening: bool) -> Land {
        cave(ear, [13, 7, 18], move |[x, y, z]| if (8..=9).contains(&z) && !(opening && x >= 10 && y < 4) { wall } else { 0 })
    }
    const EAR: P = [3.5, 2.6, 4.5];
    const SOURCE: P = [3.5, 2.5, 13.5];
    const PLAIN: f64 = 1.0 - 9.0 / 16.0;

    #[test]
    fn a_wall_makes_it_quieter_and_stone_more_than_wood() {
        let stone = heard(&two_rooms(EAR, 1, false), EAR, SOURCE).instead.unwrap();
        let wood = heard(&two_rooms(EAR, 2, false), EAR, SOURCE).instead.unwrap();
        assert!(wood.loud > stone.loud && wood.loud < PLAIN * 0.8 && stone.loud >= PLAIN * 0.24, "{wood:?} {stone:?}");
        assert_eq!(stone.from, SOURCE);
        assert_eq!(heard(&two_rooms(EAR, 0, false), EAR, SOURCE).instead, None, "nothing in the way");
    }

    #[test]
    fn it_comes_through_the_opening() {
        let l = two_rooms(EAR, 1, true);
        let round = heard(&l, EAR, SOURCE).instead.unwrap();
        assert!(round.from[0] > 8.0 && (6.5..=11.0).contains(&round.from[2]), "{round:?}");
        assert!(round.loud > 0.1 && round.loud < PLAIN, "{round:?}");
        // The way is longer than through the wall, and not longer than along the walls.
        let (far, _) = Finder::default().way(&l, EAR, SOURCE, 32.0).unwrap();
        assert!((14.0..20.0).contains(&far), "{far}");
        // One finder for all, and no way where there is none.
        let mut f = Finder::default();
        for _ in 0..3 {
            assert_eq!(f.way(&l, EAR, SOURCE, 32.0).unwrap().0, far);
            assert_eq!(f.way(&two_rooms(EAR, 1, false), EAR, SOURCE, 32.0), None);
        }
        assert_eq!(f.way(&l, EAR, SOURCE, 10.0), None, "too long");
    }

    #[test]
    fn a_block_in_a_wall_is_heard_as_it_is() {
        let l = two_rooms(EAR, 1, false);
        // In the middle of a stone of the wall, of the floor, of a corner; at the edge of the floor.
        for p in [[3.5, 2.5, 8.5], [5.5, 0.5, 5.5], [11.5, 3.5, 7.5], [6.5, 1.0, 3.5], [0.5, 3.5, 2.5]] {
            assert_eq!(walled(&l, EAR, p), None, "{p:?}");
        }
        assert!(walled(&l, EAR, [3.5, 2.5, 9.5]).is_some(), "the far side of the wall");
        assert!(walled(&l, EAR, [5.5, -0.5, 5.5]).is_some(), "under the floor");
    }

    #[test]
    fn caves_ring_and_wool_does_not() {
        let e = [10.5, 2.6, 10.5];
        let big = cave(e, [34, 16, 34], |_| 0);
        let at = |ear: P, l: &Land| room(l, ear);
        let small = at([3.5, 2.6, 3.5], &cave([3.5, 2.6, 3.5], [7, 5, 7], |_| 0));
        let soft = at([4.5, 2.6, 4.5], &cave([4.5, 2.6, 4.5], [9, 7, 9], |c| if c.iter().zip([9, 7, 9]).any(|(v, s)| *v == 1 || *v == s - 2) { 3 } else { 0 }));
        let cave = at(e, &big);
        assert!(cave.rings > 2.0 && cave.wide > 8.0 && cave.walls.len() > 10, "{cave:?}");
        assert!(small.rings < cave.rings / 2.0 && small.rings > 0.4, "{small:?}");
        assert!(soft.rings < 0.25, "{soft:?}");
        let echo = heard(&big, e, [14.5, 1.0, 14.5]);
        assert!(echo.instead.is_none() && echo.echoes.len() == 3 && echo.hum > 0.4, "{echo:?}");
        assert!(echo.echoes.windows(2).all(|w| w[0].loud > w[1].loud && w[0].after < w[1].after && w[0].from != w[1].from));
        // A field: a floor and nothing over it.
        let e = [24.5, 2.6, 24.5];
        let field = land(e, |c| u8::from(c[1] <= 0));
        assert_eq!(heard(&field, e, [30.5, 1.0, 24.5]), Hearing::default(), "{:?}", room(&field, e));
    }

    #[test]
    fn someone_inside_a_block_or_far_off_is_no_trouble() {
        let l = two_rooms(EAR, 1, true);
        heard(&l, [0.5, 0.5, 0.5], SOURCE);
        heard(&l, EAR, [500.0, 2.0, 2.0]);
        heard(&l, EAR, EAR);
        heard(&l, [f64::from(-5), 2.0, 2.0], SOURCE);
    }

    #[test]
    fn it_is_as_loud_as_it_should_be() {
        for (x, loud) in [(10.0, 0.375), (10.0, 0.2), (3.0, 0.8), (3.0, 0.1), (15.0, 0.06), (40.0, 0.5), (2.0, 1.0)] {
            let (at, v) = placed([0.0; 3], &Play { from: [x, 0.0, 0.0], loud, after: 0 });
            assert!((v * (1.0 - at[0] / FADE) - loud).abs() < 1e-6 && v <= 1.0 + 1e-9 && at[0] <= x, "{at:?} {v}");
        }
        assert_eq!(placed([1.0; 3], &Play { from: [1.0; 3], loud: 0.3, after: 0 }), ([1.0; 3], 0.3));
    }
}
