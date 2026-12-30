//! What a click on a block or a creature does, and so what somebody has to be allowed for it.

use crate::config::{Config, listed};
use crate::land::Level;
use flint_plugin::prelude::*;

pub fn id(block: &str) -> &str {
    block.split('[').next().unwrap_or(block)
}

/// Creatures that do harm, and things that are nobody's: everybody may fight them, anywhere.
const WILD: &[&str] = &[
    "blaze", "bogged", "breeze", "camel_husk", "cave_spider", "creaking", "creeper", "drowned", "elder_guardian", "ender_dragon", "enderman", "endermite", "evoker", "evoker_fangs", "ghast", "giant",
    "guardian", "hoglin", "husk", "illusioner", "magma_cube", "parched", "phantom", "piglin", "piglin_brute", "pillager", "ravager", "shulker", "shulker_bullet", "silverfish", "skeleton", "slime",
    "spider", "stray", "vex", "vindicator", "warden", "witch", "wither", "wither_skeleton", "zoglin", "zombie", "zombie_nautilus", "zombie_villager", "zombified_piglin",
    // Shots, and what plugins make their own people, seats and signs of.
    "fireball", "small_fireball", "dragon_fireball", "wither_skull", "interaction", "mannequin", "marker", "text_display", "item_display", "block_display", "item", "experience_orb", "player",
];

/// Whether an entity is somebody's as the land is: cattle, villagers, frames, stands, carts.
pub fn belongs(cfg: &Config, kind: &str) -> bool {
    match kind.strip_prefix("minecraft:") {
        Some(k) => !WILD.contains(&k),
        None => listed(&cfg.animals, kind),
    }
}

fn vehicle(k: &str) -> bool {
    k.ends_with("boat") || k.ends_with("raft") || k.ends_with("minecart")
}

/// What a click on such an entity needs.
pub fn to_click(kind: &str) -> Level {
    let k = kind.strip_prefix("minecraft:").unwrap_or(kind);
    match k {
        "villager" => Level::Use,
        "item_frame" | "glow_item_frame" | "painting" | "armor_stand" | "leash_knot" | "end_crystal" => Level::Build,
        "boat" | "minecart" => Level::Use,
        _ if vehicle(k) && !k.contains("chest") && !k.contains("_minecart") => Level::Use,
        _ => Level::Chests,
    }
}

/// What a blow on it needs.
pub fn to_hit(kind: &str) -> Level {
    let k = kind.strip_prefix("minecraft:").unwrap_or(kind);
    if vehicle(k) || to_click(kind) != Level::Chests { Level::Build } else { Level::Chests }
}

/// What a click on a block needs, by hand. (With something in the hand while sneaking it is always `Build`.)
pub fn to_use(block: &str) -> Level {
    let Some(b) = id(block).strip_prefix("minecraft:") else { return Level::Chests };
    // (An iron door does not open for a click: what is in the hand is used on it.)
    let opens = (b.ends_with("door") || b.ends_with("_fence_gate")) && !b.starts_with("iron_");
    let bench = matches!(b, "crafting_table" | "stonecutter" | "loom" | "grindstone" | "cartography_table" | "smithing_table" | "enchanting_table" | "ender_chest" | "lever" | "bell");
    if opens || bench || b.ends_with("_button") || b.ends_with("_bed") {
        return Level::Use;
    }
    let holds = ["chest", "shulker_box", "furnace", "smoker", "barrel", "hopper", "dispenser", "dropper", "brewing_stand", "crafter", "anvil", "beacon", "lectern", "jukebox"];
    if holds.iter().any(|h| b.ends_with(h)) { Level::Chests } else { Level::Build }
}

/// Whether an item does something to the block it is used on, or puts something there that is no block.
pub fn acts(item: &str) -> bool {
    let i = item.strip_prefix("minecraft:").unwrap_or(item);
    const ONES: [&str; 13] =
        ["ink_sac", "glow_ink_sac", "honeycomb", "flint_and_steel", "fire_charge", "minecart", "painting", "item_frame", "glow_item_frame", "armor_stand", "end_crystal", "bone_meal", "lead"];
    const ENDS: [&str; 10] = ["_dye", "_bucket", "_boat", "_raft", "_minecart", "_spawn_egg", "_axe", "_shovel", "_hoe", "ender_eye"];
    ONES.contains(&i) || i == "bucket" || ENDS.iter().any(|e| i.ends_with(e))
}

/// Blocks everybody may click on: those that say themselves who may use them, and signs, which can be shops.
/// (Writing on a sign is another matter: `on_sign_change`.)
pub fn open_to_all(cfg: &Config, block: &str, item: Option<&ItemStack>) -> bool {
    let b = id(block);
    (b.starts_with("minecraft:") && b.ends_with("_sign") || listed(&cfg.open_to_all, b)) && !item.is_some_and(|i| acts(&i.id))
}

/// Fire, or lava that sets fire.
pub fn burns(block: &str) -> bool {
    id(block) == "minecraft:fire" || id(block) == "minecraft:lava"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_need_what_they_do() {
        for (b, l) in [
            ("minecraft:oak_door[half=lower]", Level::Use),
            ("minecraft:copper_trapdoor", Level::Use),
            ("minecraft:iron_door", Level::Build),
            ("minecraft:red_bed[part=foot]", Level::Use),
            ("minecraft:stone_button", Level::Use),
            ("minecraft:waxed_copper_chest", Level::Chests),
            ("minecraft:chipped_anvil", Level::Chests),
            ("minecraft:ender_chest", Level::Use),
            ("minecraft:repeater", Level::Build),
            ("minecraft:cake", Level::Build),
            ("minecraft:stone", Level::Build),
            ("create:mechanical_press", Level::Chests),
        ] {
            assert_eq!(to_use(b), l, "{b}");
        }
    }

    #[test]
    fn creatures_need_what_is_done_to_them() {
        let c = Config::default();
        assert!(["minecraft:cow", "minecraft:villager", "minecraft:item_frame", "minecraft:oak_boat", "wilderkin:deer", "minecraft:wolf"].iter().all(|k| belongs(&c, k)));
        assert!(["minecraft:zombie", "minecraft:player", "minecraft:interaction", "saga:guard", "landmarks:king"].iter().all(|k| !belongs(&c, k)));
        assert_eq!((to_click("minecraft:cow"), to_hit("minecraft:cow")), (Level::Chests, Level::Chests));
        assert_eq!((to_click("minecraft:villager"), to_hit("minecraft:villager")), (Level::Use, Level::Build));
        assert_eq!((to_click("minecraft:oak_boat"), to_hit("minecraft:oak_boat")), (Level::Use, Level::Build));
        assert_eq!((to_click("minecraft:oak_chest_boat"), to_click("minecraft:hopper_minecart")), (Level::Chests, Level::Chests));
        assert_eq!((to_click("minecraft:minecart"), to_hit("minecraft:hopper_minecart")), (Level::Use, Level::Build));
        assert_eq!(to_click("minecraft:armor_stand"), Level::Build);
    }

    #[test]
    fn shops_and_stones_are_for_everybody() {
        let c = Config::default();
        let with = |b: &str, i: &str| open_to_all(&c, b, (!i.is_empty()).then(|| ItemStack::new(i, 1)).as_ref());
        assert!(with("minecraft:oak_wall_sign[facing=east]", "") && with("minecraft:oak_sign", "minecraft:diamond") && with("waystones:waystone[half=lower]", ""));
        assert!(!with("minecraft:oak_sign", "minecraft:red_dye") && !with("waystones:waystone", "minecraft:oak_boat") && !with("minecraft:chest", ""));
    }
}
