//! Which blocks players put down: breaking those again teaches nothing. Kept a chunk at a
//! time in the database, and in memory while the chunk is in play.

use crate::util::dim_key;
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::collections::{HashMap, HashSet};

/// The dimension's name and the chunk.
type Key = (&'static str, i32, i32);

#[derive(Default)]
struct Chunk {
    blocks: HashSet<u32>,
    dirty: bool,
}

#[derive(Default)]
pub struct Placed {
    chunks: HashMap<Key, Chunk>,
}

/// A block's place in its chunk, in 24 bits: 4 for x, 4 for z, 16 for the height.
fn pack(p: BlockPos) -> u32 {
    ((p.x & 15) as u32) | ((p.z & 15) as u32) << 4 | ((p.y + 32768) as u32 & 0xffff) << 8
}

fn to_blob(blocks: &HashSet<u32>) -> Vec<u8> {
    blocks.iter().flat_map(|b| [*b as u8, (*b >> 8) as u8, (*b >> 16) as u8]).collect()
}

fn from_blob(b: &[u8]) -> HashSet<u32> {
    b.chunks_exact(3).map(|c| c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16).collect()
}

impl Placed {
    fn chunk(&mut self, p: BlockPos) -> &mut Chunk {
        let key = (dim_key(p.dimension), p.x >> 4, p.z >> 4);
        self.chunks.entry(key).or_insert_with(|| {
            let found = db::query_value("SELECT blocks FROM placed WHERE dim = ? AND x = ? AND z = ?", &[key.0.into(), (key.1 as i64).into(), (key.2 as i64).into()]);
            match found {
                Ok(v) => Chunk { blocks: v.as_ref().and_then(|v| v.as_bytes()).map(from_blob).unwrap_or_default(), dirty: false },
                Err(e) => {
                    warn!("cannot read the placed blocks of a chunk: {e}");
                    Chunk::default()
                }
            }
        })
    }

    pub fn has(&mut self, p: BlockPos) -> bool {
        self.chunk(p).blocks.contains(&pack(p))
    }

    pub fn add(&mut self, p: BlockPos) {
        let c = self.chunk(p);
        c.dirty |= c.blocks.insert(pack(p));
    }

    /// Takes the mark off a block; whether it had one.
    pub fn take(&mut self, p: BlockPos) -> bool {
        let c = self.chunk(p);
        let had = c.blocks.remove(&pack(p));
        c.dirty |= had;
        had
    }

    /// A piston moves blocks one step: their marks go along.
    pub fn moved(&mut self, blocks: &[BlockPos], step: (i32, i32, i32)) {
        let marked: Vec<BlockPos> = blocks.iter().copied().filter(|b| self.take(*b)).collect();
        for b in marked {
            self.add(b.offset(step.0, step.1, step.2));
        }
    }

    fn write(key: Key, blocks: &HashSet<u32>) -> Result<(), String> {
        let at: [DbValue; 3] = [key.0.into(), (key.1 as i64).into(), (key.2 as i64).into()];
        if blocks.is_empty() {
            db::execute("DELETE FROM placed WHERE dim = ? AND x = ? AND z = ?", &at)?;
        } else {
            let [d, x, z] = at;
            db::execute("INSERT OR REPLACE INTO placed (dim, x, z, blocks) VALUES (?, ?, ?, ?)", &[d, x, z, to_blob(blocks).into()])?;
        }
        Ok(())
    }

    pub fn save(&mut self) {
        if !self.chunks.values().any(|c| c.dirty) {
            return;
        }
        match db::transaction(|| self.chunks.iter().filter(|(_, c)| c.dirty).try_for_each(|(k, c)| Self::write(*k, &c.blocks))) {
            Ok(()) => self.chunks.values_mut().for_each(|c| c.dirty = false),
            // They stay dirty: the next round tries again.
            Err(e) => warn!("cannot save placed blocks: {e}"),
        }
    }

    pub fn unload(&mut self, chunk: ChunkPos) {
        let key = (dim_key(chunk.dimension), chunk.x, chunk.z);
        if let Some(c) = self.chunks.get_mut(&key) {
            if c.dirty {
                match Self::write(key, &c.blocks) {
                    Ok(()) => c.dirty = false,
                    Err(e) => warn!("cannot save the placed blocks of a chunk: {e}"),
                }
            }
            if !c.dirty {
                self.chunks.remove(&key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_survive_the_blob() {
        let all: Vec<BlockPos> = [(-1, -64, -1), (0, 0, 0), (15, 319, 15), (-17, 70, 33)].iter().map(|&(x, y, z)| BlockPos::new(x, y, z)).collect();
        let set: HashSet<u32> = all.iter().map(|&p| pack(p)).collect();
        assert_eq!(set.len(), 4);
        assert_eq!(from_blob(&to_blob(&set)), set);
        assert_ne!(pack(BlockPos::new(0, -64, 0)), pack(BlockPos::new(0, 64, 0)));
    }
}
