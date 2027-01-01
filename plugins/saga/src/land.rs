//! The ground: how high it is, whether somebody lives there, and buildings put onto it.

use crate::content;
use flint_plugin::prelude::*;
use flint_plugin::template;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// The top of the ground at a column.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub y: i32,
    pub wet: bool,
    /// Its block is not one the land itself is made of.
    pub built: bool,
}

impl Ground {
    /// What this block is as ground.
    pub fn of(y: i32, block: &str) -> Ground {
        let id = short(block);
        let weed = id.contains("kelp") || id.contains("seagrass");
        Ground { y, wet: id == "water" || id == "lava" || weed || block.contains("waterlogged=true") || id.ends_with("ice"), built: !natural(id) && !weed }
    }
}

pub fn short(block: &str) -> &str {
    let id = block.split(['[', '{']).next().unwrap_or(block);
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// What stands on the ground and is not ground: air, plants, trees.
pub fn above_ground(id: &str) -> bool {
    matches!(id, "air" | "cave_air" | "void_air" | "snow" | "bush" | "lily_pad" | "vine" | "bamboo" | "cactus" | "sugar_cane" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush" | "leaf_litter" | "pumpkin" | "melon" | "cocoa" | "bee_nest" | "moss_carpet" | "pink_petals" | "wildflowers" | "sweet_berry_bush" | "azalea" | "peony" | "lilac" | "sunflower" | "pitcher_plant" | "bamboo_sapling" | "cactus_flower" | "pale_hanging_moss" | "small_dripleaf" | "big_dripleaf" | "big_dripleaf_stem" | "glow_lichen" | "mangrove_roots" | "pale_moss_carpet")
        || ["_log", "_leaves", "_wood", "_mushroom", "mushroom_block", "mushroom_stem", "_tulip", "_sapling", "_propagule", "_roots", "_bush", "_grass", "_azalea"].iter().any(|e| id.ends_with(e))
        // The grasses of Undergrowth, which grow like the game's own.
        || id.starts_with("undergrowth:")
        // (The server is asked last: it takes ten times as long as all of the above.)
        || !natural(id) && server::has_tag(TagKind::Block, id, "minecraft:flowers")
}

/// Blocks land is made of by itself.
fn natural(id: &str) -> bool {
    matches!(id, "grass_block" | "dirt" | "coarse_dirt" | "rooted_dirt" | "podzol" | "mycelium" | "mud" | "clay" | "gravel" | "sand" | "red_sand" | "sandstone" | "red_sandstone" | "snow_block" | "powder_snow" | "ice" | "packed_ice" | "blue_ice" | "moss_block" | "pale_moss_block" | "calcite" | "tuff" | "basalt" | "smooth_basalt" | "water" | "lava" | "bedrock" | "muddy_mangrove_roots" | "granite" | "diorite" | "andesite" | "stone" | "deepslate" | "netherrack" | "end_stone")
        || id.ends_with("terracotta") && !id.contains("glazed")
        || id.ends_with("_ore")
        || id.starts_with("infested_")
}

pub fn ground(d: Dimension, x: i32, z: i32) -> Option<Ground> {
    let mut y = server::highest_block(d, x, z)?;
    let low = y - 40;
    while y > low {
        let block = server::get_block(BlockPos::in_dimension(d, x, y, z));
        if !above_ground(short(&block)) {
            return Some(Ground::of(y, &block));
        }
        y -= 1;
    }
    Some(Ground { y, wet: false, built: false })
}

/// How long the slow work on the land may take of one tick: what is left over waits for the next.
pub struct Watch(Instant);

impl Watch {
    pub fn start() -> Watch {
        Watch(Instant::now())
    }

    pub fn is_over(&self) -> bool {
        self.0.elapsed() > Duration::from_micros(2000)
    }
}

/// The columns so many blocks each way round a place.
pub fn columns(x: i32, z: i32, half: i32, step: usize) -> impl Iterator<Item = (i32, i32)> {
    (-half..=half).step_by(step).flat_map(move |u| (-half..=half).step_by(step).map(move |v| (x + u, z + v)))
}

/// The ground of many columns, read over several ticks.
#[derive(Default)]
pub struct Survey(HashMap<(i32, i32), Option<Ground>>);

impl Survey {
    /// Reads on. True: all of them are known.
    pub fn read(&mut self, d: Dimension, columns: impl Iterator<Item = (i32, i32)>, watch: &Watch) -> bool {
        for c in columns {
            if self.0.contains_key(&c) {
                continue;
            }
            if watch.is_over() {
                return false;
            }
            self.0.insert(c, ground(d, c.0, c.1));
        }
        true
    }

    pub fn ground(&self, d: Dimension, x: i32, z: i32) -> Option<Ground> {
        self.0.get(&(x, z)).copied().unwrap_or_else(|| ground(d, x, z))
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Something one can stand in.
pub fn open(block: &str) -> bool {
    let id = short(block);
    matches!(id, "air" | "cave_air" | "void_air" | "snow" | "short_grass" | "fern" | "light" | "vine" | "glow_lichen" | "crimson_roots" | "warped_roots" | "leaf_litter") || id.ends_with("carpet")
}

fn firm(block: &str) -> bool {
    !open(block) && !matches!(short(block), "water" | "lava" | "fire" | "magma_block" | "campfire" | "soul_campfire" | "cactus" | "lily_pad") && server::get_block_info(block).is_none_or(|i| i.solid)
}

/// The nearest place to stand at a column, some blocks up or down from a height.
pub fn footing(l: &Location, reach: i32) -> Option<Location> {
    let at = l.block();
    (0..=reach).flat_map(|n| [n, -n]).find_map(|dy| {
        let feet = at.offset(0, dy, 0);
        let ok = firm(&server::get_block(feet.offset(0, -1, 0))) && open(&server::get_block(feet)) && open(&server::get_block(feet.offset(0, 1, 0)));
        ok.then(|| Location { x: feet.x as f64 + 0.5, y: feet.y as f64, z: feet.z as f64 + 0.5, ..*l })
    })
}

/// A free spot to stand, as near to `away` blocks from here as there is, looking back here.
pub fn beside(l: &Location, away: f64) -> Option<Location> {
    let first = (l.yaw as f64 + 90.0).to_radians();
    for r in [away, away + 1.5, away - 1.0, away + 3.0, 1.5] {
        for k in [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6] {
            let a = first + k as f64 * std::f64::consts::PI / 6.0;
            let at = l.offset(a.cos() * r, 0.0, a.sin() * r);
            if let Some(mut f) = footing(&at, 3) {
                f.yaw = facing(&f, l);
                f.pitch = 0.0;
                return Some(f);
            }
        }
    }
    None
}

/// The yaw that looks from one place to another.
pub fn facing(from: &Location, to: &Location) -> f32 {
    (-(to.x - from.x)).atan2(to.z - from.z).to_degrees() as f32
}

pub fn flat(a: &Location, b: &Location) -> f64 {
    (a.x - b.x).hypot(a.z - b.z)
}

/// A place on a map turned so many quarters clockwise.
fn turned(turn: u8, x: f64, z: f64) -> (f64, f64) {
    match turn % 4 {
        0 => (x, z),
        1 => (-z, x),
        2 => (-x, -z),
        _ => (z, -x),
    }
}

/// No building reaches further from its middle, and none has a spot further off.
const WIDEST: i32 = 32;

/// A building that stands in the world: its middle, at the height of the ground.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Built {
    pub plan: String,
    pub dimension: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub turn: u8,
}

impl Built {
    pub fn new(plan: &str, at: BlockPos, turn: u8) -> Built {
        Built { plan: plan.into(), dimension: at.dimension.id(), x: at.x, y: at.y, z: at.z, turn }
    }

    pub fn dim(&self) -> Dimension {
        // (`named` has the server list all of its dimensions, and this is asked for every block
        // a player breaks. Nearly every building is in the one that is always there.)
        if self.dimension == "minecraft:overworld" { Dimension::Overworld } else { Dimension::named(&self.dimension).unwrap_or(Dimension::Overworld) }
    }

    /// Whether a block is so near that it could be in it, or at one of its spots.
    pub fn is_near(&self, at: &BlockPos, margin: i32) -> bool {
        (at.x - self.x).abs().max((at.z - self.z).abs()) <= WIDEST + margin
    }

    pub fn middle(&self) -> Location {
        self.dim().at(self.x as f64 + 0.5, self.y as f64 + 1.0, self.z as f64 + 0.5)
    }

    /// Where something in it is, by its name in the plan.
    pub fn spot(&self, name: &str) -> Option<Location> {
        let s = content::plan(&self.plan)?.spots.get(name)?;
        let (x, z) = turned(self.turn, s[0], s[2]);
        Some(Location { yaw: s[3] as f32 + 90.0 * self.turn as f32, ..self.dim().at(self.x as f64 + 0.5 + x, self.y as f64 + s[1], self.z as f64 + 0.5 + z) })
    }

    /// The lowest and the highest block of it.
    pub fn bounds(&self) -> (BlockPos, BlockPos) {
        let Some(p) = content::plan(&self.plan) else { return (self.middle().block(), self.middle().block()) };
        let a = turned(self.turn, -p.middle[0] as f64, -p.middle[2] as f64);
        let b = turned(self.turn, (p.size[0] - 1 - p.middle[0]) as f64, (p.size[2] - 1 - p.middle[2]) as f64);
        let at = |x: f64, y: i32, z: f64| self.dim().block(self.x + x as i32, self.y + y, self.z + z as i32);
        (at(a.0.min(b.0), -p.middle[1], a.1.min(b.1)), at(a.0.max(b.0), p.size[1] - 1 - p.middle[1], a.1.max(b.1)))
    }

    /// Whether a column is in it, or so near it.
    pub fn reaches(&self, x: i32, z: i32, near: i32) -> bool {
        let (from, to) = self.bounds();
        from.x - near <= x && x <= to.x + near && from.z - near <= z && z <= to.z + near
    }

    pub fn holds(&self, at: &BlockPos, margin: i32) -> bool {
        if !self.is_near(at, margin) {
            return false;
        }
        let (a, b) = self.bounds();
        at.dimension == self.dim() && (a.x - margin..=b.x + margin).contains(&at.x) && (a.z - margin..=b.z + margin).contains(&at.z) && (a.y - 8..=b.y + 8).contains(&at.y)
    }

    /// Whether it really is in the world: whether there are blocks in its place that the land
    /// does not make. The chunks must be there.
    pub fn stands(&self) -> bool {
        // Of the least of them, the cairn, that is half.
        let most = if self.plan == "plaza" { 40 } else { 8 };
        let ((a, b), d) = (self.bounds(), self.dim());
        let mut found = 0;
        for x in a.x..=b.x {
            for z in a.z..=b.z {
                for y in a.y..=b.y {
                    let block = server::get_block(d.block(x, y, z));
                    let id = short(&block);
                    if !above_ground(id) && !natural(id) && !id.contains("kelp") && !id.contains("seagrass") {
                        found += 1;
                        if found >= most {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    pub fn is_loaded(&self) -> bool {
        let (a, b) = self.bounds();
        self.dim().chunks((a.x, a.z), (b.x, b.z)).iter().all(|c| server::is_loaded(self.dim().block(c.x * 16, 64, c.z * 16)))
    }

    /// Where one stands before it, looking away from its door.
    pub fn front(&self) -> Location {
        let far = content::plan(&self.plan).map_or(8.0, |p| (p.size[2] - 1 - p.middle[2]) as f64 + 2.0);
        let (x, z) = turned(self.turn, 0.0, far);
        Location { yaw: 90.0 * self.turn as f32, ..self.dim().at(self.x as f64 + 0.5 + x, self.y as f64 + 1.0, self.z as f64 + 0.5 + z) }
    }

    /// Where its template goes, and how it is turned.
    pub fn placing(&self) -> Option<(BlockPos, TemplatePlacing)> {
        let p = content::plan(&self.plan)?;
        let (cx, cz) = turned(self.turn, p.middle[0] as f64, p.middle[2] as f64);
        let turn = [TemplateTurn::None, TemplateTurn::Right, TemplateTurn::Around, TemplateTurn::Left][self.turn as usize % 4];
        Some((self.dim().block(self.x - cx as i32, self.y - p.middle[1], self.z - cz as i32), TemplatePlacing::turned(turn)))
    }

    /// Puts its own blocks into the world, and nothing else.
    pub fn place(&self) -> Result<(), String> {
        let (at, how) = self.placing().ok_or("no such building")?;
        template::place(&format!("saga:{}", self.plan), at, how)
    }

    /// Those of its blocks that stand by themselves, from the bottom up. With them there, `place`
    /// has little left to do.
    pub fn plain(&self) -> VecDeque<(BlockPos, String)> {
        let blocks = self.placing().and_then(|(at, how)| template::blocks(&format!("saga:{}", self.plan), at, how).ok()).unwrap_or_default();
        let mut out: Vec<_> = blocks.into_iter().filter(|(_, block)| !matches!(short(block), "air" | "cave_air" | "structure_void" | "water") && !crate::works::is_fitting(short(block))).collect();
        out.sort_by_key(|(p, _)| p.y);
        out.into()
    }

    /// All that is over its ground, up to some blocks above its roof.
    pub fn above(&self) -> Vec<BlockPos> {
        let ((a, b), d) = (self.bounds(), self.dim());
        let round = matches!(self.plan.as_str(), "camp" | "ring" | "cairn" | "pond" | "unwritten");
        let far = |x: i32, z: i32| ((x - self.x) as f64).hypot((z - self.z) as f64);
        let inside = |x: i32, z: i32| !round || far(x, z) <= (b.x - a.x) as f64 / 2.0 + 0.4;
        let columns = (a.x..=b.x).flat_map(|x| (a.z..=b.z).map(move |z| (x, z))).filter(|c| inside(c.0, c.1));
        columns.flat_map(|(x, z)| (self.y + 1..=b.y + 8).map(move |y| d.block(x, y, z))).collect()
    }

    /// What has to be under it so that it does not hang in the air: walls at its edge that go down
    /// to the ground below, and earth between them. `floor`: whether it has one at a column.
    fn under(&self, floor: &dyn Fn(i32, i32) -> bool) -> Vec<(BlockPos, String)> {
        let ((a, b), d) = (self.bounds(), self.dim());
        let mut out = Vec::new();
        for x in a.x..=b.x {
            for z in a.z..=b.z {
                if !floor(x, z) {
                    continue;
                }
                let edge = x == a.x || x == b.x || z == a.z || z == b.z;
                let mut y = a.y.min(self.y) - 1;
                while y > self.y - 28 {
                    let block = server::get_block(d.block(x, y, z));
                    let id = short(&block);
                    if !above_ground(id) && id != "water" && id != "lava" && !id.contains("kelp") && !id.contains("seagrass") {
                        break;
                    }
                    let fill = if edge { if (x * 7 + z * 3 + y * 5) % 4 == 0 { "minecraft:mossy_cobblestone" } else { "minecraft:cobblestone" } } else { "minecraft:dirt" };
                    out.push((d.block(x, y, z), fill.to_string()));
                    y -= 1;
                }
            }
        }
        out
    }

    /// The same before it is there: from what its template has at the height of the ground.
    pub fn footings(&self) -> Vec<(BlockPos, String)> {
        let blocks = self.placing().and_then(|(at, how)| template::blocks(&format!("saga:{}", self.plan), at, how).ok()).unwrap_or_default();
        let floor: std::collections::HashSet<(i32, i32)> = blocks.iter().filter(|(p, block)| p.y == self.y && !open(block) && short(block) != "water").map(|(p, _)| (p.x, p.z)).collect();
        self.under(&|x, z| floor.contains(&(x, z)))
    }

    /// Puts it into the world, all at once. The chunks must be there.
    pub fn build(&self) -> Result<(), String> {
        (0..Built::STEPS).try_for_each(|n| self.build_step(n))
    }

    pub const STEPS: u8 = 3;

    /// One step of it, for a tick each.
    pub fn build_step(&self, step: u8) -> Result<(), String> {
        match step {
            0 => self.make_room(),
            // (Before it is there itself, or the gravel in its floor falls where the land is lower.)
            1 => self.fill_under(),
            _ => self.place(),
        }
    }

    fn make_room(&self) -> Result<(), String> {
        let (a, b) = self.bounds();
        let d = self.dim();
        // Nothing hangs over it: the land above is taken away, trees too.
        if !matches!(self.plan.as_str(), "camp" | "ring" | "cairn" | "pond" | "unwritten") {
            // (From the top, or grass falls off the ground that goes before it.)
            for y in (self.y + 1..=b.y + 8).rev() {
                server::fill_blocks(d.block(a.x, y, a.z), d.block(b.x, y, b.z), "minecraft:air")?;
            }
        } else if self.plan != "unwritten" {
            for low in self.above().into_iter().filter(|p| p.y == self.y + 1) {
                server::fill_blocks(low, d.block(low.x, b.y + 8, low.z), "minecraft:air")?;
            }
        }
        Ok(())
    }

    fn fill_under(&self) -> Result<(), String> {
        if matches!(self.plan.as_str(), "unwritten" | "pond") {
            return Ok(());
        }
        for (at, block) in self.footings() {
            server::set_block(at, &block)?;
        }
        Ok(())
    }
}

/// Whether something is built there, as a village of the game's own: so many columns that the land
/// did not make. Paths, their steps and a lamp of our own do not count. (What players may have built is for
/// `taken` to say.)
pub fn settled(land: &Survey, d: Dimension, x: i32, z: i32, half: i32, step: usize, most: usize) -> bool {
    let built = columns(x, z, half, step).filter_map(|(x, z)| land.ground(d, x, z).filter(|g| g.built).map(|g| d.block(x, g.y, z)));
    built.filter(|at| !matches!(short(&server::get_block(*at)), "dirt_path" | "lantern" | "cobblestone_slab")).take(most).count() >= most
}

/// Whether old land may have something of a player's in it. This errs on the safe side: a log may
/// be a wall, and so may a step in the ground. Only a flat hut of plain earth passes for land.
pub fn suspicious(land: &Survey, d: Dimension, x: i32, z: i32, half: i32) -> bool {
    let (mut low, mut high) = (i32::MAX, i32::MIN);
    for u in -half..=half {
        for v in -half..=half {
            let Some(g) = land.ground(d, x + u, z + v) else { return true };
            (low, high) = (low.min(g.y), high.max(g.y));
            let top = server::highest_block(d, x + u, z + v).unwrap_or(g.y);
            if g.built || high - low > 4 || (g.y + 1..=top).any(|y| { let b = server::get_block(d.block(x + u, y, z + v)); short(&b).ends_with("_log") || short(&b).ends_with("_wood") }) {
                return true;
            }
        }
    }
    false
}

/// Lays snow again on ground that was cleared, if there is snow all round it. Only what the land
/// itself is made of gets any.
pub fn whiten(d: Dimension, from: (i32, i32), to: (i32, i32), free: &dyn Fn(i32, i32) -> bool) {
    let white = |x: i32, z: i32| server::highest_block(d, x, z).is_some_and(|y| short(&server::get_block(d.block(x, y, z))) == "snow");
    let rim = 2;
    let (mut all, mut snow) = (0, 0);
    for x in from.0 - rim..=to.0 + rim {
        for z in from.1 - rim..=to.1 + rim {
            if x == from.0 - rim || x == to.0 + rim || z == from.1 - rim || z == to.1 + rim {
                all += 1;
                snow += white(x, z) as i32;
            }
        }
    }
    if snow * 2 <= all {
        return;
    }
    for x in from.0..=to.0 {
        for z in from.1..=to.1 {
            let Some(y) = server::highest_block(d, x, z).filter(|_| free(x, z)) else { continue };
            let at = d.block(x, y, z);
            let block = server::get_block(at);
            let id = short(&block);
            if !natural(id) || id.ends_with("ice") || matches!(id, "water" | "lava") {
                continue;
            }
            if matches!(id, "grass_block" | "podzol" | "mycelium") {
                let _ = server::set_block(at, &format!("minecraft:{id}[snowy=true]"));
            }
            let _ = server::set_block(at.offset(0, 1, 0), "minecraft:snow[layers=1]");
        }
    }
}

/// How far apart the columns are that `judge` looks at.
pub fn judged(half: i32) -> usize {
    (half / 3).max(2) as usize
}

/// How well some ground is suited: its height, and the worse the higher the number.
pub fn judge(land: &Survey, d: Dimension, x: i32, z: i32, half: i32) -> Option<(i32, f64)> {
    let mut heights = Vec::new();
    let mut bad = 0.0;
    let step = judged(half) as i32;
    let mut u = -half;
    while u <= half {
        let mut v = -half;
        while v <= half {
            let g = land.ground(d, x + u, z + v)?;
            heights.push(g.y);
            bad += if g.wet { 6.0 } else { 0.0 } + if g.built { 40.0 } else { 0.0 };
            v += step;
        }
        u += step;
    }
    heights.sort_unstable();
    let n = heights.len();
    let middle = heights[n / 2];
    let uneven: f64 = heights.iter().map(|h| ((h - middle).abs() as f64 - 1.0).max(0.0)).sum::<f64>() / n as f64;
    Some((middle, uneven * 4.0 + bad / n as f64 * 3.0 + (heights[n - 1] - heights[0]) as f64 * 0.3))
}

/// A path along the ground from one place to another, where the ground is `free`. It has a step where
/// the ground rises, and a bridge over water. Gives the blocks of its bridges.
pub fn path(from: &Location, to: &Location, free: &dyn Fn(i32, i32) -> bool) -> Vec<[i32; 3]> {
    let n = flat(from, to).ceil() as i32 * 2;
    let d = from.dimension;
    let mut bridges = Vec::new();
    // What one walks on, column by column.
    let mut way: HashMap<(i32, i32), i32> = HashMap::new();
    let middle = |k: i32| {
        let t = k as f64 / n.max(1) as f64;
        ((from.x + (to.x - from.x) * t).floor() as i32, (from.z + (to.z - from.z) * t).floor() as i32)
    };
    let line: Vec<Option<Ground>> = (0..=n).map(|k| middle(k)).map(|(x, z)| ground(d, x, z)).collect();
    let wet = |k: i32| line.get(k as usize).copied().flatten().is_some_and(|g| g.wet);
    let mut k = 0;
    while k <= n {
        if !wet(k) {
            k += 1;
            continue;
        }
        let first = k;
        while wet(k) {
            k += 1;
        }
        bridge(from, to, (first, k - 1), n, &line, free, &mut way, &mut bridges);
    }
    for k in 0..=n {
        let (x, z) = middle(k);
        for (dx, dz) in [(0, 0), (1, 0), (0, 1)] {
            let at = (x + dx, z + dz);
            if way.contains_key(&at) {
                continue;
            }
            let Some(g) = ground(d, at.0, at.1).filter(|g| !g.wet && free(at.0, at.1)) else { continue };
            let at = d.block(at.0, g.y, at.1);
            let block = server::get_block(at);
            let new = if matches!(short(&block), "grass_block" | "dirt" | "podzol" | "coarse_dirt" | "mycelium") { "minecraft:dirt_path" } else if natural(short(&block)) && !matches!(short(&block), "gravel" | "bedrock") { "minecraft:gravel" } else { continue };
            if new == "minecraft:dirt_path" && !open(&server::get_block(at.offset(0, 1, 0))) {
                continue;
            }
            let over = at.offset(0, 1, 0);
            if !short(&server::get_block(over)).contains("air") {
                let _ = server::set_block(over, "minecraft:air");
            }
            let _ = server::set_block(at, new);
            way.insert((at.x, at.z), g.y);
        }
    }
    // Where it rises by a block there is half a block to step on.
    for ((x, z), y) in &way {
        let up = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| way.get(&(x + a, z + b)) == Some(&(y + 1)));
        let at = d.block(*x, y + 1, *z);
        if up && open(&server::get_block(at)) {
            let wood = bridges.contains(&[*x, *y, *z]);
            if server::set_block(at, if wood { "minecraft:spruce_slab[type=bottom]" } else { "minecraft:cobblestone_slab[type=bottom]" }).is_ok() && wood {
                bridges.push([at.x, at.y, at.z]);
            }
        }
    }
    // A light halfway.
    let (x, z) = middle(n / 2);
    let (sx, sz) = ((to.z - from.z).signum() as i32 * 2, -(to.x - from.x).signum() as i32 * 2);
    if let Some(g) = ground(d, x + sx, z + sz).filter(|g| !g.wet && !g.built && free(x + sx, z + sz) && !way.contains_key(&(x + sx, z + sz))) {
        let post = d.block(x + sx, g.y, z + sz);
        let _ = server::set_block(post.offset(0, 1, 0), "minecraft:cobblestone_wall");
        let _ = server::set_block(post.offset(0, 2, 0), "minecraft:spruce_fence");
        let _ = server::set_block(post.offset(0, 3, 0), "minecraft:lantern");
    }
    bridges
}

/// A bridge from one bank to the other: the steps `run` of a path are over water.
#[allow(clippy::too_many_arguments)]
fn bridge(from: &Location, to: &Location, run: (i32, i32), n: i32, line: &[Option<Ground>], free: &dyn Fn(i32, i32) -> bool, way: &mut HashMap<(i32, i32), i32>, laid: &mut Vec<[i32; 3]>) {
    let d = from.dimension;
    let long = flat(from, to).max(1.0);
    let (ux, uz) = ((to.x - from.x) / long, (to.z - from.z) / long);
    let height = |k: i32| line.get(k as usize).copied().flatten().map(|g| g.y);
    let water = (run.0..=run.1).filter_map(height).max().unwrap_or(0);
    let (a, b) = (height(run.0 - 1).unwrap_or(water + 1), height(run.1 + 1).unwrap_or(water + 1));
    let along = |k: i32| k as f64 / n.max(1) as f64 * long;
    let (start, end) = (along(run.0) - 0.5, along(run.1) + 0.5);
    // (No steeper than one can walk.)
    let deck = |s: f64| (a as f64 + (b - a) as f64 * ((s - start) / (end - start).max(1.0)).clamp(0.0, 1.0)).round().clamp((water + 1) as f64, (water + 6) as f64) as i32;
    // So wide the rail's own blocks touch each other, whichever way it goes.
    let (half, rail) = (1.5, 1.5 + ux.abs() + uz.abs());
    let (x0, x1) = ((from.x.min(to.x) - 4.0) as i32, (from.x.max(to.x) + 4.0) as i32);
    let (z0, z1) = ((from.z.min(to.z) - 4.0) as i32, (from.z.max(to.z) + 4.0) as i32);
    for x in x0..=x1 {
        for z in z0..=z1 {
            let (px, pz) = (x as f64 + 0.5 - from.x, z as f64 + 0.5 - from.z);
            let (s, side) = (px * ux + pz * uz, (px * uz - pz * ux).abs());
            if s < start || s > end || side > rail || !free(x, z) {
                continue;
            }
            let y = deck(s);
            // On a bank that is as high one walks on the bank.
            let Some(g) = ground(d, x, z).filter(|g| g.y < y) else { continue };
            let mut put = |y: i32, block: &str| {
                if server::set_block(d.block(x, y, z), block).is_ok() {
                    laid.push([x, y, z]);
                }
            };
            for over in (y + 1..=y + 3).rev() {
                if !short(&server::get_block(d.block(x, over, z))).contains("air") {
                    let _ = server::set_block(d.block(x, over, z), "minecraft:air");
                }
            }
            put(y, "minecraft:spruce_planks");
            if side <= half {
                way.insert((x, z), y);
                continue;
            }
            put(y + 1, "minecraft:spruce_fence");
            if (s - start) as i32 % 6 == 2 {
                // A post down to the bottom, and a light on it.
                for under in (g.y - 20..y).rev() {
                    let at = d.block(x, under, z);
                    let there = server::get_block(at);
                    if firm(&there) && !short(&there).ends_with("ice") {
                        break;
                    }
                    put(under, "minecraft:spruce_log[axis=y]");
                }
                if (s - start) as i32 % 12 == 2 {
                    put(y + 2, "minecraft:lantern");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buildings_turn_about_their_middle() {
        let b = |turn| Built { plan: "inn".into(), dimension: "minecraft:overworld".into(), x: 100, y: 64, z: -50, turn };
        // The door is at the south; turned once it looks west, to a fire that lies there.
        let p = content::plan("inn").unwrap();
        assert_eq!(turned(1, 0.0, 1.0), (-1.0, 0.0));
        assert_eq!(turned(3, 0.0, 1.0), (1.0, 0.0));
        assert_eq!(p.spots["guest"][3], 180.0);
        assert_eq!(b(2).turn, 2);
    }

    #[test]
    fn whatever_a_building_holds_is_near_it() {
        for plan in ["plaza", "inn", "forge", "lodge", "chapel", "workshop", "archive", "dock", "ember", "pond", "bell", "camp", "ring", "mast", "study", "cairn", "unwritten"] {
            let p = content::plan(plan).unwrap();
            for turn in 0..4 {
                let b = Built { plan: plan.into(), dimension: "minecraft:overworld".into(), x: 100, y: 64, z: -50, turn };
                let (low, high) = b.bounds();
                assert!(b.is_near(&low, 0) && b.is_near(&high, 0), "{plan}");
                assert!(b.holds(&low, 0) && b.holds(&high, 0) && b.holds(&low.offset(-30, 0, 0), 30), "{plan}");
                assert!(p.spots.keys().all(|s| b.is_near(&b.spot(s).unwrap().block(), 0)), "{plan}");
            }
        }
    }

    #[test]
    fn grass_of_other_plugins_is_no_building() {
        assert!(above_ground(short("undergrowth:sungrass")) && above_ground(short("minecraft:short_grass")));
    }

    #[test]
    fn yaw_points_the_way() {
        let from = Location::new(0.0, 0.0, 0.0);
        assert!((facing(&from, &Location::new(0.0, 0.0, 5.0))).abs() < 0.01);
        assert!((facing(&from, &Location::new(-5.0, 0.0, 0.0)) - 90.0).abs() < 0.01);
    }
}
