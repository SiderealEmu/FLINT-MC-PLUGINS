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
use std::collections::HashMap;

use flint_plugin::prelude::*;

use crate::kinetics::{Axis, Kind, Orient, Pos};
use crate::plugin::Create;
use crate::state::{self, Key};
use crate::world;

macro_rules! model {
    ($name:literal) => {
        include_str!(concat!("../assets/models/", $name, ".json"))
    };
}
macro_rules! pic {
    ($name:literal) => {
        include_bytes!(concat!("../assets/models/", $name, ".png")) as &'static [u8]
    };
}

/// The models of turning parts, for `Content`.
pub fn models() -> Vec<CustomModel> {
    let wheel = |name: &str, json: &str| {
        CustomModel::new(name, json).texture("axle", pic!("axle")).texture("wheel", pic!("wheel")).texture("tooth", pic!("tooth")).texture("hub", pic!("hub"))
    };
    vec![
        CustomModel::new("shaft", model!("shaft")).texture("axle", pic!("axle")),
        wheel("cogwheel", model!("cogwheel")),
        wheel("large_cogwheel", model!("large_cogwheel")),
        CustomModel::new("blank", model!("blank")).texture("clear", pic!("clear")),
    ]
}

/// The model a kind of part is drawn with, if it has one.
pub fn model_of(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Shaft => "shaft",
        Kind::Cogwheel => "cogwheel",
        Kind::LargeCogwheel => "large_cogwheel",
        _ => return None,
    })
}

/// The property a turning part's block shows nothing with.
pub const TURNING: &str = "turning";

/// A part's block as it stands with its own model (`still`) or with nothing (`turning`).
pub fn with_turning(block: &str, on: bool) -> String {
    world::with_prop(block, TURNING, if on { "turning" } else { "still" })
}

/// How fast a model spins, in degrees a tick round its own y axis, for a part turning at
/// `rpm` round `axis`. Posed along z its y runs north, so it spins the other way round.
pub fn degrees(rpm: f32, axis: Axis) -> f32 {
    let d = rpm * 360.0 / 60.0 / 20.0;
    if axis == Axis::Z { -d } else { d }
}

fn pose(axis: Axis) -> ModelPose {
    ModelPose::along(match axis {
        Axis::X => ModelAxis::X,
        Axis::Y => ModelAxis::Y,
        Axis::Z => ModelAxis::Z,
    })
}

#[derive(Clone, Copy)]
struct Shown {
    entity: i32,
    spin: f32,
}

thread_local! {
    /// The spinning models standing in parts' places.
    static SHOWN: RefCell<HashMap<Key, Shown>> = RefCell::new(HashMap::new());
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
    let mut want: HashMap<Key, (&'static str, Axis, f32)> = HashMap::new();
    for (k, e) in &c.parts {
        let Some(m) = model_of(e.part.kind) else { continue };
        let rpm = c.speed_at(k);
        if rpm == 0.0 || !world::loaded(k) {
            continue;
        }
        let at = state::block_pos(k).center();
        if !world::in_play(&at) {
            continue;
        }
        let axis = match e.part.orient {
            Orient::Axis(a) => a,
            _ => e.part.rotation_axis(),
        };
        want.insert(*k, (m, axis, degrees(rpm, axis)));
    }
    SHOWN.with(|s| {
        let mut shown = s.borrow_mut();
        let gone: Vec<Key> = shown.keys().filter(|k| !want.contains_key(*k)).copied().collect();
        for k in gone {
            let s = shown.remove(&k).unwrap();
            hide(&k, s);
        }
        for (k, (m, axis, spin)) in want {
            match shown.get(&k).copied() {
                Some(s) if server::get_entity(s.entity).is_some() => {
                    if s.spin != spin {
                        let _ = server::spin_model(s.entity, ModelAxis::Y, spin);
                        shown.insert(k, Shown { spin, ..s });
                    }
                }
                _ => {
                    let at = state::block_pos(&k).center();
                    match server::spawn_model(&format!("create:{m}"), at, pose(axis)) {
                        Ok(entity) => {
                            let _ = server::spin_model(entity, ModelAxis::Y, spin);
                            shown.insert(k, Shown { entity, spin });
                            set_turning(&k, true);
                        }
                        Err(e) => {
                            flint_plugin::warn!("could not show a turning part: {e}");
                        }
                    }
                }
            }
        }
    });
}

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

/// Whether an entity is one of our spinning models.
pub fn is_shown(entity: i32) -> bool {
    SHOWN.with(|s| s.borrow().values().any(|m| m.entity == entity))
}

/// A chunk's entities came back: models of ours that were saved with it (the server
/// stopped before we took them away) go, and the blocks they stood in look as they should.
pub fn clear_stale(c: &Create, chunk: &ChunkPos) {
    let dim = crate::state::dim_id(chunk.dimension);
    let mut any = false;
    for (k, e) in &c.parts {
        if k.0 != dim || k.1.x >> 4 != chunk.x || k.1.z >> 4 != chunk.z || model_of(e.part.kind).is_none() {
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
