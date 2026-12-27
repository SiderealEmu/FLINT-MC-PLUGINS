//! Item vaults (`ItemVaultBlock`, `ItemVaultBlockEntity`): blocks that join into one store
//! of 20 stacks per block (`vaultCapacity`), as a square up to 3 wide and up to three times
//! as long along the vault's axis (`getMaxWidth`, `getMaxLength`). Vaults have no screen of
//! their own: funnels, chutes, belts and arms move items in and out.

use crate::inv::max_stack;
use crate::kinetics::{Axis, Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const VAULT: &str = "create:item_vault";
/// `vaultCapacity`: stacks per block.
pub const PER_BLOCK: u32 = 20;
const MAX_WIDTH: i32 = 3;

#[derive(Clone, Debug)]
pub struct Vault {
    pub axis: Axis,
    pub width: i32,
    pub length: i32,
    pub stacks: Vec<Stack>,
}

impl Vault {
    pub fn slots(&self) -> u32 {
        (self.width * self.width * self.length) as u32 * PER_BLOCK
    }
    /// Its blocks, from the controller (its lowest corner).
    pub fn blocks(&self, at: Pos) -> Vec<Pos> {
        let mut v = Vec::new();
        for l in 0..self.length {
            for a in 0..self.width {
                for b in 0..self.width {
                    v.push(offset(at, self.axis, l, a, b));
                }
            }
        }
        v
    }
}

/// The position `l` along the axis and `a`, `b` across it.
fn offset(p: Pos, axis: Axis, l: i32, a: i32, b: i32) -> Pos {
    match axis {
        Axis::X => p.add(l, a, b),
        Axis::Z => p.add(a, b, l),
        Axis::Y => p.add(a, l, b),
    }
}

pub fn encode(v: &Vault) -> String {
    let items: Vec<String> = v.stacks.iter().map(|s| format!("{}*{}", s.id, s.count)).collect();
    format!("{}|{}|{}|{}", v.axis.name(), v.width, v.length, items.join(";"))
}

pub fn load_vault(data: &str) -> Option<Vault> {
    let mut f = data.split('|');
    let axis = match f.next()? {
        "x" => Axis::X,
        "z" => Axis::Z,
        _ => Axis::Y,
    };
    let width = f.next()?.parse().ok()?;
    let length = f.next()?.parse().ok()?;
    let stacks = f
        .next()
        .unwrap_or("")
        .split(';')
        .filter_map(|s| {
            let (id, n) = s.split_once('*')?;
            Some(Stack { id: id.to_string(), count: n.parse().ok()? })
        })
        .collect();
    Some(Vault { axis, width, length, stacks })
}

/// Registers a loaded vault.
pub fn insert(c: &mut Create, k: Key, v: Vault) {
    for p in v.blocks(k.1) {
        c.vault_of.insert((k.0, p), k);
    }
    c.vaults.insert(k, v);
}

fn save(c: &Create, k: &Key) {
    if let Some(v) = c.vaults.get(k) {
        save_thing(k, "vault", encode(v));
    }
}

/// The axis of a vault block state (its `facing` runs along it), if it is one.
fn axis_of(s: &str) -> Option<Axis> {
    if world::id(s) != VAULT {
        return None;
    }
    Some(match world::prop(s, "facing").and_then(Dir::from_name) {
        Some(Dir::East | Dir::West) => Axis::X,
        _ => Axis::Z,
    })
}

/// A block changed: vault blocks around it join up again (`ConnectivityHandler`).
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    if world::id(old) != VAULT && world::id(new) != VAULT {
        return;
    }
    let k = state::key(&pos);
    regroup(c, k, axis_of(new));
}

/// Works out again the vaults of the vault blocks joined to `k` (and the one that was
/// there): their items are shared out among the new vaults in turn, and what does not fit
/// drops.
fn regroup(c: &mut Create, k: Key, here: Option<Axis>) {
    let dim = k.0;
    // The changed block is not in the world yet while its change is being decided.
    let axis_at = |q: &Key| if *q == k { here } else { axis_of(&world::block_at(q, q.1)) };
    // Every vault block joined to the spot, and every old vault that had one of them.
    let mut todo: Vec<Pos> = std::iter::once(k.1).chain(Dir::ALL.iter().map(|&d| k.1.offset(d))).collect();
    let mut found: HashSet<Pos> = HashSet::new();
    let mut seen: HashSet<Pos> = HashSet::new();
    while let Some(p) = todo.pop() {
        if !seen.insert(p) || seen.len() > 512 {
            continue;
        }
        if axis_at(&(dim, p)).is_none() {
            continue;
        }
        found.insert(p);
        for d in Dir::ALL {
            todo.push(p.offset(d));
        }
    }
    let mut old: Vec<Key> = Vec::new();
    for p in found.iter().copied().chain(std::iter::once(k.1)) {
        if let Some(ck) = c.vault_of.get(&(dim, p)) {
            if !old.contains(ck) {
                old.push(*ck);
            }
        }
    }
    let mut items: Vec<Stack> = Vec::new();
    for ck in &old {
        if let Some(v) = c.vaults.remove(ck) {
            for p in v.blocks(ck.1) {
                c.vault_of.remove(&(dim, p));
            }
            items.extend(v.stacks);
            delete_thing(ck);
        }
    }

    // Largest cuboids first, from the lowest corner (`ConnectivityHandler.tryToFormNewMulti`).
    let mut left: Vec<Pos> = found.into_iter().collect();
    left.sort_by_key(|p| (p.y, p.x, p.z));
    let mut taken: HashSet<Pos> = HashSet::new();
    let mut made: Vec<Key> = Vec::new();
    for &p in &left {
        if taken.contains(&p) {
            continue;
        }
        let Some(axis) = axis_at(&(dim, p)) else { continue };
        let fits = |p: Pos, l: i32, w: i32, taken: &HashSet<Pos>| {
            (0..w).all(|a| {
                (0..w).all(|b| {
                    let q = offset(p, axis, l, a, b);
                    !taken.contains(&q) && axis_at(&(dim, q)) == Some(axis)
                })
            })
        };
        let mut best = (1, 1);
        for w in (1..=MAX_WIDTH).rev() {
            let mut len = 0;
            while len < 3 * w && fits(p, len, w, &taken) {
                len += 1;
            }
            if len > 0 && w * w * len > best.0 * best.0 * best.1 {
                best = (w, len);
            }
        }
        let v = Vault { axis, width: best.0, length: best.1, stacks: Vec::new() };
        for q in v.blocks(p) {
            taken.insert(q);
        }
        let ck = (dim, p);
        insert(c, ck, v);
        made.push(ck);
    }

    // Share the items out.
    for s in items {
        let mut n = s.count;
        for ck in &made {
            if n == 0 {
                break;
            }
            n = put(c.vaults.get_mut(ck).unwrap(), &s.id, n, false);
        }
        let mut n = n;
        while n > 0 {
            let d = n.min(64);
            let _ = server::drop_item(&crate::assembly::stack(&s.id, d as u8), state::block_pos(&k).center());
            n -= d;
        }
    }
    for ck in &made {
        save(c, ck);
    }
}

pub fn put(v: &mut Vault, id: &str, mut n: u32, simulate: bool) -> u32 {
    let max = max_stack(id);
    let slots = v.slots() as usize;
    let mut copy;
    let stacks = if simulate {
        copy = v.stacks.clone();
        &mut copy
    } else {
        &mut v.stacks
    };
    for s in stacks.iter_mut().filter(|s| s.id == id) {
        let room = max.saturating_sub(s.count).min(n);
        s.count += room;
        n -= room;
    }
    while n > 0 && stacks.len() < slots {
        let p = n.min(max);
        stacks.push(Stack { id: id.to_string(), count: p });
        n -= p;
    }
    n
}

pub fn is_vault(c: &Create, k: &Key) -> bool {
    c.vault_of.contains_key(k)
}

/// Puts items into the vault the block at `k` belongs to: what does not fit.
pub fn vault_insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let Some(ck) = c.vault_of.get(k).copied() else { return count };
    let Some(v) = c.vaults.get_mut(&ck) else { return count };
    let left = put(v, id, count, simulate);
    if !simulate && left != count {
        save(c, &ck);
    }
    left
}

/// Takes up to `max` of the first stack `accept` likes out of the vault at `k`.
pub fn vault_extract(c: &mut Create, k: &Key, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    let ck = *c.vault_of.get(k)?;
    let v = c.vaults.get_mut(&ck)?;
    let i = v.stacks.iter().position(|s| accept(&s.id))?;
    let n = v.stacks[i].count.min(max);
    let id = v.stacks[i].id.clone();
    if !simulate {
        v.stacks[i].count -= n;
        v.stacks.retain(|s| s.count > 0);
        save(c, &ck);
    }
    Some(Stack { id, count: n })
}

/// `/create info` on a vault block.
pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let ck = c.vault_of.get(k)?;
    let v = c.vaults.get(ck)?;
    let mut totals: Vec<(String, u32)> = Vec::new();
    for s in &v.stacks {
        match totals.iter_mut().find(|(i, _)| *i == s.id) {
            Some(t) => t.1 += s.count,
            None => totals.push((s.id.clone(), s.count)),
        }
    }
    let what = if totals.is_empty() { "empty".to_string() } else { totals.iter().map(|(i, n)| format!("{i} x{n}")).collect::<Vec<_>>().join(", ") };
    Some(format!(
        "§6Item Vault§7 ({}x{}x{}, {} of {} stacks): §f{what}",
        v.width,
        v.width,
        v.length,
        v.stacks.len(),
        v.slots()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_fill_slots() {
        let mut v = Vault { axis: Axis::X, width: 1, length: 1, stacks: Vec::new() };
        assert_eq!(v.slots(), 20);
        assert_eq!(put(&mut v, "minecraft:iron_ingot", 100, false), 0);
        assert_eq!(v.stacks.len(), 2);
        // Twenty stacks of 64 fill it.
        assert_eq!(put(&mut v, "minecraft:iron_ingot", 20 * 64, false), 100);
        assert_eq!(put(&mut v, "minecraft:stone", 1, true), 1);
        let back = load_vault(&encode(&v)).unwrap();
        assert_eq!((back.width, back.length, back.stacks.len()), (1, 1, 20));
    }

    #[test]
    fn blocks_of_a_vault() {
        let v = Vault { axis: Axis::Z, width: 2, length: 3, stacks: Vec::new() };
        let b = v.blocks(Pos::new(0, 0, 0));
        assert_eq!(b.len(), 12);
        assert!(b.contains(&Pos::new(1, 1, 2)));
        assert!(!b.contains(&Pos::new(0, 0, 3)));
    }
}
