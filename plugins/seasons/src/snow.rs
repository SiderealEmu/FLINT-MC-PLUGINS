//! Snow and ice in a chunk: where they lie in winter, and what of them melts in spring.
//!
//! What was there before the first winter, and what players put down, stays. A chunk remembers
//! that column by column.

use crate::biomes::{Biome, always_snowy};
use crate::calendar::{Moment, Phase, Season};

/// How far a chunk is with its snow. Its number is what is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    /// Nothing of ours lies here.
    Bare = 0,
    First = 1,
    More = 2,
    Deep = 3,
    Melting = 4,
    Last = 5,
}

impl Stage {
    pub fn from(n: i64) -> Stage {
        [Stage::Bare, Stage::First, Stage::More, Stage::Deep, Stage::Melting, Stage::Last].get(n as usize).copied().unwrap_or(Stage::Bare)
    }

    pub fn of(m: &Moment) -> Stage {
        match (m.season, m.snow()) {
            (_, 0) => Stage::Bare,
            (Season::Winter, 100) => Stage::Deep,
            (Season::Winter, p) if p > 50 => Stage::More,
            (Season::Winter, _) => Stage::First,
            (_, p) if p > 50 => Stage::Melting,
            _ => Stage::Last,
        }
    }

    /// Of a hundred columns, how many have snow.
    fn cover(self) -> u32 {
        [0, 30, 65, 100, 60, 25][self as usize]
    }

    /// Whether snow goes, too: in winter what falls from the sky stays where it falls.
    fn thaws(self) -> bool {
        matches!(self, Stage::Bare | Stage::Melting | Stage::Last)
    }
}

/// Columns whose snow and ice are not ours, a bit each.
pub type Keep = [u8; 32];

pub fn kept(k: &Keep, i: usize) -> bool {
    k[i / 8] >> (i % 8) & 1 == 1
}

pub fn keep(k: &mut Keep, i: usize) {
    k[i / 8] |= 1 << (i % 8);
}

/// What this module needs to know of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Air,
    /// Snow lies on it. `true`: it has another look with snow on it (grass).
    Bears(bool),
    /// So many layers.
    Snow(u8),
    /// A source.
    Water,
    Ice,
    Other,
}

/// What a block's name says already. None: it depends on its shape.
pub fn sort(state: &str) -> Option<Sort> {
    let (id, props) = state.split_once('[').unwrap_or((state, ""));
    let id = id.strip_prefix("minecraft:").unwrap_or(id);
    Some(match id {
        "air" | "cave_air" | "void_air" => Sort::Air,
        "snow" => Sort::Snow(props.split("layers=").nth(1).and_then(|l| l[..1].parse().ok()).unwrap_or(1)),
        "water" if props.is_empty() || props.starts_with("level=0") => Sort::Water,
        "water" | "lava" => Sort::Other,
        "ice" => Sort::Ice,
        "packed_ice" | "blue_ice" | "frosted_ice" | "barrier" | "magma_block" => Sort::Other,
        "grass_block" | "podzol" | "mycelium" => Sort::Bears(true),
        _ => return None,
    })
}

/// A chunk as the server gives it. Places are `x + z * 16 + (y - min_y) * 256`.
pub struct Land<'a> {
    pub min_y: i32,
    pub sorts: &'a [Sort],
    pub blocks: &'a [u16],
    pub light: &'a [u8],
    pub surface: &'a [i32],
    /// The biome of each column, if it has seasons.
    pub biomes: &'a dyn Fn(usize) -> Option<&'static Biome>,
}

impl Land<'_> {
    fn place(&self, i: usize, y: i32) -> Option<usize> {
        usize::try_from(y - self.min_y).ok().map(|h| h * 256 + i).filter(|p| *p < self.blocks.len())
    }

    fn sort(&self, i: usize, y: i32) -> Sort {
        self.place(i, y).map_or(Sort::Air, |p| self.sorts[self.blocks[p] as usize])
    }

    /// The block there, as it looks with snow on it or without.
    fn turned(&self, i: usize, y: i32, snowy: bool) -> Put {
        self.place(i, y).map_or(Put::Air, |p| Put::Turned(self.blocks[p], snowy))
    }

    /// The light of lamps and fire.
    fn lamps(&self, i: usize, y: i32) -> u8 {
        self.place(i, y).map_or(0, |p| self.light[p] & 15)
    }

    /// All snow and ice, by column and height.
    fn cold(&self) -> Vec<(usize, i32, Sort)> {
        let cold: Vec<bool> = self.sorts.iter().map(|s| matches!(s, Sort::Snow(_) | Sort::Ice)).collect();
        if !cold.contains(&true) {
            return Vec::new();
        }
        let at = |(p, b): (usize, &u16)| cold[*b as usize].then(|| (p % 256, self.min_y + (p / 256) as i32, self.sorts[*b as usize]));
        self.blocks.iter().enumerate().filter_map(at).collect()
    }
}

/// A block that is put somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Air,
    Water,
    Ice,
    Snow,
    /// The block with this number in the chunk's palette, as it looks with snow on it or without.
    Turned(u16, bool),
}

impl Put {
    pub fn state(self, palette: &[String]) -> String {
        match self {
            Put::Air => "minecraft:air".into(),
            Put::Water => "minecraft:water".into(),
            Put::Ice => "minecraft:ice".into(),
            Put::Snow => "minecraft:snow[layers=1]".into(),
            Put::Turned(n, true) => palette[n as usize].replace("snowy=false", "snowy=true"),
            Put::Turned(n, false) => palette[n as usize].replace("snowy=true", "snowy=false"),
        }
    }
}

/// A block to put: column, height and what.
pub type Change = (usize, i32, Put);

/// A number from 0 to 99 for every column of the world, the same each year.
fn chance(x: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (z as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    (h ^ h >> 15) % 100
}

/// Which snow and ice are not ours, in a chunk that is looked at for the first time. In `winter`
/// some of it may have fallen just now.
pub fn first_look(land: &Land, winter: bool) -> Keep {
    let mut k = Keep::default();
    for (i, y, s) in land.cold() {
        let fell = winter && y == land.surface[i] && (s == Sort::Snow(1) || s == Sort::Ice && land.sort(i, y - 1) == Sort::Water);
        if !fell {
            keep(&mut k, i);
        }
    }
    k
}

/// What changes in a chunk so that it is at this stage. `x` and `z` are its first column's.
pub fn work(land: &Land, x: i32, z: i32, stage: Stage, k: &Keep, ice: bool) -> Vec<Change> {
    let mut out = Vec::new();
    let has = |i: usize| chance(x + (i % 16) as i32, z + (i / 16) as i32) < stage.cover();
    if stage.thaws() {
        for (i, y, s) in land.cold() {
            let Some(b) = (land.biomes)(i) else { continue };
            if kept(k, i) || always_snowy(b, y) {
                continue;
            }
            match s {
                Sort::Snow(_) if !has(i) => {
                    out.push((i, y, Put::Air));
                    if land.sort(i, y - 1) == Sort::Bears(true) {
                        out.push((i, y - 1, land.turned(i, y - 1, false)));
                    }
                }
                // (Ice with nothing below it is somebody's roof.)
                Sort::Ice if land.sort(i, y - 1) != Sort::Air => out.push((i, y, Put::Water)),
                _ => {}
            }
        }
    }
    for i in 0..256 {
        let y = land.surface[i];
        if y < land.min_y {
            continue;
        }
        let Some(b) = (land.biomes)(i) else { continue };
        if always_snowy(b, y) {
            continue;
        }
        match land.sort(i, y) {
            Sort::Bears(turns) if has(i) && land.lamps(i, y + 1) < 10 => {
                out.push((i, y + 1, Put::Snow));
                if turns {
                    out.push((i, y, land.turned(i, y, true)));
                }
            }
            Sort::Water if ice && stage == Stage::Deep && land.lamps(i, y) < 10 => out.push((i, y, Put::Ice)),
            _ => {}
        }
    }
    out
}

/// The box round some changes in a chunk with this palette: its lowest y, its height, the states and
/// the place of each in them (0: nothing changes there), by `x + z * 16 + y * 256`.
pub fn area(changes: &[Change], palette: &[String]) -> Option<(i32, u32, Vec<String>, Vec<u16>)> {
    let low = changes.iter().map(|c| c.1).min()?;
    let height = (changes.iter().map(|c| c.1).max()? - low + 1) as usize;
    let mut puts: Vec<Put> = Vec::new();
    let mut blocks = vec![0u16; height * 256];
    for (i, y, put) in changes {
        let n = puts.iter().position(|p| p == put).unwrap_or_else(|| {
            puts.push(*put);
            puts.len() - 1
        });
        blocks[(y - low) as usize * 256 + i] = n as u16 + 1;
    }
    let states = std::iter::once(String::new()).chain(puts.iter().map(|p| p.state(palette))).collect();
    Some((low, height as u32, states, blocks))
}

/// Whether chunks are looked at now for what lies there before winter comes.
pub fn looks_ahead(m: &Moment) -> bool {
    m.phase() == Phase::LateAutumn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biomes::named;

    /// Sixteen by sixteen columns, 8 high, of grass with air above; `put` changes some.
    struct Made {
        palette: Vec<String>,
        sorts: Vec<Sort>,
        blocks: Vec<u16>,
        light: Vec<u8>,
        surface: Vec<i32>,
    }

    impl Made {
        fn new() -> Made {
            let palette: Vec<String> = ["air", "grass_block[snowy=false]", "stone", "water[level=0]", "ice", "snow[layers=1]", "snow[layers=3]", "short_grass", "grass_block[snowy=true]"].iter().map(|s| format!("minecraft:{s}")).collect();
            let sorts = palette.iter().map(|p| sort(p).unwrap_or(if p.ends_with("stone") { Sort::Bears(false) } else { Sort::Other })).collect();
            let mut m = Made { palette, sorts, blocks: vec![0; 256 * 8], light: vec![0xf0; 256 * 8], surface: vec![62; 256] };
            m.blocks[..256].fill(2);
            m.blocks[256..512].fill(2);
            m.blocks[512..768].fill(1);
            m
        }

        fn put(&mut self, i: usize, y: i32, b: u16) {
            self.blocks[(y - 60) as usize * 256 + i] = b;
            self.surface[i] = (60..68).rev().find(|y| self.blocks[(y - 60) as usize * 256 + i] != 0).unwrap_or(59);
        }

        fn apply(&mut self, changes: &[Change]) {
            for (i, y, state) in changes {
                let state = if *state == Put::Water { "minecraft:water[level=0]".into() } else { state.state(&self.palette) };
                let b = self.palette.iter().position(|p| *p == state).unwrap();
                self.put(*i, *y, b as u16);
            }
        }

        fn see<R>(&self, f: impl Fn(&Land) -> R) -> R {
            f(&Land { min_y: 60, sorts: &self.sorts, blocks: &self.blocks, light: &self.light, surface: &self.surface, biomes: &|_| named("plains") })
        }

        fn go(&mut self, stage: Stage, k: &Keep) {
            let changes = self.see(|l| work(l, 0, 0, stage, k, true));
            self.apply(&changes);
        }

        fn count(&self, b: u16) -> usize {
            self.blocks.iter().filter(|x| **x == b).count()
        }
    }

    #[test]
    fn a_winter_leaves_no_trace() {
        let mut m = Made::new();
        for i in 0..40 {
            m.put(i, 62, 3);
        }
        m.put(100, 63, 7);
        let before = m.blocks.clone();
        let k = m.see(|l| first_look(l, false));
        assert_eq!(k, Keep::default());
        let mut last = 0;
        for (stage, least, most) in [(Stage::First, 40, 90), (Stage::More, 110, 170), (Stage::Deep, 215, 215)] {
            m.go(stage, &k);
            assert!((least..=most).contains(&m.count(5)), "{stage:?}: {}", m.count(5));
            assert_eq!(m.count(5), m.count(8), "grass under snow looks like it");
            assert!(m.count(5) > last);
            last = m.count(5);
        }
        assert_eq!(m.count(4), 40);
        // The weather piles some up.
        m.put(200, 63, 6);
        m.go(Stage::Melting, &k);
        assert!(m.count(4) == 0 && (100..170).contains(&m.count(5)), "{}", m.count(5));
        m.go(Stage::Last, &k);
        assert!((20..90).contains(&m.count(5)));
        m.go(Stage::Bare, &k);
        assert!(m.blocks == before, "all is as it was");
    }

    #[test]
    fn what_was_there_stays() {
        let mut m = Made::new();
        m.put(5, 63, 5);
        m.put(6, 63, 6);
        m.put(7, 62, 4);
        let autumn = m.see(|l| first_look(l, false));
        assert!(kept(&autumn, 5) && kept(&autumn, 6) && kept(&autumn, 7) && !kept(&autumn, 8));
        let winter = m.see(|l| first_look(l, true));
        assert!(!kept(&winter, 5) && kept(&winter, 6) && kept(&winter, 7), "one layer may have fallen; ice on stone is no pond");
        let before = m.blocks.clone();
        m.go(Stage::Deep, &autumn);
        m.go(Stage::Bare, &autumn);
        assert!(m.blocks == before);
    }

    #[test]
    fn lamps_keep_it_away_and_roofs_do_not_save_it() {
        let mut m = Made::new();
        m.light[3 * 256 + 9] = 0xfc;
        m.go(Stage::Deep, &Keep::default());
        assert_eq!(m.count(5), 255);
        // Somebody builds over snow.
        m.put(20, 66, 2);
        m.go(Stage::Bare, &Keep::default());
        assert_eq!(m.count(5), 0);
    }

    #[test]
    fn no_season_no_snow() {
        let m = Made::new();
        let l = Land { min_y: 60, sorts: &m.sorts, blocks: &m.blocks, light: &m.light, surface: &m.surface, biomes: &|i| if i < 128 { named("plains") } else { None } };
        let c = work(&l, 0, 0, Stage::Deep, &Keep::default(), true);
        assert!(c.iter().all(|c| c.0 < 128) && c.len() == 256);
        let (low, height, palette, blocks) = area(&c, &m.palette).unwrap();
        assert_eq!((low, height, palette.len(), blocks.iter().filter(|b| **b > 0).count()), (62, 2, 3, 256));
    }

    #[test]
    fn blocks_are_told_apart() {
        assert_eq!(sort("minecraft:snow[layers=4]"), Some(Sort::Snow(4)));
        assert_eq!(sort("minecraft:water[level=3]"), Some(Sort::Other));
        assert_eq!(sort("minecraft:water"), Some(Sort::Water));
        assert_eq!(sort("minecraft:oak_stairs[half=top]"), None);
    }
}
