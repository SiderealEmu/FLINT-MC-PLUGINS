//! From the blocks of a chunk to what a map shows of each column.

use crate::colors::{self, Rgb};
use flint_plugin::ChunkBlocks;
use std::cell::RefCell;
use std::collections::HashMap;

/// How a block counts for a view from above.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Air,
    /// Seen through: glass, and small things such as grass tufts and torches.
    Clear,
    Water,
    Solid,
}

/// A chunk with what the maps need to know of every block state in it.
pub struct Chunk {
    pub data: ChunkBlocks,
    pub kinds: Vec<Kind>,
    /// Which of them hide all behind them.
    pub opaque: Vec<bool>,
}

/// Plants and small things that would only hide the ground.
const SMALL: [&str; 16] = [
    "short_grass", "tall_grass", "fern", "large_fern", "short_dry_grass", "tall_dry_grass", "tripwire", "torch", "wall_torch", "soul_torch",
    "soul_wall_torch", "redstone_torch", "redstone_wall_torch", "lever", "light", "structure_void",
];

pub fn kind(state: &str) -> Kind {
    let name = colors::base_name(state);
    match name {
        "air" | "cave_air" | "void_air" => Kind::Air,
        "water" | "bubble_column" | "kelp" | "kelp_plant" | "seagrass" | "tall_seagrass" => Kind::Water,
        "barrier" => Kind::Clear,
        _ if SMALL.contains(&name) || name.ends_with("glass") || name.ends_with("glass_pane") || name.ends_with("_button") => Kind::Clear,
        _ => Kind::Solid,
    }
}

/// What a map shows of a column.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Column {
    /// The block, as a place in the chunk's palette plus one; 0: nothing to show.
    pub block: u16,
    /// The y seen: the block's own, or the water's surface.
    pub height: i16,
    /// How deep the water over the block is.
    pub depth: u8,
    /// Light of blocks (torches, lava) just above.
    pub light: u8,
    /// A place in the chunk's biomes.
    pub biome: u8,
}

/// Which of a column's blocks is looked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Cut {
    /// The highest one.
    Top,
    /// The highest one under the roof of the Nether.
    UnderRoof,
    /// The floor of the highest cave.
    Caves,
    /// The floor for someone who stands at this height (their feet).
    At(i32),
}

impl Chunk {
    pub fn new(data: ChunkBlocks) -> Chunk {
        thread_local! {
            /// What was found out of each block state: the same few come in every chunk.
            static KNOWN: RefCell<HashMap<String, (Kind, bool)>> = RefCell::default();
        }
        let (kinds, opaque) = KNOWN.with_borrow_mut(|known| {
            let mut look = |s: &String| match known.get(s) {
                Some(k) => *k,
                None => {
                    let k = kind(s);
                    let found = (k, k == Kind::Solid && crate::mesh::opaque(s));
                    known.insert(s.clone(), found);
                    found
                }
            };
            data.palette.iter().map(&mut look).unzip()
        });
        Chunk { data, kinds, opaque }
    }

    fn place(x: usize, layer: usize, z: usize) -> usize {
        x + z * 16 + layer * 256
    }

    pub fn state(&self, x: usize, y: i32, z: usize) -> Option<u16> {
        self.data.at(x, y, z)
    }

    pub fn kind_at(&self, x: usize, y: i32, z: usize) -> Kind {
        self.state(x, y, z).map_or(Kind::Air, |s| self.kinds[s as usize])
    }

    /// (sky, blocks) light, 0 to 15 each. Above what the chunk holds there is only sky.
    pub fn light_at(&self, x: usize, y: i32, z: usize) -> (u8, u8) {
        let Ok(layer) = usize::try_from(y - self.data.min_y) else { return (0, 0) };
        self.data.light.get(Self::place(x, layer, z)).map_or((15, 0), |l| (l >> 4, l & 15))
    }

    fn top(&self) -> i32 {
        self.data.min_y + (self.data.blocks.len() / 256) as i32 - 1
    }

    pub fn columns(&self, cut: Cut) -> Vec<Column> {
        (0..256).map(|i| self.column(i % 16, i / 16, cut)).collect()
    }

    fn column(&self, x: usize, z: usize, cut: Cut) -> Column {
        let bottom = self.data.min_y;
        let surface = self.data.surface[z * 16 + x].min(self.top());
        let mut y = surface;
        match cut {
            Cut::Top => {}
            Cut::UnderRoof => {
                // The bedrock roof and what hangs from it, down to the first air.
                y = y.min(127);
                while y >= bottom && self.kind_at(x, y, z) != Kind::Air {
                    y -= 1;
                }
            }
            Cut::Caves => {
                // Dark air under something. (A long way down, so by places in the lists and not by y.)
                let mut left = Self::place(x, 0, z) as i32 + (y - bottom + 1) * 256;
                let air = |left: i32| self.kinds[self.data.blocks[left as usize - 256] as usize] == Kind::Air;
                loop {
                    while left >= 256 && !air(left) {
                        left -= 256;
                    }
                    if left < 256 || self.data.light[left as usize - 256] >> 4 == 0 {
                        break;
                    }
                    while left >= 256 && air(left) {
                        left -= 256;
                    }
                }
                y = bottom - 1 + left / 256;
            }
            Cut::At(feet) => {
                y = y.min(feet + 1);
                // Inside a wall: nothing to see.
                if self.kind_at(x, y, z) == Kind::Solid && self.kind_at(x, feet, z) == Kind::Solid && surface > feet + 1 {
                    return Column::default();
                }
            }
        }
        let mut water: Option<i32> = None;
        let mut depth = 0u8;
        while y >= bottom {
            match self.kind_at(x, y, z) {
                Kind::Air | Kind::Clear => {}
                Kind::Water => {
                    water.get_or_insert(y);
                    depth = depth.saturating_add(1);
                }
                Kind::Solid => break,
            }
            y -= 1;
        }
        if y < bottom && water.is_none() {
            return Column::default();
        }
        let height = water.unwrap_or(y);
        // Water over the void still shows, as water over water.
        let state = self.state(x, y.max(bottom), z).unwrap_or(0);
        Column {
            block: state + 1,
            height: height as i16,
            depth,
            light: self.light_at(x, height + 1, z).1,
            biome: self.data.surface_biomes[z * 16 + x],
        }
    }
}

/// The colour of a column as a map shows it in full daylight, before the shape of the land
/// shades it. `block` is a tile's palette entry (see `tile::entry`).
pub fn color(block: &str, depth: u8, biome: &colors::Biome) -> Rgb {
    let (name, own) = block.split_once('|').unwrap_or((block, ""));
    let c = match colors::look(name) {
        Some(l) => colors::tinted(l.top, l.tint[0], biome),
        None => colors::hex(own).unwrap_or([0x80; 3]),
    };
    if depth == 0 {
        return c;
    }
    let water = colors::dye([0xb1; 3], biome.water);
    colors::mix(c, water, (55 + depth as u32 * 4).min(95))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A chunk from a function of the block at each place; 32 layers from y 0, lit by the
    /// sky down to the first thing that is not air.
    pub fn chunk(f: impl Fn(usize, i32, usize) -> &'static str) -> Chunk {
        let mut palette: Vec<String> = vec!["minecraft:air".into()];
        let mut blocks = Vec::new();
        for y in 0..32 {
            for i in 0..256 {
                let s = f(i % 16, y, i / 16);
                let at = palette.iter().position(|p| p == s).unwrap_or_else(|| {
                    palette.push(s.into());
                    palette.len() - 1
                });
                blocks.push(at as u16);
            }
        }
        let mut light = vec![0u8; blocks.len()];
        let mut surface = vec![-1; 256];
        for i in 0..256 {
            for y in (0..32).rev() {
                if blocks[y * 256 + i] != 0 {
                    surface[i] = y as i32;
                    break;
                }
                light[y * 256 + i] = 0xf0;
            }
        }
        Chunk::new(ChunkBlocks {
            min_y: 0,
            map_colors: vec![0; palette.len()],
            palette,
            blocks,
            light,
            surface,
            biomes: vec!["minecraft:plains".into()],
            surface_biomes: vec![0; 256],
        })
    }

    #[test]
    fn columns_show_what_is_seen_from_above() {
        let c = chunk(|x, y, _| match (x, y) {
            (_, 0..=4) => "minecraft:stone",
            (0, 5) => "minecraft:short_grass",
            (1, 5..=7) => "minecraft:water[level=0]",
            (2, 5) => "minecraft:sand",
            (2, 6) => "minecraft:glass",
            // A roof with a hall under it.
            (3, 10..=12) => "minecraft:dirt",
            _ => "minecraft:air",
        });
        let show = |x: usize, cut| {
            let k = c.columns(cut)[x];
            (k.block.checked_sub(1).map(|b| c.data.palette[b as usize].as_str()), k.height, k.depth)
        };
        assert_eq!(show(0, Cut::Top), (Some("minecraft:stone"), 4, 0));
        assert_eq!(show(1, Cut::Top), (Some("minecraft:stone"), 7, 3));
        assert_eq!(show(2, Cut::Top), (Some("minecraft:sand"), 5, 0));
        assert_eq!(show(3, Cut::Top), (Some("minecraft:dirt"), 12, 0));
        assert_eq!(show(3, Cut::UnderRoof), (Some("minecraft:stone"), 4, 0));
        assert_eq!(show(3, Cut::Caves), (Some("minecraft:stone"), 4, 0));
        assert_eq!(show(0, Cut::Caves).0, None, "no cave there");
        assert_eq!(show(3, Cut::At(5)), (Some("minecraft:stone"), 4, 0));
        assert_eq!(show(3, Cut::At(10)).0, None, "inside the roof");
        assert_eq!(show(0, Cut::At(5)), (Some("minecraft:stone"), 4, 0));
    }

    #[test]
    fn deep_water_hides_the_ground() {
        let b = colors::biome("plains");
        let (shallow, deep) = (color("sand", 1, b), color("sand", 20, b));
        assert!(shallow[0] > deep[0] && deep[2] > deep[0]);
        assert_eq!(color("gems:ruby_block|aa1122", 0, b), [0xaa, 0x11, 0x22]);
    }
}
