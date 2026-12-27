//! What can be found: in the ground, on the hook, in the grass and on mobs.

use crate::items::base;

/// One thing to find.
pub struct Find {
    pub item: &'static str,
    pub count: (u8, u8),
    /// The rank of the perk it takes.
    pub rank: u8,
    /// The chance, 0 to 1.
    pub chance: f32,
    pub xp: f64,
}

const fn f(item: &'static str, min: u8, max: u8, rank: u8, percent: f32, xp: f64) -> Find {
    Find { item, count: (min, max), rank, chance: percent / 100.0, xp }
}

const SOIL: &[Find] = &[
    f("flint", 1, 2, 1, 1.0, 40.0),
    f("bone", 1, 2, 1, 0.6, 60.0),
    f("clay_ball", 2, 4, 1, 0.8, 40.0),
    f("glowstone_dust", 1, 3, 2, 0.6, 300.0),
    f("pumpkin_seeds", 1, 1, 2, 0.4, 200.0),
    f("cocoa_beans", 1, 1, 3, 0.8, 300.0),
    f("red_mushroom", 1, 1, 3, 0.4, 300.0),
    f("brown_mushroom", 1, 1, 3, 0.4, 300.0),
    f("emerald", 1, 1, 5, 0.12, 900.0),
    f("music_disc_13", 1, 1, 6, 0.02, 3000.0),
    f("music_disc_cat", 1, 1, 6, 0.02, 3000.0),
    f("diamond", 1, 1, 7, 0.08, 2000.0),
    f("golden_apple", 1, 1, 8, 0.06, 3000.0),
];
const SANDY: &[Find] = &[
    f("glowstone_dust", 1, 3, 2, 0.6, 300.0),
    f("arrow", 1, 4, 1, 0.8, 60.0),
    f("bone", 1, 2, 1, 0.6, 60.0),
    f("gold_nugget", 1, 5, 3, 0.8, 250.0),
    f("quartz", 1, 2, 4, 0.5, 350.0),
    f("archer_pottery_sherd", 1, 1, 5, 0.05, 1500.0),
    f("skull_pottery_sherd", 1, 1, 5, 0.05, 1500.0),
    f("emerald", 1, 1, 5, 0.12, 900.0),
    f("diamond", 1, 1, 7, 0.08, 2000.0),
    f("ancient_debris", 1, 1, 8, 0.01, 6000.0),
];
const GRAVELLY: &[Find] = &[
    f("flint", 1, 3, 1, 2.0, 40.0),
    f("gunpowder", 1, 2, 2, 0.8, 200.0),
    f("iron_nugget", 1, 6, 2, 1.0, 150.0),
    f("raw_copper", 1, 3, 3, 0.7, 250.0),
    f("raw_iron", 1, 2, 4, 0.5, 400.0),
    f("lapis_lazuli", 1, 4, 5, 0.4, 500.0),
    f("diamond", 1, 1, 7, 0.1, 2000.0),
    f("name_tag", 1, 1, 8, 0.05, 2500.0),
];
const WET: &[Find] = &[
    f("clay_ball", 2, 6, 1, 1.5, 40.0),
    f("slime_ball", 1, 2, 2, 0.8, 300.0),
    f("string", 1, 3, 2, 0.8, 200.0),
    f("prismarine_shard", 1, 2, 4, 0.4, 400.0),
    f("clock", 1, 1, 5, 0.1, 900.0),
    f("compass", 1, 1, 5, 0.1, 900.0),
    f("heart_of_the_sea", 1, 1, 8, 0.01, 8000.0),
];
const SOULS: &[Find] = &[
    f("bone", 1, 3, 1, 1.5, 60.0),
    f("quartz", 1, 3, 2, 0.8, 250.0),
    f("glowstone_dust", 1, 3, 3, 0.8, 300.0),
    f("nether_wart", 1, 2, 4, 0.4, 400.0),
    f("ghast_tear", 1, 1, 6, 0.1, 1200.0),
    f("wither_skeleton_skull", 1, 1, 8, 0.02, 6000.0),
];
const SNOWY: &[Find] = &[f("snowball", 2, 4, 1, 1.0, 20.0), f("ice", 1, 2, 2, 0.8, 80.0), f("bone", 1, 2, 1, 0.4, 60.0), f("diamond", 1, 1, 8, 0.03, 2000.0)];

/// What lies in a block of ground.
pub fn ground(block: &str) -> &'static [Find] {
    match base(block) {
        "sand" | "red_sand" | "suspicious_sand" => SANDY,
        "gravel" | "suspicious_gravel" => GRAVELLY,
        "clay" | "mud" => WET,
        "soul_sand" | "soul_soil" => SOULS,
        "snow" | "snow_block" | "powder_snow" => SNOWY,
        _ => SOIL,
    }
}

/// What a fisher may pull up in place of the catch.
pub const WATER: &[Find] = &[
    f("leather_boots", 1, 1, 1, 2.0, 200.0),
    f("leather_helmet", 1, 1, 1, 2.0, 200.0),
    f("fishing_rod", 1, 1, 1, 2.0, 200.0),
    f("copper_sword", 1, 1, 1, 1.5, 250.0),
    f("iron_sword", 1, 1, 2, 1.0, 400.0),
    f("iron_pickaxe", 1, 1, 2, 1.0, 400.0),
    f("iron_axe", 1, 1, 2, 1.0, 400.0),
    f("bow", 1, 1, 2, 1.0, 400.0),
    f("gold_ingot", 1, 3, 2, 1.0, 400.0),
    f("iron_helmet", 1, 1, 3, 0.9, 500.0),
    f("iron_chestplate", 1, 1, 3, 0.7, 700.0),
    f("iron_leggings", 1, 1, 3, 0.7, 700.0),
    f("iron_boots", 1, 1, 3, 0.9, 500.0),
    f("ender_pearl", 1, 1, 3, 0.8, 600.0),
    f("lapis_lazuli", 5, 20, 3, 0.8, 500.0),
    f("crossbow", 1, 1, 4, 0.8, 500.0),
    f("golden_apple", 1, 1, 4, 0.4, 900.0),
    f("diamond", 1, 2, 5, 0.4, 1500.0),
    f("diamond_sword", 1, 1, 6, 0.25, 2000.0),
    f("diamond_pickaxe", 1, 1, 6, 0.25, 2000.0),
    f("diamond_axe", 1, 1, 6, 0.25, 2000.0),
    f("diamond_helmet", 1, 1, 7, 0.2, 2500.0),
    f("diamond_chestplate", 1, 1, 7, 0.15, 3000.0),
    f("diamond_leggings", 1, 1, 7, 0.15, 3000.0),
    f("diamond_boots", 1, 1, 7, 0.2, 2500.0),
    f("trident", 1, 1, 8, 0.05, 5000.0),
    f("netherite_scrap", 1, 1, 8, 0.05, 6000.0),
    f("enchanted_golden_apple", 1, 1, 8, 0.01, 10000.0),
];

/// What hides in grass and flowers cut with a sword.
pub const GRASS: &[Find] = &[
    f("wheat_seeds", 1, 3, 1, 25.0, 0.0),
    f("carrot", 1, 1, 1, 12.0, 0.0),
    f("potato", 1, 1, 1, 12.0, 0.0),
    f("apple", 1, 1, 1, 8.0, 0.0),
    f("melon_seeds", 1, 1, 1, 10.0, 0.0),
    f("pumpkin_seeds", 1, 1, 1, 10.0, 0.0),
    f("cocoa_beans", 1, 1, 1, 8.0, 0.0),
    f("sweet_berries", 1, 3, 1, 10.0, 0.0),
    f("emerald", 1, 1, 1, 1.0, 0.0),
    f("diamond", 1, 1, 1, 0.5, 0.0),
];

/// What a hook shakes off a mob: (item, most, weight).
pub fn shaken(kind: &str) -> &'static [(&'static str, u8, u32)] {
    match base(kind) {
        "blaze" => &[("blaze_rod", 1, 1)],
        "cave_spider" => &[("spider_eye", 1, 1), ("string", 2, 1), ("cobweb", 1, 1)],
        "spider" => &[("spider_eye", 1, 1), ("string", 2, 1)],
        "chicken" => &[("feather", 2, 3), ("egg", 1, 1), ("chicken", 1, 3)],
        "cow" => &[("leather", 2, 1), ("beef", 1, 1)],
        "mooshroom" => &[("red_mushroom", 2, 2), ("leather", 1, 1), ("beef", 1, 1)],
        "creeper" => &[("gunpowder", 2, 99), ("creeper_head", 1, 1)],
        "enderman" => &[("ender_pearl", 1, 1)],
        "ghast" => &[("gunpowder", 2, 1), ("ghast_tear", 1, 1)],
        "horse" | "donkey" | "mule" | "llama" => &[("leather", 2, 1)],
        "iron_golem" => &[("iron_ingot", 1, 1), ("poppy", 1, 5), ("pumpkin", 1, 1)],
        "magma_cube" => &[("magma_cream", 1, 1)],
        "pig" => &[("porkchop", 2, 1)],
        "rabbit" => &[("rabbit_hide", 1, 3), ("rabbit", 1, 3), ("rabbit_foot", 1, 1)],
        "sheep" => &[("white_wool", 2, 3), ("mutton", 1, 1)],
        "shulker" => &[("shulker_shell", 1, 1), ("purpur_block", 2, 3)],
        "skeleton" | "stray" | "bogged" | "parched" => &[("bone", 2, 50), ("arrow", 3, 50), ("skeleton_skull", 1, 1)],
        "slime" => &[("slime_ball", 2, 1)],
        "snow_golem" => &[("snowball", 4, 1), ("carved_pumpkin", 1, 1)],
        "squid" => &[("ink_sac", 2, 1)],
        "glow_squid" => &[("glow_ink_sac", 2, 1)],
        "witch" => &[("glass_bottle", 2, 1), ("glowstone_dust", 2, 1), ("sugar", 2, 1), ("redstone", 2, 1)],
        "wither_skeleton" => &[("bone", 2, 50), ("coal", 2, 50), ("wither_skeleton_skull", 1, 1)],
        "zombie" | "zombie_villager" | "husk" => &[("rotten_flesh", 2, 98), ("zombie_head", 1, 1), ("iron_ingot", 1, 1)],
        "drowned" => &[("rotten_flesh", 2, 9), ("copper_ingot", 1, 2)],
        "zombified_piglin" => &[("rotten_flesh", 1, 1), ("gold_nugget", 3, 1)],
        _ => &[],
    }
}

/// Enchantments that fit an item: (id, highest level).
pub fn enchantments(item: &str) -> &'static [(&'static str, u8)] {
    use crate::items::{Tool, tool};
    let b = base(item);
    match tool(Some(item)) {
        Tool::Sword => &[("sharpness", 5), ("smite", 5), ("looting", 3), ("fire_aspect", 2), ("knockback", 2), ("unbreaking", 3), ("mending", 1)],
        Tool::Pickaxe | Tool::Shovel | Tool::Hoe => &[("efficiency", 5), ("fortune", 3), ("unbreaking", 3), ("mending", 1)],
        Tool::Axe => &[("efficiency", 5), ("sharpness", 5), ("fortune", 3), ("unbreaking", 3), ("mending", 1)],
        Tool::Bow => &[("power", 5), ("punch", 2), ("flame", 1), ("unbreaking", 3), ("infinity", 1)],
        Tool::Crossbow => &[("quick_charge", 3), ("piercing", 4), ("unbreaking", 3), ("mending", 1)],
        Tool::FishingRod => &[("luck_of_the_sea", 3), ("lure", 3), ("unbreaking", 3), ("mending", 1)],
        Tool::Trident => &[("loyalty", 3), ("impaling", 5), ("unbreaking", 3), ("mending", 1)],
        _ if b.ends_with("_helmet") => &[("protection", 4), ("respiration", 3), ("aqua_affinity", 1), ("unbreaking", 3), ("mending", 1)],
        _ if b.ends_with("_chestplate") || b.ends_with("_leggings") => &[("protection", 4), ("thorns", 3), ("unbreaking", 3), ("mending", 1)],
        _ if b.ends_with("_boots") => &[("protection", 4), ("feather_falling", 4), ("depth_strider", 3), ("unbreaking", 3), ("mending", 1)],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Perk;

    #[test]
    fn finds_are_possible() {
        let archaeology = Perk::Archaeology.info().ranks.len() as u8;
        for b in ["dirt", "sand", "gravel", "clay", "soul_sand", "snow"] {
            for x in ground(b) {
                assert!((1..=archaeology).contains(&x.rank) && x.count.0 <= x.count.1 && x.chance > 0.0, "{b} {}", x.item);
            }
        }
        let total: f32 = WATER.iter().map(|x| x.chance).sum();
        assert!(total < 0.5, "most catches stay fish: {total}");
        for x in WATER {
            assert!((1..=8).contains(&x.rank));
        }
        assert!(!enchantments("minecraft:iron_sword").is_empty());
        assert!(enchantments("minecraft:gold_ingot").is_empty());
    }
}
