//! Machines whose moving structures are away. The server puts entities away with their chunk
//! when no player is near, while the blocks there stay loaded a good while longer, and gives
//! them new numbers when they come back. A machine waits while its structure is away, and goes
//! on with it, found again by its uuid, as if nothing had been.

use crate::contraption;
use crate::plugin::Create;
use crate::state::{self, Key, QuickHash};
use crate::world;
use flint_plugin::prelude::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// How long a structure may be missing with players about before it counts as gone for good.
const PATIENCE: u32 = 100;

#[derive(Default)]
struct Known {
    /// The uuid of every structure met, by its number.
    names: HashMap<i32, String, QuickHash>,
    /// The structures machines are waiting for, and for how long with players about.
    away: HashMap<i32, u32, QuickHash>,
    /// The same for what was not there yet after a restart, by uuid.
    awaited: HashMap<String, u32>,
}

thread_local! {
    static KNOWN: RefCell<Known> = RefCell::default();
}

/// Whether a machine has to wait for one of its structures.
pub fn any(ids: impl IntoIterator<Item = i32>) -> bool {
    KNOWN.with(|n| {
        let n = n.borrow();
        !n.away.is_empty() && ids.into_iter().any(|id| n.away.contains_key(&id))
    })
}

/// The uuid of a structure that is away.
pub fn name(id: i32) -> Option<String> {
    KNOWN.with(|n| n.borrow().names.get(&id).cloned())
}

/// After a restart: whether to go on waiting for the structure `uuid` of the machine at `k`,
/// which is not there.
pub fn wait_for(k: &Key, uuid: &str) -> bool {
    let near = world::in_play(&state::block_pos(k).center());
    KNOWN.with(|n| {
        let mut n = n.borrow_mut();
        let waited = n.awaited.entry(uuid.to_string()).or_insert(0);
        *waited += near as u32;
        let on = *waited <= PATIENCE;
        if !on {
            n.awaited.remove(uuid);
        }
        on
    })
}

/// Every structure a machine moves, and where about it is. (Trains look after theirs.)
fn running(c: &Create) -> Vec<(i32, Location)> {
    let mut all = Vec::new();
    for b in c.bearings.values() {
        if let Some(r) = &b.run {
            all.extend(std::iter::once(r.id).chain(b.minute).map(|id| (id, r.at)));
        }
    }
    all.extend(c.pulleys.values().filter_map(|p| p.run.as_ref()).flat_map(|r| std::iter::once(r.magnet).chain(r.load).map(|id| (id, r.magnet_at))));
    all.extend(c.pistons.values().filter_map(|p| p.run.as_ref()).flat_map(|r| std::iter::once(r.arm).chain(r.load).map(|id| (id, r.arm_at))));
    all.extend(c.elevators.values().filter_map(|e| e.run.as_ref()).map(|r| (r.id, r.at)));
    all.extend(c.mounts.values().map(|m| (m.id, m.last)));
    all.extend(c.gantry_runs.iter().map(|r| (r.id, r.at)));
    all
}

/// Every structure that something of Create moves, trains too.
pub fn owned(c: &Create) -> HashSet<i32> {
    let trains = c.trains.iter().flat_map(|(id, t)| std::iter::once(*id).chain(t.cars.iter().map(|car| car.id)));
    running(c).into_iter().map(|r| r.0).chain(trains).collect()
}

/// Once a tick, before the machines: who is away, and who is back.
pub fn tick(c: &mut Create) {
    let running = running(c);
    if running.is_empty() {
        KNOWN.with(|n| {
            let mut n = n.borrow_mut();
            n.names.clear();
            n.away.clear();
        });
        return;
    }
    let here = server::structures();
    // Most of the time all that was here is here, and nothing else, and nobody waits for anything.
    let as_before = KNOWN.with(|n| {
        let n = n.borrow();
        n.away.is_empty() && n.names.len() == here.len() && here.iter().chain(running.iter().map(|r| &r.0)).all(|id| n.names.contains_key(id))
    });
    if as_before {
        return;
    }
    let here: HashSet<i32, QuickHash> = here.into_iter().collect();
    let ours: HashSet<i32, QuickHash> = running.iter().map(|r| r.0).collect();
    let mut back: Vec<(i32, i32)> = Vec::new();
    KNOWN.with(|n| {
        let mut n = n.borrow_mut();
        n.names.retain(|id, _| here.contains(id) || ours.contains(id));
        n.away.retain(|id, _| ours.contains(id) && !here.contains(id));
        for id in &here {
            if !n.names.contains_key(id) {
                let uuid = contraption::uuid(*id);
                n.names.insert(*id, uuid);
            }
        }
        for (id, at) in &running {
            if here.contains(id) {
                continue;
            }
            // (One that was never seen has no name to be found by.)
            let Some(uuid) = n.names.get(id).filter(|u| !u.is_empty()).cloned() else { continue };
            if let Some(new) = here.iter().copied().find(|h| n.names.get(h) == Some(&uuid)) {
                back.push((*id, new));
                n.away.remove(id);
                n.names.remove(id);
                continue;
            }
            let waited = n.away.entry(*id).or_insert(0);
            *waited += world::in_play(at) as u32;
            if *waited > PATIENCE {
                n.away.remove(id);
                n.names.remove(id);
            }
        }
    });
    for (old, new) in back {
        renumber(c, old, new);
    }
}

fn renumber(c: &mut Create, old: i32, new: i32) {
    let swap = |id: &mut i32| {
        if *id == old {
            *id = new;
        }
    };
    for b in c.bearings.values_mut() {
        b.renumber(old, new);
    }
    for r in c.pulleys.values_mut().filter_map(|p| p.run.as_mut()) {
        swap(&mut r.magnet);
        r.load.iter_mut().for_each(swap);
    }
    for r in c.pistons.values_mut().filter_map(|p| p.run.as_mut()) {
        swap(&mut r.arm);
        r.load.iter_mut().for_each(swap);
    }
    for r in c.elevators.values_mut().filter_map(|e| e.run.as_mut()) {
        swap(&mut r.id);
    }
    for r in &mut c.gantry_runs {
        swap(&mut r.id);
    }
    for m in c.mounts.values_mut() {
        swap(&mut m.id);
    }
    contraption::relock(old, new);
}
