//! Where the open sea is. The sea is looked at in squares of 4 by 4 blocks: how far it is from
//! each to the nearest land says how high the waves run there.

/// How high the waves run at a place, as shares of what they may be: those of the open sea, and
/// the small ones that also come near the shore.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sea {
    pub big: f64,
    pub small: f64,
}

/// Blocks along the side of a square, and squares along that of a chunk.
pub const SQUARE: i32 = 4;
pub const ACROSS: usize = 4;
/// Ripples only run on water this near to the open sea, not on ponds and rivers.
const FROM_SEA: f64 = 64.0;

/// Water less deep than this is part of the shore.
const AFLOAT: u8 = 2;

/// The squares of a chunk that are not all open water: there is land, ice, a pier, a bridge low
/// over the sea.
#[derive(Clone, Debug, PartialEq)]
pub struct Land {
    pub squares: [bool; ACROSS * ACROSS],
    /// How deep the water is in each column (index: x + 16 z), as far down as anybody looked.
    pub deep: [u8; 256],
}

impl Land {
    /// From how deep the water is in each column (index: x + 16 z), with 0 where there is something
    /// else at the top of the sea or over it. A sandbank with water over it is sea.
    pub fn new(deep: [u8; 256]) -> Land {
        let mut squares = [false; ACROSS * ACROSS];
        for (i, _) in deep.iter().enumerate().filter(|(_, d)| **d < AFLOAT) {
            squares[i % 16 / 4 + i / 64 * ACROSS] = true;
        }
        Land { squares, deep }
    }
}

/// Squares round a player, from its corner with the smallest x and z.
pub struct Window {
    pub corner: [i32; 2],
    pub size: usize,
}

impl Window {
    /// Blocks from each square to the nearest of those that `from` names, at most `far`.
    fn distances(&self, far: f64, from: impl Fn(usize) -> bool) -> Vec<f64> {
        let n = self.size;
        let (straight, aslant) = (SQUARE as f64, SQUARE as f64 * std::f64::consts::SQRT_2);
        let mut d: Vec<f64> = (0..n * n).map(|i| if from(i) { 0.0 } else { far }).collect();
        // Once forward and once back over all of them is as good as exact.
        let look = |d: &mut Vec<f64>, x: usize, z: usize, around: [(i32, i32, f64); 4]| {
            for (dx, dz, step) in around {
                let (x2, z2) = (x as i32 + dx, z as i32 + dz);
                if (0..n as i32).contains(&x2) && (0..n as i32).contains(&z2) {
                    d[x + z * n] = d[x + z * n].min(d[x2 as usize + z2 as usize * n] + step);
                }
            }
        };
        for i in 0..n * n {
            look(&mut d, i % n, i / n, [(-1, 0, straight), (0, -1, straight), (-1, -1, aslant), (1, -1, aslant)]);
        }
        for i in (0..n * n).rev() {
            look(&mut d, i % n, i / n, [(1, 0, straight), (0, 1, straight), (1, 1, aslant), (-1, 1, aslant)]);
        }
        d
    }

    /// How high the sea runs in each square, as shares of its full height. `land` says of a
    /// square whether there is land in it; what is not known yet is none.
    pub fn seas(&self, begin: f64, full: f64, land: impl Fn(i32, i32) -> bool) -> Vec<Sea> {
        let n = self.size;
        let shore = self.distances(full + 1.0, |i| land(self.corner[0] + (i % n) as i32, self.corner[1] + (i / n) as i32));
        let open = self.distances(FROM_SEA * 2.0, |i| shore[i] >= begin);
        let one = |i: usize| {
            let near = smooth((shore[i] - 2.0) / 8.0);
            Sea { big: smooth((shore[i] - begin) / (full - begin)), small: near * (1.0 - smooth((open[i] - FROM_SEA * 0.6) / (FROM_SEA * 0.4))) }
        };
        (0..n * n).map(one).collect()
    }
}

/// 0 to 1 without a kink.
pub fn smooth(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(land: impl Fn(i32, i32) -> bool, x: i32, z: i32) -> Sea {
        let w = Window { corner: [-40, -40], size: 80 };
        w.seas(24.0, 72.0, land)[(x + 40) as usize + (z + 40) as usize * 80]
    }

    #[test]
    fn waves_are_high_far_out_and_there_are_none_ashore() {
        let coast = |x: i32, _: i32| x < 0;
        assert_eq!(at(coast, -1, 0), Sea::default());
        let bay = at(coast, 4, 0);
        assert!(bay.big == 0.0 && bay.small > 0.9, "{bay:?}");
        let mut last = 0.0;
        for x in 0..30 {
            let big = at(coast, x, 0).big;
            assert!(big >= last);
            last = big;
        }
        assert_eq!(last, 1.0);
        assert!(at(coast, 10, 0).big < 0.4);
    }

    #[test]
    fn ponds_and_rivers_lie_still() {
        assert_eq!(at(|x, z| x.pow(2) + z.pow(2) > 16, 0, 0), Sea::default());
        assert_eq!(at(|x, _| !(-3..3).contains(&x), 0, 0), Sea::default());
    }

    #[test]
    fn a_rock_in_the_sea_calms_it_all_round() {
        let rock = |x: i32, z: i32| (x, z) == (0, 0);
        for (x, z) in [(6, 0), (0, -6), (4, 4), (-4, 4)] {
            assert_eq!(at(rock, x, z).big, 0.0, "{x} {z}");
        }
        assert_eq!(at(rock, 25, 0).big, 1.0);
    }

    #[test]
    fn columns_make_squares() {
        let mut c = [8; 256];
        c[5 + 16 * 9] = 0;
        c[0] = 3;
        let l = Land::new(c);
        assert_eq!(l.squares.iter().position(|s| *s), Some(1 + 2 * ACROSS), "and a sandbank is none");
    }
}
