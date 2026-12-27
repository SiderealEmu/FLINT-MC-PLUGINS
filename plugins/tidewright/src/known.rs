//! What the world is like round ships, remembered until it changes.
//!
//! A ship feels for the world with every block of her skin on every tick, so these places are
//! kept in pieces of eight blocks a side, and looking one up costs next to nothing. The server tells
//! in which chunks something changed; pieces in those are forgotten within a second.

use crate::blocks;
use crate::hull::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// A second, in ticks: how long what is known may be out of date.
const KEPT: u64 = 20;
/// Every so many ticks the server is asked what changed.
const ASKS: u64 = 5;
/// A piece that no ship asked about for so many ticks is forgotten.
const IDLE: u64 = 200;
const SIDE: i32 = 8;

/// A box of places, numbered through.
#[derive(Clone, Copy, Default)]
pub struct Span {
    pub lo: Cell,
    pub size: Cell,
}

impl Span {
    pub fn new(lo: Cell, hi: Cell) -> Span {
        Span { lo, size: std::array::from_fn(|i| (hi[i] - lo[i] + 1).max(0)) }
    }

    pub fn len(&self) -> usize {
        self.size.iter().map(|v| *v as usize).product()
    }

    fn at(&self, c: &Cell) -> Option<usize> {
        let [x, y, z] = std::array::from_fn(|i| c[i] - self.lo[i]);
        let [w, h, d] = self.size;
        ((0..w).contains(&x) && (0..h).contains(&y) && (0..d).contains(&z)).then(|| self.number(c))
    }

    /// The number of a place that is known to be in it.
    pub fn number(&self, c: &Cell) -> usize {
        let [x, y, z] = std::array::from_fn(|i| (c[i] - self.lo[i]) as usize);
        x + self.size[0] as usize * (z + self.size[2] as usize * y)
    }
}

/// Places in the world, marked one by one.
#[derive(Default)]
pub struct Marks {
    span: Span,
    /// 0: not marked. 2: marked, and somebody has met it.
    marked: Vec<u8>,
    pub cells: Vec<Cell>,
}

impl Marks {
    /// None is marked any more, and only those from `lo` to `hi` can be.
    pub fn reset(&mut self, lo: Cell, hi: Cell) {
        self.span = Span::new(lo, hi);
        self.marked.clear();
        self.marked.resize(self.span.len(), 0);
        self.cells.clear();
    }

    /// Marks a column from one height to another.
    pub fn mark_column(&mut self, [x, z]: [i32; 2], [lo, hi]: [i32; 2]) {
        for y in lo..=hi {
            let Some(i) = self.span.at(&[x, y, z]) else { continue };
            if self.marked[i] == 0 {
                self.marked[i] = 1;
                self.cells.push([x, y, z]);
            }
        }
    }

    /// Whether it is marked. If so, it counts as met from now on.
    pub fn meet(&mut self, c: &Cell) -> bool {
        let Some(i) = self.span.at(c).filter(|i| self.marked[*i] != 0) else { return false };
        self.marked[i] = 2;
        true
    }

    /// The marked ones that were not met.
    pub fn strange(&self) -> impl Iterator<Item = &Cell> {
        self.cells.iter().filter(|c| self.span.at(c).is_some_and(|i| self.marked[i] == 1))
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
    /// As one byte that is never 0.
    fn pack(self) -> u8 {
        1 | (self.way as u8) << 1 | u8::from(self.air) << 3 | u8::from(self.wet) << 4
    }

    fn unpack(b: u8) -> Option<Kind> {
        let way = [Way::Open, Way::Brittle, Way::Blocked, Way::Blocked][usize::from(b >> 1 & 3)];
        (b != 0).then_some(Kind { way, air: b & 8 != 0, wet: b & 16 != 0 })
    }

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

/// Where the blocks come from.
pub trait World {
    fn block(&self, at: Cell) -> String;
    /// Whether the chunk of this place is loaded. What is not looks like air, and nobody tells when it
    /// comes.
    fn there(&self, at: Cell) -> bool;
}

/// The chunks (x and z) that changed, and the number of the last change.
pub type News = (Vec<[i32; 2]>, u64);

/// The dimension, and the piece's place in it.
type Key = (u8, i32, i32, i32);

struct Piece {
    key: Key,
    /// Something in its chunk changed, or its chunk was not there when it was looked at.
    stale: bool,
    /// The tick in which its chunk was last seen to be there.
    there: u64,
    used: u64,
    /// `Kind`s, packed; 0 where nobody looked yet.
    kinds: [u8; (SIDE * SIDE * SIDE) as usize],
    /// Those of them known to be open: a bit for each height, column by column.
    open: [u8; (SIDE * SIDE) as usize],
}

impl Piece {
    fn new(key: Key) -> Piece {
        Piece { key, stale: false, there: u64::MAX, used: 0, kinds: [0; _], open: [0; _] }
    }

    fn kind(&self, at: Cell) -> Option<Kind> {
        let [x, y, z] = at.map(|v| v.rem_euclid(SIDE));
        Kind::unpack(self.kinds[(x + SIDE * (z + SIDE * y)) as usize])
    }

    fn set(&mut self, at: Cell, kind: Kind) {
        let [x, y, z] = at.map(|v| v.rem_euclid(SIDE));
        self.kinds[(x + SIDE * (z + SIDE * y)) as usize] = kind.pack();
        let column = &mut self.open[(x + SIDE * z) as usize];
        *column = *column & !(1 << y) | u8::from(kind.way == Way::Open) << y;
    }

    fn chunk(&self) -> [i32; 2] {
        [self.key.1.div_euclid(16 / SIDE), self.key.3.div_euclid(16 / SIDE)]
    }

    /// Which of the times in a second that the server is asked is the one to forget it, if it
    /// is stale. Neighbours have different ones, so that a ship does not ask for all that is round her
    /// at once.
    fn turn(&self) -> u64 {
        let (d, x, y, z) = self.key;
        (x + y * 3 + z * 2 + i32::from(d)).rem_euclid((KEPT / ASKS) as i32) as u64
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
    tick: u64,
    /// Up to which change of each dimension this is up to date.
    since: HashMap<u8, u64>,
    /// Counts the times that something stale was forgotten.
    pub news: u64,
}

#[derive(Default)]
struct Window {
    dimension: u8,
    span: Span,
    kinds: Vec<Option<Kind>>,
}

impl Window {
    fn at(&self, dimension: u8, at: &Cell) -> Option<usize> {
        if dimension == self.dimension { self.span.at(at) } else { None }
    }
}

impl Default for Known {
    fn default() -> Known {
        Known {
            pieces: Vec::new(),
            index: HashMap::default(),
            recent: [0; 64],
            window: Window::default(),
            kinds: HashMap::default(),
            tick: 0,
            since: HashMap::new(),
            news: 0,
        }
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
        let piece = &mut self.pieces[*recent];
        piece.used = self.tick;
        piece
    }

    /// A ship is about to look at many places from `lo` to `hi`, most of them more than once.
    pub fn open_window(&mut self, dimension: u8, lo: Cell, hi: Cell) {
        self.window.dimension = dimension;
        self.window.span = Span::new(lo, hi);
        self.window.kinds.clear();
        self.window.kinds.resize(self.window.span.len(), None);
    }

    fn shut_window(&mut self) {
        self.window.span = Span::default();
    }

    /// What is known of a place, or else what stands there in the world.
    pub fn at(&mut self, dimension: u8, at: Cell, world: &impl World) -> Kind {
        let pane = self.window.at(dimension, &at);
        if let Some(kind) = pane.and_then(|i| self.window.kinds[i]) {
            return kind;
        }
        let kind = match self.piece(dimension, at).kind(at) {
            Some(kind) => kind,
            None => {
                let kind = self.kind(&world.block(at));
                let tick = self.tick;
                let piece = self.piece(dimension, at);
                piece.set(at, kind);
                if kind.air && piece.there != tick {
                    piece.there = tick;
                    piece.stale |= !world.there(at);
                }
                kind
            }
        };
        if let Some(i) = pane {
            self.window.kinds[i] = Some(kind);
        }
        kind
    }

    /// Whether every place of a column from height `lo` to `hi` is open. Stops at the first that is not.
    pub fn all_open(&mut self, dimension: u8, [x, z]: [i32; 2], lo: i32, hi: i32, world: &impl World) -> bool {
        let mut y = lo;
        while y <= hi {
            let top = (y.div_euclid(SIDE) * SIDE + SIDE - 1).min(hi);
            let bits = u8::MAX << y.rem_euclid(SIDE) & u8::MAX >> (SIDE - 1 - top.rem_euclid(SIDE));
            let open = self.piece(dimension, [x, y, z]).open[(x.rem_euclid(SIDE) + SIDE * z.rem_euclid(SIDE)) as usize];
            if open & bits != bits && !(y..=top).all(|y| self.at(dimension, [x, y, z], world).way == Way::Open) {
                return false;
            }
            y = top + 1;
        }
        true
    }

    /// Takes a place for this until it is looked at again, within a second.
    pub fn set(&mut self, dimension: u8, at: Cell, kind: Kind) {
        let piece = self.piece(dimension, at);
        piece.set(at, kind);
        piece.stale = true;
        if let Some(i) = self.window.at(dimension, &at) {
            self.window.kinds[i] = Some(kind);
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

    /// To be called on every tick: forgets what is out of date. `changed` tells what changed in a
    /// dimension after the change with this number.
    pub fn fade(&mut self, tick: u64, mut changed: impl FnMut(u8, u64) -> News) {
        self.shut_window();
        self.tick = tick;
        if tick % ASKS != 0 {
            return;
        }
        let mut dimensions: Vec<u8> = self.pieces.iter().map(|p| p.key.0).collect();
        dimensions.sort_unstable();
        dimensions.dedup();
        for d in dimensions {
            let before = self.since.get(&d).copied();
            let (chunks, upto) = changed(d, before.unwrap_or(0));
            self.since.insert(d, upto);
            // Until it is asked for the first time the server does not count the changes.
            if before.is_some() && chunks.is_empty() {
                continue;
            }
            let chunks: HashSet<[i32; 2], QuickBuild> = chunks.into_iter().collect();
            for p in self.pieces.iter_mut().filter(|p| p.key.0 == d) {
                p.stale |= before.is_none() || chunks.contains(&p.chunk());
            }
        }
        let (turn, mut i) = (tick / ASKS % (KEPT / ASKS), 0);
        while i < self.pieces.len() {
            let p = &self.pieces[i];
            if !(p.stale && p.turn() == turn || p.used + IDLE < tick) {
                i += 1;
                continue;
            }
            self.news += u64::from(p.stale);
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
        self.news += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const STONE: &str = "minecraft:stone";
    const WATER: &str = "minecraft:water[level=0]";

    /// A world made by a rule, which keeps count of what it is asked.
    struct Made<F> {
        block: F,
        there: bool,
        asked: RefCell<Vec<Cell>>,
    }

    fn made<F: Fn(Cell) -> &'static str>(block: F) -> Made<F> {
        Made { block, there: true, asked: RefCell::default() }
    }

    impl<F: Fn(Cell) -> &'static str> World for Made<F> {
        fn block(&self, at: Cell) -> String {
            self.asked.borrow_mut().push(at);
            (self.block)(at).into()
        }

        fn there(&self, _: Cell) -> bool {
            self.there
        }
    }

    fn quiet(_: u8, since: u64) -> News {
        (Vec::new(), since)
    }

    #[test]
    fn a_place_is_asked_for_again_when_its_chunk_changed() {
        let mut k = Known::default();
        let cells: Vec<Cell> = (0..4000).map(|i| [i % 20 - 10, i / 400 - 5, i / 20 % 20 - 10]).collect();
        let what = |c: Cell| if (c[0] * 3 + c[1] * 5 + c[2]).rem_euclid(4) == 0 { STONE } else { WATER };
        // From this tick on there is only stone in one of the chunks.
        const TURNS: u64 = 63;
        let changed = |c: &Cell| c[0] < 0 && c[2] >= 0;
        for tick in 0..150 {
            k.fade(tick, |d, since| {
                assert_eq!(d, 0);
                if since < 7 && tick >= TURNS { (vec![[-1, 0], [40, 40]], 7) } else { (Vec::new(), since) }
            });
            // Whether a ship has a window on these places or not, or on some of them.
            if tick % 3 > 0 {
                k.open_window(0, [-10; 3], [(tick % 40) as i32 - 30; 3]);
            }
            let world = made(|c: Cell| if tick >= TURNS && changed(&c) { STONE } else { what(c) });
            for c in &cells {
                let way = k.at(0, *c, &world).way;
                let now = if (world.block)(*c) == STONE { Way::Blocked } else { Way::Open };
                let was = if what(*c) == STONE { Way::Blocked } else { Way::Open };
                assert!(way == now || way == was && tick < TURNS + KEPT, "{c:?} in tick {tick}");
            }
            let asked = world.asked.borrow();
            // (All at first, and once more when the changes are counted.)
            if tick > KEPT {
                assert!(asked.iter().all(changed) && asked.len() <= 700, "{} in tick {tick}", asked.len());
                assert!(asked.is_empty() || (TURNS..TURNS + KEPT).contains(&tick), "tick {tick}");
            }
        }
    }

    #[test]
    fn what_was_not_loaded_and_what_nobody_asks_for_is_forgotten() {
        let mut k = Known::default();
        k.fade(0, quiet);
        k.at(0, [100, 0, 0], &made(|_| WATER));
        k.fade(5, quiet);
        for t in 6..=25 {
            k.fade(t, quiet);
        }
        let away = Made { there: false, ..made(|_| "minecraft:air") };
        assert!(k.at(0, [0; 3], &away).air);
        k.at(0, [100, 0, 0], &made(|_| WATER));
        for t in 26..=45 {
            k.fade(t, quiet);
        }
        assert!(k.at(0, [0; 3], &made(|_| WATER)).wet);
        assert_eq!(k.pieces.len(), 2);
        for t in 46..=45 + IDLE + ASKS {
            k.fade(t, quiet);
        }
        assert_eq!((k.pieces.len(), k.index.len()), (0, 0));
    }

    #[test]
    fn columns_are_open_where_all_their_places_are() {
        let mut k = Known::default();
        let world = made(|c| if c == [3, -9, -2] { STONE } else if c == [3, 12, -2] { "minecraft:lily_pad" } else { WATER });
        let nothing = made(|_| panic!("known"));
        let open = Kind { way: Way::Open, air: false, wet: true };
        for _ in 0..2 {
            for lo in -20..20 {
                for hi in lo..20 {
                    let open = !(lo..=hi).any(|y| y == -9 || y == 12);
                    assert_eq!(k.all_open(0, [3, -2], lo, hi, &world), open, "{lo} to {hi}");
                    assert!(k.all_open(0, [4, -2], lo, hi, &world));
                }
            }
        }
        // What is known is not asked for again.
        assert!(k.all_open(0, [3, -2], -8, 11, &nothing));
        k.set(0, [3, 12, -2], open);
        assert!(k.all_open(0, [3, -2], -8, 12, &nothing));
        k.set(0, [3, 0, -2], Kind { way: Way::Blocked, ..open });
        assert!(!k.all_open(0, [3, -2], -8, 12, &nothing));
    }

    #[test]
    fn marks_are_kept_once_and_only_inside() {
        let mut m = Marks::default();
        assert!(!m.meet(&[0, 0, 0]));
        m.reset([-3, -2, -1], [1, 2, 3]);
        let all: Vec<Cell> = (0..125).map(|i| [i % 5 - 3, i / 25 - 2, i / 5 % 5 - 1]).collect();
        for c in all.iter().chain(&all) {
            m.mark_column([c[0], c[2]], [c[1]; 2]);
        }
        m.mark_column([2, 0], [0; 2]);
        assert_eq!(m.cells, all);
        assert!(m.meet(&all[7]) && m.meet(&all[7]) && !m.meet(&[2, 0, 0]) && !m.meet(&[0, -3, 0]));
        assert!(m.strange().eq(all.iter().filter(|c| **c != all[7])));
        assert!(all.iter().all(|c| m.meet(c)) && m.strange().next().is_none());
        m.reset([0; 3], [1; 3]);
        assert!(m.cells.is_empty() && !m.meet(&[0; 3]));
    }

    #[test]
    fn dimensions_are_apart_and_what_broke_is_open() {
        let mut k = Known::default();
        let (pad, stone) = (made(|_| "minecraft:lily_pad"), made(|_| STONE));
        k.open_window(0, [-4; 3], [12; 3]);
        assert_eq!(k.at(0, [-1, 5, 9], &pad).way, Way::Brittle);
        assert_eq!(k.at(1, [-1, 5, 9], &stone).way, Way::Blocked);
        let air = Kind { way: Way::Open, air: true, wet: false };
        k.set(0, [-1, 5, 9], air);
        assert_eq!(k.at(0, [-1, 5, 9], &stone), air);
        k.clear();
        assert_eq!(k.at(0, [-1, 5, 9], &stone).way, Way::Blocked);
    }

    #[test]
    fn blocks_are_what_they_are_twice() {
        let mut k = Known::default();
        for _ in 0..2 {
            assert_eq!(k.kind("minecraft:cave_air"), Kind { way: Way::Open, air: true, wet: false });
            assert_eq!(k.kind(WATER), Kind { way: Way::Open, air: false, wet: true });
            assert_eq!(k.kind("minecraft:sea_pickle[pickles=1,waterlogged=true]"), Kind { way: Way::Brittle, air: false, wet: true });
            for (way, n) in [Way::Open, Way::Brittle, Way::Blocked].into_iter().flat_map(|w| (0..4).map(move |n| (w, n))) {
                let kind = Kind { way, air: n & 1 != 0, wet: n & 2 != 0 };
                assert_eq!(Kind::unpack(kind.pack()), Some(kind));
            }
            assert_eq!(k.kind("minecraft:oak_slab[type=top,waterlogged=false]"), Kind { way: Way::Blocked, air: false, wet: false });
        }
    }
}
