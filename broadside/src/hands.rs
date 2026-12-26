//! What each of a ship's crew does: steer, load, aim, fire, fight off boarders.

use crate::ID;
use crate::folk::Kind;
use crate::rng::Rng;
use crate::sail;
use crate::ships::Role;
use crate::vessel::{Target, Vessel};
use flint_plugin::prelude::*;
use flint_plugin::{RayStops, warn};
use serde_json::json;

/// How far hand guns, cannons and swivel guns are used.
const HAND_RANGE: f64 = 36.0;
const CANNON_RANGE: f64 = 58.0;
const SWIVEL_RANGE: f64 = 36.0;
/// How many degrees they can be turned.
const CANNON_ARC: f64 = 16.0;
const SWIVEL_ARC: f64 = 70.0;
/// Nearer than this, and at people alone, cannons fire grape shot.
const GRAPE_RANGE: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    Nothing,
    /// Serves the gun of this number, since then. `lit`: the match is on it.
    Lays { gun: usize, since: u64, lit: bool },
    Aims { at: i32, since: u64 },
    /// Goes for somebody who came aboard.
    Fights { whom: i32 },
}

pub struct Sailor {
    pub id: i32,
    pub kind: &'static Kind,
    pub role: Role,
    /// Where they stand, aboard: the middle of the soles of their feet.
    pub post: [f64; 3],
    /// Where they are, in the world, and aboard.
    pub at: [f64; 3],
    local: [f64; 3],
    pub free: u64,
    pub doing: Doing,
    plays: Option<(&'static str, u64)>,
}

/// What the crews of all ships share.
pub struct Rules {
    pub now: u64,
    /// Powderkeg runs.
    pub powder: bool,
    /// Round shot at players' ships.
    pub holes: bool,
    /// Times the harm they do.
    pub damage: f64,
}

/// The middle of the feet of who stands in a block.
pub fn feet(cell: [f64; 3]) -> [f64; 3] {
    [cell[0], cell[1] - 0.5, cell[2]]
}

impl Sailor {
    pub fn new(id: i32, kind: &'static Kind, role: Role, cell: [i32; 3], at: [f64; 3]) -> Sailor {
        let post = feet(cell.map(|v| v as f64));
        Sailor { id, kind, role, post, at, local: post, free: 0, doing: Doing::Nothing, plays: None }
    }

    /// Starts a movement of theirs, unless it goes on already. `ticks`: it is over then; 0: it goes on and on.
    fn play(&mut self, name: &'static str, now: u64, ticks: u64) {
        if ticks == 0 && self.plays == Some((name, 0)) {
            return;
        }
        if let Err(e) = server::play_animation(self.id, name) {
            warn!("a sailor does not {name}: {e}");
        }
        self.plays = Some((name, if ticks == 0 { 0 } else { now + ticks }));
    }

    fn rest(&mut self) {
        if self.plays.take().is_some() {
            let _ = server::stop_animation(self.id);
        }
    }

    /// One movement is not cut short by another that goes on and on.
    fn busy(&self, now: u64) -> bool {
        self.plays.is_some_and(|(_, until)| until > now)
    }

    fn stand(&mut self, v: &crate::vessel::Frame, cell: [f64; 3]) {
        self.post = feet(cell);
        let [x, y, z] = v.place(self.post);
        if let Some(e) = server::get_entity(self.id) {
            let _ = e.set_task(StayTask::near(Vec3::new(x, y, z), 0.7));
        }
    }

    pub fn eyes(&self) -> [f64; 3] {
        [self.at[0], self.at[1] + 1.55, self.at[2]]
    }
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Whether nothing is between two places but the ship somebody stands on.
fn clear(dimension: Dimension, id: i32, own: i32, from: [f64; 3], to: [f64; 3]) -> bool {
    let start = Location::in_dimension(dimension, from[0], from[1], from[2]);
    let way = Vec3::new(to[0] - from[0], to[1] - from[1], to[2] - from[2]);
    let far = gap(from, to);
    server::raycast(start, way, far, RayStops::BLOCKS, Some(id)).is_none_or(|h| h.distance > far - 0.8) && server::raycast_structures(start, way, far).is_none_or(|h| h.pos.structure == own || h.distance > far - 0.8)
}

/// Asks Powderkeg.
fn powder(question: &str, order: serde_json::Value) -> Result<(), String> {
    match server::ask("powderkeg", question, &order.to_string()) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err("nobody".into()),
        Err(e) => Err(e),
    }
}

impl Vessel {
    /// Looks after the crew; true when somebody of them is gone.
    pub fn muster(&mut self) -> bool {
        let before = self.crew.len();
        let frame = self.frame;
        self.crew.retain_mut(|s| {
            let Some(e) = server::get_entity(s.id).filter(|e| e.health > 0.0) else { return false };
            s.at = [e.location.x, e.location.y, e.location.z];
            true
        });
        for s in &mut self.crew {
            // Fallen overboard: a rope is thrown.
            let p = frame.aboard(s.at);
            if p[1] < -1.0 || !(0..3).all(|i| p[i] > self.plan.lo[i] as f64 - 3.0 && p[i] < self.plan.hi[i] as f64 + 3.0) {
                let w = frame.place(s.post);
                server::teleport(s.id, frame.location([w[0], w[1] + 0.1, w[2]]));
                s.at = w;
            }
        }
        self.crew.len() < before
    }

    /// Somebody else does the work of who fell.
    pub fn promote(&mut self) {
        let has = |v: &Vessel, r: Role| v.crew.iter().any(|s| s.role == r);
        let frame = self.frame;
        if !has(self, Role::Helm) {
            let spot = self.plan.spots.iter().find(|s| s.0 == Role::Helm).map(|s| s.1);
            // Not the captain, if there is anybody else.
            let next = [Role::Hand, Role::Shot, Role::Gunner, Role::Captain].into_iter().find_map(|r| self.crew.iter().position(|s| s.role == r));
            if let (Some(i), Some(spot)) = (next, spot) {
                self.crew[i].role = Role::Helm;
                self.crew[i].doing = Doing::Nothing;
                self.crew[i].stand(&frame, spot.map(|v| v as f64));
            }
        }
        if !self.guns.is_empty() && !has(self, Role::Gunner) {
            if let Some(i) = [Role::Hand, Role::Shot].into_iter().find_map(|r| self.crew.iter().position(|s| s.role == r)) {
                self.crew[i].role = Role::Gunner;
                self.crew[i].doing = Doing::Nothing;
            }
        }
    }

    /// One moment of the crew's life. `aboard`: enemies on this ship. `spare`: whom their shots must not hit.
    pub fn work(&mut self, target: Option<&Target>, aboard: &[(i32, [f64; 3])], spare: &[i32], r: &Rules, rng: &mut Rng) {
        let mut crew = std::mem::take(&mut self.crew);
        let taken: Vec<usize> = crew.iter().filter_map(|s| if let Doing::Lays { gun, .. } = s.doing { Some(gun) } else { None }).collect();
        let mut taken = taken;
        for s in &mut crew {
            self.fight_aboard(s, aboard, r);
            if !matches!(s.doing, Doing::Fights { .. }) {
                match s.role {
                    Role::Helm => {}
                    Role::Gunner if r.powder => self.serve(s, target, &mut taken, spare, r, rng),
                    _ => self.shoot(s, target, aboard, spare, r, rng),
                }
            }
            self.moves_of(s, target.is_some(), r.now);
        }
        self.crew = crew;
    }

    /// Blades out for who comes aboard.
    fn fight_aboard(&self, s: &mut Sailor, aboard: &[(i32, [f64; 3])], r: &Rules) {
        // The hands go for them wherever they are, the others when they are close by.
        let reach = if s.role == Role::Hand { 40.0 } else if s.role == Role::Helm { 3.0 } else { 5.0 };
        let near = aboard.iter().map(|a| (gap(a.1, s.eyes()), a.0)).filter(|a| a.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0));
        match (near, s.doing) {
            (Some((_, whom)), Doing::Fights { whom: at }) if whom == at => {}
            (Some((_, whom)), _) => {
                s.rest();
                s.doing = Doing::Fights { whom };
                let _ = server::set_attack_target(s.id, Some(whom));
            }
            (None, Doing::Fights { .. }) => {
                let _ = server::set_attack_target(s.id, None);
                s.doing = Doing::Nothing;
                s.free = r.now + 20;
                let cell = [s.post[0], s.post[1] + 0.5, s.post[2]];
                s.stand(&self.frame, cell);
            }
            _ => {}
        }
    }

    /// The nearest somebody a hand gun can hit.
    fn mark(&self, s: &Sailor, target: Option<&Target>, aboard: &[(i32, [f64; 3])]) -> Option<(i32, [f64; 3])> {
        let people = target.iter().flat_map(|t| &t.people).chain(aboard);
        let mut near: Vec<(f64, &(i32, [f64; 3]))> = people.map(|p| (gap(p.1, s.eyes()), p)).filter(|p| p.0 < HAND_RANGE).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().take(4).map(|p| p.1).find(|p| clear(self.frame.dimension, s.id, self.id, s.eyes(), p.1)).copied()
    }

    fn shoot(&mut self, s: &mut Sailor, target: Option<&Target>, aboard: &[(i32, [f64; 3])], spare: &[i32], r: &Rules, rng: &mut Rng) {
        // Those with a blade have no gun.
        if s.role == Role::Hand && r.powder {
            return;
        }
        match s.doing {
            Doing::Aims { at, since } => {
                let there = target.iter().flat_map(|t| &t.people).chain(aboard).find(|p| p.0 == at).map(|p| p.1);
                let Some(p) = there.filter(|p| gap(*p, s.eyes()) < HAND_RANGE + 6.0) else {
                    s.doing = Doing::Nothing;
                    s.rest();
                    return;
                };
                let _ = server::look_at(s.id, Vec3::new(p[0], p[1], p[2]));
                if r.now < since + 28 {
                    return;
                }
                s.doing = Doing::Nothing;
                // Where they are now: what is known of them is a few ticks old, and both ships move.
                let p = server::get_entity(at).map_or(p, |e| [e.location.x, e.location.y + 1.35, e.location.z]);
                if let Some(e) = server::get_entity(s.id) {
                    s.at = [e.location.x, e.location.y, e.location.z];
                }
                if !clear(self.frame.dimension, s.id, self.id, s.eyes(), p) {
                    s.free = r.now + 10;
                    return s.rest();
                }
                let strays = 3.0 - 2.0 * self.class.skill;
                if r.powder {
                    // A player is alone against all of them.
                    let might = s.kind.might * r.damage * if server::get_player(at).is_some() { 0.7 } else { 1.0 };
                    let order = json!({"by": s.id, "at": p, "spare": spare, "ship": self.id, "might": might, "strays": strays, "gun": s.kind.gun});
                    if let Err(e) = powder("shoot", order) {
                        warn!("a sailor cannot fire: {e}");
                    }
                } else if let Some(e) = server::get_entity(s.id) {
                    let far = gap(p, s.eyes());
                    let way = Vec3::new(p[0] - s.at[0], p[1] - s.at[1] - 1.55 + far * far * 0.004, p[2] - s.at[2]);
                    let _ = e.shoot(&Shot::new("minecraft:arrow", 2.4).towards(way).spread(strays as f32 * 0.5).damage((4.5 * r.damage) as f32).no_pickup());
                }
                s.play("fire", r.now, 14);
                s.free = r.now + if s.kind.id == "admiral" { 60 } else { 90 } + rng.below(40) as u64;
            }
            _ if r.now >= s.free => {
                if let Some((at, p)) = self.mark(s, target, aboard) {
                    s.doing = Doing::Aims { at, since: r.now };
                    let _ = server::look_at(s.id, Vec3::new(p[0], p[1], p[2]));
                    s.play("aim", r.now, 0);
                } else {
                    s.free = r.now + 15;
                }
            }
            _ => {}
        }
    }

    /// Which gun bears on the target, the nearest to who serves it.
    fn bears(&self, s: &Sailor, t: &Target, taken: &[usize], now: u64) -> Option<usize> {
        let to = [t.at[0], t.at[2]];
        let gun = |i: usize| {
            let g = &self.plan.guns[i];
            let w = self.frame.place(g.cell.map(|v| v as f64));
            let far = sail::distance([w[0], w[2]], to);
            let (arc, range) = if g.whole { (CANNON_ARC, CANNON_RANGE) } else { (SWIVEL_ARC, SWIVEL_RANGE) };
            (far < range && self.guns[i] <= now && !taken.contains(&i)).then_some(())?;
            sail::bears([w[0], w[2]], g.out, self.frame.yaw, to, arc)?;
            Some(gap(g.stand, [s.post[0], s.post[1] + 0.5, s.post[2]]))
        };
        (0..self.guns.len()).filter_map(|i| Some((gun(i)?, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1)
    }

    fn serve(&mut self, s: &mut Sailor, target: Option<&Target>, taken: &mut Vec<usize>, spare: &[i32], r: &Rules, rng: &mut Rng) {
        match (s.doing, target) {
            (Doing::Lays { gun, since, lit }, Some(t)) => {
                let g = &self.plan.guns[gun];
                let there = gap(self.frame.aboard(s.at), feet(g.stand)) < 1.6;
                if !there && r.now < since + 60 {
                    return;
                }
                let m = self.frame.place(g.cell.map(|v| v as f64));
                let _ = server::look_at(s.id, Vec3::new(m[0], m[1], m[2]));
                if !lit {
                    s.doing = Doing::Lays { gun, since: r.now, lit: true };
                    return s.play("light", r.now, 16);
                }
                if r.now < since + 10 {
                    return;
                }
                s.doing = Doing::Nothing;
                let to = [t.at[0], t.at[2]];
                let far = sail::distance([m[0], m[2]], to);
                let round = t.ship.is_some() && far > GRAPE_RANGE * 0.6 && g.whole && r.holes || far > GRAPE_RANGE * 1.6;
                let off = 2.6 - 1.7 * self.class.skill;
                // Along her side, not always at the same plank.
                let a = rng.unit() * std::f64::consts::TAU;
                let (dx, dz) = if t.ship.is_some() { (a.cos() * 3.0, a.sin() * 3.0) } else { (0.0, 0.0) };
                let order = json!({
                    "by": s.id, "at": [t.at[0] + dx, t.at[1], t.at[2] + dz], "moves": [t.moves[0], 0.0, t.moves[1]], "spare": spare, "ship": self.id,
                    "might": if t.ship.is_none() { 0.25 } else { 0.45 } * r.damage, "strays": off, "cell": g.cell, "load": if round && g.whole { "round_shot" } else { "grape_shot" }
                });
                match powder("fire", order) {
                    Ok(()) => {
                        self.guns[gun] = r.now + if g.whole { 150 } else { 110 } - (40.0 * self.class.skill) as u64 + rng.below(50) as u64;
                        s.free = r.now + 24;
                    }
                    Err(why) => {
                        self.guns[gun] = r.now + 12;
                        if !matches!(why.as_str(), "side" | "far") {
                            // Shot to pieces, most likely.
                            self.guns[gun] = r.now + 1200;
                        }
                    }
                }
            }
            (Doing::Lays { .. }, None) => {
                s.doing = Doing::Nothing;
                s.rest();
            }
            (_, Some(t)) if r.now >= s.free => {
                if let Some(gun) = self.bears(s, t, taken, r.now) {
                    taken.push(gun);
                    s.doing = Doing::Lays { gun, since: r.now, lit: false };
                    let cell = self.plan.guns[gun].stand;
                    if gap(feet(cell), s.post) > 0.1 {
                        s.stand(&self.frame, cell);
                    }
                }
            }
            _ => {}
        }
    }

    /// How they move while they do it.
    fn moves_of(&self, s: &mut Sailor, fight: bool, now: u64) {
        let local = self.frame.aboard(s.at);
        let walks = gap(local, s.local) > 0.25;
        s.local = local;
        if s.busy(now) || matches!(s.doing, Doing::Aims { .. }) {
            return;
        }
        if walks || matches!(s.doing, Doing::Fights { .. }) && walks {
            s.play("stride", now, 0);
        } else if s.role == Role::Helm {
            s.play("steer", now, 0);
        } else if fight && s.role != Role::Hand && s.free > now + 15 {
            s.play("load", now, 0);
        } else {
            s.rest();
        }
    }
}

/// What a sailor has in hand.
pub fn equip(id: i32, kind: &Kind, role: Role, powder: bool) {
    let item = match role {
        Role::Helm => return,
        Role::Hand if powder => "minecraft:iron_sword".to_string(),
        Role::Gunner if powder => "powderkeg:linstock".to_string(),
        _ if powder => format!("powderkeg:{}", kind.gun),
        _ if kind.is_captain() => "minecraft:iron_sword".to_string(),
        _ => "minecraft:bow".to_string(),
    };
    if let Some(e) = server::get_entity(id) {
        if let Err(e) = e.set_equipment(EquipmentSlot::MainHand, Some(&ItemStack::new(&item, 1))) {
            warn!("{ID}: a sailor has empty hands: {e}");
        }
    }
}
