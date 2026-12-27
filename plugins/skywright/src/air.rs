//! Which places of the world a hull can pass, remembered until their chunk changes, so that a
//! ship does not ask the server for the same blocks again and again.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// More cubes than any ship has around her: what is left behind a long flight goes then.
const MOST: usize = 512;

/// A cube of 16 blocks each way: a bit for each of them.
struct Cube {
    at: [i32; 3],
    /// Its chunk was there whenever it was looked at. What is not there looks like air, and
    /// nobody tells when it comes.
    sure: bool,
    /// The turn in which that was last asked.
    turn: u64,
    known: [u64; 64],
    open: [u64; 64],
}

/// The places around one ship.
#[derive(Default)]
pub struct Air {
    cubes: Vec<Cube>,
    /// Where each cube is in the list.
    at: HashMap<[i32; 3], usize, BuildHasherDefault<Mix>>,
    /// The cubes that were asked for last, one for each way their numbers can be even or odd: all
    /// that a ship of up to 16 blocks is in.
    last: [Option<([i32; 3], usize)>; 8],
    /// The number of the last change of the world's chunks that this knows of (0: of none).
    pub since: u64,
    /// Counts the times that a ship looked round (`new_turn`).
    turn: u64,
}

impl Air {
    /// Remembers nothing yet, and will hear of the changes after this one.
    pub fn after(since: u64) -> Air {
        Air { since, ..Air::default() }
    }

    /// A ship looks round, all at one moment: chunks do not come or go before the next turn.
    pub fn new_turn(&mut self) {
        self.turn += 1;
    }

    /// Forgets what may be otherwise by now: the chunks (by x and z) that changed, and those
    /// that were not there. Without a count of the changes that is everything.
    pub fn forget(&mut self, changed: &HashSet<[i32; 2]>, upto: u64) {
        if self.since == 0 || self.cubes.len() > MOST {
            self.cubes.clear();
        } else {
            self.cubes.retain(|c| c.sure && !changed.contains(&[c.at[0], c.at[2]]));
        }
        self.at.clear();
        self.at.extend(self.cubes.iter().enumerate().map(|(i, c)| (c.at, i)));
        self.last = [None; 8];
        self.since = upto;
    }

    fn near(cube: [i32; 3]) -> usize {
        ((cube[0] & 1) << 2 | (cube[1] & 1) << 1 | (cube[2] & 1)) as usize
    }

    /// Where a cube keeps a place: which word, and the bit in it.
    fn bit([x, y, z]: [i32; 3]) -> (usize, u64) {
        (((y & 15) << 2 | (z & 15) >> 2) as usize, 1 << ((z & 3) << 4 | (x & 15)))
    }

    /// Whether all places from one corner to the other, a block farther at most each way, are
    /// remembered as ones that hulls can pass. (Only of those in one cube: most are.)
    pub fn all_open(&self, from: [i32; 3], to: [i32; 3]) -> bool {
        let cube = from.map(|v| v >> 4);
        if to.map(|v| v >> 4) != cube {
            return false;
        }
        let Some((_, i)) = self.last[Self::near(cube)].filter(|(c, _)| *c == cube) else { return false };
        let open = &self.cubes[i].open;
        [from[1], to[1]].into_iter().all(|y| {
            [from[2], to[2]].into_iter().all(|z| {
                let (word, bits) = (Self::bit([from[0], y, z]).0, Self::bit([from[0], y, z]).1 | Self::bit([to[0], y, z]).1);
                open[word] & bits == bits
            })
        })
    }

    /// Whether a hull can pass this place: as remembered, or else as `look` says. `there`:
    /// whether its chunk is in the world.
    pub fn is_open(&mut self, [x, y, z]: [i32; 3], there: impl FnOnce() -> bool, look: impl FnOnce() -> bool) -> bool {
        let cube = [x >> 4, y >> 4, z >> 4];
        let near = Self::near(cube);
        let i = match self.last[near] {
            Some((c, i)) if c == cube => i,
            _ => {
                let cubes = &mut self.cubes;
                let i = *self.at.entry(cube).or_insert_with(|| {
                    cubes.push(Cube { at: cube, sure: true, turn: 0, known: [0; 64], open: [0; 64] });
                    cubes.len() - 1
                });
                self.last[near] = Some((cube, i));
                i
            }
        };
        let cube = &mut self.cubes[i];
        let (word, bit) = Self::bit([x, y, z]);
        if cube.known[word] & bit == 0 {
            cube.known[word] |= bit;
            if cube.turn != self.turn {
                cube.turn = self.turn;
                cube.sure &= there();
            }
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
                        let open = air.is_open([x, y, z], || true, || {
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

    #[test]
    fn only_what_may_be_otherwise_is_asked_again() {
        // Three chunks beside each other: one stays, one changes, one is not there yet.
        let ask = |air: &mut Air| {
            let mut asked = Vec::new();
            air.new_turn();
            for x in [0, 16, 32] {
                air.is_open([x, 70, 5], || x != 32, || {
                    asked.push(x);
                    true
                });
            }
            asked
        };
        let mut air = Air::after(7);
        assert_eq!(ask(&mut air), [0, 16, 32]);
        assert_eq!(ask(&mut air), [0; 0]);
        air.forget(&HashSet::from([[1, 0]]), 9);
        assert_eq!(air.since, 9);
        assert_eq!(ask(&mut air), [16, 32]);
        air.forget(&HashSet::new(), 9);
        assert_eq!(ask(&mut air), [32]);

        // One that goes and comes back unchanged: what was looked at meanwhile is asked again.
        for (there, asked) in [(true, true), (false, true), (true, false)] {
            air.new_turn();
            let mut looked = false;
            air.is_open([1 + !there as i32, 70, 5], || there, || {
                looked = true;
                true
            });
            assert_eq!(looked, asked);
        }
        air.forget(&HashSet::new(), 9);
        assert_eq!(ask(&mut air), [0, 32]);

        let mut uncounted = Air::default();
        ask(&mut uncounted);
        uncounted.forget(&HashSet::new(), 3);
        assert_eq!(ask(&mut uncounted), [0, 16, 32], "changes before the count began are not known");
    }

    #[test]
    fn places_at_once_are_the_same_as_one_by_one() {
        let wall = |[x, y, z]: [i32; 3]| (x * 7 + y * 3 + z).rem_euclid(11) == 0;
        let mut air = Air::default();
        let mut found = 0;
        for x in -20..20 {
            for y in -20..20 {
                for z in -20..20 {
                    let to = [x + (y & 1), y + (z & 1), z + (x & 1)];
                    let mut one_by_one = true;
                    for i in 0..8 {
                        let at = std::array::from_fn(|a| if i >> a & 1 == 0 { [x, y, z][a] } else { to[a] });
                        one_by_one &= air.is_open(at, || true, || !wall(at));
                    }
                    let one_cube = [x, y, z].map(|v| v >> 4) == to.map(|v| v >> 4);
                    assert_eq!(air.all_open([x, y, z], to), one_by_one && one_cube, "{x} {y} {z}");
                    found += (one_by_one && one_cube) as u32;
                }
            }
        }
        assert!(found > 10_000);
    }
}
