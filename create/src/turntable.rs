//! The turntable (`TurntableBlock.entityInside`): what stands on it turns with it.

use crate::kinetics::Kind;
use crate::plugin::Create;
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

/// Each tick, everything standing on a turning turntable turns about its middle: mobs and
/// items by `speed * 3 / 10` degrees, players by Create's `speed * 2 / 3` (less towards the
/// rim), and anyone off the middle is carried round with it.
pub fn tick(c: &mut Create) {
    let tables: Vec<(Key, f32)> = c.parts.iter().filter(|(_, e)| e.part.kind == Kind::Turntable).map(|(k, _)| (*k, c.speed_at(k))).collect();
    for (k, speed) in tables {
        if speed == 0.0 || !world::loaded(&k) {
            continue;
        }
        let top = state::block_pos(&k).center();
        let (cx, cy, cz) = (top.x, top.y + 0.5, top.z);
        for e in server::entities_near(Location { y: cy, ..top }, 1.2) {
            let l = e.location;
            if (l.y - cy).abs() > 0.1 || (l.x - cx).abs() > 0.5 || (l.z - cz).abs() > 0.5 {
                continue;
            }
            let step = (speed * 3.0 / 10.0).clamp(-16.0, 16.0) as f64;
            let (ox, oz) = (l.x - cx, l.z - cz);
            let a = (-step).to_radians();
            let (s, co) = a.sin_cos();
            // `VecHelper.rotate` about Y.
            let (nx, nz) = (ox * co + oz * s, -ox * s + oz * co);
            let mut yaw_step = speed * 3.0 / 10.0;
            if e.is_player() {
                let dist = (ox * ox + oz * oz).sqrt();
                yaw_step = speed * 2.0 / 3.0;
                if dist > 0.25 {
                    yaw_step *= ((0.5 - dist) * 2.0).clamp(0.0, 1.0) as f32;
                }
            }
            let to = Location { x: cx + nx, z: cz + nz, yaw: l.yaw - yaw_step, ..l };
            e.teleport(to);
        }
    }
}
