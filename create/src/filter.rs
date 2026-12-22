//! List filters (`content/logistics/filter`).
//!
//! A filter item holds up to 18 items and is a whitelist or a blacklist. Used in the air it
//! opens its screen: the top two rows are its list (click one to take it off), the paper
//! switches between whitelist and blacklist, and the bottom rows show the kinds of item in
//! your inventory (click one to add it). Put on a brass
//! funnel, brass tunnel side, smart chute, smart observer or threshold switch (by using the
//! filter on it, as with any item), the block lets through what the filter allows.
//!
//! On a block, a filter is kept as a string: an item id, or `@w:` / `@b:` and the listed
//! ids joined by `+` (`FilterItemStack`).

use crate::plugin::Create;
use flint_plugin::prelude::*;

pub const FILTER: &str = "create:filter";
const DATA: &str = "create_filter";
const SLOTS: usize = 18;

/// A filter's items and whether it lets them (true) or all else through.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub items: Vec<String>,
    pub deny: bool,
}

impl List {
    fn encode(&self) -> String {
        format!("@{}:{}", if self.deny { "b" } else { "w" }, self.items.join("+"))
    }

    fn decode(s: &str) -> Option<List> {
        let rest = s.strip_prefix('@')?;
        let (mode, items) = rest.split_once(':')?;
        Some(List { deny: mode == "b", items: items.split('+').filter(|i| !i.is_empty()).map(|i| i.to_string()).collect() })
    }

    pub fn allows(&self, id: &str) -> bool {
        self.items.iter().any(|i| i == id) != self.deny
    }
}

/// Whether a block's filter lets an item through: an item id matches itself; a list
/// filter its list.
pub fn matches(filter: &str, id: &str) -> bool {
    // A package filter: packages whose address it matches.
    if let Some(addr) = filter.strip_prefix("@a:") {
        return crate::packages::address_of_id(id).is_some_and(|a| crate::packages::match_address(&a, addr));
    }
    if let Some(a) = crate::attrfilter::Attrs::decode(filter) {
        return a.allows(id);
    }
    match List::decode(filter) {
        Some(l) => l.allows(id),
        None => filter == id,
    }
}

/// How a filter shows in a block's info.
pub fn show(filter: &str) -> String {
    if let Some(addr) = filter.strip_prefix("@a:") {
        return format!("packages to {addr}");
    }
    if let Some(s) = crate::attrfilter::show(filter) {
        return s;
    }
    match List::decode(filter) {
        Some(l) => {
            let names: Vec<&str> = l.items.iter().map(|i| i.trim_start_matches("minecraft:")).collect();
            format!("{} {}", if l.deny { "anything but" } else { "only" }, if names.is_empty() { "nothing".to_string() } else { names.join(", ") })
        }
        None => filter.to_string(),
    }
}

pub fn list_of(stack: &ItemStack) -> List {
    let Some(c) = stack.components.as_deref() else { return List::default() };
    let Some(at) = c.find(DATA) else { return List::default() };
    let rest = &c[at + DATA.len()..];
    let Some(open) = rest.find('"') else { return List::default() };
    let Some(close) = rest[open + 1..].find('"') else { return List::default() };
    List::decode(&rest[open + 1..open + 1 + close]).unwrap_or_default()
}

/// What putting an item on a block sets its filter to: a filter item's list, or the item.
pub fn filter_string(stack: Option<&ItemStack>) -> Option<String> {
    let s = stack?;
    if s.id == FILTER {
        return Some(list_of(s).encode());
    }
    if s.id == crate::attrfilter::ATTRIBUTE_FILTER {
        return Some(crate::attrfilter::attrs_of(s).encode());
    }
    if s.id == crate::packages::PACKAGE_FILTER {
        return Some(format!("@a:{}", crate::packages::filter_address(s)));
    }
    Some(s.id.clone())
}

fn stack_with(l: &List) -> ItemStack {
    let mut s = ItemStack::new(FILTER, 1).components(&format!("{{\"minecraft:custom_data\":{{{DATA}:\"{}\"}}}}", l.encode()));
    let mut lore = vec![format!("§7{}", if l.deny { "Blacklist" } else { "Whitelist" })];
    lore.extend(l.items.iter().map(|i| format!("§f- {}", i.trim_start_matches("minecraft:"))));
    s.lore = lore;
    s
}

/// The kinds of item a player carries, as the filter screen offers them.
fn offered(player: i32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in server::inventory(player).into_iter().flatten() {
        if s.id != FILTER && !out.contains(&s.id) {
            out.push(s.id);
        }
    }
    out.truncate(27);
    out
}

fn menu(l: &List, offer: &[String]) -> ItemMenu {
    let mut m = ItemMenu::new("Filter", 6);
    for (i, id) in l.items.iter().enumerate() {
        m = m.item(i as u32, ItemStack::new(id, 1));
    }
    for (i, id) in offer.iter().enumerate() {
        m = m.item(27 + i as u32, ItemStack::new(id, 1));
    }
    m.item(22, mode_item(l))
}

fn mode_item(l: &List) -> ItemStack {
    let mut mode = ItemStack::new("minecraft:paper", 1);
    mode.name = Some(if l.deny { "§cBlacklist §7(click to switch)".into() } else { "§aWhitelist §7(click to switch)".into() });
    mode
}

fn held_slot(player: &Player) -> Option<u8> {
    let inv = server::inventory(player.id);
    let held = player.held_item.as_ref()?;
    (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == held.id && s.components == held.components))
}

/// The filter used in the air: its screen.
pub fn open(c: &mut Create, player: &Player) {
    let Some(stack) = player.held_item.as_ref() else { return };
    let Some(slot) = held_slot(player) else { return };
    let l = list_of(stack);
    if let Ok(id) = server::show_menu(player.id, &menu(&l, &offered(player.id))) {
        c.filter_menus.insert(id, (player.id, slot));
    }
}

/// A click in a filter's screen: a listed item comes off, the paper switches the mode, and
/// an item clicked in the inventory goes on the list.
pub fn click(c: &mut Create, player: &Player, menu_id: u32, slot: u32) {
    let Some((pid, hand)) = c.filter_menus.get(&menu_id).copied() else { return };
    if pid != player.id {
        return;
    }
    let inv = server::inventory(player.id);
    let Some(Some(stack)) = inv.get(hand as usize).cloned() else { return };
    if stack.id != FILTER {
        return;
    }
    let mut l = list_of(&stack);
    match slot {
        22 => l.deny = !l.deny,
        s if (s as usize) < SLOTS => {
            if (s as usize) < l.items.len() {
                l.items.remove(s as usize);
            }
        }
        s if s >= 27 => {
            if let Some(id) = offered(player.id).get(s as usize - 27) {
                if !l.items.contains(id) && l.items.len() < SLOTS {
                    l.items.push(id.clone());
                }
            }
        }
        _ => return,
    }
    let _ = server::set_slot(player.id, hand, Some(&stack_with(&l)));
    // The screen shows the list as it now is.
    for i in 0..SLOTS as u32 {
        server::set_menu_item(player.id, i, l.items.get(i as usize).map(|id| ItemStack::new(id, 1)).as_ref());
    }
    server::set_menu_item(player.id, 22, Some(&mode_item(&l)));
}

/// Sets the held filter's list (for operators).
pub fn set_list(player: &Player, deny: bool, items: &[String]) -> bool {
    let Some(slot) = held_slot(player) else { return false };
    if player.held_item.as_ref().is_none_or(|s| s.id != FILTER) {
        return false;
    }
    let l = List { deny, items: items.iter().take(SLOTS).cloned().collect() };
    server::set_slot(player.id, slot, Some(&stack_with(&l))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists() {
        let l = List { items: vec!["minecraft:coal".into(), "minecraft:iron_ingot".into()], deny: false };
        let s = l.encode();
        assert!(matches(&s, "minecraft:coal") && !matches(&s, "minecraft:dirt"));
        let b = List { deny: true, ..l.clone() }.encode();
        assert!(!matches(&b, "minecraft:coal") && matches(&b, "minecraft:dirt"));
        assert!(matches("minecraft:dirt", "minecraft:dirt"));
        assert_eq!(list_of(&stack_with(&l)), l);
        assert_eq!(show(&s), "only coal, iron_ingot");
    }
}
