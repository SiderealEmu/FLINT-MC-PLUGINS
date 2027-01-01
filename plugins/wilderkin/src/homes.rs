//! Where animals are at home: caves and dens under rocks, burrows, nests in trees and by the water, beaver
//! lodges. They are made of the land's own blocks, out of sight of everybody, and only where nobody has built.
//!
//! The land is cut into squares, and each has at most one home. What became of a square is kept in the
//! database, so it is decided once.

use crate::habits::{self, Beast, Kind};
use crate::land;
use crate::life::{Job, What};
use crate::sky::{Season, Sky};
use crate::wild::Wild;
use crate::world::*;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

/// How wide the squares are, for large homes and for small ones.
const SQUARE: [i32; 2] = [112, 48];
/// How far from a player a home may come into being, at least and at most, for both.
const MADE: [(f64, f64); 2] = [(58.0, 112.0), (40.0, 92.0)];
/// How often a place is looked for in a square before it stays without.
const TRIES: u8 = 9;
/// How near somebody is when those who live in a home come into the world.
const WAKES: f64 = 60.0;
/// How long a home stands empty when those who lived there died (three days).
const EMPTY: u64 = 72_000;
pub const NEST: &str = "wilderkin:nest";

pub const TABLES: &[&str] = &["homes"];

/// Which square: of large homes or of small ones, and where.
pub type Square = (bool, i32, i32);

#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub kind: Kind,
    pub who: String,
    /// Where they lie.
    pub heart: BlockPos,
    /// Where they come out.
    pub door: BlockPos,
    /// Until what age of the world nobody lives there.
    pub empty: u64,
}

impl Home {
    pub fn heart(&self) -> Location {
        self.heart.center().offset(0.0, -0.5, 0.0)
    }
    pub fn door(&self) -> Location {
        self.door.center().offset(0.0, -0.5, 0.0)
    }
}

/// A home near players, with who is about.
pub struct Lair {
    pub home: Home,
    /// Those out in the world, and whether they are young.
    pub folk: Vec<(i32, bool)>,
    /// Those who are inside, where nobody sees them.
    pub inside: Vec<bool>,
    /// Whether its people came into the world since somebody came near.
    pub lit: bool,
    /// Until when those inside stay there.
    pub hush: u64,
    /// Made for a look test: nothing of it is kept.
    pub test: bool,
}

enum Plot {
    /// Not decided; so many places were no good.
    Open(u8),
    Bare,
    Home(Lair),
}

#[derive(Default)]
pub struct Homes {
    plots: HashMap<Square, Plot>,
    /// Which animal lives where.
    pub of: HashMap<i32, Square>,
    /// What stood where homes of look tests were put.
    before: Vec<(BlockPos, BlockArea)>,
    kinds: HashMap<String, Stuff>,
}

// ---------------------------------------------------------------------------------------- what is there

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Air,
    /// Grass, flowers, a little snow.
    Plant,
    Water,
    Leaves,
    Log,
    /// Ground of the kinds that nobody builds with.
    Ground,
    /// Anything else: nothing is made here.
    Other,
}

/// What a block is. `open`: whether one walks through it.
pub fn stuff(block: &str, open: bool) -> Stuff {
    let id = id_of(block);
    let name = id.split_once(':').map_or(id, |b| b.1);
    let ends = |l: &[&str]| l.iter().any(|w| name.ends_with(w));
    match () {
        _ if is_air(block) => Stuff::Air,
        _ if matches!(name, "water" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant") || block.contains("waterlogged=true") => Stuff::Water,
        // (Leaves that somebody put there don't wither.)
        _ if name.ends_with("_leaves") => if block.contains("persistent=true") { Stuff::Other } else { Stuff::Leaves },
        _ if name.ends_with("_log") && !name.starts_with("stripped") => Stuff::Log,
        _ if !id.starts_with("minecraft:") && !open => Stuff::Other,
        _ if open => {
            let built = ["torch", "rail", "button", "plate", "sign", "banner", "wire", "lever", "repeater", "comparator", "fire", "lava", "head", "skull", "tripwire", "portal", "wheat", "carrots", "potatoes", "beetroots", "stem", "farm", "cobweb"];
            let carpet = name.ends_with("carpet") && !name.contains("moss");
            if carpet || name == NEST || built.iter().any(|w| name.contains(w)) { Stuff::Other } else { Stuff::Plant }
        }
        _ if ends(&["_ore", "_terracotta"]) && !name.contains("glazed") => Stuff::Ground,
        _ if matches!(
            name,
            "grass_block" | "dirt" | "podzol" | "mycelium" | "coarse_dirt" | "rooted_dirt" | "moss_block" | "pale_moss_block" | "mud" | "muddy_mangrove_roots" | "clay" | "sand" | "red_sand" | "gravel" | "snow_block" | "powder_snow" | "stone" | "calcite" | "andesite" | "diorite" | "granite" | "tuff" | "deepslate" | "dripstone_block" | "sandstone" | "red_sandstone" | "terracotta" | "packed_ice" | "blue_ice" | "ice"
        ) => Stuff::Ground,
        _ => Stuff::Other,
    }
}

/// A piece of land, read at once.
pub struct Patch {
    pub at: BlockPos,
    pub area: BlockArea,
    kinds: Vec<Stuff>,
}

impl Patch {
    fn index(&self, p: BlockPos) -> Option<usize> {
        let (x, y, z) = (p.x - self.at.x, p.y - self.at.y, p.z - self.at.z);
        let a = &self.area;
        (x >= 0 && y >= 0 && z >= 0 && x < a.width as i32 && y < a.height as i32 && z < a.depth as i32).then(|| (x + z * a.width as i32 + y * (a.width * a.depth) as i32) as usize)
    }
    pub fn stuff(&self, p: BlockPos) -> Stuff {
        self.index(p).map_or(Stuff::Other, |i| self.kinds[self.area.blocks[i] as usize])
    }
    pub fn block(&self, p: BlockPos) -> &str {
        self.index(p).map_or("", |i| &self.area.palette[self.area.blocks[i] as usize])
    }
    /// All places with one of these in it.
    pub fn all<'a>(&'a self, what: impl Fn(&str, Stuff) -> bool + 'a) -> impl Iterator<Item = BlockPos> + 'a {
        let good: Vec<bool> = self.area.palette.iter().zip(&self.kinds).map(|(b, k)| what(b, *k)).collect();
        let (w, d) = (self.area.width as usize, self.area.depth as usize);
        self.area.blocks.iter().enumerate().filter(move |(_, b)| good[**b as usize]).map(move |(i, _)| self.at.offset((i % w) as i32, (i / (w * d)) as i32, (i / w % d) as i32))
    }
    /// The height of the lowest free block over the ground in a column: trees stand on it. None where something
    /// built or water is, or where there is no ground.
    fn ground(&self, x: i32, z: i32, wet: bool) -> Option<i32> {
        for y in (0..self.area.height as i32).rev() {
            match self.stuff(BlockPos { x, y: self.at.y + y, z, ..self.at }) {
                Stuff::Air | Stuff::Plant | Stuff::Leaves | Stuff::Log => {}
                Stuff::Water if wet => {}
                Stuff::Ground => return Some(self.at.y + y + 1),
                _ => return None,
            }
        }
        None
    }
}

impl Patch {
    /// Whether its logs are trees and not a cabin.
    fn woods(&self) -> bool {
        let n = |k: Stuff| self.area.blocks.iter().filter(|b| self.kinds[**b as usize] == k).count();
        n(Stuff::Log) <= n(Stuff::Leaves) * 2
    }
}

impl Homes {
    /// Reads a box, from its lowest corner. None: a part of it is not loaded.
    pub fn read(&mut self, at: BlockPos, size: (i32, i32, i32)) -> Option<Patch> {
        // (Not below the world.)
        let low = if at.dimension == Dimension::Overworld { at.y.max(-64) } else { at.y.max(0) };
        let (size, at) = ((size.0, size.1 - (low - at.y), size.2), BlockPos { y: low, ..at });
        let area = server::read_blocks(at, at.offset(size.0 - 1, size.1 - 1, size.2 - 1)).ok()?;
        let kinds = area.palette.iter().map(|b| *self.kinds.entry(b.clone()).or_insert_with(|| stuff(b, server::get_block_info(b).is_some_and(|i| !i.solid)))).collect();
        Some(Patch { at, area, kinds })
    }
}

// ---------------------------------------------------------------------------------------- how they are made

/// Of what blocks the homes of a land are.
struct Look {
    rock: &'static [&'static str],
    floor: &'static [&'static str],
    soil: &'static [&'static str],
    /// What grows over it.
    green: &'static [&'static str],
}

fn look(lands: u32) -> Look {
    use land::*;
    let l = |w: u32| lands & w != 0;
    match () {
        _ if l(DESERT | OASIS) => Look { rock: &["sandstone", "sandstone", "smooth_sandstone"], floor: &["sandstone", "coarse_dirt"], soil: &["sandstone"], green: &[] },
        _ if l(BADLAND) => Look { rock: &["red_sandstone", "terracotta", "orange_terracotta", "red_sandstone"], floor: &["coarse_dirt", "red_sandstone"], soil: &["red_sandstone", "coarse_dirt"], green: &[] },
        _ if l(SAVANNA) => Look { rock: &["granite", "stone", "andesite", "granite"], floor: &["coarse_dirt", "rooted_dirt"], soil: &["coarse_dirt", "rooted_dirt"], green: &["short_grass"] },
        _ if l(JUNGLE | SWAMP | SWAMP_HOT) => Look { rock: &["mossy_cobblestone", "stone", "mossy_cobblestone", "moss_block"], floor: &["coarse_dirt", "moss_block"], soil: &["rooted_dirt", "coarse_dirt"], green: &["fern", "moss_carpet", "short_grass"] },
        _ if l(SNOW | PEAK_SNOW | SEA_ICE) => Look { rock: &["stone", "snow_block", "andesite", "packed_ice", "snow_block"], floor: &["snow_block", "gravel"], soil: &["snow_block", "coarse_dirt"], green: &[] },
        _ if l(TAIGA | DARK) => Look { rock: &["mossy_cobblestone", "stone", "cobblestone", "andesite"], floor: &["podzol", "coarse_dirt"], soil: &["coarse_dirt", "rooted_dirt", "podzol"], green: &["fern", "moss_carpet", "fern"] },
        _ => Look { rock: &["stone", "andesite", "cobblestone", "stone", "mossy_cobblestone"], floor: &["coarse_dirt", "gravel", "rooted_dirt"], soil: &["coarse_dirt", "rooted_dirt"], green: &["short_grass", "moss_carpet", "fern"] },
    }
}

/// From 0 to 1, always the same for a place and a seed.
fn hash(x: i32, y: i32, z: i32, seed: u32) -> f64 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ (z as u32).wrapping_mul(0xc2b2_ae3d) ^ seed.wrapping_mul(0x27d4_eb2f);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 13).wrapping_mul(0x297a_2d39);
    f64::from((h ^ h >> 16) & 0xffff) / 65536.0
}

fn pick(from: &[&'static str], h: f64) -> String {
    format!("minecraft:{}", from[((h * from.len() as f64) as usize).min(from.len() - 1)])
}

/// How a home lies: to the front it goes along `front` (x, z).
#[derive(Clone, Copy, PartialEq)]
struct Turn(i32, i32);

impl Turn {
    const ALL: [Turn; 4] = [Turn(0, 1), Turn(1, 0), Turn(0, -1), Turn(-1, 0)];
    /// The one nearest to where somebody looks.
    fn facing(yaw: f32) -> Turn {
        Turn::ALL[((-yaw / 90.0).round() as i32).rem_euclid(4) as usize]
    }
    /// `x` to the side and `z` to the front of the middle.
    fn of(self, x: i32, z: i32) -> (i32, i32) {
        (x * self.1 + z * self.0, z * self.1 - x * self.0)
    }
    fn name(self, x: i32, z: i32) -> &'static str {
        match self.of(x, z) {
            (1, _) => "east",
            (-1, _) => "west",
            (_, 1) => "south",
            _ => "north",
        }
    }
}

/// The blocks of a home, and its two places.
#[derive(Default)]
pub struct Plan {
    pub blocks: HashMap<(i32, i32, i32), String>,
    pub heart: (i32, i32, i32),
    pub door: (i32, i32, i32),
}

impl Plan {
    fn place(&self, (x, y, z): (i32, i32, i32), dimension: Dimension) -> BlockPos {
        BlockPos { dimension, x, y, z }
    }
}

/// From 0 to 1 too, but in soft hills some blocks wide.
fn soft(x: i32, z: i32, wide: f64, seed: u32) -> f64 {
    let (u, v) = (f64::from(x) / wide, f64::from(z) / wide);
    let (i, j) = (u.floor(), v.floor());
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(u - i), ease(v - j));
    let at = |a: i32, b: i32| hash(i as i32 + a, 31, j as i32 + b, seed);
    (at(0, 0) * (1.0 - u) + at(1, 0) * u) * (1.0 - v) + (at(0, 1) * (1.0 - u) + at(1, 1) * u) * v
}

/// The measures of a hill with a hollow in it.
struct Hill {
    /// How far it goes to each side, to the front and to the back, and how high it is.
    side: f64,
    front: f64,
    back: f64,
    high: f64,
    /// Half the hollow's width, half its depth, and its height.
    hollow: (f64, f64, f64),
    /// How high the way in is. It is three wide.
    gate: i32,
}

const CAVE: Hill = Hill { side: 7.6, front: 5.3, back: 8.4, high: 5.6, hollow: (3.1, 3.3, 3.3), gate: 3 };
const DEN: Hill = Hill { side: 5.7, front: 4.1, back: 6.4, high: 4.0, hollow: (2.1, 2.4, 2.3), gate: 2 };

/// A hollow under a hill, dug into a slope where there is one. `at`: the ground in its middle.
fn cave(patch: &Patch, kind: Kind, at: BlockPos, face: Turn, lands: u32, seed: u32) -> Option<Plan> {
    let m = if kind == Kind::Cave { &CAVE } else { &DEN };
    let (w, d, b) = (m.side.ceil() as i32, m.front.ceil() as i32 - 1, m.back.ceil() as i32);
    if !patch.woods() {
        return None;
    }
    let high = |t: Turn, x: i32, z: i32| {
        let (dx, dz) = t.of(x, z);
        patch.ground(at.x + dx, at.z + dz, false)
    };
    // It looks down the slope, and there is room before it, at the height of its floor.
    let front = |t: Turn| {
        let y = high(t, 0, d + 1)?;
        let clear = |x: i32, z: i32| {
            let (dx, dz) = t.of(x, z);
            (0..3).all(|k| patch.stuff(BlockPos { x: at.x + dx, y: y + k, z: at.z + dz, ..at }) != Stuff::Log)
        };
        let even = (-1..=1).all(|x| (d - 1..=d + 3).all(|z| high(t, x, z).is_some_and(|g| (y - 1..=y + 1).contains(&g)) && clear(x, z)));
        even.then(|| ((-2..=2).filter_map(|x| high(t, x, -b)).sum::<i32>() - 5 * y + 2 * (t == face) as i32, t, y))
    };
    let (_, t, y) = Turn::ALL.into_iter().filter_map(front).max_by_key(|f| f.0)?;
    let at = BlockPos { y, ..at };
    let mut ground = HashMap::new();
    for x in -w..=w {
        for z in -b..=d + 2 {
            let g = high(t, x, z)? - at.y;
            if !(-3..=10).contains(&g) {
                return None;
            }
            ground.insert((x, z), g);
        }
    }
    let l = look(lands);
    let turf = {
        let (dx, dz) = t.of(w, -b);
        patch.block(BlockPos { y: at.y + ground[&(w, -b)] - 1, x: at.x + dx, z: at.z + dz, ..at }).to_string()
    };
    let inside = |x: i32, y: i32, z: i32| (f64::from(x) / m.hollow.0).powi(2) + (f64::from(z) / m.hollow.1).powi(2) + (f64::from(y) / m.hollow.2).powi(2) < 1.0;
    let open = |x: i32, y: i32, z: i32| {
        // (The way in has round shoulders, one rounder than the other.)
        let way = z > 0 && z <= d + 2 && x.abs() <= 1 && y < m.gate - (x == 1 || x == -1 && hash(0, 1, 9, seed) < 0.5) as i32;
        y >= 0 && (inside(x, y, z) || way)
    };
    // How high the hill is, over the floor; the land itself may be higher.
    let hill = |x: i32, z: i32| {
        let g = ground.get(&(x, z)).copied().unwrap_or(0);
        let r = 1.0 - (f64::from(x) / m.side).powi(2) - (f64::from(z) / if z > 0 { m.front } else { m.back }).powi(2);
        if r <= 0.0 {
            return g;
        }
        let h = (m.high * r.powf(0.62) + soft(x, z, 2.7, seed) * 2.0 - 0.9).round() as i32;
        let roof = (0..8).rev().find(|y| open(x, *y, z)).map_or(0, |y| y + 2);
        h.max(roof).max(g)
    };
    let mut p = Plan::default();
    let mut set = |x: i32, y: i32, z: i32, b: String| {
        let (dx, dz) = t.of(x, z);
        p.blocks.insert((at.x + dx, at.y + y, at.z + dz), b);
    };
    let rock = |x: i32, y: i32, z: i32| pick(l.rock, (soft(x + y, z - y, 2.2, seed + 2) * 1.5 - 0.25 + (hash(x, y, z, seed) - 0.5) * 0.2).clamp(0.0, 0.999));
    let under = |x: i32, z: i32| (0..8).any(|y| open(x, y, z)) && z > d;
    for (&(x, z), &g) in &ground {
        let high = if under(x, z) { g } else { hill(x, z) };
        let low = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|(i, j)| if under(x + i, z + j) { 0 } else { hill(x + i, z + j) }).min().unwrap_or(high);
        let grown = high - low <= 2 && soft(x, z, 3.1, seed + 1) < 0.78;
        for y in g.min(0) - 1..high {
            let dug = (-1..=1).any(|k| open(x + k, y, z) || open(x, y, z + k) || open(x, y + k, z));
            if open(x, y, z) {
                set(x, y, z, "minecraft:air".into());
            } else if y >= g {
                let top = y + 1 == high && grown && !open(x, y - 1, z);
                set(x, y, z, if top { turf.clone() } else { rock(x, y, z) });
            } else if y >= 0 && dug {
                // The walls of what was dug.
                set(x, y, z, rock(x, y, z));
            }
        }
        // What grew there makes room, trees on the roof stay.
        for y in g.max(0)..9 {
            if open(x, y, z) {
                set(x, y, z, "minecraft:air".into());
            }
        }
        if open(x, 0, z) && (g >= 0 || z <= d) {
            set(x, -1, z, pick(l.floor, soft(x, z, 1.7, seed + 3)));
        }
        if high > g && grown && !l.green.is_empty() && !open(x, high - 1, z) && !open(x, high - 2, z) && hash(x, 5, z, seed) < 0.28 {
            let (dx, dz) = t.of(x, z);
            if patch.stuff(at.offset(dx, high, dz)) == Stuff::Air {
                set(x, high, z, pick(l.green, hash(x, 6, z, seed)));
            }
        }
    }
    // Boulders beside the way in.
    for (x, h) in [(-3, 1 + (hash(1, 0, 0, seed) < 0.5) as i32), (3, 1)] {
        if let Some(&g) = ground.get(&(x, d + 1)) {
            for y in g..g + h {
                set(x, y, d + 1, rock(x, y, d));
            }
        }
    }
    drop(set);
    let put = |p: &mut Plan, x: i32, y: i32, z: i32, b: &str| {
        let (dx, dz) = t.of(x, z);
        p.blocks.insert((at.x + dx, at.y + y, at.z + dz), b.into());
    };
    let deep = (1..).take_while(|z| open(0, 1, -z)).last().unwrap_or(0);
    // A little light, so that nothing worse than a bear comes to live in it.
    put(&mut p, 0, 1, -deep, &format!("minecraft:glow_lichen[{}=true]", t.name(0, -1)));
    let side = (1..).take_while(|x| open(*x, 0, 0)).last().unwrap_or(0);
    put(&mut p, -side, 0, -1, "minecraft:bone_block[axis=x]");
    if lands & (land::SNOW | land::DESERT | land::BADLAND) == 0 {
        for (x, z) in [(side, 0), (side - 1, -1), (1 - side, 1)] {
            if open(x, 0, z) {
                put(&mut p, x, 0, z, "minecraft:moss_carpet");
            }
        }
        let high = (0..).take_while(|y| open(1, *y, 1)).last().unwrap_or(0);
        if high > 1 {
            put(&mut p, 1, high, 1, "minecraft:hanging_roots");
        }
    }
    let spot = |x: i32, z: i32| {
        let (dx, dz) = t.of(x, z);
        (at.x + dx, at.y, at.z + dz)
    };
    (p.heart, p.door) = (spot(0, 0), spot(0, d + 2));
    tidy(&mut p);
    Some(p)
}

/// Plants stay only on earth, as the game has it.
fn tidy(p: &mut Plan) {
    let bad: Vec<(i32, i32, i32)> = p.blocks.iter().filter(|(at, b)| ["minecraft:fern", "minecraft:short_grass"].contains(&b.as_str()) && !p.blocks.get(&(at.0, at.1 - 1, at.2)).is_some_and(|u| ["grass_block", "dirt", "podzol", "moss_block"].iter().any(|e| u.contains(e)))).map(|(at, _)| *at).collect();
    for b in bad {
        p.blocks.remove(&b);
    }
}

/// A mound of earth with holes in it.
fn burrow(patch: &Patch, at: BlockPos, t: Turn, lands: u32, seed: u32) -> Option<Plan> {
    let l = look(lands);
    let mut p = Plan::default();
    if !patch.woods() {
        return None;
    }
    let turf = patch.block(at.offset(0, -1, 0)).to_string();
    // Three holes that lead in from different sides, and bare earth before each.
    let hole = |x: i32, z: i32| x == 0 && z > 0 || z == 0 && x > 0 || z == -1 && x < -1;
    let hill = |x: i32, z: i32| {
        let r = 1.0 - f64::from(x * x) / 15.0 - f64::from(z * z) / 13.0;
        if r <= 0.0 { 0 } else { (1.9 * r.powf(0.5) + soft(x, z, 2.3, seed) * 0.9 - 0.3).round() as i32 }
    };
    for x in -5i32..=5 {
        for z in -5i32..=5 {
            let (dx, dz) = t.of(x, z);
            let g = patch.ground(at.x + dx, at.z + dz, false)? - at.y;
            if !(-1..=1).contains(&g) || hole(x, z) && patch.stuff(at.offset(dx, 0, dz)) == Stuff::Log {
                return None;
            }
            let mut set = |y: i32, b: String| p.blocks.insert((at.x + dx, at.y + y, at.z + dz), b);
            let roofed = hill(x, z) >= 1 && x.abs().max(z.abs()) <= 2;
            let high = if roofed { hill(x, z).max(2) } else { hill(x, z) };
            if hole(x, z) && x.abs().max(z.abs()) <= 4 {
                set(-1, pick(l.floor, hash(x, 3, z, seed)));
                set(0, "minecraft:air".into());
                if !roofed {
                    set(1, "minecraft:air".into());
                    continue;
                }
            }
            for y in g..high {
                if hole(x, z) && y == 0 {
                    continue;
                }
                let top = y + 1 == high && !(hole(x, z) && y == 1);
                set(y, if top && soft(x, z, 2.1, seed + 1) < 0.72 { turf.clone() } else { pick(l.soil, hash(x, y, z, seed)) });
            }
            if high > g && !l.green.is_empty() && !hole(x, z) && hash(x, 5, z, seed) < 0.3 && patch.stuff(at.offset(dx, high, dz)) == Stuff::Air {
                set(high, pick(l.green, hash(x, 6, z, seed)));
            }
        }
    }
    let spot = |x: i32, z: i32| {
        let (dx, dz) = t.of(x, z);
        (at.x + dx, at.y, at.z + dz)
    };
    (p.heart, p.door) = (spot(0, 2), spot(0, 4));
    tidy(&mut p);
    Some(p)
}

/// A heap of sticks and mud at the water.
pub fn lodge(patch: &Patch, at: BlockPos, seed: u32) -> Option<Plan> {
    let t = Turn::ALL.into_iter().filter(|t| (3..=5).all(|z| { let (dx, dz) = t.of(0, z); patch.ground(at.x + dx, at.z + dz, false).is_some_and(|g| (g - at.y).abs() <= 1) })).max_by_key(|t| {
        (-4..0).filter(|z| { let (dx, dz) = t.of(0, *z); patch.stuff(at.offset(dx, -1, dz)) == Stuff::Water }).count()
    })?;
    let mut p = Plan::default();
    let mut wet = 0;
    for x in -4..=4 {
        for z in -4..=4 {
            let (dx, dz) = t.of(x, z);
            let r = 1.0 - (x * x + z * z) as f64 / 12.5;
            let g = patch.ground(at.x + dx, at.z + dz, true)? - at.y;
            if r <= 0.0 {
                continue;
            }
            if !(-5..=1).contains(&g) {
                return None;
            }
            wet += (patch.stuff(at.offset(dx, -1, dz)) == Stuff::Water) as u32;
            let high = (2.9 * r.sqrt() + soft(x, z, 2.0, seed) * 0.7 - 0.2).round() as i32;
            for y in g..high {
                let h = hash(x, y, z, seed);
                let b = match () {
                    // The way in, from the land.
                    _ if y == 0 && x == 0 && z > 1 => continue,
                    _ if h < 0.5 => "minecraft:muddy_mangrove_roots[axis=y]".to_string(),
                    _ if h < 0.72 => "minecraft:spruce_wood[axis=x]".to_string(),
                    _ if h < 0.9 => "minecraft:oak_wood[axis=z]".to_string(),
                    _ => "minecraft:packed_mud".to_string(),
                };
                p.blocks.insert((at.x + dx, at.y + y, at.z + dz), b);
            }
        }
    }
    if !(8..=32).contains(&wet) {
        return None;
    }
    let spot = |x: i32, z: i32| {
        let (dx, dz) = t.of(x, z);
        (at.x + dx, at.y, at.z + dz)
    };
    (p.heart, p.door) = (spot(0, 2), spot(0, 4));
    Some(p)
}

/// A nest on the ground between reeds, at the water.
pub fn reeds(patch: &Patch, at: BlockPos, lands: u32, seed: u32) -> Option<Plan> {
    let mut p = Plan::default();
    let wet = |x: i32, z: i32| patch.stuff(at.offset(x, -1, z)) == Stuff::Water;
    if !(-3..=3).any(|x| (-3..=3).any(|z| wet(x, z))) || patch.stuff(at.offset(0, -1, 0)) != Stuff::Ground {
        return None;
    }
    let mut out = None;
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let b = at.offset(x, 0, z);
            if patch.stuff(b.offset(0, -1, 0)) != Stuff::Ground || !matches!(patch.stuff(b), Stuff::Air | Stuff::Plant) {
                continue;
            }
            if (x, z) == (0, 0) {
                continue;
            }
            let soil = patch.block(b.offset(0, -1, 0));
            let earth = ["grass_block", "dirt", "podzol", "mud", "moss"].iter().any(|e| soil.contains(e));
            let shore = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(i, j)| wet(x + i, z + j));
            let h = hash(x, 0, z, seed);
            // (Cane falls where the water freezes.)
            if shore && lands & land::SNOW == 0 && (earth && !soil.contains("mud") || soil.contains("sand")) && h < 0.75 {
                for y in 0..1 + (h * 10.0) as i32 % 2 {
                    p.blocks.insert((b.x, b.y + y, b.z), "minecraft:sugar_cane".into());
                }
            } else if earth && h < 0.7 && patch.stuff(b.offset(0, 1, 0)) == Stuff::Air {
                p.blocks.insert((b.x, b.y, b.z), "minecraft:tall_grass[half=lower]".into());
                p.blocks.insert((b.x, b.y + 1, b.z), "minecraft:tall_grass[half=upper]".into());
            } else {
                out.get_or_insert((b.x, b.y, b.z));
            }
        }
    }
    p.blocks.insert((at.x, at.y, at.z), format!("{NEST}[young=eggs]"));
    p.heart = (at.x, at.y, at.z);
    p.door = out?;
    Some(p)
}

/// A nest on a branch. `low`: the height of the ground below.
pub fn nest(patch: &Patch, low: i32, dimension: Dimension) -> Option<Plan> {
    let open = |p: BlockPos| matches!(patch.stuff(p), Stuff::Air | Stuff::Leaves);
    let mut best: Option<(i32, BlockPos, (i32, i32), i32)> = None;
    for log in patch.all(|b, s| s == Stuff::Log && !b.contains("axis=x") && !b.contains("axis=z")) {
        let high = log.y - low;
        if !(3..=14).contains(&high) || patch.stuff(log.offset(0, 1, 0)) != Stuff::Log && patch.stuff(log.offset(0, 1, 0)) != Stuff::Leaves {
            continue;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for far in 1..=3 {
                let at = |k: i32, y: i32| log.offset(dx * k, y, dz * k);
                if !(1..=far).all(|k| open(at(k, 0))) || !open(at(far, 1)) || !open(at(far, 2)) {
                    break;
                }
                // To be seen from below and from the side: nothing but air around the far end.
                let free = [at(far + 1, 0), at(far + 1, 1), at(far, 1), at(far, 2), at(far, -1), at(far, -2), at(far, 1).offset(dz, 0, dx), at(far, 1).offset(-dz, 0, -dx)];
                let air = free.iter().filter(|p| patch.stuff(**p) == Stuff::Air).count() as i32;
                let score = air * 3 - (high - 6).abs() - far * 2;
                if air >= 4 && best.as_ref().is_none_or(|b| score > b.0) {
                    best = Some((score, log, (dx, dz), far));
                }
            }
        }
    }
    let (_, log, (dx, dz), far) = best?;
    let mut p = Plan::default();
    let wood = id_of(patch.block(log)).to_string();
    for k in 1..=far {
        p.blocks.insert((log.x + dx * k, log.y, log.z + dz * k), format!("{wood}[axis={}]", if dx != 0 { "x" } else { "z" }));
    }
    let n = (log.x + dx * far, log.y + 1, log.z + dz * far);
    p.blocks.insert(n, format!("{NEST}[young=eggs]"));
    p.blocks.insert((n.0, n.1 + 1, n.2), "minecraft:air".into());
    p.heart = n;
    let _ = dimension;
    p.door = (n.0 + dx, n.1, n.2 + dz);
    Some(p)
}

/// How much land each kind takes around its middle: to the sides, down and up.
fn reach(kind: Kind) -> (i32, i32, i32) {
    match kind {
        Kind::Cave => (10, 9, 20),
        Kind::Den => (8, 8, 18),
        Kind::Nest => (6, 2, 20),
        Kind::Burrow => (6, 4, 16),
        _ => (6, 6, 12),
    }
}

/// What a nest holds: that changes with the days. None in winter.
pub fn young(home: &Home, day: u64, winter: bool) -> &'static str {
    let d = day + (home.heart.x as i64 * 7 + home.heart.z as i64 * 3).unsigned_abs();
    match d % 7 {
        _ if winter => "none",
        0 => "none",
        1..=3 => "eggs",
        _ => "chicks",
    }
}

// ---------------------------------------------------------------------------------------- where they are

fn middle((big, x, z): Square) -> (f64, f64) {
    let s = f64::from(SQUARE[!big as usize]);
    ((f64::from(x) + 0.5) * s, (f64::from(z) + 0.5) * s)
}

fn flat(a: &Location, x: f64, z: f64) -> f64 {
    (a.x - x).hypot(a.z - z)
}

impl Homes {
    pub fn open() -> Result<Homes, String> {
        db::batch(
            "CREATE TABLE IF NOT EXISTS homes (big INTEGER NOT NULL, x INTEGER NOT NULL, z INTEGER NOT NULL, kind TEXT NOT NULL, who TEXT NOT NULL, hx INTEGER NOT NULL, hy INTEGER NOT NULL, hz INTEGER NOT NULL, \
             dx INTEGER NOT NULL, dy INTEGER NOT NULL, dz INTEGER NOT NULL, empty INTEGER NOT NULL, PRIMARY KEY (big, x, z)) WITHOUT ROWID",
        )?;
        Ok(Homes::default())
    }

    fn known(sq: Square) -> Option<Plot> {
        let rows = db::query("SELECT kind, who, hx, hy, hz, dx, dy, dz, empty FROM homes WHERE big = ? AND x = ? AND z = ?", &[i64::from(sq.0).into(), i64::from(sq.1).into(), i64::from(sq.2).into()]).ok()?;
        let r = rows.rows.first()?;
        let n = |i: usize| r[i].as_i64().unwrap_or(0) as i32;
        let Some(kind) = Kind::read(r[0].as_str().unwrap_or_default()) else { return Some(Plot::Bare) };
        let at = |i: usize| BlockPos { dimension: Dimension::Overworld, x: n(i), y: n(i + 1), z: n(i + 2) };
        let home = Home { kind, who: r[1].as_str().unwrap_or_default().to_string(), heart: at(2), door: at(5), empty: r[8].as_i64().unwrap_or(0) as u64 };
        Some(Plot::Home(Lair::new(home, false)))
    }

    fn note(sq: Square, home: Option<&Home>) {
        let o = BlockPos { dimension: Dimension::Overworld, x: 0, y: 0, z: 0 };
        let (kind, who, h, d, empty) = home.map_or(("", "", o, o, 0), |h| (h.kind.word(), h.who.as_str(), h.heart, h.door, h.empty));
        let n = |n: i32| DbValue::from(i64::from(n));
        let values = [i64::from(sq.0).into(), n(sq.1), n(sq.2), kind.into(), who.into(), n(h.x), n(h.y), n(h.z), n(d.x), n(d.y), n(d.z), (empty as i64).into()];
        if let Err(e) = db::execute("INSERT OR REPLACE INTO homes VALUES (?,?,?,?,?,?,?,?,?,?,?,?)", &values) {
            flint_plugin::warn!("an animal's home can't be kept: {e}");
        }
    }

    pub fn lair(&mut self, sq: Square) -> Option<&mut Lair> {
        match self.plots.get_mut(&sq) {
            Some(Plot::Home(l)) => Some(l),
            _ => None,
        }
    }
    /// The home of an animal.
    pub fn home_of(&mut self, id: i32) -> Option<&mut Lair> {
        let sq = *self.of.get(&id)?;
        self.lair(sq)
    }
    pub fn lairs(&mut self) -> impl Iterator<Item = (Square, &mut Lair)> {
        self.plots.iter_mut().filter_map(|(s, p)| if let Plot::Home(l) = p { Some((*s, l)) } else { None })
    }

    /// It does not live there any more: it died, or went with somebody.
    pub fn leaves(&mut self, id: i32, died: bool) {
        let Some(sq) = self.of.remove(&id) else { return };
        let Some(l) = self.lair(sq) else { return };
        l.folk.retain(|f| f.0 != id);
        if l.folk.iter().all(|f| f.1) && l.inside.iter().all(|b| *b) && !l.test {
            l.home.empty = server::game_time() + if died { EMPTY } else { EMPTY / 3 };
            let home = l.home.clone();
            Homes::note(sq, Some(&home));
        }
    }

    /// Puts it into the land.
    fn build(&mut self, patch: &Patch, plan: &Plan) -> Result<(), String> {
        let mut area = patch.area.clone();
        area.blocks.fill(0);
        area.palette = vec![String::new()];
        area.data.clear();
        for ((x, y, z), b) in &plan.blocks {
            let Some(i) = patch.index(BlockPos { x: *x, y: *y, z: *z, ..patch.at }) else { continue };
            let n = area.palette.iter().position(|p| p == b).unwrap_or_else(|| {
                area.palette.push(b.clone());
                area.palette.len() - 1
            });
            area.blocks[i] = n as u16;
        }
        server::set_blocks(patch.at, &area, AreaPlacing { turn: TemplateTurn::None, mirror: TemplateMirror::None, updates: false }).map(|_| ())
    }

    /// A home of a kind around a place, if there is room. `test`: what was there comes back later.
    pub fn make(&mut self, kind: Kind, who: &str, around: Location, lands: u32, seed: u32, test: bool) -> Option<Home> {
        let b = around.block();
        let (r, down, up) = reach(kind);
        let patch = self.read(b.offset(-r, -down, -r), (2 * r + 1, down + up, 2 * r + 1))?;
        let face = Turn::facing(around.yaw);
        let plan = match kind {
            Kind::Cave | Kind::Den => cave(&patch, kind, b, face, lands, seed),
            Kind::Burrow => burrow(&patch, b, face, lands, seed),
            Kind::Nest => nest(&patch, b.y, b.dimension),
            Kind::Reeds => reeds(&patch, b, lands, seed),
            Kind::Lodge => lodge(&patch, b, seed),
        }?;
        let outside = BlockPos { x: i32::MAX, z: i32::MAX, ..b };
        if !test && [(0, 0), (r, r), (-r, r), (r, -r), (-r, -r)].iter().any(|(x, z)| !claims::machine(outside, b.offset(*x, 0, *z))) {
            return None;
        }
        if let Err(e) = self.build(&patch, &plan) {
            flint_plugin::warn!("a {} can't be made: {e}", kind.word());
            return None;
        }
        if test {
            self.remember(&patch);
        }
        Some(Home { kind, who: who.to_string(), heart: plan.place(plan.heart, b.dimension), door: plan.place(plan.door, b.dimension), empty: 0 })
    }

    /// What is there now comes back after the look test.
    pub fn remember(&mut self, patch: &Patch) {
        self.before.push((patch.at, patch.area.clone()));
    }

    /// Homes of look tests are gone, and the land is as before.
    pub fn undo(&mut self) {
        let how = || AreaPlacing { turn: TemplateTurn::None, mirror: TemplateMirror::None, updates: false };
        for (at, area) in std::mem::take(&mut self.before).into_iter().rev() {
            let _ = server::set_blocks(at, &area, how());
        }
        self.plots.retain(|_, p| !matches!(p, Plot::Home(l) if l.test));
    }

    /// One more home of a look test.
    pub fn add_test(&mut self, home: Home) -> Square {
        let n = self.before.len() as i32;
        let sq = (true, i32::MAX, n);
        self.plots.insert(sq, Plot::Home(Lair::new(home, true)));
        sq
    }
}

impl Lair {
    fn new(home: Home, test: bool) -> Lair {
        Lair { home, folk: Vec::new(), inside: Vec::new(), lit: false, hush: 0, test }
    }
}

// ---------------------------------------------------------------------------------------- what goes on there

impl Wild {
    /// Every other second: new homes where nobody looks, and life in those nearby.
    pub fn homes_beat(&mut self, now: u64, here: &[&Player], sky: &Sky) {
        let places: Vec<Location> = here.iter().filter(|p| p.location.dimension == Dimension::Overworld).map(|p| p.location).collect();
        if places.is_empty() {
            return;
        }
        if self.cfg.homes > 0.0 {
            // (Most squares were decided long ago, or can't be just now.)
            for _ in 0..6 {
                if self.settle(&places) {
                    break;
                }
            }
        }
        self.visit(now, here, &places, sky);
        if now % 1200 < 40 {
            let far = |sq: &Square| {
                let (x, z) = middle(*sq);
                places.iter().all(|p| flat(p, x, z) > 300.0)
            };
            self.homes.plots.retain(|sq, p| !far(sq) || matches!(p, Plot::Home(l) if l.test || !l.folk.is_empty()));
        }
    }

    /// Looks at one square near one of the players, and perhaps makes a home there. Whether there was anything
    /// to decide.
    fn settle(&mut self, places: &[Location]) -> bool {
        let p = places[self.rng.below(places.len())];
        let big = self.rng.chance(0.35);
        let (size, (least, most)) = (SQUARE[!big as usize], MADE[!big as usize]);
        let (a, r) = (self.rng.unit() * std::f64::consts::TAU, least + self.rng.unit() * (most - least));
        let (x, z) = ((p.x + a.cos() * r).floor() as i32, (p.z + a.sin() * r).floor() as i32);
        // Not at the border: each has some way to the next.
        let edge = if big { 14 } else { 8 };
        let inner = |v: i32| (edge..size - edge).contains(&v.rem_euclid(size));
        let sq = (big, x.div_euclid(size), z.div_euclid(size));
        let plot = self.homes.plots.entry(sq).or_insert_with(|| Homes::known(sq).unwrap_or(Plot::Open(0)));
        let Plot::Open(tries) = plot else { return false };
        if !inner(x) || !inner(z) || places.iter().any(|o| flat(o, f64::from(x), f64::from(z)) < least) || !server::is_loaded(BlockPos { dimension: Dimension::Overworld, x, y: 64, z }) {
            return false;
        }
        *tries += 1;
        let tries = *tries;
        let share = if big { 0.6 } else { 0.7 } * self.cfg.homes;
        let home = if hash(sq.1, big as i32, sq.2, 77) < share { self.found(big, x, z) } else { None };
        if let Some(home) = home {
            Homes::note(sq, Some(&home));
            self.homes.plots.insert(sq, Plot::Home(Lair::new(home, false)));
        } else if tries >= TRIES || hash(sq.1, big as i32, sq.2, 77) >= share {
            Homes::note(sq, None);
            self.homes.plots.insert(sq, Plot::Bare);
        }
        true
    }

    fn found(&mut self, big: bool, x: i32, z: i32) -> Option<Home> {
        let at = surface(Dimension::Overworld, x, z, false)?;
        let b = at.block();
        if b.y < 60 {
            return None;
        }
        let lands = land::at(&server::biome(b), &server::biome(b.offset(24, 0, 0)));
        let kinds: &[Kind] = match () {
            _ if big => &[Kind::Cave, Kind::Den],
            _ if by_water(&at) => &[Kind::Reeds, Kind::Reeds, Kind::Lodge],
            _ if server::highest_block(b.dimension, x, z).is_some_and(|y| y > b.y + 2) => &[Kind::Nest, Kind::Nest, Kind::Burrow],
            _ => &[Kind::Burrow],
        };
        let without = &self.cfg.without;
        let can: Vec<(Kind, &'static str)> = kinds.iter().flat_map(|k| k.who(lands).into_iter().map(|w| (*k, w))).filter(|(_, w)| !without.iter().any(|o| o == w)).collect();
        let (kind, who) = *self.rng.pick(&can)?;
        let seed = self.rng.below(1 << 30) as u32;
        // (Those at the water: a few steps to the shore.)
        let at = if matches!(kind, Kind::Reeds | Kind::Lodge) { self.shore(at)? } else { at };
        let yaw = self.rng.below(4) as f32 * 90.0;
        self.homes.make(kind, who, Location { yaw, ..at }, lands, seed, false)
    }

    /// Dry ground right at the water, near a place.
    pub fn shore(&mut self, at: Location) -> Option<Location> {
        let b = at.block();
        let patch = self.homes.read(b.offset(-9, -3, -9), (19, 6, 19))?;
        let dry = |p: BlockPos| patch.stuff(p) == Stuff::Ground && matches!(patch.stuff(p.offset(0, 1, 0)), Stuff::Air | Stuff::Plant);
        let wet = |p: BlockPos| patch.stuff(p) == Stuff::Water && matches!(patch.stuff(p.offset(0, 1, 0)), Stuff::Air | Stuff::Plant);
        let good = patch.all(|_, s| s == Stuff::Ground).filter(|p| dry(*p) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(x, z)| wet(p.offset(*x, 0, *z)))).min_by_key(|p| (p.x - b.x).pow(2) + (p.z - b.z).pow(2))?;
        Some(good.offset(0, 1, 0).center().offset(0.0, -0.5, 0.0))
    }

    /// Who lives near players comes into the world, goes in and out.
    fn visit(&mut self, now: u64, here: &[&Player], places: &[Location], sky: &Sky) {
        let time = server::game_time();
        let near: Vec<(Square, f64)> = self.homes.lairs().map(|(s, l)| (s, places.iter().map(|p| p.distance(&l.home.heart())).fold(f64::MAX, f64::min))).filter(|(_, d)| *d < 110.0).collect();
        for (sq, far) in near {
            let Some(l) = self.homes.lair(sq) else { continue };
            l.folk.retain(|f| server::get_entity(f.0).is_some());
            if l.lit && far > 80.0 && l.folk.is_empty() {
                l.lit = false;
                l.inside.clear();
            }
            let home = l.home.clone();
            if far < 6.0 {
                let what = match home.kind {
                    Kind::Nest | Kind::Reeds => "wilderkin:nest",
                    _ => "wilderkin:home",
                };
                for p in here.iter().filter(|p| p.location.distance(&home.heart()) < 6.0) {
                    feats::give(p, what);
                }
            }
            if !l.lit && far < WAKES && time >= home.empty && self.cfg.homes > 0.0 {
                l.lit = true;
                self.populate(sq, &home, far, places, sky, now);
                continue;
            }
            // Out again, one after the other, when it is quiet.
            let Some(l) = self.homes.lair(sq) else { continue };
            if !l.inside.is_empty() && now >= l.hush && far > 9.0 && far < WAKES && habits::named(&home.who).is_some_and(|b| self.awake(b)) && self.rng.chance(0.3) {
                let baby = self.homes.lair(sq).and_then(|l| l.inside.pop()).unwrap_or(false);
                self.comes_out(sq, &home, baby);
            }
        }
    }

    /// Whether it is its time of the day.
    pub fn awake(&self, b: Beast) -> bool {
        b.nocturnal() == self.night
    }

    fn resident(&mut self, sq: Square, home: &Home, at: Location, baby: bool) -> Option<Entity> {
        let b = habits::named(&home.who)?;
        let test = sq.1 == i32::MAX;
        let id = match server::spawn_entity(&b.kind(), at, None) {
            Ok(id) => id,
            Err(e) => {
                flint_plugin::warn!("no {} could be at home: {e}", home.who);
                return None;
            }
        };
        let _ = server::set_saved(id, false);
        if baby {
            let _ = server::set_baby(id, Some(48_000));
        }
        let e = server::get_entity(id)?;
        self.guests.insert(id);
        self.homes.of.insert(id, sq);
        if let Some(l) = self.homes.lair(sq) {
            l.folk.push((id, baby));
        }
        if test {
            let _ = e.set_data("brought", crate::plugin::TEST);
        }
        let _ = e.set_task(StayTask::near(home.door(), if b.flies() { 18.0 } else { 13.0 }));
        Some(e)
    }

    fn comes_out(&mut self, sq: Square, home: &Home, baby: bool) {
        let Some(e) = self.resident(sq, home, home.heart(), baby) else { return };
        particles("minecraft:block{block_state:\"minecraft:dirt\"}", home.heart().offset(0.0, 0.3, 0.0), 8, 0.2, 0.05);
        let _ = e.walk_to(home.door(), 1.1);
    }

    pub fn populate(&mut self, sq: Square, home: &Home, far: f64, places: &[Location], sky: &Sky, now: u64) {
        let Some(b) = habits::named(&home.who) else { return };
        let biome = server::biome(home.heart);
        let season = sky.season_in(&biome);
        let winter = season == Some(Season::Winter);
        if let Beast::Ours(s) = b {
            let peril = self.peril.at(places.iter().map(|p| ("", p.distance(&home.heart()))));
            let share = s.nature.share(peril);
            if share < 1.0 && !self.rng.chance(share) {
                return;
            }
        }
        if matches!(home.kind, Kind::Nest | Kind::Reeds) {
            let chicks = young(home, server::game_time() / 24_000, winter);
            if id_of(&server::get_block(home.heart)) == NEST {
                let _ = server::set_block_property(home.heart, "young", chicks);
            }
        }
        // Birds of the south, and those who sleep until spring.
        if winter && matches!(b, Beast::Ours(s) if s.is(crate::species::NO_WINTER)) && !home.kind.hides() {
            return;
        }
        let asleep = !self.awake(b) || winter && matches!(b.id(), "bear" | "blackbear");
        let (most, cubs) = home.kind.family(&home.who);
        let grown = if home.kind == Kind::Nest { most } else { self.rng.between(1.max(most / 2), most) };
        let few = if season == Some(Season::Spring) { cubs.min(1) } else { 0 };
        let cubs = self.rng.between(few, cubs);
        let small = matches!(home.kind, Kind::Burrow | Kind::Lodge);
        for k in 0..grown + cubs {
            let baby = k >= grown;
            if small && (asleep || far < 20.0 || k % 2 == 1) {
                if let Some(l) = self.homes.lair(sq) {
                    l.inside.push(baby);
                }
                continue;
            }
            let (dx, dz) = (self.rng.unit() * 2.0 - 1.0, self.rng.unit() * 2.0 - 1.0);
            let indoors = asleep || far < 20.0 || baby || k == 0 && home.kind != Kind::Burrow && home.kind != Kind::Lodge;
            let at = match home.kind {
                Kind::Nest if k == 0 => home.heart().offset(0.0, 0.1, 0.0),
                Kind::Nest => home.heart().offset(dx * 2.0, 2.0, dz * 2.0),
                _ if indoors && home.kind != Kind::Reeds => home.heart().offset(dx * 0.9, 0.0, dz * 0.9),
                _ => home.door().offset(dx * 1.5, 0.0, dz * 1.5),
            };
            let yaw = (home.door().x - home.heart().x).atan2(home.door().z - home.heart().z).to_degrees() as f32 * -1.0;
            let Some(e) = self.resident(sq, home, Location { yaw: yaw + (dx * 40.0) as f32, ..at }, baby) else { continue };
            if indoors {
                // At home, and at rest.
                self.jobs.insert(e.id, Job::new(b, What::Rest { at: home.heart(), there: true }, now, if asleep { 4_000 } else { 500 }));
                self.clock();
            }
        }
    }

    /// Forget who is gone.
    pub fn homes_sweep(&mut self) {
        let all: HashSet<i32> = self.homes.of.keys().copied().collect();
        for id in all {
            if server::get_entity(id).is_none() {
                self.homes.of.remove(&id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat land of grass, or a slope that rises to the north.
    fn land(slope: bool, r: i32, down: i32, up: i32) -> Patch {
        let palette: Vec<String> = ["minecraft:air", "minecraft:grass_block[snowy=false]", "minecraft:dirt", "minecraft:water[level=0]", "minecraft:oak_log[axis=y]", "minecraft:oak_leaves[distance=1]"].iter().map(|s| s.to_string()).collect();
        let (w, h) = (2 * r + 1, down + up);
        let mut blocks = Vec::new();
        for y in 0..h {
            for z in 0..w {
                for _ in 0..w {
                    let g = down + if slope { ((5 + r - z) / 2).clamp(0, 6) } else { 0 };
                    blocks.push(if y >= g { 0 } else if y == g - 1 { 1 } else { 2 });
                }
            }
        }
        let kinds = palette.iter().map(|b| stuff(b, b.contains(":air") || b.contains("water"))).collect();
        Patch { at: BlockPos::new(-r, 64 - down, -r), area: BlockArea { width: w as u32, height: h as u32, depth: w as u32, palette, blocks, data: Vec::new() }, kinds }
    }

    fn put(p: &mut Patch, at: BlockPos, n: u16) {
        let i = p.index(at).unwrap();
        p.area.blocks[i] = n;
    }

    fn after(p: &Patch, plan: &Plan, at: (i32, i32, i32)) -> String {
        plan.blocks.get(&at).cloned().unwrap_or_else(|| p.block(BlockPos::new(at.0, at.1, at.2)).to_string())
    }

    /// From above, from the front and cut in half, to look at with `--nocapture`.
    fn show(p: &Patch, plan: &Plan) {
        for y in (62..78).rev() {
            let line: String = (-10..=10).map(|z| { let b = after(p, plan, (0, y, z)); match b.as_str() { "" => '?', b if is_air(b) => ' ', b if b.contains("grass_block") => '"', b if b.contains("dirt") => ':', b if b.contains("nest") => 'U', b if b.contains("log") => '|', b if b.contains("leaves") => '%', b if b.contains("water") => '~', _ => '#' } }).collect();
            println!("{y} {line}");
        }
    }

    #[test]
    fn a_cave_has_a_way_in_and_a_roof() {
        for (slope, kind) in [(false, Kind::Cave), (true, Kind::Cave), (false, Kind::Den), (true, Kind::Den)] {
            for seed in 0..30 {
                let (r, down, up) = reach(kind);
                let patch = land(slope, r, down, up);
                let plan = cave(&patch, kind, BlockPos::new(0, 64, 0), Turn(0, 1), land::WOOD, seed).unwrap();
                if seed == 0 {
                    show(&patch, &plan);
                }
                let (hx, _, hz) = plan.heart;
                let (dx, _, dz) = plan.door;
                if slope {
                    assert!(dz > hz, "it looks down the slope");
                }
                // One can walk from the door to the heart, two high.
                let n = (dx - hx).abs().max((dz - hz).abs());
                for k in 0..=n {
                    for y in [64, 65] {
                        let at = (hx + (dx - hx).signum() * k, y, hz + (dz - hz).signum() * k);
                        let b = after(&patch, &plan, at);
                        assert!(is_air(&b) || b.contains("moss_carpet"), "{at:?} {b}");
                    }
                }
                // And no hole leads up from where they lie.
                for (x, z) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    assert!((66..78).any(|y| !is_air(&after(&patch, &plan, (x, y, z))) && !after(&patch, &plan, (x, y, z)).contains("roots")), "{slope} {kind:?} {seed}");
                }
                assert!(!is_air(&after(&patch, &plan, (hx, 63, hz))));
            }
        }
    }

    #[test]
    fn nothing_is_made_where_somebody_built() {
        let (r, down, up) = reach(Kind::Cave);
        let mut patch = land(false, r, down, up);
        patch.area.palette.push("minecraft:oak_planks".into());
        patch.kinds.push(stuff("minecraft:oak_planks", false));
        let n = patch.area.palette.len() as u16 - 1;
        for (x, z) in [(3, 2), (-4, 0), (0, -5)] {
            put(&mut patch, BlockPos::new(x, 64, z), n);
        }
        assert!(cave(&patch, Kind::Cave, BlockPos::new(0, 64, 0), Turn(0, 1), land::WOOD, 1).is_none());
        assert!(burrow(&patch, BlockPos::new(0, 64, 0), Turn(0, 1), land::WOOD, 1).is_none());
        assert_eq!(stuff("minecraft:torch", true), Stuff::Other);
        assert_eq!(stuff("minecraft:white_carpet", true), Stuff::Other);
        assert_eq!(stuff("minecraft:short_grass", true), Stuff::Plant);
    }

    #[test]
    fn a_burrow_has_holes() {
        let (r, down, up) = reach(Kind::Burrow);
        let patch = land(false, r, down, up);
        let plan = burrow(&patch, BlockPos::new(0, 64, 0), Turn(0, 1), land::PLAIN, 5).unwrap();
        show(&patch, &plan);
        let (x, y, z) = plan.heart;
        assert!(is_air(&after(&patch, &plan, (x, y, z))));
        assert!(!is_air(&after(&patch, &plan, (x, y + 1, z))), "it is dark in there");
    }

    #[test]
    fn a_nest_is_on_a_branch() {
        let (r, down, up) = reach(Kind::Nest);
        let mut patch = land(false, r, down, up);
        for y in 64..70 {
            put(&mut patch, BlockPos::new(1, y, 1), 4);
        }
        for (y, w) in [(67, 2i32), (68, 2), (69, 1), (70, 1)] {
            for x in -w..=w {
                for z in -w..=w {
                    if (x, z) != (0, 0) || y == 70 {
                        put(&mut patch, BlockPos::new(1 + x, y, 1 + z), 5);
                    }
                }
            }
        }
        let plan = nest(&patch, 64, Dimension::Overworld).unwrap();
        show(&patch, &plan);
        let (x, y, z) = plan.heart;
        assert!(after(&patch, &plan, (x, y - 1, z)).contains("log"));
        assert!(y > 66);
        assert!(nest(&land(false, r, down, up), 64, Dimension::Overworld).is_none());
    }

    #[test]
    fn the_shore_has_reeds_and_lodges() {
        let (r, down, up) = reach(Kind::Lodge);
        let mut patch = land(false, r, down, up);
        for x in -r..=r {
            for z in -r..=-1 {
                for y in 61..64 {
                    put(&mut patch, BlockPos::new(x, y, z), 3);
                }
            }
        }
        let plan = reeds(&patch, BlockPos::new(0, 64, 0), land::RIVER, 4).unwrap();
        assert!(plan.blocks.values().any(|b| b.contains("sugar_cane")) && plan.blocks.values().filter(|b| b.contains("nest")).count() == 1);
        let plan = lodge(&patch, BlockPos::new(0, 64, 0), 4).unwrap();
        show(&patch, &plan);
        assert!(plan.door.2 > 0, "the way in is on land");
    }

    #[test]
    fn eggs_become_chicks() {
        let h = Home { kind: Kind::Nest, who: "robin".into(), heart: BlockPos::new(3, 70, 9), door: BlockPos::new(4, 70, 9), empty: 0 };
        let week: HashSet<&str> = (0..7).map(|d| young(&h, d, false)).collect();
        assert_eq!(week.len(), 3);
        assert_eq!(young(&h, 3, true), "none");
    }
}
