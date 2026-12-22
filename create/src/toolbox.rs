//! Toolboxes (`content/equipment/toolbox`).
//!
//! A toolbox is a dyed box of nine slots, opened by using it. Press the swap-hands key
//! within 10 blocks of one to see what it holds and take a stack out (Create's toolbox
//! menu); sneak and press it to put the item in your hand back in the nearest toolbox. Dye
//! recolours a toolbox, which keeps its items.

use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

/// `ToolboxHandler.getMaxRange`.
const RANGE: f64 = 10.0;

pub fn is_toolbox(id: &str) -> bool {
    id.strip_prefix("create:").and_then(|n| n.strip_suffix("_toolbox")).is_some_and(|c| crate::bearing::COLORS.contains(&c))
}

pub fn load(c: &mut Create, k: Key) {
    c.toolboxes.insert(k);
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if is_toolbox(o) && !is_toolbox(n) && c.toolboxes.remove(&k) {
        delete_thing(&k);
    }
    if is_toolbox(n) && c.toolboxes.insert(k) {
        save_thing(&k, "toolbox", String::new());
    }
}

/// The nearest toolbox within reach of a player.
fn nearest(c: &Create, player: &Player) -> Option<Key> {
    let l = player.location;
    let dim = state::key(&BlockPos { dimension: l.dimension, x: 0, y: 0, z: 0 }).0;
    c.toolboxes
        .iter()
        .filter(|k| k.0 == dim)
        .map(|k| (*k, ((k.1.x as f64 + 0.5 - l.x).powi(2) + (k.1.y as f64 + 0.5 - l.y).powi(2) + (k.1.z as f64 + 0.5 - l.z).powi(2)).sqrt()))
        .filter(|(_, d)| *d <= RANGE)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// The swap-hands key near a toolbox: its menu, or with sneaking the held item goes back
/// into it. True when a toolbox was in reach.
pub fn key(c: &mut Create, player: &Player) -> bool {
    let Some(k) = nearest(c, player) else { return false };
    let pos = state::block_pos(&k);
    if player.sneaking {
        let Some(held) = player.held_item.clone() else { return true };
        match server::insert_item(pos, &held, None) {
            Ok(left) => {
                let put = held.count - left.map(|l| l.count).unwrap_or(0);
                if put > 0 {
                    server::take_item(player.id, &held.id, put as u32);
                    player.send_action_bar(&format!("§6Toolbox§7: put back §f{put} {}", held.id.trim_start_matches("minecraft:")));
                }
            }
            Err(_) => {}
        }
        return true;
    }
    let items = server::container(pos).unwrap_or_default();
    let mut m = ItemMenu::new("Toolbox", 1);
    for (i, s) in items.iter().enumerate().take(9) {
        if let Some(s) = s {
            m = m.item(i as u32, s.clone());
        }
    }
    if let Ok(id) = server::show_menu(player.id, &m) {
        c.toolbox_menus.insert(id, k);
    }
    true
}

/// A slot clicked in the toolbox menu: that stack goes to the player.
pub fn click(c: &mut Create, player: &Player, menu: u32, slot: u32) {
    let Some(k) = c.toolbox_menus.get(&menu).copied() else { return };
    let pos = state::block_pos(&k);
    let Some(Some(s)) = server::container(pos).and_then(|v| v.get(slot as usize).cloned()) else { return };
    if server::give_item(player.id, &s).is_ok() {
        let _ = server::set_container_slot(pos, slot, None);
        server::set_menu_item(player.id, slot, None);
    }
}

/// Dye on a toolbox recolours it, keeping its items.
pub fn dye(c: &mut Create, player: &Player, k: Key, held: &str) -> bool {
    let Some(color) = held.strip_prefix("minecraft:").and_then(|h| h.strip_suffix("_dye")).filter(|col| crate::bearing::COLORS.contains(col)) else { return false };
    let pos = state::block_pos(&k);
    let old = server::get_block(pos);
    let new = format!("create:{color}_toolbox");
    if world::id(&old) == new {
        return true;
    }
    let items = server::container(pos).unwrap_or_default();
    let state = match world::prop(&old, "facing") {
        Some(f) => format!("{new}[facing={f}]"),
        None => new.clone(),
    };
    // Empty it first so the old box drops nothing, then fill the new one.
    for i in 0..items.len() {
        let _ = server::set_container_slot(pos, i as u32, None);
    }
    if server::set_block(pos, &state).is_ok() {
        for (i, s) in items.into_iter().enumerate() {
            if let Some(s) = s {
                let _ = server::set_container_slot(pos, i as u32, Some(&s));
            }
        }
        block_changed(c, pos, &old, &state);
        if player.game_mode != GameMode::Creative {
            server::take_item(player.id, held, 1);
        }
    }
    true
}
