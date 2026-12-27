//! Portable storage and fluid interfaces (`PortableStorageInterfaceBlockEntity`,
//! `PortableFluidInterfaceBlockEntity`).
//!
//! Two interfaces facing each other are engaged: what goes into one goes to the storage
//! (or the tanks) of the structure the other one is part of, and pulling from one pulls
//! from that storage. In Create the moving one stops its contraption by the stationary
//! one while they trade; here a piston, bearing or cart puts its blocks down where it
//! stops, so the interface on it meets the stationary one as a block. The storage reached
//! is every container, vault or tank joined to the far interface, block to block, up to 64.
//! A redstone signal on either interface keeps them from engaging, as in Create.
//!
//! A piston, pulley, gantry or cart whose interface passes a standing one stops there while
//! they trade (`PortableStorageInterfaceMovement`'s stall): a little over half a second at
//! first, and three more seconds after each thing that goes across (`psiTimeout`), then it
//! goes on. A train stops at stations by itself, so it is never held.

use std::collections::{HashSet, VecDeque};

use flint_plugin::prelude::*;

use crate::kinetics::{Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key, Stack};
use crate::world;

pub const ITEMS: &str = "create:portable_storage_interface";
pub const FLUIDS: &str = "create:portable_fluid_interface";
const REACH: usize = 64;

fn facing(k: &Key) -> Option<Dir> {
    let s = server::get_block(state::block_pos(k));
    let f = world::prop(&s, "facing")?;
    Dir::ALL.into_iter().find(|d| d.name() == f)
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let kind = |s: &str| match world::id(s) {
        ITEMS => Some(false),
        FLUIDS => Some(true),
        _ => None,
    };
    match (kind(old), kind(new)) {
        (_, Some(f)) => {
            if c.interfaces.insert(k, f) != Some(f) {
                save_thing(&k, "interface", if f { "fluid" } else { "items" }.to_string());
            }
        }
        (Some(_), None) => {
            c.interfaces.remove(&k);
            delete_thing(&k);
        }
        _ => {}
    }
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    c.interfaces.insert(k, data == "fluid");
}

/// The engaged interface across from this one, if any.
fn partner(c: &Create, k: &Key) -> Option<Key> {
    let fluid = *c.interfaces.get(k)?;
    let d = facing(k)?;
    let other = (k.0, k.1.offset(d));
    if c.interfaces.get(&other) != Some(&fluid) || facing(&other) != Some(d.opposite()) {
        return None;
    }
    let powered = |k: &Key| server::redstone_power(state::block_pos(k)) > 0;
    if powered(k) || powered(&other) {
        return None;
    }
    Some(other)
}

/// The storage joined to the far interface (not back through this one).
fn storage(c: &Create, k: &Key, fluid: bool) -> Vec<Key> {
    let Some(far) = partner(c, k) else { return Vec::new() };
    let holds = |p: &Key| {
        if c.interfaces.contains_key(p) {
            return false;
        }
        if fluid {
            crate::fluids::is_handler(c, p)
        } else {
            crate::vault::is_vault(c, p) || server::container(state::block_pos(p)).is_some()
        }
    };
    let mut out = Vec::new();
    let mut seen: HashSet<Pos> = HashSet::from([far.1, k.1]);
    let mut queue: VecDeque<Pos> = VecDeque::from([far.1]);
    while let Some(p) = queue.pop_front() {
        for d in Dir::ALL {
            let n = p.offset(d);
            if !seen.insert(n) {
                continue;
            }
            let nk = (k.0, n);
            if holds(&nk) {
                out.push(nk);
                if out.len() >= REACH {
                    return out;
                }
                queue.push_back(n);
            }
        }
    }
    out
}

pub fn is_item_interface(c: &Create, k: &Key) -> bool {
    c.interfaces.get(k) == Some(&false)
}

pub fn is_fluid_interface(c: &Create, k: &Key) -> bool {
    c.interfaces.get(k) == Some(&true)
}

/// A storage interface on a moving structure in front of this one
/// (`PortableStorageInterfaceMovement`): this one then reaches the structure's chests and
/// barrels while it is there. None when none is, or a redstone signal keeps it apart.
fn moving_storage(c: &Create, k: &Key) -> Option<(String, Vec<StructurePos>)> {
    if c.interfaces.get(k) != Some(&false) {
        return None;
    }
    let id = moving_partner(k, ITEMS)?;
    Some((
        crate::contraption::uuid(id),
        server::structure_blocks(id)
            .into_iter()
            .filter(|sb| world::id(&sb.block) != ITEMS)
            .map(|sb| StructurePos { structure: id, x: sb.x, y: sb.y, z: sb.z })
            .filter(|p| p.items().is_some())
            .collect(),
    ))
}

/// The moving structure whose interface of this kind stands before the one at `k`.
fn moving_partner(k: &Key, kind: &str) -> Option<i32> {
    let d = facing(k)?;
    let b = state::block_pos(k);
    if server::redstone_power(b) > 0 {
        return None;
    }
    // The middle of the place in front, and an interface of a structure whose middle is
    // within most of a block of it (a train stops where its bogeys sit, not on the grid).
    let (x, y, z) = d.normal();
    let c0 = b.center();
    let front = Vec3::new(c0.x + x as f64, c0.y + y as f64, c0.z + z as f64);
    server::structures().into_iter().find(|&id| {
        server::get_structure(id).is_some_and(|st| {
            let l = st.at;
            l.dimension == c0.dimension && (l.x - front.x).powi(2) + (l.y - front.y).powi(2) + (l.z - front.z).powi(2) < 64.0 * 64.0
        }) && server::structure_blocks(id).iter().any(|sb| {
            world::id(&sb.block) == kind
                && server::structure_point(id, Vec3::new(sb.x as f64, sb.y as f64, sb.z as f64))
                    .is_some_and(|m| (m.x - front.x).abs() < 0.8 && (m.y - front.y).abs() < 0.8 && (m.z - front.z).abs() < 0.8)
        })
    })
}

/// The moving structure a fluid interface reaches, by uuid.
fn moving_tanks(c: &Create, k: &Key) -> Option<String> {
    if c.interfaces.get(k) != Some(&true) || partner(c, k).is_some() {
        return None;
    }
    moving_partner(k, FLUIDS).map(crate::contraption::uuid)
}

fn moving_insert(stores: &[StructurePos], id: &str, count: u32, simulate: bool) -> u32 {
    let mut left = count;
    for p in stores {
        if left == 0 {
            break;
        }
        if simulate {
            let room: u32 = p.items().unwrap_or_default().iter().map(|s| match s {
                None => 64,
                Some(s) if crate::assembly::id_of(s) == id => 64u32.saturating_sub(s.count as u32),
                _ => 0,
            }).sum();
            left -= left.min(room);
            continue;
        }
        let n = left.min(64);
        match p.insert(&crate::assembly::stack(id, n as u8)) {
            Ok(None) => left -= n,
            Ok(Some(back)) => left -= n - (back.count as u32).min(n),
            Err(_) => {}
        }
    }
    left
}

fn moving_extract(stores: &[StructurePos], max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    for p in stores {
        for s in p.items().unwrap_or_default().into_iter().flatten() {
            let id = crate::assembly::id_of(&s);
            if s.count == 0 || !accept(&id) {
                continue;
            }
            let n = max.min(s.count as u32);
            if simulate {
                return Some(Stack { id, count: n });
            }
            if let Ok(Some(got)) = p.extract(Some(&s.id), n as u8) {
                return Some(Stack { id, count: got.count as u32 });
            }
        }
    }
    None
}

/// `PortableStorageInterfaceBlockEntity.ANIMATION`, and the timer a new link starts with
/// and the one each transfer sets (`psiTimeout`, 60 ticks, and the animation).
const ANIMATION: i32 = 4;
const STARTED: i32 = 6 + ANIMATION * 2;
const TIMEOUT: i32 = 60 + ANIMATION;

thread_local! {
    /// Moving structures held by a standing interface: structure id -> ticks left.
    static STALLS: std::cell::RefCell<std::collections::HashMap<i32, i32>> = Default::default();
    /// Structures stopped for an interface, to start again when it lets go.
    static HELD: std::cell::RefCell<HashSet<i32>> = Default::default();
}

fn transferred(uuid: &str) {
    STALLS.with(|s| {
        for (id, t) in s.borrow_mut().iter_mut() {
            if *t > ANIMATION && crate::contraption::uuid(*id) == uuid {
                *t = TIMEOUT;
            }
        }
    });
}

/// Whether an interface holds this structure where it is.
pub fn stalled(id: i32) -> bool {
    STALLS.with(|s| s.borrow().get(&id).is_some_and(|t| *t > ANIMATION))
}

/// For a mover each tick: true while an interface holds any of its structures (they are
/// stopped, and driven on at `v` blocks a tick along `d` once it lets go).
pub fn pause(ids: &[i32], d: Dir, v: f64) -> bool {
    let Some(&first) = ids.first() else { return false };
    let stall = ids.iter().any(|id| stalled(*id));
    let was = HELD.with(|h| h.borrow().contains(&first));
    if stall && !was {
        for &id in ids {
            let _ = server::drive_structure(id, StructureMotion::STILL);
        }
        HELD.with(|h| h.borrow_mut().insert(first));
    } else if !stall && was {
        for &id in ids {
            crate::contraption::drive(id, d, v);
        }
        HELD.with(|h| h.borrow_mut().remove(&first));
    }
    stall
}

/// Each tick: standing interfaces take hold of the moving ones that come before them.
pub fn tick(c: &Create) {
    if c.interfaces.is_empty() || server::structures().is_empty() {
        STALLS.with(|s| s.borrow_mut().clear());
        return;
    }
    let trains: HashSet<i32> = c.trains.iter().flat_map(|(id, t)| std::iter::once(*id).chain(t.cars.iter().map(|car| car.id))).collect();
    let mut seen = HashSet::new();
    for (k, fluid) in &c.interfaces {
        if !world::loaded(k) || partner(c, k).is_some() {
            continue;
        }
        if let Some(id) = moving_partner(k, if *fluid { FLUIDS } else { ITEMS }).filter(|id| !trains.contains(id)) {
            seen.insert(id);
        }
    }
    STALLS.with(|s| {
        let mut s = s.borrow_mut();
        s.retain(|id, _| seen.contains(id));
        for id in seen {
            let t = s.entry(id).or_insert(STARTED);
            *t = (*t - 1).max(0);
        }
    });
}

pub fn insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    if partner(c, k).is_none() {
        if let Some((uuid, stores)) = moving_storage(c, k) {
            let left = crate::cargo::insert(&uuid, id, count, simulate);
            let left = moving_insert(&stores, id, left, simulate);
            if !simulate && left < count {
                transferred(&uuid);
            }
            return left;
        }
    }
    let mut left = count;
    for s in storage(c, k, false) {
        if left == 0 {
            break;
        }
        left = crate::inv::insert(c, &s, id, left, simulate);
    }
    left
}

pub fn extract(c: &mut Create, k: &Key, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    if partner(c, k).is_none() {
        if let Some((uuid, stores)) = moving_storage(c, k) {
            let got = crate::cargo::extract(&uuid, max, accept, simulate).or_else(|| moving_extract(&stores, max, accept, simulate));
            if !simulate && got.is_some() {
                transferred(&uuid);
            }
            return got;
        }
    }
    for s in storage(c, k, false) {
        if let Some(got) = crate::inv::extract(c, &s, max, accept, simulate) {
            return Some(got);
        }
    }
    None
}

pub fn fill(c: &mut Create, k: &Key, fluid: &str, amount: u32, simulate: bool) -> u32 {
    if let Some(uuid) = moving_tanks(c, k) {
        let put = crate::cargo::fill(&uuid, fluid, amount, simulate);
        if !simulate && put > 0 {
            transferred(&uuid);
        }
        return put;
    }
    let mut put = 0;
    for s in storage(c, k, true) {
        if put >= amount {
            break;
        }
        put += crate::fluids::fill(c, &s, fluid, amount - put, simulate);
    }
    put
}

pub fn drain(c: &mut Create, k: &Key, fluid: Option<&str>, max: u32, simulate: bool) -> Option<crate::fluids::Amount> {
    if let Some(uuid) = moving_tanks(c, k) {
        let got = crate::cargo::drain(&uuid, fluid, max, simulate);
        if !simulate && got.is_some() {
            transferred(&uuid);
        }
        return got;
    }
    for s in storage(c, k, true) {
        if let Some(got) = crate::fluids::drain(c, &s, fluid, max, simulate) {
            return Some(got);
        }
    }
    None
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let fluid = *c.interfaces.get(k)?;
    let name = if fluid { "Portable Fluid Interface" } else { "Portable Storage Interface" };
    Some(match partner(c, k) {
        Some(_) => format!("§6{name}§7: §aengaged§7, reaching §f{}§7 {}", storage(c, k, fluid).len(), if fluid { "tanks" } else { "containers" }),
        None if fluid => match moving_tanks(c, k) {
            Some(uuid) => format!("§6{name}§7: §aengaged§7 with a moving structure, reaching §f{}§7 tanks", crate::cargo::has_tanks(&uuid) as usize),
            None => format!("§6{name}§7: idle (needs another interface facing it)"),
        },
        None => match moving_storage(c, k) {
            Some((uuid, stores)) => format!("§6{name}§7: §aengaged§7 with a moving structure, reaching §f{}§7 containers", stores.len() + crate::cargo::has(&uuid) as usize),
            None => format!("§6{name}§7: idle (needs another interface facing it)"),
        },
    })
}
