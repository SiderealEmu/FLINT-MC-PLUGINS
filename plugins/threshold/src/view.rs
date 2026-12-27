//! What is seen through a gate: which places behind it are to look like something else, and like what.

use crate::gate::{Cell, Point, Way};

/// A block state by its number in `land::Names`.
pub type State = u16;
pub const AIR: State = 0;

/// The two worlds as the view asks for them.
pub trait Sides {
    /// The real block on the viewer's side. None: not known, so leave it.
    fn here(&mut self, c: Cell) -> Option<State>;
    /// The block on the other side, turned as it is to be shown.
    fn there(&mut self, c: Cell) -> Option<State>;
    /// Whether one sees past or through it.
    fn clear(&self, s: State) -> bool;
}

pub struct Limits {
    /// How many blocks behind the gate are shown.
    pub depth: i32,
    /// How many places are looked at at most: the depth gives way.
    pub places: usize,
    pub lowest: i32,
    pub highest: i32,
    /// Stands at the far end where nothing else does, if the sky there is another one.
    pub veil: Option<State>,
}

#[derive(Default, Debug)]
pub struct View {
    /// The places that look different, sorted.
    pub shown: Vec<(Cell, State)>,
    /// Empty places in sight, a few blocks apart: where light can stand.
    pub airy: Vec<Cell>,
    pub depth: i32,
}

/// The frame hides so much more than the opening shows: what comes into sight with the next step is there already.
const SPARE: f64 = 0.45;
/// Eyes nearer to the opening than this see as from here.
const NEAREST: f64 = 0.12;
/// From close by one sees half the world, but what lies this far to the side is not worth drawing.
const SIDEWAYS: f64 = 2.0;
const UPWARDS: f64 = 1.5;

/// The cone of what eyes see through an opening, in the opening's own directions.
pub struct Cone {
    eye: [f64; 3],
    lo: [f64; 2],
    hi: [f64; 2],
    /// From the eyes to the near and the far side of the opening.
    near: f64,
    far: f64,
    /// Which way is behind: 1 or -1 across.
    pub behind: i32,
}

impl Cone {
    pub fn new(way: &Way, eye: Point) -> Cone {
        let (o, e) = (way.from, way.from.own(eye));
        let off = e[2] - (f64::from(o.at) + 0.5);
        Cone {
            eye: e,
            lo: [f64::from(o.lo), f64::from(o.low)],
            hi: [f64::from(o.hi + 1), f64::from(o.high + 1)],
            near: off.abs() - 0.5,
            far: (off.abs() + 0.5).max(NEAREST),
            behind: if off > 0.0 { -1 } else { 1 },
        }
    }

    /// What is seen of axis `i` at a distance, with the opening made `more` wider.
    fn at(&self, i: usize, t: f64, more: f64) -> (f64, f64) {
        let e = self.eye[i];
        let edge = |d: f64| (e + (self.lo[i] - more - e) * t / d, e + (self.hi[i] + more - e) * t / d);
        let (mut a, mut b) = edge(self.far);
        if self.near > NEAREST {
            let n = edge(self.near);
            (a, b) = (a.max(n.0), b.min(n.1));
        }
        let most = 2.0 + t * if i == 0 { SIDEWAYS } else { UPWARDS };
        (a.max(e - most), b.min(e + most))
    }

    /// The cells of layer `j` (1: right behind the opening) along one axis.
    fn cells(&self, i: usize, j: i32) -> (i32, i32) {
        // (The layer's near and far side.)
        let (t0, t1) = (self.far + f64::from(j - 1), self.far + f64::from(j));
        let span = |more: f64| {
            let (a, b) = (self.at(i, t0, more), self.at(i, t1, more));
            ((a.0.min(b.0)).floor() as i32, (a.1.max(b.1)).ceil() as i32 - 1)
        };
        let (lo, hi) = span(0.0);
        // More of them, but only those that the frame covers wholly.
        let (wide_lo, wide_hi) = span(SPARE);
        let cover = self.at(i, t0, 1.0);
        let lo = wide_lo.max(cover.0.ceil() as i32).min(lo);
        let hi = wide_hi.min(cover.1.floor() as i32 - 1).max(hi);
        (lo, hi)
    }

    /// Whether a point behind the opening is in sight.
    pub fn sees(&self, way: &Way, p: Point) -> bool {
        self.nearly_sees(way, p, 0.3)
    }

    /// The same with the opening made `more` wider.
    pub fn nearly_sees(&self, way: &Way, p: Point, more: f64) -> bool {
        let p = way.from.own(p);
        let j = (p[2] - f64::from(way.from.at) - 0.5) * f64::from(self.behind) - 0.5;
        if j < 0.0 {
            return false;
        }
        let t = self.far + j;
        (0..2).all(|i| {
            let (a, b) = self.at(i, t, more);
            (a..=b).contains(&p[i])
        })
    }
}

pub fn look(way: &Way, eye: Point, limits: &Limits, sides: &mut dyn Sides) -> View {
    let (o, cone) = (way.from, Cone::new(way, eye));
    let mut layers: Vec<[i32; 4]> = Vec::new();
    for j in 1..=limits.depth {
        let (u, v) = (cone.cells(0, j), cone.cells(1, j));
        // (Both worlds end somewhere, but only this one's end matters: nothing can be shown past it.)
        let l = [u.0, u.1, v.0.max(limits.lowest), v.1.min(limits.highest)];
        if l[1] < l[0] || l[3] < l[2] {
            break;
        }
        layers.push(l);
    }
    let mut view = View::default();
    // From the opening one layer after the other, through whatever can be seen through.
    let mut open: Vec<bool> = Vec::new();
    let mut before = [o.lo, o.hi, o.low, o.high];
    open.resize((o.width() * o.height()) as usize, true);
    let mut todo: Vec<(i32, i32)> = Vec::new();
    let mut looked_at = 0;
    let mut air: Vec<Cell> = Vec::new();
    for (j, l) in (1..).zip(&layers) {
        view.depth = j;
        let n = o.at + j * cone.behind;
        let wide = l[1] - l[0] + 1;
        let index = |u: i32, v: i32| ((v - l[2]) * wide + u - l[0]) as usize;
        let mut now = vec![false; (wide * (l[3] - l[2] + 1)) as usize];
        let mut met = vec![false; now.len()];
        todo.clear();
        let was = before[1] - before[0] + 1;
        for (i, _) in open.iter().enumerate().filter(|(_, o)| **o) {
            let (u, v) = (before[0] + i as i32 % was, before[2] + i as i32 / was);
            if (l[0]..=l[1]).contains(&u) && (l[2]..=l[3]).contains(&v) {
                met[index(u, v)] = true;
                todo.push((u, v));
            }
        }
        air.clear();
        while let Some((u, v)) = todo.pop() {
            let c = o.cell(u, v, n);
            let there = sides.there(way.cell(c));
            let state = there.unwrap_or(AIR);
            let clear = sides.clear(state);
            looked_at += 1;
            if state == AIR {
                air.push(c);
            } else if sides.here(c).is_some_and(|h| h != state) {
                view.shown.push((c, state));
            }
            if !clear {
                continue;
            }
            now[index(u, v)] = true;
            if state == AIR && u & 3 == 0 && v & 3 == 0 && j & 3 == 2 {
                view.airy.push(c);
            }
            for (a, b) in [(u - 1, v), (u + 1, v), (u, v - 1), (u, v + 1)] {
                if (l[0]..=l[1]).contains(&a) && (l[2]..=l[3]).contains(&b) && !std::mem::replace(&mut met[index(a, b)], true) {
                    todo.push((a, b));
                }
            }
        }
        // (The next layer is a little larger than what is open in this one. The depth gives way before it is too much.)
        let next = now.iter().filter(|o| **o).count();
        let last = j as usize == layers.len() || j > 4 && looked_at + next + next / 4 > limits.places;
        let empty = if last { limits.veil.unwrap_or(AIR) } else { AIR };
        for c in &air {
            if sides.here(*c).is_some_and(|h| h != empty) {
                view.shown.push((*c, empty));
            }
        }
        if last {
            break;
        }
        (open, before) = (now, *l);
    }
    view.shown.sort_unstable();
    view
}

/// What to tell a player who was shown `was` so that they see `now` (None: the real block again). Both are sorted.
pub fn changes(was: &[(Cell, State)], now: &[(Cell, State)]) -> Vec<(Cell, Option<State>)> {
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < was.len() || j < now.len() {
        let order = match (was.get(i), now.get(j)) {
            (Some(a), Some(b)) => a.0.cmp(&b.0),
            (Some(_), None) => std::cmp::Ordering::Less,
            _ => std::cmp::Ordering::Greater,
        };
        match order {
            std::cmp::Ordering::Less => {
                out.push((was[i].0, None));
                i += 1;
            }
            std::cmp::Ordering::Greater => {
                out.push((now[j].0, Some(now[j].1)));
                j += 1;
            }
            std::cmp::Ordering::Equal => {
                if was[i].1 != now[j].1 {
                    out.push((now[j].0, Some(now[j].1)));
                }
                i += 1;
                j += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::{Along, Opening};

    const STONE: State = 1;
    const GLASS: State = 2;

    struct Worlds<F: Fn(Cell) -> State, G: Fn(Cell) -> State>(F, G);

    impl<F: Fn(Cell) -> State, G: Fn(Cell) -> State> Sides for Worlds<F, G> {
        fn here(&mut self, c: Cell) -> Option<State> {
            Some((self.0)(c))
        }
        fn there(&mut self, c: Cell) -> Option<State> {
            Some((self.1)(c))
        }
        fn clear(&self, s: State) -> bool {
            s != STONE
        }
    }

    fn way() -> Way {
        let a = Opening { dim: 0, along: Along::X, at: 0, lo: 0, hi: 1, low: 0, high: 2 };
        Way::new(a, Opening { dim: 1, at: 1000, ..a }, 0)
    }

    fn limits(depth: i32) -> Limits {
        Limits { depth, places: 60000, lowest: -64, highest: 319, veil: None }
    }

    #[test]
    fn nothing_beside_the_frame_shows() {
        // Shown cells must lie behind the opening and the ring of blocks around it, from wherever one looks.
        let mut w = Worlds(|_| AIR, |_| GLASS);
        for eye in [[1.0, 1.6, 4.0], [3.5, 1.6, 2.0], [-4.0, 5.0, 3.0], [1.0, 1.6, 1.2], [1.0, 1.6, -6.0]] {
            let v = look(&way(), eye, &limits(16), &mut w);
            assert!(!v.shown.is_empty(), "{eye:?}");
            for (c, _) in &v.shown {
                for corner in 0..8 {
                    let p = [0, 1, 2].map(|i| f64::from(c[i] + (corner >> i & 1)));
                    // The frame hides what its near or its far face covers, as seen from the eye.
                    let hidden = |i: usize, lo: f64, hi: f64| {
                        let on = |face: f64| eye[i] + (p[i] - eye[i]) * (eye[2] - face) / (eye[2] - p[2]);
                        let (a, b) = (on(0.0), on(1.0));
                        a.max(b) >= lo - 0.01 && a.min(b) <= hi + 0.01
                    };
                    assert!(hidden(0, -1.0, 3.0) && hidden(1, -1.0, 4.0), "{eye:?} {c:?}");
                }
            }
        }
    }

    #[test]
    fn a_wall_ends_the_view() {
        let mut w = Worlds(|_| AIR, |c| if c[2] == 1000 - 3 { STONE } else { AIR });
        let v = look(&way(), [1.0, 1.6, 4.0], &limits(16), &mut w);
        assert!(v.shown.iter().all(|(c, s)| c[2] == -3 && *s == STONE));
        assert!(v.shown.len() >= 6);
    }

    #[test]
    fn real_blocks_in_the_way_vanish() {
        let mut w = Worlds(|_| STONE, |_| AIR);
        let v = look(&way(), [1.0, 1.6, 4.0], &limits(8), &mut w);
        assert!(v.shown.contains(&([0, 1, -1], AIR)));
        assert!(!v.airy.is_empty());
    }

    #[test]
    fn the_depth_gives_way() {
        let mut w = Worlds(|_| AIR, |_| GLASS);
        let v = look(&way(), [1.0, 1.6, 0.6], &Limits { places: 8000, ..limits(48) }, &mut w);
        assert!(v.depth > 4 && v.depth < 48);
        assert!(v.shown.len() <= 8000);
    }

    #[test]
    fn how_deep_one_sees() {
        // Out in the open, on flat ground.
        let ground = |c: Cell| if c[1] < 0 { STONE } else { AIR };
        for (away, least) in [(1.0, 20), (2.0, 30), (3.0, 45), (6.0, 64), (20.0, 64)] {
            let v = look(&way(), [1.0, 1.6, 1.0 + away], &Limits { places: 40000, ..limits(64) }, &mut Worlds(ground, ground));
            println!("{away}: {}", v.depth);
            assert!(v.depth >= least, "{away}: {}", v.depth);
        }
    }

    #[test]
    fn only_differences_are_told() {
        let was = [([0, 0, 0], 1), ([0, 0, 1], 1), ([0, 0, 2], 1)];
        let now = [([0, 0, 1], 1), ([0, 0, 2], 2), ([0, 0, 3], 1)];
        assert_eq!(changes(&was, &now), [([0, 0, 0], None), ([0, 0, 2], Some(2)), ([0, 0, 3], Some(1))]);
    }
}
