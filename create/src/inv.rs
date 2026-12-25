//! What Create calls an item handler capability: the items a block offers and takes, the
//! same way for vanilla containers and for the port's own blocks (basins, depots,
//! millstones, chutes). Chutes and funnels move items through it.

use crate::kinetics::{Dir, Kind};
use crate::machines::STACK;
use crate::plugin::Create;
use crate::state::{self, Key, Stack};
use flint_plugin::prelude::*;

/// Whether a block holds items at all.
pub fn has_inventory(c: &Create, k: &Key) -> bool {
    c.basins.contains_key(k)
        || c.depots.contains_key(k)
        || c.chutes.contains_key(k)
        || c.crafters.contains_key(k)
        || c.packagers.contains_key(k)
        || c.frogports.contains_key(k)
        || crate::interfaces::is_item_interface(c, k)
        || crate::belt::is_belt(c, k)
        || crate::vault::is_vault(c, k)
        || c.parts.get(k).is_some_and(|e| matches!(e.part.kind, Kind::Millstone | Kind::Deployer))
        || crate::creative::is_crate(k)
        || server::container(state::block_pos(k)).is_some()
}

fn add_to(v: &mut Vec<Stack>, id: &str, mut n: u32, slots: usize, simulate: bool) -> u32 {
    let mut copy;
    let v = if simulate {
        copy = v.clone();
        &mut copy
    } else {
        v
    };
    for s in v.iter_mut().filter(|s| s.id == id) {
        let room = STACK.saturating_sub(s.count).min(n);
        s.count += room;
        n -= room;
    }
    while n > 0 && v.len() < slots {
        let put = n.min(STACK);
        v.push(Stack { id: id.to_string(), count: put });
        n -= put;
    }
    n
}

/// Puts items into a block (`ItemHandlerHelper.insertItemStacked`): what does not fit.
pub fn insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    if let Some(left) = crate::creative::insert(k) {
        return left;
    }
    if let Some(b) = c.basins.get_mut(k) {
        let left = add_to(&mut b.inputs, id, count, 9, simulate);
        if !simulate && left != count {
            crate::processing::save_basin(k, b);
        }
        return left;
    }
    if c.depots.contains_key(k) {
        if !crate::ejector::accepts(c, k) {
            return count;
        }
        return crate::deployer::depot_insert(c, k, id, count, simulate);
    }
    if c.crafters.contains_key(k) {
        return crate::crafter::insert(c, k, id, count, simulate);
    }
    if c.packagers.contains_key(k) {
        return crate::packages::insert(c, k, id, count, simulate);
    }
    if c.frogports.contains_key(k) {
        return crate::chainconv::insert(c, k, id, count, simulate);
    }
    if crate::interfaces::is_item_interface(c, k) {
        return crate::interfaces::insert(c, k, id, count, simulate);
    }
    if c.parts.get(k).is_some_and(|e| e.part.kind == Kind::Deployer) {
        return crate::deployer::hand_insert(c, k, id, count, simulate);
    }
    if c.chutes.contains_key(k) {
        return crate::chute::chute_insert(c, k, id, count, simulate, 1.0);
    }
    if crate::belt::is_belt(c, k) {
        return crate::belt::insert_at(c, k, None, id, count, simulate);
    }
    if crate::vault::is_vault(c, k) {
        return crate::vault::vault_insert(c, k, id, count, simulate);
    }
    if let Some(e) = c.parts.get_mut(k).filter(|e| e.part.kind == Kind::Millstone) {
        if crate::recipes::milling(id).is_none() {
            return count;
        }
        let have = e.st.input.as_ref().map(|i| i.count).unwrap_or(0);
        if e.st.input.as_ref().is_some_and(|i| i.id != id) {
            return count;
        }
        let put = STACK.saturating_sub(have).min(count);
        if !simulate && put > 0 {
            e.st.input = Some(Stack { id: id.to_string(), count: have + put });
            state::save(k, e.part, &e.st);
        }
        return count - put;
    }
    let pos = state::block_pos(k);
    let Some(slots) = server::container(pos) else { return count };
    let mut n = count;
    let max = max_stack(id);
    for pass in 0..2 {
        for (i, s) in slots.iter().enumerate() {
            if n == 0 {
                break;
            }
            let (have, fits) = match s {
                Some(s) if pass == 0 && crate::assembly::id_of(s) == id && s.name.is_none() && s.enchantments.is_empty() => (s.count as u32, true),
                None if pass == 1 => (0, true),
                _ => (0, false),
            };
            if !fits || have >= max {
                continue;
            }
            let put = (max - have).min(n);
            if !simulate && server::set_container_slot(pos, i as u32, Some(&crate::assembly::stack(id, (have + put) as u8))).is_err() {
                continue;
            }
            n -= put;
        }
    }
    n
}

/// Takes up to `max` items of one kind out of a block that `accept` wants
/// (`ItemHelper.extract`, upto mode): what was taken.
pub fn extract(c: &mut Create, k: &Key, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    if let Some(got) = crate::creative::extract(k, max, accept) {
        return got;
    }
    if let Some(b) = c.basins.get_mut(k) {
        let i = b.outputs.iter().position(|s| accept(&s.id))?;
        let n = b.outputs[i].count.min(max);
        let id = b.outputs[i].id.clone();
        if !simulate {
            b.outputs[i].count -= n;
            b.outputs.retain(|s| s.count > 0);
            crate::processing::save_basin(k, b);
        }
        return Some(Stack { id, count: n });
    }
    if c.depots.contains_key(k) {
        return crate::deployer::depot_extract(c, k, max, accept, simulate);
    }
    if c.chutes.contains_key(k) {
        return None;
    }
    if c.parts.get(k).is_some_and(|e| e.part.kind == Kind::Deployer) {
        return crate::deployer::hand_extract(c, k, max, accept, simulate);
    }
    if c.packagers.contains_key(k) {
        return crate::packages::extract(c, k, accept, simulate);
    }
    if c.frogports.contains_key(k) {
        return crate::chainconv::extract(c, k, accept, simulate);
    }
    if crate::interfaces::is_item_interface(c, k) {
        return crate::interfaces::extract(c, k, max, accept, simulate);
    }
    if crate::belt::is_belt(c, k) {
        return crate::belt::extract_at(c, k, max, accept, simulate).map(|(id, count)| Stack { id, count });
    }
    if crate::vault::is_vault(c, k) {
        return crate::vault::vault_extract(c, k, max, accept, simulate);
    }
    if let Some(e) = c.parts.get_mut(k).filter(|e| e.part.kind == Kind::Millstone) {
        let i = e.st.outputs.iter().position(|s| accept(&s.id))?;
        let n = e.st.outputs[i].count.min(max);
        let id = e.st.outputs[i].id.clone();
        if !simulate {
            e.st.outputs[i].count -= n;
            e.st.outputs.retain(|s| s.count > 0);
            state::save(k, e.part, &e.st);
        }
        return Some(Stack { id, count: n });
    }
    let pos = state::block_pos(k);
    let slots = server::container(pos)?;
    // Furnaces give only their result (slot 2); other containers any slot.
    let id = crate::world::id(&server::get_block(pos)).to_string();
    let only: Option<usize> = matches!(id.as_str(), "minecraft:furnace" | "minecraft:blast_furnace" | "minecraft:smoker").then_some(2);
    for (i, s) in slots.iter().enumerate() {
        if only.is_some_and(|o| o != i) {
            continue;
        }
        let Some(s) = s else { continue };
        if !accept(&crate::assembly::id_of(s)) || s.name.is_some() || !s.enchantments.is_empty() || (s.components.is_some() && s.id.starts_with("minecraft:")) {
            continue;
        }
        let n = (s.count as u32).min(max);
        if !simulate {
            let mut rest = s.clone();
            rest.count -= n as u8;
            let _ = server::set_container_slot(pos, i as u32, if rest.count == 0 { None } else { Some(&rest) });
        }
        return Some(Stack { id: crate::assembly::id_of(s), count: n });
    }
    None
}

/// How many of an item stack in one slot.
pub fn max_stack(id: &str) -> u32 {
    let i = id.trim_start_matches("minecraft:");
    let one = ["_sword", "_pickaxe", "_axe", "_shovel", "_hoe", "_helmet", "_chestplate", "_leggings", "_boots", "bucket", "_boat", "_raft", "potion", "_bed", "shulker_box", "saddle", "minecart", "_horse_armor", "elytra", "trident", "bow", "crossbow", "shield", "totem_of_undying", "shears", "flint_and_steel", "fishing_rod", "mace", "written_book", "writable_book", "music_disc", "_stew", "_soup"];
    let sixteen = ["ender_pearl", "snowball", "egg", "_sign", "_banner", "honey_bottle", "armor_stand"];
    if matches!(id, "create:wrench" | "create:goggles" | "create:sand_paper" | "create:red_sand_paper") || one.iter().any(|s| i.ends_with(s) || i == *s) && i != "bucket_of_axolotl" {
        if i == "bucket" {
            return 16;
        }
        return 1;
    }
    if sixteen.iter().any(|s| i.ends_with(s) || i == *s) {
        return 16;
    }
    STACK
}

pub const HOPPER: &str = "minecraft:hopper";

/// Vanilla hoppers pointing into one of Create's inventories hand it an item every eight
/// ticks (a hopper's cooldown): Create's blocks take items from hoppers through their item
/// handlers. Flint's hoppers only know vanilla containers, so the plugin moves the item.
pub fn hoppers(c: &mut Create) {
    let mut keys: Vec<Key> = Vec::new();
    keys.extend(c.basins.keys().copied());
    keys.extend(c.depots.keys().copied());
    keys.extend(c.chutes.keys().copied());
    keys.extend(c.crafters.keys().copied());
    keys.extend(c.packagers.keys().copied());
    keys.extend(c.parts.of(&[Kind::Deployer]));
    keys.extend(c.vault_of.keys().copied());
    keys.extend(c.interfaces.iter().filter(|(_, fluid)| !**fluid).map(|(k, _)| *k));
    // Each has its turn every eighth tick, and not all of them in the same one.
    keys.retain(|k| c.tick.wrapping_add(crate::plugin::hash(k)) % 8 == 0);
    for k in keys {
        if !crate::world::loaded(&k) {
            continue;
        }
        // (Flint tells only of land in play, and machines run on a little beyond it: so now and then
        // every side is looked at.)
        let all = c.tick.wrapping_add(crate::plugin::hash(&k)) % 512 == 0;
        for d in Dir::ALL {
            let beside = (k.0, k.1.offset(d));
            // (One of Create's own blocks is no hopper.)
            if (!all && !c.hoppers.contains(&beside)) || c.parts.contains_key(&beside) || c.vault_of.contains_key(&beside) {
                continue;
            }
            let at = state::block_pos(&beside);
            let s = server::get_block(at);
            if crate::world::id(&s) != HOPPER || crate::world::prop(&s, "facing") != Some(d.opposite().name()) {
                continue;
            }
            c.hoppers.insert(beside);
            if crate::world::prop(&s, "enabled") == Some("false") {
                continue;
            }
            let Some(slots) = server::container(at) else { continue };
            for (i, slot) in slots.iter().enumerate() {
                let Some(st) = slot else { continue };
                if insert(c, &k, &st.id, 1, false) == 0 {
                    let mut rest = st.clone();
                    rest.count -= 1;
                    let _ = server::set_container_slot(at, i as u32, if rest.count == 0 { None } else { Some(&rest) });
                    break;
                }
            }
        }
    }
}
