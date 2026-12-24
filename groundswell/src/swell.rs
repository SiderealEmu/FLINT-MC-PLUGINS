//! The shape of the sea (`assets/shapes.txt`, drawn with the models by `tools/groundswell/gen.py`),
//! and where the tiles that show it are. All of it runs east.

use std::sync::OnceLock;

/// Blocks along each side of a tile, and tiles until the sea is the same again.
pub const WIDE: f64 = 24.0;
pub const TILES: i32 = 3;
const ROUND: usize = WIDE as usize * TILES as usize;
/// From the still sea to the highest crest.
pub const HIGH: f64 = 4.0;

pub type TileAt = (i32, i32);

fn grid() -> &'static [f32] {
    static GRID: OnceLock<Vec<f32>> = OnceLock::new();
    GRID.get_or_init(|| {
        let mut all: Vec<f32> = include_str!("../assets/shapes.txt").split_whitespace().map(|n| n.parse().unwrap_or(0.0) / 100.0).collect();
        all.resize(ROUND * ROUND, 0.0);
        all
    })
}

/// Blocks over the still sea at a place in the tiles' own measure.
fn shape(x: f64, z: f64) -> f64 {
    let g = grid();
    let (x0, z0) = (x.floor(), z.floor());
    let (a, b) = (x - x0, z - z0);
    let n = ROUND as i64;
    let at = |i: i64, j: i64| g[(x0 as i64 + i).rem_euclid(n) as usize + (z0 as i64 + j).rem_euclid(n) as usize * ROUND] as f64;
    (at(0, 0) * (1.0 - a) + at(1, 0) * a) * (1.0 - b) + (at(0, 1) * (1.0 - a) + at(1, 1) * a) * b
}

/// How large the sea is drawn, and how far it has run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// 1: tiles of 24 blocks, and crests of 4.
    pub size: f64,
    pub drift: f64,
}

impl Sheet {
    pub fn high(&self) -> f64 {
        HIGH * self.size
    }

    pub fn wide(&self) -> f64 {
        WIDE * self.size
    }

    /// Blocks a tick. Larger waves are faster.
    pub fn pace(&self) -> f64 {
        0.16 * self.size.sqrt()
    }

    /// Blocks over the still sea of the whole sea at a place, where nothing holds it down.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        shape((x - self.drift) / self.size, z / self.size) * self.size
    }

    pub fn tile(&self, x: f64, z: f64) -> TileAt {
        (((x - self.drift) / self.wide()).floor() as i32, (z / self.wide()).floor() as i32)
    }

    pub fn middle(&self, (i, j): TileAt) -> (f64, f64) {
        ((i as f64 + 0.5) * self.wide() + self.drift, (j as f64 + 0.5) * self.wide())
    }
}

/// Which of the drawn tiles stands at a place.
pub fn drawn((i, j): TileAt) -> (i32, i32) {
    (i.rem_euclid(TILES), j.rem_euclid(TILES))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_on_without_an_end_and_is_nowhere_flat() {
        let s = Sheet { size: 1.0, drift: 0.0 };
        let all: Vec<f64> = (0..ROUND * ROUND).map(|i| s.height((i % ROUND) as f64, (i / ROUND) as f64)).collect();
        let (low, high) = all.iter().fold((9.0f64, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(low > 0.05 && (HIGH - 0.1..=HIGH).contains(&high), "{low} {high}");
        assert_eq!(s.height(5.3, -7.1), s.height(5.3 + 72.0, -7.1 - 144.0));
        // No place of 12 by 12 blocks is level.
        for z in (0..ROUND).step_by(4) {
            for x in (0..ROUND).step_by(4) {
                let here: Vec<f64> = (0..144).map(|k| s.height((x + k % 12) as f64, (z + k / 12) as f64)).collect();
                let span = here.iter().cloned().fold(0.0, f64::max) - here.iter().cloned().fold(9.0, f64::min);
                assert!(span > 0.4, "{x} {z}: {span}");
            }
        }
    }

    #[test]
    fn it_runs_east_and_the_tiles_go_with_it() {
        let a = Sheet { size: 1.5, drift: 10.0 };
        let b = Sheet { drift: 13.0, ..a };
        assert!((a.height(40.0, 7.0) - b.height(43.0, 7.0)).abs() < 1e-9);
        assert_eq!(a.tile(40.0, 7.0), b.tile(43.0, 7.0));
        let m = a.middle((-2, 3));
        assert_eq!(a.tile(m.0, m.1), (-2, 3));
        assert_eq!(drawn((-1, 4)), (2, 1));
    }
}
