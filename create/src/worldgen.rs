//! What Create puts into new land (`AllConfiguredFeatures`, `AllPlacedFeatures`,
//! `AllLayerPatterns`): zinc ore in the overworld's stone, and patches of Create's stones
//! with the vanilla stones they come with.
//!
//! Create's own layered-ore feature lays its stones in flat beds; Flint has no such feature,
//! so a patch here is a cluster of veins of the same stones in the same shares, spread over
//! about twenty blocks, as rare as Create's (one patch in eighteen chunks, of one of the
//! dimension's patterns).

use flint_plugin::prelude::*;

/// A pattern: its stones, each with its weight (`LayerPattern.layer(...).weight`).
type Pattern = &'static [(&'static str, u32)];

const OVERWORLD: &[(&str, Pattern)] = &[
    ("scoria", &[("create:scoria", 2), ("minecraft:tuff", 2), ("minecraft:andesite", 1), ("minecraft:diorite", 1)]),
    ("cinnabar", &[("create:crimsite", 2), ("minecraft:tuff", 1), ("minecraft:deepslate", 1), ("create:limestone", 1)]),
    ("magnetite", &[("create:asurine", 2), ("minecraft:tuff", 1), ("minecraft:deepslate", 1), ("minecraft:calcite", 1)]),
    ("malachite", &[("create:veridium", 4), ("minecraft:tuff", 2), ("minecraft:andesite", 2), ("minecraft:smooth_basalt", 3)]),
    ("limestone", &[("minecraft:calcite", 2), ("minecraft:diorite", 1), ("create:limestone", 2)]),
    ("ochrestone", &[("create:ochrum", 2), ("minecraft:tuff", 1), ("minecraft:deepslate", 1), ("minecraft:dripstone_block", 2)]),
];

const NETHER: &[(&str, Pattern)] = &[
    ("scoria_nether", &[("create:scoria", 2), ("minecraft:blackstone", 1), ("minecraft:basalt", 1), ("minecraft:smooth_basalt", 1)]),
    ("scorchia_nether", &[("create:scorchia", 8), ("minecraft:soul_soil", 2), ("minecraft:soul_sand", 2), ("minecraft:magma_block", 1), ("minecraft:basalt", 2), ("minecraft:smooth_basalt", 2)]),
];

/// A patch of a pattern's stones as the placed feature a data pack would write.
fn patch(pattern: Pattern, replaces: &str, chance: u32, low: i32, high: i32) -> String {
    let mut veins = Vec::new();
    for &(block, weight) in pattern {
        let vein = format!(
            r#"{{"feature":{{"type":"minecraft:ore","targets":[{{"target":{{"predicate_type":"minecraft:tag_match","tag":"{replaces}"}},"state":"{block}"}}],"size":28,"discard_chance_on_air_exposure":0.0}},"placement":[]}}"#
        );
        for _ in 0..weight {
            veins.push(vein.clone());
        }
    }
    let uniform = |a: i32| format!(r#"{{"type":"minecraft:uniform","min_inclusive":{},"max_inclusive":{a}}}"#, -a);
    format!(
        r#"{{"feature":{{"type":"minecraft:simple_random_selector","features":[{}]}},"placement":[{{"type":"minecraft:rarity_filter","chance":{chance}}},{{"type":"minecraft:in_square"}},{{"type":"minecraft:height_range","height":{{"type":"minecraft:uniform","min_inclusive":{{"absolute":{low}}},"max_inclusive":{{"absolute":{high}}}}}}},{{"type":"minecraft:count","count":14}},{{"type":"minecraft:offset","x":{},"y":{},"z":{}}},{{"type":"minecraft:biome"}}]}}"#,
        veins.join(","),
        uniform(10),
        uniform(5),
        uniform(10)
    )
}

pub fn land(mut c: Content) -> Content {
    // Zinc: veins of 12, eight a chunk, from -63 to 70.
    c = c.land(
        LandAddition::ore("zinc_ore")
            .replaces("#minecraft:stone_ore_replaceables", "create:zinc_ore")
            .replaces("#minecraft:deepslate_ore_replaceables", "create:deepslate_zinc_ore")
            .size(12)
            .veins(8.0)
            .heights(-63, 70),
    );
    // One patch in eighteen chunks, of one of the patterns.
    for &(name, pattern) in OVERWORLD {
        let chance = 18 * OVERWORLD.len() as u32;
        c = c.land(LandAddition::underground(&format!("striated_{name}"), &patch(pattern, "minecraft:base_stone_overworld", chance, -30, 70)));
    }
    for &(name, pattern) in NETHER {
        let chance = 18 * NETHER.len() as u32;
        c = c.land(
            LandAddition::underground(&format!("striated_{name}"), &patch(pattern, "minecraft:base_stone_nether", chance, 40, 90)).dimension(Dimension::Nether),
        );
    }
    c
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_patch_is_json_with_its_weights() {
        let p = super::patch(super::OVERWORLD[0].1, "minecraft:base_stone_overworld", 108, -30, 70);
        assert_eq!(p.matches("create:scoria").count(), 2);
        assert_eq!(p.matches("minecraft:diorite").count(), 1);
        assert_eq!(p.matches('{').count(), p.matches('}').count());
    }
}
