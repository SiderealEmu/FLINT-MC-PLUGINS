//! More plants in land as it is made: placed features beside the ones each biome has, and tags of our own that say which
//! biomes get them. Biomes of other plugins are in the tags too, and count where those plugins are.

use crate::config::Land;
use flint_plugin::prelude::*;
use serde_json::{Value, json};

macro_rules! plant {
    ($id:literal, $name:literal) => {
        CustomBlock::plant($id, $name, include_bytes!(concat!("../assets/", $id, ".png"))).replaceable().drops_nothing()
    };
}

/// Land with soft grass on it. None where snow lies: nothing would be white there any more.
const GRASSY: &[&str] = &[
    "plains", "sunflower_plains", "meadow", "forest", "flower_forest", "birch_forest", "old_growth_birch_forest", "dark_forest", "cherry_grove", "dappled_forest", "savanna",
    "savanna_plateau", "windswept_savanna", "windswept_hills", "windswept_forest", "jungle", "sparse_jungle", "bamboo_jungle", "swamp", "mangrove_swamp", "taiga", "old_growth_pine_taiga",
    "old_growth_spruce_taiga", "river", "wooded_badlands", "~steppe", "~heather_moor", "~golden_grove", "~mossy_boulderwood", "~wildflower_prairie", "~mixed_woodland",
    "~redwood_forest", "~fernwood", "~lavender_fields", "~maple_forest", "~gloomwood", "~prairie", "~silver_birch_dell", "~ancient_oakwood", "~blossom_orchard", "~bluebell_wood",
    "~chaparral", "~olive_grove", "~golden_savanna", "~baobab_savanna", "~rainforest", "~azalea_thicket", "~flowering_jungle", "~alpine_meadow", "~highland_pines", "~birch_heights",
    "~lilac_heights", "~floating_isles", "~jungle_highlands", "~chalk_downs", "~boulder_meadow", "~karst_jungle", "~wildflower_slopes", "~peat_bog", "~orchid_swamp", "~willow_bayou",
    "~reed_fen", "~tropical_isle", "~grass_sea",
];
const MOSSY: &[&str] = &["lush_caves", "~overgrown_caves", "~glowing_grotto"];
const OCEANS: &[&str] = &[
    "ocean", "deep_ocean", "lukewarm_ocean", "deep_lukewarm_ocean", "warm_ocean", "cold_ocean", "deep_cold_ocean", "~kelp_forest", "~seagrass_meadows", "~coral_gardens",
    "fathoms:pearl_shoals", "fathoms:sargasso_sea", "fathoms:drowned_wood", "fathoms:titan_kelp_forest",
];
const REEFS: &[&str] = &["warm_ocean", "~coral_gardens", "~seagrass_meadows", "fathoms:pearl_shoals"];
const NETHER_WOODS: &[&str] = &["crimson_forest", "warped_forest"];
const END_ISLES: &[&str] = &["end_highlands", "end_midlands", "lastlight:moonmoss_meadow", "lastlight:gloamwood", "lastlight:starfall_fields"];

fn full(biome: &str) -> String {
    match biome.strip_prefix('~') {
        Some(own) => format!("wildlands:{own}"),
        None if biome.contains(':') => biome.into(),
        None => format!("minecraft:{biome}"),
    }
}

/// A tag of biomes. One that is not in the world (its plugin is not here) is passed over.
fn tag<S: AsRef<str>>(c: Content, name: &str, biomes: &[S]) -> Content {
    let all: Vec<Value> = biomes.iter().map(|b| json!({ "id": full(b.as_ref()), "required": false })).collect();
    c.world_file(&format!("undergrowth/tags/worldgen/biome/{name}.json"), json!({ "values": all }).to_string())
}

fn count(n: u32) -> Value {
    json!({ "type": "minecraft:count", "count": n })
}

/// `n` tries in a chunk, each anywhere in it. (One count goes up to 256.)
fn tries(n: f32) -> Vec<Value> {
    let n = n.round() as u32;
    match n {
        0..=256 => vec![count(n), json!({ "type": "minecraft:in_square" })],
        _ => vec![count(n.div_ceil(256)), count(n / n.div_ceil(256)), json!({ "type": "minecraft:in_square" })],
    }
}

fn height(map: &str) -> Value {
    json!({ "type": "minecraft:heightmap", "heightmap": map })
}

/// Only in the biomes it is for, where it can grow, and where nothing is yet (or only water).
fn end(grows: &str, water: bool) -> Vec<Value> {
    let free = if water { json!({ "type": "minecraft:matching_blocks", "blocks": "minecraft:water" }) } else { json!({ "type": "minecraft:matching_block_tag", "tag": "minecraft:air" }) };
    let all = json!([free, { "type": "minecraft:would_survive", "state": { "id": grows } }]);
    vec![json!({ "type": "minecraft:biome" }), json!({ "type": "minecraft:block_predicate_filter", "predicate": { "type": "minecraft:all_of", "predicates": all } })]
}

fn state(block: &str) -> Value {
    match block {
        "tall_grass" => json!({ "id": "minecraft:tall_grass", "properties": { "half": "lower" } }),
        coral if coral.ends_with("_coral") => json!({ "id": format!("minecraft:{coral}"), "properties": { "waterlogged": "true" } }),
        other => json!({ "id": full(other) }),
    }
}

/// One of these each time, by weight.
fn any(blocks: &[(&str, u32)]) -> Value {
    let all: Vec<Value> = blocks.iter().map(|(b, w)| json!({ "data": state(b), "weight": w })).collect();
    json!({ "type": "minecraft:weighted", "entries": all })
}

/// One kind beside another, in drifts.
fn drifts(blocks: &[&str]) -> Value {
    json!({ "type": "minecraft:noise", "noise": { "base_amplitude": 1.0, "base_octave": 0 }, "scale": 0.035, "seed": 4711, "states": blocks.iter().map(|b| state(b)).collect::<Vec<_>>() })
}

fn feature(what: Value, place: Vec<Vec<Value>>) -> String {
    json!({ "feature": { "type": "minecraft:simple_block", "to_place": what }, "placement": place.concat() }).to_string()
}

/// Patches: so many in a chunk, with so many tries round the middle of each.
fn patches(n: f32, map: &str, tries_each: u32, wide: i32) -> Vec<Value> {
    let (whole, more) = (n.floor() as u32, (n.fract() * 100.0).round() as u32);
    let n = json!({ "type": "minecraft:weighted_list", "distribution": [{ "data": whole, "weight": 100 - more }, { "data": whole + 1, "weight": more }] });
    let round = |r: i32| json!({ "type": "minecraft:trapezoid", "min": -r, "max": r, "plateau": 0 });
    let n = if more == 0 { json!(whole) } else { n };
    vec![json!({ "type": "minecraft:count", "count": n }), json!({ "type": "minecraft:in_square" }), count(tries_each), json!({ "type": "minecraft:offset", "x": round(wide), "y": 0, "z": round(wide) }), height(map)]
}

/// On the floors of caves.
fn floors(n: f32) -> Vec<Value> {
    let mut all = tries(n);
    all.extend([
        json!({ "type": "minecraft:height_range", "height": { "type": "minecraft:uniform", "min_inclusive": { "above_bottom": 0 }, "max_inclusive": { "absolute": 100 } } }),
        json!({ "type": "minecraft:environment_scan", "direction_of_search": "down", "max_steps": 12, "target_condition": { "type": "minecraft:solid" }, "allowed_search_condition": { "type": "minecraft:matching_block_tag", "tag": "minecraft:air" } }),
        json!({ "type": "minecraft:offset", "x": 0, "y": 1, "z": 0 }),
    ]);
    all
}

pub fn add(mut c: Content, land: &Land) -> Content {
    c = c
        .block(plant!("sungrass", "Sungrass"))
        .block(plant!("duskgrass", "Duskgrass"))
        .block(plant!("silvergrass", "Silvergrass"))
        .block(plant!("endgrass", "Endgrass").grows_on(["minecraft:end_stone", "lastlight:moonmoss", "lastlight:gloam_turf"]));
    let here = |what: &str| format!("#undergrowth:{what}");
    let mut put = |name: &str, much: f32, dimension: Dimension, biomes: &str, json: &dyn Fn() -> String| {
        if much > 0.0 {
            let old = std::mem::replace(&mut c, Content::new());
            c = old.land(LandAddition::surface(name, &json()).dimension(dimension).biomes(&[&here(biomes)]));
        }
    };
    use Dimension::{Nether, Overworld, TheEnd};
    const TOP: &str = "WORLD_SURFACE_WG";
    put("grass", land.grass, Overworld, "grassy", &|| {
        feature(any(&[("short_grass", 14), ("tall_grass", 1), ("fern", 1)]), vec![tries(110.0 * land.grass), vec![height("MOTION_BLOCKING_NO_LEAVES")], end("minecraft:short_grass", false)])
    });
    put("flowers", land.flowers, Overworld, "grassy", &|| {
        let all = ["poppy", "dandelion", "cornflower", "oxeye_daisy", "azure_bluet", "allium", "red_tulip", "pink_tulip", "white_tulip"];
        feature(drifts(&all), vec![patches(0.5 * land.flowers, "MOTION_BLOCKING_NO_LEAVES", 14, 5), end("minecraft:poppy", false)])
    });
    put("very_thick", land.very_thick, Overworld, "very_thick", &|| {
        // (So often that hardly a block stays bare.)
        let kinds = ["short_grass", "tall_grass", "undergrowth:sungrass", "short_grass", "tall_grass", "undergrowth:duskgrass", "short_grass", "undergrowth:silvergrass", "tall_grass"];
        feature(drifts(&kinds), vec![tries(260.0 * land.very_thick), vec![height("MOTION_BLOCKING_NO_LEAVES")], end("minecraft:short_grass", false)])
    });
    put("very_thick_grass", land.very_thick, Overworld, "very_thick", &|| {
        feature(any(&[("short_grass", 3), ("tall_grass", 2)]), vec![tries(420.0 * land.very_thick), vec![height("MOTION_BLOCKING_NO_LEAVES")], end("minecraft:short_grass", false)])
    });
    put("cave_floor", land.caves, Overworld, "mossy", &|| {
        feature(any(&[("moss_carpet", 6), ("short_grass", 5), ("fern", 2)]), vec![floors(220.0 * land.caves), end("minecraft:short_grass", false)])
    });
    put("cave_mushrooms", land.caves, Overworld, "caves", &|| {
        let free = end("minecraft:brown_mushroom", false);
        feature(any(&[("brown_mushroom", 3), ("red_mushroom", 2)]), vec![floors(5.0 * land.caves), free])
    });
    put("seagrass", land.ocean, Overworld, "oceans", &|| feature(any(&[("seagrass", 1)]), vec![tries(50.0 * land.ocean), vec![height("OCEAN_FLOOR")], end("minecraft:seagrass", true)]));
    put("coral", land.ocean, Overworld, "reefs", &|| {
        let all = ["tube_coral", "brain_coral", "bubble_coral", "fire_coral", "horn_coral"];
        feature(drifts(&all), vec![patches(2.0 * land.ocean, "OCEAN_FLOOR", 22, 6), end("minecraft:tube_coral", true)])
    });
    let layers = |n: f32| vec![json!({ "type": "minecraft:count_on_every_layer", "count": (n.round() as u32).clamp(1, 256) })];
    put("crimson", land.nether, Nether, "crimson", &|| feature(any(&[("crimson_roots", 12), ("crimson_fungus", 1)]), vec![layers(60.0 * land.nether), end("minecraft:crimson_roots", false)]));
    put("warped", land.nether, Nether, "warped", &|| feature(any(&[("warped_roots", 6), ("nether_sprouts", 7), ("warped_fungus", 1)]), vec![layers(60.0 * land.nether), end("minecraft:warped_roots", false)]));
    put("end", land.end, TheEnd, "end_isles", &|| feature(state("undergrowth:endgrass"), vec![patches(1.6 * land.end, TOP, 46, 7), end("undergrowth:endgrass", false)]));
    for (name, biomes) in [("grassy", GRASSY), ("mossy", MOSSY), ("caves", &["dripstone_caves", "~fungal_caves", "~granite_caves", "~marble_caves"]), ("oceans", OCEANS), ("reefs", REEFS), ("crimson", &NETHER_WOODS[..1]), ("warped", &NETHER_WOODS[1..]), ("end_isles", END_ISLES)] {
        c = tag(c, name, biomes);
    }
    tag(c, "very_thick", &land.very_thick_biomes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_asked_for_more_often_than_the_game_takes() {
        for n in [1.0, 256.0, 420.0, 1680.0] {
            let counts: Vec<u64> = tries(n).iter().filter_map(|t| t["count"].as_u64()).collect();
            assert!(counts.iter().all(|c| (1..=256).contains(c)), "{n} {counts:?}");
            assert!((counts.iter().product::<u64>() as f32 - n).abs() < 8.0);
        }
    }

    #[test]
    fn what_is_set_to_nothing_is_not_there() {
        let none = Land { grass: 0.0, flowers: 0.0, caves: 0.0, ocean: 0.0, nether: 0.0, end: 0.0, very_thick: 0.0, very_thick_biomes: Vec::new() };
        assert_eq!(add(Content::new(), &none).land.len(), 0);
        assert_eq!(add(Content::new(), &Land::default()).land.len(), 11);
    }
}
