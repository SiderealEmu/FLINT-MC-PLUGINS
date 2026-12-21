//! Items as players write them: `diamond_sword 1 sharpness:5 name:&6Excalibur`.

use crate::snbt::{Value, quote};
use crate::text::{color, parse_duration};
use flint_plugin::ItemStack;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

const ITEMS: &str = include_str!("../data/items.txt");
const ENTITIES: &str = include_str!("../data/entities.txt");
const EFFECTS: &str = include_str!("../data/effects.txt");

/// The game's enchantments and their highest level.
pub const ENCHANTMENTS: &[(&str, u8)] = &[
    ("aqua_affinity", 1), ("bane_of_arthropods", 5), ("binding_curse", 1), ("blast_protection", 4), ("breach", 4), ("channeling", 1),
    ("density", 5), ("depth_strider", 3), ("efficiency", 5), ("feather_falling", 4), ("fire_aspect", 2), ("fire_protection", 4),
    ("flame", 1), ("fortune", 3), ("frost_walker", 2), ("impaling", 5), ("infinity", 1), ("knockback", 2), ("looting", 3), ("loyalty", 3),
    ("luck_of_the_sea", 3), ("lunge", 3), ("lure", 3), ("mending", 1), ("multishot", 1), ("piercing", 4), ("power", 5),
    ("projectile_protection", 4), ("protection", 4), ("punch", 2), ("quick_charge", 3), ("respiration", 3), ("riptide", 3), ("sharpness", 5),
    ("silk_touch", 1), ("smite", 5), ("soul_speed", 3), ("sweeping_edge", 3), ("swift_sneak", 3), ("thorns", 3), ("unbreaking", 3),
    ("vanishing_curse", 1), ("wind_burst", 3),
];

/// Shorter names for things people give often.
const ALIASES: &[(&str, &str)] = &[
    ("dsword", "diamond_sword"), ("dpick", "diamond_pickaxe"), ("dpickaxe", "diamond_pickaxe"), ("daxe", "diamond_axe"), ("dshovel", "diamond_shovel"),
    ("dhelmet", "diamond_helmet"), ("dchest", "diamond_chestplate"), ("dlegs", "diamond_leggings"), ("dboots", "diamond_boots"),
    ("isword", "iron_sword"), ("ipick", "iron_pickaxe"), ("iaxe", "iron_axe"), ("ishovel", "iron_shovel"),
    ("nsword", "netherite_sword"), ("npick", "netherite_pickaxe"), ("naxe", "netherite_axe"),
    ("gapple", "golden_apple"), ("egapple", "enchanted_golden_apple"), ("godapple", "enchanted_golden_apple"), ("notchapple", "enchanted_golden_apple"),
    ("wood", "oak_log"), ("log", "oak_log"), ("planks", "oak_planks"), ("cobble", "cobblestone"), ("grass", "grass_block"), ("steak", "cooked_beef"),
    ("pearl", "ender_pearl"), ("epearl", "ender_pearl"), ("xpbottle", "experience_bottle"), ("bookandquill", "writable_book"), ("workbench", "crafting_table"),
    ("iron", "iron_ingot"), ("gold", "gold_ingot"), ("copper", "copper_ingot"), ("netherite", "netherite_ingot"), ("lapis", "lapis_lazuli"),
    ("wool", "white_wool"), ("concrete", "white_concrete"), ("bed", "red_bed"), ("spawner", "spawner"), ("rocket", "firework_rocket"),
];

pub struct ItemInfo {
    pub max_stack: u8,
    /// 0 for things that do not wear out.
    pub durability: u32,
}

fn table() -> &'static HashMap<&'static str, ItemInfo> {
    static T: OnceLock<HashMap<&'static str, ItemInfo>> = OnceLock::new();
    T.get_or_init(|| {
        ITEMS
            .lines()
            .filter_map(|l| {
                let mut w = l.split(' ');
                Some((w.next()?, ItemInfo { max_stack: w.next()?.parse().ok()?, durability: w.next()?.parse().ok()? }))
            })
            .collect()
    })
}

pub fn item_names() -> impl Iterator<Item = &'static str> {
    ITEMS.lines().filter_map(|l| l.split(' ').next())
}

pub fn entity_names() -> impl Iterator<Item = &'static str> {
    ENTITIES.lines()
}

pub fn effect_names() -> impl Iterator<Item = &'static str> {
    EFFECTS.lines()
}

/// The id without `minecraft:`.
pub fn short(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// What the game says of a vanilla item.
pub fn info(id: &str) -> Option<&'static ItemInfo> {
    table().get(short(id))
}

/// The full id of what someone typed: a vanilla id, a short name, or a plugin's item
/// (`gems:ruby`), which only the server can check.
pub fn item_id(typed: &str) -> Option<String> {
    let t = typed.to_ascii_lowercase();
    if let Some((ns, _)) = t.split_once(':') {
        if ns != "minecraft" {
            return Some(t);
        }
    }
    let s = short(&t).replace('-', "_");
    if table().contains_key(s.as_str()) {
        return Some(format!("minecraft:{s}"));
    }
    if let Some((_, full)) = ALIASES.iter().find(|(a, _)| *a == s) {
        return Some(format!("minecraft:{full}"));
    }
    let squeezed = s.replace('_', "");
    item_names().find(|n| n.replace('_', "") == squeezed).map(|n| format!("minecraft:{n}"))
}

pub fn enchantment(typed: &str) -> Option<(&'static str, u8)> {
    let t = short(typed).to_ascii_lowercase().replace(['_', '-'], "");
    let t = match t.as_str() {
        "sharp" | "dmg" => "sharpness",
        "eff" | "digspeed" => "efficiency",
        "prot" => "protection",
        "unb" | "dura" | "durability" => "unbreaking",
        "silk" => "silktouch",
        "featherfall" => "featherfalling",
        "curseofbinding" => "bindingcurse",
        "curseofvanishing" => "vanishingcurse",
        t => t,
    };
    ENCHANTMENTS.iter().find(|(n, _)| n.replace('_', "") == t).copied()
}

/// An effect's id, also by its common names.
pub fn effect(typed: &str) -> Option<&'static str> {
    let t = short(typed).to_ascii_lowercase().replace('-', "_");
    let t = match t.as_str() {
        "swiftness" => "speed",
        "leaping" | "jump" => "jump_boost",
        "healing" | "heal" => "instant_health",
        "harming" | "harm" => "instant_damage",
        "regen" => "regeneration",
        "nightvision" => "night_vision",
        "invis" => "invisibility",
        "fireres" => "fire_resistance",
        t => t,
    };
    effect_names().find(|e| *e == t)
}

pub fn entity(typed: &str) -> Option<&'static str> {
    let t = short(typed).to_ascii_lowercase().replace('-', "_");
    let t = match t.as_str() {
        "pigzombie" | "pigman" => "zombified_piglin",
        "snowman" => "snow_golem",
        "irongolem" => "iron_golem",
        "cavespider" => "cave_spider",
        "mooshroomcow" | "mushroomcow" => "mooshroom",
        "enderdragon" => "ender_dragon",
        "witherskeleton" => "wither_skeleton",
        "tnt" | "primedtnt" => "tnt",
        t => t,
    };
    entity_names().find(|e| *e == t)
}

/// Words typed after an item (`sharpness:5 name:&6Hi`) put on the stack. `unsafe_levels`
/// allows enchantments beyond the game's own levels.
pub fn apply(stack: &mut ItemStack, words: &[&str], unsafe_levels: bool) -> Result<(), String> {
    let mut comps = stack.components.as_deref().and_then(Value::parse).unwrap_or(Value::Map(Vec::new()));
    let id = short(&stack.id).to_string();
    let mut potion: Vec<(String, u8, i64)> = Vec::new();
    for w in words {
        let (key, val) = w.split_once(':').unwrap_or((w, ""));
        let text = || color(&val.replace('_', " "));
        match key.to_ascii_lowercase().as_str() {
            "name" => stack.name = Some(text()),
            "lore" => stack.lore = text().split('|').map(String::from).collect(),
            "unbreakable" => comps.set("minecraft:unbreakable", Value::Map(Vec::new())),
            "damage" => stack.damage = val.parse().map_err(|_| format!("\"{val}\" is not a number"))?,
            "glint" => comps.set("minecraft:enchantment_glint_override", Value::Raw("true".into())),
            "player" | "owner" if id == "player_head" => {
                comps.set("minecraft:profile", Value::Map(vec![("name".into(), Value::Text(val.into()))]));
            }
            "color" | "colour" if id.starts_with("leather_") => {
                let n = i32::from_str_radix(val.trim_start_matches('#'), 16).map_err(|_| format!("\"{val}\" is not a colour (write it like #ff8800)"))?;
                comps.set("minecraft:dyed_color", Value::Raw(n.to_string()));
            }
            "author" if id == "written_book" => set_in(&mut comps, "minecraft:written_book_content", "author", Value::Text(text())),
            "title" if id == "written_book" => set_in(&mut comps, "minecraft:written_book_content", "title", Value::Text(text())),
            "effect" => {
                let e = effect(val).ok_or_else(|| format!("There is no effect called {val}"))?;
                potion.push((format!("minecraft:{e}"), 0, 60));
            }
            // The words after `effect:` belong to it; without one, `power` is the bow's.
            "power" if !potion.is_empty() => {
                let n: u8 = val.parse().ok().filter(|n| *n > 0).ok_or("The power is a number from 1 to 255")?;
                potion.last_mut().unwrap().1 = n - 1;
            }
            "duration" if !potion.is_empty() => {
                potion.last_mut().unwrap().2 = parse_duration(val).filter(|d| *d <= 1_000_000).ok_or_else(|| format!("\"{val}\" is not a duration"))?;
            }
            _ => {
                let (e, max) = enchantment(key).ok_or_else(|| format!("\"{key}\" is not an enchantment or anything else an item can have"))?;
                let level: u8 = if val.is_empty() { max } else { val.parse().map_err(|_| format!("\"{val}\" is not a level"))? };
                if level > max && !unsafe_levels {
                    return Err(format!("{e} goes up to {max}"));
                }
                let e = format!("minecraft:{e}");
                stack.enchantments.retain(|x| x.id != e);
                if level > 0 {
                    stack.enchantments.push(flint_plugin::Enchantment { id: e, level });
                }
            }
        }
    }
    if !potion.is_empty() {
        let list = potion
            .iter()
            .map(|(e, amp, secs)| {
                Value::Map(vec![
                    ("id".into(), Value::Text(e.clone())),
                    ("amplifier".into(), Value::Raw(format!("{}b", *amp as i8))),
                    ("duration".into(), Value::Raw((secs * 20).to_string())),
                ])
            })
            .collect();
        comps.set("minecraft:potion_contents", Value::Map(vec![("custom_effects".into(), Value::List(list))]));
    }
    stack.components = match &comps {
        Value::Map(m) if m.is_empty() => None,
        c => Some(c.to_string()),
    };
    Ok(())
}

fn set_in(v: &mut Value, outer: &str, key: &str, new: Value) {
    let mut inner = v.get(outer).cloned().unwrap_or(Value::Map(Vec::new()));
    inner.set(key, new);
    v.set(outer, inner);
}

/// `id [count] [meta...]`. The count may be bigger than a stack.
pub fn parse_words(words: &[&str], default_count: Option<u32>, unsafe_levels: bool) -> Result<(ItemStack, u32), String> {
    let (first, rest) = words.split_first().ok_or("Name an item")?;
    let id = item_id(first).ok_or_else(|| format!("There is no item called {first}"))?;
    let mut stack = ItemStack::new(&id, 1);
    let (count, rest) = match rest.first().and_then(|w| w.parse::<u32>().ok()) {
        Some(n) => (n, &rest[1..]),
        None => (default_count.unwrap_or_else(|| info(&id).map_or(1, |i| i.max_stack as u32)), rest),
    };
    if count == 0 || count > 64 * 36 {
        return Err("The amount is a number from 1 to 2304".into());
    }
    apply(&mut stack, rest, unsafe_levels)?;
    Ok((stack, count))
}

/// A line of a kit in the config.
pub fn parse_line(line: &str) -> Result<(ItemStack, u32), String> {
    parse_words(&line.split_whitespace().collect::<Vec<_>>(), Some(1), true)
}

/// An item stack as it is kept in the database (kits made in the game).
#[derive(Clone, Serialize, Deserialize)]
pub struct Saved {
    pub id: String,
    pub count: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lore: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enchantments: Vec<(String, u8)>,
    #[serde(default)]
    pub damage: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<String>,
}

impl From<&ItemStack> for Saved {
    fn from(s: &ItemStack) -> Saved {
        Saved {
            id: s.id.clone(),
            count: s.count,
            name: s.name.clone(),
            lore: s.lore.clone(),
            enchantments: s.enchantments.iter().map(|e| (e.id.clone(), e.level)).collect(),
            damage: s.damage,
            components: s.components.clone(),
        }
    }
}

impl From<&Saved> for ItemStack {
    fn from(s: &Saved) -> ItemStack {
        ItemStack {
            id: s.id.clone(),
            count: s.count,
            name: s.name.clone(),
            lore: s.lore.clone(),
            enchantments: s.enchantments.iter().map(|(id, level)| flint_plugin::Enchantment { id: id.clone(), level: *level }).collect(),
            damage: s.damage,
            components: s.components.clone(),
        }
    }
}

/// Nine (or four) of one item that pack into one of another, for /condense.
pub const CONDENSE: &[(&str, u32, &str)] = &[
    ("iron_nugget", 9, "iron_ingot"), ("gold_nugget", 9, "gold_ingot"), ("copper_nugget", 9, "copper_ingot"),
    ("iron_ingot", 9, "iron_block"), ("gold_ingot", 9, "gold_block"), ("copper_ingot", 9, "copper_block"), ("netherite_ingot", 9, "netherite_block"),
    ("raw_iron", 9, "raw_iron_block"), ("raw_gold", 9, "raw_gold_block"), ("raw_copper", 9, "raw_copper_block"),
    ("diamond", 9, "diamond_block"), ("emerald", 9, "emerald_block"), ("lapis_lazuli", 9, "lapis_block"), ("redstone", 9, "redstone_block"),
    ("coal", 9, "coal_block"), ("slime_ball", 9, "slime_block"), ("wheat", 9, "hay_block"), ("bone_meal", 9, "bone_block"),
    ("dried_kelp", 9, "dried_kelp_block"), ("melon_slice", 9, "melon"), ("resin_clump", 9, "resin_block"),
];

/// A readable name: `Diamond Sword`.
pub fn title(id: &str) -> String {
    id.rsplit(':')
        .next()
        .unwrap_or(id)
        .split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Component text for a firework's explosion.
pub fn firework(power: u8, shape: &str, colors: &[i32], fade: &[i32], trail: bool, twinkle: bool) -> String {
    let list = |c: &[i32]| c.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
    format!(
        "{{\"minecraft:fireworks\":{{flight_duration:{power}b,explosions:[{{shape:{},colors:[I;{}],fade_colors:[I;{}],has_trail:{}b,has_twinkle:{}b}}]}}}}",
        quote(shape),
        list(colors),
        list(fade),
        trail as u8,
        twinkle as u8
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(item_id("Diamond_Sword").as_deref(), Some("minecraft:diamond_sword"));
        assert_eq!(item_id("diamondsword").as_deref(), Some("minecraft:diamond_sword"));
        assert_eq!(item_id("gems:ruby").as_deref(), Some("gems:ruby"));
        assert_eq!(item_id("nonsense"), None);
        for (_, id) in ALIASES {
            assert!(info(id).is_some(), "{id}");
        }
        for (a, _, b) in CONDENSE {
            assert!(info(a).is_some() && info(b).is_some(), "{a} {b}");
        }
        assert_eq!(title("minecraft:diamond_sword"), "Diamond Sword");
    }

    #[test]
    fn specs() {
        let (s, n) = parse_words(&["dsword", "2", "sharp:5", "name:&6Big_One", "lore:a|b_c", "unbreakable"], None, false).unwrap();
        assert_eq!((s.id.as_str(), n), ("minecraft:diamond_sword", 2));
        assert_eq!(s.name.as_deref(), Some("§6Big One"));
        assert_eq!(s.lore, ["a", "b c"]);
        assert_eq!((s.enchantments[0].id.as_str(), s.enchantments[0].level), ("minecraft:sharpness", 5));
        assert!(s.components.unwrap().contains("unbreakable"));
        assert!(parse_words(&["dsword", "sharpness:6"], None, false).is_err());
        assert!(parse_words(&["dsword", "sharpness:6"], None, true).is_ok());
        assert_eq!(parse_words(&["stone"], None, false).unwrap().1, 64);
        assert_eq!(parse_words(&["ender_pearl"], None, false).unwrap().1, 16);
        // `power` is the bow's enchantment until an effect asks for it.
        assert_eq!(parse_words(&["bow", "power:5"], None, false).unwrap().0.enchantments.len(), 1);
        let p = parse_words(&["potion", "1", "effect:speed", "power:2", "duration:1m"], None, false).unwrap().0;
        assert!(p.enchantments.is_empty() && p.components.unwrap().contains("amplifier\":1b"));
        assert!(parse_words(&["stone", "0"], None, false).is_err());
    }

    #[test]
    fn saved_items_come_back() {
        let (s, _) = parse_line("bow 1 power:3 name:&bBow unbreakable").unwrap();
        let j = serde_json::to_string(&Saved::from(&s)).unwrap();
        let b = ItemStack::from(&serde_json::from_str::<Saved>(&j).unwrap());
        assert_eq!((b.id, b.name, b.components, b.enchantments.len()), (s.id, s.name, s.components, 1));
    }
}
