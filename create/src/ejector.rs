//! The weighted ejector (`EjectorBlockEntity`, `EntityLauncher`): a depot on a spring. While
//! it turns it winds its lid down; charged, it throws whatever lands on it (items, and mobs
//! or players standing on it) along a trajectory to its target, a set distance ahead and up
//! or down. Redstone holds it.

use crate::deployer::{self, Depot};
use crate::inv;
use crate::kinetics::{Dir, Orient};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    Charged,
    Launching,
    #[default]
    Retracting,
}

#[derive(Clone, Debug)]
pub struct Ejector {
    pub phase: Phase,
    /// The lid: 1 open (just fired), 0 wound down.
    pub lid: f32,
    /// Blocks ahead and up to the target (`horizontalDistance`, `verticalDistance`).
    pub ahead: i32,
    pub up: i32,
}

impl Default for Ejector {
    fn default() -> Self {
        Ejector { phase: Phase::Retracting, lid: 1.0, ahead: 1, up: 0 }
    }
}

/// An item in flight, to put into what it lands on (`launchedItems`).
#[derive(Clone, Debug)]
pub struct Flight {
    pub entity: i32,
    pub target: Key,
    pub ticks: i32,
}

/// `EntityLauncher.recalculateTrajectory`: the starting motion along and up.
pub fn trajectory(ahead: i32, up: i32) -> (f64, f64, f64) {
    let x = ahead as f64;
    let y = up as f64;
    let x_error = (-0.0007 * (x + 0.5).powi(2) + 0.484) - (y.min(5.0) / 5.0) * (0.076 * x - 0.0014 * x * x).min(1.0);
    let y_peak = (y + (x + 0.5) / 8.0).max(0.0) + if x <= 1.0 { 1.0 } else { 4.0 };
    let y_motion = (2.0 * y_peak / 13.0).sqrt() + 0.015 * y_peak;
    let t_peak = (98.0 / (25.0 * y_motion + 98.0)).ln() / (2.0 * 7f64.ln() - 2.0 * 5f64.ln() - 2f64.ln());
    let ticks = (y_peak - y_motion).sqrt() * 4.87 + 0.115 * (y_peak - y_motion) + t_peak;
    let x_motion = (x - x_error + 0.5) / (-10.6033 * (-1.0 + 0.91f64.powf(ticks)));
    (x_motion, y_motion, ticks)
}

/// Ejector settings are kept beside its depot row, under the dimension number plus 100
/// (one row per position in the table).
pub fn save_ejector(k: &Key, e: &Ejector) {
    save_thing(&(k.0 + 100, k.1), "ejector", format!("{}|{}", e.ahead, e.up));
}

pub fn load_ejector(data: &str) -> Ejector {
    let (a, u) = data.split_once('|').unwrap_or(("1", "0"));
    Ejector { ahead: a.parse().unwrap_or(1), up: u.parse().unwrap_or(0), ..Default::default() }
}

/// A new ejector part: it holds items like a depot.
pub fn added(c: &mut Create, k: Key) {
    if !c.ejectors.contains_key(&k) {
        let e = Ejector::default();
        save_ejector(&k, &e);
        c.ejectors.insert(k, e);
    }
    c.depots.entry(k).or_insert_with(Depot::default);
}

pub fn removed(c: &mut Create, k: &Key) {
    c.ejectors.remove(k);
    delete_thing(&(k.0 + 100, k.1));
    delete_thing(k);
    if let Some(d) = c.depots.remove(k) {
        if let Some(id) = d.shown {
            server::remove_entity(id);
        }
        let at = state::block_pos(k).center();
        for s in d.held.into_iter().chain(d.outputs) {
            let _ = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(64) as u8), at);
        }
    }
}

/// Whether the ejector takes items now (`depotBehaviour.canAcceptItems`).
pub fn accepts(c: &Create, k: &Key) -> bool {
    c.ejectors.get(k).map_or(true, |e| e.phase == Phase::Charged)
}

fn facing(c: &Create, k: &Key) -> Dir {
    match c.parts.get(k).map(|e| e.part.orient) {
        Some(Orient::Facing(d)) => d,
        _ => Dir::North,
    }
}

/// `getWindUpSpeed`.
fn wind_up(speed: f32, e: &Ejector) -> f32 {
    let f = speed.abs() / 256.0;
    let (h, v) = (e.ahead as f32, e.up as f32);
    if h == 0.0 && v == 0.0 { f } else { f / (h * h + v * v).sqrt() }
}

/// `EjectorBlockEntity.tick` for one ejector.
pub fn tick(c: &mut Create, k: Key, speed: f32) {
    let Some(e) = c.ejectors.get(&k).cloned() else {
        added(c, k);
        return;
    };
    match e.phase {
        Phase::Launching => {
            // The lid flies open in a few ticks (chasing 1 at 0.8).
            let ej = c.ejectors.get_mut(&k).unwrap();
            ej.lid += (1.0 - ej.lid) * 0.8;
            if ej.lid > 1.0 - 1.0 / 16.0 {
                ej.phase = Phase::Retracting;
                ej.lid = 1.0;
            }
        }
        Phase::Retracting => {
            if speed == 0.0 {
                return;
            }
            let ej = c.ejectors.get_mut(&k).unwrap();
            ej.lid = (ej.lid - wind_up(speed, &e)).clamp(0.0, 1.0);
            if c.tick % 4 == 0 {
                server::play_sound("minecraft:block.wooden_button.click_off", state::block_pos(&k).center(), 0.05, 1.5 - ej.lid, None);
            }
            if ej.lid == 0.0 {
                ej.phase = Phase::Charged;
            }
        }
        Phase::Charged => {
            if world::powered(&k) {
                return;
            }
            let pos = state::block_pos(&k);
            let has_item = c.depots.get(&k).is_some_and(|d| d.held.is_some() || !d.outputs.is_empty());
            let riders: Vec<Entity> = server::entities_near(pos.center().offset(0.0, 0.5, 0.0), 1.2)
                .into_iter()
                .filter(|en| en.kind != "minecraft:item" && !deployer::is_shown(en.id))
                .filter(|en| {
                    let l = en.location;
                    (l.x - (pos.x as f64 + 0.5)).abs() < 0.5 - 1.0 / 16.0 && (l.z - (pos.z as f64 + 0.5)).abs() < 0.5 - 1.0 / 16.0 && l.y >= pos.y as f64 + 0.9 && l.y < pos.y as f64 + 1.3
                })
                .collect();
            if !has_item && riders.is_empty() {
                return;
            }
            launch(c, k, &e, &riders);
        }
    }
}

/// `activate`: throw what is on it.
fn launch(c: &mut Create, k: Key, e: &Ejector, riders: &[Entity]) {
    let dir = facing(c, &k);
    let n = dir.normal();
    let (xm, ym, ticks) = trajectory(e.ahead.max(0), e.up);
    let vel = Vec3::new(n.0 as f64 * xm * 0.91, ym * 0.98, n.2 as f64 * xm * 0.91);
    let pos = state::block_pos(&k);
    let start = Location::in_dimension(pos.dimension, pos.x as f64 + 0.5, pos.y as f64 + 1.0, pos.z as f64 + 0.5);
    let target: Key = (k.0, k.1.add(n.0 * e.ahead, e.up, n.2 * e.ahead));
    // Items on it.
    let mut stacks = Vec::new();
    if let Some(d) = c.depots.get_mut(&k) {
        stacks.extend(d.held.take());
        stacks.extend(std::mem::take(&mut d.outputs));
        if let Some(id) = d.shown.take() {
            server::remove_entity(id);
        }
        let dd = d.clone();
        deployer::save_depot(&k, &dd);
    }
    for s in stacks {
        if let Ok(id) = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(64) as u8), start) {
            server::set_velocity(id, vel);
            c.flights.push(Flight { entity: id, target, ticks: ticks.ceil() as i32 });
        }
    }
    // Mobs and players standing on it.
    for r in riders {
        if let Some(p) = server::get_player(r.id).filter(|_| e.ahead > 30) {
            crate::advancements::award(c, &p.name, "ejector_maxed");
        }
        let mut at = start;
        at.yaw = r.location.yaw;
        at.pitch = r.location.pitch;
        server::teleport(r.id, at);
        server::set_velocity(r.id, vel);
    }
    let ej = c.ejectors.get_mut(&k).unwrap();
    ej.phase = Phase::Launching;
    server::play_sound("minecraft:block.wooden_trapdoor.close", pos.center(), 0.35, 1.0, None);
    server::play_sound("minecraft:block.chest.open", pos.center(), 0.1, 1.4, None);
}

/// Items in flight land: those that reach a block that holds items go into it
/// (`EjectorBlockEntity.tickLaunchedItems` → `addToTarget`).
pub fn tick_flights(c: &mut Create) {
    let mut keep = Vec::new();
    for mut f in std::mem::take(&mut c.flights) {
        f.ticks -= 1;
        if f.ticks > 0 {
            keep.push(f);
            continue;
        }
        let Some(en) = server::get_entity(f.entity) else { continue };
        let Some(item) = en.item else { continue };
        // Into the target block, or the block it rests on.
        for t in [f.target, (f.target.0, f.target.1.add(0, -1, 0))] {
            if !inv::has_inventory(c, &t) || !accepts(c, &t) {
                continue;
            }
            let left = inv::insert(c, &t, &item.id, item.count as u32, false);
            if left == 0 {
                server::remove_entity(f.entity);
            } else if left != item.count as u32 {
                let _ = server::set_item_entity(f.entity, &crate::assembly::stack(&item.id, left as u8));
            }
            break;
        }
    }
    c.flights = keep;
}

/// Right-click with an empty hand: set where it throws.
pub fn form(player: &Player, e: &Ejector) -> Result<u32, String> {
    let form = Form::input("Weighted Ejector")
        .label("Where it throws: blocks ahead of it, and up (or down).")
        .slider("Ahead", 0.0, 32.0, 1.0, e.ahead as f32)
        .slider("Up", -32.0, 32.0, 1.0, e.up as f32)
        .submit("Set");
    panels::show_form(player, &form)
}

/// Where an ejector at `k` throws to reach `target` (`EjectorTargetHandler`): it must be in
/// line with it along x or z, not straight above or below, and within 32 blocks. The way
/// it faces, and how far ahead and up.
pub fn aim(target: Key, k: Key) -> Option<(Dir, i32, i32)> {
    let (dx, dz) = (target.1.x - k.1.x, target.1.z - k.1.z);
    if target.0 != k.0 || (dx == 0 && dz == 0) || dx.abs() > 32 || dz.abs() > 32 {
        return None;
    }
    let d = match (dx, dz) {
        (0, z) if z > 0 => Dir::South,
        (0, _) => Dir::North,
        (x, 0) if x > 0 => Dir::East,
        (_, 0) => Dir::West,
        _ => return None,
    };
    Some((d, (dx + dz).abs(), target.1.y - k.1.y))
}

pub fn set_target(c: &mut Create, k: Key, ahead: i32, up: i32) {
    if let Some(e) = c.ejectors.get_mut(&k) {
        e.ahead = ahead.clamp(0, 32);
        e.up = up.clamp(-32, 32);
        let e = e.clone();
        save_ejector(&k, &e);
    }
}

pub fn describe(e: &Ejector) -> String {
    let phase = match e.phase {
        Phase::Charged => "charged",
        Phase::Launching => "throwing",
        Phase::Retracting => "winding up",
    };
    format!(" §7| {phase} §7| throws §f{} ahead, {} up", e.ahead, e.up)
}
