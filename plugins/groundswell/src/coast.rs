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
        // (With one more all round it, so that each has neighbours on all sides.)
        let m = n + 2;
        let mut d = vec![far; m * m];
        for i in (0..n * n).filter(|i| from(*i)) {
            d[(i / n + 1) * m + i % n + 1] = 0.0;
        }
        // Once forward and once back over all of them is as good as exact.
        for z in 1..=n {
            let (before, row) = d[(z - 1) * m..(z + 1) * m].split_at_mut(m);
            let mut last = far;
            for (x, north) in (1..n + 1).zip(before.array_windows::<3>()) {
                last = less(less(row[x], last + straight), less(north[1] + straight, less(north[0], north[2]) + aslant));
                row[x] = last;
            }
        }
        for z in (1..=n).rev() {
            let (row, after) = d[z * m..(z + 2) * m].split_at_mut(m);
            let mut last = far;
            for (x, south) in (1..n + 1).zip(after.array_windows::<3>()).rev() {
                last = less(less(row[x], last + straight), less(south[1] + straight, less(south[0], south[2]) + aslant));
                row[x] = last;
            }
        }
        (1..=n).flat_map(|z| &d[z * m + 1..=z * m + n]).copied().collect()
    }

    /// How high the sea runs in each square, as shares of its full height. `land` says of a
    /// square whether there is land in it; what is not known yet is none.
    pub fn seas(&self, begin: f64, full: f64, land: impl Fn(i32, i32) -> bool) -> Seas {
        let n = self.size;
        let shore = self.distances(full + 1.0, |i| land(self.corner[0] + (i % n) as i32, self.corner[1] + (i / n) as i32));
        let open = self.distances(FROM_SEA * 2.0, |i| shore[i] >= begin);
        Seas { size: n, shore, open, begin, full }
    }
}

/// How far each square of a window is from the shore and from the open sea.
pub struct Seas {
    size: usize,
    shore: Vec<f64>,
    open: Vec<f64>,
    begin: f64,
    full: f64,
}

impl Seas {
    /// How high the sea runs in a square, by its place in the window.
    pub fn at(&self, x: usize, z: usize) -> Sea {
        let (shore, open) = (self.shore[x + z * self.size], self.open[x + z * self.size]);
        let near = smooth((shore - 2.0) / 8.0);
        Sea { big: smooth((shore - self.begin) / (self.full - self.begin)), small: near * (1.0 - smooth((open - FROM_SEA * 0.6) / (FROM_SEA * 0.4))) }
    }
}

/// Tiles along the side of a region, and round it, whose land says how high the sea runs in it.
/// A tile is what one coarse chunk shows: 16 by 16 squares, a column of each.
pub const TILES: i32 = 4;
pub const ROUND: i32 = 2;
pub const ALL_TILES: i32 = TILES + 2 * ROUND;
const TILE: usize = 16;
/// Chunks along the side of a region.
pub const CHUNKS: i32 = TILES * TILE as i32 / ACROSS as i32;
/// Squares along it.
const SIDE: usize = TILES as usize * TILE;

/// The sea in squares far from any player, looked at in a job: a region of 16 by 16 chunks.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// Of each square how deep the water is (0: land), and its `Sea` in 255ths. Only the first, if all are
    /// alike.
    squares: Vec<[u8; 3]>,
}

impl Region {
    /// `deep` says how deep the water is in a square (0: something else is there), counted from
    /// the corner of the tiles round the region.
    pub fn new(begin: f64, full: f64, deep: impl Fn(usize, usize) -> u8) -> Region {
        let n = ALL_TILES as usize * TILE;
        let w = Window { corner: [0, 0], size: n };
        let seas = w.seas(begin, full, |x, z| deep(x as usize, z as usize) < AFLOAT);
        let from = ROUND as usize * TILE;
        let part = |v: f64| (v * 255.0).round() as u8;
        let one = |i: usize| {
            let (x, z) = (from + i % SIDE, from + i / SIDE);
            let (sea, d) = (seas.at(x, z), deep(x, z));
            [if d < AFLOAT { 0 } else { d }, part(sea.big), part(sea.small)]
        };
        Region { squares: (0..SIDE * SIDE).map(one).collect() }
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.squares.concat()
    }

    pub fn read(bytes: &[u8]) -> Option<Region> {
        let (squares, _) = bytes.as_chunks::<3>();
        if ![1, SIDE * SIDE].contains(&squares.len()) {
            return None;
        }
        // (The open sea and the middle of a continent take next to no room so.)
        let alike = squares.iter().all(|s| *s == squares[0]);
        Some(Region { squares: if alike { vec![squares[0]] } else { squares.to_vec() } })
    }

    /// The water in a square, by its place in the world: how deep it is, and how high it runs.
    /// None: there is land.
    pub fn at(&self, x: i32, z: i32) -> Option<(u8, Sea)> {
        let side = SIDE as i32;
        let i = (x.rem_euclid(side) + z.rem_euclid(side) * side) as usize;
        let [deep, big, small] = self.squares.get(i).copied().unwrap_or(self.squares[0]);
        (deep > 0).then(|| (deep, Sea { big: big as f64 / 255.0, small: small as f64 / 255.0 }))
    }
}

/// (`min` minds what is no number, and takes longer.)
#[inline(always)]
fn less(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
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
        w.seas(24.0, 72.0, land).at((x + 40) as usize, (z + 40) as usize)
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

    #[test]
    fn a_region_far_away_knows_the_land_round_it() {
        // Land just outside to the west, and an islet in it.
        let deep = |x: usize, z: usize| if x < 32 || (x, z) == (80, 60) { 0 } else { 8 };
        let r = Region::new(20.0, 80.0, deep);
        assert_eq!(Region::read(&r.bytes()), Some(r.clone()));
        assert_eq!(Region::read(&[1, 2, 3, 4, 5, 6]), None);
        let open = Region::read(&Region::new(20.0, 80.0, |_, _| 9).bytes()).unwrap();
        assert_eq!((open.squares.len(), open.at(-700, 41)), (1, Some((9, Sea { big: 1.0, small: 1.0 }))));
        assert_eq!(Region::read(&open.bytes()), Some(open));
        // (Its first square is the 32nd of all.)
        assert_eq!((r.at(-64 + 48, 28), r.at(48, 28)), (None, None));
        let big = |x, z| r.at(x, z).unwrap().1.big;
        assert!(big(0, 0) < 0.01 && big(30, 63) > 0.99 && big(50, 30) < 0.01, "{} {}", big(0, 0), big(30, 63));
    }
}
