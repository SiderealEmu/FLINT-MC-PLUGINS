//! Item vaults riding a moving structure (`Contraption.storage`, `MountedStorageManager`):
//! a vault lifted with its blocks keeps its items while it travels, storage interfaces and
//! schedules' cargo conditions reach them there, and it has them again where it is put down.
//! Kept by structure (its entity's uuid) and by the vault's place in it, and saved
//! (kept.rs) so a restart keeps them.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::kinetics::Pos;
use crate::state::Stack;
use crate::vault::{self, Vault};

thread_local! {
    static MOVING: RefCell<HashMap<String, Vec<(Pos, Vault)>>> = Default::default();
}

fn key(uuid: &str) -> String {
    format!("cargo/{uuid}")
}

fn save(uuid: &str, list: &[(Pos, Vault)]) {
    if list.is_empty() {
        crate::kept::delete(&key(uuid));
        return;
    }
    let text: Vec<String> = list.iter().map(|(p, v)| format!("{},{},{}#{}", p.x, p.y, p.z, vault::encode(v))).collect();
    crate::kept::set(&key(uuid), text.join("\n"));
}

fn with<R>(uuid: &str, f: impl FnOnce(&mut Vec<(Pos, Vault)>) -> R) -> R {
    MOVING.with(|m| {
        let mut m = m.borrow_mut();
        let list = m.entry(uuid.to_string()).or_insert_with(|| {
            crate::kept::get(&key(uuid))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| {
                    let (p, v) = l.split_once('#')?;
                    let n: Vec<i32> = p.split(',').filter_map(|x| x.parse().ok()).collect();
                    (n.len() == 3).then_some(())?;
                    Some((Pos::new(n[0], n[1], n[2]), vault::load_vault(v)?))
                })
                .collect()
        });
        f(list)
    })
}

/// A vault goes along with a structure; `r` is its first block's place in the structure.
pub fn stash(uuid: &str, r: Pos, v: Vault) {
    with(uuid, |l| {
        l.push((r, v));
        save(uuid, l);
    });
}

/// The vaults a structure carried, as it is put down. (The saved copy stays until `forget`: after a crash the
/// structure may be on its way again.)
pub fn take_all(uuid: &str) -> Vec<(Pos, Vault)> {
    let out = with(uuid, std::mem::take);
    MOVING.with(|m| m.borrow_mut().remove(uuid));
    out
}

/// The saved copies of what a structure carried go.
pub fn forget(uuid: &str) {
    crate::kept::delete(&key(uuid));
    crate::kept::delete(&tank_key(uuid));
    MOVING.with(|m| m.borrow_mut().remove(uuid));
    TANKS.with(|m| m.borrow_mut().remove(uuid));
}

pub fn has(uuid: &str) -> bool {
    with(uuid, |l| !l.is_empty())
}

/// Puts items into the structure's vaults; gives back how many did not fit.
pub fn insert(uuid: &str, id: &str, count: u32, simulate: bool) -> u32 {
    with(uuid, |l| {
        let mut left = count;
        for (_, v) in l.iter_mut() {
            if left == 0 {
                break;
            }
            left = vault::put(v, id, left, simulate);
        }
        if !simulate && left != count {
            save(uuid, l);
        }
        left
    })
}

/// Takes up to `max` of the first stack `accept` likes out of the structure's vaults.
pub fn extract(uuid: &str, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    with(uuid, |l| {
        for (_, v) in l.iter_mut() {
            let Some(i) = v.stacks.iter().position(|s| accept(&s.id) && s.count > 0) else { continue };
            let n = v.stacks[i].count.min(max);
            let id = v.stacks[i].id.clone();
            if !simulate {
                v.stacks[i].count -= n;
                v.stacks.retain(|s| s.count > 0);
                save(uuid, l);
            }
            return Some(Stack { id, count: n });
        }
        None
    })
}

/// Everything in the structure's vaults.
pub fn stacks(uuid: &str) -> Vec<Stack> {
    with(uuid, |l| l.iter().flat_map(|(_, v)| v.stacks.clone()).collect())
}

// ------------------------------------------------------------------ fluid tanks

thread_local! {
    /// Fluid tanks riding a structure: each tank's capacity and what it holds.
    static TANKS: RefCell<HashMap<String, Vec<(Pos, u32, Option<crate::fluids::Amount>)>>> = Default::default();
}

fn tank_key(uuid: &str) -> String {
    format!("cargofluid/{uuid}")
}

fn save_tanks(uuid: &str, list: &[(Pos, u32, Option<crate::fluids::Amount>)]) {
    if list.is_empty() {
        crate::kept::delete(&tank_key(uuid));
        return;
    }
    let text: Vec<String> = list
        .iter()
        .map(|(p, cap, f)| format!("{},{},{},{cap},{}", p.x, p.y, p.z, f.as_ref().map(|(f, n)| format!("{f}*{n}")).unwrap_or_default()))
        .collect();
    crate::kept::set(&tank_key(uuid), text.join("\n"));
}

type TankList = Vec<(Pos, u32, Option<crate::fluids::Amount>)>;

fn with_tanks<R>(uuid: &str, f: impl FnOnce(&mut TankList) -> R) -> R {
    TANKS.with(|m| {
        let mut m = m.borrow_mut();
        let list = m.entry(uuid.to_string()).or_insert_with(|| {
            crate::kept::get(&tank_key(uuid))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| {
                    let parts: Vec<&str> = l.splitn(5, ',').collect();
                    if parts.len() < 5 {
                        return None;
                    }
                    let n: Vec<i32> = parts[..3].iter().filter_map(|x| x.parse().ok()).collect();
                    let cap: u32 = parts[3].parse().ok()?;
                    let fluid = parts[4].split_once('*').and_then(|(f, n)| Some((f.to_string(), n.parse().ok()?)));
                    (n.len() == 3).then(|| (Pos::new(n[0], n[1], n[2]), cap, fluid))
                })
                .collect()
        });
        f(list)
    })
}

pub fn stash_tank(uuid: &str, r: Pos, capacity: u32, fluid: Option<crate::fluids::Amount>) {
    with_tanks(uuid, |l| {
        l.push((r, capacity, fluid));
        save_tanks(uuid, l);
    });
}

pub fn take_tanks(uuid: &str) -> TankList {
    let out = with_tanks(uuid, std::mem::take);
    TANKS.with(|m| m.borrow_mut().remove(uuid));
    out
}

pub fn has_tanks(uuid: &str) -> bool {
    with_tanks(uuid, |l| !l.is_empty())
}

/// Fills the structure's tanks; gives back how much went in.
pub fn fill(uuid: &str, fluid: &str, amount: u32, simulate: bool) -> u32 {
    with_tanks(uuid, |l| {
        let mut put = 0;
        for (_, cap, f) in l.iter_mut() {
            if put >= amount {
                break;
            }
            let have = match f {
                None => 0,
                Some((g, n)) if g == fluid => *n,
                _ => continue,
            };
            let n = (amount - put).min(cap.saturating_sub(have));
            if n == 0 {
                continue;
            }
            if !simulate {
                *f = Some((fluid.to_string(), have + n));
            }
            put += n;
        }
        if !simulate && put > 0 {
            save_tanks(uuid, l);
        }
        put
    })
}

/// Drains up to `max` (of `fluid`, or of whatever is there) from the structure's tanks.
pub fn drain(uuid: &str, fluid: Option<&str>, max: u32, simulate: bool) -> Option<crate::fluids::Amount> {
    with_tanks(uuid, |l| {
        for (_, _, f) in l.iter_mut() {
            let Some((g, n)) = f.clone() else { continue };
            if fluid.is_some_and(|x| x != g) || n == 0 {
                continue;
            }
            let take = n.min(max);
            if !simulate {
                *f = (n > take).then(|| (g.clone(), n - take));
                save_tanks(uuid, l);
            }
            return Some((g, take));
        }
        None
    })
}

/// What the structure's tanks hold, by fluid.
pub fn fluids(uuid: &str) -> Vec<crate::fluids::Amount> {
    with_tanks(uuid, |l| l.iter().filter_map(|(_, _, f)| f.clone()).collect())
}
