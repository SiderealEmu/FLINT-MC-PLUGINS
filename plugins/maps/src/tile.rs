//! Tiles of the flat map: 128 by 128 columns with the block, height, water, light and biome
//! of each. They hold what is there, not a picture: the web page (and the minimap) colour
//! them, so night, height shading and what is under the mouse need no other files.
//!
//! A file is one deflated (zlib) block of bytes: `FMT1`, the length of a JSON header (u32,
//! little endian), the header (`{"blocks": [...], "biomes": [...]}`), then one byte for each
//! column, row by row from the north west, for each of: block (low byte, high byte), height
//! plus 64 (low, high), water depth, light, biome. Block 0 is nothing. A block is its name,
//! with `|rrggbb` behind it when the colour tables do not know it.

use crate::colors;
use crate::scan::{Chunk, Column};
use std::borrow::Cow;

pub const SIDE: usize = 128;
const AREA: usize = SIDE * SIDE;
const MAGIC: &[u8; 4] = b"FMT1";
/// The mark of a chunk's `Part`, which is in no file.
const PART: &[u8; 4] = b"FMP1";

#[derive(Clone, PartialEq, Debug)]
pub struct Tile {
    /// The first is empty: nothing there.
    pub blocks: Vec<String>,
    pub biomes: Vec<String>,
    pub cells: Vec<Column>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Header {
    blocks: Vec<String>,
    biomes: Vec<String>,
}

impl Default for Tile {
    fn default() -> Tile {
        Tile { blocks: vec![String::new()], biomes: Vec::new(), cells: vec![Column::default(); AREA] }
    }
}

/// How a tile names a block.
fn entry(state: &str, map_color: u32) -> String {
    let name = colors::base_name(state);
    if colors::look(name).is_some() { name.to_string() } else { format!("{name}|{map_color:06x}") }
}

fn place(list: &mut Vec<String>, name: impl AsRef<str> + Into<String>) -> usize {
    list.iter().position(|n| n == name.as_ref()).unwrap_or_else(|| {
        list.push(name.into());
        list.len() - 1
    })
}

/// What a chunk adds to a tile: its columns, row by row, with blocks and biomes named as a tile
/// names them. A job makes it (see `fetch`), so the land itself never has to come to the game's
/// thread.
#[derive(Clone, PartialEq, Debug)]
pub struct Part {
    blocks: Vec<String>,
    biomes: Vec<String>,
    cells: Vec<Column>,
}

impl Part {
    pub fn new(chunk: &Chunk, cols: &[Column]) -> Part {
        let mut part = Part { blocks: vec![String::new()], biomes: Vec::new(), cells: cols.to_vec() };
        let mut blocks: Vec<Option<u16>> = vec![None; chunk.data.palette.len()];
        let mut biomes: Vec<Option<u8>> = vec![None; chunk.data.biomes.len()];
        for c in part.cells.iter_mut().filter(|c| c.block > 0) {
            let s = c.block as usize - 1;
            c.block = *blocks[s].get_or_insert_with(|| place(&mut part.blocks, entry(&chunk.data.palette[s], chunk.data.map_colors[s])) as u16);
            let b = c.biome as usize;
            c.biome = *biomes[b].get_or_insert_with(|| {
                let name = chunk.data.biomes[b].trim_start_matches("minecraft:");
                place(&mut part.biomes, name.to_string()).min(255) as u8
            });
        }
        part
    }

    pub fn encode(self) -> Vec<u8> {
        let planes = planes(&self.cells);
        join(PART, &Header { blocks: self.blocks, biomes: self.biomes }, &planes)
    }

    pub fn decode(from: &[u8]) -> Option<Part> {
        let (blocks, biomes, cells) = apart(PART, from, 256)?;
        Some(Part { blocks, biomes, cells })
    }
}

/// Whether an encoded part has anything to show.
pub fn shows(part: &[u8]) -> bool {
    // The first two planes are the blocks.
    part.len() >= 256 * 7 && part[part.len() - 256 * 7..][..512].iter().any(|b| *b != 0)
}

/// Seven bytes for each column, one kind after the other.
fn planes(cells: &[Column]) -> Vec<u8> {
    let mut planes = vec![0u8; cells.len() * 7];
    for (i, c) in cells.iter().enumerate().filter(|(_, c)| c.block > 0) {
        let h = (c.height + 64) as u16;
        for (p, v) in [c.block as u8, (c.block >> 8) as u8, h as u8, (h >> 8) as u8, c.depth, c.light, c.biome].into_iter().enumerate() {
            planes[p * cells.len() + i] = v;
        }
    }
    planes
}

/// The blocks, biomes and so many columns behind a mark, if they are sound.
fn apart(magic: &[u8; 4], raw: &[u8], count: usize) -> Option<(Vec<String>, Vec<String>, Vec<Column>)> {
    let rest = raw.strip_prefix(magic)?;
    let (len, rest) = rest.split_first_chunk::<4>()?;
    let (head, planes) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
    let Header { blocks, biomes } = serde_json::from_slice(head).ok()?;
    if planes.len() != count * 7 {
        return None;
    }
    let p = |n: usize, i: usize| planes[n * count + i];
    let cells: Vec<Column> = (0..count)
        .map(|i| match u16::from_le_bytes([p(0, i), p(1, i)]) {
            0 => Column::default(),
            block => Column { block, height: u16::from_le_bytes([p(2, i), p(3, i)]) as i16 - 64, depth: p(4, i), light: p(5, i), biome: p(6, i) },
        })
        .collect();
    let sound = cells.iter().all(|c| c.block == 0 || (c.block as usize) < blocks.len() && (c.biome as usize) < biomes.len());
    (sound && !blocks.is_empty()).then_some((blocks, biomes, cells))
}

impl Tile {
    /// Put a chunk in; `cx` and `cz` are its place in the tile, 0 to 7. False when nothing changed.
    pub fn put(&mut self, cx: usize, cz: usize, part: &Part) -> bool {
        let blocks: Vec<u16> = part.blocks.iter().map(|b| place(&mut self.blocks, b) as u16).collect();
        let biomes: Vec<u8> = part.biomes.iter().map(|b| place(&mut self.biomes, b).min(255) as u8).collect();
        let mut changed = false;
        for (i, c) in part.cells.iter().enumerate() {
            let mut c = *c;
            if c.block > 0 {
                (c.block, c.biome) = (blocks[c.block as usize], biomes[c.biome as usize]);
            }
            let cell = &mut self.cells[(cz * 16 + i / 16) * SIDE + cx * 16 + i % 16];
            changed |= *cell != c;
            *cell = c;
        }
        changed
    }

    /// Put a tile of the next closer zoom in, at half its size; `qx` and `qz` (0 or 1) are the
    /// quarter it covers. Each cell shows the most common block of the four it stands for. False when
    /// nothing changed.
    pub fn put_quarter(&mut self, qx: usize, qz: usize, from: &Tile) -> bool {
        let mut changed = false;
        let blocks: Vec<u16> = from.blocks.iter().map(|b| place(&mut self.blocks, b) as u16).collect();
        let biomes: Vec<u8> = from.biomes.iter().map(|b| place(&mut self.biomes, b).min(255) as u8).collect();
        for z in 0..SIDE / 2 {
            for x in 0..SIDE / 2 {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| from.cells[(z * 2 + dz) * SIDE + x * 2 + dx]);
                let votes = |c: &Column| four.iter().filter(|o| o.block == c.block && (o.depth > 0) == (c.depth > 0)).count();
                let mut best = four[0];
                for c in &four[1..] {
                    if c.block > 0 && (best.block == 0 || votes(c) > votes(&best)) {
                        best = *c;
                    }
                }
                if best.block > 0 {
                    best.light = four.iter().map(|c| c.light).max().unwrap_or(0);
                    best.block = blocks[best.block as usize];
                    best.biome = biomes[best.biome as usize];
                }
                let cell = &mut self.cells[(qz * SIDE / 2 + z) * SIDE + qx * SIDE / 2 + x];
                changed |= *cell != best;
                *cell = best;
            }
        }
        changed
    }

    /// Whether a chunk of it was ever drawn; its place as for `put`.
    pub fn has(&self, cx: usize, cz: usize) -> bool {
        (0..256).any(|i| self.cells[(cz * 16 + i / 16) * SIDE + cx * 16 + i % 16].block > 0)
    }

    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|c| c.block == 0)
    }

    /// Its file, not packed yet: that takes longer than all else, and is done by the job that
    /// writes it (see `files`).
    pub fn encode(&self) -> Vec<u8> {
        // Only the names still used, in the order they are met.
        let (mut blocks, mut biomes) = (vec![String::new()], Vec::new());
        let (mut to_block, mut to_biome) = (vec![None; self.blocks.len()], vec![None; self.biomes.len()]);
        let mut cells = self.cells.clone();
        for c in cells.iter_mut().filter(|c| c.block > 0) {
            let block = *to_block[c.block as usize].get_or_insert_with(|| {
                blocks.push(self.blocks[c.block as usize].clone());
                (blocks.len() - 1) as u16
            });
            let biome = *to_biome[c.biome as usize].get_or_insert_with(|| {
                biomes.push(self.biomes[c.biome as usize].clone());
                (biomes.len() - 1) as u8
            });
            (c.block, c.biome) = (block, biome);
        }
        join(MAGIC, &Header { blocks, biomes }, &planes(&cells))
    }

    /// From its file, packed or not.
    pub fn decode(file: &[u8]) -> Option<Tile> {
        let raw = if file.starts_with(MAGIC) { Cow::Borrowed(file) } else { Cow::Owned(crate::files::unpacked(file.to_vec())?) };
        let (blocks, biomes, cells) = apart(MAGIC, &raw, AREA)?;
        Some(Tile { blocks, biomes, cells })
    }
}

/// What is in a file: a mark, a JSON header and bytes.
pub fn join(magic: &[u8; 4], header: &impl serde::Serialize, body: &[u8]) -> Vec<u8> {
    let head = serde_json::to_vec(header).unwrap_or_default();
    let mut raw = Vec::with_capacity(head.len() + body.len() + 8);
    raw.extend(magic);
    raw.extend((head.len() as u32).to_le_bytes());
    raw.extend(head);
    raw.extend(body);
    raw
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Cut;
    use crate::scan::tests::chunk;

    #[test]
    fn tiles_keep_what_is_put_in() {
        let c = chunk(|x, y, z| match y {
            0..=3 => "minecraft:stone",
            4 if x == z && x % 2 == 0 => "gems:ruby_block",
            _ => "minecraft:air",
        });
        let cols = c.columns(Cut::Top);
        let mut t = Tile::default();
        assert!(t.is_empty());
        let part = Part::decode(&Part::new(&c, &cols).encode()).unwrap();
        assert!(shows(&part.clone().encode()) && !shows(&Part::new(&c, &[Column::default(); 256]).encode()));
        assert_eq!(part, Part::new(&c, &cols));
        assert!(t.put(7, 2, &part));
        assert!(!t.put(7, 2, &part), "the same again changes nothing");
        let back = Tile::decode(&t.encode()).unwrap();
        let at = |t: &Tile, x: usize, z: usize| (t.blocks[t.cells[z * SIDE + x].block as usize].clone(), t.cells[z * SIDE + x].height);
        assert_eq!(at(&back, 112, 32), ("gems:ruby_block|000000".into(), 4));
        assert_eq!(at(&back, 113, 32), ("stone".into(), 3));
        assert_eq!(at(&back, 111, 32), (String::new(), 0));
        assert_eq!(back.biomes, ["plains"]);
        assert!(Tile::decode(&t.encode()[..40]).is_none());
        let packed = crate::files::packed(&t.encode()).into_owned();
        assert!(packed.len() < 4000 && Tile::decode(&packed) == Some(back.clone()));
        assert!(Tile::decode(&packed[..40]).is_none());

        let mut far = Tile::default();
        far.put_quarter(1, 0, &back);
        assert_eq!(at(&far, 64 + 60, 20), ("stone".into(), 3), "a corner of stone among the four outvotes");
        assert_eq!(at(&far, 60, 20).0, "");
    }
}
