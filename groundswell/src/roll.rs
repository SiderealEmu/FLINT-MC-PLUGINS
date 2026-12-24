//! How a wave rises, runs and breaks. It stands still, and then it is one block further on.

use crate::coast::Sea;
use crate::shape::{self, Piece, WIDE};

/// Ticks a wave stands still between two steps of one block.
pub const PACE: u64 = 5;
/// Steps a wave has each size for while it rises, and while it breaks.
const RISES: u32 = 3;
const BREAKS: u32 = 2;

/// The way all waves run: quarter turns clockwise (seen from above) from the east.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way(pub u8);

impl Way {
    pub fn along(self) -> (i32, i32) {
        [(1, 0), (0, 1), (-1, 0), (0, -1)][self.0 as usize & 3]
    }

    /// Along its crest, from its left end to its right.
    pub fn across(self) -> (i32, i32) {
        let (x, z) = self.along();
        (-z, x)
    }
}

/// What a step did to a wave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    On,
    /// It has another size now.
    Turned,
    Broke,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Wave {
    pub way: Way,
    /// The middle of its first piece. (Where four blocks meet.)
    pub x: i32,
    pub z: i32,
    pub pieces: usize,
    /// The size it grows to, how long it keeps that, and which it has now.
    pub most: usize,
    pub lasts: u32,
    pub rank: usize,
    /// Steps since it last changed its size.
    age: u32,
    breaking: bool,
}

/// The highest wave that may run in such a sea, `high` blocks at most far out.
pub fn largest(sea: Sea, high: f64) -> Option<usize> {
    let up = (sea.big * high + 0.25) as usize;
    match up {
        0 => (sea.small > 0.05).then_some(0),
        n => Some(n.min(shape::RANKS - 1)),
    }
}

impl Wave {
    pub fn new(way: Way, x: i32, z: i32, pieces: usize, most: usize, lasts: u32) -> Wave {
        Wave { way, x, z, pieces, most, lasts, rank: 0, age: 0, breaking: false }
    }

    /// The middle of each piece.
    pub fn middles(&self) -> impl Iterator<Item = (Piece, i32, i32)> + '_ {
        let (ax, az) = self.way.across();
        (0..self.pieces).map(move |k| (Piece::of(k, self.pieces), self.x + ax * WIDE * k as i32, self.z + az * WIDE * k as i32))
    }

    /// The middle of all of it.
    pub fn middle(&self) -> (f64, f64) {
        let (ax, az) = self.way.across();
        let half = (WIDE * (self.pieces as i32 - 1)) as f64 / 2.0;
        (self.x as f64 + ax as f64 * half, self.z as f64 + az as f64 * half)
    }

    /// One block on. `may` is the largest a wave may be where it goes; none: it cannot go there.
    pub fn step(&mut self, may: Option<usize>) -> Step {
        let Some(may) = may else { return Step::Gone };
        let (dx, dz) = self.way.along();
        self.x += dx;
        self.z += dz;
        self.age += 1;
        if self.breaking {
            if self.age < BREAKS {
                return Step::On;
            }
            if self.rank == 0 {
                return Step::Gone;
            }
            (self.rank, self.age) = (self.rank - 1, 0);
            return Step::Turned;
        }
        if self.rank > may || self.rank >= self.most && self.age >= self.lasts {
            self.breaking = true;
            self.age = 0;
            return Step::Broke;
        }
        if self.rank < self.most.min(may) && self.age >= RISES {
            (self.rank, self.age) = (self.rank + 1, 0);
            return Step::Turned;
        }
        Step::On
    }

    pub fn is_breaking(&self) -> bool {
        self.breaking
    }

    /// How high it stands over the still sea at a place, `on` blocks (0 to 1) further along than
    /// it is drawn, between the middles of the blocks round it.
    pub fn height(&self, x: f64, z: f64, on: f64) -> f64 {
        let ((dx, dz), (ax, az)) = (self.way.along(), self.way.across());
        let (rx, rz) = (x - self.x as f64, z - self.z as f64);
        let half = WIDE as f64 / 2.0;
        let u = rx * dx as f64 + rz * dz as f64 + half - on - 0.5;
        let v = rx * ax as f64 + rz * az as f64 + half - 0.5;
        if u < -1.0 || u > WIDE as f64 || v < -1.0 || v > (WIDE * self.pieces as i32) as f64 {
            return 0.0;
        }
        let at = |u: i32, v: i32| {
            let k = v.div_euclid(WIDE);
            if k < 0 || k >= self.pieces as i32 { 0.0 } else { shape::height(self.rank, Piece::of(k as usize, self.pieces), u, v.rem_euclid(WIDE)) }
        };
        let (u0, v0) = (u.floor(), v.floor());
        let (fu, fv) = (u - u0, v - v0);
        let row = |v: i32| at(u0 as i32, v) * (1.0 - fu) + at(u0 as i32 + 1, v) * fu;
        row(v0 as i32) * (1.0 - fv) + row(v0 as i32 + 1) * fv
    }

    /// Blocks from a place to the nearest it covers.
    pub fn from(&self, x: f64, z: f64) -> f64 {
        let ((dx, dz), (ax, az)) = (self.way.along(), self.way.across());
        let (mx, mz) = self.middle();
        let (rx, rz) = (x - mx, z - mz);
        let half = WIDE as f64 / 2.0;
        let u = (rx * dx as f64 + rz * dz as f64).abs() - half;
        let v = (rx * ax as f64 + rz * az as f64).abs() - half * self.pieces as f64;
        u.max(0.0).hypot(v.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_rises_runs_and_breaks() {
        let mut w = Wave::new(Way(0), 0, 0, 2, 3, 10);
        let mut seen = vec![0];
        let mut broke = 0;
        for _ in 0..200 {
            match w.step(Some(4)) {
                Step::Turned => seen.push(w.rank),
                Step::Broke => broke += 1,
                Step::Gone => break,
                Step::On => {}
            }
        }
        assert_eq!((seen, broke), (vec![0, 1, 2, 3, 2, 1, 0], 1));
        assert!((20..40).contains(&w.x) && w.z == 0, "{w:?}");
    }

    #[test]
    fn near_land_a_high_one_breaks_and_on_land_there_is_none() {
        let mut w = Wave::new(Way(1), 0, 0, 1, 4, 100);
        while w.rank < 4 {
            w.step(Some(4));
        }
        assert_eq!(w.step(Some(1)), Step::Broke);
        assert_eq!(w.step(None), Step::Gone);
        let sea = |big, small| Sea { big, small };
        assert_eq!(largest(sea(0.0, 0.0), 4.0), None);
        assert_eq!(largest(sea(0.0, 1.0), 4.0), Some(0));
        assert_eq!(largest(sea(0.5, 1.0), 4.0), Some(2));
        assert_eq!(largest(sea(1.0, 1.0), 9.0), Some(4));
    }

    #[test]
    fn it_is_as_high_as_it_is_drawn_whichever_way_it_runs() {
        for way in 0..4 {
            let mut w = Wave::new(Way(way), 100, -40, 2, 4, 9);
            w.rank = 4;
            let ((dx, dz), (ax, az)) = (w.way.along(), w.way.across());
            for (u, v) in [(6, 3), (2, 11), (9, 14), (5, 23)] {
                let at = |c: i32| c as f64 + 0.5 - 6.0;
                let (x, z) = (100.0 + dx as f64 * at(u) + ax as f64 * at(v), -40.0 + dz as f64 * at(u) + az as f64 * at(v));
                let want = shape::height(4, if v < 12 { Piece::Left } else { Piece::Right }, u, v % 12);
                assert!((w.height(x, z, 0.0) - want).abs() < 1e-9, "{way} {u} {v}");
                // A step later the same is a block on.
                assert!((w.height(x + dx as f64, z + dz as f64, 1.0) - want).abs() < 1e-9);
                assert_eq!(w.from(x, z), 0.0);
            }
            assert_eq!(w.height(100.0 - 30.0, -40.0 - 30.0, 0.0), 0.0);
            assert!(w.from(100.0 - 30.0, -40.0 - 30.0) > 20.0);
        }
    }
}
