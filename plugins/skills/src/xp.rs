//! How much experience things give.

use crate::data::Skill;
use crate::items::{base, is_log, prop};

/// What breaking a block gives.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Yield {
    pub skill: Skill,
    pub xp: f64,
    /// The least tier of pickaxe that gets its drops (`items::tier`).
    pub tier: u8,
    /// Double Drops apply.
    pub doubles: bool,
}

/// What breaking a block of this state gives, grown on its own or found in the world. None
/// for blocks no skill cares about, and crops that are not ripe.
pub fn block(state: &str) -> Option<Yield> {
    let b = base(state);
    if b.contains(':') {
        // Ores of other plugins (Create's zinc, Fathoms' abyssal ore, Lastlight's star ore).
        if let Some(ore) = b.split(':').nth(1).and_then(|b| b.strip_suffix("_ore")) {
            let (xp, tier) = match ore.trim_start_matches("deepslate_") {
                "zinc" => (700.0, 1),
                "abyssal" => (1500.0, 2),
                "star" => (3000.0, 3),
                _ => return None,
            };
            let xp = if ore.starts_with("deepslate_") { xp * 1.4 } else { xp };
            return Some(Yield { skill: Skill::Mining, xp, tier, doubles: true });
        }
        // The crops of our plugin Homegrown count as the game's own.
        return ripe(state).then_some(Yield { skill: Skill::Herbalism, xp: 50.0, tier: 0, doubles: true });
    }
    let y = |skill, xp| Some(Yield { skill, xp, tier: 0, doubles: true });
    let mine = |xp, tier| Some(Yield { skill: Skill::Mining, xp, tier, doubles: true });
    if is_log(b) {
        if b.starts_with("stripped_") {
            // A log anyone may have stripped: a little, so stripping first never pays.
            return y(Skill::Woodcutting, 50.0);
        }
        return y(
            Skill::Woodcutting,
            match b {
                "mangrove_roots" | "muddy_mangrove_roots" => 15.0,
                _ if b.ends_with("_wood") || b.ends_with("_hyphae") => 70.0,
                "oak_log" | "crimson_stem" | "warped_stem" => 70.0,
                "birch_log" | "acacia_log" | "poplar_log" => 85.0,
                "spruce_log" => 80.0,
                "mangrove_log" | "cherry_log" | "pale_oak_log" => 95.0,
                "jungle_log" => 100.0,
                "dark_oak_log" => 90.0,
                _ => 80.0,
            },
        );
    }
    if let Some(ore) = b.strip_suffix("_ore") {
        let deep = ore.starts_with("deepslate_");
        let ore = ore.strip_prefix("deepslate_").unwrap_or(ore);
        let (xp, tier) = match ore {
            "coal" => (350.0, 0),
            "copper" => (600.0, 1),
            "iron" => (850.0, 1),
            "lapis" => (850.0, 1),
            "gold" => (1200.0, 2),
            "redstone" => (550.0, 2),
            "diamond" => (2300.0, 2),
            "emerald" => (1100.0, 2),
            "nether_gold" => (1200.0, 0),
            "nether_quartz" => (300.0, 0),
            _ => (400.0, 0),
        };
        return mine(if deep { xp * 1.4 } else { xp }, tier);
    }
    match b {
        "stone" | "netherrack" | "sandstone" | "red_sandstone" | "cobblestone" => mine(if b == "netherrack" { 15.0 } else { 30.0 }, 0),
        "granite" | "diorite" | "andesite" | "calcite" | "tuff" | "dripstone_block" | "basalt" | "smooth_basalt" | "blackstone" | "cinnabar" | "sulfur" | "soulshale" => mine(30.0, 0),
        "deepslate" => mine(45.0, 0),
        "cobbled_deepslate" | "mossy_cobblestone" => mine(30.0, 0),
        "end_stone" | "potent_sulfur" => mine(40.0, 0),
        "gilded_blackstone" => mine(250.0, 0),
        "magma_block" => mine(35.0, 0),
        "obsidian" => mine(150.0, 3),
        "crying_obsidian" => mine(250.0, 3),
        "ancient_debris" => mine(7500.0, 3),
        "amethyst_block" => mine(60.0, 0),
        "amethyst_cluster" => mine(300.0, 0),
        "large_amethyst_bud" => mine(80.0, 0),
        "prismarine" | "dark_prismarine" | "prismarine_bricks" => mine(80.0, 0),
        "terracotta" => mine(40.0, 0),
        _ if b.ends_with("_terracotta") && !b.contains("glazed") => mine(40.0, 0),
        _ if b.ends_with("_coral_block") => mine(if b.starts_with("dead_") { 40.0 } else { 90.0 }, 0),
        _ if b.starts_with("infested_") => mine(20.0, 0).map(|m| Yield { doubles: false, ..m }),

        "dirt" | "grass_block" | "coarse_dirt" | "rooted_dirt" | "sand" | "red_sand" | "gravel" | "clay" | "mud" | "podzol" | "soul_sand" | "soul_soil" => {
            Some(Yield { skill: Skill::Excavation, xp: 40.0, tier: 0, doubles: false })
        }
        "mycelium" => Some(Yield { skill: Skill::Excavation, xp: 45.0, tier: 0, doubles: false }),
        "suspicious_sand" | "suspicious_gravel" => Some(Yield { skill: Skill::Excavation, xp: 80.0, tier: 0, doubles: false }),
        "snow" | "snow_block" | "powder_snow" => Some(Yield { skill: Skill::Excavation, xp: 20.0, tier: 0, doubles: false }),

        // Crops, when ripe.
        "wheat" | "carrots" | "potatoes" if ripe(state) => y(Skill::Herbalism, 50.0),
        "beetroots" | "nether_wart" if ripe(state) => y(Skill::Herbalism, 50.0),
        "cocoa" if ripe(state) => y(Skill::Herbalism, 35.0),
        "torchflower" => y(Skill::Herbalism, 90.0),
        "pitcher_crop" if ripe(state) => y(Skill::Herbalism, 200.0),
        "melon" | "pumpkin" => y(Skill::Herbalism, 20.0),
        "sugar_cane" | "cactus" | "bamboo" => y(Skill::Herbalism, if b == "bamboo" { 10.0 } else { 30.0 }),
        "kelp" | "kelp_plant" | "twisting_vines" | "twisting_vines_plant" | "weeping_vines" | "weeping_vines_plant" => y(Skill::Herbalism, 5.0),
        "chorus_plant" => y(Skill::Herbalism, 2.0),
        "chorus_flower" => y(Skill::Herbalism, 25.0),
        "brown_mushroom" | "red_mushroom" | "crimson_fungus" | "warped_fungus" => y(Skill::Herbalism, 140.0),
        "vine" | "glow_lichen" | "seagrass" | "short_grass" | "fern" | "short_dry_grass" | "nether_sprouts" | "crimson_roots" | "warped_roots" | "hanging_roots" => {
            y(Skill::Herbalism, 10.0)
        }
        "tall_grass" | "large_fern" | "tall_dry_grass" | "tall_seagrass" | "dead_bush" | "bush" => y(Skill::Herbalism, 15.0),
        "lily_pad" | "cactus_flower" | "sea_pickle" => y(Skill::Herbalism, 90.0),
        "dandelion" | "poppy" => y(Skill::Herbalism, 100.0),
        "azure_bluet" | "oxeye_daisy" | "blue_orchid" | "allium" | "cornflower" | "lily_of_the_valley" | "pink_petals" | "wildflowers" | "firefly_bush" => {
            y(Skill::Herbalism, 150.0)
        }
        "red_tulip" | "orange_tulip" | "white_tulip" | "pink_tulip" => y(Skill::Herbalism, 150.0),
        "sunflower" | "lilac" | "rose_bush" | "peony" => y(Skill::Herbalism, 50.0),
        "wither_rose" => y(Skill::Herbalism, 500.0),
        "spore_blossom" => y(Skill::Herbalism, 200.0),
        "open_eyeblossom" | "closed_eyeblossom" => y(Skill::Herbalism, 150.0),
        _ => None,
    }
}

/// The age a crop is ripe at; none for blocks that are not such crops.
pub fn ripe_age(b: &str) -> Option<u8> {
    Some(match b {
        "wheat" | "carrots" | "potatoes" => 7,
        "beetroots" | "nether_wart" => 3,
        "cocoa" => 2,
        "pitcher_crop" => 4,
        _ if b.starts_with("homegrown:") && b.ends_with("_seeds") => 3,
        _ => return None,
    })
}

pub fn ripe(state: &str) -> bool {
    match (ripe_age(base(state)), prop(state, "age").and_then(|a| a.parse::<u8>().ok())) {
        (Some(at), Some(age)) => age >= at,
        _ => false,
    }
}

/// Plants that grow as a column: breaking one takes what is above it (or below it).
pub fn column(b: &str) -> Option<i32> {
    match b {
        "sugar_cane" | "cactus" | "bamboo" | "kelp" | "kelp_plant" | "twisting_vines" | "twisting_vines_plant" => Some(1),
        "weeping_vines" | "weeping_vines_plant" => Some(-1),
        _ => None,
    }
}

/// Whether two blocks are parts of the same column (a kelp's tip is another block).
pub fn same_column(a: &str, b: &str) -> bool {
    a.strip_suffix("_plant").unwrap_or(a) == b.strip_suffix("_plant").unwrap_or(b)
}

/// Whether putting this block down and breaking it again must give nothing. Crops with
/// an age have to ripen first, so they need no mark.
pub fn tracked(state: &str) -> bool {
    let b = base(state);
    ripe_age(b).is_none() && block(state).is_some()
}

/// Experience for each half heart of damage to a mob of this kind.
pub fn mob(kind: &str) -> f64 {
    let k = base(kind);
    10.0 * match k {
        "player" => 1.0,
        // Things that are not alive, and what players make themselves.
        "armor_stand" | "mannequin" | "cushion" | "item_frame" | "glow_item_frame" | "painting" | "end_crystal" | "interaction" => 0.0,
        "snow_golem" | "copper_golem" => 0.0,
        _ if k.ends_with("boat") || k.ends_with("raft") || k.ends_with("minecart") => 0.0,
        "iron_golem" => 2.0,
        "bat" | "cod" | "salmon" | "tropical_fish" | "pufferfish" | "tadpole" | "squid" | "glow_squid" | "villager" | "wandering_trader" | "allay" => 1.0,
        "chicken" | "cow" | "pig" | "sheep" | "rabbit" | "mooshroom" | "horse" | "donkey" | "mule" | "cat" | "ocelot" | "fox" | "parrot" | "panda" | "turtle"
        | "frog" | "axolotl" | "camel" | "sniffer" | "armadillo" | "strider" | "llama" | "trader_llama" | "dolphin" | "goat" | "bee" | "nautilus" | "happy_ghast" => 1.0,
        "silverfish" | "endermite" => 1.5,
        "zombie" | "zombie_villager" | "drowned" | "slime" | "sulfur_cube" | "polar_bear" | "wolf" | "gravecrawl" => 2.0,
        "skeleton" | "stray" | "bogged" | "parched" | "spider" | "husk" | "camel_husk" | "piglin" | "zombified_piglin" | "magma_cube" | "vex" | "mosscrawl" | "glowspin" | "dunestalk" | "rimecrawl" | "rattler" | "bones1" | "bones2" => 2.5,
        "cave_spider" | "blaze" | "ghast" | "guardian" | "pillager" | "phantom" | "wither_skeleton" | "hoglin" | "zoglin" | "witch" | "vindicator" => 3.0,
        "creeper" | "enderman" | "shulker" | "evoker" | "illusioner" | "breeze" | "creaking" | "ravager" | "piglin_brute" | "elder_guardian" | "briarfuse" | "rimefuse" | "emberfuse" | "stormfuse" | "splitfuse" | "dreadweave" | "bonecapt" | "admiral" => 4.0,
        "warden" => 6.0,
        "wither" | "ender_dragon" => 5.0,
        _ => 1.5,
    }
}

/// Experience for taming an animal.
pub fn taming(kind: &str) -> Option<f64> {
    Some(match base(kind) {
        "wolf" => 250.0,
        "cat" => 500.0,
        "parrot" => 1000.0,
        "horse" | "donkey" | "mule" => 1000.0,
        "llama" | "trader_llama" => 1200.0,
        "fox" => 1000.0,
        "nautilus" | "zombie_nautilus" => 1500.0,
        _ => return None,
    })
}

/// Experience for smelting one item, by what comes out.
pub fn smelting(result: &str) -> f64 {
    match base(result) {
        "iron_ingot" | "lapis_lazuli" => 25.0 * 5.0,
        "gold_ingot" => 175.0,
        "copper_ingot" => 75.0,
        "diamond" | "emerald" => 400.0,
        "redstone" | "coal" | "quartz" => 75.0,
        "netherite_scrap" => 1000.0,
        "iron_nugget" | "gold_nugget" => 20.0,
        "glass" | "stone" | "smooth_stone" | "deepslate" | "terracotta" | "nether_brick" | "brick" | "green_dye" => 15.0,
        "charcoal" => 10.0,
        r if r.starts_with("cooked_") || r == "baked_potato" || r == "dried_kelp" => 10.0,
        _ => 10.0,
    }
}

/// Experience for a catch, and none for what is not a catch.
pub fn fish(item: &str) -> f64 {
    match base(item) {
        "cod" => 100.0,
        "salmon" => 500.0,
        "tropical_fish" => 5000.0,
        "pufferfish" => 2000.0,
        _ => 100.0,
    }
}

/// Experience for a fish that was fought, by its strength from 1 to 10: a minute's work at most.
pub fn fought(strength: f64) -> f64 {
    60.0 * strength.clamp(1.0, 10.0).powi(2)
}

/// Experience for one potion, by how far along it is.
pub fn brewing(potion: &str, splash: bool) -> f64 {
    let p = base(potion);
    let stage = if p == "awkward" {
        15.0
    } else if p.starts_with("strong_") || p.starts_with("long_") {
        60.0
    } else if matches!(p, "mundane" | "thick" | "water") {
        5.0
    } else {
        30.0
    };
    (stage + if splash { 20.0 } else { 0.0 }) * 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_count_only_when_ripe() {
        assert_eq!(block("minecraft:wheat[age=6]"), None);
        assert_eq!(block("minecraft:wheat[age=7]").unwrap().skill, Skill::Herbalism);
        assert!(block("minecraft:nether_wart[age=3]").is_some());
        assert!(!tracked("minecraft:wheat[age=7]"), "crops need no mark");
        assert_eq!(block("homegrown:corn_seeds[age=3]").unwrap().skill, Skill::Herbalism);
        assert!(block("homegrown:corn_seeds[age=2]").is_none() && block("homegrown:sprinkler").is_none());
        assert!(tracked("minecraft:sugar_cane[age=0]"));
    }

    #[test]
    fn ores_and_logs() {
        let d = block("minecraft:deepslate_diamond_ore").unwrap();
        assert_eq!((d.skill, d.tier), (Skill::Mining, 2));
        assert!(d.xp > block("minecraft:diamond_ore").unwrap().xp);
        let zinc = block("create:deepslate_zinc_ore").unwrap();
        assert!(zinc.skill == Skill::Mining && zinc.xp > block("create:zinc_ore").unwrap().xp && tracked("create:zinc_ore"));
        assert_eq!(block("minecraft:pale_oak_log[axis=y]").unwrap().skill, Skill::Woodcutting);
        assert_eq!(block("minecraft:crimson_stem[axis=y]").unwrap().skill, Skill::Woodcutting);
        assert_eq!(block("minecraft:mushroom_stem"), None);
        assert_eq!(block("minecraft:oak_planks"), None);
        assert_eq!(block("minecraft:sand").unwrap().skill, Skill::Excavation);
        assert_eq!(block("gems:ruby_ore"), None, "not vanilla's");
        assert_eq!(block("minecraft:white_glazed_terracotta[facing=north]"), None);
    }

    #[test]
    fn stands_and_boats_teach_nothing() {
        for k in ["minecraft:armor_stand", "minecraft:oak_chest_boat", "minecraft:tnt_minecart"] {
            assert_eq!(mob(k), 0.0, "{k}");
        }
        assert!(mob("minecraft:creeper") > mob("minecraft:cow"));
    }

    #[test]
    fn columns() {
        assert_eq!(column("kelp_plant"), Some(1));
        assert!(same_column("kelp", "kelp_plant") && !same_column("kelp", "bamboo"));
    }

    #[test]
    fn a_fight_is_worth_more_the_stronger_the_fish() {
        assert!(fought(5.0) > fish("minecraft:cod") && fought(5.0) < fought(8.0));
        assert_eq!((fought(10.0), fought(999.0)), (6000.0, 6000.0));
    }
}
