//! The land of the village. Once its place is chosen, the ground is shaped for the village as it will be
//! at the very end: even where the houses will stand, gentle along their paths, and without cliffs in
//! between. It is no lawn: whatever is gentle already stays as it was. Trees are felled whole, crown and
//! all, and where snow lay there is snow again.
//!
//! All of it is worked out on a copy of the land and then put into the world chunk by chunk, a little
//! each tick. What a player may have touched, and what stands there, is never changed.

use crate::land::{self, Built, Ground, Watch, short};
use flint_plugin::prelude::*;
use flint_plugin::{AreaPlacing, BlockArea, ChunkPos};
use std::collections::{HashMap, HashSet, VecDeque};

/// How far from the fire the land is shaped. (Within the land that has to be new, see `village::NEW`.)
pub const REACH: i32 = 62;
/// So far no step is higher than one can walk; beyond, the land goes over into what there is.
const GENTLE: f64 = 50.0;
const WIDE: usize = (2 * REACH + 1) as usize;
/// Trees with wood beyond this stay, since their crowns may reach out of the copy.
const WHOLE: f64 = (REACH - 8) as f64;
/// Half of how wide the ground is made even along a path.
const VERGE: f64 = 2.5;
/// How far down the first firm block may be.
const DEEP: i32 = 60;

const AIR: u8 = 1;
/// Stands on the ground: see `land::above_ground`.
const OVER: u8 = 2;
const WET: u8 = 4;
const BUILT: u8 = 8;
const WOOD: u8 = 16;
const CROWN: u8 = 32;
const SNOW: u8 = 64;

fn class(block: &str) -> u8 {
    let id = short(block);
    let mut c = 0;
    if matches!(id, "air" | "cave_air" | "void_air") {
        return AIR | OVER;
    }
    if land::above_ground(id) {
        c |= OVER;
    }
    let g = Ground::of(0, block);
    c |= if g.wet { WET } else { 0 } | if g.built && c & OVER == 0 { BUILT } else { 0 };
    if id.ends_with("_log") || id.ends_with("_wood") || id.ends_with("mushroom_stem") || id == "mangrove_roots" {
        c |= WOOD;
    }
    if id.ends_with("_leaves") || id.ends_with("mushroom_block") || matches!(id, "vine" | "bee_nest" | "cocoa" | "pale_hanging_moss") {
        c |= CROWN;
    }
    if id == "snow" {
        c |= SNOW;
    }
    c
}

/// Something that wants the ground at a height of its own.
#[derive(Clone, Debug)]
enum Even {
    /// Under a house, from corner to corner.
    Plot { from: (i32, i32), to: (i32, i32), y: f64 },
    /// Along a path, which rises evenly.
    Way { a: (f64, f64, f64), b: (f64, f64, f64) },
}

impl Even {
    /// How far a column is from it, and the height it wants there.
    fn wants(&self, x: i32, z: i32) -> (f64, f64) {
        match self {
            Even::Plot { from, to, y } => {
                let (dx, dz) = ((from.0 - x).max(x - to.0).max(0), (from.1 - z).max(z - to.1).max(0));
                ((dx as f64).hypot(dz as f64), *y)
            }
            Even::Way { a, b } => {
                let (ux, uz) = (b.0 - a.0, b.1 - a.1);
                let t = (((x as f64 - a.0) * ux + (z as f64 - a.1) * uz) / (ux * ux + uz * uz).max(1.0)).clamp(0.0, 1.0);
                let far = (x as f64 - a.0 - ux * t).hypot(z as f64 - a.1 - uz * t);
                ((far - VERGE).max(0.0), a.2 + (b.2 - a.2) * t)
            }
        }
    }
}

/// How much higher or lower the land may be so far from something even: one can walk everywhere in
/// the village, and `out`, as far as that is from the fire, it goes over into the land there is.
fn slope(far: f64, out: f64) -> f64 {
    far * 0.55 + far * far * 0.08 * ((out - 42.0) / 10.0).clamp(0.0, 1.0)
}

/// The land as it is, one chunk.
struct Part {
    min: i32,
    palette: Vec<String>,
    kinds: Vec<u8>,
    blocks: Vec<u16>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Column {
    /// The height of the ground, and the height it gets.
    y: i32,
    new: i32,
    top: i32,
    wet: bool,
    /// Nothing may be changed here.
    fixed: bool,
    /// A lamp or a step of an old path is taken away: what stands so high over the ground.
    ours: i32,
    /// Something is built there, and how high says nothing about the ground beside it.
    roof: bool,
    /// Bare earth beside the plaza, where its building took the grass away.
    corner: bool,
    snow: bool,
    biome: u16,
}

#[derive(Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Read,
    Plan,
    Smooth(u32),
    Fell,
    Lay(i32),
    Put(usize),
}

/// What is known of the village while its land is shaped.
pub struct Plan<'a> {
    pub home: &'a Built,
    /// The houses that stand. The ground is made even right up to their walls.
    pub stand: Vec<Built>,
    /// Whatever else of ours stands, and building sites with their stakes and piles. Nothing is
    /// changed there or right beside it.
    pub sites: Vec<Built>,
    /// Those to come: each with the plots it may get, the best first.
    pub come: Vec<Vec<Built>>,
    /// The trees round the fire are felled.
    pub fell: f64,
    /// Lamps, steps and paths of the village are taken up, because they are laid anew.
    pub again: bool,
    /// Whether a column may be changed.
    pub free: &'a dyn Fn(i32, i32) -> bool,
}

#[derive(Default)]
pub struct Shape {
    stage: Stage,
    chunks: Vec<ChunkPos>,
    parts: HashMap<(i32, i32), Part>,
    land: Vec<Column>,
    heights: Vec<f64>,
    biomes: Vec<String>,
    /// From which height on it snows, for each of them.
    white: Vec<Option<i32>>,
    /// What changes, chunk by chunk, in this order.
    edits: HashMap<(i32, i32), Vec<(i32, i32, i32, String)>>,
    /// Blocks that are felled.
    felled: HashSet<(i32, i32, i32)>,
    pub changed: u32,
}

fn cells() -> impl Iterator<Item = (i32, i32)> {
    (-REACH..=REACH).flat_map(|v| (-REACH..=REACH).map(move |u| (u, v)))
}

fn at(u: i32, v: i32) -> Option<usize> {
    (u.abs() <= REACH && v.abs() <= REACH).then(|| (u + REACH) as usize + (v + REACH) as usize * WIDE)
}

/// How high a house may stand over the fire, or how low under it, so that the way there is gentle.
pub fn climb(far: f64) -> i32 {
    (((far - 18.0) * 0.34) as i32).clamp(1, 9)
}

/// The height of a house so that one can walk from its neighbours' to it.
pub fn beside(b: &Built, others: &[Built]) -> i32 {
    let (from, to) = b.bounds();
    others.iter().fold(b.y, |y, o| {
        let (a, c) = o.bounds();
        let gap = (a.x - to.x).max(from.x - c.x).max((a.z - to.z).max(from.z - c.z)) - 4;
        let most = (gap as f64 * 0.55).max(1.0) as i32;
        y.clamp(o.y - most, o.y + most)
    })
}

/// Where the path to a house begins and ends: at the edge of the plaza, and before its door.
pub fn way(home: &Built, b: &Built) -> Option<(Location, Location)> {
    let (m, door) = (home.middle(), b.spot("guest")?);
    let far = land::flat(&m, &door).max(1.0);
    let edge = |r: f64, y: i32| Location { y: y as f64 + 1.0, ..m.offset((door.x - m.x) / far * r, 0.0, (door.z - m.z) / far * r) };
    Some((edge(8.6, home.y), edge((far - 5.0).max(9.0), b.y)))
}

impl Shape {
    fn kind(&self, x: i32, y: i32, z: i32) -> u8 {
        let Some(p) = self.parts.get(&(x >> 4, z >> 4)) else { return AIR | OVER };
        p.at(x, y, z).map_or(AIR | OVER, |i| p.kinds[i as usize])
    }

    fn block(&self, x: i32, y: i32, z: i32) -> &str {
        self.parts.get(&(x >> 4, z >> 4)).and_then(|p| Some(p.palette[p.at(x, y, z)? as usize].as_str())).unwrap_or("minecraft:air")
    }

    fn edit(&mut self, x: i32, y: i32, z: i32, block: &str) {
        self.edits.entry((x >> 4, z >> 4)).or_default().push((x, y, z, block.into()));
    }

    /// Goes on, one step a tick. The land has to be loaded. True: it is done.
    pub fn work(&mut self, plan: &Plan, watch: &Watch) -> bool {
        let d = plan.home.dim();
        let (x0, z0) = (plan.home.x, plan.home.z);
        match self.stage {
            Stage::Read => {
                if self.chunks.is_empty() {
                    self.chunks = d.chunks((x0 - REACH, z0 - REACH), (x0 + REACH, z0 + REACH));
                }
                while let Some(c) = self.chunks.iter().find(|c| !self.parts.contains_key(&(c.x, c.z))).copied() {
                    let Some(read) = server::read_chunk(c) else { return false };
                    self.take(&c, read, x0, z0);
                    if watch.is_over() {
                        return false;
                    }
                }
                self.stage = Stage::Plan;
            }
            Stage::Plan => {
                self.look(plan);
                self.plan(plan);
                self.stage = Stage::Smooth(0);
            }
            Stage::Smooth(n) => {
                self.smooth(12);
                self.stage = if n < 7 { Stage::Smooth(n + 1) } else { Stage::Fell };
            }
            Stage::Fell => {
                self.settle(x0, z0);
                self.fell(plan);
                self.stage = Stage::Lay(-REACH);
            }
            Stage::Lay(row) => {
                for v in row..=REACH {
                    if watch.is_over() {
                        self.stage = Stage::Lay(v);
                        return false;
                    }
                    self.lay(x0, z0, v);
                }
                self.parts.clear();
                self.stage = Stage::Put(0);
            }
            Stage::Put(n) => {
                for k in n..self.chunks.len() {
                    if watch.is_over() {
                        self.stage = Stage::Put(k);
                        return false;
                    }
                    let c = self.chunks[k];
                    self.put(&c, plan);
                }
                return true;
            }
        }
        false
    }

    fn take(&mut self, c: &ChunkPos, read: flint_plugin::ChunkBlocks, x0: i32, z0: i32) {
        self.land.resize(WIDE * WIDE, Column::default());
        let kinds: Vec<u8> = read.palette.iter().map(|p| class(p)).collect();
        let biomes: Vec<u16> = read
            .biomes
            .iter()
            .map(|b| {
                self.biomes.iter().position(|k| k == b).unwrap_or_else(|| {
                    self.biomes.push(b.clone());
                    self.biomes.len() - 1
                }) as u16
            })
            .collect();
        let p = Part { min: read.min_y, palette: read.palette, kinds, blocks: read.blocks };
        for k in 0..256 {
            let (x, z) = (c.x * 16 + k % 16, c.z * 16 + k / 16);
            let Some(i) = at(x - x0, z - z0) else { continue };
            let top = read.surface[k as usize];
            let kind = |y: i32| p.at(x, y, z).map_or(AIR | OVER, |i| p.kinds[i as usize]);
            let mut y = top;
            while y > top - DEEP && kind(y) & OVER != 0 {
                y -= 1;
            }
            let g = kind(y);
            self.land[i] = Column { y, new: y, top, wet: g & WET != 0, fixed: g & (WET | BUILT | OVER) != 0, ours: 0, corner: false, roof: g & BUILT != 0, snow: kind(top) & SNOW != 0, biome: biomes[read.surface_biomes[k as usize] as usize] };
        }
        self.parts.insert((c.x, c.z), p);
    }

    /// Which columns may be changed, and which biomes have snow.
    fn look(&mut self, plan: &Plan) {
        let (x0, z0) = (plan.home.x, plan.home.z);
        let boxes: Vec<_> = plan.stand.iter().chain([plan.home]).map(|b| (b.bounds(), 0)).chain(plan.sites.iter().map(|b| (b.bounds(), 2))).collect();
        let mut white: Vec<(u32, u32, i32)> = vec![(0, 0, i32::MAX); self.biomes.len()];
        for (u, v) in cells() {
            let (x, z) = (x0 + u, z0 + v);
            let i = at(u, v).unwrap_or(0);
            let mut c = self.land[i];
            let id = |y: i32| short(self.block(x, y, z)).to_string();
            // The ground under a lamp or a step of our paths.
            let lamp = c.roof && id(c.y) == "lantern" && id(c.y - 1) == "spruce_fence" && id(c.y - 2) == "cobblestone_wall";
            let down = if lamp { 3 } else { (c.roof && id(c.y) == "cobblestone_slab") as i32 };
            c.roof &= down == 0 && id(c.y) != "dirt_path";
            c.y -= down;
            c.new = c.y;
            // (The plaza is round: what was cleared in its corners is land like all of it.)
            let corner = plan.home.reaches(x, z, 0) && (u as f64).hypot(v as f64) > 8.7;
            c.corner = corner && id(c.y) == "dirt";
            let taken = !corner && boxes.iter().any(|((a, b), m)| (a.x - m..=b.x + m).contains(&x) && (a.z - m..=b.z + m).contains(&z));
            if taken || !(plan.free)(x, z) {
                c.fixed = true;
            } else if plan.again && (down > 0 || id(c.y) == "dirt_path") {
                (c.ours, c.fixed) = (down, false);
            }
            let w = &mut white[c.biome as usize];
            if !c.wet {
                w.0 += 1;
                if c.snow {
                    *w = (w.0, w.1 + 1, w.2.min(c.y));
                }
            }
            self.land[i] = c;
        }
        self.white = white.into_iter().map(|(all, snow, low)| (snow * 3 > all).then_some(low)).collect();
    }

    /// The middle height of a plot, and how much of it is no good.
    fn plot(&self, b: &Built, x0: i32, z0: i32) -> Option<(i32, f64)> {
        let (from, to) = b.bounds();
        let all: Vec<Column> = (from.x..=to.x).flat_map(|x| (from.z..=to.z).filter_map(move |z| at(x - x0, z - z0))).map(|i| self.land[i]).collect();
        let mut y: Vec<i32> = all.iter().map(|c| c.y).collect();
        y.sort_unstable();
        Some((*y.get(y.len() / 2)?, all.iter().filter(|c| c.fixed).count() as f64 / all.len() as f64))
    }

    /// What height each column gets.
    fn plan(&mut self, plan: &Plan) {
        let (x0, z0) = (plan.home.x, plan.home.z);
        let plot = |b: &Built, margin: i32| {
            let (from, to) = b.bounds();
            Even::Plot { from: (from.x - margin, from.z - margin), to: (to.x + margin, to.z + margin), y: b.y as f64 }
        };
        let mut even = vec![plot(plan.home, 1)];
        let mut houses: Vec<Built> = plan.stand.iter().chain(&plan.sites).cloned().collect();
        for plots in &plan.come {
            // (The same rule as for a plot that is staked.)
            let clear = |b: &Built| !houses.iter().any(|h| h.reaches(b.x, b.z, 9));
            let judged = plots.iter().filter(|b| clear(b)).filter_map(|b| self.plot(b, x0, z0).map(|(y, bad)| (b, y, bad)));
            let mut best: Option<(&Built, i32, f64)> = None;
            for j in judged {
                if best.as_ref().is_none_or(|b| j.2 + 0.1 < b.2) {
                    best = Some(j);
                }
            }
            if let Some((b, y, _)) = best {
                let up = climb(land::flat(&plan.home.middle(), &b.middle()));
                let b = Built { y: y.clamp(plan.home.y - up, plan.home.y + up), ..b.clone() };
                houses.push(Built { y: beside(&b, &houses), ..b });
            }
        }
        for b in &houses {
            even.push(plot(b, 2));
            if let Some((a, b)) = way(plan.home, b) {
                even.push(Even::Way { a: (a.x - 0.5, a.z - 0.5, a.y - 1.0), b: (b.x - 0.5, b.z - 0.5, b.y - 1.0) });
            }
        }
        self.heights = self.land.iter().map(|c| c.y as f64).collect();
        for (u, v) in cells() {
            let Some(i) = at(u, v) else { continue };
            if self.land[i].fixed {
                continue;
            }
            let (mut low, mut high) = (f64::MIN, f64::MAX);
            let (mut sum, mut weight) = (0.0, 0.0);
            let out = (u as f64).hypot(v as f64);
            // A path gives way to the houses it goes past.
            let (mut here, mut path) = (None, None);
            let (mut under, mut over) = (f64::MIN, f64::MAX);
            for e in &even {
                let (far, y) = e.wants(x0 + u, z0 + v);
                let (a, b) = (y - slope(far, out), y + slope(far, out));
                if matches!(e, Even::Plot { .. }) {
                    (under, over) = (under.max(a), over.min(b));
                    here = here.or((far == 0.0).then_some(y));
                } else if far == 0.0 {
                    path = path.or(Some(y));
                }
                (low, high) = (low.max(a), high.min(b));
                let w = 1.0 / (far + 0.1).powi(3);
                (sum, weight) = (sum + y * w, weight + w);
            }
            let h = self.heights[i];
            self.heights[i] = match (here, path) {
                (Some(y), _) => y,
                (_, Some(y)) if under <= over => y.clamp(under, over),
                _ if low > high => sum / weight,
                _ => h.clamp(low, high),
            };
            // What is even stays so while the rest is smoothed.
            self.land[i].new = if here.is_some() { i32::MAX } else { i32::MIN };
        }
    }

    /// Takes cliffs apart: what is too high for a step goes half to the one side and half to the other.
    fn smooth(&mut self, times: u32) {
        const STEP: f64 = 0.75;
        let still = |c: &Column, u: i32, v: i32| c.fixed || c.new == i32::MAX || (u as f64).hypot(v as f64) > GENTLE;
        for _ in 0..times {
            for (u, v) in cells() {
                let Some(i) = at(u, v) else { continue };
                for (du, dv) in [(1, 0), (0, 1)] {
                    let Some(j) = at(u + du, v + dv) else { continue };
                    let gap = self.heights[j] - self.heights[i];
                    // (Down to the water a bank may be steep.)
                    if gap.abs() <= STEP || [i, j].iter().any(|k| self.land[*k].wet || self.land[*k].roof) {
                        continue;
                    }
                    let more = gap - STEP.copysign(gap);
                    match (still(&self.land[i], u, v), still(&self.land[j], u + du, v + dv)) {
                        (true, true) => {}
                        (true, false) => self.heights[j] -= more,
                        (false, true) => self.heights[i] += more,
                        (false, false) => {
                            self.heights[i] += more / 2.0;
                            self.heights[j] -= more / 2.0;
                        }
                    }
                }
            }
        }
    }

    /// The heights in whole blocks. Nothing beside water goes below it.
    fn settle(&mut self, x0: i32, z0: i32) {
        for (u, v) in cells() {
            let Some(i) = at(u, v) else { continue };
            let c = self.land[i];
            self.land[i].new = if c.fixed { c.y } else { self.heights[i].round() as i32 };
            // A step that was gentle before is no reason to move a single block.
            if !c.fixed && c.new == i32::MIN && (self.heights[i] - c.y as f64).abs() < 0.75 {
                self.land[i].new = c.y;
            }
        }
        for (u, v) in cells() {
            let Some(i) = at(u, v) else { continue };
            if !self.land[i].wet {
                continue;
            }
            // (The water under the ice is as high as the ice.)
            let y = self.land[i].y;
            debug_assert!(self.kind(x0 + u, y, z0 + v) & WET != 0 || self.parts.is_empty());
            for (du, dv) in (-2..=2).flat_map(|a| (-2..=2).map(move |b| (a, b))) {
                if let Some(c) = at(u + du, v + dv).map(|j| &mut self.land[j])
                    && !c.fixed
                    && c.y >= y
                {
                    c.new = c.new.max(y);
                }
            }
        }
    }

    /// Which trees go: those round the fire, and those whose ground moves.
    fn fell(&mut self, plan: &Plan) {
        let (x0, z0) = (plan.home.x, plan.home.z);
        let mut seen: HashSet<(i32, i32, i32)> = HashSet::new();
        let mut kept: Vec<(i32, i32, i32)> = Vec::new();
        let mut gone: Vec<(i32, i32, i32)> = Vec::new();
        for (u, v) in cells() {
            let Some(c) = at(u, v).map(|i| self.land[i]) else { continue };
            for y in c.y + 1..=c.top {
                let p = (x0 + u, y, z0 + v);
                if self.kind(p.0, p.1, p.2) & WOOD == 0 || !seen.insert(p) {
                    continue;
                }
                // All of the tree.
                let mut tree = vec![p];
                let (mut goes, mut stays) = (false, false);
                let mut n = 0;
                while let Some(&(x, y, z)) = tree.get(n) {
                    n += 1;
                    let (u, v) = (x - x0, z - z0);
                    let far = (u as f64).hypot(v as f64);
                    match at(u, v).map(|i| self.land[i]) {
                        // (One over the water may go.)
                        Some(c) => {
                            goes |= far <= plan.fell || c.new != c.y;
                            stays |= far > WHOLE || c.fixed && !c.wet || !(plan.free)(x, z);
                        }
                        None => stays = true,
                    }
                    for (dx, dy, dz) in (-1..=1).flat_map(|a| (-1..=1).flat_map(move |b| (-1..=1).map(move |c| (a, b, c)))) {
                        let q = (x + dx, y + dy, z + dz);
                        if self.kind(q.0, q.1, q.2) & WOOD != 0 && seen.insert(q) {
                            tree.push(q);
                        }
                    }
                }
                if goes && !stays {
                    gone.extend(tree);
                } else {
                    // Its ground stays too.
                    for (x, _, z) in &tree {
                        if let Some(c) = at(x - x0, z - z0).map(|i| &mut self.land[i]) {
                            c.new = c.y;
                        }
                    }
                    kept.extend(tree);
                }
            }
        }
        // A leaf belongs to whichever wood is nearer.
        let mut owner: HashMap<(i32, i32, i32), bool> = HashMap::new();
        let mut next: VecDeque<((i32, i32, i32), bool, u8)> = kept.iter().map(|p| (*p, false, 0)).chain(gone.iter().map(|p| (*p, true, 0))).collect();
        self.felled = gone.into_iter().collect();
        while let Some(((x, y, z), goes, far)) = next.pop_front() {
            if far >= 7 {
                continue;
            }
            for (dx, dy, dz) in [(0, -1, 0), (0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)] {
                let q = (x + dx, y + dy, z + dz);
                if self.kind(q.0, q.1, q.2) & CROWN == 0 || owner.contains_key(&q) {
                    continue;
                }
                owner.insert(q, goes);
                if goes && (plan.free)(q.0, q.2) {
                    self.felled.insert(q);
                }
                next.push_back((q, goes, far + 1));
            }
        }
        // Near the fire no crown is left whose tree is gone already.
        for (u, v) in cells().filter(|(u, v)| (*u as f64).hypot(*v as f64) <= plan.fell) {
            let Some(c) = at(u, v).map(|i| self.land[i]).filter(|_| (plan.free)(x0 + u, z0 + v)) else { continue };
            for y in c.y + 1..=c.top {
                let q = (x0 + u, y, z0 + v);
                if self.kind(q.0, q.1, q.2) & CROWN != 0 && !owner.contains_key(&q) {
                    self.felled.insert(q);
                }
            }
        }
        let felled: Vec<_> = self.felled.iter().copied().collect();
        for (x, y, z) in felled {
            self.edit(x, y, z, "minecraft:air");
            // Snow that lay on it falls away with it.
            if self.kind(x, y + 1, z) & SNOW != 0 {
                self.edit(x, y + 1, z, "minecraft:air");
                self.felled.insert((x, y + 1, z));
            }
        }
    }

    /// Moves the ground of one row, and lays snow.
    fn lay(&mut self, x0: i32, z0: i32, v: i32) {
        for u in -REACH..=REACH {
            let Some(c) = at(u, v).map(|i| self.land[i]) else { continue };
            let (x, z) = (x0 + u, z0 + v);
            if c.fixed {
                continue;
            }
            for y in c.y + 1..=c.y + c.ours {
                self.edit(x, y, z, "minecraft:air");
            }
            let bare = (c.y + c.ours + 1..=c.top).all(|y| self.felled.contains(&(x, y, z)) || self.kind(x, y, z) & AIR != 0);
            let white = self.white[c.biome as usize].is_some_and(|low| c.new >= low);
            let moved = c.new != c.y;
            let path = c.corner || short(self.block(x, c.y, z)) == "dirt_path";
            let was = self.block(x, c.y, z).to_string();
            let top = if path { "minecraft:grass_block".to_string() } else { was };
            if !moved && !path && !(white && bare) {
                continue;
            }
            let below = self.block(x, c.y - 1, z);
            let sub = if self.kind(x, c.y - 1, z) & (OVER | WET | BUILT) != 0 || below.ends_with("_ore") || matches!(short(below), "sand" | "red_sand" | "gravel") && c.new > c.y { "minecraft:dirt".to_string() } else { below.to_string() };
            let small = self.block(x, c.y + 1, z).to_string();
            let plant = self.kind(x, c.y + 1, z) & (OVER | AIR | WOOD | CROWN | SNOW) == OVER && !small.contains("half=") && !small.contains("facing=") && self.kind(x, c.y + 2, z) & (WOOD | CROWN | AIR) != 0;
            let snow = self.kind(x, c.y + 1, z) & SNOW != 0;
            if moved {
                // What grew there, as far as it is no tree.
                for y in c.y + 1..=c.y + 3 {
                    if self.kind(x, y, z) & (AIR | WOOD | CROWN) == 0 && self.kind(x, y, z) & OVER != 0 {
                        self.edit(x, y, z, "minecraft:air");
                    }
                }
                if c.new > c.y {
                    for y in c.y..c.new {
                        self.edit(x, y, z, &sub);
                    }
                } else {
                    for y in c.new + 1..=c.y {
                        self.edit(x, y, z, "minecraft:air");
                    }
                    for y in c.new - 2..c.new {
                        // Stone does not begin right under the grass, and no cave.
                        self.edit(x, y, z, &sub);
                    }
                }
            }
            let covered = white && (bare || snow) || snow;
            let id = short(&top);
            let (id, can) = (id.to_string(), !id.ends_with("ice"));
            let top = if matches!(id.as_str(), "grass_block" | "podzol" | "mycelium") { format!("minecraft:{id}[snowy={}]", covered && can) } else { top };
            if moved || path || covered {
                self.edit(x, c.new, z, &top);
            }
            if covered && can {
                let lies = if snow && !small.is_empty() { small } else { "minecraft:snow[layers=1]".into() };
                self.edit(x, c.new + 1, z, &lies);
            } else if moved && plant {
                self.edit(x, c.new + 1, z, &small);
            }
        }
    }

    /// Puts what changes of one chunk into the world.
    fn put(&mut self, c: &ChunkPos, plan: &Plan) {
        let Some(mut edits) = self.edits.remove(&(c.x, c.z)) else { return };
        // Somebody may have come by in the meantime.
        edits.retain(|(x, _, z, _)| (plan.free)(*x, *z));
        let (Some(low), Some(high)) = (edits.iter().map(|e| e.1).min(), edits.iter().map(|e| e.1).max()) else { return };
        let mut area = BlockArea::new(16, (high - low + 1) as u32, 16);
        for (x, y, z, block) in &edits {
            let kind = area.kind(block);
            let i = (x & 15) as usize + (z & 15) as usize * 16 + (y - low) as usize * 256;
            area.blocks[i] = kind;
        }
        let d = plan.home.dim();
        match server::set_blocks(d.block(c.x * 16, low, c.z * 16), &area, AreaPlacing::default()) {
            Ok(n) => self.changed += n,
            Err(e) => return flint_plugin::log(flint_plugin::LogLevel::Warn, &format!("the land at {} {} cannot be shaped: {e}", c.x * 16, c.z * 16)),
        }
        // Nobody is left in the ground.
        let risen: HashMap<(i32, i32), i32> = self.land.iter().enumerate().filter(|(_, l)| l.new > l.y).map(|(i, l)| ((plan.home.x + (i % WIDE) as i32 - REACH, plan.home.z + (i / WIDE) as i32 - REACH), l.new)).filter(|((x, z), _)| x >> 4 == c.x && z >> 4 == c.z).collect();
        if risen.is_empty() {
            return;
        }
        let middle = d.at(c.x as f64 * 16.0 + 8.0, (low + high) as f64 / 2.0, c.z as f64 * 16.0 + 8.0);
        for e in server::entities_near(middle, 12.0 + (high - low) as f64) {
            let b = e.location.block();
            if let Some(y) = risen.get(&(b.x, b.z)).filter(|y| b.y <= **y && b.y >= **y - 12) {
                server::teleport(e.id, Location { y: *y as f64 + 1.1, ..e.location });
            }
        }
    }
}

impl Part {
    fn at(&self, x: i32, y: i32, z: i32) -> Option<u16> {
        let layer = usize::try_from(y - self.min).ok()?;
        self.blocks.get((x & 15) as usize + (z & 15) as usize * 16 + layer * 256).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Land of some height, without the server.
    fn land(height: impl Fn(i32, i32) -> i32) -> Shape {
        let mut s = Shape { land: vec![Column::default(); WIDE * WIDE], ..Shape::default() };
        for (u, v) in cells() {
            let y = height(u, v);
            s.land[at(u, v).unwrap()] = Column { y, new: y, top: y, ..Column::default() };
        }
        s
    }

    fn made(name: &str, x: i32, y: i32, z: i32, turn: u8) -> Built {
        Built { plan: name.into(), dimension: "minecraft:overworld".into(), x, y, z, turn }
    }

    fn shaped(mut s: Shape) -> Shape {
        let home = made("plaza", 0, 64, 0, 0);
        let plan = Plan { home: &home, stand: Vec::new(), sites: Vec::new(), come: vec![vec![made("inn", 0, 0, -33, 0)], vec![made("forge", 33, 0, 0, 1)]], fell: 34.0, again: false, free: &|_, _| true };
        s.plan(&plan);
        (0..8).for_each(|_| s.smooth(12));
        s.settle(0, 0);
        s
    }

    #[test]
    fn a_cliff_becomes_a_slope() {
        // Eight blocks up, right across the way to the inn.
        let s = shaped(land(|_, v| if v < -14 { 72 } else { 64 }));
        let y = |u: i32, v: i32| s.land[at(u, v).unwrap()].new;
        for v in -33..-8 {
            assert!((y(0, v) - y(0, v + 1)).abs() <= 1, "a step at {v}: {} {}", y(0, v), y(0, v + 1));
        }
        for (u, v) in cells().filter(|(u, v)| (*u as f64).hypot(*v as f64) < GENTLE - 2.0) {
            assert!((y(u, v) - y(u + 1, v)).abs() <= 1 && (y(u, v) - y(u, v + 1)).abs() <= 1, "a cliff at {u} {v}");
        }
        assert!(y(0, -33) > 66, "the inn stands higher than the fire: it is not flat");
        assert_eq!((y(-60, 0), y(0, -61)), (64, 72), "further out all is as it was");
    }

    #[test]
    fn gentle_land_stays() {
        let s = shaped(land(|u, v| 64 + (u + v).div_euclid(30)));
        let moved = s.land.iter().filter(|c| c.new != c.y).count();
        assert!(moved < 900, "{moved} columns were moved");
    }

    #[test]
    fn what_is_fixed_and_water_stay() {
        let mut s = land(|u, _| if u > 20 { 70 } else { 64 });
        for (u, v) in cells() {
            let c = &mut s.land[at(u, v).unwrap()];
            c.fixed = u == 25 || v == -20;
            c.wet = v == -20;
        }
        let s = shaped(s);
        for (u, v) in cells() {
            let c = s.land[at(u, v).unwrap()];
            assert!(c.new == c.y || u != 25 && v != -20);
            assert!(!(-22..=-18).contains(&v) || c.y < 64 || c.new >= 64);
        }
    }
}
