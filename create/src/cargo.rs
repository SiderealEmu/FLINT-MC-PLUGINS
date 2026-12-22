//! Item vaults riding a moving structure (`Contraption.storage`, `MountedStorageManager`):
//! a vault lifted with its blocks keeps its items while it travels, storage interfaces and
//! schedules' cargo conditions reach them there, and it has them again where it is put down.
//! Kept by structure (its entity's uuid) and by the vault's place in it, and saved in the
//! plugin's storage so a restart keeps them.

use std::cell::RefCell;
use std::collections::HashMap;

use flint_plugin::storage;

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
        storage::delete(&key(uuid));
        return;
    }
    let text: Vec<String> = list.iter().map(|(p, v)| format!("{},{},{}#{}", p.x, p.y, p.z, vault::encode(v))).collect();
    let _ = storage::set(&key(uuid), text.join("\n"));
}

fn with<R>(uuid: &str, f: impl FnOnce(&mut Vec<(Pos, Vault)>) -> R) -> R {
    MOVING.with(|m| {
        let mut m = m.borrow_mut();
        let list = m.entry(uuid.to_string()).or_insert_with(|| {
            storage::get(&key(uuid))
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

/// The vaults a structure carried, as it is put down.
pub fn take_all(uuid: &str) -> Vec<(Pos, Vault)> {
    let out = with(uuid, std::mem::take);
    storage::delete(&key(uuid));
    MOVING.with(|m| m.borrow_mut().remove(uuid));
    out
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
