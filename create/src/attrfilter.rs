//! Attribute filters (`AttributeFilterScreen`, `ItemAttribute`).
//!
//! An attribute filter lets items through by what they are rather than which they are:
//! washable, smeltable, a block, in a tag, from a mod, and so on. It is in one of three
//! modes: whitelist where any attribute will do, whitelist where every one must hold, or
//! blacklist. Each attribute can be added the other way round ("is not ...").
//!
//! Used in the air it opens its screen: the top row is its list (click one to take it
//! off), the paper switches the mode, the comparator switches whether the next attribute
//! is added the other way round, and clicking an item from your inventory (bottom rows)
//! shows the attributes that item has in the third row, to click on.
//!
//! On a block it is kept as `@t:<any|all|deny>:<attr>+<attr>`; an attribute is a name,
//! `tag=<tag>` or `mod=<namespace>`, with `!` in front when added the other way round.

use flint_plugin::prelude::*;

use crate::plugin::Create;
use crate::recipes;

pub const ATTRIBUTE_FILTER: &str = "create:attribute_filter";
const DATA: &str = "create_attributes";
const MAX: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Any,
    All,
    Deny,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attrs {
    pub mode: Mode,
    pub list: Vec<String>,
}

impl Attrs {
    pub fn encode(&self) -> String {
        let m = match self.mode {
            Mode::Any => "any",
            Mode::All => "all",
            Mode::Deny => "deny",
        };
        format!("@t:{m}:{}", self.list.join("+"))
    }

    pub fn decode(s: &str) -> Option<Attrs> {
        let rest = s.strip_prefix("@t:")?;
        let (m, list) = rest.split_once(':').unwrap_or((rest, ""));
        let mode = match m {
            "all" => Mode::All,
            "deny" => Mode::Deny,
            _ => Mode::Any,
        };
        Some(Attrs { mode, list: list.split('+').filter(|a| !a.is_empty()).map(String::from).collect() })
    }

    /// `AttributeFilterWhitelistMode`: an empty filter lets everything through as a
    /// blacklist and nothing as a whitelist.
    pub fn allows(&self, id: &str) -> bool {
        let mut hits = self.list.iter().map(|a| holds(a, id));
        match self.mode {
            Mode::Any => hits.any(|h| h),
            Mode::All => !self.list.is_empty() && hits.all(|h| h),
            Mode::Deny => !hits.any(|h| h),
        }
    }
}

/// The attributes an item can be picked by, in the order the screen lists them.
const NAMES: &[(&str, &str)] = &[
    ("placeable", "is placeable"),
    ("washable", "can be washed"),
    ("smeltable", "can be smelted"),
    ("smokable", "can be smoked"),
    ("blastable", "can be blasted"),
    ("hauntable", "can be haunted"),
    ("crushable", "can be crushed"),
    ("millable", "can be milled"),
    ("pressable", "can be pressed"),
    ("fluid_container", "holds fluid"),
    ("not_stackable", "does not stack"),
    ("equipable", "can be worn"),
    ("furnace_fuel", "is furnace fuel"),
    ("fire_resistant", "is fire resistant"),
    ("package", "is a package"),
];

const FUELS: &[&str] = &[
    "minecraft:coal", "minecraft:charcoal", "minecraft:coal_block", "minecraft:lava_bucket", "minecraft:blaze_rod",
    "minecraft:stick", "minecraft:dried_kelp_block", "minecraft:bamboo", "minecraft:scaffolding", "minecraft:bookshelf",
    "minecraft:crafting_table", "minecraft:chest", "minecraft:barrel", "minecraft:bow", "minecraft:fishing_rod", "minecraft:ladder",
];

fn equipable(id: &str) -> bool {
    ["_helmet", "_chestplate", "_leggings", "_boots", "_head", "_skull"].iter().any(|s| id.ends_with(s))
        || matches!(id, "minecraft:elytra" | "minecraft:carved_pumpkin" | "minecraft:turtle_helmet")
        || id.contains("diving_helmet")
        || id.contains("diving_boots")
        || id.contains("backtank")
        || id == "create:goggles"
}

fn fuel(id: &str) -> bool {
    FUELS.contains(&id)
        || ["_planks", "_log", "_wood", "_sapling", "_slab", "_fence", "_door", "_trapdoor", "_sign", "_boat"].iter().any(|s| id.ends_with(s))
            && !id.contains("crimson")
            && !id.contains("warped")
            && id.starts_with("minecraft:")
            && !id.contains("stone")
            && !id.contains("brick")
}

fn plain(name: &str, id: &str) -> bool {
    let mut none = || 1.0;
    match name {
        "placeable" => server::get_block_info(id).is_some(),
        "washable" => recipes::splashing(id).is_some(),
        "hauntable" => recipes::haunting(id).is_some(),
        "smeltable" => recipes::smelting(id),
        "smokable" => recipes::fan_process(recipes::FanKind::Smoking, id, &mut none).is_some(),
        "blastable" => recipes::fan_process(recipes::FanKind::Blasting, id, &mut none).is_some_and(|r| !r.is_empty()),
        "crushable" => recipes::crushing(id).is_some(),
        "millable" => recipes::milling(id).is_some(),
        "pressable" => recipes::pressing(id).is_some(),
        "fluid_container" => crate::fluids::emptying(id).is_some(),
        "not_stackable" => crate::inv::max_stack(id) == 1,
        "equipable" => equipable(id),
        "furnace_fuel" => fuel(id),
        "fire_resistant" => recipes::fire_resistant(id),
        "package" => crate::packages::number_of_id(id).is_some(),
        _ => false,
    }
}

/// Whether an attribute holds for an item.
pub fn holds(attr: &str, id: &str) -> bool {
    if let Some(a) = attr.strip_prefix('!') {
        return !holds(a, id);
    }
    if let Some(t) = attr.strip_prefix("tag=") {
        let base = crate::packages::number_of_id(id).map(|_| crate::packages::PACKAGE).unwrap_or(id);
        return server::has_tag(TagKind::Item, base, t);
    }
    if let Some(m) = attr.strip_prefix("mod=") {
        return id.split(':').next() == Some(m);
    }
    plain(attr, id)
}

/// The attributes an item has, for the screen to offer.
pub fn of(id: &str) -> Vec<String> {
    let mut out: Vec<String> = NAMES.iter().filter(|(n, _)| plain(n, id)).map(|(n, _)| n.to_string()).collect();
    out.push(format!("mod={}", id.split(':').next().unwrap_or("minecraft")));
    for t in COMMON_TAGS {
        if out.len() >= MAX {
            break;
        }
        if server::has_tag(TagKind::Item, id, t) {
            out.push(format!("tag={t}"));
        }
    }
    out.truncate(MAX);
    out
}

const COMMON_TAGS: &[&str] = &[
    "minecraft:logs", "minecraft:planks", "minecraft:wool", "minecraft:saplings", "minecraft:leaves", "minecraft:flowers",
    "minecraft:coals", "minecraft:fishes", "minecraft:arrows", "minecraft:swords", "minecraft:pickaxes", "minecraft:axes",
    "minecraft:shovels", "minecraft:hoes", "minecraft:stone_bricks", "minecraft:sand", "minecraft:terracotta",
    "c:ingots", "c:nuggets", "c:ores", "c:raw_materials", "c:gems", "c:dusts", "c:crops", "c:seeds", "c:dyes", "c:foods",
];

pub fn describe(attr: &str) -> String {
    let (neg, a) = match attr.strip_prefix('!') {
        Some(a) => (true, a),
        None => (false, attr),
    };
    let text = if let Some(t) = a.strip_prefix("tag=") {
        format!("is tagged {t}")
    } else if let Some(m) = a.strip_prefix("mod=") {
        format!("is from {m}")
    } else {
        NAMES.iter().find(|(n, _)| *n == a).map(|(_, d)| d.to_string()).unwrap_or_else(|| a.to_string())
    };
    if neg { format!("not: {text}") } else { text }
}

pub fn show(filter: &str) -> Option<String> {
    let a = Attrs::decode(filter)?;
    let names: Vec<String> = a.list.iter().map(|x| describe(x)).collect();
    let mode = match a.mode {
        Mode::Any => "any of",
        Mode::All => "all of",
        Mode::Deny => "none of",
    };
    Some(format!("{mode}: {}", if names.is_empty() { "nothing".to_string() } else { names.join(", ") }))
}

pub fn attrs_of(stack: &ItemStack) -> Attrs {
    let Some(c) = stack.components.as_deref() else { return Attrs::default() };
    let Some(at) = c.find(DATA) else { return Attrs::default() };
    let rest = &c[at + DATA.len()..];
    let Some(open) = rest.find('"') else { return Attrs::default() };
    let Some(close) = rest[open + 1..].find('"') else { return Attrs::default() };
    Attrs::decode(&rest[open + 1..open + 1 + close]).unwrap_or_default()
}

pub fn stack_with(a: &Attrs) -> ItemStack {
    let mut s = ItemStack::new(ATTRIBUTE_FILTER, 1).components(&format!("{{\"minecraft:custom_data\":{{{DATA}:\"{}\"}}}}", a.encode()));
    let mut lore = vec![format!(
        "§7{}",
        match a.mode {
            Mode::Any => "Whitelist (any)",
            Mode::All => "Whitelist (all)",
            Mode::Deny => "Blacklist",
        }
    )];
    lore.extend(a.list.iter().map(|x| format!("§f- {}", describe(x))));
    s.lore = lore;
    s
}

// ---------------------------------------------------------------- the screen

#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub player: i32,
    pub slot: u8,
    pub offered: Vec<String>,
    pub candidates: Vec<String>,
    pub invert: bool,
}

fn offered(player: i32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in server::inventory(player).into_iter().flatten() {
        let id = crate::assembly::id_of(&s);
        if s.id != ATTRIBUTE_FILTER && !out.contains(&id) {
            out.push(id);
        }
    }
    out.truncate(27);
    out
}

fn paper(name: String) -> ItemStack {
    let mut p = ItemStack::new("minecraft:paper", 1);
    p.name = Some(name);
    p
}

fn mode_item(a: &Attrs) -> ItemStack {
    let mut m = ItemStack::new("minecraft:writable_book", 1);
    m.name = Some(match a.mode {
        Mode::Any => "§aWhitelist (any) §7(click to switch)".into(),
        Mode::All => "§aWhitelist (all) §7(click to switch)".into(),
        Mode::Deny => "§cBlacklist §7(click to switch)".into(),
    });
    m
}

fn invert_item(inv: bool) -> ItemStack {
    let mut m = ItemStack::new(if inv { "minecraft:redstone_torch" } else { "minecraft:lever" }, 1);
    m.name = Some(if inv { "§cAdd as: is not".into() } else { "§aAdd as: is".into() });
    m
}

fn draw(player: i32, a: &Attrs, s: &Screen) {
    for i in 0..MAX as u32 {
        server::set_menu_item(player, i, a.list.get(i as usize).map(|x| paper(format!("§f{}", describe(x)))).as_ref());
        server::set_menu_item(player, 18 + i, s.candidates.get(i as usize).map(|x| paper(format!("§e+ {}", describe(&if s.invert { format!("!{x}") } else { x.clone() })))).as_ref());
    }
    server::set_menu_item(player, 12, Some(&mode_item(a)));
    server::set_menu_item(player, 14, Some(&invert_item(s.invert)));
}

fn held_slot(player: &Player) -> Option<u8> {
    let inv = server::inventory(player.id);
    let held = player.held_item.as_ref()?;
    (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == held.id && s.components == held.components))
}

pub fn open(c: &mut Create, player: &Player) {
    let Some(stack) = player.held_item.as_ref() else { return };
    let Some(slot) = held_slot(player) else { return };
    let a = attrs_of(stack);
    let offer = offered(player.id);
    let mut m = ItemMenu::new("Attribute Filter", 6);
    for (i, x) in a.list.iter().enumerate() {
        m = m.item(i as u32, paper(format!("§f{}", describe(x))));
    }
    for (i, id) in offer.iter().enumerate() {
        m = m.item(27 + i as u32, crate::assembly::stack(id, 1));
    }
    m = m.item(12, mode_item(&a)).item(14, invert_item(false));
    if let Ok(id) = server::show_menu(player.id, &m) {
        c.attr_menus.insert(id, Screen { player: player.id, slot, offered: offer, candidates: Vec::new(), invert: false });
    }
}

pub fn click(c: &mut Create, player: &Player, menu_id: u32, slot: u32) {
    let Some(mut s) = c.attr_menus.get(&menu_id).cloned() else { return };
    if s.player != player.id {
        return;
    }
    let inv = server::inventory(player.id);
    let Some(Some(stack)) = inv.get(s.slot as usize).cloned() else { return };
    if stack.id != ATTRIBUTE_FILTER {
        return;
    }
    let mut a = attrs_of(&stack);
    match slot {
        12 => {
            a.mode = match a.mode {
                Mode::Any => Mode::All,
                Mode::All => Mode::Deny,
                Mode::Deny => Mode::Any,
            }
        }
        14 => s.invert = !s.invert,
        n if (n as usize) < MAX => {
            if (n as usize) < a.list.len() {
                a.list.remove(n as usize);
            }
        }
        n if (18..27).contains(&n) => {
            if let Some(x) = s.candidates.get(n as usize - 18) {
                let x = if s.invert { format!("!{x}") } else { x.clone() };
                if !a.list.contains(&x) && a.list.len() < MAX {
                    a.list.push(x);
                }
            }
        }
        n if n >= 27 => {
            if let Some(id) = s.offered.get(n as usize - 27) {
                s.candidates = of(id);
            }
        }
        _ => return,
    }
    let _ = server::set_slot(player.id, s.slot, Some(&stack_with(&a)));
    draw(player.id, &a, &s);
    c.attr_menus.insert(menu_id, s);
}

/// Sets the held attribute filter (for operators): `any|all|deny attr...`.
pub fn set(player: &Player, mode: &str, list: &[String]) -> bool {
    let Some(slot) = held_slot(player) else { return false };
    if player.held_item.as_ref().is_none_or(|s| s.id != ATTRIBUTE_FILTER) {
        return false;
    }
    let mode = match mode {
        "all" => Mode::All,
        "deny" => Mode::Deny,
        _ => Mode::Any,
    };
    let a = Attrs { mode, list: list.iter().take(MAX).cloned().collect() };
    server::set_slot(player.id, slot, Some(&stack_with(&a))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding() {
        let a = Attrs { mode: Mode::All, list: vec!["washable".into(), "!mod=create".into(), "tag=minecraft:logs".into()] };
        assert_eq!(Attrs::decode(&a.encode()), Some(a.clone()));
        assert!(holds("mod=create", "create:zinc_ingot") && holds("!mod=create", "minecraft:dirt"));
        let deny = Attrs { mode: Mode::Deny, list: vec!["mod=create".into()] };
        assert!(deny.allows("minecraft:dirt") && !deny.allows("create:cogwheel"));
        assert!(!Attrs { mode: Mode::All, list: vec![] }.allows("minecraft:dirt"));
    }
}
