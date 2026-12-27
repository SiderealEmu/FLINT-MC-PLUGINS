//! How heavy an item is and what it is made of, by its name: that works for every plugin's
//! items too.

use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    Light,
    Medium,
    Heavy,
}

/// What it sounds like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Metal,
    Stone,
    Wood,
    Soft,
}

const LIGHT: &[&str] = &[
    "feather", "paper", "map", "string", "wool", "carpet", "leaves", "leaf", "petals", "sapling", "seeds", "flower", "tulip", "dandelion", "poppy", "orchid", "allium", "bluet",
    "daisy", "cornflower", "lily", "rose", "lilac", "peony", "torchflower", "eyeblossom", "grass", "fern", "vine", "vines", "roots", "sprouts", "membrane", "cobweb", "banner",
    "sugar", "gunpowder", "powder", "dust", "snowball", "snow", "kelp", "seagrass", "wheat", "dye", "book", "ticket", "scroll", "leather", "hide", "bed", "moss", "litter", "bush",
    "cloth", "silk", "sail", "envelope", "candle", "wart", "propagule", "lichen", "cactus_flower", "pattern",
];
const METAL: &[&str] = &[
    "iron", "golden", "gold", "netherite", "copper", "anvil", "chain", "bucket", "cauldron", "minecart", "rail", "hopper", "bell", "mace", "brass", "zinc", "steel", "andesite_alloy",
    "chainmail", "lantern", "shears", "heavy_core", "lodestone", "piston", "tnt_minecart", "starmetal",
];
const STONE: &[&str] = &[
    "stone", "cobblestone", "deepslate", "obsidian", "ore", "brick", "bricks", "concrete", "granite", "diorite", "andesite", "tuff", "basalt", "blackstone", "sandstone", "calcite",
    "dripstone", "terracotta", "furnace", "smoker", "stonecutter", "grindstone", "quartz", "prismarine", "bedrock", "diamond", "emerald", "amethyst", "debris", "purpur", "sand",
    "gravel", "dirt", "clay", "mud", "netherrack", "magma", "beacon", "dispenser", "dropper", "observer", "spawner", "waystone", "marble", "limestone", "scoria",
];
const WOOD: &[&str] = &[
    "oak", "spruce", "birch", "jungle", "acacia", "cherry", "mangrove", "bamboo", "crimson", "warped", "planks", "log", "wood", "wooden", "stick", "bow", "crossbow", "chest", "barrel",
    "table", "bookshelf", "ladder", "bowl", "boat", "lectern", "loom", "composter", "jukebox", "shield", "sign", "door", "fence", "poplar", "maple",
];
/// Small or eaten: not heavy, whatever they are made of.
const SMALL: &[&str] = &["nugget", "apple", "carrot", "redstone", "glowstone", "helmet", "boots", "button", "torch", "arrow", "bread", "cookie", "pie", "melon", "shard", "gem", "bulb"];

fn has(words: &[&str], list: &[&str]) -> bool {
    words.iter().any(|w| list.contains(w))
}

pub fn stuff(id: &str) -> Stuff {
    let name = id.rsplit(':').next().unwrap_or(id);
    let words: Vec<&str> = name.split('_').collect();
    if has(&words, LIGHT) {
        Stuff::Soft
    } else if has(&words, METAL) {
        Stuff::Metal
    } else if has(&words, WOOD) {
        Stuff::Wood
    } else if has(&words, STONE) {
        Stuff::Stone
    } else {
        Stuff::Soft
    }
}

pub fn weight(id: &str) -> Weight {
    let name = id.rsplit(':').next().unwrap_or(id);
    let words: Vec<&str> = name.split('_').collect();
    if has(&words, SMALL) {
        return Weight::Medium;
    }
    if has(&words, LIGHT) {
        return Weight::Light;
    }
    match stuff(id) {
        Stuff::Metal | Stuff::Stone => Weight::Heavy,
        _ => Weight::Medium,
    }
}

impl Stuff {
    /// The sound of landing, its loudness and its pitch.
    pub fn thud(self) -> (&'static str, f32, f32) {
        match self {
            Stuff::Metal => ("minecraft:block.metal.fall", 0.7, 0.8),
            Stuff::Stone => ("minecraft:block.stone.fall", 0.6, 0.8),
            Stuff::Wood => ("minecraft:block.wood.fall", 0.4, 1.1),
            Stuff::Soft => ("minecraft:block.wool.fall", 0.25, 1.2),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_weigh_what_one_expects() {
        for id in ["minecraft:anvil", "minecraft:iron_ingot", "minecraft:cobblestone", "minecraft:diamond_block", "create:brass_ingot", "minecraft:water_bucket", "minecraft:raw_iron_block"] {
            assert_eq!(weight(id), Weight::Heavy, "{id}");
        }
        for id in ["minecraft:feather", "minecraft:paper", "minecraft:oak_leaves", "minecraft:white_wool", "minecraft:wheat_seeds", "minecraft:filled_map", "minecraft:string"] {
            assert_eq!(weight(id), Weight::Light, "{id}");
        }
        for id in ["minecraft:apple", "minecraft:golden_apple", "minecraft:iron_nugget", "minecraft:oak_planks", "minecraft:beef", "minecraft:stick", "minecraft:redstone"] {
            assert_eq!(weight(id), Weight::Medium, "{id}");
        }
        assert_eq!((stuff("minecraft:oak_planks"), stuff("minecraft:iron_sword"), stuff("minecraft:beef")), (Stuff::Wood, Stuff::Metal, Stuff::Soft));
    }
}
