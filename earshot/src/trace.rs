//! How a sound gets from where it is made to an ear.
//!
//! Three things are worked out from the blocks around the listener: what comes straight through the
//! walls between the two, the shortest way through the air (a sound from another room comes from its
//! door), and what the walls around the listener give back, for which rays are sent out that bounce.

use crate::blocks::Stuff;

pub type P = [f64; 3];
type C = [i32; 3];

/// A box of blocks round a listener.
pub struct Land {
    /// Its lowest corner, and how many blocks it goes along each way.
    pub from: C,
    pub size: C,
    /// By `x + z * width + y * width * depth`: a place in `kinds`.
    pub cells: Vec<u16>,
    pub kinds: Vec<Stuff>,
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn len(a: P) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn block(p: P) -> C {
    p.map(|v| v.floor() as i32)
}

impl Land {
    fn index(&self, c: C) -> Option<usize> {
        let [x, y, z] = [c[0] - self.from[0], c[1] - self.from[1], c[2] - self.from[2]];
        let inside = x >= 0 && y >= 0 && z >= 0 && x < self.size[0] && y < self.size[1] && z < self.size[2];
        inside.then(|| (x + (z + y * self.size[2]) * self.size[0]) as usize)
    }
    fn at(&self, c: C) -> Option<Stuff> {
        self.index(c).map(|i| self.kinds[self.cells[i] as usize])
    }

    /// Goes from `from` along `way` (one block long) for at most `far` blocks, and tells `each` of the
    /// blocks it comes through: how far off its near side is, how long the way through it is, and which
    /// axis it came in along. It ends when that says so, or where the box ends.
    fn walk(&self, from: P, way: P, far: f64, mut each: impl FnMut(Stuff, f64, f64, usize) -> bool) {
        let mut c = block(from);
        let mut next = [0.0; 3];
        let mut step = [0.0; 3];
        for i in 0..3 {
            step[i] = if way[i] == 0.0 { f64::INFINITY } else { 1.0 / way[i].abs() };
            let edge = if way[i] > 0.0 { c[i] as f64 + 1.0 - from[i] } else { from[i] - c[i] as f64 };
            next[i] = if way[i] == 0.0 { f64::INFINITY } else { edge * step[i] };
        }
        let (mut near, mut axis) = (0.0, 0);
        while near < far {
            let Some(stuff) = self.at(c) else { return };
            let to = (0..3).min_by(|a, b| next[*a].total_cmp(&next[*b])).unwrap_or(0);
            if each(stuff, near, next[to].min(far) - near, axis) {
                return;
            }
            (near, axis) = (next[to], to);
            next[to] += step[to];
            c[to] += if way[to] > 0.0 { 1 } else { -1 };
        }
    }

    /// How many decibels are lost on the straight way between two points.
    pub fn between(&self, a: P, b: P) -> f32 {
        let d = len(sub(b, a));
        if d < 1e-6 {
            return 0.0;
        }
        let mut lost = 0.0;
        self.walk(a, sub(b, a).map(|v| v / d), d, |s, _, through, _| {
            // (A corner that is only grazed is no wall.)
            lost += s.stops * (through as f32).min(1.0);
            false
        });
        lost
    }

    fn clear(&self, a: P, b: P) -> bool {
        self.between(a, b) < 2.5
    }
}

/// The ways through the air from one place to all others near it.
pub struct Ways {
    /// Tenths of a block, and the cell one comes from.
    far: Vec<u16>,
    before: Vec<u32>,
}

/// Neighbours of a cell and how far off they are, in tenths of a block.
fn around() -> Vec<(C, u16)> {
    let mut all = Vec::with_capacity(26);
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                match [x, y, z].iter().filter(|v| **v != 0).count() {
                    0 => {}
                    n => all.push(([x, y, z], [10, 14, 17][n - 1])),
                }
            }
        }
    }
    all
}

/// Farther than this through the air nothing is heard.
const LONGEST: u16 = 400;

impl Ways {
    pub fn from(land: &Land, ear: P) -> Ways {
        let mut far = vec![u16::MAX; land.cells.len()];
        let mut before = vec![u32::MAX; land.cells.len()];
        // Places by how far they are: a ring of lists, as no step is longer than 17.
        let mut rings: Vec<Vec<(C, u32)>> = vec![Vec::new(); 18];
        let start = block(ear);
        if let Some(i) = land.index(start) {
            far[i] = 0;
            rings[0].push((start, i as u32));
        }
        let near = around();
        let open = |c: C| land.at(c).is_some_and(|s| s.open);
        for d in 0..LONGEST {
            for (c, i) in std::mem::take(&mut rings[d as usize % 18]) {
                if far[i as usize] != d {
                    continue;
                }
                for (by, more) in &near {
                    let to = [c[0] + by[0], c[1] + by[1], c[2] + by[2]];
                    let Some(j) = land.index(to) else { continue };
                    if d + more >= far[j] || !open(to) {
                        continue;
                    }
                    // Not between two blocks that touch only at an edge.
                    if *more > 10 && !(0..3).filter(|k| by[*k] != 0).all(|k| {
                        let mut side = c;
                        side[k] += by[k];
                        open(side)
                    }) {
                        continue;
                    }
                    far[j] = d + more;
                    before[j] = i;
                    rings[(d + more) as usize % 18].push((to, j as u32));
                }
            }
        }
        Ways { far, before }
    }

    /// How far it is to a point through the air, and the last place on the way there that the ear
    /// still sees. None: there is no way.
    pub fn to(&self, land: &Land, ear: P, p: P) -> Option<(f64, P)> {
        let mut i = land.index(block(p))?;
        if self.far[i] == u16::MAX {
            return None;
        }
        let place = |i: usize| {
            let (w, d) = (land.size[0] as usize, land.size[2] as usize);
            [(i % w) as i32 + land.from[0], (i / (w * d)) as i32 + land.from[1], (i / w % d) as i32 + land.from[2]].map(|v| v as f64 + 0.5)
        };
        if land.clear(ear, p) {
            return Some((len(sub(p, ear)), p));
        }
        let mut seen = place(i);
        let mut on = Vec::new();
        while self.before[i] != u32::MAX {
            on.push(i);
            i = self.before[i] as usize;
        }
        for i in on {
            seen = place(i);
            if land.clear(ear, seen) {
                break;
            }
        }
        // Along the cells the way is a little longer than it is: from the opening on it is straight.
        let rest = self.far[land.index(block(p))?] as f64 / 10.0 - self.far[land.index(block(seen))?] as f64 / 10.0;
        Some((len(sub(seen, ear)) + rest * 0.96, seen))
    }
}

/// What the walls round a listener do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Seconds until a clap has died away.
    pub rings: f64,
    /// Blocks from wall to wall, on average.
    pub wide: f64,
    /// How much of a sound stays in it, 0 (a field) to 1 (no way out).
    pub shut: f64,
}

const RAYS: usize = 48;
const BOUNCES: usize = 6;
/// A ray that meets nothing for so long is gone.
const GONE: f64 = 40.0;

/// Sends out rays that bounce off what they meet.
pub fn room(land: &Land, ear: P) -> Room {
    let (mut way_all, mut hits, mut swallowed, mut gone) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..RAYS {
        // Evenly over a ball.
        let y = 1.0 - (2 * i + 1) as f64 / RAYS as f64;
        let turn = i as f64 * 2.399_963_229_7;
        let r = (1.0 - y * y).sqrt();
        let (mut at, mut way) = (ear, [r * turn.cos(), y, r * turn.sin()]);
        let mut left = 1.0;
        for _ in 0..BOUNCES {
            let mut met = None;
            land.walk(at, way, GONE, |s, near, _, axis| {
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
            way[axis] = -way[axis];
        }
    }
    let wide = way_all / hits;
    // Sabine's formula: a room's volume by its walls is a quarter of the way between them. (The air
    // itself takes a little, and uneven walls some more.)
    Room { rings: 0.0403 * wide / (swallowed / hits + 0.04), wide, shut: (1.0 - gone / RAYS as f64).max(0.0) }
}

/// Which recording of a sound to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Plain,
    /// Through a door or planks, or round a sharp corner.
    Dull,
    /// Through stone.
    Deep,
    /// What a small room gives back, and what a cave does.
    Room,
    Cave,
}

/// One recording to play for the listener: from where, and how loud it is to be at the ear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub kind: Kind,
    /// None: from all around.
    pub from: Option<P>,
    pub loud: f64,
}

/// How far a sound at its usual volume carries.
pub const REACH: f64 = 16.0;
/// What comes back from the walls of a cave carries on much farther.
const RING_REACH: f64 = 40.0;
const FAINT: f64 = 0.02;

fn fades(d: f64, reach: f64) -> f64 {
    (1.0 - d / reach).max(0.0)
}

/// What is to be heard at `ear` of a sound made at `p`.
pub fn hear(land: &Land, ways: &Ways, room: &Room, ear: P, p: P) -> Vec<Play> {
    let mut out = Vec::new();
    let d = len(sub(p, ear));
    let lost = land.between(ear, p);
    let through = match lost {
        l if l < 2.5 => (Kind::Plain, 1.0),
        l if l < 12.0 => (Kind::Dull, 0.9),
        // (The recording itself is quieter already.)
        l => (Kind::Deep, 10f64.powf(-(l as f64 - 12.0) / 60.0)),
    };
    out.push(Play { kind: through.0, from: Some(p), loud: fades(d, REACH) * through.1 });
    // How much of it is in the listener's room at all.
    let mut here = fades(d, RING_REACH) * if through.0 == Kind::Plain { 1.0 } else { 0.15 };
    if through.0 != Kind::Plain
        && let Some((far, seen)) = ways.to(land, ear, p)
    {
        // How sharply it turns at the opening.
        let (a, b) = (sub(seen, ear), sub(p, seen));
        let along = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (len(a) * len(b)).max(1e-6);
        let bend = (1.0 - along) / 2.0;
        let kind = if bend > 0.6 { Kind::Dull } else { Kind::Plain };
        out.push(Play { kind, from: Some(seen), loud: fades(far, REACH * 1.6) * (1.0 - 0.45 * bend) });
        here = here.max(fades(far, RING_REACH) * (0.75 - 0.35 * bend));
    }
    let rings = room.rings * room.shut;
    if rings > 0.25 {
        let kind = if rings > 1.2 && room.wide > 5.0 { Kind::Cave } else { Kind::Room };
        let strong = if kind == Kind::Cave { (rings / 2.5).min(1.0) } else { (rings / 0.8).min(1.0) };
        out.push(Play { kind, from: None, loud: here * strong * room.shut * 0.42 });
    }
    out.retain(|p| p.loud > FAINT);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{AIR, stuff};

    /// A box of stone from 0 to `size`, hollow, with what `inside` says in it: a place in `kinds`.
    fn land(size: C, inside: impl Fn(C) -> u16) -> Land {
        let kinds = vec![AIR, stuff("minecraft:stone", true, true), stuff("minecraft:oak_planks", true, true), stuff("minecraft:white_wool", true, true)];
        let mut cells = Vec::new();
        for y in 0..size[1] {
            for z in 0..size[2] {
                for x in 0..size[0] {
                    let edge = [x, y, z].iter().zip(size).any(|(v, s)| *v == 0 || *v == s - 1);
                    cells.push(if edge { 1 } else { inside([x, y, z]) });
                }
            }
        }
        Land { from: [0; 3], size, cells, kinds }
    }
    fn heard(l: &Land, ear: P, p: P) -> Vec<Play> {
        hear(l, &Ways::from(l, ear), &room(l, ear), ear, p)
    }

    /// Two rooms with a wall two thick between them at z 8 and 9, open at x 10 and 11.
    fn two_rooms(wall: u16, opening: bool) -> Land {
        land([13, 7, 18], move |[x, y, z]| if (8..=9).contains(&z) && !(opening && x >= 10 && y < 4) { wall } else { 0 })
    }
    const EAR: P = [3.5, 2.6, 4.5];
    const SOURCE: P = [3.5, 2.5, 13.5];

    #[test]
    fn a_wall_muffles_and_stone_more_than_wood() {
        let stone = heard(&two_rooms(1, false), EAR, SOURCE);
        assert_eq!(stone[0].kind, Kind::Deep);
        assert!(stone.iter().all(|p| p.kind != Kind::Plain && p.kind != Kind::Dull), "{stone:?}");
        let wood = heard(&two_rooms(2, false), EAR, SOURCE);
        assert!(wood[0].loud > stone[0].loud, "{wood:?} {stone:?}");
        // One in the way of a clear view changes nothing.
        let free = heard(&two_rooms(0, false), EAR, SOURCE);
        assert_eq!((free[0].kind, free[0].from), (Kind::Plain, Some(SOURCE)));
    }

    #[test]
    fn it_comes_through_the_opening() {
        let l = two_rooms(1, true);
        let all = heard(&l, EAR, SOURCE);
        let through = all[1];
        let from = through.from.unwrap();
        assert!(from[0] > 8.0 && (6.5..=11.0).contains(&from[2]), "{all:?}");
        assert!(through.loud > 0.05 && through.loud < 0.44, "{all:?}");
        // Nearer to the opening it is louder.
        let near = heard(&l, [10.5, 2.6, 6.5], SOURCE);
        assert!(near[1].loud > through.loud, "{near:?} {all:?}");
        // The way is longer than through the wall, and not longer than along the walls.
        let (far, _) = Ways::from(&l, EAR).to(&l, EAR, SOURCE).unwrap();
        assert!((14.0..20.0).contains(&far), "{far}");
    }

    #[test]
    fn caves_ring_and_wool_does_not() {
        let cave = room(&land([34, 16, 34], |_| 0), [10.5, 2.6, 10.5]);
        let small = room(&land([7, 5, 7], |_| 0), [3.5, 2.6, 3.5]);
        let soft = room(&land([9, 7, 9], |c| if c.iter().zip([9, 7, 9]).any(|(v, s)| *v == 1 || *v == s - 2) { 3 } else { 0 }), [4.5, 2.6, 4.5]);
        assert!(cave.rings > 2.0 && cave.wide > 8.0, "{cave:?}");
        assert!(small.rings < cave.rings / 2.0 && small.rings > 0.4, "{small:?}");
        assert!(soft.rings < 0.25, "{soft:?}");
        // A field: a floor and nothing over it.
        let mut field = land([49, 33, 49], |_| 0);
        let (w, d) = (49, 49);
        field.cells.iter_mut().enumerate().for_each(|(i, c)| *c = u16::from(i / (w * d) == 0));
        let field = room(&field, [24.5, 2.6, 24.5]);
        assert!(field.rings * field.shut < 0.25, "{field:?}");
        println!("cave {cave:?}\nsmall {small:?}\nsoft {soft:?}\nfield {field:?}");
    }

    #[test]
    fn someone_inside_a_block_or_outside_the_box_is_no_trouble() {
        let l = two_rooms(1, true);
        heard(&l, [0.5, 0.5, 0.5], SOURCE);
        heard(&l, EAR, [100.0, 2.0, 2.0]);
        heard(&l, EAR, EAR);
        heard(&l, [f64::from(-5), 2.0, 2.0], SOURCE);
    }
}
