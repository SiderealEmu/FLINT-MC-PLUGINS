//! Which way lava goes. It always goes on at the lowest place it can reach next, so it finds the valleys by itself,
//! fills hollows until it runs over, and goes round what is too high for it: a hill, or a wall somebody built.

use crate::rng::Rng;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    /// Rock and earth, and what players built of stone.
    Solid,
    Water,
    /// Lava that was there before.
    Lava,
    /// Lava may not go here.
    Kept,
}

/// The ground at one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    /// Its highest block that carries lava, or is water.
    pub y: i32,
    pub top: Top,
}

/// What the lava runs over. None where nothing is known: there it ends.
pub trait Ground {
    /// Whether the land round a place is there to be looked at. If not, the lava waits.
    fn ready(&mut self, _x: i32, _z: i32) -> bool {
        true
    }
    fn at(&mut self, x: i32, z: i32) -> Option<Column>;
}

/// Lava comes to a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spill {
    pub x: i32,
    pub z: i32,
    /// From here up to there it is lava now.
    pub from: i32,
    pub to: i32,
    /// It came to water: it is rock at once.
    pub quenched: bool,
    /// The place was lava already, or is above such: when all is over it is air again.
    pub lake: bool,
}

/// It fills no hollow deeper than this. (One in which it finds no way out would take all there is.)
const DEEPEST: i32 = 7;
/// So far it builds land out into water.
const SHALLOWS: u8 = 9;
/// Places it looks at in one go at most, also when nothing comes of them.
const LOOKS: usize = 600;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Next {
    key: i64,
    order: u32,
    x: i32,
    z: i32,
    /// How high it was where it comes from, and how high this place is.
    y: i32,
    to: i32,
    wet: u8,
}

/// A place it went over: how high the lava stands there.
struct Bed {
    x: i32,
    z: i32,
    level: i32,
    floor: i32,
    lake: bool,
    wet: bool,
}

pub struct Flow {
    next: BinaryHeap<Reverse<Next>>,
    seen: HashSet<(i32, i32)>,
    beds: Vec<Bed>,
    /// Where it can still branch off once this stream has come to its end: at its reach or in the sea.
    spare: Vec<Next>,
    /// This stream has come to its end.
    ends: bool,
    /// This stream ran into an earlier one, so it does not fill any hollows.
    joined: bool,
    /// Where the earlier ones are, and how high.
    laid: HashMap<(i32, i32), i32>,
    source: (i32, i32),
    reach: i32,
    /// How many blocks of lava are left.
    pub left: i32,
    order: u32,
    /// How wide it is, besides the way itself.
    width: f64,
}

impl Flow {
    pub fn new(source: (i32, i32), reach: i32, amount: i32, width: f64) -> Flow {
        let mut f = Flow { next: BinaryHeap::new(), seen: HashSet::new(), beds: Vec::new(), spare: Vec::new(), ends: false, joined: false, laid: HashMap::new(), source, reach, left: amount, order: 0, width };
        f.next.push(Reverse(Next { key: i64::MIN, order: 0, x: source.0, z: source.1, y: i32::MAX, to: i32::MAX, wet: 0 }));
        f.seen.insert(source);
        f
    }

    pub fn over(&self) -> bool {
        self.left <= 0 || self.next.is_empty() && self.spare.is_empty()
    }

    /// The lowest place it has come to so far.
    pub fn head(&self) -> Option<(i32, i32, i32)> {
        self.beds.last().map(|b| (b.x, b.level, b.z))
    }

    /// Goes on by about so many places.
    pub fn go(&mut self, ground: &mut impl Ground, places: usize, rng: &mut Rng) -> Vec<Spill> {
        let mut out = Vec::new();
        let mut looks = 0;
        while out.len() < places && looks < LOOKS && self.left > 0 {
            looks += 1;
            if self.ends || self.next.is_empty() {
                self.branch();
            }
            let Some(Reverse(n)) = self.next.pop() else { break };
            if !ground.ready(n.x, n.z) {
                self.next.push(Reverse(n));
                break;
            }
            let Some(c) = ground.at(n.x, n.z) else { continue };
            let wet = match c.top {
                Top::Kept => continue,
                Top::Water => n.wet + 1,
                _ => 0,
            };
            if wet > SHALLOWS {
                self.ends = true;
                continue;
            }
            if self.source == (n.x, n.z) || c.y <= n.y {
                self.spread(ground, &n, c, wet, &mut out, rng);
            } else if self.rise(c.y, &mut out) {
                // What was lower is full now, and it runs over here.
                self.spread(ground, &n, c, wet, &mut out, rng);
            }
        }
        out
    }

    /// Another stream begins, beside this one, as high up as it can.
    fn branch(&mut self) {
        self.laid.extend(self.beds.drain(..).map(|b| ((b.x, b.z), b.level)));
        self.spare.extend(self.next.drain().map(|n| n.0).filter(|n| n.to <= n.y));
        (self.ends, self.joined) = (false, false);
        if let Some(i) = (0..self.spare.len()).max_by_key(|&i| (self.spare[i].to, Reverse(self.spare[i].order))) {
            self.next.push(Reverse(self.spare.swap_remove(i)));
        }
    }

    /// The hollow it stands in fills up to `y`. False: it is too deep.
    fn rise(&mut self, y: i32, out: &mut Vec<Spill>) -> bool {
        let from = self.beds.iter().rposition(|b| b.level >= y).map_or(0, |i| i + 1);
        let Some(&Bed { level: low, floor, lake, wet, .. }) = self.beds.last() else { return true };
        // (A crater may be as deep as it is, and a sea does not fill.)
        if self.joined || wet || !lake && y - floor > DEEPEST {
            return false;
        }
        for b in &mut self.beds[from..] {
            if !b.wet && b.level < y && b.level >= low - 1 {
                out.push(Spill { x: b.x, z: b.z, from: b.level + 1, to: y, quenched: false, lake: b.lake });
                self.left -= if b.lake { 0 } else { y - b.level };
                b.level = y;
            }
        }
        true
    }

    fn spread(&mut self, ground: &mut impl Ground, n: &Next, c: Column, wet: u8, out: &mut Vec<Spill>, rng: &mut Rng) {
        self.lay(n.x, n.z, c, out);
        // Beside the way itself, as far as the ground is about as high.
        let r = if wet > 0 || c.top == Top::Lava { 0.0 } else { self.width * rng.within(0.4, 1.1) };
        let k = r.ceil() as i32;
        for dx in -k..=k {
            for dz in -k..=k {
                let at = (n.x + dx, n.z + dz);
                if (dx, dz) == (0, 0) || ((dx * dx + dz * dz) as f64) > r * r || self.seen.contains(&at) {
                    continue;
                }
                if let Some(s) = ground.at(at.0, at.1).filter(|s| s.top == Top::Solid && (c.y - 2..=c.y + 1).contains(&s.y)) {
                    self.seen.insert(at);
                    self.lay(at.0, at.1, s, out);
                    // (On what is higher it lies, but it does not go on from there: it would climb out of the valley.)
                    if s.y <= c.y {
                        self.beside(ground, at.0, at.1, s.y, 0, rng);
                    }
                }
            }
        }
        self.beside(ground, n.x, n.z, c.y, wet, rng);
    }

    fn lay(&mut self, x: i32, z: i32, c: Column, out: &mut Vec<Spill>) {
        let lake = c.top == Top::Lava;
        let quenched = c.top == Top::Water;
        if !lake {
            out.push(Spill { x, z, from: c.y, to: c.y, quenched, lake });
            self.left -= 1;
        }
        self.beds.push(Bed { x, z, level: c.y, floor: c.y, lake, wet: quenched });
    }

    fn beside(&mut self, ground: &mut impl Ground, x: i32, z: i32, y: i32, wet: u8, rng: &mut Rng) {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let at = (x + dx, z + dz);
            let (ox, oz) = (at.0 - self.source.0, at.1 - self.source.1);
            if ox * ox + oz * oz > self.reach * self.reach {
                self.ends = true;
                continue;
            }
            if !self.seen.insert(at) {
                self.joined |= self.laid.get(&at).is_some_and(|&level| level <= y);
                continue;
            }
            let Some(c) = ground.at(at.0, at.1) else { continue };
            self.order += 1;
            // On level ground it takes its time to grow wide, and it does not like the water.
            let key = c.y as i64 * 16 + rng.below(14) as i64 + (self.order / 160) as i64 + wet as i64 * 10;
            self.next.push(Reverse(Next { key, order: self.order, x: at.0, z: at.1, y, to: c.y, wet }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Hill<F: Fn(i32, i32) -> Column>(F);

    impl<F: Fn(i32, i32) -> Column> Ground for Hill<F> {
        fn at(&mut self, x: i32, z: i32) -> Option<Column> {
            Some((self.0)(x, z))
        }
    }

    fn solid(y: i32) -> Column {
        Column { y, top: Top::Solid }
    }

    fn run(f: &mut Flow, g: &mut impl Ground) -> Vec<Spill> {
        let mut rng = Rng::new(7);
        let mut all = Vec::new();
        for _ in 0..4000 {
            all.extend(f.go(g, 10, &mut rng));
            if f.over() {
                break;
            }
        }
        all
    }

    #[test]
    fn it_runs_down_the_valley() {
        // A slope to the east with a valley along z = 0.
        let mut g = Hill(|x, z| solid(200 - x + z.abs()));
        let mut f = Flow::new((0, 0), 100, 700, 1.5);
        let all = run(&mut f, &mut g);
        assert!(all.iter().map(|s| s.x).max().unwrap() > 80, "it gets far");
        assert!(all.iter().all(|s| s.z.abs() < 8), "and stays in the valley");
    }

    #[test]
    fn it_ends_at_its_reach_and_when_it_is_used_up() {
        let mut g = Hill(|x, _| solid(200 - x));
        let mut f = Flow::new((0, 0), 30, 1_000_000, 1.0);
        let all = run(&mut f, &mut g);
        assert!(f.next.is_empty() && all.iter().all(|s| s.x * s.x + s.z * s.z <= 34 * 34));
        let mut f = Flow::new((0, 0), 300, 50, 1.0);
        let n: i32 = run(&mut f, &mut g).iter().map(|s| s.to - s.from + 1).sum();
        assert!(f.over() && (50..80).contains(&n), "{n}");
    }

    #[test]
    fn a_crater_runs_over_at_its_lowest_side() {
        // A lake of lava, a rim 3 higher that is only 1 higher in the east, and a slope outside.
        let mut g = Hill(|x, z| {
            let r = ((x * x + z * z) as f64).sqrt();
            if r < 6.0 {
                Column { y: 100, top: Top::Lava }
            } else if r < 8.0 {
                solid(if x > 0 && z.abs() < 2 { 101 } else { 103 })
            } else {
                solid(108 - r as i32)
            }
        });
        let mut f = Flow::new((0, 0), 80, 300, 1.0);
        let all = run(&mut f, &mut g);
        let lake: Vec<_> = all.iter().filter(|s| s.lake).collect();
        assert!(!lake.is_empty() && lake.iter().all(|s| (s.from, s.to) == (101, 101)));
        let out: Vec<_> = all.iter().filter(|s| s.x * s.x + s.z * s.z > 100).collect();
        assert!(!out.is_empty() && out.iter().filter(|s| s.x > 0).count() * 10 > out.len() * 9);
    }

    #[test]
    fn a_wall_holds_it_until_it_is_full() {
        let mut g = Hill(|x, z| if x == 20 && z.abs() < 40 { solid(70) } else { solid(if x < 20 { 64 + (z.abs() - 6).max(0) } else { 60 }) });
        let mut f = Flow::new((0, 0), 60, 400, 1.0);
        assert!(run(&mut f, &mut g).iter().all(|s| s.x < 20), "too little to run over");
        // And what may not be touched is not, however much there is.
        let mut g = Hill(|x, _| Column { y: 64, top: if x > 5 { Top::Kept } else { Top::Solid } });
        let mut f = Flow::new((0, 0), 60, 3000, 2.0);
        assert!(run(&mut f, &mut g).iter().all(|s| s.x <= 5));
    }

    #[test]
    fn it_builds_a_little_land_out_into_the_sea() {
        let mut g = Hill(|x, _| if x > 10 { Column { y: 62, top: Top::Water } } else { solid(74 - x) });
        let mut f = Flow::new((0, 0), 100, 5000, 1.0);
        let all = run(&mut f, &mut g);
        let far = all.iter().filter(|s| s.quenched).map(|s| s.x).max().unwrap();
        assert!(all.iter().all(|s| s.quenched == (s.x > 10)) && (14..=20).contains(&far), "{far}");
    }
}
