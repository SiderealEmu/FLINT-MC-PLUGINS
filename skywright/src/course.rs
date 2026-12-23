//! Ships that fly a round by themselves: other plugins cast them off with a course
//! (`skywright:cast_off`), and she keeps to it until somebody takes her helm.
//!
//! A course is a round of places for the helm. She makes for one after the other, always
//! nose first, slows down for those where she stops, and lies there the way she was built.
//! Her crew looks after the fires, so a course uses no fuel. How she moves is worked out
//! from the places alone and not from her weight and lift, so that she comes back to the
//! same pier for years.

use crate::flight::{Motion, Used};
use crate::hull::Cell;
use flint_plugin::prelude::Dimension;

/// Blocks a tick between stops.
const CRUISE: f64 = 0.18;
/// How much of the difference to the speed she wants she makes up in a tick.
const EASE: f64 = 0.08;
/// Speed for each block that is left to a stop.
const SLOWING: f64 = 0.016;
/// Degrees she turns in a tick, at most.
const TURN: f64 = 0.6;
/// How near she passes a place without a stop.
const PASS: f64 = 6.0;
/// How fast she climbs over what stands in her way.
pub const OVER: f64 = 0.12;
/// Ticks she stays up after the last thing in her way.
const STAY_UP: u32 = 100;
/// Ticks without a way on before she makes for the next place instead.
const PATIENCE: u32 = 300;
/// How often she sinks onto something in one leg before she gives that place up.
const TRIES: u32 = 4;
/// Most places in a course.
const MOST: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub to: [f64; 3],
    /// Ticks she stops there.
    pub wait: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub legs: Vec<Leg>,
    /// The place she makes for.
    pub next: usize,
    waited: u32,
    /// Ticks left before she sinks back to her course's height.
    high: u32,
    stuck: u32,
    /// How often something has been in her way on this leg.
    met: u32,
}

impl Course {
    pub fn new(legs: Vec<Leg>) -> Option<Course> {
        let fine = (1..=MOST).contains(&legs.len()) && legs.iter().all(|l| l.to.iter().all(|v| v.is_finite()));
        fine.then_some(Course { legs, next: 0, waited: 0, high: 0, stuck: 0, met: 0 })
    }

    fn go_on(&mut self) {
        self.next = (self.next + 1) % self.legs.len();
        self.waited = 0;
        self.stuck = 0;
        self.met = 0;
    }

    /// Where she would like to be a tick after `m`, `ahead` being the way her helm looks.
    pub fn step(&mut self, m: &Motion, ahead: [f64; 2]) -> Motion {
        let leg = self.legs[self.next];
        let d: [f64; 3] = std::array::from_fn(|i| leg.to[i] - m.pos[i]);
        let flat = d[0].hypot(d[2]);
        let far = flat.hypot(d[1]);
        let mut to = *m;
        if leg.wait > 0 && far < 0.05 {
            to.pos = leg.to;
            to.vel = [0.0; 3];
            to.spin = (-half(m.yaw)).clamp(-TURN, TURN);
            to.yaw = (m.yaw + to.spin).rem_euclid(360.0);
            self.waited += 1;
            if self.waited > leg.wait {
                self.go_on();
            }
            return to;
        }
        // Over a hill she is as near as she can be when she is above it.
        if leg.wait == 0 && flat < PASS && (d[1].abs() < PASS || self.met > 0) {
            self.go_on();
        }
        let fast = if leg.wait > 0 { (flat * SLOWING).min(CRUISE) } else { CRUISE };
        // The last hand's breadth to a stop is not worth a minute of creeping.
        let fast = fast.max(0.01).min(flat);
        let way = if flat > 1e-6 { [d[0] / flat, d[2] / flat] } else { [0.0; 2] };
        let up = if self.high > 0 {
            self.high -= 1;
            0.0
        } else {
            (d[1] * 0.03).clamp(-OVER, OVER) + d[1].signum() * d[1].abs().min(0.01)
        };
        let ease = if leg.wait > 0 && flat < 1.0 { 1.0 } else { EASE };
        for (v, want) in to.vel.iter_mut().zip([way[0] * fast, up, way[1] * fast]) {
            *v += (want - *v) * ease;
        }
        // Nose first, but at a stop she lies as she was built.
        let wanted = if leg.wait > 0 && flat < 14.0 { 0.0 } else if flat > 1e-6 { heading(ahead, way) } else { m.yaw };
        let turn = half(wanted - m.yaw);
        to.spin += (turn.clamp(-TURN, TURN) * (turn.abs() / 10.0).clamp(0.1, 1.0) - to.spin) * 0.15;
        for a in 0..3 {
            to.pos[a] += to.vel[a];
        }
        to.yaw = (m.yaw + to.spin).rem_euclid(360.0);
        to
    }

    /// Something is in the way: where she climbs to, to get over it. `None`: she has tried
    /// for long enough and makes for the next place.
    pub fn over(&mut self, m: &Motion) -> Option<Motion> {
        if self.high == 0 {
            self.met += 1;
        }
        self.high = STAY_UP;
        self.stuck += 1;
        if self.stuck > PATIENCE || self.met > TRIES {
            self.go_on();
            return None;
        }
        Some(Motion { pos: [m.pos[0], m.pos[1] + OVER, m.pos[2]], vel: [0.0; 3], spin: 0.0, ..*m })
    }

    /// She got on.
    pub fn moved(&mut self) {
        self.stuck = self.stuck.saturating_sub(1);
    }

    /// What it looks like she burns: her fires glow and her screws turn while she is under
    /// way.
    pub fn used(&self) -> Used {
        if self.waited > 0 { Used { heat: 0.3, drive: 0.0 } } else { Used { heat: 0.5, drive: 0.6 } }
    }

    pub fn write(&self) -> String {
        let legs: Vec<String> = self.legs.iter().map(|l| format!("{} {} {} {}", l.to[0], l.to[1], l.to[2], l.wait)).collect();
        format!("{};{}", self.next, legs.join(";"))
    }

    pub fn read(s: &str) -> Option<Course> {
        let (next, legs) = s.split_once(';')?;
        let mut c = Course::new(legs.split(';').map(leg).collect::<Option<Vec<Leg>>>()?)?;
        c.next = next.parse::<usize>().ok()? % c.legs.len();
        Some(c)
    }
}

/// `x y z ticks`.
fn leg(s: &str) -> Option<Leg> {
    let w: Vec<&str> = s.split_whitespace().collect();
    let [x, y, z, wait] = w[..] else { return None };
    Some(Leg { to: [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?], wait: wait.parse().ok()? })
}

/// An angle as the short way round: -180 to 180.
fn half(a: f64) -> f64 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

/// How far she has to be turned for `ahead` to point along `way`.
fn heading(ahead: [f64; 2], way: [f64; 2]) -> f64 {
    let (dot, cross) = (ahead[0] * way[0] + ahead[1] * way[1], ahead[0] * way[1] - ahead[1] * way[0]);
    cross.atan2(dot).to_degrees()
}

/// What another plugin asks for with `skywright:cast_off`.
#[derive(Debug, PartialEq)]
pub struct Order {
    pub dimension: i64,
    pub helm: Cell,
    pub name: String,
    pub fuel: f64,
    pub course: Option<Course>,
}

/// Reads the message (its lines are in the README).
pub fn order(s: &str) -> Option<Order> {
    let mut o = Order { dimension: 0, helm: [0; 3], name: String::new(), fuel: 0.0, course: None };
    let (mut ship, mut legs) = (false, Vec::new());
    for l in s.lines() {
        let (what, rest) = l.split_once(' ')?;
        match what {
            "ship" => {
                let n: Vec<i64> = rest.split_whitespace().map(|w| w.parse().ok()).collect::<Option<_>>()?;
                let [d, x, y, z] = n[..] else { return None };
                (o.dimension, o.helm, ship) = (d, [x as i32, y as i32, z as i32], true);
            }
            "name" => o.name = rest.chars().filter(|c| *c != '§' && !c.is_control()).take(32).collect(),
            "fuel" => o.fuel = rest.trim().parse().ok().filter(|f: &f64| f.is_finite() && *f >= 0.0)?,
            "go" => legs.push(leg(rest)?),
            _ => return None,
        }
    }
    if !legs.is_empty() {
        o.course = Some(Course::new(legs)?);
    }
    ship.then_some(o)
}

/// For messages: the dimension a number stands for.
pub fn dimension(o: &Order) -> Dimension {
    crate::world::dimension(o.dimension)
}

/// The way she looks ahead now, for a helm that looked `ahead` as she was launched.
#[cfg(test)]
fn nose(ahead: [f64; 2], yaw: f64) -> [f64; 2] {
    crate::flight::turned(ahead, yaw)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A round of 45 blocks that touches the pier, as Landmarks' mast has it.
    fn round() -> Course {
        let mut legs = vec![Leg { to: [0.5, 100.5, 0.5], wait: 200 }];
        for k in 1..16 {
            let a = k as f64 / 16.0 * std::f64::consts::TAU;
            legs.push(Leg { to: [0.5 - 45.0 + 45.0 * a.cos(), 100.5, 0.5 - 45.0 * a.sin()], wait: 0 });
        }
        Course::new(legs).unwrap()
    }

    #[test]
    fn she_comes_back_to_her_pier_square_and_nose_first() {
        let mut c = round();
        let ahead = [0.0, -1.0];
        let mut m = Motion { pos: [0.5, 100.5, 0.5], yaw: 0.0, vel: [0.0; 3], spin: 0.0 };
        let (mut stops, mut worst, mut waiting, mut last_stop, mut longest) = (0, 1.0f64, false, 0, 0);
        for t in 0..20_000 {
            let was = m;
            m = c.step(&m, ahead);
            let v = [m.pos[0] - was.pos[0], m.pos[2] - was.pos[2]];
            let speed = v[0].hypot(v[1]);
            assert!(speed <= CRUISE + 1e-6, "{speed}");
            if speed > 0.15 {
                let n = nose(ahead, m.yaw);
                worst = worst.min((v[0] * n[0] + v[1] * n[1]) / speed);
            }
            let now = m.pos == c.legs[0].to;
            if now && !waiting {
                stops += 1;
                longest = longest.max(t - last_stop);
                last_stop = t;
            }
            if waiting && !now {
                assert!(half(m.yaw).abs() < 1.0, "{}", m.yaw);
            }
            waiting = now;
        }
        assert!(stops >= 6, "{stops} stops");
        assert!(worst > 0.7, "she slides sideways: {worst}");
        assert!(longest < 3_500, "{longest}");
    }

    #[test]
    fn she_climbs_over_what_is_in_the_way_and_sinks_back() {
        let mut c = Course::new(vec![Leg { to: [0.0, 100.0, 0.0], wait: 0 }, Leg { to: [100.0, 100.0, 0.0], wait: 0 }]).unwrap();
        let mut m = Motion { pos: [0.0, 100.0, 0.0], yaw: 0.0, vel: [0.0; 3], spin: 0.0 };
        let wall = |m: &Motion| (40.0..45.0).contains(&m.pos[0]) && m.pos[1] < 110.0;
        let (mut top, mut there) = (0.0f64, false);
        for _ in 0..3_000 {
            let to = c.step(&m, [1.0, 0.0]);
            m = if wall(&to) { c.over(&m).unwrap_or(m) } else { c.moved(); to };
            top = top.max(m.pos[1]);
            there |= m.pos[0] > 90.0 && (m.pos[1] - 100.0).abs() < 1.0;
        }
        assert!(top > 109.0 && top < 113.0, "{top}");
        assert!(there);
    }

    #[test]
    fn a_stop_that_somebody_built_on_is_given_up() {
        let mut c = Course::new(vec![Leg { to: [0.0, 70.0, 0.0], wait: 20 }, Leg { to: [80.0, 100.0, 0.0], wait: 0 }]).unwrap();
        let mut m = Motion { pos: [80.0, 100.0, 0.0], yaw: 0.0, vel: [0.0; 3], spin: 0.0 };
        let mut turns = 0;
        for _ in 0..12_000 {
            let was = c.next;
            let to = c.step(&m, [1.0, 0.0]);
            m = if to.pos[1] < 80.0 { c.over(&m).unwrap_or(m) } else { c.moved(); to };
            turns += (c.next != was) as u32;
        }
        assert!(turns >= 4, "{turns}");
    }

    #[test]
    fn orders_and_courses_read_back() {
        let o = order("ship 0 10 90 -4\nname Old §cAlbatross\nfuel 900\ngo 10.5 90.5 -3.5 400\ngo 30 90 -3 0").unwrap();
        assert_eq!((o.helm, o.name.as_str(), o.fuel), ([10, 90, -4], "Old cAlbatross", 900.0));
        let c = o.course.unwrap();
        assert_eq!(c.legs.len(), 2);
        assert_eq!(Course::read(&c.write()), Some(c));
        assert_eq!(order("name x"), None);
        assert_eq!(order("ship 0 1 2 3\ngo 1 2"), None);
        assert_eq!(Course::read("0;"), None);
    }
}
