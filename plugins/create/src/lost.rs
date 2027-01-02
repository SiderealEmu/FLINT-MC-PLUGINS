//! Structures that no machine knows of, although they are parts of one: the arm of a piston,
//! the magnet of a pulley, a gantry's carriage, an elevator's cabin, each with what it takes
//! along. That happens when the server is killed: the world comes back as it was when it was
//! last saved, with a structure on its way that had long been put down, or had another uuid
//! next time. They go back to their machine, which puts them down and goes on from there.
//!
//! Only looked for after a server was killed, and only for a while after land was loaded.

use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::state;
use crate::world;
use crate::{away, contraption, elevator, gantry, piston, pulley};
use flint_plugin::prelude::*;
use std::collections::HashSet;

/// How long to look after land was loaded, in ticks: the structures come a little after it, and
/// the machines may stand in land that comes later.
const LOOK: u64 = 100;
/// How long a structure is looked at every time, and not just now and then.
const NEW: u64 = 20;

/// A structure that nobody knows of.
pub struct Stray {
    pub id: i32,
    pub at: Location,
    /// The block it turns round, if there is one.
    pub middle: String,
}

/// Land was loaded.
pub fn land_loaded(c: &mut Create) {
    if c.killed {
        c.look_until = c.tick + LOOK;
    }
}

fn is_same(a: &Location, b: Vec3) -> bool {
    (a.x - b.x).abs() < 0.3 && (a.y - b.y).abs() < 0.3 && (a.z - b.z).abs() < 0.3
}

/// The stray that is turned round the block next to `at` on this side, if nobody else's.
pub fn beside(strays: &[Stray], at: &Location, d: Dir) -> Option<i32> {
    let (x, y, z) = d.normal();
    let p = Vec3::new(at.x + x as f64, at.y + y as f64, at.z + z as f64);
    strays.iter().find(|s| s.at.dimension == at.dimension && is_same(&s.at, p)).map(|s| s.id)
}

pub fn tick(c: &mut Create) {
    if !c.killed || c.tick > c.look_until || !c.tick.is_multiple_of(2) {
        return;
    }
    let all = server::structures();
    if all.is_empty() {
        return;
    }
    let owned = away::owned(c);
    // What a machine still waits for by its uuid is not lost.
    let awaited: HashSet<String> = (c.piston_orphans.iter().flat_map(|o| [&o.arm, &o.load]))
        .chain(c.pulley_orphans.iter().flat_map(|o| [&o.magnet, &o.load]))
        .chain(c.bearing_orphans.iter().map(|o| &o.1))
        .chain(c.elevator_orphans.iter().map(|o| &o.1))
        .filter(|u| !u.is_empty())
        .cloned()
        .chain(crate::rides::awaited(c))
        .collect();
    let now = c.tick;
    c.strays.retain(|id, _| all.contains(id));
    let strays: Vec<Stray> = all
        .into_iter()
        .filter(|id| !owned.contains(id) && (now <= *c.strays.entry(*id).or_insert(now) + NEW || now % 20 == 0))
        .filter(|id| awaited.is_empty() || !awaited.contains(&contraption::uuid(*id)))
        .filter_map(|id| {
            let s = server::get_structure(id)?;
            // (None of these machines turns anything.)
            if s.turn.w.abs() < 0.9999 {
                return None;
            }
            let middle = server::structure_blocks(id).into_iter().find(|b| (b.x, b.y, b.z) == (0, 0, 0)).map(|b| b.block).unwrap_or_default();
            Some(Stray { id, at: s.at, middle })
        })
        .collect();
    for s in &strays {
        // (The machine before it may have taken this one.)
        let took = match world::id(&s.middle) {
            piston::HEAD => piston::take_back(c, s, &strays),
            pulley::MAGNET => pulley::take_back(c, s, &strays),
            gantry::CARRIAGE => gantry::take_back(c, s),
            _ => elevator::take_back(c, s),
        };
        if took {
            flint_plugin::info!("A moving {} at {:.0} {:.0} {:.0} was left over and is back with its machine.", world::id(&s.middle), s.at.x, s.at.y, s.at.z);
        }
    }
}

/// The nearest block to a place.
pub fn block_of(at: &Location) -> state::Key {
    (state::dim_id(at.dimension), crate::kinetics::Pos::new(at.x.floor() as i32, at.y.floor() as i32, at.z.floor() as i32))
}
