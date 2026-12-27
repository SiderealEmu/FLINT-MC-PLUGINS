//! Maps for what is looked up hundreds of times a tick: places, ids and names of items. The standard
//! library's hash withstands keys that somebody chose to be slow, and takes most of such a look-up.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;
pub type Set<K> = HashSet<K, BuildHasherDefault<Quick>>;

#[derive(Default)]
pub struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut n = [0; 8];
            n[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(n));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(n as u64);
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }

    fn write_i32(&mut self, n: i32) {
        self.write_u64(n as u32 as u64);
    }

    // (Which of an enum's kinds it is comes this way.)
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn finish(&self) -> u64 {
        // (Maps go by the lowest and the highest bits: both are to depend on every number.)
        self.0 ^ self.0 >> 32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flint_plugin::BlockPos;
    use std::hash::BuildHasher;

    #[test]
    fn places_next_to_each_other_are_spread_out() {
        let mut low = HashSet::new();
        for x in -16..16 {
            for y in -4..4 {
                for z in -16..16 {
                    low.insert(BuildHasherDefault::<Quick>::default().hash_one(BlockPos::new(x, y, z)) & 0xffff);
                }
            }
        }
        // (8192 places; by chance about 7700 would differ.)
        assert!(low.len() > 7000, "{}", low.len());
    }
}
