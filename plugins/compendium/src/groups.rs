//! What the big categories are divided into. The game's own item list has none of this, so an
//! item's group goes by its id.

/// A group, and what the ids in it look like without their `minecraft:`: `x_` begins so, `_x` ends
/// so, `*x` has it anywhere, and anything else is the whole id. The first group that fits is an
/// item's, so what is more special comes first.
type Group = (&'static str, &'static [&'static str]);

/// Of everything, whichever category it is in, a plugin's too.
const GROUPS: &[Group] = &[
    ("Spawn Eggs", &["_spawn_egg"]),
    ("Stairs", &["_stairs"]),
    ("Slabs", &["_slab"]),
    ("Walls", &["_wall"]),
    ("Fences", &["_fence", "_fence_gate", "_bars", "_railing"]),
    ("Doors", &["_door", "_trapdoor", "ladder", "scaffolding"]),
    ("Signs", &["_sign", "sign", "painting", "item_frame", "glow_item_frame"]),
    ("Banners", &["_banner", "_banner_pattern", "loom"]),
    ("Glass", &["glass", "tinted_glass", "_stained_glass", "glass_pane", "_stained_glass_pane", "_window", "_window_pane", "*framed_glass", "tiled_glass"]),
    ("Chairs & Stools", &["_chair", "_stool"]),
    ("Sofas", &["_sofa"]),
    ("Tables", &["*oak_table", "spruce_table", "birch_table", "jungle_table", "acacia_table", "mangrove_table", "cherry_table", "bamboo_table", "crimson_table", "warped_table"]),
    ("Shelves & Cabinets", &["_display_shelf", "_cabinet"]),
    ("Lamps", &["table_lamp", "floor_lamp", "hanging_lamp", "wall_lamp"]),
    ("Beds", &["_bed", "_cushion"]),
    ("Shulker Boxes", &["_shulker_box", "shulker_box"]),
    ("Music", &["music_disc_", "disc_fragment_5", "jukebox", "note_block", "goat_horn"]),
    ("Sherds", &["_pottery_sherd"]),
    ("Templates", &["_smithing_template"]),
    ("Boats & Rails", &["_boat", "_raft", "_minecart", "minecart", "rail", "_rail"]),
    ("Harnesses", &["_harness", "saddle", "_horse_armor", "_nautilus_armor", "wolf_armor", "lead"]),
    ("Bundles", &["bundle", "_bundle"]),
    ("Buttons", &["_button", "_pressure_plate", "lever", "tripwire_hook"]),
    ("Seats", &["_seat"]),
    ("Faces", &["face_"]),
    ("Skulls", &["skull_"]),
    ("Waystones", &["*waystone"]),
    ("Sharestones", &["*sharestone"]),
    ("Portstones", &["*portstone"]),
    ("Sails", &["_sail"]),
    ("Toolboxes", &["_toolbox"]),
    ("Postboxes", &["_postbox"]),
    ("Tablecloths", &["_table_cloth"]),
    ("Valve Handles", &["_valve_handle"]),
    ("Dyes", &["_dye", "ink_sac", "glow_ink_sac", "cocoa_beans", "lapis_lazuli", "bone_meal"]),
    ("Lights", &["torch", "_torch", "_lantern", "lantern", "candle", "_candle", "sea_pickle", "glowstone", "redstone_lamp", "campfire", "soul_campfire", "end_rod", "beacon", "_copper_bulb", "copper_bulb", "shroomlight", "_froglight", "jack_o_lantern", "conduit"]),
    ("Tools", &["_pickaxe", "_axe", "_shovel", "_hoe", "shears", "flint_and_steel", "fishing_rod", "_on_a_stick", "brush", "spyglass", "clock", "compass", "recovery_compass", "map", "_wrench", "wrench"]),
    ("Weapons", &["_sword", "_spear", "bow", "crossbow", "mace", "trident", "arrow", "_arrow", "shield", "snowball", "ice_ball", "wind_charge", "totem_of_undying"]),
    ("Armor", &["_helmet", "_chestplate", "_leggings", "_boots", "elytra"]),
    ("Potions", &["potion", "_potion", "glass_bottle", "experience_bottle", "ominous_bottle"]),
    ("Food", &["cooked_", "bread", "_stew", "_soup", "_pie", "cookie", "cake", "baked_potato", "dried_kelp", "chicken", "porkchop", "beef", "mutton", "rabbit", "cod", "salmon", "tropical_fish", "pufferfish", "apple", "_apple", "melon_slice", "_melon_slice", "_berries", "potato", "poisonous_potato", "carrot", "golden_carrot", "beetroot", "honey_bottle", "chorus_fruit", "sugar", "egg", "brown_egg", "blue_egg"]),
    ("Wool", &["_wool", "_carpet"]),
    ("Concrete", &["_concrete", "_concrete_powder"]),
    ("Terracotta", &["terracotta", "_terracotta"]),
    ("Ores", &["_ore", "ancient_debris"]),
    ("Leaves", &["_leaves", "_sapling", "mangrove_propagule", "azalea", "flowering_azalea", "leaf_litter"]),
    ("Wood", &["_planks", "_log", "_wood", "_stem", "_hyphae", "bamboo_block", "stripped_bamboo_block", "bamboo_mosaic", "_shelf"]),
    ("Copper", &["*copper"]),
    ("Coral", &["*coral", "sponge", "wet_sponge", "seagrass", "kelp", "lily_pad"]),
    ("Infested", &["infested_", "sculk", "sculk_", "calibrated_sculk_sensor", "reinforced_deepslate", "*spawner", "vault", "creaking_heart"]),
    ("Flowers", &["dandelion", "_dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "_tulip", "_daisy", "cornflower", "lily_of_the_valley", "sunflower", "lilac", "_bush", "peony", "pitcher_plant", "pink_petals", "wildflowers", "wither_rose", "torchflower", "cactus_flower", "_eyeblossom", "spore_blossom"]),
    ("Plants", &["_seeds", "pitcher_pod", "wheat", "melon", "pumpkin", "carved_pumpkin", "fern", "large_fern", "_grass", "bush", "*mushroom", "_fungus", "_roots", "*vine", "*vines", "_shrub", "*sprouts", "cactus", "bamboo", "sugar_cane", "*dripleaf", "moss_", "pale_moss_", "pale_hanging_moss", "glow_lichen", "nether_wart", "chorus_"]),
    ("Bricks", &["bricks", "_bricks", "_tiles"]),
    ("Metals & Gems", &["coal", "charcoal", "diamond", "emerald", "quartz", "raw_", "_ingot", "_nugget", "_scrap", "_shard", "_crystals", "_sheet", "coal_block", "iron_block", "gold_block", "emerald_block", "diamond_block", "lapis_block", "netherite_block"]),
    ("Redstone", &["redstone", "redstone_", "observer", "daylight_detector", "repeater", "comparator", "hopper", "dropper", "dispenser", "crafter", "piston", "sticky_piston", "tnt", "*lightning_rod", "slime_block", "honey_block"]),
    ("Workstations", &["_table", "furnace", "_furnace", "smoker", "anvil", "_anvil", "grindstone", "stonecutter", "cauldron", "composter", "lectern", "brewing_stand", "respawn_anchor", "beehive", "bookshelf", "chiseled_bookshelf", "chest", "_chest", "barrel", "bell", "lodestone"]),
    ("Buckets", &["bucket", "_bucket"]),
    ("Materials", &[
        "stick", "string", "feather", "flint", "gunpowder", "leather", "rabbit_hide", "rabbit_foot", "bone", "brick", "_brick", "clay_ball", "glowstone_dust", "nautilus_shell", "heart_of_the_sea", "_scute", "phantom_membrane",
        "fire_charge", "_rod", "blaze_powder", "heavy_core", "magma_cream", "*spider_eye", "dragon_breath", "shulker_shell", "ghast_tear", "slime_ball", "ender_pearl", "ender_eye", "nether_star", "paper", "book", "_book",
        "honeycomb", "resin_clump", "rotten_flesh", "bowl",
    ]),
    ("Heads", &["_head", "_skull", "armor_stand"]),
    ("Stone", &[
        "stone", "*granite", "*diorite", "*andesite", "*deepslate", "*tuff", "*basalt", "*blackstone", "*calcite", "*cinnabar", "*sulfur", "*sandstone", "*cobblestone", "smooth_stone", "obsidian", "crying_obsidian", "bedrock", "end_stone",
        "netherrack", "*limestone", "*dripstone", "*scorchia", "*scoria", "*asurine", "*crimsite", "*ochrum", "*veridium", "*quartz", "calcite_pillar", "*prismarine", "purpur_",
    ]),
    ("Terrain & Ice", &["_nylium", "soul_", "grass_block", "podzol", "mycelium", "dirt", "_dirt", "dirt_path", "farmland", "mud", "packed_mud", "clay", "gravel", "sand", "red_sand", "*ice", "icicle", "ice_crystal", "snow", "snow_block", "magma_block", "suspicious_"]),
];
const REST: &str = "Other";

fn fits(id: &str, pattern: &str) -> bool {
    match (pattern.strip_prefix('*'), pattern.starts_with('_'), pattern.ends_with('_')) {
        (Some(part), ..) => id.contains(part),
        (_, true, _) => id.ends_with(pattern),
        (_, _, true) => id.starts_with(pattern),
        _ => id == pattern,
    }
}

fn group_of(id: &str) -> usize {
    let name = id.split_once(':').map_or(id, |i| i.1);
    GROUPS.iter().position(|(_, patterns)| patterns.iter().any(|p| fits(name, p))).unwrap_or(GROUPS.len())
}

/// Sorts things into groups by their ids: each group's name and the places of its things. The
/// biggest `most - 1` groups are kept, in the order above, and the last holds the rest. Only one
/// group: these things are not worth dividing.
pub fn divide(ids: &[&str], most: usize) -> Vec<(&'static str, Vec<usize>)> {
    let mut all: Vec<(&str, Vec<usize>)> = GROUPS.iter().map(|g| (g.0, Vec::new())).chain([(REST, Vec::new())]).collect();
    for (n, id) in ids.iter().enumerate() {
        all[group_of(id)].1.push(n);
    }
    let mut sizes: Vec<usize> = all[..GROUPS.len()].iter().map(|g| g.1.len()).collect();
    sizes.sort_by(|a, b| b.cmp(a));
    // (A group of one or two is not worth a page.)
    let least = sizes.get(most.saturating_sub(1)).map_or(3, |n| n + 1).max(3);
    let mut rest = Vec::new();
    let mut out = Vec::new();
    for (name, things) in all {
        if name != REST && things.len() >= least {
            out.push((name, things));
        } else {
            rest.extend(things);
        }
    }
    rest.sort();
    // Groups are of no use when most things are in none.
    if 4 * rest.len() > 3 * ids.len() {
        return vec![(REST, (0..ids.len()).collect())];
    }
    if !rest.is_empty() {
        out.push((REST, rest));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_find_their_group() {
        let name = |id| GROUPS.get(group_of(id)).map_or(REST, |g| g.0);
        for (id, group) in [
            ("minecraft:oak_stairs", "Stairs"),
            ("minecraft:waxed_cut_copper", "Copper"),
            ("minecraft:cow_spawn_egg", "Spawn Eggs"),
            ("minecraft:iron_pickaxe", "Tools"),
            ("minecraft:cooked_cod", "Food"),
            ("minecraft:music_disc_cat", "Music"),
            ("minecraft:dragon_egg", REST),
            ("create:polished_cut_tuff_slab", "Slabs"),
        ] {
            assert_eq!(name(id), group, "{id}");
        }
    }

    #[test]
    fn nothing_is_lost() {
        let ids: Vec<String> = GROUPS.iter().flat_map(|(_, p)| (0..4).map(|n| p[n % p.len()].replace('*', "a_")).collect::<Vec<_>>()).chain(["zz".into()]).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let groups = divide(&ids, 20);
        assert!(groups.len() <= 20);
        let mut all: Vec<usize> = groups.into_iter().flat_map(|g| g.1).collect();
        all.sort();
        assert_eq!(all, (0..ids.len()).collect::<Vec<_>>());
    }
}
