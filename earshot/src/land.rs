//! The blocks round the listeners, as sound meets them. They are kept in sections of 16 blocks each
//! way that all listeners share, so a crowd in one place costs little more than one player.

use crate::blocks::{AIR, Stuff};
use std::collections::HashMap;
use std::rc::Rc;

pub type P = [f64; 3];
pub type C = [i32; 3];

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn len(a: P) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
pub fn block(p: P) -> C {
    p.map(|v| v.floor() as i32)
}
fn section(c: C) -> C {
    c.map(|v| v >> 4)
}

const CELLS: usize = 16 * 16 * 16;

/// What the blocks of a section are: places in the list of kinds, by `x + z * 16 + y * 256`. None: all
/// of it is air.
pub type Section = Option<Box<[u8; CELLS]>>;

/// How many sections a view goes from the listener's own, and up and down.
pub const SIDE: i32 = 2;
pub const UP: i32 = 1;
const ACROSS: i32 = SIDE * 2 + 1;
const HIGH: i32 = UP * 2 + 1;
/// Blocks along x and z, and along y.
const WIDE: i32 = ACROSS * 16;
const TALL: i32 = HIGH * 16;
/// All the cells of a view.
pub const VIEW: usize = (WIDE * WIDE * TALL) as usize;

/// The blocks round one listener. What is not known (yet) is air.
pub struct Land {
    /// The section in its middle, and its lowest corner.
    pub middle: C,
    from: C,
    sections: Vec<Option<Rc<Section>>>,
    kinds: Rc<Vec<Stuff>>,
}

impl Land {
    pub fn round(ear: P, kinds: Rc<Vec<Stuff>>, find: impl Fn(C) -> Option<Rc<Section>>) -> Land {
        let middle = section(block(ear));
        let low = [middle[0] - SIDE, middle[1] - UP, middle[2] - SIDE];
        let all = (0..HIGH).flat_map(|y| (0..ACROSS).flat_map(move |z| (0..ACROSS).map(move |x| [low[0] + x, low[1] + y, low[2] + z])));
        Land { middle, from: low.map(|v| v << 4), sections: all.map(find).collect(), kinds }
    }

    /// The number of a cell among all of the view.
    pub fn index(&self, c: C) -> Option<usize> {
        let [x, y, z] = [c[0] - self.from[0], c[1] - self.from[1], c[2] - self.from[2]];
        let inside = (0..WIDE).contains(&x) && (0..TALL).contains(&y) && (0..WIDE).contains(&z);
        inside.then(|| (x + (z + y * WIDE) * WIDE) as usize)
    }
    pub fn cell(&self, i: usize) -> C {
        let i = i as i32;
        [i % WIDE + self.from[0], i / (WIDE * WIDE) + self.from[1], i / WIDE % WIDE + self.from[2]]
    }

    pub fn at(&self, c: C) -> Option<Stuff> {
        let [x, y, z] = [c[0] - self.from[0], c[1] - self.from[1], c[2] - self.from[2]];
        if !((0..WIDE).contains(&x) && (0..TALL).contains(&y) && (0..WIDE).contains(&z)) {
            return None;
        }
        let s = &self.sections[((x >> 4) + ((z >> 4) + (y >> 4) * ACROSS) * ACROSS) as usize];
        Some(match s.as_deref() {
            Some(Some(cells)) => self.kinds[cells[((x & 15) + (z & 15) * 16 + (y & 15) * 256) as usize] as usize],
            _ => AIR,
        })
    }
    pub fn open(&self, c: C) -> bool {
        self.at(c).is_some_and(|s| s.open)
    }

    /// Goes from `from` along `way` (one block long) for at most `far` blocks, and tells `each` of the
    /// blocks it comes through: which it is, how far off its near side is, how long the way through it is,
    /// and which axis it came in along. It ends when that says so, or where the view ends.
    pub fn walk(&self, from: P, way: P, far: f64, mut each: impl FnMut(C, Stuff, f64, f64, usize) -> bool) {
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
            let mut to = 0;
            if next[1] < next[to] {
                to = 1;
            }
            if next[2] < next[to] {
                to = 2;
            }
            let end = if next[to] < far { next[to] } else { far };
            if each(c, stuff, near, end - near, axis) {
                return;
            }
            (near, axis) = (next[to], to);
            next[to] += step[to];
            c[to] += if way[to] > 0.0 { 1 } else { -1 };
        }
    }

    /// How many decibels are lost on the straight way between two points, but for what is right at them:
    /// a sound is often made in the middle of a block.
    pub fn between(&self, a: P, b: P) -> f32 {
        let d = len(sub(b, a));
        if d < 1e-6 {
            return 0.0;
        }
        let ends = [block(a), block(b)];
        let mut lost = 0.0;
        self.walk(a, sub(b, a).map(|v| v / d), d, |c, s, _, through, _| {
            // (A corner that is only grazed is no wall.)
            if s.stops > 0.0 && !ends.contains(&c) {
                lost += s.stops * (through as f32).min(1.0);
            }
            false
        });
        lost
    }

    pub fn clear(&self, a: P, b: P) -> bool {
        self.between(a, b) < crate::trace::WALL
    }
}

/// A section that was read, and when.
struct Known {
    cells: Rc<Section>,
    read: u64,
    used: u64,
    /// Something in it changed since.
    old: bool,
}

/// A dimension by its number, and a section in it.
type Key = (u32, C);

/// Every section that listeners are near to.
#[derive(Default)]
pub struct Store {
    known: HashMap<Key, Known>,
    kinds: Vec<Stuff>,
    shared: Rc<Vec<Stuff>>,
    /// Goes up whenever a section is another than before.
    pub version: u64,
}

/// How soon a section is read again whose blocks keep changing.
const AGAIN: u64 = 20;
/// How long one is kept that nobody is near to.
const KEPT: u64 = 1200;

impl Store {
    /// The number of a kind of block among those there are.
    pub fn kind(&mut self, s: Stuff) -> u8 {
        if self.kinds.is_empty() {
            self.kinds.push(AIR);
        }
        match self.kinds.iter().position(|k| *k == s) {
            Some(i) => i as u8,
            // (There are far fewer kinds; one too many would be like the first.)
            None if self.kinds.len() > 255 => 0,
            None => {
                self.kinds.push(s);
                (self.kinds.len() - 1) as u8
            }
        }
    }

    /// What was read of a section: kinds by `x + z * 16 + y * 256`.
    pub fn put(&mut self, dim: u32, at: C, cells: &[u8], now: u64) {
        let cells: Section = match cells.iter().all(|c| *c == 0) {
            true => None,
            false => <Box<[u8; CELLS]>>::try_from(cells.to_vec().into_boxed_slice()).ok(),
        };
        if self.shared.len() != self.kinds.len() {
            self.shared = Rc::new(self.kinds.clone());
        }
        match self.known.get_mut(&(dim, at)) {
            Some(k) if *k.cells == cells => (k.read, k.old) = (now, false),
            _ => {
                self.version += 1;
                self.known.insert((dim, at), Known { cells: Rc::new(cells), read: now, used: now, old: false });
            }
        }
    }

    /// Blocks changed in a chunk.
    pub fn changed(&mut self, dim: u32, x: i32, z: i32) {
        for (k, s) in &mut self.known {
            s.old |= k.0 == dim && k.1[0] == x && k.1[2] == z;
        }
    }

    /// The columns of sections (`UP` below and above) round an ear that are to be read, the nearest first.
    pub fn missing(&mut self, dim: u32, ear: P, now: u64) -> Vec<C> {
        let middle = section(block(ear));
        let mut all = Vec::new();
        for z in -SIDE..=SIDE {
            for x in -SIDE..=SIDE {
                // (All three of them, as each is noted to be of use.)
                let mut good = true;
                for y in -UP..=UP {
                    let k = self.known.get_mut(&(dim, [middle[0] + x, middle[1] + y, middle[2] + z]));
                    good &= k.is_some_and(|k| {
                        k.used = now;
                        !k.old || k.read + AGAIN > now
                    });
                }
                if !good {
                    all.push([middle[0] + x, middle[1], middle[2] + z]);
                }
            }
        }
        all.sort_by_key(|c| (c[0] - middle[0]).pow(2) + (c[2] - middle[2]).pow(2));
        all
    }

    pub fn view(&self, dim: u32, ear: P) -> Land {
        Land::round(ear, self.shared.clone(), |c| self.known.get(&(dim, c)).map(|k| k.cells.clone()))
    }

    pub fn tidy(&mut self, now: u64) {
        self.known.retain(|_, k| k.used + KEPT > now);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::blocks::stuff;

    /// A land of `kinds`, by what `what` says is where.
    pub fn land(ear: P, what: impl Fn(C) -> u8) -> Land {
        let mut store = Store::default();
        for b in ["minecraft:air", "minecraft:stone", "minecraft:oak_planks", "minecraft:white_wool"] {
            let solid = b != "minecraft:air";
            store.kind(stuff(b, solid, solid));
        }
        let middle = section(block(ear));
        for y in -UP..=UP {
            for (z, x) in (-SIDE..=SIDE).flat_map(|z| (-SIDE..=SIDE).map(move |x| (z, x))) {
                let at = [middle[0] + x, middle[1] + y, middle[2] + z];
                let cells: Vec<u8> = (0..CELLS as i32).map(|i| what([at[0] * 16 + i % 16, at[1] * 16 + i / 256, at[2] * 16 + i / 16 % 16])).collect();
                store.put(0, at, &cells, 0);
            }
        }
        store.view(0, ear)
    }

    #[test]
    fn a_view_has_every_block_in_its_place() {
        let what = |c: C| (c[0].rem_euclid(7) == 3 && c[1].rem_euclid(5) == 2 && c[2].rem_euclid(3) == 1) as u8;
        let l = land([-20.5, 70.2, 33.3], what);
        for c in [[-20, 70, 33], [-60, 50, 5], [10, 79, 60], [-4, 72, 34], [-18, 62, 31]] {
            assert_eq!(l.at(c).unwrap().open, what(c) == 0, "{c:?}");
            assert_eq!(l.cell(l.index(c).unwrap()), c);
        }
        assert!(l.at([200, 70, 33]).is_none() && l.index([-20, 200, 33]).is_none());
    }

    #[test]
    fn what_changed_is_read_again() {
        let mut s = Store::default();
        let ear = [8.0, 72.0, 8.0];
        assert_eq!(s.missing(0, ear, 0).len(), 25);
        assert_eq!(s.missing(0, ear, 0)[0], [0, 4, 0]);
        let k = s.kind(stuff("minecraft:stone", true, true));
        for c in s.missing(0, ear, 0) {
            for y in -UP..=UP {
                s.put(0, [c[0], c[1] + y, c[2]], &[k; CELLS], 0);
            }
        }
        assert!(s.missing(0, ear, 5).is_empty() && s.missing(1, ear, 5).len() == 25);
        s.changed(0, 1, 0);
        assert!(s.missing(0, ear, AGAIN - 1).is_empty(), "not at once");
        assert_eq!(s.missing(0, ear, AGAIN), [[1, 4, 0]]);
        // The same as before is no news.
        let v = s.version;
        s.put(0, [1, 4, 0], &[k; CELLS], AGAIN);
        assert_eq!(s.version, v);
        s.put(0, [1, 4, 0], &[0; CELLS], AGAIN);
        assert!(s.version > v && s.view(0, ear).open([20, 70, 5]) && !s.view(0, ear).open([5, 70, 5]));
        s.tidy(5000);
        assert_eq!(s.missing(0, ear, 5000).len(), 25);
    }
}
