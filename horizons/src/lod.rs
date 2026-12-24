//! Turns chunks into what Distant Horizons keeps for a section: for each column of 64 by 64 the runs
//! of like blocks from the top of the world down, packed small.

use crate::wire::{BLOCKS, Section};
use flint_plugin::prelude::*;
use std::collections::HashMap;
use std::io::Write;

/// Blocks along a side of a section, and chunks.
pub const WIDE: usize = 64;
pub const CHUNKS: usize = WIDE / 16;

/// Where the mod keeps the sum over a section's land in what `section` makes: the same for the same land.
pub fn sum(section: &[u8]) -> u32 {
    section.get(8..12).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()))
}

/// A run of like blocks in a column.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    /// The place of its biome and block in the section's list.
    what: u32,
    /// From the bottom of the world.
    bottom: i32,
    height: i32,
    /// On top of the run, as `ChunkBlocks` has it.
    light: u8,
}

/// The light under the open sky, as `ChunkBlocks` writes it.
const DAY: u8 = 0xf0;

/// The biomes and blocks of a section.
#[derive(Default)]
struct Names {
    list: Vec<String>,
    places: HashMap<(String, String), u32>,
}

impl Names {
    fn place(&mut self, biome: &str, block: &str) -> u32 {
        if let Some(&n) = self.places.get(&(biome.to_string(), block.to_string())) {
            return n;
        }
        let n = self.list.len() as u32;
        self.list.push(format!("{biome}_DH-BSW_{block}"));
        self.places.insert((biome.into(), block.into()), n);
        n
    }
}

/// Plain blocks and how a map shows them, to stand for plugins' own.
const COLORS: &[(&str, i32)] = &[
    ("stone", 0x707070),
    ("dirt", 0x976d4d),
    ("sandstone", 0xf7e9a3),
    ("quartz_block", 0xfffcf5),
    ("netherrack", 0x700200),
    ("white_wool", 0xffffff),
    ("orange_wool", 0xd87f33),
    ("magenta_wool", 0xb24cd8),
    ("light_blue_wool", 0x6699d8),
    ("yellow_wool", 0xe5e533),
    ("lime_wool", 0x7fcc19),
    ("pink_wool", 0xf27fa5),
    ("gray_wool", 0x4c4c4c),
    ("light_gray_wool", 0x999999),
    ("cyan_wool", 0x4c7f99),
    ("purple_wool", 0x7f3fb2),
    ("blue_wool", 0x334cb2),
    ("brown_wool", 0x664c33),
    ("green_wool", 0x667f33),
    ("red_wool", 0x993333),
    ("black_wool", 0x191919),
];

/// How the mod names a block state: `minecraft:oak_log_STATE_{axis:y}`, the properties by name.
///
/// `color`: how a map shows the block.
fn block_name(state: &str, color: i32) -> String {
    let (id, rest) = state.split_once('[').unwrap_or((state, ""));
    if matches!(id, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air") {
        return "AIR".into();
    }
    // A plugin's own block is one the player's game has never heard of: one of about its colour.
    if !id.starts_with("minecraft:") {
        let rgb = |c: i32| [c >> 16 & 255, c >> 8 & 255, c & 255];
        let far = |c: i32| rgb(c).iter().zip(rgb(color)).map(|(a, b)| (a - b).pow(2)).sum::<i32>();
        let like = COLORS.iter().min_by_key(|(_, c)| far(*c)).unwrap().0;
        return format!("minecraft:{like}_STATE_");
    }
    let mut parts: Vec<(&str, &str)> = rest.trim_end_matches(']').split(',').filter_map(|p| p.split_once('=')).collect();
    parts.sort();
    // Players' games are shown other plugins' blocks as states of these that look the same as others
    // (Flint's `data::java_blocks`), with a picture of their own. So the real ones go by the plainest
    // state that looks like them, or a forest in autumn would be drawn as somebody's machines.
    let id = id.replace("minecraft:waxed_", "minecraft:");
    let is = |ends: &[&str]| ends.iter().any(|e| id.ends_with(e));
    for (k, v) in &mut parts {
        *v = match *k {
            "distance" if is(&["_leaves"]) => "7",
            "persistent" if is(&["_leaves"]) => "false",
            "instrument" => "harp",
            "powered" if is(&["note_block", "_door", "_trapdoor", "_fence_gate", "tripwire", "lightning_rod"]) => "false",
            "disarmed" => "false",
            "side_chain" => "unconnected",
            "stage" if is(&["_sapling"]) => "0",
            "age" if is(&["sugar_cane", "kelp", "_vines"]) => "0",
            "power" if is(&["sculk_sensor"]) => "0",
            _ => v,
        };
    }
    parts.iter().fold(format!("{id}_STATE_"), |name, (k, v)| name + "{" + k + ":" + v + "}")
}

/// Whether nothing shows through a block and it fills its place, as far as its name tells: the stuff the
/// ground is made of. What is hidden under leaves, water or a roof is not filled up with those.
fn is_ground(state: &str) -> bool {
    let id = state.split('[').next().unwrap_or(state);
    let id = id.strip_prefix("minecraft:").unwrap_or(id);
    const WHOLE: &[&str] = &[
        "stone", "deepslate", "dirt", "sand", "gravel", "terracotta", "granite", "diorite", "andesite", "tuff", "calcite", "clay", "mud",
        "grass_block", "podzol", "mycelium", "snow_block", "bedrock", "basalt", "blackstone", "ore", "packed_ice", "blue_ice", "concrete",
        "moss_block", "bricks", "tiles", "planks", "netherrack", "obsidian", "soul_soil", "nylium", "wart_block", "magma_block",
    ];
    const NOT: &[&str] = &["stairs", "slab", "wall", "pointed", "button", "pressure", "redstone_", "door", "fence", "lichen", "suspicious"];
    WHOLE.iter().any(|w| id.ends_with(w)) && !NOT.iter().any(|n| id.contains(n))
}

/// Which layers of a section's columns have to be looked at: a bit for each. Most of the land is more
/// of the same, or hidden.
struct Visits {
    /// How many numbers a column has.
    words: usize,
    /// Column by column, `x * WIDE + z`.
    bits: Vec<u64>,
}

impl Visits {
    /// The next layer below `y` to look at in the column `i`.
    fn below(&self, i: usize, y: usize) -> Option<usize> {
        let column = &self.bits[i * self.words..][..self.words];
        let first = column.get(y / 64).map_or(0, |b| b & ((1 << (y % 64)) - 1));
        if first != 0 {
            return Some(y / 64 * 64 + first.ilog2() as usize);
        }
        let word = column[..(y / 64).min(self.words)].iter().rposition(|b| *b != 0)?;
        Some(word * 64 + column[word].ilog2() as usize)
    }
}

/// Sets the bits from `from` up to, not including, `to`.
fn fill(bits: &mut [u64], from: usize, to: usize) {
    for (n, b) in bits.iter_mut().enumerate() {
        let (low, high) = (from.clamp(n * 64, n * 64 + 64) - n * 64, to.clamp(n * 64, n * 64 + 64) - n * 64);
        if low < high {
            *b |= u64::MAX >> (64 - (high - low)) << low;
        }
    }
}

/// The columns beside a section's column `i`, but for those in other sections.
fn beside(i: usize) -> [Option<usize>; 4] {
    let (x, z) = (i / WIDE, i % WIDE);
    [(x > 0).then(|| i - WIDE), (x + 1 < WIDE).then_some(i + WIDE), (z > 0).then(|| i - 1), (z + 1 < WIDE).then_some(i + 1)]
}

/// The chunks of a section, and where they are in it. (Of a wider one: chunks as many times as wide.)
pub struct Land<'a> {
    /// Row by row: `x + z * CHUNKS`.
    pub chunks: Vec<&'a ChunkBlocks>,
    /// The world's lowest y, and how many blocks there are from there up.
    pub lowest: i32,
    pub tall: i32,
    /// Whether what daylight does not reach is hidden, as in the overworld. In the Nether it reaches
    /// nothing, and islands in the End are seen from below too: there only what has ground on every
    /// side is hidden.
    pub daylight: bool,
}

impl Land<'_> {
    /// The lowest layer of each column's chunk that daylight still reaches (`x * WIDE + z`).
    fn floors(&self) -> Vec<usize> {
        let mut floors = vec![0; WIDE * WIDE];
        if !self.daylight {
            return floors;
        }
        for (which, c) in self.chunks.iter().enumerate() {
            let layers = c.blocks.len() / 256;
            let mut found = [layers; 256];
            let mut left = 256;
            // (From below: an overhang has light under it.) Most layers down there are all dark.
            for (y, light) in c.light.chunks_exact(256).take(layers).enumerate() {
                if left == 0 {
                    break;
                }
                if light.as_chunks::<8>().0.iter().all(|l| u64::from_ne_bytes(*l) & 0xf0f0_f0f0_f0f0_f0f0 == 0) {
                    continue;
                }
                for (found, light) in found.iter_mut().zip(light) {
                    if *found == layers && light >> 4 > 0 {
                        *found = y;
                        left -= 1;
                    }
                }
            }
            let (x0, z0) = (which % CHUNKS * 16, which / CHUNKS * 16);
            for (at, found) in found.into_iter().enumerate() {
                floors[(x0 + at % 16) * WIDE + z0 + at / 16] = found;
            }
        }
        floors
    }

    /// The layers to look at: those whose block is not the one above, but for what is hidden.
    /// `floors`: for each column, below which layer nothing is seen once there is ground.
    fn visits(&self, floors: &[usize], grounds: &[Vec<bool>]) -> Visits {
        let words = self.chunks.iter().map(|c| c.blocks.len() / 256).max().unwrap_or(0).div_ceil(64);
        let mut bits = vec![0; WIDE * WIDE * words];
        let four = |b: &[u16; 4]| b[0] as u64 | (b[1] as u64) << 16 | (b[2] as u64) << 32 | (b[3] as u64) << 48;
        for (which, c) in self.chunks.iter().enumerate() {
            let (x0, z0) = (which % CHUNKS * 16, which / CHUNKS * 16);
            let place = |at: usize| (x0 + at % 16) * WIDE + z0 + at / 16;
            // Few columns are looked at below all the floors, so it is not worth comparing there.
            let from = (0..256).map(|at| floors[place(at)]).min().unwrap_or(0).min(c.blocks.len() / 256);
            for at in 0..256 {
                fill(&mut bits[place(at) * words..][..words], 0, from);
            }
            let layers = || c.blocks.chunks_exact(256).skip(from);
            for (n, (here, above)) in layers().zip(layers().skip(1)).enumerate() {
                let y = from + n;
                for (n, (a, b)) in here.as_chunks::<4>().0.iter().zip(above.as_chunks::<4>().0).enumerate() {
                    if four(a) != four(b) {
                        for k in 0..4 {
                            bits[place(n * 4 + k) * words + y / 64] |= ((a[k] != b[k]) as u64) << (y % 64);
                        }
                    }
                }
            }
        }
        let mut visits = Visits { words, bits };
        if !self.daylight {
            self.hide(&mut visits, grounds);
        }
        visits
    }

    /// Takes out what has ground on every side, where that says what is hidden. (What is in the
    /// section beside this one is not known here, and is taken for ground.)
    fn hide(&self, visits: &mut Visits, grounds: &[Vec<bool>]) {
        let words = visits.words;
        let mut solid = vec![0; visits.bits.len()];
        for i in 0..WIDE * WIDE {
            let (x, z) = (i / WIDE, i % WIDE);
            let which = x / 16 + z / 16 * CHUNKS;
            let c = self.chunks[which];
            let mut end = c.blocks.len() / 256;
            while end > 0 {
                let next = visits.below(i, end - 1).map_or(0, |y| y + 1);
                if grounds[which][c.blocks[x % 16 + z % 16 * 16 + (end - 1) * 256] as usize] {
                    fill(&mut solid[i * words..][..words], next, end);
                }
                end = next;
            }
        }
        for i in 0..WIDE * WIDE {
            let beside = beside(i);
            let mut above = 0;
            for w in (0..words).rev() {
                let here = solid[i * words + w];
                let under = here << 1 | if w == 0 { 1 } else { solid[i * words + w - 1] >> 63 };
                let over = here >> 1 | solid.get(i * words + w + 1).filter(|_| w + 1 < words).map_or(0, |s| s << 63);
                let hidden = beside.iter().flatten().fold(here & under & over, |h, n| h & solid[n * words + w]);
                // What comes right below something hidden has to be looked at, whatever it is.
                let b = &mut visits.bits[i * words + w];
                *b = (*b | hidden >> 1 | above << 63) & !hidden;
                above = hidden & 1;
            }
        }
    }

    /// Which entries of each chunk's palette are ground.
    fn grounds(&self) -> Vec<Vec<bool>> {
        self.chunks.iter().map(|c| c.palette.iter().map(|s| is_ground(s)).collect()).collect()
    }

    /// One column from the sky down. Below `floor` (a layer of the chunk) nothing can be seen, so it
    /// is all one run.
    fn column(&self, x: usize, z: usize, floor: usize, grounds: &[Vec<bool>], visits: &Visits, names: &mut [Vec<Option<(u32, bool, bool)>>], list: &mut Names, out: &mut Vec<Run>) {
        let which = x / 16 + z / 16 * CHUNKS;
        let c = self.chunks[which];
        let at = x % 16 + z % 16 * 16;
        let biome = c.surface_biomes[at] as usize;
        let shift = c.min_y - self.lowest;
        let mut name = |state: usize| {
            let known = &mut names[which][biome * c.palette.len() + state];
            *known.get_or_insert_with(|| {
                let block = block_name(&c.palette[state], c.map_colors[state] as i32);
                (list.place(&c.biomes[biome], &block), block == "AIR", grounds[which][state])
            })
        };
        let start = out.len();
        let mut top = self.tall;
        let mut last: Option<u32> = None;
        // The block looked at last, as the chunk has it.
        let mut before = None;
        let mut on_ground = false;
        let mut covered = false;
        let layers = c.blocks.len() / 256;
        // (Under the Nether's roof there is no day.)
        let sky = if self.daylight || c.light.last().is_some_and(|l| l >> 4 > 0) { DAY } else { 0 };
        let inside = |y: i32| y.clamp(0, layers as i32) as usize;
        let lowest = inside(-shift);
        let mut next = inside(self.tall - shift).checked_sub(1);
        while let Some(y) = next.filter(|y| *y >= lowest) {
            next = visits.below(x * WIDE + z, y);
            let i = at + y * 256;
            let bottom = y as i32 + shift;
            // What is hidden goes on as the ground that lies on it.
            if y < floor && on_ground {
                break;
            }
            let block = c.blocks[i];
            if before == Some(block) {
                continue;
            }
            let (what, air, ground) = name(block as usize);
            before = Some(block);
            let what = if air { u32::MAX } else { what };
            on_ground = ground;
            if last == Some(what) {
                continue;
            }
            if last.is_none() && what != u32::MAX {
                // The sky.
                if top > bottom + 1 {
                    out.push(Run { what: u32::MAX, bottom: bottom + 1, height: top - bottom - 1, light: sky });
                }
                top = bottom + 1;
            } else if last.is_some() {
                let r = out.last_mut().unwrap();
                r.bottom = bottom + 1;
                r.height = top - bottom - 1;
                top = bottom + 1;
            }
            let light = if air { c.light[i] } else { c.light.get(i + 256).copied().unwrap_or(sky) };
            let light = if last.is_none() && air { sky } else { light };
            // The mod leaves out what is quite dark, as caves are. The floor of a deep sea is not one.
            let light = if self.daylight && ground && !std::mem::replace(&mut covered, true) { light.max(0x10) } else { light };
            out.push(Run { what, bottom: 0, height: top, light });
            last = Some(what);
        }
        if out.len() == start {
            out.push(Run { what: u32::MAX, bottom: 0, height: self.tall, light: sky });
        }
        // Air has this column's biome too.
        if out[start..].iter().any(|r| r.what == u32::MAX) {
            // (Its place comes after those of the blocks: asking the list costs as much as the whole column.)
            let known = &mut names[which][c.biomes.len() * c.palette.len() + biome];
            let air = known.get_or_insert_with(|| (list.place(&c.biomes[biome], "AIR"), true, false)).0;
            out[start..].iter_mut().filter(|r| r.what == u32::MAX).for_each(|r| r.what = air);
        }
    }
}

fn varint(out: &mut Vec<u8>, mut n: u32) {
    while n > 0x7f {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// Some of the section's columns as the mod stores them: how long each is, then of all their runs
/// first what they are, then the heights, then the bottoms that don't follow from the run above, and
/// the light.
fn pack<'a>(columns: impl Iterator<Item = &'a [Run]>) -> Vec<u8> {
    let mut lengths = Vec::new();
    let [mut what, mut heights, mut bottoms, mut lights] = [const { Vec::new() }; 4];
    let mut before = 0;
    for column in columns {
        varint(&mut lengths, column.len() as u32);
        for r in column {
            let jump = r.bottom - (before - r.height);
            varint(&mut what, r.what << 2 | ((r.light != 0) as u32) << 1 | (jump != 0) as u32);
            varint(&mut heights, r.height as u32);
            if jump != 0 {
                varint(&mut bottoms, (jump << 1 ^ jump >> 31) as u32);
            }
            if r.light != 0 {
                // (The mod has the sky's light in the low bits.)
                lights.push(r.light.rotate_left(4));
            }
            before = r.bottom;
        }
    }
    for part in [what, heights, bottoms, lights] {
        lengths.extend(part);
    }
    lengths
}

fn squeeze(data: &[u8]) -> Vec<u8> {
    let mut out = lz4_flex::frame::FrameEncoder::new(Vec::new());
    out.write_all(data).and_then(|_| out.finish().map_err(Into::into)).expect("writing to memory")
}

/// A section as the mod wants it. `now` in milliseconds.
pub fn section(at: Section, land: &Land, now: i64) -> Vec<u8> {
    let mut list = Names::default();
    let mut names: Vec<_> = land.chunks.iter().map(|c| vec![None; (c.palette.len() + 1) * c.biomes.len().max(1)]).collect();
    let lit = land.floors();
    let mut floors = lit.clone();
    for (i, floor) in floors.iter_mut().enumerate() {
        // Its sides are seen where a neighbour is lower.
        let near = beside(i);
        *floor = near.iter().flatten().map(|&n| lit[n]).fold(*floor, usize::min);
        if near.contains(&None) {
            // What is beyond the section's edge is not known here.
            *floor = floor.saturating_sub(8 << (at.level - BLOCKS));
        }
        *floor = floor.saturating_sub(1);
    }
    let grounds = land.grounds();
    let visits = land.visits(&floors, &grounds);
    let mut runs = Vec::new();
    let mut ends = vec![0];
    for (i, floor) in floors.into_iter().enumerate() {
        land.column(i / WIDE, i % WIDE, floor, &grounds, &visits, &mut names, &mut list, &mut runs);
        ends.push(runs.len());
    }
    let column = |x: usize, z: usize| &runs[ends[x * WIDE + z]..ends[x * WIDE + z + 1]];
    let last = WIDE - 1;
    let mut parts = vec![
        pack((1..last).flat_map(|x| (1..last).map(move |z| (x, z))).map(|(x, z)| column(x, z))),
        pack((0..WIDE).map(|x| column(x, 0))),
        pack((0..WIDE).map(|x| column(x, last))),
        pack((0..WIDE).map(|z| column(last, z))),
        pack((0..WIDE).map(|z| column(0, z))),
        // How far each column is made (up to its light), and how it was simplified (what one can't
        // see is left out).
        vec![9; WIDE * WIDE],
        vec![1; WIDE * WIDE],
    ];
    let mut names = (list.list.len() as i32).to_be_bytes().to_vec();
    for n in &list.list {
        names.extend((n.len() as u16).to_be_bytes());
        names.extend(n.as_bytes());
    }
    parts.push(names);

    let mut out = at.pack().to_be_bytes().to_vec();
    let sum = parts.iter().flatten().fold(0x811c_9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193));
    out.extend(sum.to_be_bytes());
    for p in &parts {
        let p = squeeze(p);
        out.extend((p.len() as i32).to_be_bytes());
        out.extend(p);
    }
    // The third version of this format, packed with LZ4; it goes into the wider sections above it, not
    // into smaller ones, and is no remake.
    out.extend([3, 1, 1, 0, 0]);
    out.extend(now.to_be_bytes());
    out.extend(now.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chunk of stone up to `height` layers with grass on top, and air to the next sixteen.
    fn chunk(height: usize) -> ChunkBlocks {
        let layers = height.div_ceil(16) * 16;
        let at = |y: usize| if y + 1 < height { 1 } else if y < height { 2 } else { 0 };
        ChunkBlocks {
            min_y: -64,
            palette: vec!["minecraft:air".into(), "minecraft:stone".into(), "minecraft:grass_block[snowy=false]".into()],
            map_colors: vec![0, 1, 2],
            blocks: (0..layers * 256).map(|i| at(i / 256)).collect(),
            light: (0..layers * 256).map(|i| if i / 256 >= height { DAY } else { 0 }).collect(),
            surface: vec![height as i32 - 65; 256],
            biomes: vec!["minecraft:plains".into()],
            surface_biomes: vec![0; 256],
        }
    }

    fn column(c: &ChunkBlocks, floor: usize) -> (Vec<Run>, Names) {
        column_of(Land { chunks: vec![c; 16], lowest: -64, tall: 384, daylight: true }, floor)
    }

    fn column_of(land: Land, floor: usize) -> (Vec<Run>, Names) {
        let c = land.chunks[0];
        let mut list = Names::default();
        let mut names = vec![vec![None; c.palette.len() + 1]; 16];
        let mut runs = Vec::new();
        let grounds = land.grounds();
        let visits = land.visits(&[floor; WIDE * WIDE], &grounds);
        land.column(3, 5, floor, &grounds, &visits, &mut names, &mut list, &mut runs);
        (runs, list)
    }

    #[test]
    fn a_column_reaches_from_the_sky_to_the_bottom() {
        for (height, floor) in [(100, 0), (96, 0), (100, 98), (100, 100), (1, 0)] {
            let (runs, list) = column(&chunk(height), floor);
            assert_eq!(list.list[runs[0].what as usize], "minecraft:plains_DH-BSW_AIR");
            assert_eq!((runs[0].bottom, runs[0].height), (height as i32, 384 - height as i32), "{runs:?}");
            assert_eq!(list.list[runs[1].what as usize], "minecraft:plains_DH-BSW_minecraft:grass_block_STATE_{snowy:false}");
            assert_eq!(runs[1].light, DAY);
            assert_eq!(runs.last().unwrap().bottom, 0);
            assert!(runs.windows(2).all(|w| w[0].bottom == w[1].bottom + w[1].height), "{runs:?}");
        }
        let mut empty = chunk(1);
        (empty.blocks, empty.light) = (vec![], vec![]);
        assert_eq!(column(&empty, 0).0.len(), 1);
    }

    #[test]
    fn what_is_hidden_is_one_run() {
        let mut c = chunk(100);
        for y in (0..90).step_by(2) {
            for i in 0..256 {
                c.blocks[y * 256 + i] = 0;
            }
        }
        assert!(column(&c, 0).0.len() > 80);
        assert_eq!(column(&c, 98).0.len(), 3);
    }

    #[test]
    fn water_and_leaves_do_not_reach_the_bottom() {
        for (on_top, runs) in [("minecraft:water[level=0]", 3), ("minecraft:oak_leaves[distance=1]", 3), ("minecraft:grass_block[snowy=false]", 2)] {
            let mut c = chunk(100);
            c.palette[2] = on_top.into();
            let (found, _) = column(&c, 100);
            assert_eq!(found.len(), runs, "{on_top}");
            assert_eq!(found.last().unwrap().bottom, 0);
        }
        for (state, ground) in [("minecraft:stone", true), ("minecraft:deepslate_iron_ore", true), ("minecraft:stone_brick_stairs[half=top]", false), ("minecraft:snow[layers=1]", false)] {
            assert_eq!(is_ground(state), ground, "{state}");
        }
    }

    #[test]
    fn names_are_the_mods() {
        assert_eq!(block_name("minecraft:oak_stairs[half=top,facing=east]", 0), "minecraft:oak_stairs_STATE_{facing:east}{half:top}");
        assert_eq!(block_name("minecraft:stone", 0), "minecraft:stone_STATE_");
        assert_eq!(block_name("minecraft:cave_air", 0), "AIR");
    }

    /// The states that other plugins' blocks borrow in players' games are not sent.
    #[test]
    fn real_blocks_keep_off_borrowed_states() {
        let leaves = "minecraft:orange_poplar_leaves_STATE_{distance:7}{persistent:false}{waterlogged:false}";
        assert_eq!(block_name("minecraft:orange_poplar_leaves[distance=2,persistent=true,waterlogged=false]", 0), leaves);
        assert_eq!(block_name("minecraft:waxed_cut_copper_slab[type=top,waterlogged=false]", 0), "minecraft:cut_copper_slab_STATE_{type:top}{waterlogged:false}");
        assert_eq!(block_name("minecraft:sugar_cane[age=9]", 0), "minecraft:sugar_cane_STATE_{age:0}");
        assert_eq!(block_name("minecraft:wheat[age=7]", 0), "minecraft:wheat_STATE_{age:7}");
    }

    #[test]
    fn a_section_can_be_read_back() {
        let c = chunk(70);
        let land = Land { chunks: vec![&c; 16], lowest: -64, tall: 384, daylight: true };
        let s = Section { level: 6, x: 2, z: -3 };
        let out = section(s, &land, 1234);
        assert_eq!(out[..8], s.pack().to_be_bytes());
        let mut at = 12;
        let mut parts = Vec::new();
        for _ in 0..8 {
            let n = i32::from_be_bytes(out[at..at + 4].try_into().unwrap()) as usize;
            let mut p = Vec::new();
            std::io::Read::read_to_end(&mut lz4_flex::frame::FrameDecoder::new(&out[at + 4..at + 4 + n]), &mut p).unwrap();
            parts.push(p);
            at += 4 + n;
        }
        assert_eq!(out[at..at + 5], [3, 1, 1, 0, 0]);
        assert_eq!(out.len(), at + 21);
        // (The sky, and the grass with all that is hidden under it.)
        assert!(parts[0].iter().take(62 * 62).all(|n| *n == 2));
        // At the edge it goes deeper.
        assert!(parts[1].iter().take(64).all(|n| *n == 3));
        assert_eq!((parts[5].len(), parts[6].len()), (4096, 4096));
    }

    #[test]
    fn the_floor_of_a_deep_sea_is_not_dark() {
        let mut c = chunk(100);
        c.palette[2] = "minecraft:water[level=0]".into();
        for y in 60..99 {
            (0..256).for_each(|i| c.blocks[y * 256 + i] = 2);
        }
        let (runs, _) = column(&c, 98);
        assert_eq!(runs[2], Run { what: 2, bottom: 0, height: 60, light: 0x10 });
    }

    /// What is passed over is the same as the block above it or hidden, and nothing else is.
    #[test]
    fn only_what_shows_and_changes_is_looked_at() {
        let mut n = 7u32;
        let mut random = |below: u32| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 16) % below
        };
        // Chunks of different heights, mostly of ground, where every other block is the one above it.
        let chunks: Vec<ChunkBlocks> = (0..16)
            .map(|i| {
                let mut c = chunk(64 + i % 3 * 16);
                c.palette = ["minecraft:stone", "minecraft:dirt", "minecraft:tuff", "minecraft:air"].map(String::from).to_vec();
                for at in (0..c.blocks.len()).rev() {
                    let above = c.blocks.get(at + 256).copied().filter(|_| random(2) == 0);
                    c.blocks[at] = above.unwrap_or(if random(12) == 0 { 3 } else { random(3) as u16 });
                }
                c
            })
            .collect();
        let block = |x: usize, y: usize, z: usize| chunks[x / 16 + z / 16 * CHUNKS].blocks.get(x % 16 + z % 16 * 16 + y * 256).copied();
        let ground = |x: usize, y: usize, z: usize| x >= WIDE || z >= WIDE || block(x, y, z).is_some_and(|b| b != 3);
        for daylight in [true, false] {
            let land = Land { chunks: chunks.iter().collect(), lowest: -64, tall: 384, daylight };
            let visits = land.visits(&[0; WIDE * WIDE], &land.grounds());
            let mut hidden_ones = 0;
            for i in 0..WIDE * WIDE {
                let (x, z) = (i / WIDE, i % WIDE);
                let hidden = |y: usize| {
                    let sides = [(x.wrapping_sub(1), z), (x + 1, z), (x, z.wrapping_sub(1)), (x, z + 1)];
                    !daylight && ground(x, y, z) && ground(x, y + 1, z) && (y == 0 || ground(x, y - 1, z)) && sides.iter().all(|&(x, z)| ground(x, y, z))
                };
                let top = chunks[x / 16 + z / 16 * CHUNKS].blocks.len() / 256 - 1;
                let seen: Vec<usize> = std::iter::successors(visits.below(i, top), |y| visits.below(i, *y)).collect();
                let right: Vec<usize> = (0..top).rev().filter(|&y| !hidden(y) && (block(x, y, z) != block(x, y + 1, z) || hidden(y + 1))).collect();
                assert_eq!(seen, right, "column {x} {z}, daylight {daylight}");
                hidden_ones += (0..top).filter(|y| hidden(*y)).count();
            }
            assert_eq!(hidden_ones > 1000, !daylight);
        }
    }

    #[test]
    fn caves_show_where_there_is_no_day() {
        let mut c = chunk(100);
        for i in 40 * 256..50 * 256 {
            c.blocks[i] = 0;
            c.light[i] = 3;
        }
        let land = |daylight| Land { chunks: vec![&c; 16], lowest: -64, tall: 384, daylight };
        assert_eq!(column_of(land(true), 98).0.len(), 3, "in the overworld it is hidden");
        let (runs, names) = column_of(land(false), 0);
        let seen: Vec<_> = runs.iter().map(|r| (names.list[r.what as usize].contains("AIR"), r.bottom, r.height, r.light)).collect();
        // (A rock's light is that of what lies on it.)
        assert_eq!(seen, [(true, 100, 284, DAY), (false, 51, 49, DAY), (false, 50, 1, 0), (true, 40, 10, 3), (false, 0, 40, 3)]);
    }
}
