//! What stands in the way of hulls, remembered for a second.
//!
//! A ship feels for the world with every block of her skin on every tick, so these places are
//! kept in pieces of eight blocks a side, and looking one up costs next to nothing.

use crate::blocks;
use crate::hull::Cell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A second, in ticks: how long a piece is remembered.
const KEPT: u64 = 20;
const SIDE: i32 = 8;

/// A box of places, numbered through.
#[derive(Clone, Copy, Default)]
struct Span {
    lo: Cell,
    size: Cell,
}

impl Span {
    fn new(lo: Cell, hi: Cell) -> Span {
        Span { lo, size: std::array::from_fn(|i| (hi[i] - lo[i] + 1).max(0)) }
    }

    fn len(&self) -> usize {
        self.size.iter().map(|v| *v as usize).product()
    }

    fn at(&self, c: &Cell) -> Option<usize> {
        let [x, y, z] = std::array::from_fn(|i| c[i] - self.lo[i]);
        let [w, h, d] = self.size;
        ((0..w).contains(&x) && (0..h).contains(&y) && (0..d).contains(&z)).then(|| x as usize + w as usize * (z as usize + d as usize * y as usize))
    }
}

/// Places in the world, marked one by one.
#[derive(Default)]
pub struct Marks {
    span: Span,
    marked: Vec<bool>,
    pub cells: Vec<Cell>,
}

impl Marks {
    /// None is marked any more, and only those from `lo` to `hi` can be.
    pub fn reset(&mut self, lo: Cell, hi: Cell) {
        self.span = Span::new(lo, hi);
        self.marked.clear();
        self.marked.resize(self.span.len(), false);
        self.cells.clear();
    }

    pub fn mark(&mut self, c: Cell) {
        let Some(i) = self.span.at(&c) else { return };
        if !std::mem::replace(&mut self.marked[i], true) {
            self.cells.push(c);
        }
    }

    pub fn has(&self, c: &Cell) -> bool {
        self.span.at(c).is_some_and(|i| self.marked[i])
    }
}

/// A hasher for places. Nobody outside chooses them, so it only has to be quick.
#[derive(Default)]
pub struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }

    fn write_i32(&mut self, v: i32) {
        self.write_u64(u64::from(v as u32));
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

pub type QuickBuild = BuildHasherDefault<Quick>;

/// What a place in the world is to a hull.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Open,
    /// She breaks it as she goes through.
    Brittle,
    Blocked,
}

/// What Tidewright asks of a block of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub way: Way,
    pub air: bool,
    /// Water, or something that stands in it.
    pub wet: bool,
}

impl Kind {
    fn of(state: &str) -> Kind {
        let way = if blocks::is_brittle(state) {
            Way::Brittle
        } else if blocks::is_open(state) {
            Way::Open
        } else {
            Way::Blocked
        };
        Kind { way, air: blocks::is_air(state), wet: blocks::is_water(state) || blocks::prop(state, "waterlogged") == Some("true") }
    }
}

/// The dimension, and the piece's place in it.
type Key = (u8, i32, i32, i32);

struct Piece {
    key: Key,
    ways: [Option<Way>; (SIDE * SIDE * SIDE) as usize],
    /// Those of them known to be open: a bit for each height, column by column.
    open: [u8; (SIDE * SIDE) as usize],
}

impl Piece {
    fn new(key: Key) -> Piece {
        Piece { key, ways: [None; _], open: [0; _] }
    }

    fn way(&self, at: Cell) -> Option<Way> {
        let [x, y, z] = at.map(|v| v.rem_euclid(SIDE));
        self.ways[(x + SIDE * (z + SIDE * y)) as usize]
    }

    fn set(&mut self, at: Cell, way: Way) {
        let [x, y, z] = at.map(|v| v.rem_euclid(SIDE));
        self.ways[(x + SIDE * (z + SIDE * y)) as usize] = Some(way);
        let column = &mut self.open[(x + SIDE * z) as usize];
        *column = *column & !(1 << y) | u8::from(way == Way::Open) << y;
    }

    /// The tick of a second in which it is forgotten. Neighbours have different ones, so that a
    /// ship does not ask for all that is round her at once.
    fn turn(&self) -> u64 {
        let (d, x, y, z) = self.key;
        (x * 7 + y * 11 + z * 3 + i32::from(d)).rem_euclid(KEPT as i32) as u64
    }
}

pub struct Known {
    pieces: Vec<Piece>,
    index: HashMap<Key, usize, QuickBuild>,
    /// Which piece was last found in each of 4 by 4 by 4 places next to each other: a ship goes back
    /// and forth between the few pieces she lies in.
    recent: [usize; 64],
    /// What is known near the ship whose turn it is, side by side.
    window: Window,
    /// The blocks met so far.
    kinds: HashMap<String, Kind, QuickBuild>,
}

#[derive(Default)]
struct Window {
    dimension: u8,
    span: Span,
    ways: Vec<Option<Way>>,
}

impl Window {
    fn at(&self, dimension: u8, at: &Cell) -> Option<usize> {
        if dimension == self.dimension { self.span.at(at) } else { None }
    }
}

impl Default for Known {
    fn default() -> Known {
        Known { pieces: Vec::new(), index: HashMap::default(), recent: [0; 64], window: Window::default(), kinds: HashMap::default() }
    }
}

impl Known {
    fn piece(&mut self, dimension: u8, at: Cell) -> &mut Piece {
        let [x, y, z] = at.map(|v| v.div_euclid(SIDE));
        let key = (dimension, x, y, z);
        let recent = &mut self.recent[((x & 3) + 4 * (z & 3) + 16 * (y & 3)) as usize];
        if self.pieces.get(*recent).is_none_or(|p| p.key != key) {
            *recent = *self.index.entry(key).or_insert_with(|| {
                self.pieces.push(Piece::new(key));
                self.pieces.len() - 1
            });
        }
        &mut self.pieces[*recent]
    }

    /// A ship is about to look at many places from `lo` to `hi`, most of them more than once.
    pub fn open_window(&mut self, dimension: u8, lo: Cell, hi: Cell) {
        self.window.dimension = dimension;
        self.window.span = Span::new(lo, hi);
        self.window.ways.clear();
        self.window.ways.resize(self.window.span.len(), None);
    }

    fn shut_window(&mut self) {
        self.window.span = Span::default();
    }

    /// What is known of a place, or else of the block that `look` finds there.
    pub fn way(&mut self, dimension: u8, at: Cell, look: impl FnOnce() -> String) -> Way {
        let pane = self.window.at(dimension, &at);
        if let Some(way) = pane.and_then(|i| self.window.ways[i]) {
            return way;
        }
        let way = match self.piece(dimension, at).way(at) {
            Some(way) => way,
            None => {
                let way = self.kind(&look()).way;
                self.piece(dimension, at).set(at, way);
                way
            }
        };
        if let Some(i) = pane {
            self.window.ways[i] = Some(way);
        }
        way
    }

    /// Whether every place of a column from height `lo` to `hi` is open. Stops at the first that is not.
    pub fn all_open(&mut self, dimension: u8, [x, z]: [i32; 2], lo: i32, hi: i32, look: impl Fn(Cell) -> String) -> bool {
        let mut y = lo;
        while y <= hi {
            let top = (y.div_euclid(SIDE) * SIDE + SIDE - 1).min(hi);
            let bits = u8::MAX << y.rem_euclid(SIDE) & u8::MAX >> (SIDE - 1 - top.rem_euclid(SIDE));
            let open = self.piece(dimension, [x, y, z]).open[(x.rem_euclid(SIDE) + SIDE * z.rem_euclid(SIDE)) as usize];
            if open & bits != bits && !(y..=top).all(|y| self.way(dimension, [x, y, z], || look([x, y, z])) == Way::Open) {
                return false;
            }
            y = top + 1;
        }
        true
    }

    pub fn set(&mut self, dimension: u8, at: Cell, way: Way) {
        self.piece(dimension, at).set(at, way);
        if let Some(i) = self.window.at(dimension, &at) {
            self.window.ways[i] = Some(way);
        }
    }

    /// What a block is, by its state.
    pub fn kind(&mut self, state: &str) -> Kind {
        if let Some(k) = self.kinds.get(state) {
            return *k;
        }
        let k = Kind::of(state);
        self.kinds.insert(state.to_string(), k);
        k
    }

    /// To be called on every tick: forgets the pieces whose turn it is.
    pub fn fade(&mut self, tick: u64) {
        self.shut_window();
        let mut i = 0;
        while i < self.pieces.len() {
            if self.pieces[i].turn() != tick % KEPT {
                i += 1;
                continue;
            }
            let gone = self.pieces.swap_remove(i);
            self.index.remove(&gone.key);
            if let Some(moved) = self.pieces.get(i) {
                self.index.insert(moved.key, i);
            }
        }
    }

    pub fn clear(&mut self) {
        self.shut_window();
        self.pieces.clear();
        self.index.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STONE: &str = "minecraft:stone";
    const WATER: &str = "minecraft:water[level=0]";

    #[test]
    fn a_place_is_asked_for_once_a_second() {
        let mut k = Known::default();
        let cells: Vec<Cell> = (0..4000).map(|i| [i % 20 - 10, i / 400 - 5, i / 20 % 20 - 10]).collect();
        let what = |c: &Cell| if (c[0] * 3 + c[1] * 5 + c[2]).rem_euclid(4) == 0 { STONE } else { WATER };
        let mut asked: HashMap<Cell, Vec<u64>> = HashMap::new();
        for tick in 0..60 {
            k.fade(tick);
            // Whether a ship has a window on these places or not, or on some of them.
            if tick % 3 > 0 {
                k.open_window(0, [-10; 3], [tick as i32 - 30; 3]);
            }
            for c in &cells {
                let found = k.way(0, *c, || {
                    asked.entry(*c).or_default().push(tick);
                    what(c).into()
                });
                assert_eq!(found, if what(c) == STONE { Way::Blocked } else { Way::Open }, "{c:?}");
            }
        }
        for ticks in asked.values() {
            assert!(ticks[0] == 0 && ticks[1] <= KEPT && ticks[1..].windows(2).all(|w| w[1] - w[0] == KEPT), "{ticks:?}");
        }
        for tick in 1..60 {
            let n = asked.values().filter(|t| t.contains(&tick)).count();
            assert!(n <= cells.len() / 4, "{n} of {} at once", cells.len());
        }
    }

    #[test]
    fn columns_are_open_where_all_their_places_are() {
        let mut k = Known::default();
        let what = |c: Cell| if c == [3, -9, -2] { STONE } else if c == [3, 12, -2] { "minecraft:lily_pad" } else { WATER };
        for _ in 0..2 {
            for lo in -20..20 {
                for hi in lo..20 {
                    let open = !(lo..=hi).any(|y| y == -9 || y == 12);
                    assert_eq!(k.all_open(0, [3, -2], lo, hi, |c| what(c).into()), open, "{lo} to {hi}");
                    assert!(k.all_open(0, [4, -2], lo, hi, |c| what(c).into()));
                }
            }
        }
        // What is known is not asked for again.
        assert!(k.all_open(0, [3, -2], -8, 11, |_| panic!("known")));
        k.set(0, [3, 12, -2], Way::Open);
        assert!(k.all_open(0, [3, -2], -8, 12, |_| panic!("known")));
        k.set(0, [3, 0, -2], Way::Blocked);
        assert!(!k.all_open(0, [3, -2], -8, 12, |_| panic!("known")));
    }

    #[test]
    fn marks_are_kept_once_and_only_inside() {
        let mut m = Marks::default();
        assert!(!m.has(&[0, 0, 0]));
        m.reset([-3, -2, -1], [1, 2, 3]);
        let all: Vec<Cell> = (0..125).map(|i| [i % 5 - 3, i / 25 - 2, i / 5 % 5 - 1]).collect();
        for c in all.iter().chain(&all) {
            m.mark(*c);
        }
        m.mark([2, 0, 0]);
        assert_eq!(m.cells, all);
        assert!(all.iter().all(|c| m.has(c)) && !m.has(&[2, 0, 0]) && !m.has(&[0, -3, 0]));
        m.reset([0; 3], [1; 3]);
        assert!(m.cells.is_empty() && !m.has(&[0; 3]));
    }

    #[test]
    fn dimensions_are_apart_and_what_broke_is_open() {
        let mut k = Known::default();
        k.open_window(0, [-4; 3], [12; 3]);
        assert_eq!(k.way(0, [-1, 5, 9], || "minecraft:lily_pad".into()), Way::Brittle);
        assert_eq!(k.way(1, [-1, 5, 9], || STONE.into()), Way::Blocked);
        k.set(0, [-1, 5, 9], Way::Open);
        assert_eq!(k.way(0, [-1, 5, 9], || STONE.into()), Way::Open);
        k.clear();
        assert_eq!(k.way(0, [-1, 5, 9], || STONE.into()), Way::Blocked);
    }

    #[test]
    fn blocks_are_what_they_are_twice() {
        let mut k = Known::default();
        for _ in 0..2 {
            assert_eq!(k.kind("minecraft:cave_air"), Kind { way: Way::Open, air: true, wet: false });
            assert_eq!(k.kind(WATER), Kind { way: Way::Open, air: false, wet: true });
            assert_eq!(k.kind("minecraft:sea_pickle[pickles=1,waterlogged=true]"), Kind { way: Way::Brittle, air: false, wet: true });
            assert_eq!(k.kind("minecraft:oak_slab[type=top,waterlogged=false]"), Kind { way: Way::Blocked, air: false, wet: false });
        }
    }
}
