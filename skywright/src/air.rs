//! Which places of the world a hull can pass, remembered for a while, so that a ship does not
//! ask the server for the same blocks every tick.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A cube of 16 blocks each way: a bit for each of them.
struct Cube {
    known: [u64; 64],
    open: [u64; 64],
}

/// The places around one ship.
#[derive(Default)]
pub struct Air {
    cubes: Vec<Cube>,
    /// Where each cube is in the list.
    at: HashMap<[i32; 3], usize, BuildHasherDefault<Mix>>,
    /// The cube that was asked for last, which is mostly the next one too.
    last: Option<([i32; 3], usize)>,
}

impl Air {
    /// Whether a hull can pass this place: as remembered, or else as `look` says.
    pub fn is_open(&mut self, [x, y, z]: [i32; 3], look: impl FnOnce() -> bool) -> bool {
        let cube = [x >> 4, y >> 4, z >> 4];
        let i = match self.last {
            Some((c, i)) if c == cube => i,
            _ => {
                let cubes = &mut self.cubes;
                let i = *self.at.entry(cube).or_insert_with(|| {
                    cubes.push(Cube { known: [0; 64], open: [0; 64] });
                    cubes.len() - 1
                });
                self.last = Some((cube, i));
                i
            }
        };
        let cube = &mut self.cubes[i];
        let (word, bit) = (((y & 15) << 2 | (z & 15) >> 2) as usize, 1u64 << ((z & 3) << 4 | (x & 15)));
        if cube.known[word] & bit == 0 {
            cube.known[word] |= bit;
            if look() {
                cube.open[word] |= bit;
            }
        }
        cube.open[word] & bit != 0
    }
}

/// Mixes three small numbers, which needs no guard against ill will.
#[derive(Default)]
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(4) {
            let mut n = [0; 4];
            n[..part.len()].copy_from_slice(part);
            self.0 = (self.0.rotate_left(5) ^ u32::from_le_bytes(n) as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_is_asked_once_and_remembered() {
        let mut air = Air::default();
        let wall = |x: i32, y: i32, z: i32| (x * 7 + y * 3 + z).rem_euclid(5) == 0;
        let mut asked = 0;
        for _ in 0..2 {
            for x in -20..20 {
                for y in -20..20 {
                    for z in -20..20 {
                        let open = air.is_open([x, y, z], || {
                            asked += 1;
                            !wall(x, y, z)
                        });
                        assert_eq!(open, !wall(x, y, z), "{x} {y} {z}");
                    }
                }
            }
        }
        assert_eq!(asked, 40 * 40 * 40);
    }
}
