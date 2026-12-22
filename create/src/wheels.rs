//! The large water wheel (`LargeWaterWheelBlock`): three blocks across, its eight outer
//! blocks are structure blocks put down a tick after it (`tick`), and the wheel breaks if
//! something solid is in the way. Water flowing past its rim, two blocks out, turns it at
//! 4 RPM with 128 SU per RPM. Breaking any structure block breaks the wheel.

use flint_plugin::prelude::*;

use crate::kinetics::{Axis, Dir, Kind, Pos};
use crate::plugin::Create;
use crate::state::{self, Key};
use crate::world;

pub const STRUCTURE: &str = "create:water_wheel_structure";

/// The eight blocks around the wheel's centre, in its plane.
pub fn ring(k: Key, axis: Axis) -> Vec<Key> {
    let mut out = Vec::new();
    for a in -1..=1 {
        for b in -1..=1 {
            if a == 0 && b == 0 {
                continue;
            }
            let p = match axis {
                Axis::X => k.1.add(0, a, b),
                Axis::Y => k.1.add(a, 0, b),
                Axis::Z => k.1.add(a, b, 0),
            };
            out.push((k.0, p));
        }
    }
    out
}

/// A large wheel was added: its structure goes down at the next tick.
pub fn added(c: &mut Create, k: Key) {
    c.wheels_pending.insert(k);
}

/// Puts down the structure of wheels added since the last tick; a wheel with something
/// solid in its way breaks without dropping (as Create's does).
pub fn tick(c: &mut Create) {
    let pending: Vec<Key> = c.wheels_pending.drain().collect();
    for k in pending {
        let Some(axis) = c.parts.get(&k).filter(|e| e.part.kind == Kind::LargeWaterWheel).map(|e| e.part.rotation_axis()) else { continue };
        if !world::loaded(&k) {
            c.wheels_pending.insert(k);
            continue;
        }
        let ring = ring(k, axis);
        let blocked = ring.iter().any(|r| {
            let s = server::get_block(state::block_pos(r));
            !(world::id(&s) == STRUCTURE || (world::is_passable(&s) && !s.starts_with("create:")))
        });
        if blocked {
            let _ = server::set_block(state::block_pos(&k), "minecraft:air");
            c.remove_part(k);
            continue;
        }
        for r in ring {
            let pos = state::block_pos(&r);
            if world::id(&server::get_block(pos)) != STRUCTURE {
                let _ = server::set_block(pos, STRUCTURE);
            }
            c.wheel_structs.insert(r, k);
        }
    }
}

/// A large wheel is gone: so is its structure.
pub fn removed(c: &mut Create, k: Key) {
    c.wheels_pending.remove(&k);
    let ring: Vec<Key> = c.wheel_structs.iter().filter(|(_, m)| **m == k).map(|(r, _)| *r).collect();
    for r in ring {
        c.wheel_structs.remove(&r);
        let pos = state::block_pos(&r);
        if world::id(&server::get_block(pos)) == STRUCTURE {
            let _ = server::set_block(pos, "minecraft:air");
        }
    }
}

/// A structure block was broken (or replaced): the wheel goes, dropping itself unless
/// the player is in creative.
pub fn structure_broken(c: &mut Create, r: Key, drop: bool) {
    let Some(k) = c.wheel_structs.remove(&r) else { return };
    let pos = state::block_pos(&k);
    let _ = server::set_block(pos, "minecraft:air");
    c.remove_part(k);
    if drop {
        let _ = server::drop_item(&ItemStack::new("create:large_water_wheel", 1), pos.center());
    }
}

/// A structure block replaced some other way than by a player breaking it (a command, an
/// explosion): the wheel goes too, dropping itself.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    if world::id(old) == STRUCTURE && world::id(new) != STRUCTURE {
        let r = state::key(&pos);
        if c.wheel_structs.contains_key(&r) {
            structure_broken(c, r, true);
        }
    }
}

/// `WaterWheelBlockEntity.LARGE_OFFSETS`: two blocks out from the centre on each side
/// across the axis, and one to either side of those.
pub fn flow(k: &Key, axis: Axis) -> i32 {
    let mut offsets: Vec<(i32, i32, i32)> = Vec::new();
    for d in Dir::ALL {
        if d.axis() == axis {
            continue;
        }
        let (x, y, z) = d.normal();
        offsets.push((2 * x, 2 * y, 2 * z));
        for d2 in Dir::ALL {
            if d2.axis() == axis || d2.axis() == d.axis() {
                continue;
            }
            let (a, b, cc) = d2.normal();
            offsets.push((2 * x + a, 2 * y + b, 2 * z + cc));
        }
    }
    world::wheel_flow(k, axis, &offsets)
}

#[allow(dead_code)]
fn _pos(p: Pos) -> Pos {
    p
}
