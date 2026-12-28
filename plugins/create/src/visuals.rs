//! Turning parts that look like Create's: shafts and cogwheels drawn with models of their
//! own shape (`KineticBlockEntityRenderer`, `BracketedKineticBlockModel`), which turn at
//! the part's speed.
//!
//! A part's block is drawn with its model, standing still. While the part turns and a
//! player is near, a model of the same shape stands in its place and spins
//! (`server::spin_model`, `speed * 360 / 60 / 20` degrees a tick), and the block shows
//! nothing (`turning=turning`, drawn with the `blank` model). Far from players, or when
//! the part stops, the spinning model goes and the block shows its own again. The models
//! are this port's own shapes and pictures (`tools/gen_models.py`).

use std::cell::RefCell;

use flint_plugin::prelude::*;

use crate::kinetics::{Axis, Dir, Kind, Orient, Pos};
use crate::plugin::Create;
use crate::state::{self, Key, KeyMap};
use crate::world;

macro_rules! model {
    ($name:literal) => {
        include_str!(concat!("../assets/models/", $name, ".json"))
    };
}
macro_rules! tex {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png")) as &'static [u8]
    };
}
macro_rules! pic {
    ($name:literal) => {
        include_bytes!(concat!("../assets/models/", $name, ".png")) as &'static [u8]
    };
}

/// The models of turning parts, for `Content`. Valve handles keep their plain blocks:
/// seventeen colours that face six ways, twice over for still and turning, are more
/// see-through block states than the server holds for all plugins together (182).
pub fn models() -> Vec<CustomModel> {
    let wood = |name: &str, json: &str| {
        let mut m = CustomModel::new(name, json);
        for (key, png) in [("axle", pic!("axle")), ("wheel", pic!("wheel")), ("tooth", pic!("tooth")), ("hub", pic!("hub")), ("arm", pic!("arm")), ("knob", pic!("knob")), ("paddle", pic!("paddle")), ("brass", pic!("brass"))] {
            if json.contains(&format!("#{key}\"")) {
                m = m.texture(key, png);
            }
        }
        m
    };
    let out = vec![
        wood("shaft", model!("shaft")),
        wood("cogwheel", model!("cogwheel")),
        wood("large_cogwheel", model!("large_cogwheel")),
        wood("flywheel", model!("flywheel")),
        wood("water_wheel", model!("water_wheel")),
        wood("large_water_wheel", model!("large_water_wheel")),
        wood("crank", model!("crank")),
        wood("crank_block", model!("crank_block")),
        wood("arm_turntable", model!("arm_turntable")),
        wood("arm_link", model!("arm_link")),
        wood("arm_claw", model!("arm_claw")),
        wood("drill_block", model!("drill_block")).texture("casing", tex!("machine_side")),
        CustomModel::new("lift_belt", model!("lift_belt")).texture("belt", tex!("elevator_belt")),
        wood("drill_head", model!("drill_head")),
        wood("press_head", model!("press_head")),
        wood("mixer_whisk", model!("mixer_whisk")),
        wood("deployer_hand", model!("deployer_hand")),
        CustomModel::new("blank", model!("blank")).texture("clear", pic!("clear")),
    ];
    out
}

/// How a kind of part is drawn: its block's model standing still, and the model that
/// spins in its place. Parts built round y spin as made; a part that faces has its block
/// model with its front to the north (`*_block`).
pub struct Look {
    /// None: the block keeps its cube pictures standing still (the large water wheel, whose
    /// model is three blocks across).
    pub block: Option<&'static str>,
    pub spin: &'static str,
}

/// The kinds that `look_of` knows.
const DRAWN: [Kind; 7] = [Kind::Shaft, Kind::Cogwheel, Kind::LargeCogwheel, Kind::Flywheel, Kind::WaterWheel, Kind::HandCrank, Kind::LargeWaterWheel];

pub fn look_of(kind: Kind) -> Option<Look> {
    let same = |m| Some(Look { block: Some(m), spin: m });
    match kind {
        Kind::Shaft => same("shaft"),
        Kind::Cogwheel => same("cogwheel"),
        Kind::LargeCogwheel => same("large_cogwheel"),
        Kind::Flywheel => same("flywheel"),
        Kind::WaterWheel => same("water_wheel"),
        Kind::HandCrank => Some(Look { block: Some("crank_block"), spin: "crank" }),
        Kind::LargeWaterWheel => Some(Look { block: None, spin: "large_water_wheel" }),
        _ => None,
    }
}

/// The property a turning part's block shows nothing with.
pub const TURNING: &str = "turning";

/// A part's block as it stands with its own model (`still`) or with nothing (`turning`).
pub fn with_turning(block: &str, on: bool) -> String {
    world::with_prop(block, TURNING, if on { "turning" } else { "still" })
}

/// How fast a model spins, in degrees a tick round its own y axis, for a part turning at
/// `rpm` (round the positive end of its axis) whose model's y now runs `up`: the other way
/// round when that is the negative end.
pub fn degrees(rpm: f32, up: Dir) -> f32 {
    let d = rpm * 360.0 / 60.0 / 20.0;
    if up.positive() { d } else { -d }
}

/// How a model built round y stands so that its y runs `up` (`x` first turns its top to
/// the north, `y` then turns north to east).
pub fn pose(up: Dir) -> ModelPose {
    match up {
        Dir::Up => ModelPose::new(0.0, 0.0),
        Dir::Down => ModelPose::new(180.0, 0.0),
        Dir::North => ModelPose::new(90.0, 0.0),
        Dir::East => ModelPose::new(90.0, 90.0),
        Dir::South => ModelPose::new(90.0, 180.0),
        Dir::West => ModelPose::new(90.0, 270.0),
    }
}

/// Which way a part's spinning model's y runs: up its axis (to the positive end, as
/// shafts lie: along x it runs east, along z north as a log's model turns), or out of
/// its front for a part that faces.
fn up_of(orient: Orient, axis: Axis) -> Dir {
    match orient {
        Orient::Facing(f) => f,
        _ => match axis {
            Axis::X => Dir::East,
            Axis::Y => Dir::Up,
            Axis::Z => Dir::North,
        },
    }
}

/// The way a part that faces looks.
pub fn facing(orient: Orient) -> Option<Dir> {
    match orient {
        Orient::Facing(f) => Some(f),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Shown {
    entity: i32,
    spin: f32,
}

thread_local! {
    /// The spinning models standing in parts' places.
    static SHOWN: RefCell<KeyMap<Shown>> = RefCell::default();
}

/// How often the models are brought up to date, in ticks.
const EVERY: u64 = 5;

fn set_turning(k: &Key, on: bool) {
    let pos = state::block_pos(k);
    let now = server::get_block(pos);
    if world::prop(&now, TURNING).is_none() {
        return;
    }
    let want = with_turning(&now, on);
    if want != now {
        let _ = server::set_block(pos, &want);
    }
    // A large water wheel's model covers its eight structure blocks too.
    if world::id(&now) == "create:large_water_wheel" {
        let axis = match world::prop(&now, "axis") {
            Some("x") => Axis::X,
            Some("z") => Axis::Z,
            _ => Axis::Y,
        };
        for r in crate::wheels::ring(*k, axis) {
            let pos = state::block_pos(&r);
            let b = server::get_block(pos);
            if world::id(&b) == crate::wheels::STRUCTURE {
                let want = with_turning(&b, on);
                if want != b {
                    let _ = server::set_block(pos, &want);
                }
            }
        }
    }
}

fn hide(k: &Key, s: Shown) {
    let _ = server::remove_entity(s.entity);
    set_turning(k, false);
}

/// Each tick: models for the parts that turn near players, none for the rest.
pub fn tick(c: &Create) {
    if c.tick % EVERY != 3 {
        return;
    }
    let mut want: KeyMap<(&str, Dir, f32)> = KeyMap::default();
    for k in c.parts.of(&DRAWN) {
        let e = &c.parts[&k];
        let Some(look) = look_of(e.part.kind) else { continue };
        let rpm = c.speed_at(&k);
        if rpm == 0.0 {
            continue;
        }
        let at = state::block_pos(&k).center();
        if !world::in_play(&at) || !world::loaded(&k) {
            continue;
        }
        let up = up_of(e.part.orient, e.part.rotation_axis());
        want.insert(k, (look.spin, up, degrees(rpm, up)));
    }
    SHOWN.with(|s| {
        let mut shown = s.borrow_mut();
        // Where new models went up this time: the models near them start their turn again
        // with them, so that all of them stand alike (Create works every part's angle out
        // from one clock; Flint counts a model's turn from when it began to spin).
        let mut fresh: Vec<Key> = Vec::new();
        let gone: Vec<Key> = shown.keys().filter(|k| !want.contains_key(*k)).copied().collect();
        for k in gone {
            let s = shown.remove(&k).unwrap();
            hide(&k, s);
        }
        for (k, (m, up, spin)) in want {
            match shown.get(&k).copied() {
                // (Whether it is still there: its velocity is the least one can ask of it.)
                Some(s) if server::velocity(s.entity).is_some() => {
                    if m == "large_water_wheel" {
                        // (Its structure goes down a tick after it.)
                        set_turning(&k, true);
                    }
                    if s.spin != spin {
                        let _ = server::spin_model(s.entity, ModelAxis::Y, spin);
                        shown.insert(k, Shown { spin, ..s });
                    }
                }
                _ => {
                    let at = state::block_pos(&k).center();
                    match server::spawn_model(&format!("create:{m}"), at, pose(up)) {
                        Ok(entity) => {
                            let _ = server::spin_model(entity, ModelAxis::Y, spin);
                            shown.insert(k, Shown { entity, spin });
                            set_turning(&k, true);
                            fresh.push(k);
                        }
                        Err(e) => {
                            flint_plugin::warn!("could not show a turning part: {e}");
                        }
                    }
                }
            }
        }
        if !fresh.is_empty() {
            for (k, s) in shown.iter() {
                if fresh.iter().any(|f| near(f, k)) {
                    let _ = server::spin_model(s.entity, ModelAxis::Y, 0.0);
                    let _ = server::spin_model(s.entity, ModelAxis::Y, s.spin);
                }
            }
        }
    });
}

/// Close enough that a player looking at one sees the other (and parts that turn together
/// are seldom further apart).
fn near(a: &Key, b: &Key) -> bool {
    a.0 == b.0 && (a.1.x - b.1.x).abs() <= RESYNC && (a.1.y - b.1.y).abs() <= RESYNC && (a.1.z - b.1.z).abs() <= RESYNC
}

/// How far around a new turning part the models start their turn again with it, in blocks.
const RESYNC: i32 = 48;

/// Puts the blocks at these places back to their own look and takes their models away
/// (before a structure lifts them, so it carries parts that can be seen).
pub fn settle(dim: u8, blocks: &[Pos]) {
    SHOWN.with(|s| {
        let mut shown = s.borrow_mut();
        for p in blocks {
            let k = (dim, *p);
            match shown.remove(&k) {
                Some(s) => hide(&k, s),
                None => set_turning(&k, false),
            }
        }
    });
}

/// All models away and every block back to its own look (when the plugin stops, so the
/// world keeps no models of ours).
pub fn hide_all() {
    SHOWN.with(|s| {
        for (k, m) in s.borrow_mut().drain() {
            hide(&k, m);
        }
    });
}

/// The entities that are our spinning models.
pub fn shown() -> std::collections::HashSet<i32> {
    SHOWN.with(|s| s.borrow().values().map(|m| m.entity).collect())
}

/// Whether an entity is one of our spinning models.
pub fn is_shown(entity: i32) -> bool {
    SHOWN.with(|s| s.borrow().values().any(|m| m.entity == entity))
}

/// A chunk's entities came back: models of ours that were saved with it (the server
/// stopped before we took them away) go, and the blocks they stood in look as they should.
pub fn clear_stale(c: &Create, chunk: &ChunkPos) {
    let dim = crate::state::dim_id(chunk.dimension);
    let mut any = false;
    for k in &c.parts.of(&DRAWN).collect::<Vec<_>>() {
        if k.0 != dim || k.1.x >> 4 != chunk.x || k.1.z >> 4 != chunk.z {
            continue;
        }
        any = true;
        let shown = SHOWN.with(|s| s.borrow().get(k).map(|m| m.entity));
        for ent in server::entities_near(state::block_pos(k).center(), 0.3) {
            if Some(ent.id) != shown && ent.kind.contains("display") {
                let _ = server::remove_entity(ent.id);
            }
        }
        if shown.is_none() {
            set_turning(k, false);
        }
    }
    let _ = any;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_with_a_look_is_drawn() {
        for d in crate::blocks::DEFS {
            assert_eq!(look_of(d.kind).is_some(), DRAWN.contains(&d.kind), "{:?}", d.kind);
        }
    }
}
