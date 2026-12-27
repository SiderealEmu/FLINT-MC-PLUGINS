//! An opening one block thick, and the way from it to another.

/// A block's place: x, y, z.
pub type Cell = [i32; 3];
pub type Point = [f64; 3];

/// Which way an opening runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Along {
    X,
    Z,
}

/// The empty cells of an opening: `lo` to `hi` along it, `low` to `high` up, in the layer `at` across it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Opening {
    pub dim: u8,
    pub along: Along,
    pub at: i32,
    pub lo: i32,
    pub hi: i32,
    pub low: i32,
    pub high: i32,
}

impl Opening {
    pub fn width(&self) -> i32 {
        self.hi - self.lo + 1
    }

    pub fn height(&self) -> i32 {
        self.high - self.low + 1
    }

    /// The cell `u` along, `v` up and `n` across.
    pub fn cell(&self, u: i32, v: i32, n: i32) -> Cell {
        match self.along {
            Along::X => [u, v, n],
            Along::Z => [n, v, u],
        }
    }

    /// The other way round: along, up, across.
    pub fn own<T: Copy>(&self, p: [T; 3]) -> [T; 3] {
        match self.along {
            Along::X => p,
            Along::Z => [p[2], p[1], p[0]],
        }
    }

    pub fn center(&self) -> Point {
        let mid = |a: i32, b: i32| f64::from(a + b + 1) / 2.0;
        self.own([mid(self.lo, self.hi), mid(self.low, self.high), f64::from(self.at) + 0.5])
    }

    /// The lowest cell in the middle.
    pub fn foot(&self) -> Cell {
        self.cell((self.lo + self.hi + 1).div_euclid(2), self.low, self.at)
    }

    pub fn has(&self, c: Cell) -> bool {
        let [u, v, n] = self.own(c);
        n == self.at && (self.lo..=self.hi).contains(&u) && (self.low..=self.high).contains(&v)
    }

    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        (self.low..=self.high).flat_map(move |v| (self.lo..=self.hi).map(move |u| self.cell(u, v, self.at)))
    }

    /// The blocks around it, without the corners.
    pub fn rim(&self) -> impl Iterator<Item = Cell> + '_ {
        let sides = (self.low..=self.high).flat_map(move |v| [self.cell(self.lo - 1, v, self.at), self.cell(self.hi + 1, v, self.at)]);
        sides.chain((self.lo..=self.hi).flat_map(move |u| [self.cell(u, self.low - 1, self.at), self.cell(u, self.high + 1, self.at)]))
    }

    /// Whether somebody's middle went from one side to the other here on the way from `a` to `b` (feet).
    pub fn crossed(&self, a: Point, b: Point) -> bool {
        let (a, b, n) = (self.own(a), self.own(b), f64::from(self.at) + 0.5);
        let (da, db) = (a[2] - n, b[2] - n);
        if (da > 0.0) == (db > 0.0) {
            return false;
        }
        let t = da / (da - db);
        let (u, v) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        u >= f64::from(self.lo) && u <= f64::from(self.hi + 1) && v >= f64::from(self.low) - 0.6 && v < f64::from(self.high + 1)
    }

    /// Whether somebody with their feet here is right in the middle, on neither side.
    pub fn between(&self, at: Point) -> bool {
        let [u, v, n] = self.own(at);
        (n - f64::from(self.at) - 0.5).abs() < 0.01 && self.beside(self.cell(u.floor() as i32, v.floor() as i32, self.at))
    }

    /// Whether somebody with their feet in this block may touch the opening.
    pub fn beside(&self, at: Cell) -> bool {
        let [u, v, n] = self.own(at);
        (n - self.at).abs() <= 1 && u >= self.lo - 1 && u <= self.hi + 1 && v >= self.low - 2 && v <= self.high + 1
    }

    /// Where somebody is who went through on the way from `a` to `b`: at `b`, but never right in the middle, where one is
    /// on neither side and the next step would lead back.
    pub fn past(&self, a: Point, b: Point) -> Point {
        let (n, across) = (f64::from(self.at) + 0.5, if self.along == Along::X { 2 } else { 0 });
        let mut b = b;
        if (b[across] - n).abs() < 0.02 {
            b[across] = n + 0.02_f64.copysign(b[across] - a[across]);
        }
        b
    }

    /// The opening around `at` along an axis, if solid blocks close it on all sides: at most `most` wide and high.
    pub fn find(dim: u8, at: Cell, along: Along, most: i32, free: &dyn Fn(Cell) -> bool) -> Option<Opening> {
        let mut o = Opening { dim, along, at: 0, lo: 0, hi: 0, low: 0, high: 0 };
        let [u, v, n] = o.own(at);
        o.at = n;
        let reach = |step: &dyn Fn(i32) -> Cell| (1..=most).find(|i| !free(step(*i))).map(|i| i - 1);
        if !free(at) {
            return None;
        }
        o.lo = u - reach(&|i| o.cell(u - i, v, n))?;
        o.hi = u + reach(&|i| o.cell(u + i, v, n))?;
        o.low = v - reach(&|i| o.cell(u, v - i, n))?;
        o.high = v + reach(&|i| o.cell(u, v + i, n))?;
        let fits = o.width() <= most && o.height() <= most && o.height() >= 2;
        (fits && o.cells().all(free) && !o.rim().any(free)).then_some(o)
    }
}

/// Quarter turns clockwise as seen from above.
pub fn turned<T: Copy + std::ops::Neg<Output = T>>([x, y, z]: [T; 3], quarters: u8) -> [T; 3] {
    match quarters % 4 {
        1 => [-z, y, x],
        2 => [-x, y, -z],
        3 => [z, y, -x],
        _ => [x, y, z],
    }
}

/// How places around one opening lie to those around another: turned about a cell's middle, then moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub from: Opening,
    pub to: Opening,
    pub quarters: u8,
    a: Cell,
    b: Cell,
}

impl Way {
    /// `quarters` must turn the run of `from` into that of `to`.
    pub fn new(from: Opening, to: Opening, quarters: u8) -> Way {
        let a = from.cell(from.lo, from.low, from.at);
        let along = turned(from.cell(1, 0, 0), quarters);
        // The first cell of the one is the first or the last of the other; if they are not equally wide, their middles meet.
        let spare = to.width() - from.width();
        let first = if along.iter().sum::<i32>() > 0 { to.lo + spare.div_euclid(2) } else { to.hi - spare.div_euclid(2) };
        Way { from, to, quarters: quarters % 4, a, b: to.cell(first, to.low, to.at) }
    }

    pub fn cell(&self, c: Cell) -> Cell {
        let d = turned([c[0] - self.a[0], c[1] - self.a[1], c[2] - self.a[2]], self.quarters);
        [self.b[0] + d[0], self.b[1] + d[1], self.b[2] + d[2]]
    }

    /// The cell on this side that shows `c` of the other.
    pub fn back(&self, c: Cell) -> Cell {
        let d = turned([c[0] - self.b[0], c[1] - self.b[1], c[2] - self.b[2]], 4 - self.quarters);
        [self.a[0] + d[0], self.a[1] + d[1], self.a[2] + d[2]]
    }

    pub fn point(&self, p: Point) -> Point {
        shift(p, self.a, self.b, self.quarters)
    }

    pub fn point_back(&self, p: Point) -> Point {
        shift(p, self.b, self.a, 4 - self.quarters)
    }

    pub fn yaw(&self, yaw: f32) -> f32 {
        wrap(yaw + 90.0 * f32::from(self.quarters))
    }

    pub fn yaw_back(&self, yaw: f32) -> f32 {
        wrap(yaw - 90.0 * f32::from(self.quarters))
    }
}

fn wrap(yaw: f32) -> f32 {
    (yaw + 180.0).rem_euclid(360.0) - 180.0
}

fn shift(p: Point, a: Cell, b: Cell, quarters: u8) -> Point {
    let mid = |c: Cell| [f64::from(c[0]) + 0.5, f64::from(c[1]), f64::from(c[2]) + 0.5];
    let (a, b) = (mid(a), mid(b));
    let d = turned([p[0] - a[0], p[1] - a[1], p[2] - a[2]], quarters);
    [b[0] + d[0], b[1] + d[1], b[2] + d[2]]
}

/// The turn for two openings whose fronts face these ways (0 south, 1 west, 2 north, 3 east, as yaw goes): in at the front
/// of the first is out at the front of the second.
pub fn quarters_between(front_a: u8, front_b: u8) -> u8 {
    (front_b + 4 - (front_a + 2) % 4) % 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door(along: Along, at: i32, lo: i32, low: i32) -> Opening {
        Opening { dim: 0, along, at, lo, hi: lo + 1, low, high: low + 2 }
    }

    #[test]
    fn there_and_back() {
        for q in 0..4u8 {
            let (a, b) = (door(Along::X, 5, 10, 64), door(if q % 2 == 0 { Along::X } else { Along::Z }, -7, 100, 30));
            let way = Way::new(a, b, q);
            for c in a.cells() {
                assert!(b.has(way.cell(c)), "{q} {c:?} {:?}", way.cell(c));
                assert_eq!(way.back(way.cell(c)), c);
            }
            let p = [10.3, 64.0, 6.9];
            let back = way.point_back(way.point(p));
            assert!((0..3).all(|i| (back[i] - p[i]).abs() < 1e-9));
            // The other way is the same turn undone.
            let home = Way::new(b, a, 4 - q);
            assert_eq!(home.cell(way.cell([3, 60, -4])), [3, 60, -4]);
            // A point lies in the cell that its cell becomes.
            let there = way.point(p).map(|v| v.floor() as i32);
            assert_eq!(there, way.cell([10, 64, 6]));
        }
    }

    #[test]
    fn in_at_the_front_and_out_at_the_front() {
        // Both face south: who walks north into the first comes out walking south.
        let q = quarters_between(0, 0);
        assert_eq!(q, 2);
        assert_eq!(turned([0, 0, -1], q), [0, 0, 1]);
        // The first faces south, the second east.
        assert_eq!(turned([0, 0, -1], quarters_between(0, 3)), [1, 0, 0]);
        assert_eq!(turned([0, 0, -1], quarters_between(0, 1)), [-1, 0, 0]);
    }

    #[test]
    fn going_through() {
        let o = door(Along::X, 5, 10, 64);
        assert!(o.crossed([11.0, 64.0, 5.2], [11.0, 64.0, 5.7]));
        assert!(!o.crossed([11.0, 64.0, 5.2], [11.0, 64.0, 5.4]));
        assert!(!o.crossed([9.0, 64.0, 5.2], [9.0, 64.0, 5.7]));
        assert!(!o.crossed([11.0, 68.0, 5.2], [11.0, 68.0, 5.7]));
        // Who stops right in the middle goes through once, whichever side they come from.
        let (south, middle, north) = ([11.0, 64.0, 5.7], [11.0, 64.0, 5.5], [11.0, 64.0, 5.3]);
        for (from, to) in [(south, north), (north, south)] {
            let once = [(from, middle), (middle, to)].into_iter().filter(|(a, b)| o.crossed(*a, *b)).count();
            assert_eq!(once, 1);
            assert!(!o.crossed(o.past(from, middle), to));
        }
        // The game's own portals put people right there.
        assert!(o.between(middle) && !o.between(o.past(south, middle)) && !o.between([20.0, 64.0, 5.5]));
        // The game asks for whoever touches the portal, with their feet still before it, or below or above.
        assert!(o.beside([10, 64, 6]) && o.beside([9, 62, 4]) && !o.beside([10, 64, 7]) && !o.beside([13, 64, 5]));
    }

    #[test]
    fn finds_a_doorway() {
        let o = door(Along::Z, 3, 10, 64);
        let free = |c: Cell| !(c[0] == 3) || o.has(c);
        assert_eq!(Opening::find(0, [3, 65, 11], Along::Z, 9, &free), Some(o));
        assert_eq!(Opening::find(0, [3, 65, 11], Along::X, 9, &free), None);
        assert_eq!(Opening::find(0, [3, 70, 11], Along::Z, 9, &free), None);
    }
}
