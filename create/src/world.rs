//! Reading the world around parts: redstone power, flowing water, what a player looks at.
//!
//! Flint's plugin API gives block states as text (`minecraft:water[level=3]`), so these
//! work them out the way vanilla does from those states. Two of them stand in for calls
//! the API does not have yet (see docs/API-GAPS.md): redstone power, and a fluid's flow.

use crate::kinetics::{Axis, Dir, Pos};
use crate::state::{self, Key};
use flint_plugin::prelude::*;

pub fn loaded(k: &Key) -> bool {
    server::is_loaded(state::block_pos(k))
}

pub fn block_at(k: &Key, p: Pos) -> String {
    server::get_block(state::at(k, p))
}

/// The block's id without its state.
pub fn id(state: &str) -> &str {
    state.split('[').next().unwrap_or(state)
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
    let mut score = 0;
    for d in Dir::ALL {
        if d.axis() == axis {
            continue;
        }
        let p = k.1.offset(d);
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
        let (nx, ny, nz) = d.normal();
        let motion = rotate90([nx as f64, ny as f64, nz as f64], axis);
        let dot = flow[0] * motion[0] + flow[1] * motion[1] + flow[2] * motion[2];
        if dot.abs() > 0.5 {
            score += dot.signum() as i32;
        }
    }
    score
}

/// Whether redstone powers a block, read from its neighbours' states. This stands in for
/// vanilla's `hasNeighborSignal`, which the plugin API does not offer yet: it knows the
/// common sources (blocks of redstone, levers, buttons, plates, torches, wire, repeaters,
/// comparators, observers, targets, daylight sensors) but not power passed through a solid
/// block from behind it.
pub fn powered(k: &Key) -> bool {
    for d in Dir::ALL {
        let s = block_at(k, k.1.offset(d));
        let i = id(&s);
        let lit = prop(&s, "powered") == Some("true") || prop(&s, "lit") == Some("true");
        let power = prop(&s, "power").and_then(|p| p.parse::<u8>().ok()).unwrap_or(0);
        let on = match i {
            "minecraft:redstone_block" => true,
            "minecraft:redstone_wire" | "minecraft:daylight_detector" | "minecraft:target" | "minecraft:sculk_sensor" => power > 0,
            _ if i.ends_with("redstone_torch") || i.ends_with("redstone_wall_torch") => {
                // A torch does not power the block it hangs on (below it, or behind it).
                lit && !(i.ends_with("redstone_torch") && d == Dir::Down)
            }
            _ if i.ends_with("_button") || i.ends_with("pressure_plate") || i == "minecraft:lever" => lit,
            "minecraft:repeater" | "minecraft:comparator" | "minecraft:observer" => {
                // These power only the block they face.
                let facing = prop(&s, "facing").and_then(Dir::from_name);
                lit && match i {
                    // A repeater's `facing` points back at its input.
                    "minecraft:repeater" | "minecraft:comparator" => facing == Some(d),
                    _ => facing == Some(d),
                }
            }
            _ => false,
        };
        if on {
            return true;
        }
    }
    false
}

/// The block a player looks at, within `range` blocks (a ray from their eyes; the API has
/// no ray cast yet).
pub fn looked_at(p: &Player, range: f64) -> Option<BlockPos> {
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
        let pos = BlockPos::in_dimension(l.dimension, c.0, c.1, c.2);
        let s = server::get_block(pos);
        if !is_passable(&s) || s.starts_with("create:") {
            return Some(pos);
        }
    }
    None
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
