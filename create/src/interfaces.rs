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

pub fn insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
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
    for s in storage(c, k, false) {
        if let Some(got) = crate::inv::extract(c, &s, max, accept, simulate) {
            return Some(got);
        }
    }
    None
}

pub fn fill(c: &mut Create, k: &Key, fluid: &str, amount: u32, simulate: bool) -> u32 {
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
        None => format!("§6{name}§7: idle (needs another interface facing it)"),
    })
}
