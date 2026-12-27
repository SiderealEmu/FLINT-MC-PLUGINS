//! A ship's hull: which blocks belong to it, and where in it stays dry.
//!
//! Places are whole-block offsets from the block the ship turns round. In the harbour, before
//! there is such a block, they count from the helm.

use crate::blocks;
use crate::known::{QuickBuild, Span};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

pub type Cell = [i32; 3];

/// The most blocks a ship may have (Flint moves 2048 at once).
pub const MAX_BLOCKS: usize = 2000;
/// How far a ship may reach from its helm.
pub const REACH: i32 = 48;

pub const SIDES: [Cell; 6] = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];

pub fn add(a: Cell, b: Cell) -> Cell {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[derive(Debug, PartialEq)]
pub enum Trouble {
    TooBig,
    TooWide,
    TwoHelms,
}

/// Every block that hangs together with the helm at [0, 0, 0], sides touching. The land and
/// bollards are left behind.
pub fn gather(mut look: impl FnMut(Cell) -> String) -> Result<Vec<(Cell, String)>, Trouble> {
    let mut seen: HashSet<Cell> = HashSet::from([[0; 3]]);
    let mut queue = VecDeque::from([[0; 3]]);
    let mut out = Vec::new();
    while let Some(c) = queue.pop_front() {
        let state = look(c);
        if c != [0; 3] {
            if blocks::is_land(&state) || blocks::id(&state) == blocks::BOLLARD {
                continue;
            }
            if blocks::id(&state) == blocks::HELM {
                return Err(Trouble::TwoHelms);
            }
        }
        if c.iter().any(|v| v.abs() > REACH) {
            return Err(Trouble::TooWide);
        }
        out.push((c, state));
        if out.len() > MAX_BLOCKS {
            return Err(Trouble::TooBig);
        }
        for s in SIDES {
            let n = add(c, s);
            if seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    Ok(out)
}

/// Blocks that touch a ship's only with an edge: they stay behind, which their builder may not
/// expect.
pub fn left_behind(ship: &[(Cell, String)], mut look: impl FnMut(Cell) -> String) -> usize {
    let mine: HashSet<Cell> = ship.iter().map(|(c, _)| *c).collect();
    let mut near = HashSet::new();
    for c in &mine {
        for (i, a) in SIDES.iter().enumerate() {
            for b in SIDES.iter().skip(i + 1) {
                let n = add(add(*c, *a), *b);
                if !mine.contains(&n) {
                    near.insert(n);
                }
            }
        }
    }
    near.into_iter()
        .filter(|c| {
            let s = look(*c);
            !blocks::is_land(&s) && blocks::id(&s) != blocks::BOLLARD && !SIDES.iter().any(|d| mine.contains(&add(*c, *d)))
        })
        .count()
}

/// A room of the ship: empty places water cannot simply stand in, joined to each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    /// Lowest first, which is how they fill.
    pub cells: Vec<Cell>,
    /// How many of them are full of water.
    pub water: f64,
}

impl Room {
    pub fn flooded(&self) -> &[Cell] {
        &self.cells[..(self.water.round() as usize).min(self.cells.len())]
    }

    pub fn dry(&self) -> &[Cell] {
        &self.cells[(self.water.round() as usize).min(self.cells.len())..]
    }
}

/// How water and air get to a place inside a ship's box.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    /// The highest place water has to climb over to get in (`i32::MAX`: there is no way in).
    rim: i32,
    /// The lowest place air has to pass to get out (`i32::MIN`: it cannot).
    sump: i32,
}

// What is known of a place in a `Plan`.
const BLOCK: u8 = 1;
const TIGHT: u8 = 2;
const HATCH: u8 = 4;
const INSIDE: u8 = 8;
/// Already part of a room.
const TAKEN: u8 = 16;
/// Farther out than anybody needs to look.
const BEYOND: u8 = 32;

/// The box a ship is in, place by place, with a layer of open water round it and one of `BEYOND` round that.
struct Plan {
    span: Span,
    is: Vec<u8>,
}

impl Plan {
    fn new(lo: Cell, hi: Cell) -> Plan {
        let span = Span::new(lo.map(|v| v - 2), hi.map(|v| v + 2));
        let mut is = vec![BEYOND; span.len()];
        for y in lo[1] - 1..=hi[1] + 1 {
            for z in lo[2] - 1..=hi[2] + 1 {
                let row = span.number(&[lo[0] - 1, y, z]);
                is[row..row + (hi[0] - lo[0] + 3) as usize].fill(0);
            }
        }
        Plan { span, is }
    }

    fn at(&self, c: &Cell) -> usize {
        self.span.number(c)
    }

    /// The six places round one that is not `BEYOND`.
    fn beside(&self, i: usize) -> [usize; 6] {
        let row = self.span.size[0] as usize;
        let layer = row * self.span.size[2] as usize;
        [i - layer, i + layer, i - row, i + row, i - 1, i + 1]
    }

    /// How water and air get to every place that is none of `closed`, from the open water round the ship.
    fn reach(&self, closed: u8) -> Vec<Way> {
        let mut ways = vec![Way { rim: i32::MAX, sump: i32::MIN }; self.is.len()];
        let [w, h, d] = self.span.size.map(|v| v as usize);
        let layer = w * d;
        // The outermost places by their height, which is where to start.
        let edge = |y: usize| {
            let whole = y == 1 || y == h - 2;
            (1..d - 1).flat_map(move |z| (1..w - 1).filter(move |x| whole || z == 1 || z == d - 2 || *x == 1 || *x == w - 2).map(move |x| x + w * z + layer * y))
        };
        // Inwards, always on by the easiest way first: the first time a place is reached is
        // the best. So all that can be reached over a rim of one height comes before the next height.
        let mut waits: Vec<Vec<usize>> = (0..h).map(|y| if (1..h - 1).contains(&y) { edge(y).collect() } else { Vec::new() }).collect();
        let mut starts = waits.clone();
        for level in 1..h - 1 {
            let mut now = std::mem::take(&mut waits[level]);
            while let Some(i) = now.pop() {
                if ways[i].rim != i32::MAX {
                    continue;
                }
                ways[i].rim = self.span.lo[1] + level as i32;
                for n in self.beside(i) {
                    if self.is[n] & (closed | BEYOND) == 0 && ways[n].rim == i32::MAX {
                        let y = n / layer;
                        if y > level { waits[y].push(n) } else { now.push(n) }
                    }
                }
            }
        }
        for level in (1..h - 1).rev() {
            let mut now = std::mem::take(&mut starts[level]);
            while let Some(i) = now.pop() {
                if ways[i].sump != i32::MIN {
                    continue;
                }
                ways[i].sump = self.span.lo[1] + level as i32;
                for n in self.beside(i) {
                    if self.is[n] & (closed | BEYOND) == 0 && ways[n].sump == i32::MIN {
                        let y = n / layer;
                        if y < level { starts[y].push(n) } else { now.push(n) }
                    }
                }
            }
        }
        ways
    }
}

/// The places by their columns: x and z, and the lowest and highest place of each unbroken piece.
pub fn columns(places: &[Cell]) -> Vec<([i32; 2], [i32; 2])> {
    let mut upright = places.to_vec();
    upright.sort_unstable_by_key(|c| (c[0], c[2], c[1]));
    let mut out: Vec<([i32; 2], [i32; 2])> = Vec::new();
    for [x, y, z] in upright {
        match out.last_mut() {
            Some((at, ends)) if *at == [x, z] && ends[1] + 1 == y => ends[1] = y,
            _ => out.push(([x, z], [y, y])),
        }
    }
    out
}

/// The shape of a hull: what is tight, what is inside, and how it is reached.
#[derive(Clone, Debug, Default)]
pub struct Hull {
    pub blocks: HashMap<Cell, String>,
    pub lo: Cell,
    pub hi: Cell,
    pub rooms: Vec<Room>,
    ways: HashMap<Cell, Way, QuickBuild>,
    /// How many places of each room the sea gets to when it stands as high as this layer, which is
    /// asked on every tick.
    open_at: Option<(i32, Vec<usize>)>,
    /// Blocks with open water on some side of them.
    pub skin: Vec<Cell>,
    /// The same blocks, to look one up; other ships run into them.
    pub shell: Arc<HashSet<Cell, QuickBuild>>,
    /// What each tight block of the skin can bear, in blocks of water over it.
    pub bears: Vec<(Cell, f64)>,
    /// The skin by its columns: x and z, and the lowest and highest block of each piece of it.
    pub columns: Vec<([i32; 2], [i32; 2])>,
    /// Blocks with none: they stand in the dry, like the machines in an engine room.
    pub core: Vec<Cell>,
}

impl Hull {
    pub fn of(list: impl IntoIterator<Item = (Cell, String)>) -> Hull {
        let mut h = Hull { blocks: list.into_iter().collect(), ..Hull::default() };
        h.work_out(&HashSet::new());
        h
    }

    /// Changes a block and works out anew what is inside. Water stays where it is.
    pub fn set(&mut self, c: Cell, state: &str) {
        self.blocks.insert(c, state.to_string());
        self.reshaped();
    }

    /// Works out anew what is inside after `blocks` changed. Water stays where it is.
    pub fn reshaped(&mut self) {
        let wet: HashSet<Cell> = self.rooms.iter().flat_map(|r| r.flooded().iter().copied()).collect();
        self.work_out(&wet);
    }

    /// The places full of water, and none else.
    pub fn flood(&mut self, wet: &HashSet<Cell>) {
        self.work_out(wet);
    }

    fn work_out(&mut self, wet: &HashSet<Cell>) {
        self.open_at = None;
        if self.blocks.is_empty() {
            return;
        }
        for i in 0..3 {
            self.lo[i] = self.blocks.keys().map(|c| c[i]).min().unwrap_or(0);
            self.hi[i] = self.blocks.keys().map(|c| c[i]).max().unwrap_or(0);
        }
        // (A ship is built of a few kinds of blocks, and telling them apart by their names is slow.)
        let mut kinds: HashMap<&str, (u8, f64), QuickBuild> = HashMap::default();
        let mut kind = |s| {
            *kinds.entry(s).or_insert_with(|| {
                let tight = if blocks::is_tight(s) { TIGHT } else { 0 };
                (BLOCK | tight | if blocks::is_hatch(s) { HATCH } else { 0 }, blocks::rated(s))
            })
        };
        let mut plan = Plan::new(self.lo, self.hi);
        let mut open_hatches = Vec::new();
        for (c, s) in &self.blocks {
            let (is, _) = kind(s.as_str());
            let i = plan.at(c);
            plan.is[i] |= is;
            if is & (HATCH | TIGHT) == HATCH {
                open_hatches.push(i);
            }
        }
        // Shut every hatch, and what is inside then is inside for good. How water gets there
        // is worked out with the hatches as they are.
        let mut ways = plan.reach(TIGHT | HATCH);
        let places = |lo: Cell, hi: Cell| (lo[0]..=hi[0]).flat_map(move |x| (lo[1]..=hi[1]).flat_map(move |y| (lo[2]..=hi[2]).map(move |z| [x, y, z])));
        for c in places(self.lo, self.hi) {
            let i = plan.at(&c);
            if plan.is[i] & (TIGHT | HATCH) == 0 && (ways[i].rim > c[1] || ways[i].sump < c[1]) {
                plan.is[i] |= INSIDE;
            }
        }
        if !open_hatches.is_empty() {
            ways = plan.reach(TIGHT);
        }
        open_hatches.retain(|i| plan.beside(*i).iter().any(|n| plan.is[*n] & INSIDE != 0));
        for i in open_hatches {
            plan.is[i] |= INSIDE;
        }
        let inside: Vec<Cell> = places(self.lo, self.hi).filter(|c| plan.is[plan.at(c)] & INSIDE != 0).collect();
        self.ways = inside.iter().map(|c| (*c, ways[plan.at(c)])).collect();
        // Rooms.
        self.rooms.clear();
        for start in inside {
            let i = plan.at(&start);
            if plan.is[i] & TAKEN != 0 {
                continue;
            }
            plan.is[i] |= TAKEN;
            let mut cells = vec![start];
            let mut i = 0;
            while i < cells.len() {
                for s in SIDES {
                    let n = add(cells[i], s);
                    let at = plan.at(&n);
                    if plan.is[at] & (INSIDE | TAKEN) == INSIDE {
                        plan.is[at] |= TAKEN;
                        cells.push(n);
                    }
                }
                i += 1;
            }
            cells.sort_unstable_by_key(|c| (c[1], c[0], c[2]));
            let water = cells.iter().filter(|c| wet.contains(*c)).count() as f64;
            self.rooms.push(Room { cells, water });
        }
        (self.skin, self.core) = self.blocks.keys().partition(|c| plan.beside(plan.at(c)).iter().any(|n| plan.is[*n] & (INSIDE | BLOCK) == 0));
        self.skin.sort_unstable();
        self.bears = self.skin.iter().map(|c| (*c, kind(&self.blocks[c]))).filter(|(_, k)| k.0 & TIGHT != 0).map(|(c, k)| (c, k.1)).collect();
        self.columns = columns(&self.skin);
        self.shell = Arc::new(self.skin.iter().copied().collect());
        self.core.sort_unstable();
    }

    /// Whether the sea gets to a place inside when it stands as high as layer `line`.
    pub fn exposed(&self, c: &Cell, line: i32) -> bool {
        self.ways.get(c).is_some_and(|w| w.rim <= line && w.sump >= c[1])
    }

    /// How many places of each room the sea gets to.
    fn opened(&mut self, line: i32) -> &[usize] {
        if self.open_at.as_ref().is_none_or(|o| o.0 != line) {
            self.open_at = Some((line, self.rooms.iter().map(|r| r.cells.iter().filter(|c| self.exposed(c, line)).count()).collect()));
        }
        self.open_at.as_ref().map_or(&[], |o| &o.1)
    }

    /// Whether the sea pours into some room. No pump is a match for that.
    pub fn open(&mut self, line: i32) -> bool {
        self.opened(line).iter().any(|n| *n > 0)
    }

    /// Whether water in a place runs out by itself when the sea is no higher than `line`.
    fn drains(&self, c: &Cell, line: i32) -> bool {
        c[1] > line && self.ways.get(c).is_some_and(|w| w.rim <= c[1])
    }

    /// One tick of water coming in where the hull is open, at `rate` places a tick, and running
    /// out where it can. True when some place changed from dry to wet or back.
    pub fn seep(&mut self, line: i32, rate: f64) -> bool {
        let mut goals: Vec<(f64, bool)> = self.opened(line).iter().map(|n| (*n as f64, false)).collect();
        for (r, goal) in self.rooms.iter().zip(&mut goals) {
            goal.1 = r.water > 0.0 && r.flooded().last().is_some_and(|c| self.drains(c, line));
        }
        let mut changed = false;
        for (r, (open, runs)) in self.rooms.iter_mut().zip(goals) {
            let was = r.water.round();
            if r.water < open {
                r.water = (r.water + rate).min(open);
            } else if runs {
                r.water = (r.water - rate).max(0.0);
            }
            changed |= was != r.water.round();
        }
        changed
    }

    /// Takes this much water out of the rooms, or lets it into the lowest one that has space.
    pub fn pump(&mut self, mut out: f64) {
        for r in &mut self.rooms {
            let d = out.clamp(r.water - r.cells.len() as f64, r.water);
            r.water -= d;
            out -= d;
            if out.abs() < 1e-9 {
                break;
            }
        }
    }

    /// Every place inside.
    pub fn places(&self) -> Vec<Cell> {
        self.rooms.iter().flat_map(|r| r.cells.iter().copied()).collect()
    }

    pub fn water(&self) -> f64 {
        self.rooms.iter().map(|r| r.water).sum()
    }

    pub fn wet(&self) -> Vec<Cell> {
        self.rooms.iter().flat_map(|r| r.flooded().iter().copied()).collect()
    }

    /// The places that must look dry: rooms without water, and the blocks that stand in them.
    pub fn dry(&self) -> Vec<Cell> {
        self.rooms.iter().flat_map(|r| r.dry().iter().copied()).chain(self.core.iter().copied()).collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A box of planks with nothing in it, from `a` to `b`.
    pub fn shell(a: Cell, b: Cell, of: &str) -> HashMap<Cell, String> {
        let mut out = HashMap::new();
        for x in a[0]..=b[0] {
            for y in a[1]..=b[1] {
                for z in a[2]..=b[2] {
                    if x == a[0] || x == b[0] || y == a[1] || y == b[1] || z == a[2] || z == b[2] {
                        out.insert([x, y, z], of.to_string());
                    }
                }
            }
        }
        out
    }

    const PLANKS: &str = "minecraft:oak_planks";

    #[test]
    fn columns_are_the_skin() {
        let mut b = shell([0, 0, 0], [4, 4, 6], PLANKS);
        b.insert([2, 6, 2], PLANKS.into());
        b.insert([2, 7, 2], PLANKS.into());
        let h = Hull::of(b);
        let mut all: Vec<Cell> = h.columns.iter().flat_map(|([x, z], [lo, hi])| (*lo..=*hi).map(move |y| [*x, y, *z])).collect();
        all.sort_unstable();
        assert_eq!(all, h.skin);
        assert!(h.columns.contains(&([0, 0], [0, 4])) && h.columns.contains(&([2, 2], [6, 7])));
    }

    #[test]
    fn a_closed_hull_is_dry_at_any_depth() {
        let h = Hull::of(shell([0, 0, 0], [4, 4, 6], PLANKS));
        assert_eq!((h.rooms.len(), h.rooms[0].cells.len()), (1, 45));
        assert!(!h.exposed(&[1, 1, 1], 1000));
        assert_eq!((h.skin.len(), h.core.len()), (5 * 5 * 7 - 45, 0));
    }

    #[test]
    fn an_open_boat_fills_over_its_rim() {
        let mut b = shell([0, 0, 0], [4, 3, 6], PLANKS);
        b.retain(|c, _| c[1] < 3);
        let mut h = Hull::of(b);
        // Two layers inside (y 1 and 2), and the rim is layer 3.
        assert_eq!(h.rooms[0].cells.len(), 3 * 5 * 2);
        assert!(!h.exposed(&[1, 1, 1], 2) && h.exposed(&[1, 1, 1], 3));
        for _ in 0..100 {
            h.seep(2, 0.5);
        }
        assert_eq!(h.water(), 0.0);
        for _ in 0..100 {
            h.seep(3, 0.5);
        }
        assert_eq!(h.water(), 30.0);
        h.pump(12.0);
        assert_eq!((h.water(), h.wet().len(), h.dry().len()), (18.0, 18, 12));
    }

    #[test]
    fn a_hole_in_the_floor_is_a_moon_pool() {
        let mut b = shell([0, 0, 0], [4, 4, 4], PLANKS);
        b.remove(&[2, 0, 2]);
        let mut h = Hull::of(b.clone());
        assert_eq!(h.rooms[0].cells.len(), 28, "the hole itself stays dry too");
        h.seep(1000, 5.0);
        assert_eq!(h.water(), 0.0, "the air has no way out");
        // With a hatch open at the top as well it does.
        b.insert([2, 4, 2], "minecraft:oak_trapdoor[open=true]".into());
        let mut h = Hull::of(b);
        h.seep(1000, 5.0);
        assert_eq!(h.water(), 5.0);
        h.set([2, 4, 2], "minecraft:oak_trapdoor[open=false]");
        assert_eq!(h.water(), 5.0, "and shutting it does not dry her");
    }

    #[test]
    fn hatches_let_the_sea_in_and_airlocks_hold_it() {
        let hatch = |open: &str| format!("minecraft:iron_trapdoor[half=top,open={open}]");
        let mut b = shell([0, 0, 0], [4, 4, 8], PLANKS);
        // A wall with a door makes a lock of one end.
        for x in 1..4 {
            for y in 1..4 {
                b.insert([x, y, 6], PLANKS.into());
            }
        }
        b.insert([2, 1, 6], "minecraft:iron_door[half=lower,open=false]".into());
        b.insert([2, 4, 7], hatch("false"));
        let mut h = Hull::of(b);
        assert_eq!(h.rooms.iter().map(|r| r.cells.len()).collect::<Vec<_>>(), [45, 9]);
        h.set([2, 4, 7], &hatch("true"));
        for _ in 0..50 {
            h.seep(1000, 0.5);
        }
        // The hatch's own place counts too, now that one can swim through it.
        assert!(h.water() >= 9.0 && h.water() <= 10.0, "{}", h.water());
        h.set([2, 4, 7], &hatch("false"));
        assert_eq!(h.water(), 9.0, "shut in, it stays");
        h.set([2, 1, 6], "minecraft:iron_door[half=lower,open=true]");
        assert_eq!((h.rooms.len(), h.water()), (1, 9.0), "and spreads through the inner door");
    }

    #[test]
    fn water_runs_out_of_a_hole_above_the_sea() {
        let mut b = shell([0, 0, 0], [4, 4, 4], PLANKS);
        b.insert([4, 1, 2], "minecraft:oak_trapdoor[open=true]".into());
        b.insert([2, 4, 2], "minecraft:oak_trapdoor[open=true]".into());
        let mut h = Hull::of(b);
        h.seep(4, 100.0);
        assert!(h.water() > 20.0);
        for _ in 0..100 {
            h.seep(-3, 1.0);
        }
        assert_eq!(h.water(), 0.0);
    }

    #[test]
    fn gathering_leaves_the_land_and_bollards() {
        let world = |c: Cell| match c {
            [0, 0, 0] => "tidewright:helm[facing=north]".to_string(),
            [x, -1, 0] if (-2..=2).contains(&x) => PLANKS.into(),
            [3, -1, 0] => blocks::BOLLARD.into(),
            [x, -1, 0] if x > 3 => PLANKS.into(),
            [_, y, _] if y < -1 => "minecraft:sand".into(),
            _ => "minecraft:water[level=0]".into(),
        };
        assert_eq!(gather(world).unwrap().len(), 6);
        assert_eq!(gather(|c| if c == [0; 3] { "tidewright:helm".into() } else { PLANKS.into() }), Err(Trouble::TooBig));
        assert_eq!(gather(|c| if c[0] == 1 { "tidewright:helm".into() } else { "minecraft:air".into() }), Err(Trouble::TwoHelms));
    }

    #[test]
    fn what_hangs_on_by_an_edge_stays_behind() {
        let look = |c: Cell| match c {
            [0..=2, 0, 0] | [3, 1, 0] => "minecraft:oak_planks".to_string(),
            [0, -1, _] => "minecraft:sand".into(),
            _ => "minecraft:air".into(),
        };
        let ship = gather(look).unwrap();
        assert_eq!((ship.len(), left_behind(&ship, look)), (3, 1));
    }
}
