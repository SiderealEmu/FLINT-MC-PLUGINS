//! One ship at sea: where she is, whom she is after, and how she sails there.

use crate::hands::Sailor;
use crate::rng::Rng;
use crate::sail::{self, Flat};
use crate::ships::{Class, Plan, Role};
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Where a ship is, and which way she looks.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub dimension: Dimension,
    pub at: [f64; 3],
    pub yaw: f64,
}

impl Frame {
    /// A place aboard, in the world.
    pub fn place(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, z] = sail::turned([p[0], p[2]], self.yaw);
        [self.at[0] + x, self.at[1] + p[1], self.at[2] + z]
    }

    /// And back.
    pub fn aboard(&self, w: [f64; 3]) -> [f64; 3] {
        let [x, z] = sail::turned([w[0] - self.at[0], w[2] - self.at[2]], -self.yaw);
        [x, w[1] - self.at[1], z]
    }

    pub fn flat(&self) -> Flat {
        [self.at[0], self.at[2]]
    }

    pub fn of(structure: i32) -> Option<Frame> {
        let s = server::get_structure(structure)?;
        let v = s.turn.apply(Vec3::new(1.0, 0.0, 0.0));
        Some(Frame { dimension: s.at.dimension, at: [s.at.x, s.at.y, s.at.z], yaw: v.z.atan2(v.x).to_degrees() })
    }

    pub fn location(&self, w: [f64; 3]) -> Location {
        Location { yaw: self.yaw as f32 + 180.0, ..Location::in_dimension(self.dimension, w[0], w[1], w[2]) }
    }
}

/// Whom a ship fights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foe {
    /// Another ship with a crew, by her structure.
    Ship(i32),
    Player(i32),
}

/// What there is to aim at.
#[derive(Clone, Debug)]
pub struct Target {
    /// The middle of the ship at the height of the sea, or the player.
    pub at: [f64; 3],
    /// In blocks a tick.
    pub moves: Flat,
    /// The ship it is, or that the player is on.
    pub ship: Option<i32>,
    /// Who can be shot at, and where the middle of them is.
    pub people: Vec<(i32, [f64; 3])>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Sails,
    /// She is full of water, since then.
    Sinks(u64),
    /// Nobody of her crew is left, since then.
    Free(u64),
}

pub struct Vessel {
    /// Her structure.
    pub id: i32,
    pub class: &'static Class,
    pub name: String,
    pub plan: Rc<Plan>,
    pub crew: Vec<Sailor>,
    /// When each of her guns can fire again.
    pub guns: Vec<u64>,
    pub state: State,
    pub frame: Frame,
    /// In blocks a tick, and degrees a tick.
    pub moves: Flat,
    pub spin: f64,
    /// The block of the sea's top.
    pub sea: i32,
    pub born: u64,
    /// The crew comes aboard once she lies in the water.
    pub manned: bool,
    course: f64,
    turns: u64,
    pub foe: Option<Foe>,
    /// Since when.
    pub since: u64,
    /// The player she sails with, and until when.
    pub follows: Option<(i32, u64)>,
    /// How full of water she is, 0 to 1, her holes, and who holds her wheel.
    pub water: f64,
    pub holes: u32,
    pub pilot: Option<i32>,
    pub mends: u64,
    /// Since when nobody is near.
    pub alone: u64,
    /// The players who did her crew or her harm, by UUID, and those who did it to her foes.
    pub harmed_by: HashSet<String>,
    pub helped_by: HashSet<String>,
    /// Who has seen her, and whom she has hailed.
    pub seen_by: HashSet<i32>,
    /// The admiral has called up the dead.
    pub rallied: bool,
    pub wares: Vec<usize>,
    deep: HashMap<(i32, i32), bool>,
}

impl Vessel {
    #[allow(clippy::too_many_arguments)]
    pub fn new(id: i32, class: &'static Class, name: String, plan: Rc<Plan>, frame: Frame, sea: i32, now: u64, wares: Vec<usize>) -> Vessel {
        Vessel {
            id,
            class,
            name,
            guns: vec![now + 60; plan.guns.len()],
            plan,
            crew: Vec::new(),
            state: State::Sails,
            frame,
            moves: [0.0; 2],
            spin: 0.0,
            sea,
            born: now,
            manned: false,
            course: frame.yaw,
            turns: now + 900,
            foe: None,
            since: now,
            follows: None,
            water: 0.0,
            holes: 0,
            pilot: None,
            mends: 0,
            alone: now,
            harmed_by: HashSet::new(),
            helped_by: HashSet::new(),
            seen_by: HashSet::new(),
            rallied: false,
            wares,
            deep: HashMap::new(),
        }
    }

    /// Looks where she is now, `ticks` after the last time. False: she is gone.
    pub fn look(&mut self, ticks: f64) -> bool {
        let Some(f) = Frame::of(self.id) else { return false };
        // (Evened out, since she glides from place to place.)
        for (m, d) in self.moves.iter_mut().zip([f.at[0] - self.frame.at[0], f.at[2] - self.frame.at[2]]) {
            *m = *m * 0.6 + d / ticks * 0.4;
        }
        self.spin = self.spin * 0.5 + sail::norm(f.yaw - self.frame.yaw) / ticks * 0.5;
        self.frame = f;
        true
    }

    pub fn sails(&self) -> bool {
        self.state == State::Sails
    }

    pub fn distance(&self, l: &Location) -> f64 {
        if l.dimension == self.frame.dimension { sail::distance(self.frame.flat(), [l.x, l.z]) } else { f64::MAX }
    }

    /// Whether a place in the world is on her deck, or in her hold.
    pub fn holds(&self, w: [f64; 3]) -> bool {
        let p = self.frame.aboard(w);
        (0..3).all(|i| p[i] > self.plan.lo[i] as f64 - 0.7 && p[i] < self.plan.hi[i] as f64 + 0.7)
    }

    pub fn helmsman(&self) -> Option<&Sailor> {
        self.crew.iter().find(|s| s.role == Role::Helm)
    }

    pub fn captain(&self) -> Option<&Sailor> {
        self.crew.iter().find(|s| s.kind.is_captain())
    }

    /// Whether a column of the world is sea that she can sail on.
    fn deep(&mut self, x: f64, z: f64) -> bool {
        let (x, z) = (x.floor() as i32, z.floor() as i32);
        let (d, sea) = (self.frame.dimension, self.sea);
        *self.deep.entry((x >> 1, z >> 1)).or_insert_with(|| {
            [0, -3].iter().all(|y| server::get_fluid(BlockPos::in_dimension(d, x, sea + y, z)).is_some_and(|f| f.id.contains("water"))) && server::get_fluid(BlockPos::in_dimension(d, x, sea + 2, z)).is_none() && {
                let above = server::get_block(BlockPos::in_dimension(d, x, sea + 1, z));
                above.ends_with("air") || above.contains("light")
            }
        })
    }

    /// How far it is open along a heading, with other ships in the way too.
    fn open(&mut self, heading: f64, others: &[Flat]) -> f64 {
        let me = self.frame.flat();
        let mut far = 8.0;
        while far < sail::AHEAD {
            let p = sail::along(me, heading, far + 8.0);
            let sides = [0.0, 4.0, -4.0].map(|s| sail::along(p, heading + 90.0, s));
            if !sides.iter().all(|p| self.deep(p[0], p[1])) || others.iter().any(|o| sail::distance(*o, p) < 11.0 && sail::distance(*o, me) > sail::distance(*o, p)) {
                return far - 6.0;
            }
            far += 8.0;
        }
        far
    }

    /// Tells her helmsman where to go.
    pub fn steer(&mut self, now: u64, target: Option<&Target>, friend: Option<(Flat, Flat)>, nearest: Option<Flat>, others: &[Flat], rng: &mut Rng) {
        if self.helmsman().is_none() {
            return;
        }
        if now % 1200 < 10 {
            self.deep.clear();
        }
        let me = self.frame.flat();
        // Fights stay where somebody sees them.
        let stay = nearest.filter(|p| sail::distance(*p, me) > 70.0);
        let (wanted, most) = if let Some(t) = target {
            let foe = [t.at[0], t.at[2]];
            if self.class.shy || self.holes >= 4 && self.water > 0.3 {
                (sail::flee(me, foe), 1.0)
            } else {
                let far = sail::distance(me, foe);
                let beside = (15.0..36.0).contains(&far);
                (sail::attack(me, self.frame.yaw, foe, t.moves, stay), if beside { (t.moves[0].hypot(t.moves[1]) * 4.0).clamp(0.35, self.class.haste) } else { self.class.haste })
            }
        } else if let Some((at, moves)) = friend {
            // Beside whom she sails with, not through them.
            let far = sail::distance(me, at);
            let soon = [at[0] + moves[0] * 60.0, at[1] + moves[1] * 60.0];
            if far > 26.0 { (sail::bearing(me, soon), (far / 45.0).clamp(0.4, 1.0)) } else { (sail::attack(me, self.frame.yaw, at, moves, None), 0.25) }
        } else {
            if now >= self.turns {
                self.turns = now + 500 + rng.below(900) as u64;
                self.course = sail::norm(self.course + (rng.unit() - 0.5) * 140.0);
                // Those who come by themselves stay where somebody sees them.
                if let Some(p) = nearest.filter(|p| sail::distance(*p, me) > 100.0) {
                    self.course = sail::norm(sail::bearing(me, p) + (rng.unit() - 0.5) * 50.0);
                }
            }
            (self.course, 0.5)
        };
        let (heading, open) = sail::choose(wanted, |h| self.open(h, others));
        if target.is_none() && friend.is_none() && heading != wanted {
            self.course = heading;
        }
        let (throttle, turn) = sail::wheel(self.frame.yaw, heading, self.spin, most, open);
        server::publish("tidewright:steer", &format!("{} {throttle:.2} {turn:.2}", self.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_aboard_and_back() {
        let f = Frame { dimension: Dimension::Overworld, at: [10.0, 61.0, -4.0], yaw: 37.0 };
        let w = f.place([3.0, 4.0, -8.0]);
        for (a, b) in f.aboard(w).iter().zip([3.0, 4.0, -8.0]) {
            assert!((a - b).abs() < 1e-9);
        }
        let ahead = Frame { yaw: 90.0, ..f }.place([0.0, 0.0, -5.0]);
        assert!((ahead[0] - 15.0).abs() < 1e-9);
    }
}
