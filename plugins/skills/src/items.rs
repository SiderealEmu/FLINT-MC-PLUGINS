//! What vanilla's items and blocks are to the skills: which tool is held, how long gear
//! lasts and what it is made of.

/// `minecraft:oak_log[axis=y]` -> `oak_log`. Plugins' own blocks and items keep their
/// namespace, so they never pass for vanilla's.
pub fn base(id: &str) -> &str {
    let id = id.split('[').next().unwrap_or(id);
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// The value of a property in a block state's text.
pub fn prop<'a>(state: &'a str, key: &str) -> Option<&'a str> {
    let inner = state.split_once('[')?.1.strip_suffix(']')?;
    inner.split(',').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    Sword,
    Spear,
    Mace,
    Trident,
    Bow,
    Crossbow,
    FishingRod,
    /// Nothing in hand.
    Fist,
    Other,
}

pub fn tool(id: Option<&str>) -> Tool {
    let Some(id) = id else { return Tool::Fist };
    // A plugin's own tools count by how they are named (`gems:ruby_pickaxe`).
    let id = base(id);
    if let Some(arm) = id.strip_prefix("armsmaster:") {
        return arms(arm);
    }
    match id {
        "fathoms:tooth_blade" | "fathoms:moon_sceptre" | "fathoms:maw_lash" => return Tool::Sword,
        "fathoms:harpoon_gun" => return Tool::Crossbow,
        "lastlight:dawnbreaker" | "lastlight:prismblade" | "lastlight:unwriter" | "lastlight:herders_crook" => return Tool::Sword,
        "lastlight:starfall_bow" => return Tool::Bow,
        "lastlight:star_pick" | "emberdeep:smelters_pick" | "landmarks:kings_pick" => return Tool::Pickaxe,
        "emberdeep:kingsbrand" | "emberdeep:ash_reaper" | "emberdeep:abbots_crook" => return Tool::Sword,
        "emberdeep:foundry_maul" | "landmarks:stonefist" => return Tool::Axe,
        "emberdeep:ember_bow" => return Tool::Bow,
        "landmarks:hollow_edge" | "landmarks:sunlance" | "landmarks:frostfang" | "landmarks:thornwhip" | "landmarks:stormcaller" | "landmarks:tidecaller" | "landmarks:gladius" => {
            return Tool::Sword;
        }
        _ => {}
    }
    let id = id.rsplit(':').next().unwrap_or(id);
    match id {
        "mace" => Tool::Mace,
        "trident" => Tool::Trident,
        "bow" => Tool::Bow,
        "crossbow" => Tool::Crossbow,
        "fishing_rod" => Tool::FishingRod,
        _ if id.ends_with("_pickaxe") => Tool::Pickaxe,
        _ if id.ends_with("_axe") => Tool::Axe,
        _ if id.ends_with("_shovel") => Tool::Shovel,
        _ if id.ends_with("_hoe") => Tool::Hoe,
        _ if id.ends_with("_sword") => Tool::Sword,
        _ if id.ends_with("_spear") => Tool::Spear,
        _ => Tool::Other,
    }
}

/// What the weapons of the Armsmaster plugin are used like.
fn arms(id: &str) -> Tool {
    match id.trim_start_matches("iron_").trim_start_matches("diamond_").trim_start_matches("netherite_") {
        "doubleaxe" | "red_thunder" | "hearthsplitter" => Tool::Axe,
        "greathammer" | "worldtamer" | "anvil_of_the_deep" | "flail" | "widows_bell" | "sunken_star" => Tool::Mace,
        "glaive" | "stormtongue" | "leaf_fall" | "halberd" | "gatewarden" | "skypiercer" => Tool::Spear,
        "longbow" | "farewell" | "frostwhistle" | "shortbow" | "swarmcaller" | "sparrow" => Tool::Bow,
        "repeater" | "hailmaker" | "thunderbox" => Tool::Crossbow,
        _ => Tool::Sword,
    }
}

/// How good a digging tool is: 0 wood and gold, 1 stone and copper, 2 iron, 3 diamond,
/// 4 netherite. A plugin's own tool counts as the best: the game itself decides its drops.
pub fn tier(id: &str) -> u8 {
    let id = base(id);
    if id.contains(':') {
        return 4;
    }
    match id.split('_').next().unwrap_or("") {
        "netherite" => 4,
        "diamond" => 3,
        "iron" => 2,
        "stone" | "copper" => 1,
        _ => 0,
    }
}

/// Uses a vanilla item takes before it breaks.
pub fn durability(id: &str) -> Option<u32> {
    let id = base(id);
    Some(match id {
        "bow" => 384,
        "crossbow" => 465,
        "fishing_rod" | "flint_and_steel" | "brush" | "wolf_armor" => 64,
        "shears" => 238,
        "shield" => 336,
        "trident" => 250,
        "mace" => 500,
        "elytra" => 432,
        "turtle_helmet" => 275,
        "carrot_on_a_stick" => 25,
        "warped_fungus_on_a_stick" => 100,
        _ => {
            let (material, piece) = id.split_once('_')?;
            if matches!(piece, "sword" | "shovel" | "pickaxe" | "axe" | "hoe" | "spear") {
                match material {
                    "wooden" => 59,
                    "stone" => 131,
                    "copper" => 190,
                    "iron" => 250,
                    "golden" => 32,
                    "diamond" => 1561,
                    "netherite" => 2031,
                    _ => return None,
                }
            } else {
                let per = match piece {
                    "helmet" => 11,
                    "chestplate" => 16,
                    "leggings" => 15,
                    "boots" => 13,
                    _ => return None,
                };
                per * match material {
                    "leather" => 5,
                    "copper" => 11,
                    "chainmail" | "iron" => 15,
                    "golden" => 7,
                    "diamond" => 33,
                    "netherite" => 37,
                    _ => return None,
                }
            }
        }
    })
}

/// What gear is made of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Made {
    /// The items that repair it; the first is what salvaging gives.
    pub of: &'static [&'static str],
    /// How many went into it.
    pub count: u32,
    /// Experience for repairing it all, or taking it all apart.
    pub worth: f64,
    pub armor: bool,
    /// The level (of the 1 to 100 scale) it takes to take it apart.
    pub salvage_at: u16,
}

const PLANKS: &[&str] = &[
    "oak_planks", "spruce_planks", "birch_planks", "jungle_planks", "acacia_planks", "dark_oak_planks", "mangrove_planks", "cherry_planks",
    "pale_oak_planks", "poplar_planks", "bamboo_planks", "crimson_planks", "warped_planks",
];

/// What a piece of gear is made of, if it can be repaired and taken apart.
pub fn made(id: &str) -> Option<Made> {
    let id = base(id);
    let m = |of, count, worth, armor, salvage_at| Some(Made { of, count, worth, armor, salvage_at });
    match id {
        "bow" => return m(&["string"], 3, 400.0, false, 0),
        "crossbow" => return m(&["string"], 2, 400.0, false, 0),
        "fishing_rod" => return m(&["string"], 2, 300.0, false, 0),
        "shears" => return m(&["iron_ingot"], 2, 500.0, false, 0),
        "flint_and_steel" => return m(&["iron_ingot"], 1, 300.0, false, 0),
        "shield" => return m(PLANKS, 6, 300.0, false, 0),
        "elytra" => return m(&["phantom_membrane"], 8, 2500.0, true, 50),
        "turtle_helmet" => return m(&["turtle_scute"], 5, 1500.0, true, 25),
        "trident" => return m(&["prismarine_crystals"], 16, 2000.0, false, 50),
        "mace" => return m(&["breeze_rod"], 4, 2500.0, false, 50),
        _ => {}
    }
    let (material, piece) = id.split_once('_')?;
    let (count, armor) = match piece {
        "sword" => (2, false),
        "shovel" | "spear" => (1, false),
        "pickaxe" | "axe" => (3, false),
        "hoe" => (2, false),
        "helmet" => (5, true),
        "chestplate" => (8, true),
        "leggings" => (7, true),
        "boots" => (4, true),
        _ => return None,
    };
    let (of, each, at): (&'static [&'static str], f64, u16) = match material {
        "wooden" if !armor => (PLANKS, 60.0, 0),
        "stone" if !armor => (&["cobblestone", "cobbled_deepslate", "blackstone"], 100.0, 0),
        "leather" if armor => (&["leather"], 140.0, 0),
        "chainmail" if armor => (&["iron_ingot"], 220.0, 0),
        "copper" => (&["copper_ingot"], 160.0, 0),
        "iron" => (&["iron_ingot"], 220.0, 0),
        "golden" => (&["gold_ingot"], 260.0, 0),
        "diamond" => (&["diamond"], 600.0, 50),
        // Netherite gear is diamond gear with one ingot in it: the ingot repairs it.
        "netherite" => return m(&["netherite_ingot"], 4, 900.0 * count as f64, armor, 100),
        _ => return None,
    };
    durability(id)?;
    m(of, count, each * count as f64, armor, at)
}

/// Blocks a hand opens or uses, on which a right-click never readies a tool.
pub fn usable(block: &str) -> bool {
    let b = base(block);
    const ENDS: &[&str] = &["_door", "_trapdoor", "_fence_gate", "_button", "_bed", "chest", "shulker_box", "_sign", "anvil", "_shelf", "furnace", "_cauldron"];
    ENDS.iter().any(|e| b.ends_with(e))
        || matches!(
            b,
            "lever" | "barrel" | "crafting_table" | "smoker" | "brewing_stand" | "enchanting_table" | "beacon" | "hopper" | "dropper" | "dispenser"
                | "grindstone" | "stonecutter" | "loom" | "cartography_table" | "smithing_table" | "lectern" | "jukebox" | "note_block" | "cake"
                | "crafter" | "repeater" | "comparator" | "daylight_detector" | "bell" | "composter" | "respawn_anchor" | "decorated_pot"
                | "flower_pot" | "command_block" | "campfire" | "soul_campfire" | "sweet_berry_bush" | "cave_vines" | "cave_vines_plant"
        )
}

pub fn is_log(b: &str) -> bool {
    !b.contains(':')
        && (b.ends_with("_log") || b.ends_with("_wood") || b.ends_with("_hyphae") || matches!(b, "crimson_stem" | "warped_stem" | "stripped_crimson_stem" | "stripped_warped_stem" | "mangrove_roots" | "muddy_mangrove_roots"))
}

/// What hangs on a tree: leaves, and what huge mushrooms and nether trees have instead.
pub fn is_leaf(b: &str) -> bool {
    !b.contains(':') && (b.ends_with("_leaves") || matches!(b, "nether_wart_block" | "warped_wart_block" | "shroomlight" | "red_mushroom_block" | "brown_mushroom_block"))
}

/// `diamond_sword` -> `Diamond Sword`.
pub fn title(id: &str) -> String {
    let b = base(id);
    let b = b.rsplit(':').next().unwrap_or(b);
    b.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_read() {
        assert_eq!(base("minecraft:wheat[age=7]"), "wheat");
        assert_eq!(base("gems:ruby_ore"), "gems:ruby_ore");
        assert_eq!(prop("minecraft:oak_leaves[distance=1,persistent=true]", "persistent"), Some("true"));
        assert_eq!(prop("minecraft:stone", "age"), None);
    }

    #[test]
    fn tools_are_told_apart() {
        assert_eq!(tool(Some("minecraft:iron_pickaxe")), Tool::Pickaxe);
        assert_eq!(tool(Some("minecraft:iron_axe")), Tool::Axe);
        assert_eq!(tool(Some("gems:ruby_pickaxe")), Tool::Pickaxe);
        assert_eq!(tool(Some("minecraft:wooden_spear")), Tool::Spear);
        assert_eq!(tool(Some("minecraft:dirt")), Tool::Other);
        assert_eq!((tool(Some("armsmaster:iron_doubleaxe")), tool(Some("armsmaster:netherite_katana")), tool(Some("armsmaster:thunderbox"))), (Tool::Axe, Tool::Sword, Tool::Crossbow));
        assert_eq!((tool(Some("landmarks:stonefist")), tool(Some("landmarks:gladius")), tool(Some("emberdeep:ember_bow")), tool(Some("emberdeep:smelters_pick"))), (Tool::Axe, Tool::Sword, Tool::Bow, Tool::Pickaxe));
        assert_eq!(tool(None), Tool::Fist);
        assert_eq!((tier("minecraft:golden_pickaxe"), tier("minecraft:netherite_pickaxe"), tier("gems:ruby_pickaxe")), (0, 4, 4));
    }

    #[test]
    fn gear_has_vanilla_durability() {
        assert_eq!(durability("minecraft:diamond_pickaxe"), Some(1561));
        assert_eq!(durability("minecraft:leather_boots"), Some(65));
        assert_eq!(durability("minecraft:netherite_chestplate"), Some(592));
        assert_eq!(durability("minecraft:turtle_helmet"), Some(275));
        assert_eq!(durability("minecraft:stick"), None);
        assert_eq!(durability("gems:ruby_pickaxe"), None);
    }

    #[test]
    fn everything_made_has_durability() {
        for m in ["wooden", "stone", "copper", "iron", "golden", "diamond", "netherite", "leather", "chainmail"] {
            for p in ["sword", "shovel", "pickaxe", "axe", "hoe", "spear", "helmet", "chestplate", "leggings", "boots"] {
                let id = format!("{m}_{p}");
                if made(&id).is_some() {
                    assert!(durability(&id).is_some(), "{id}");
                }
            }
        }
        assert_eq!(made("minecraft:iron_chestplate").unwrap().count, 8);
        assert!(made("minecraft:stone_boots").is_none());
        assert!(made("minecraft:stick").is_none());
    }

    #[test]
    fn titles() {
        assert_eq!(title("minecraft:zombified_piglin"), "Zombified Piglin");
    }
}
