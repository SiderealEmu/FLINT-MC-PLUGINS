//! The parts that move on machines whose block is a plain cube: a mechanical arm's joints, the head of
//! a press, the whisk of a mixer, the hand of a deployer and the belt of an
//! elevator (`ArmRenderer`, `MechanicalPressRenderer`,
//! `MechanicalMixerRenderer`, `DeployerRenderer`). Each is a model of this port's own
//! (`tools/gen_models.py`), placed anew in each tick it moves. The world does not keep them.

use crate::arm::{self, Hand};
use crate::deployer::Phase;
use crate::kinetics::{Dir, Kind};
use crate::plugin::Create;
use crate::state::{self, Key, KeyMap};
use crate::visuals;
use crate::world;
use flint_plugin::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

const DRAWN: [Kind; 6] = [Kind::Drill, Kind::Arm, Kind::Press, Kind::Mixer, Kind::Deployer, Kind::ElevatorPulley];
/// How long each of an arm's two long parts is (`arm_link`).
const LINK: f64 = 1.9;
/// How high the end of the arm is over what the hand holds.
const WRIST: f64 = 0.35;
/// The most blocks of a lift's belt that are shown.
const BELT_BLOCKS: usize = 96;
/// How far a press, a mixer and a deployer reach out from where they rest.
const STROKE: f64 = 0.7;

/// A model, where its middle is and how it stands.
type Limb = (&'static str, Location, ModelPose);

struct Shown {
    limbs: Vec<(i32, Location, ModelPose)>,
    spin: f32,
}

#[derive(Default)]
struct Aboard {
    drills: Vec<(Vec3, Vec3)>,
    heads: Vec<(i32, Location, ModelPose)>,
}

/// How far out of a drill's middle its head's middle is, and how fast one spins aboard a structure, in degrees
/// a tick.
const HEAD_OUT: f64 = 0.4;
const ABOARD_SPIN: f32 = 24.0;

thread_local! {
    static SHOWN: RefCell<KeyMap<Shown>> = RefCell::default();
    /// The drills aboard moving structures, by the structure: where they are in it, the way they face, and
    /// their heads if they are shown.
    static ABOARD: RefCell<HashMap<i32, Aboard>> = RefCell::default();
}

/// The same hand, drawn in to where the arm gets.
pub fn within_reach(h: Hand) -> Hand {
    let up = h.up + WRIST;
    let far = h.out.hypot(up);
    let most = 2.0 * LINK - 0.05;
    if far <= most { h } else { Hand { out: h.out * most / far, up: up * most / far - WRIST, ..h } }
}

/// The joints of an arm, as (out, up) from its shoulder: its elbow and its wrist.
fn joints(h: Hand) -> [(f64, f64); 2] {
    let wrist = (h.out, h.up + WRIST);
    let far = wrist.0.hypot(wrist.1);
    let raised = wrist.1.atan2(wrist.0) + (far / (2.0 * LINK)).min(1.0).acos();
    [(LINK * raised.cos(), LINK * raised.sin()), wrist]
}

fn arm_limbs(k: &Key) -> Vec<Limb> {
    let h = arm::hand(k);
    let turned = h.yaw.to_degrees() as f32;
    let at = |(out, up): (f64, f64)| arm::place(k, Hand { out, up, ..h });
    let link = |a: (f64, f64), b: (f64, f64)| {
        // (A model's top first leans to the north, then turns.)
        let lean = (b.0 - a.0).atan2(b.1 - a.1).to_degrees() as f32;
        ("arm_link", at(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)), ModelPose::new(lean, turned))
    };
    let [elbow, wrist] = joints(h);
    vec![
        ("arm_turntable", state::block_pos(k).center().offset(0.0, 1.0, 0.0), ModelPose::new(0.0, turned)),
        link((0.0, 0.0), elbow),
        link(elbow, wrist),
        ("arm_claw", at((wrist.0, wrist.1 - 0.15)), ModelPose::new(0.0, turned)),
    ]
}

/// A head on a rod that comes out of a block to the side `d`, `share` of its way.
fn head(name: &'static str, k: &Key, d: Dir, rest: f64, share: f64) -> Limb {
    let (x, y, z) = d.normal();
    let out = rest + STROKE * share.clamp(0.0, 1.0);
    let at = state::block_pos(k).center().offset(f64::from(x) * out, f64::from(y) * out, f64::from(z) * out);
    (name, at, if d == Dir::Down { ModelPose::new(0.0, 0.0) } else { visuals::pose(d.opposite()) })
}

/// `getRenderedHeadOffset` of a press: slowly, then hard down, and evenly up.
fn pressed(ticks: i32) -> f64 {
    let t = f64::from(ticks) / f64::from(crate::machines::CYCLE);
    if t < 2.0 / 3.0 { (t * 2.0).min(1.0).powi(3) } else { ((1.0 - t) * 3.0).clamp(0.0, 1.0) }
}

/// The same of a mixer, which stays down at 20.
fn stirred(ticks: i32) -> f64 {
    let t = f64::from((20 - (ticks - 20).abs()).max(0)) / 20.0;
    t * t * (3.0 - 2.0 * t)
}

/// The belt an elevator's cabin hangs on, in blocks: one goes along on top of the cabin, the others hang
/// still from the pulley (`ElevatorPulleyRenderer`).
fn lift_belt(k: &Key, turned: ModelPose, top: f64) -> Vec<Limb> {
    let pulley = state::block_pos(k).center();
    let gap = pulley.y - 0.5 - top;
    if gap < 0.01 {
        return Vec::new();
    }
    let hanging = (gap.ceil() as usize - 1).min(BELT_BLOCKS);
    let ends = std::iter::once(top + 0.5).chain((1..=hanging).map(|i| pulley.y - i as f64));
    ends.map(|y| ("lift_belt", Location { y, ..pulley }, turned)).collect()
}

/// What a machine shows, and how fast its first model spins.
fn limbs(c: &Create, k: &Key) -> Option<(Vec<Limb>, f32)> {
    let e = &c.parts[k];
    let ticks = if e.st.running { e.st.run_ticks } else { 0 };
    Some(match e.part.kind {
        Kind::Arm => (arm_limbs(k), 0.0),
        Kind::Press => (vec![head("press_head", k, Dir::Down, 0.57, pressed(ticks))], 0.0),
        Kind::Drill => {
            let d = visuals::facing(e.part.orient)?;
            let (x, y, z) = d.normal();
            let at = state::block_pos(k).center().offset(f64::from(x) * HEAD_OUT, f64::from(y) * HEAD_OUT, f64::from(z) * HEAD_OUT);
            (vec![("drill_head", at, visuals::pose(d))], visuals::degrees(c.speed_at(k), d))
        }
        Kind::Mixer => {
            let spin = if e.st.running { visuals::degrees(c.speed_at(k), Dir::Up) } else { 0.0 };
            // (As in Create, it stirs at half its cogwheel's speed but no slower than one can see.)
            (vec![head("mixer_whisk", k, Dir::Down, 0.57, stirred(ticks))], spin / 2.0)
        }
        Kind::Deployer => {
            let d = c.deployers.get(k)?;
            let left = f64::from(d.timer) / 1000.0;
            let share = match d.phase {
                Phase::Expanding => 1.0 - left,
                Phase::Retracting => left,
                _ => 0.0,
            };
            (vec![head("deployer_hand", k, visuals::facing(e.part.orient)?, 0.57, share)], 0.0)
        }
        Kind::ElevatorPulley => {
            let Some(r) = c.elevators.get(k).and_then(|e| e.run.as_ref()) else { return Some((Vec::new(), 0.0)) };
            let across = matches!(visuals::facing(e.part.orient), Some(Dir::East | Dir::West));
            (lift_belt(k, ModelPose::new(0.0, if across { 90.0 } else { 0.0 }), r.at.y + 0.5 + r.y - r.from), 0.0)
        }
        _ => return None,
    })
}

fn put_up((name, at, pose): Limb) -> Option<(i32, Location, ModelPose)> {
    match server::spawn_model(&format!("create:{name}"), at, pose) {
        Ok(id) => {
            let _ = server::set_saved(id, false);
            Some((id, at, pose))
        }
        Err(e) => {
            flint_plugin::warn!("could not show a {name}: {e}");
            None
        }
    }
}

fn hide(s: Shown) {
    s.limbs.into_iter().for_each(|(id, ..)| {
        server::remove_entity(id);
    });
}

pub fn hide_all() {
    SHOWN.with(|s| s.borrow_mut().drain().for_each(|(_, s)| hide(s)));
    ABOARD.with(|a| a.borrow_mut().drain().for_each(|(_, a)| hide(Shown { limbs: a.heads, spin: 0.0 })));
}

/// The heads of drills aboard moving structures go along with them.
fn aboard(c: &Create) {
    ABOARD.with(|a| {
        let mut all = a.borrow_mut();
        let ids = crate::away::owned(c);
        all.retain(|id, a| {
            let stays = ids.contains(id);
            if !stays {
                hide(Shown { limbs: std::mem::take(&mut a.heads), spin: 0.0 });
            }
            stays
        });
        for id in ids {
            let a = match all.entry(id) {
                std::collections::hash_map::Entry::Occupied(a) => a.into_mut(),
                std::collections::hash_map::Entry::Vacant(a) => {
                    let blocks = server::structure_blocks(id);
                    // (None at all: it is away for now.)
                    if blocks.is_empty() {
                        continue;
                    }
                    let faces = |b: &str| world::prop(b, "facing").and_then(Dir::from_name).map(|d| d.normal());
                    let drills = blocks.iter().filter(|b| world::id(&b.block) == "create:mechanical_drill").filter_map(|b| {
                        let (x, y, z) = faces(&b.block)?;
                        Some((Vec3::new(b.x.into(), b.y.into(), b.z.into()), Vec3::new(x.into(), y.into(), z.into())))
                    });
                    a.insert(Aboard { drills: drills.collect(), heads: Vec::new() })
                }
            };
            if a.drills.is_empty() {
                continue;
            }
            let Some(st) = server::get_structure(id).filter(|st| world::in_play(&st.at)) else {
                hide(Shown { limbs: std::mem::take(&mut a.heads), spin: 0.0 });
                continue;
            };
            let fresh = a.heads.is_empty();
            for (i, (at, faces)) in a.drills.iter().enumerate() {
                let (v, f) = (st.turn.apply(*at), st.turn.apply(*faces));
                let to = st.at.offset(v.x + f.x * HEAD_OUT, v.y + f.y * HEAD_OUT, v.z + f.z * HEAD_OUT);
                let stands = ModelPose::new(f.y.clamp(-1.0, 1.0).acos().to_degrees() as f32, f.x.atan2(-f.z).to_degrees() as f32);
                if fresh {
                    let Some(head) = put_up(("drill_head", to, stands)) else { break };
                    let _ = server::spin_model(head.0, ModelAxis::Y, ABOARD_SPIN);
                    a.heads.push(head);
                } else if let Some((id, at, pose)) = a.heads.get_mut(i) {
                    follow(*id, (at, pose), (to, stands));
                }
            }
        }
    });
}

/// Has a model that stood somewhere stand elsewhere.
fn follow(id: i32, (at, pose): (&mut Location, &mut ModelPose), (to, stands): (Location, ModelPose)) {
    if at.distance(&to) > 0.002 {
        server::teleport(id, to);
        *at = to;
    }
    if (pose.x - stands.x).abs() > 0.1 || (pose.y - stands.y).abs() > 0.1 {
        let _ = server::pose_model(id, stands);
        *pose = stands;
    }
}

/// Flames at the four sides of the burners that burn, over what the blocks show.
fn flames(c: &Create) {
    for (k, _) in c.burners.iter().filter(|(k, b)| b.heat() > crate::processing::HeatLevel::Smouldering && seen(k)) {
        for (x, z) in [(0.6, 0.0), (-0.6, 0.0), (0.0, 0.6), (0.0, -0.6)] {
            let _ = server::spawn_particle("minecraft:flame", state::block_pos(k).center().offset(x, -0.1, z), 1, Vec3::new(0.12, 0.15, 0.12), 0.005, None);
        }
    }
}

pub fn tick(c: &Create) {
    if c.tick % 10 == 3 {
        flames(c);
    }
    aboard(c);
    SHOWN.with(|s| {
        let mut shown = s.borrow_mut();
        // (Whether players came or went is looked at now and then.)
        let looks = c.tick % 20 == 7;
        let gone: Vec<Key> = shown.keys().filter(|k| c.parts.get(k).is_none_or(|e| !DRAWN.contains(&e.part.kind)) || looks && !seen(k)).copied().collect();
        gone.iter().filter_map(|k| shown.remove(k)).for_each(hide);
        for k in c.parts.of(&DRAWN) {
            if !shown.contains_key(&k) && (!looks || !seen(&k)) {
                continue;
            }
            let Some((now, spin)) = limbs(c, &k) else { continue };
            let there = shown.get(&k).is_some_and(|s| !looks || s.limbs.iter().all(|(id, ..)| server::velocity(*id).is_some()));
            if !there {
                shown.remove(&k).into_iter().for_each(hide);
                shown.insert(k, Shown { limbs: now.into_iter().filter_map(put_up).collect(), spin: 0.0 });
                continue;
            }
            let Some(was) = shown.get_mut(&k) else { continue };
            // (A lift's belt grows and shrinks.)
            while was.limbs.len() > now.len()
                && let Some((id, ..)) = was.limbs.pop()
            {
                server::remove_entity(id);
            }
            was.limbs.extend(now.iter().skip(was.limbs.len()).copied().filter_map(put_up));
            for ((id, at, pose), (_, to, stands)) in was.limbs.iter_mut().zip(now) {
                follow(*id, (at, pose), (to, stands));
            }
            if was.spin != spin
                && let Some((id, ..)) = was.limbs.first()
            {
                let _ = server::spin_model(*id, ModelAxis::Y, spin);
                was.spin = spin;
            }
        }
    });
}

fn seen(k: &Key) -> bool {
    world::loaded(k) && world::in_play(&state::block_pos(k).center())
}

/// Whether an entity is one of these models.
pub fn is_limb(entity: i32) -> bool {
    SHOWN.with(|s| s.borrow().values().any(|s| s.limbs.iter().any(|l| l.0 == entity)))
        || ABOARD.with(|a| a.borrow().values().any(|a| a.heads.iter().any(|l| l.0 == entity)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arm_hangs_together() {
        for (out, up) in [(0.9, 0.5), (3.6, -0.25), (0.0, 2.0), (5.0, -3.0), (1.0, -1.25)] {
            let h = within_reach(Hand { yaw: 0.0, out, up });
            let [e, w] = joints(h);
            assert!((e.0.hypot(e.1) - LINK).abs() < 1e-9);
            assert!(((w.0 - e.0).hypot(w.1 - e.1) - LINK).abs() < 1e-6, "{out} {up}");
        }
    }

    #[test]
    fn heads_go_out_and_come_back() {
        let half = crate::machines::CYCLE / 2;
        assert_eq!((pressed(0), pressed(half), pressed(half * 2)), (0.0, 1.0, 0.0));
        assert_eq!((stirred(0), stirred(20), stirred(40)), (0.0, 1.0, 0.0));
    }
}
