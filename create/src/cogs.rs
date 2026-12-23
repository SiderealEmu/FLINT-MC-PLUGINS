//! Placing cogwheels as Create does (`CogWheelBlock`, `CogwheelBlockItem`):
//!
//! - A cogwheel stands only where it can turn (`isValidCogwheelPosition`): nothing beside
//!   its rim may be a large cogwheel, and a large one may not have a small one beside its
//!   rim either. Beside a cog, a part whose axis points at it does not count. Small cogs side
//!   by side mesh; a small one meets a large one on the diagonal.
//! - Its axis (`getAxisForPlacement`): sneaking, the side clicked; a large one on a rotation
//!   speed controller lies across it; on a small cog, that cog's axis; else the one way a
//!   neighbour's shaft points at it; else the side clicked.
//! - Used on a cog, the item goes where it can mesh with it (the placement helpers): a
//!   small cog beside a small one, or on the diagonal of a large one; a large cog on the
//!   diagonal of a small one, or across the face of a large one (turned to mesh at right
//!   angles). Not when the shaft in the middle is clicked, nor sneaking.

use crate::kinetics::{Axis, Dir, Kind, Orient, Pos};
use crate::plugin::Create;
use flint_plugin::prelude::*;

/// Create's `isValidCogwheelPosition`.
pub fn valid(c: &Create, dim: u8, pos: Pos, large: bool, axis: Axis) -> bool {
    for d in Dir::ALL {
        if d.axis() == axis {
            continue;
        }
        let Some(n) = c.parts.get(&(dim, pos.offset(d))) else { continue };
        // A part whose axis runs this way (a cog lying across, a shaft) points at it.
        if let Orient::Axis(a) = n.part.orient {
            if a == d.axis() {
                continue;
            }
        }
        if n.part.is_large_cog() || (large && n.part.is_small_cog()) {
            return false;
        }
    }
    true
}

fn is_dedicated(kind: Kind) -> bool {
    matches!(kind, Kind::Cogwheel | Kind::LargeCogwheel)
}

/// `IPlacementHelper.orderedByDistance`: the sides `keep` lets through, nearest first to
/// the point clicked (`at`, 0 to 1 across the block).
fn ordered(at: Vec3, keep: impl Fn(Dir) -> bool) -> Vec<Dir> {
    let (hx, hy, hz) = (at.x - 0.5, at.y - 0.5, at.z - 0.5);
    let mut v: Vec<(Dir, f64)> = Dir::ALL
        .into_iter()
        .filter(|d| keep(*d))
        .map(|d| {
            let (x, y, z) = d.normal();
            (d, ((x as f64 - hx).powi(2) + (y as f64 - hy).powi(2) + (z as f64 - hz).powi(2)).sqrt())
        })
        .collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v.into_iter().map(|p| p.0).collect()
}

/// `DiagonalCogHelper.hitOnShaft`: the click landed on the shaft through the cog's middle.
fn on_shaft(at: Vec3, axis: Axis) -> bool {
    let inside = |v: f64| (5.0 / 16.0 - 0.001..=11.0 / 16.0 + 0.001).contains(&v);
    match axis {
        Axis::X => inside(at.y) && inside(at.z),
        Axis::Y => inside(at.x) && inside(at.z),
        Axis::Z => inside(at.x) && inside(at.y),
    }
}

fn free(dim: u8, p: Pos) -> bool {
    let b = server::get_block(crate::state::block_pos(&(dim, p)));
    b == "minecraft:air" || server::get_block_info(&b).is_some_and(|i| i.replaceable)
}

/// The placement helpers: where a cog item used on the cog at `on` goes, and lying which
/// way. None when no helper takes the click: it is then placed as usual.
pub fn helper(c: &Create, dim: u8, large: bool, on: Pos, at: Vec3) -> Option<(Pos, Axis)> {
    let target = c.parts.get(&(dim, on))?.part;
    if !(target.is_small_cog() || target.is_large_cog()) {
        return None;
    }
    let axis = target.rotation_axis();
    if on_shaft(at, axis) {
        return None;
    }
    let except = |a: Axis| ordered(at, move |d| d.axis() != a);
    if !large && !target.is_large_cog() {
        // `SmallCogHelper`: a small cog beside a small one, same axis.
        return except(axis).into_iter().map(|d| on.offset(d)).find(|p| valid(c, dim, *p, false, axis) && free(dim, *p)).map(|p| (p, axis));
    }
    if large && target.is_large_cog() {
        // `LargeCogHelper`: across the face of a large one, at right angles.
        let side = ordered(at, |d| d.axis() == axis)[0];
        return except(axis).into_iter().map(|d| (on.offset(d).offset(side), d.axis())).find(|(p, a)| valid(c, dim, *p, true, *a) && free(dim, *p));
    }
    // `DiagonalCogHelper`: cogs of two sizes on the diagonal, same axis. (Create checks the
    // spot as for a cog the size of the one clicked.)
    let all = except(axis);
    let closest = all[0];
    all.into_iter()
        .filter(|d| d.axis() != closest.axis())
        .map(|d| on.offset(d).offset(closest))
        .find(|p| free(dim, *p) && valid(c, dim, *p, target.is_large_cog(), axis))
        .map(|p| (p, axis))
}

/// `CogWheelBlock.getAxisForPlacement`. `on` is the block clicked and `face` its side.
pub fn axis(c: &Create, player: &Player, dim: u8, pos: Pos, large: bool, on: Pos, face: Dir) -> Axis {
    if player.sneaking {
        return face.axis();
    }
    if large {
        if let Some(n) = c.parts.get(&(dim, pos.offset(Dir::Down))).filter(|n| n.part.kind == Kind::SpeedController) {
            return if n.part.rotation_axis() == Axis::X { Axis::Z } else { Axis::X };
        }
    }
    if let Some(n) = c.parts.get(&(dim, on)).filter(|n| n.part.is_small_cog()) {
        return n.part.rotation_axis();
    }
    // `getPreferredAxis`: the one axis neighbours' shafts point along.
    let mut preferred: Option<Axis> = None;
    for d in Dir::ALL {
        let Some(n) = c.parts.get(&(dim, pos.offset(d))) else { continue };
        if n.part.has_shaft_towards(d.opposite()) {
            if preferred.is_some_and(|a| a != d.axis()) {
                preferred = None;
                break;
            }
            preferred = Some(d.axis());
        }
    }
    preferred.unwrap_or(face.axis())
}

/// Whether this placement is one of the dedicated cogwheels (the ones these rules are for).
pub fn is_cog(kind: Kind) -> bool {
    is_dedicated(kind)
}
