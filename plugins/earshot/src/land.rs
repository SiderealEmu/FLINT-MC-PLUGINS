//! The blocks round the listeners, as sound meets them. They are kept in sections of 16 blocks each
//! way that all listeners share, so a crowd in one place costs little more than one player.

use crate::blocks::{AIR, Stuff};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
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

/// Hashes the few whole numbers that keys are made of here, in a fraction of the time the usual one takes.
#[derive(Default)]
pub struct Numbers(u64);

impl Hasher for Numbers {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(*b as u64));
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }
    fn write_i32(&mut self, n: i32) {
        self.write_u64(n as u32 as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
    fn finish(&self) -> u64 {
        // (The map goes by the lowest bits and the highest, and the lowest know least of the key.)
        self.0 ^ (self.0 >> 32)
    }
}

/// A map whose keys are numbers.
pub type ByNumbers<K, V> = HashMap<K, V, BuildHasherDefault<Numbers>>;

const CELLS: usize = 16 * 16 * 16;

/// The blocks of a section. None: all of it is air.
pub type Section = Option<Box<Blocks>>;

#[derive(PartialEq)]
pub struct Blocks {
    /// What they are: places in the list of kinds, by `x + z * 16 + y * 256`.
    kinds: [u8; CELLS],
    /// For each layer from the lowest on: a bit for every x, and one for every z, at which something in it
    /// stops sound. Most sounds and their listeners have nothing at all between them, and this tells it at once.
    along: [[u16; 2]; 16],
    /// The highest layer with more than air.
    top: i32,
}

impl Blocks {
    fn new(cells: &[u8], kinds: &[Stuff]) -> Section {
        let top = cells.iter().rposition(|c| *c != 0)? as i32 >> 8;
        let mut along = [[0; 2]; 16];
        for (i, _) in cells.iter().enumerate().filter(|(_, c)| **c != 0 && kinds[**c as usize].stops > 0.0) {
            along[i >> 8][0] |= 1 << (i & 15);
            along[i >> 8][1] |= 1 << (i >> 4 & 15);
        }
        Some(Box::new(Blocks { kinds: cells.try_into().ok()?, along, top }))
    }
}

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

/// Whether a place, counted from a view's lowest corner, is in the view.
fn inside([x, y, z]: C) -> bool {
    (0..WIDE).contains(&x) && (0..TALL).contains(&y) && (0..WIDE).contains(&z)
}
/// Which cell of its section it is.
fn place([x, y, z]: C) -> usize {
    ((x & 15) + (z & 15) * 16 + (y & 15) * 256) as usize
}

/// The blocks round one listener. What is not known (yet) is air.
pub struct Land {
    /// The section in its middle, and its lowest corner.
    pub middle: C,
    from: C,
    sections: Vec<Option<Rc<Section>>>,
    /// The highest layer with more than air in it, counted from the lowest of the view.
    top: i32,
    kinds: Rc<Vec<Stuff>>,
}

impl Land {
    pub fn round(ear: P, kinds: Rc<Vec<Stuff>>, find: impl Fn(C) -> Option<Rc<Section>>) -> Land {
        let middle = section(block(ear));
        let low = [middle[0] - SIDE, middle[1] - UP, middle[2] - SIDE];
        let mut land = Land { middle, from: low.map(|v| v << 4), sections: Land::all(low).map(find).collect(), top: 0, kinds };
        land.find_top();
        land
    }
    fn find_top(&mut self) {
        let tops = (0..).zip(&self.sections).filter_map(|(i, s)| Some(i / (ACROSS * ACROSS) * 16 + s.as_deref()?.as_ref()?.top));
        self.top = tops.max().unwrap_or(-1);
    }
    /// The sections of a view, from its lowest on.
    fn all(low: C) -> impl Iterator<Item = C> {
        (0..HIGH).flat_map(move |y| (0..ACROSS).flat_map(move |z| (0..ACROSS).map(move |x| [low[0] + x, low[1] + y, low[2] + z])))
    }
    /// Which of them one is, if it is in the view.
    fn section(&self, c: C) -> Option<usize> {
        let [x, y, z] = [c[0] - (self.from[0] >> 4), c[1] - (self.from[1] >> 4), c[2] - (self.from[2] >> 4)];
        inside([x << 4, y << 4, z << 4]).then(|| (x + (z + y * ACROSS) * ACROSS) as usize)
    }

    /// The number of a cell among all of the view.
    pub fn index(&self, c: C) -> Option<usize> {
        let [x, y, z] = [c[0] - self.from[0], c[1] - self.from[1], c[2] - self.from[2]];
        inside([x, y, z]).then(|| (x + (z + y * WIDE) * WIDE) as usize)
    }
    pub fn cell(&self, i: usize) -> C {
        let i = i as i32;
        [i % WIDE + self.from[0], i / (WIDE * WIDE) + self.from[1], i / WIDE % WIDE + self.from[2]]
    }

    /// The blocks of the section a cell of the view is in, by its place in the view. None: all of it is air.
    fn cells(&self, [x, y, z]: C) -> Option<&Blocks> {
        self.sections[((x >> 4) + ((z >> 4) + (y >> 4) * ACROSS) * ACROSS) as usize].as_deref()?.as_deref()
    }

    pub fn at(&self, c: C) -> Option<Stuff> {
        let c = [c[0] - self.from[0], c[1] - self.from[1], c[2] - self.from[2]];
        inside(c).then(|| self.cells(c).map_or(AIR, |cells| self.kinds[cells.kinds[place(c)] as usize]))
    }
    pub fn open(&self, c: C) -> bool {
        let c = [c[0] - self.from[0], c[1] - self.from[1], c[2] - self.from[2]];
        inside(c) && self.cells(c).is_none_or(|cells| self.kinds[cells.kinds[place(c)] as usize].open)
    }

    /// Goes from `from` along `way` (one block long) for at most `far` blocks, and tells `each` of the
    /// blocks it comes through that are more than air: which it is, how far off its near side is, how long
    /// the way through it is, and which axis it came in along. It ends when that says so, or where the view
    /// ends.
    #[inline(always)]
    fn walk(&self, from: P, way: P, far: f64, mut each: impl FnMut(C, &Stuff, f64, f64, usize) -> bool) {
        let start = block(from);
        let mut next = [0.0; 3];
        let mut step = [0.0; 3];
        for i in 0..3 {
            step[i] = if way[i] == 0.0 { f64::INFINITY } else { 1.0 / way[i].abs() };
            let edge = if way[i] > 0.0 { start[i] as f64 + 1.0 - from[i] } else { from[i] - start[i] as f64 };
            next[i] = if way[i] == 0.0 { f64::INFINITY } else { edge * step[i] };
        }
        let on = way.map(|w| if w > 0.0 { 1 } else { -1 });
        // From here on by the place in the view. A section is looked up when the way comes into it.
        let mut c = [start[0] - self.from[0], start[1] - self.from[1], start[2] - self.from[2]];
        if !inside(c) {
            return;
        }
        // (Nothing is to be met above all there is.)
        let sky = if way[1] > 0.0 { self.top } else { i32::MAX };
        let mut cells = self.cells(c);
        let (mut near, mut axis) = (0.0, 0);
        while near < far && c[1] <= sky {
            let to = match next[1] < next[0] {
                true => if next[2] < next[1] { 2 } else { 1 },
                false => if next[2] < next[0] { 2 } else { 0 },
            };
            let kind = cells.map_or(0, |cells| cells.kinds[place(c)]);
            if kind != 0 {
                let end = if next[to] < far { next[to] } else { far };
                if each([c[0] + self.from[0], c[1] + self.from[1], c[2] + self.from[2]], &self.kinds[kind as usize], near, end - near, axis) {
                    return;
                }
            }
            (near, axis) = (next[to], to);
            next[to] += step[to];
            let before = c[to];
            c[to] += on[to];
            if (before ^ c[to]) & !15 != 0 {
                if !inside(c) {
                    return;
                }
                cells = self.cells(c);
            }
        }
    }

    /// The first wall on a way, but for a block that it begins in: what it is, how far off, and which axis
    /// the way comes in along.
    pub fn meets(&self, from: P, way: P, far: f64) -> Option<(Stuff, f64, usize)> {
        let mut met = None;
        self.walk(from, way, far, |_, s, near, _, axis| {
            if s.open || near == 0.0 {
                return false;
            }
            met = Some((*s, near, axis));
            true
        });
        met
    }

    /// Whether nothing in the box between two blocks stops any sound.
    fn free(&self, a: C, b: C) -> bool {
        let low: C = std::array::from_fn(|i| a[i].min(b[i]) - self.from[i]);
        let high: C = std::array::from_fn(|i| a[i].max(b[i]) - self.from[i]);
        if !inside(low) || !inside(high) {
            return false;
        }
        // The part of the box that is in the section `s` along an axis, and as bits.
        let part = |i: usize, s: i32| ((low[i] - s * 16).max(0), (high[i] - s * 16).min(15));
        let bits = |(from, to): (i32, i32)| ((2u32 << to) - (1 << from)) as u16;
        for y in low[1] >> 4..=high[1] >> 4 {
            let (bottom, top) = part(1, y);
            for z in low[2] >> 4..=high[2] >> 4 {
                let zs = bits(part(2, z));
                for x in low[0] >> 4..=high[0] >> 4 {
                    let Some(cells) = self.cells([x << 4, y << 4, z << 4]) else { continue };
                    let xs = bits(part(0, x));
                    if cells.along[bottom as usize..=top as usize].iter().any(|l| l[0] & xs != 0 && l[1] & zs != 0) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// How many decibels are lost on the straight way between two points, but for what is right at them:
    /// a sound is often made in the middle of a block.
    pub fn between(&self, a: P, b: P) -> f32 {
        let ends = [block(a), block(b)];
        if self.free(ends[0], ends[1]) {
            return 0.0;
        }
        let d = len(sub(b, a));
        if d < 1e-6 {
            return 0.0;
        }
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
    known: ByNumbers<Key, Known>,
    kinds: Vec<Stuff>,
    shared: Rc<Vec<Stuff>>,
    /// Goes up whenever a section is another than before.
    pub version: u64,
    /// The sections that became others or were forgotten, in turn, and how many there were before the first
    /// of these: views only take over what is new since they last looked.
    news: Vec<Key>,
    dropped: usize,
    /// The sections round which nothing is to be read, and until when that is so for sure, unless something
    /// is put, changes or is forgotten; and what `missing` said in this tick, for the next who stands there.
    whole: ByNumbers<Key, u64>,
    said: ByNumbers<Key, Rc<[C]>>,
    said_at: u64,
}

/// How soon a section is read again whose blocks keep changing.
const AGAIN: u64 = 20;
/// How long one is kept that nobody is near to.
const KEPT: u64 = 1200;
/// How often it is noted at least that a section is of use.
const NOTED: u64 = 100;
/// So much news is kept. Who missed more than that puts the view together anew.
const NEWS: usize = 1024;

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
        let cells = Blocks::new(cells, &self.kinds);
        self.said.clear();
        if self.shared.len() != self.kinds.len() {
            self.shared = Rc::new(self.kinds.clone());
        }
        match self.known.get_mut(&(dim, at)) {
            Some(k) if *k.cells == cells => (k.read, k.old) = (now, false),
            _ => {
                self.version += 1;
                self.note((dim, at));
                self.known.insert((dim, at), Known { cells: Rc::new(cells), read: now, used: now, old: false });
            }
        }
    }

    /// Blocks changed in a chunk.
    pub fn changed(&mut self, dim: u32, x: i32, z: i32) {
        self.said.clear();
        self.whole.retain(|(d, c), _| *d != dim || (c[0] - x).abs() > SIDE || (c[2] - z).abs() > SIDE);
        for (k, s) in &mut self.known {
            s.old |= k.0 == dim && k.1[0] == x && k.1[2] == z;
        }
    }

    /// The columns of sections (`UP` below and above) round an ear that are to be read, the nearest first.
    pub fn missing(&mut self, dim: u32, ear: P, now: u64) -> Rc<[C]> {
        let middle = section(block(ear));
        if self.whole.get(&(dim, middle)).is_some_and(|until| now < *until) {
            return Rc::default();
        }
        if self.said_at != now {
            self.said.clear();
            self.said_at = now;
        }
        if let Some(all) = self.said.get(&(dim, middle)) {
            return all.clone();
        }
        let mut all = Vec::new();
        let mut until = now + NOTED;
        for z in -SIDE..=SIDE {
            for x in -SIDE..=SIDE {
                // (All three of them, as each is noted to be of use.)
                let mut good = true;
                for y in -UP..=UP {
                    let k = self.known.get_mut(&(dim, [middle[0] + x, middle[1] + y, middle[2] + z]));
                    good &= k.is_some_and(|k| {
                        k.used = now;
                        if k.old {
                            until = until.min(k.read + AGAIN);
                        }
                        !k.old || k.read + AGAIN > now
                    });
                }
                if !good {
                    all.push([middle[0] + x, middle[1], middle[2] + z]);
                }
            }
        }
        if all.is_empty() {
            self.whole.insert((dim, middle), until);
        }
        all.sort_by_key(|c| (c[0] - middle[0]).pow(2) + (c[2] - middle[2]).pow(2));
        let all: Rc<[C]> = all.into();
        self.said.insert((dim, middle), all.clone());
        all
    }

    pub fn view(&self, dim: u32, ear: P) -> Land {
        Land::round(ear, self.shared.clone(), |c| self.cells(dim, c))
    }

    fn note(&mut self, key: Key) {
        if self.news.len() >= NEWS {
            self.dropped += self.news.len();
            self.news.clear();
        }
        self.news.push(key);
    }

    /// How much news there was so far.
    pub fn told(&self) -> usize {
        self.dropped + self.news.len()
    }

    /// Makes a view, put together when there was so much news, as `view` would have it now. Tells whether
    /// anything in it is another than before.
    pub fn renew(&self, dim: u32, land: &mut Land, told: usize) -> bool {
        land.kinds = self.shared.clone();
        let Some(news) = told.checked_sub(self.dropped).and_then(|n| self.news.get(n..)) else {
            let low = land.from.map(|v| v >> 4);
            land.sections = Land::all(low).map(|c| self.cells(dim, c)).collect();
            land.find_top();
            return true;
        };
        let mut other = false;
        for (d, c) in news {
            if let Some(i) = land.section(*c).filter(|_| *d == dim) {
                land.sections[i] = self.cells(dim, *c);
                other = true;
            }
        }
        if other {
            land.find_top();
        }
        other
    }

    fn cells(&self, dim: u32, c: C) -> Option<Rc<Section>> {
        self.known.get(&(dim, c)).map(|k| k.cells.clone())
    }

    pub fn tidy(&mut self, now: u64) {
        let gone: Vec<Key> = self.known.extract_if(|_, k| k.used + KEPT <= now).map(|(key, _)| key).collect();
        gone.into_iter().for_each(|key| self.note(key));
        self.said.clear();
        self.whole.clear();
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
        for c in s.missing(0, ear, 0).iter() {
            for y in -UP..=UP {
                s.put(0, [c[0], c[1] + y, c[2]], &[k; CELLS], 0);
            }
        }
        assert!(s.missing(0, ear, 5).is_empty() && s.missing(1, ear, 5).len() == 25);
        s.changed(0, 1, 0);
        assert!(s.missing(0, ear, AGAIN - 1).is_empty(), "not at once");
        assert_eq!(*s.missing(0, ear, AGAIN), [[1, 4, 0]]);
        // The same as before is no news.
        let v = s.version;
        s.put(0, [1, 4, 0], &[k; CELLS], AGAIN);
        assert_eq!(s.version, v);
        s.put(0, [1, 4, 0], &[0; CELLS], AGAIN);
        assert!(s.version > v && s.view(0, ear).open([20, 70, 5]) && !s.view(0, ear).open([5, 70, 5]));
        s.tidy(5000);
        assert_eq!(s.missing(0, ear, 5000).len(), 25);
    }

    #[test]
    fn nothing_that_is_to_be_read_is_overlooked() {
        // One store remembers where nothing is missing, the other is made to look each time.
        let (mut s, mut plain) = (Store::default(), Store::default());
        let mut n = 7u64;
        let mut any = |to: u64| {
            n = n.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(11);
            (n >> 33) % to
        };
        let (mut found, mut whole) = (0, 0);
        for now in (0..20_000).step_by(5) {
            for s in [&mut s, &mut plain] {
                if now % 1000 == 995 {
                    s.tidy(now);
                }
            }
            if any(3) == 0 {
                let (dim, x, z) = (any(2) as u32, any(12) as i32 - 6, any(12) as i32 - 6);
                s.changed(dim, x, z);
                plain.changed(dim, x, z);
            }
            for _ in 0..4 {
                let (dim, ear) = (any(2) as u32, [any(3) as f64 * 16.0, 72.0, any(2) as f64 * 16.0]);
                plain.whole.clear();
                let all = plain.missing(dim, ear, now);
                assert_eq!(s.missing(dim, ear, now), all, "{now}");
                whole += all.is_empty() as u32;
                for c in all.iter().take(3) {
                    found += 1;
                    for y in -UP..=UP {
                        for s in [&mut s, &mut plain] {
                            s.put(dim, [c[0], c[1] + y, c[2]], &[0; CELLS], now);
                        }
                    }
                }
            }
        }
        assert!(found > 300 && whole > 5000, "{found} {whole}");
    }

    #[test]
    fn a_view_that_is_renewed_is_like_a_new_one() {
        let (mut s, ear) = (Store::default(), [8.0, 72.0, 8.0]);
        let k = s.kind(stuff("minecraft:stone", true, true));
        let (mut old, mut told) = (s.view(0, ear), s.told());
        // Near, at the edge, too far off, in another dimension; and then more than is kept.
        let some = [(0, [0, 4, 0], true), (0, [-2, 3, 2], true), (0, [3, 4, 0], false), (0, [0, 6, 0], false), (1, [0, 4, 0], false), (0, [2, 5, -2], true)];
        let many = (0..NEWS as i32 + 9).map(|i| (0, [i % 5 - 2, 4, 1], true));
        for (n, (dim, at, other)) in some.into_iter().chain(many).enumerate() {
            s.put(dim, at, &[if n % 2 == 0 { k } else { 0 }; CELLS], n as u64);
            if n >= some.len() && n < NEWS {
                continue;
            }
            assert_eq!(s.renew(0, &mut old, told), other, "{at:?}");
            told = s.told();
            let new = s.view(0, ear);
            assert!(old.from == new.from && old.top == new.top && old.sections == new.sections && old.kinds == new.kinds, "{at:?}");
        }
        s.tidy(9000);
        assert!(s.renew(0, &mut old, told) && old.sections.iter().all(Option::is_none));
    }
}
