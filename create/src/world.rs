//! Reading the world around parts: redstone power, flowing water, what a player looks at.
//!
//! Flint's plugin API gives block states as text (`minecraft:water[level=3]`), so these
//! work them out the way vanilla does from those states. A fluid's flow stands in for a call
//! the API does not have yet (see docs/API-GAPS.md).

use crate::kinetics::{Axis, Dir, Pos};
use crate::state::{self, Key, QuickHash};
use flint_plugin::prelude::*;
use std::collections::HashSet;
use std::rc::Rc;

thread_local! {
    /// The players as they were when this tick first asked for them.
    static PLAYERS: std::cell::RefCell<Option<Rc<Vec<Player>>>> = std::cell::RefCell::default();
    /// The chunks that `loaded` found in the world this tick. None outside of a tick, when it asks each time.
    static LOADED: std::cell::RefCell<Option<HashSet<(u8, i32, i32), QuickHash>>> = std::cell::RefCell::default();
    /// How many nozzles went up since the start (`nozzles_placed`).
    static NOZZLES: std::cell::Cell<u32> = std::cell::Cell::default();
}

/// Once a tick: `players` and `in_play` are to ask anew who is there.
pub fn forget_players() {
    PLAYERS.with(|p| p.borrow_mut().take());
}

/// While Create does its work of a tick, no chunk goes: `loaded` need not ask again about one that is there.
pub fn tick_begins() {
    LOADED.with(|l| l.borrow_mut().get_or_insert_default().clear());
}

/// Between ticks `loaded` asks the server each time.
pub fn tick_ends() {
    LOADED.with(|l| l.borrow_mut().take());
}

pub const NOZZLE: &str = "create:nozzle";

/// Changes whenever a nozzle is put anywhere, so that a fan without one need not look for it.
pub fn nozzles_placed() -> u32 {
    NOZZLES.with(|n| n.get())
}

pub fn nozzle_placed() {
    NOZZLES.with(|n| n.set(n.get().wrapping_add(1)));
}

/// Everybody online, as this tick found them. For what runs every tick: asking the server
/// again copies every player over again, once for each belt and fan.
pub fn players() -> Rc<Vec<Player>> {
    PLAYERS.with(|p| p.borrow_mut().get_or_insert_with(|| Rc::new(server::online_players())).clone())
}

/// Whether the entities around a place are surely in the world: a player is within four
/// chunks. Flint puts entities away with their chunk some way out while the chunk's blocks
/// stay loaded, so an item shown on a belt or depot out there is gone without anyone taking
/// it; showing it again would only have it put away again, and saved once more each time.
pub fn in_play(at: &Location) -> bool {
    players().iter().map(|p| &p.location).any(|l| l.dimension == at.dimension && (l.x - at.x).abs() < 64.0 && (l.z - at.z).abs() < 64.0)
}

pub fn loaded(k: &Key) -> bool {
    let chunk = (k.0, k.1.x >> 4, k.1.z >> 4);
    if LOADED.with(|l| l.borrow().as_ref().is_some_and(|l| l.contains(&chunk))) {
        return true;
    }
    let is = server::is_loaded(state::block_pos(k));
    if is {
        LOADED.with(|l| l.borrow_mut().as_mut().map(|l| l.insert(chunk)));
    }
    is
}

pub fn block_at(k: &Key, p: Pos) -> String {
    server::get_block(state::at(k, p))
}

/// The block's id without its state.
pub fn id(state: &str) -> &str {
    state.split('[').next().unwrap_or(state)
}

/// A block state with one property set (`open=true` on a door); unchanged if it has none.
pub fn with_prop(state: &str, name: &str, value: &str) -> String {
    let Some((id, rest)) = state.split_once('[') else { return state.to_string() };
    let inner = rest.strip_suffix(']').unwrap_or(rest);
    let parts: Vec<String> = inner
        .split(',')
        .map(|kv| match kv.split_once('=') {
            Some((k, _)) if k == name => format!("{k}={value}"),
            _ => kv.to_string(),
        })
        .collect();
    format!("{id}[{}]", parts.join(","))
}

/// One property of a block state (`level` of `minecraft:water[level=3]`).
pub fn prop<'a>(state: &'a str, name: &str) -> Option<&'a str> {
    let inner = state.split_once('[')?.1.strip_suffix(']')?;
    inner.split(',').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == name).then_some(v)
    })
}

pub fn is_air(s: &str) -> bool {
    matches!(id(s), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

/// Blocks a player, an item or air passes through (an approximation of "has no
/// collision": vanilla's shapes are not in the API).
pub fn is_passable(s: &str) -> bool {
    if is_air(s) || fluid(s).is_some() {
        return true;
    }
    let i = id(s);
    const SOFT: &[&str] = &[
        "grass", "fern", "flower", "torch", "sapling", "button", "lever", "rail", "redstone_wire", "carpet", "tripwire",
        "vine", "dead_bush", "mushroom", "sign", "banner", "pressure_plate", "snow[layers=1]", "seagrass", "kelp",
        "sugar_cane", "wheat", "carrots", "potatoes", "beetroots", "dandelion", "poppy", "tulip", "orchid", "allium",
        "bluet", "daisy", "cornflower", "lily_of_the_valley", "fire", "light", "structure_void", "cobweb", "glow_lichen",
    ];
    SOFT.iter().any(|w| i.contains(w)) && !i.contains("_block") && !i.contains("grass_block")
}

/// A fluid in a block: water or lava, and its amount (8 for a source or falling fluid, less
/// as it spreads), and whether it falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fluid {
    pub lava: bool,
    pub amount: u8,
    pub falling: bool,
}

pub fn fluid(s: &str) -> Option<Fluid> {
    let i = id(s);
    let lava = match i {
        "minecraft:water" | "minecraft:bubble_column" => false,
        "minecraft:lava" => true,
        _ => {
            if prop(s, "waterlogged") == Some("true") || matches!(i, "minecraft:seagrass" | "minecraft:tall_seagrass" | "minecraft:kelp" | "minecraft:kelp_plant") {
                return Some(Fluid { lava: false, amount: 8, falling: false });
            }
            return None;
        }
    };
    let level: u8 = prop(s, "level").and_then(|l| l.parse().ok()).unwrap_or(0);
    Some(match level {
        0 => Fluid { lava, amount: 8, falling: false },
        1..=7 => Fluid { lava, amount: 8 - level, falling: false },
        _ => Fluid { lava, amount: 8, falling: true },
    })
}

fn own_height(f: Option<Fluid>) -> f64 {
    f.map(|f| f.amount as f64 / 9.0).unwrap_or(0.0)
}

/// Vanilla's `FlowingFluid.getFlow`: which way the fluid at `p` pushes.
pub fn flow_at(k: &Key, p: Pos) -> [f64; 3] {
    let here_state = block_at(k, p);
    if id(&here_state) == "minecraft:bubble_column" {
        let down = prop(&here_state, "drag") == Some("true");
        return [0.0, if down { -1.0 } else { 1.0 }, 0.0];
    }
    let Some(here) = fluid(&here_state) else { return [0.0; 3] };
    let same = |f: Option<Fluid>| f.is_none() || f.is_some_and(|f| f.lava == here.lava);
    let (mut dx, mut dz) = (0.0, 0.0);
    for d in [Dir::North, Dir::South, Dir::West, Dir::East] {
        let np = p.offset(d);
        let ns = block_at(k, np);
        let nf = fluid(&ns);
        if !same(nf) {
            continue;
        }
        let f = own_height(nf);
        let mut diff = 0.0;
        if f == 0.0 {
            if is_passable(&ns) {
                let below = fluid(&block_at(k, np.offset(Dir::Down)));
                if same(below) {
                    let fb = own_height(below);
                    if fb > 0.0 {
                        diff = own_height(Some(here)) - (fb - 0.888_888_9);
                    }
                }
            }
        } else {
            diff = own_height(Some(here)) - f;
        }
        let (x, _, z) = d.normal();
        dx += x as f64 * diff;
        dz += z as f64 * diff;
    }
    let mut v = [dx, 0.0, dz];
    if here.falling {
        v = normalize(v);
        v[1] -= 6.0;
    }
    normalize(v)
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-4 { [0.0; 3] } else { [v[0] / l, v[1] / l, v[2] / l] }
}

/// Create's `VecHelper.rotate` by 90 degrees about an axis.
fn rotate90(v: [f64; 3], axis: Axis) -> [f64; 3] {
    let [x, y, z] = v;
    match axis {
        Axis::X => [x, -z, y],
        Axis::Y => [z, y, -x],
        Axis::Z => [-y, x, z],
    }
}

/// `WaterWheelBlockEntity.determineAndApplyFlowScore` for a small wheel: each fluid
/// flowing past one of its four rims pushes it one way or the other.
pub fn water_wheel_flow(k: &Key, axis: Axis) -> i32 {
    let offsets: Vec<(i32, i32, i32)> = Dir::ALL.iter().filter(|d| d.axis() != axis).map(|d| d.normal()).collect();
    wheel_flow(k, axis, &offsets)
}

/// `determineAndApplyFlowScore`: water flowing past each offset pushes the wheel one way
/// or the other, by how it lines up with the wheel's turn there.
pub fn wheel_flow(k: &Key, axis: Axis, offsets: &[(i32, i32, i32)]) -> i32 {
    let mut score = 0;
    for &(ox, oy, oz) in offsets {
        let p = k.1.add(ox, oy, oz);
        let mut flow = flow_at(k, p);
        // Only flow across the wheel's plane counts.
        match axis {
            Axis::X => flow[0] = 0.0,
            Axis::Y => flow[1] = 0.0,
            Axis::Z => flow[2] = 0.0,
        }
        let flow = normalize(flow);
        if flow == [0.0; 3] {
            continue;
        }
        let motion = rotate90(normalize([ox as f64, oy as f64, oz as f64]), axis);
        let dot = flow[0] * motion[0] + flow[1] * motion[1] + flow[2] * motion[2];
        if dot.abs() > 0.5 {
            score += dot.signum() as i32;
            if fluid(&block_at(k, p)).is_some_and(|f| f.lava) {
                crate::advancements::note(k, "lava_wheel_00000");
            }
        }
    }
    score
}

/// Whether redstone powers a block (vanilla's `hasNeighborSignal`).
pub fn powered(k: &Key) -> bool {
    server::redstone_power(state::block_pos(k)) > 0
}

/// The block a player looks at, within `range` blocks (a ray from their eyes; the API has
/// no ray cast yet).
pub fn looked_at(p: &Player, range: f64) -> Option<BlockPos> {
    looked_through(p, range).into_iter().find(|&pos| {
        let s = server::get_block(pos);
        !is_passable(&s) || s.starts_with("create:")
    })
}

/// The blocks a player's look goes through, the nearest first.
pub fn looked_through(p: &Player, range: f64) -> Vec<BlockPos> {
    let mut out = Vec::new();
    let l = p.location;
    let eye = if p.sneaking { 1.27 } else { 1.62 };
    let (yr, pr) = ((l.yaw as f64).to_radians(), (l.pitch as f64).to_radians());
    let dir = [-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos()];
    let start = [l.x, l.y + eye, l.z];
    let mut last: Option<(i32, i32, i32)> = None;
    let steps = (range / 0.1) as i32;
    for i in 0..=steps {
        let t = i as f64 * 0.1;
        let c = ((start[0] + dir[0] * t).floor() as i32, (start[1] + dir[1] * t).floor() as i32, (start[2] + dir[2] * t).floor() as i32);
        if Some(c) == last {
            continue;
        }
        last = Some(c);
        out.push(BlockPos::in_dimension(l.dimension, c.0, c.1, c.2));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states() {
        assert_eq!(prop("minecraft:water[level=3]", "level"), Some("3"));
        assert_eq!(prop("minecraft:lever[face=wall,facing=north,powered=true]", "powered"), Some("true"));
        assert_eq!(id("minecraft:water[level=3]"), "minecraft:water");
        assert_eq!(fluid("minecraft:water[level=0]"), Some(Fluid { lava: false, amount: 8, falling: false }));
        assert_eq!(fluid("minecraft:water[level=9]").unwrap().falling, true);
        assert_eq!(fluid("minecraft:oak_stairs[waterlogged=true]").unwrap().amount, 8);
        assert!(fluid("minecraft:stone").is_none());
    }

    #[test]
    fn rotation() {
        // Rotating "up" by 90 degrees about x gives south... in Create's convention, -z.
        assert_eq!(rotate90([0.0, 1.0, 0.0], Axis::X), [0.0, 0.0, 1.0]);
        assert_eq!(rotate90([1.0, 0.0, 0.0], Axis::Y), [0.0, 0.0, -1.0]);
    }
}
