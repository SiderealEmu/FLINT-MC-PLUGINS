//! Every biome Wildlands adds: its colours, ground, plants, trees and rocks.

use crate::biome::{Biome, Mobs, biome, step};
use crate::shapes::{Mix, Shape};
use serde_json::json;

const MOSSY: Mix = &[("mossy_cobblestone", 3), ("stone", 2), ("moss_block", 2), ("cobblestone", 1)];
const GREY: Mix = &[("stone", 3), ("andesite", 2), ("cobblestone", 1), ("tuff", 1)];
const GRANITE: Mix = &[("granite", 5), ("stone", 1), ("polished_granite", 1), ("dripstone_block", 1)];
const CHALK: Mix = &[("calcite", 4), ("diorite", 3), ("polished_diorite", 1)];
const BASALT: Mix = &[("basalt", 3), ("smooth_basalt", 3), ("blackstone", 2)];
const BURNT: Mix = &[("blackstone", 3), ("basalt", 2), ("magma_block", 1), ("smooth_basalt", 2)];
const ICE: Mix = &[("packed_ice", 5), ("blue_ice", 2), ("snow_block", 1)];
const BLUE_ICE: Mix = &[("blue_ice", 3), ("packed_ice", 2)];
const SANDSTONE: Mix = &[("sandstone", 4), ("smooth_sandstone", 2), ("cut_sandstone", 1)];
const RED_SANDSTONE: Mix = &[("red_sandstone", 4), ("smooth_red_sandstone", 2), ("terracotta", 1)];
const PAINTED: Mix = &[("orange_terracotta", 2), ("terracotta", 2), ("yellow_terracotta", 1), ("red_terracotta", 2), ("white_terracotta", 1)];
const PALE_CLAY: Mix = &[("white_terracotta", 3), ("light_gray_terracotta", 2), ("calcite", 1)];
const ASH: Mix = &[("gray_terracotta", 2), ("light_gray_terracotta", 2), ("cyan_terracotta", 2), ("tuff", 1)];
const AMETHYST: Mix = &[("amethyst_block", 4), ("calcite", 1)];
const PALM: Mix = &[("jungle_log[axis=y]", 1), ("jungle_leaves[distance=1,persistent=true,waterlogged=false]", 1)];
const SPRING: Mix = &[("calcite", 1), ("sulfur", 1), ("magma_block", 1)];
const LAKE: Mix = &[("grass_block[snowy=false]", 1), ("clay", 1), ("lily_pad", 1)];
const OASIS: Mix = &[("grass_block[snowy=false]", 1), ("sand", 1)];
const MEADOW_ISLE: Mix = &[("grass_block[snowy=false]", 1), ("dirt", 1), ("stone", 4), ("stone", 1), ("andesite", 1), ("mossy_cobblestone", 1)];
const REEF: Mix = &[("tube_coral_block", 1), ("brain_coral_block", 1), ("bubble_coral_block", 1), ("fire_coral_block", 1), ("horn_coral_block", 1)];

const GRASS: &[(&str, i32)] = &[("short_grass", 1)];
const MEADOW: &[(&str, i32)] = &[("short_grass", 6), ("tall_grass", 1)];
const FERNS: &[(&str, i32)] = &[("fern", 4), ("short_grass", 2), ("large_fern", 1)];
const DRY: &[(&str, i32)] = &[("short_dry_grass", 3), ("tall_dry_grass", 1), ("dead_bush", 1)];

/// All of them, in a fixed order.
pub fn all() -> Vec<Biome> {
    let mut v = snowy();
    v.extend(cool());
    v.extend(temperate());
    v.extend(warm());
    v.extend(hot());
    v.extend(highlands());
    v.extend(crags());
    v.extend(wetlands());
    v.extend(coasts());
    v.extend(caves());
    v
}

fn snowy() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("frostbloom_meadow", "snowy_plains", 0.0, 0.6, Snow)
            .green("#8fc4b7", "#7fb8a4")
            .water("#4f8fd6")
            .sight(96.0)
            .field(5.0, 48, &["cornflower", "blue_orchid", "white_tulip", "azure_bluet"])
            .plants(4.0, 32, 7, GRASS)
            .trees(0.1, &[("spruce", 1)]),
        biome("snowy_birchwood", "snowy_taiga", -0.1, 0.5, SnowForest)
            .green("#80b497", "#7da88b")
            .ground(&["snow_block:0.35..9", "grass_block"], "dirt")
            .trees(7.0, &[("birch", 3), ("tall_birch", 3), ("spruce", 1), ("fallen_birch", 1)])
            .plants(3.0, 24, 7, GRASS),
        biome("winterberry_forest", "snowy_taiga", -0.2, 0.6, SnowForest)
            .trees(6.0, &[("spruce", 5), ("tall_spruce", 2), ("small_red_maple", 2), ("fallen_spruce", 1)])
            .plants(1.4, 30, 5, &[("sweet_berry_bush[age=3]", 3), ("sweet_berry_bush[age=2]", 1)])
            .plants(4.0, 24, 7, FERNS),
        biome("frozen_steppe", "snowy_plains", 0.0, 0.2, Snow)
            .green("#a8b08a", "#9aa67c")
            .ground(&["coarse_dirt:-9..-0.45", "snow_block:0.3..9", "gravel:0.12..0.2", "grass_block"], "dirt")
            .plants(3.0, 28, 7, &[("short_dry_grass", 3), ("short_grass", 2)])
            .shape(0.08, "boulder", Shape::Boulder(2), GREY)
            .trees(0.05, &[("pine", 1)]),
        biome("snowy_pinewood", "snowy_taiga", -0.4, 0.5, SnowForest)
            .ground(&["podzol:0.2..9", "snow_block:-9..-0.4", "grass_block"], "dirt")
            .trees(6.5, &[("mega_spruce", 2), ("mega_pine", 1), ("tall_spruce", 5), ("spruce", 2), ("fallen_spruce", 1)])
            .plants(4.0, 24, 7, FERNS)
            .shape(0.15, "boulder", Shape::Boulder(2), MOSSY),
        biome("glacier", "ice_spikes", -0.7, 0.8, SnowPeak)
            .water("#3f8fe0")
            .sight(110.0)
            .ground(&["blue_ice:-0.08..0.08", "packed_ice:-0.35..0.3", "snow_block"], "packed_ice")
            .deep("packed_ice")
            .steep("packed_ice")
            .shape(0.35, "shards", Shape::Shards(12), BLUE_ICE)
            .shape(0.12, "arch", Shape::Arch(16, 10), ICE),
        biome("snowy_cherry_grove", "snowy_taiga", 0.0, 0.7, SnowForest)
            .green("#a9cdb6", "#a9cdb6")
            .water("#6fb7ef")
            .music("cherry_grove")
            .trees(3.5, &[("white_cherry", 3), ("cherry", 2)])
            .plants(3.0, 60, 6, &[("pink_petals", 1)])
            .plants(3.0, 24, 7, GRASS),
        biome("frozen_marsh", "snowy_plains", -0.1, 0.8, Snow)
            .green("#7f9c86", "#7f9c86")
            .water("#4b7f9e")
            .sight(40.0)
            .ground(&["ice@surface_swamp:0.1..9", "mud:0.3..9", "grass_block"], "dirt")
            .wet_trees(1.4, &[("bog_oak", 1), ("spruce", 2)], 2)
            .drawn_trees(0.5, "snag", Shape::Snag(5), &[("spruce_log[axis=y]", 1)])
            .plants(4.0, 32, 7, &[("short_grass", 2), ("fern", 1), ("short_dry_grass", 1)]),
    ]
}

fn cool() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("steppe", "plains", 0.35, 0.25, Plains)
            .green("#b3b061", "#a3a557")
            .plants(9.0, 40, 7, &[("short_grass", 5), ("tall_grass", 2), ("short_dry_grass", 3)])
            .plants(0.3, 20, 5, &[("wildflowers", 1)])
            .shape(0.03, "cairn", Shape::Cairn(4), GREY)
            .trees(0.03, &[("oak_shrub", 1)]),
        biome("heather_moor", "windswept_hills", 0.35, 0.7, Meadow)
            .green("#8f9a5c", "#7d8a4e")
            .fog("#c9cfe0")
            .ground(&["coarse_dirt:0.5..9", "podzol:-0.12..0.05", "grass_block"], "dirt")
            .plants(7.0, 60, 6, &[("allium", 6), ("pink_petals", 1), ("fern", 2)])
            .plants(4.0, 36, 7, &[("short_grass", 3), ("bush", 1)])
            .shape(0.12, "boulder", Shape::Boulder(2), MOSSY)
            .shape(0.02, "circle", Shape::Circle(6), MOSSY)
            .trees(0.1, &[("scots_pine", 1)]),
        biome("golden_grove", "forest", 0.45, 0.6, Forest)
            .green("#a9ad4a", "#c9a93a")
            .trees(6.0, &[("yellow_poplar", 4), ("yellow_birch", 3), ("larch", 3), ("fallen_birch", 1)])
            .plants(4.0, 40, 7, &[("leaf_litter", 1)])
            .plants(4.0, 28, 7, &[("short_grass", 4), ("wildflowers", 1), ("fern", 1)]),
        biome("mossy_boulderwood", "old_growth_spruce_taiga", 0.3, 0.8, Taiga)
            .green("#6fa05a", "#5f9150")
            .ground(&["moss_block:0.1..0.5", "podzol:-0.6..-0.2", "grass_block"], "dirt")
            .trees(6.0, &[("tall_spruce", 5), ("spruce", 3), ("birch", 1), ("fallen_spruce", 2)])
            .shape(1.3, "boulder", Shape::Boulder(3), MOSSY)
            .shape(0.8, "stone", Shape::Boulder(1), MOSSY)
            .plants(5.0, 28, 7, FERNS)
            .plants(1.0, 24, 5, &[("moss_carpet", 3), ("brown_mushroom", 1)]),
        biome("wildflower_prairie", "sunflower_plains", 0.6, 0.5, Plains)
            .green("#9bc25a", "#86b34f")
            .field(8.0, 50, &["poppy", "wildflowers[flower_amount=4]", "oxeye_daisy", "cornflower", "dandelion", "orange_tulip", "red_tulip"])
            .plants(6.0, 36, 7, MEADOW)
            .trees(0.05, &[("big_oak", 1)]),
        biome("mixed_woodland", "forest", 0.5, 0.6, Forest)
            .green("#77a851", "#6c9f48")
            .trees(7.0, &[("oak", 3), ("big_oak", 1), ("birch", 2), ("spruce", 3), ("tall_spruce", 1), ("fallen_oak", 1)])
            .plants(4.0, 28, 7, &[("short_grass", 4), ("fern", 2), ("bush", 1), ("leaf_litter", 1)])
            .plants(0.4, 16, 5, &[("lily_of_the_valley", 1), ("azure_bluet", 1)]),
        biome("redwood_forest", "old_growth_spruce_taiga", 0.45, 0.85, Taiga)
            .green("#6b9a4e", "#5c8a45")
            .ground(&["podzol:-0.25..0.45", "coarse_dirt:0.7..9", "grass_block"], "dirt")
            .trees(4.6, &[("redwood", 5), ("young_redwood", 3), ("fallen_redwood", 1), ("spruce_shrub", 1)])
            .shape(0.06, "hollow_log", Shape::HollowLog(18), &[("mangrove_log", 1)])
            .shape(0.1, "stump", Shape::Stump(3), &[("mangrove_log", 1)])
            .plants(9.0, 32, 7, &[("fern", 5), ("large_fern", 3), ("leaf_litter", 1)])
            .plants(0.4, 16, 5, &[("brown_mushroom", 1), ("red_mushroom", 1)]),
        biome("fernwood", "taiga", 0.3, 0.8, Taiga)
            .green("#79ab5e", "#699c52")
            .trees(5.0, &[("spruce", 3), ("pine", 3), ("tall_spruce", 1), ("spruce_shrub", 1)])
            .plants(12.0, 40, 7, &[("fern", 3), ("large_fern", 3), ("short_grass", 1)])
            .shape(0.1, "boulder", Shape::Boulder(2), MOSSY),
    ]
}

fn temperate() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("lavender_fields", "plains", 0.75, 0.5, Plains)
            .green("#9dbb74", "#8fb068")
            .sky("#9aa8ff")
            .plants(12.0, 60, 7, &[("allium", 8), ("short_grass", 2)])
            .plants(0.8, 24, 6, &[("lilac[half=lower]", 1)])
            .plants(3.0, 32, 7, GRASS)
            .trees(0.12, &[("big_oak", 1), ("cherry", 1)]),
        biome("maple_forest", "forest", 0.6, 0.6, Forest)
            .green("#a9a44c", "#d0702c")
            .fog("#e3d8c8")
            .trees(6.5, &[("red_maple", 5), ("orange_maple", 5), ("yellow_maple", 3), ("small_red_maple", 2), ("fallen_oak", 1)])
            .plants(8.0, 48, 7, &[("leaf_litter", 1)])
            .plants(3.0, 28, 7, &[("short_grass", 3), ("red_shrub", 1), ("bush", 1)])
            .plants(0.2, 10, 5, &[("pumpkin", 1)]),
        biome("gloomwood", "dark_forest", 0.65, 0.9, Swamp)
            .green("#4f6b3c", "#47602f")
            .water("#3c5a55")
            .sight(36.0)
            .fog("#8c98a0")
            .sky("#6f86b8")
            .ground(&["podzol:-0.3..0.2", "moss_block:0.55..9", "grass_block"], "dirt")
            .trees(9.0, &[("gloom_oak", 6), ("dark_oak", 4), ("brown_mushroom", 1), ("red_mushroom", 1), ("fallen_dark", 1)])
            .plants(3.0, 32, 6, &[("fern", 3), ("brown_mushroom", 1), ("red_mushroom", 1), ("leaf_litter", 1)])
            .plants(0.5, 20, 5, &[("firefly_bush", 1)]),
        biome("prairie", "plains", 0.8, 0.35, Plains)
            .green("#c4b757", "#a8a24c")
            .plants(14.0, 48, 7, &[("tall_grass", 4), ("short_grass", 3), ("short_dry_grass", 1)])
            .plants(0.2, 24, 6, &[("sunflower[half=lower]", 1)])
            .trees(0.04, &[("big_oak", 1)]),
        biome("silver_birch_dell", "old_growth_birch_forest", 0.6, 0.6, Forest)
            .green("#93b97b", "#a5bd8c")
            .trees(7.0, &[("silver_birch", 6), ("tall_birch", 2), ("fallen_birch", 1)])
            .plants(3.0, 40, 6, &[("wildflowers", 1)])
            .plants(4.0, 28, 7, &[("short_grass", 4), ("lily_of_the_valley", 1), ("bush", 1)]),
        biome("ancient_oakwood", "dark_forest", 0.7, 0.8, Forest)
            .green("#5f9a3f", "#4f8a35")
            .ground(&["podzol:0.3..0.7", "grass_block"], "dirt")
            .trees(5.0, &[("giant_oak", 4), ("old_oak", 4), ("big_oak", 3), ("oak_shrub", 2), ("fallen_oak", 1)])
            .shape(0.05, "hollow_log", Shape::HollowLog(14), &[("oak_log", 1)])
            .shape(0.08, "stump", Shape::Stump(2), &[("oak_log", 1)])
            .plants(6.0, 32, 7, &[("short_grass", 3), ("fern", 2), ("leaf_litter", 1), ("bush", 1)])
            .plants(0.3, 12, 5, &[("red_mushroom", 1), ("brown_mushroom", 1)]),
        biome("blossom_orchard", "flower_forest", 0.7, 0.7, Meadow)
            .green("#98cf62", "#8cc757")
            .music("cherry_grove")
            .trees(1.8, &[("apple", 4), ("cherry", 2), ("oak", 1)])
            .plants(2.0, 48, 6, &[("pink_petals", 2), ("wildflowers", 1)])
            .plants(4.0, 32, 7, MEADOW)
            .field(1.0, 32, &["pink_tulip", "white_tulip", "lily_of_the_valley", "azure_bluet"]),
        biome("bluebell_wood", "flower_forest", 0.65, 0.7, Forest)
            .green("#6fb35a", "#63a850")
            .trees(5.5, &[("birch", 3), ("oak", 3), ("big_oak", 1), ("fallen_birch", 1)])
            .plants(11.0, 60, 6, &[("cornflower", 6), ("blue_orchid", 1), ("fern", 1)])
            .plants(3.0, 24, 7, GRASS),
    ]
}

fn warm() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("chaparral", "savanna", 1.2, 0.2, Savanna)
            .green("#a7a552", "#8f9444")
            .ground(&["coarse_dirt:0.15..0.6", "gravel:-0.3..-0.22", "grass_block"], "dirt")
            .dry_trees(3.5, &[("oak_shrub", 4), ("acacia_shrub", 3), ("olive", 1)])
            .plants(5.0, 32, 7, &[("short_grass", 3), ("short_dry_grass", 3), ("bush", 2)])
            .shape(0.1, "boulder", Shape::Boulder(2), GRANITE),
        biome("olive_grove", "savanna", 0.95, 0.4, Savanna)
            .green("#a9b765", "#8fa35a")
            .water("#3fa0dc")
            .ground(&["coarse_dirt:0.4..0.8", "calcite@calcite:-0.03..0.03", "grass_block"], "dirt")
            .trees(1.7, &[("olive", 5), ("oak_shrub", 1)])
            .plants(4.0, 32, 7, &[("short_grass", 4), ("short_dry_grass", 1), ("wildflowers", 1)])
            .plants(0.7, 32, 6, &[("allium", 2), ("poppy", 1)])
            .shape(0.12, "boulder", Shape::Boulder(2), CHALK),
        biome("golden_savanna", "savanna", 1.6, 0.1, Savanna)
            .green("#d3b64c", "#b7a440")
            .plants(14.0, 40, 7, &[("tall_dry_grass", 2), ("short_dry_grass", 3), ("short_grass", 3), ("tall_grass", 1)])
            .trees(0.35, &[("umbrella", 3), ("acacia", 1)])
            .shape(0.04, "kopje", Shape::Boulder(4), GRANITE),
        biome("grass_sea", "savanna", 1.1, 0.3, Savanna)
            .green("#9fae58", "#93a350")
            .plants(30.0, 60, 7, &[("short_grass", 3), ("tall_grass", 2)])
            .trees(0.03, &[("acacia", 2), ("big_oak", 1)]),
        biome("baobab_savanna", "savanna", 1.5, 0.15, Savanna)
            .green("#bfb24f", "#8fa040")
            .ground(&["coarse_dirt:0.35..9", "grass_block"], "dirt")
            .trees(0.45, &[("baobab", 1)])
            .trees(0.3, &[("acacia_shrub", 1), ("acacia", 1)])
            .plants(8.0, 36, 7, &[("short_grass", 3), ("tall_grass", 2), ("short_dry_grass", 1)]),
        biome("rainforest", "jungle", 0.95, 0.95, Jungle)
            .green("#4fbf3a", "#3aae2a")
            .fog("#c2dccb")
            .ground(&["moss_block:0.25..0.7", "podzol:-0.5..-0.3", "grass_block"], "dirt")
            .trees(12.0, &[("mega_jungle", 6), ("jungle", 6), ("jungle_shrub", 6), ("fallen_jungle", 1)])
            .plants(12.0, 32, 7, &[("fern", 3), ("large_fern", 2), ("short_grass", 3), ("bush", 1)])
            .game(step::PLANTS, 3.0, "vines")
            .shape(0.1, "pond", Shape::Pond(5), LAKE)
            .plants(0.1, 10, 5, &[("melon", 1)]),
        biome("azalea_thicket", "sparse_jungle", 0.9, 0.8, Jungle)
            .green("#74b84f", "#66ad45")
            .ground(&["moss_block:-0.2..0.4", "rooted_dirt:0.6..0.8", "grass_block"], "dirt")
            .trees(4.5, &[("azalea", 4), ("flowering_azalea", 4), ("flowering_shrub", 4)])
            .plants(4.0, 28, 6, &[("azalea", 2), ("flowering_azalea", 2), ("moss_carpet", 3), ("short_grass", 6)])
            .plants(0.8, 24, 5, &[("pink_petals", 1), ("peony[half=lower]", 2)]),
        biome("flowering_jungle", "jungle", 0.95, 0.9, Jungle)
            .green("#62c94e", "#52bd3f")
            .water("#38b0dc")
            .sight(48.0)
            .trees(9.0, &[("flowering_jungle", 5), ("jungle", 3), ("flowering_shrub", 4)])
            .plants(9.0, 32, 7, &[("short_grass", 4), ("fern", 2), ("large_fern", 1)])
            .field(3.0, 40, &["pink_tulip", "blue_orchid", "allium", "orange_tulip", "peony[half=lower]", "rose_bush[half=lower]"])
            .game(step::PLANTS, 2.0, "vines"),
    ]
}

fn hot() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("red_desert", "desert", 2.0, 0.0, Desert)
            .green("#c9a04c", "#b08a3e")
            .ground(&["red_sand"], "red_sand")
            .deep("red_sandstone")
            .stalks(1.0, 8, "cactus[age=0]", 1, 3)
            .plants(1.5, 16, 6, DRY)
            .shape(0.08, "hoodoo", Shape::Hoodoo(9), RED_SANDSTONE)
            .shape(0.04, "arch", Shape::Arch(16, 11), RED_SANDSTONE),
        biome("dune_sea", "desert", 2.0, 0.0, Desert)
            .ground(&["sand"], "sand")
            .deep("sandstone")
            .plants(0.3, 8, 6, &[("dead_bush", 1), ("short_dry_grass", 1)])
            .shape(0.012, "ribs", Shape::Ribs(7), &[("bone_block", 1)]),
        biome("scrub_desert", "desert", 1.8, 0.1, Desert)
            .green("#b9aa55", "#9a9a48")
            .ground(&["coarse_dirt:0.25..0.7", "gravel:-0.6..-0.5", "sand"], "sand")
            .deep("sandstone")
            .dry_trees(1.0, &[("acacia_shrub", 3), ("acacia", 1)])
            .stalks(1.2, 8, "cactus[age=0]", 1, 2)
            .plants(6.0, 24, 7, DRY),
        biome("palm_oasis", "desert", 1.6, 0.4, Desert)
            .green("#7fc24a", "#5fae3c")
            .water("#38c0d8")
            .sight(110.0)
            .ground(&["grass_block:-0.1..0.35", "sand"], "sand")
            .deep("sandstone")
            .drawn_trees(2.6, "palm", Shape::Palm(8), PALM)
            .shape(0.45, "pool", Shape::Pond(6), OASIS)
            .plants(4.0, 32, 7, &[("short_grass", 4), ("short_dry_grass", 2), ("bush", 1)])
            .stalks(2.0, 20, "sugar_cane[age=0]", 2, 4),
        biome("salt_flats", "desert", 1.8, 0.0, Desert)
            .water("#8fd8e0")
            .sight(120.0)
            .sky("#9cc8ff")
            .ground(&["white_terracotta:-0.08..0.06", "smooth_quartz:0.7..0.8", "calcite"], "calcite")
            .deep("sandstone")
            .plants(0.1, 6, 6, &[("dead_bush", 1)]),
        biome("cactus_garden", "desert", 1.7, 0.2, Desert)
            .green("#a9b04c", "#8f9f42")
            .ground(&["red_sand:-0.5..-0.1", "coarse_dirt:0.4..0.7", "sand"], "sand")
            .deep("sandstone")
            .stalks(7.0, 12, "cactus[age=0]", 1, 4)
            .game(step::PLANTS, 1.0, "cactus")
            .plants(4.0, 24, 7, &[("short_dry_grass", 3), ("tall_dry_grass", 2), ("dead_bush", 1), ("bush", 1)]),
        biome("rocky_desert", "desert", 1.9, 0.0, Desert)
            .ground(&["gravel:-0.5..-0.2", "stone:0.05..0.25", "sandstone:0.45..0.7", "sand"], "sandstone")
            .deep("sandstone")
            .steep("sandstone")
            .shape(0.5, "boulder", Shape::Boulder(3), SANDSTONE)
            .shape(0.07, "arch", Shape::Arch(18, 12), SANDSTONE)
            .stalks(0.6, 8, "cactus[age=0]", 1, 3)
            .plants(2.0, 16, 7, DRY),
    ]
}

fn highlands() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("geyser_basin", "meadow", 0.45, 0.6, Mountain)
            .green("#a2b06a", "#8fa35c")
            .water("#34c6c0")
            .sight(90.0)
            .fog("#dfe6e2")
            .ground(&["calcite:-0.15..0.1", "sulfur:0.1..0.17", "white_terracotta:0.3..0.42", "gravel:-0.7..-0.5", "grass_block"], "dirt")
            .shape(0.5, "terraces", Shape::Terraces(8), SPRING)
            .shape(0.25, "vent", Shape::Boulder(1), &[("sulfur", 2), ("calcite", 2), ("magma_block", 1)])
            .drawn_trees(0.3, "snag", Shape::Snag(6), &[("stripped_pale_oak_log[axis=y]", 1)])
            .plants(2.0, 24, 7, &[("short_grass", 3), ("short_dry_grass", 2)])
            .trees(0.3, &[("pine", 1)]),
        biome("alpine_meadow", "meadow", 0.35, 0.8, Meadow)
            .green("#7fc56a", "#6fb85c")
            .water("#38a0e4")
            .sight(120.0)
            .music("meadow")
            .field(5.0, 44, &["azure_bluet", "cornflower", "oxeye_daisy", "dandelion", "allium", "lily_of_the_valley"])
            .plants(7.0, 36, 7, MEADOW)
            .shape(0.1, "pond", Shape::Pond(6), LAKE)
            .shape(0.1, "boulder", Shape::Boulder(2), GREY)
            .trees(0.08, &[("pine", 1)]),
        biome("highland_pines", "old_growth_pine_taiga", 0.3, 0.7, Taiga)
            .ground(&["coarse_dirt:0.5..0.8", "podzol:-0.1..0.2", "grass_block"], "dirt")
            .steep("stone")
            .trees(5.0, &[("scots_pine", 5), ("pine", 4), ("mega_pine", 2), ("fallen_spruce", 1)])
            .plants(5.0, 28, 7, FERNS)
            .shape(0.25, "boulder", Shape::Boulder(3), GREY),
        biome("amethyst_heights", "cherry_grove", 0.6, 0.6, Meadow)
            .green("#b59ad6", "#c39ae0")
            .water("#8f7fe8")
            .sight(120.0)
            .sky("#a29bff")
            .fog("#ddd0f0")
            .music("cherry_grove")
            .trees(0.8, &[("amethyst_tree", 1)])
            .shape(0.35, "crystals", Shape::Shards(9), AMETHYST)
            .shape(0.5, "crystal", Shape::Shards(4), AMETHYST)
            .plants(6.0, 40, 7, &[("short_grass", 5), ("allium", 3), ("tall_grass", 1)])
            .plants(1.5, 40, 6, &[("pink_petals", 1)]),
        biome("birch_heights", "birch_forest", 0.5, 0.6, Forest)
            .green("#8fbf62", "#86b85a")
            .steep("stone")
            .trees(4.5, &[("tall_birch", 3), ("birch", 2), ("yellow_birch", 1), ("fallen_birch", 1)])
            .plants(5.0, 32, 7, &[("short_grass", 5), ("wildflowers", 1), ("tall_grass", 1)])
            .shape(0.15, "boulder", Shape::Boulder(2), CHALK),
        biome("lilac_heights", "flower_forest", 0.65, 0.7, Meadow)
            .green("#8dbf6d", "#83b563")
            .plants(3.0, 48, 6, &[("lilac[half=lower]", 4), ("peony[half=lower]", 1)])
            .plants(6.0, 36, 7, &[("short_grass", 4), ("allium", 1), ("tall_grass", 1)])
            .trees(0.7, &[("cherry", 2), ("birch", 1)]),
        biome("floating_isles", "meadow", 0.6, 0.7, Meadow)
            .green("#86d06f", "#79c664")
            .water("#4fb4f0")
            .sight(128.0)
            .sky("#8fb8ff")
            .floating(0.16, "isle", Shape::Island(12), MEADOW_ISLE, 42, 74)
            .floating(0.2, "islet", Shape::Island(7), MEADOW_ISLE, 30, 66)
            .trees(1.3, &[("big_oak", 2), ("cherry", 2), ("flowering_shrub", 1)])
            .plants(6.0, 40, 7, &[("short_grass", 6), ("tall_grass", 1), ("wildflowers", 1)])
            .plants(0.5, 32, 6, &[("pink_petals", 1), ("oxeye_daisy", 1)]),
        biome("jungle_highlands", "jungle", 0.95, 0.9, Jungle)
            .green("#55c23f", "#45b530")
            .ground(&["moss_block:0.2..0.6", "stone:-0.15..-0.05", "grass_block"], "dirt")
            .steep("stone")
            .trees(7.0, &[("jungle", 4), ("mega_jungle", 2), ("jungle_shrub", 4)])
            .shape(0.25, "boulder", Shape::Boulder(3), MOSSY)
            .plants(9.0, 32, 7, &[("fern", 3), ("short_grass", 4), ("large_fern", 1)])
            .game(step::PLANTS, 3.0, "vines"),
        biome("basalt_plateau", "savanna_plateau", 1.3, 0.1, Savanna)
            .green("#9a9a5c", "#87894e")
            .ground(&["smooth_basalt:-0.25..0.1", "blackstone:0.1..0.25", "gravel:0.6..0.8", "coarse_dirt:0.25..0.4", "grass_block"], "dirt")
            .deep("basalt")
            .steep("basalt")
            .shape(0.5, "columns", Shape::Columns(9, 5), BASALT)
            .plants(4.0, 28, 7, &[("short_dry_grass", 3), ("short_grass", 2), ("tall_dry_grass", 1)])
            .trees(0.1, &[("acacia_shrub", 1)]),
        biome("white_mesa", "badlands", 1.8, 0.0, Desert)
            .ground(&["white_terracotta:-0.3..0.1", "light_gray_terracotta:0.4..0.55", "calcite:0.1..0.2", "sand"], "white_terracotta")
            .deep("sandstone")
            .steep("white_terracotta")
            .shape(0.4, "hoodoo", Shape::Hoodoo(12), PALE_CLAY)
            .shape(0.05, "arch", Shape::Arch(18, 13), PALE_CLAY)
            .plants(1.5, 16, 7, DRY),
        biome("painted_mesa", "badlands", 1.9, 0.0, Desert)
            .ground(&["orange_terracotta:-0.6..-0.3", "yellow_terracotta:-0.1..0.02", "pink_terracotta:0.1..0.18", "red_terracotta:0.3..0.5", "white_terracotta:0.5..0.56", "red_sand"], "orange_terracotta")
            .deep("bands")
            .steep("bands")
            .shape(0.5, "hoodoo", Shape::Hoodoo(14), PAINTED)
            .shape(0.06, "arch", Shape::Arch(20, 14), PAINTED)
            .stalks(0.5, 8, "cactus[age=0]", 1, 3)
            .plants(1.5, 16, 7, DRY),
        biome("ashen_mesa", "badlands", 1.6, 0.0, Desert)
            .fog("#b8b4b0")
            .ground(&["cyan_terracotta:-0.4..-0.1", "gray_terracotta:0.1..0.35", "tuff:0.35..0.5", "gravel"], "light_gray_terracotta")
            .deep("tuff")
            .steep("light_gray_terracotta")
            .shape(0.4, "hoodoo", Shape::Hoodoo(11), ASH)
            .drawn_trees(0.4, "snag", Shape::Snag(6), &[("stripped_dark_oak_log[axis=y]", 1)])
            .plants(1.2, 14, 7, DRY),
        biome("blooming_mesa", "wooded_badlands", 1.4, 0.3, Savanna)
            .green("#a4b24e", "#8fa544")
            .ground(&["coarse_dirt:-0.7..-0.5", "red_sand:0.45..9", "grass_block"], "coarse_dirt")
            .deep("bands")
            .steep("bands")
            .trees(1.8, &[("oak", 2), ("acacia", 2), ("flowering_shrub", 2), ("cherry", 1)])
            .plants(5.0, 32, 7, &[("short_grass", 4), ("wildflowers", 2), ("short_dry_grass", 1)])
            .field(1.5, 36, &["orange_tulip", "red_tulip", "poppy", "dandelion"]),
    ]
}

fn crags() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("frostspire_crags", "ice_spikes", -0.5, 0.6, SnowPeak)
            .ground(&["packed_ice:0.3..0.5", "stone:-0.25..-0.1", "snow_block"], "stone")
            .steep("stone")
            .shape(0.6, "spire", Shape::Spire(18, 3), ICE)
            .shape(0.25, "rock", Shape::Spire(14, 4), &[("stone", 4), ("snow_block", 2), ("andesite", 1)])
            .mountain(),
        biome("granite_crags", "windswept_gravelly_hills", 0.3, 0.4, Mountain)
            .green("#96a761", "#86985a")
            .ground(&["granite:-0.2..0.15", "coarse_dirt:0.3..0.5", "gravel:0.7..9", "grass_block"], "granite")
            .steep("granite")
            .shape(0.35, "spire", Shape::Spire(16, 4), GRANITE)
            .shape(0.4, "boulder", Shape::Boulder(3), GRANITE)
            .trees(0.5, &[("pine", 2), ("spruce", 1)])
            .plants(4.0, 28, 7, GRASS)
            .mountain(),
        biome("pine_crags", "windswept_forest", 0.25, 0.6, Mountain)
            .ground(&["stone:-0.2..0.05", "podzol:0.3..0.5", "grass_block"], "dirt")
            .steep("andesite")
            .trees(4.0, &[("scots_pine", 4), ("pine", 3), ("spruce", 2)])
            .shape(0.3, "spire", Shape::Spire(14, 4), GREY)
            .plants(4.0, 28, 7, FERNS)
            .mountain(),
        biome("mossy_crags", "windswept_forest", 0.55, 0.9, Mountain)
            .green("#62a84a", "#549a3e")
            .ground(&["moss_block:-0.1..0.4", "mossy_cobblestone:0.6..0.7", "grass_block"], "dirt")
            .steep("mossy_cobblestone")
            .shape(0.4, "spire", Shape::Spire(17, 4), MOSSY)
            .shape(0.07, "arch", Shape::Arch(16, 11), MOSSY)
            .trees(1.6, &[("oak", 2), ("azalea", 1), ("oak_shrub", 2)])
            .plants(7.0, 32, 7, &[("fern", 2), ("short_grass", 4), ("moss_carpet", 2)])
            .mountain(),
        biome("chalk_downs", "windswept_hills", 0.6, 0.5, Mountain)
            .green("#a3c56a", "#93b85d")
            .water("#4fb0e4")
            .sight(100.0)
            .ground(&["calcite:0.35..0.6", "grass_block"], "calcite")
            .deep("calcite")
            .steep("calcite")
            .plants(7.0, 40, 7, &[("short_grass", 6), ("oxeye_daisy", 1), ("poppy", 1)])
            .shape(0.12, "boulder", Shape::Boulder(2), CHALK)
            .trees(0.15, &[("oak_shrub", 1), ("oak", 1)])
            .mountain(),
        biome("boulder_meadow", "windswept_hills", 0.55, 0.6, Meadow)
            .green("#8abf62", "#7db257")
            .steep("stone")
            .shape(1.0, "boulder", Shape::Boulder(3), GREY)
            .shape(1.2, "stone", Shape::Boulder(1), GREY)
            .shape(0.02, "circle", Shape::Circle(7), GREY)
            .plants(7.0, 40, 7, &[("short_grass", 6), ("tall_grass", 1), ("wildflowers", 1)])
            .trees(0.2, &[("big_oak", 1), ("birch", 1)]),
        biome("karst_jungle", "jungle", 0.95, 0.9, Jungle)
            .green("#58bd45", "#48b036")
            .fog("#cfe2d6")
            .ground(&["moss_block:0.0..0.4", "stone:-0.25..-0.15", "grass_block"], "stone")
            .steep("stone")
            .shape(0.55, "karst", Shape::Spire(24, 5), &[("stone", 4), ("moss_block", 3), ("mossy_cobblestone", 2), ("calcite", 1)])
            .trees(6.0, &[("jungle", 4), ("jungle_shrub", 4), ("azalea", 1)])
            .plants(8.0, 32, 7, &[("fern", 3), ("short_grass", 4), ("large_fern", 1)])
            .game(step::PLANTS, 4.0, "vines"),
        biome("sandstone_spires", "desert", 1.9, 0.0, Desert)
            .ground(&["sandstone:-0.1..0.15", "sand"], "sandstone")
            .deep("sandstone")
            .steep("sandstone")
            .shape(0.55, "spire", Shape::Spire(20, 4), SANDSTONE)
            .shape(0.12, "arch", Shape::Arch(20, 14), SANDSTONE)
            .stalks(0.6, 8, "cactus[age=0]", 1, 3)
            .plants(1.5, 14, 7, DRY),
        biome("rocky_highlands", "stony_peaks", 0.35, 0.4, Mountain)
            .green("#94ab66", "#849c5a")
            .ground(&["stone:-0.35..-0.05", "gravel:0.5..0.7", "andesite:0.1..0.25", "grass_block"], "stone")
            .steep("stone")
            .shape(0.4, "boulder", Shape::Boulder(3), GREY)
            .plants(4.0, 28, 7, GRASS)
            .trees(0.2, &[("spruce_shrub", 1), ("pine", 1)])
            .mountain(),
        biome("alpine_pines", "grove", 0.2, 0.7, Taiga)
            .ground(&["podzol:0.0..0.3", "stone:-0.4..-0.3", "grass_block"], "dirt")
            .steep("stone")
            .trees(5.5, &[("tall_spruce", 4), ("spruce", 4), ("pine", 3), ("fallen_spruce", 1)])
            .plants(5.0, 28, 7, FERNS)
            .shape(0.2, "boulder", Shape::Boulder(2), GREY)
            .mountain(),
        biome("wildflower_slopes", "meadow", 0.5, 0.8, Meadow)
            .green("#82c862", "#74bb55")
            .music("meadow")
            .steep("stone")
            .field(9.0, 50, &["wildflowers[flower_amount=4]", "oxeye_daisy", "poppy", "allium", "cornflower", "pink_tulip"])
            .plants(6.0, 36, 7, MEADOW)
            .trees(0.1, &[("birch", 1), ("spruce", 1)])
            .mountain(),
        biome("volcanic_slopes", "stony_peaks", 1.2, 0.0, Mountain)
            .green("#7f8a4a", "#6f7a40")
            .fog("#a09890")
            .ground(&["blackstone:-0.4..-0.1", "smooth_basalt:-0.1..0.2", "gravel:0.3..0.45", "coarse_dirt:0.45..0.6", "tuff"], "tuff")
            .deep("basalt")
            .steep("smooth_basalt")
            .shape(0.2, "columns", Shape::Columns(8, 4), BASALT)
            .shape(0.2, "boulder", Shape::Boulder(2), BURNT)
            .plants(1.0, 16, 7, &[("short_dry_grass", 2), ("dead_bush", 1)])
            .drawn_trees(0.3, "snag", Shape::Snag(5), &[("stripped_dark_oak_log[axis=y]", 1)])
            .mountain(),
        biome("glacial_spires", "frozen_peaks", -0.8, 0.8, SnowPeak)
            .ground(&["blue_ice:0.02..0.1", "packed_ice:-0.3..0.02", "snow_block"], "packed_ice")
            .deep("packed_ice")
            .steep("packed_ice")
            .shape(0.9, "spire", Shape::Spire(22, 3), ICE)
            .shape(0.3, "shards", Shape::Shards(13), BLUE_ICE)
            .mountain(),
        biome("granite_peaks", "stony_peaks", 0.3, 0.3, SnowPeak)
            .ground(&["polished_granite:-0.06..-0.02", "stone:0.5..9", "granite"], "granite")
            .deep("granite")
            .steep("granite")
            .shape(0.3, "spire", Shape::Spire(14, 4), GRANITE)
            .mountain(),
        biome("emerald_peaks", "stony_peaks", 0.6, 0.9, Mountain)
            .green("#4fb558", "#43a84c")
            .water("#3fc4b0")
            .sight(110.0)
            .ground(&["moss_block:-0.35..0.2", "mossy_cobblestone:0.5..0.7", "grass_block"], "stone")
            .steep("mossy_cobblestone")
            .plants(8.0, 32, 7, &[("fern", 2), ("short_grass", 4), ("moss_carpet", 3), ("bush", 1)])
            .trees(0.5, &[("azalea", 1), ("oak_shrub", 1)])
            .shape(0.2, "spire", Shape::Spire(12, 4), MOSSY)
            .mountain(),
        biome("volcanic_peaks", "stony_peaks", 1.4, 0.0, Mountain)
            .fog("#8a7f78")
            .water("#5a5a50")
            .sight(24.0)
            .ground(&["magma_block:0.0..0.05", "basalt:-0.5..-0.2", "smooth_basalt:0.2..0.5", "blackstone"], "blackstone")
            .deep("basalt")
            .steep("basalt")
            .shape(0.45, "vent", Shape::Vent(8), BURNT)
            .shape(0.3, "columns", Shape::Columns(12, 5), BASALT)
            .mountain(),
        biome("painted_peaks", "badlands", 1.6, 0.0, Desert)
            .ground(&["red_sandstone:-0.1..0.05", "bands"], "bands")
            .deep("bands")
            .steep("bands")
            .shape(0.35, "hoodoo", Shape::Hoodoo(12), PAINTED)
            .plants(0.6, 12, 7, DRY),
    ]
}

fn wetlands() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("peat_bog", "swamp", 0.4, 0.9, Swamp)
            .green("#8a7f4a", "#7b7340")
            .water("#4a4030")
            .sight(14.0)
            .fog("#b9bdb4")
            .ground(&["water@surface_swamp:0.05..9", "mud:0.2..0.6", "podzol:-0.5..-0.2", "grass_block"], "mud")
            .wet("mud")
            .drawn_trees(0.7, "snag", Shape::Snag(5), &[("stripped_dark_oak_log[axis=y]", 1)])
            .wet_trees(0.8, &[("bog_oak", 1), ("spruce", 1)], 1)
            .plants(7.0, 32, 7, &[("short_grass", 3), ("short_dry_grass", 2), ("fern", 2), ("bush", 1)])
            .plants(1.0, 20, 6, &[("firefly_bush", 1), ("brown_mushroom", 1)]),
        biome("orchid_swamp", "swamp", 0.85, 0.95, Swamp)
            .green("#6fae58", "#5f9f4b")
            .water("#4a9a8a")
            .sight(40.0)
            .ground(&["water@surface_swamp:0.0..9", "moss_block:0.1..0.4", "grass_block"], "dirt")
            .wet("mud")
            .wet_trees(3.0, &[("willow", 2), ("minecraft:swamp_oak", 3), ("flowering_azalea", 1)], 2)
            .plants(6.0, 48, 6, &[("blue_orchid", 4), ("allium", 1), ("short_grass", 3), ("lily_of_the_valley", 1)])
            .lilies(5.0)
            .sea(12, "seagrass_mid"),
        biome("willow_bayou", "swamp", 0.8, 0.95, Swamp)
            .green("#5f8a3c", "#567d34")
            .water("#4f6b4a")
            .sight(24.0)
            .fog("#b4c2b0")
            .ground(&["water@surface_swamp:-0.25..9", "mud:0.2..0.5", "grass_block"], "mud")
            .wet("mud")
            .wet_trees(5.5, &[("willow", 5), ("bog_oak", 2), ("minecraft:tall_mangrove", 1)], 3)
            .plants(5.0, 32, 7, &[("short_grass", 3), ("fern", 3), ("large_fern", 1)])
            .plants(1.5, 20, 5, &[("firefly_bush", 1)])
            .lilies(4.0)
            .sea(20, "seagrass_mid"),
        biome("reed_fen", "swamp", 0.7, 0.8, Swamp)
            .green("#a3b15c", "#93a350")
            .water("#4a8794")
            .sight(34.0)
            .ground(&["water@surface_swamp:-0.05..9", "mud:0.35..0.7", "grass_block"], "dirt")
            .wet("mud")
            .stalks(18.0, 24, "sugar_cane[age=0]", 2, 4)
            .plants(9.0, 40, 7, &[("tall_grass", 4), ("short_grass", 3), ("short_dry_grass", 1)])
            .plants(0.7, 18, 5, &[("firefly_bush", 1)])
            .lilies(2.0)
            .sea(16, "seagrass_mid"),
        biome("mudflats", "mangrove_swamp", 1.1, 0.4, Swamp)
            .green("#a8a35a", "#96934d")
            .water("#7a7a58")
            .sight(16.0)
            .ground(&["water@surface_swamp:0.1..9", "packed_mud:0.2..0.5", "clay:-0.6..-0.45", "mud"], "mud")
            .wet("mud")
            .plants(3.0, 24, 7, &[("short_dry_grass", 3), ("short_grass", 2)])
            .dry_trees(0.15, &[("olive", 1)])
            .shape(0.15, "stone", Shape::Boulder(1), GREY),
    ]
}

fn coasts() -> Vec<Biome> {
    use Mobs::*;
    vec![
        biome("pebble_beach", "beach", 0.5, 0.5, Beach)
            .ground(&["stone:-0.15..0.0", "sand:0.4..0.7", "andesite:0.0..0.08", "gravel"], "gravel")
            .deep("stone")
            .shape(0.3, "stone", Shape::Boulder(1), GREY),
        biome("palm_beach", "beach", 1.0, 0.6, Beach)
            .green("#7fc84f", "#62b83f")
            .water("#38c8dc")
            .sight(120.0)
            .ground(&["sand"], "sand")
            .deep("sandstone")
            .drawn_trees(1.1, "palm", Shape::Palm(8), PALM)
            .plants(0.6, 16, 6, &[("short_grass", 2), ("bush", 1)]),
        biome("black_beach", "beach", 0.7, 0.6, Beach)
            .water("#3a7f9c")
            .sight(64.0)
            .ground(&["gravel:-0.3..-0.12", "smooth_basalt:0.05..0.3", "basalt:0.3..0.4", "blackstone"], "blackstone")
            .deep("basalt")
            .shape(0.35, "columns", Shape::Columns(5, 3), BASALT),
        biome("basalt_shore", "stony_shore", 0.4, 0.5, Beach)
            .water("#35789c")
            .sight(64.0)
            .ground(&["smooth_basalt:-0.2..0.2", "blackstone:0.4..0.6", "basalt"], "basalt")
            .deep("basalt")
            .steep("basalt")
            .shape(1.6, "columns", Shape::Columns(11, 5), BASALT),
        biome("chalk_cliffs", "stony_shore", 0.6, 0.5, Beach)
            .green("#a3c56a", "#93b85d")
            .water("#4fb4dc")
            .sight(90.0)
            .ground(&["grass_block:-0.1..0.4", "calcite"], "calcite")
            .deep("calcite")
            .steep("calcite")
            .shape(0.25, "stack", Shape::Spire(15, 4), CHALK)
            .shape(0.1, "arch", Shape::Arch(16, 11), CHALK)
            .plants(4.0, 32, 7, GRASS),
        biome("tropical_isle", "sparse_jungle", 1.0, 0.9, Jungle)
            .green("#6fd04a", "#55c238")
            .water("#2fd0e0")
            .sight(120.0)
            .ground(&["sand:0.2..9", "grass_block"], "dirt")
            .drawn_trees(2.5, "palm", Shape::Palm(9), PALM)
            .trees(2.0, &[("jungle", 1), ("jungle_shrub", 3), ("flowering_shrub", 1)])
            .plants(7.0, 32, 7, &[("short_grass", 4), ("fern", 2), ("bush", 1)])
            .field(1.5, 32, &["pink_tulip", "orange_tulip", "allium", "blue_orchid"])
            .shape(0.1, "pool", Shape::Pond(5), OASIS),
        biome("volcanic_isle", "stony_shore", 1.3, 0.2, Beach)
            .fog("#9a928a")
            .water("#3a7a88")
            .sight(48.0)
            .ground(&["gravel:0.3..0.5", "magma_block:0.02..0.05", "blackstone:-0.6..-0.2", "smooth_basalt"], "blackstone")
            .deep("basalt")
            .steep("basalt")
            .shape(0.6, "vent", Shape::Vent(9), BURNT)
            .shape(0.5, "columns", Shape::Columns(8, 4), BASALT)
            // Cones that stand on the sea floor, and out of the water where that is shallow.
            .sunken(0.35, "cone", Shape::Spire(22, 6), BURNT)
            .drawn_trees(0.4, "palm", Shape::Palm(7), PALM),
        biome("kelp_forest", "ocean", 0.5, 0.5, ColdOcean)
            .water("#3a8a8c")
            .sight(48.0)
            .fog("#bcd4d4")
            .sea(60, "kelp")
            .sea(40, "seagrass_tall")
            .sunken(0.3, "rock", Shape::Boulder(3), MOSSY),
        biome("seagrass_meadows", "lukewarm_ocean", 0.6, 0.5, Ocean)
            .water("#3fb8d4")
            .sight(90.0)
            .ground(&["sand"], "sand")
            .wet("sand")
            .sea(110, "seagrass_tall")
            .sea(60, "seagrass_mid")
            .sunken(0.05, "ribs", Shape::Ribs(7), &[("bone_block", 1)]),
        biome("coral_gardens", "warm_ocean", 0.6, 0.5, WarmOcean)
            .water("#2fe0e4")
            .sight(128.0)
            .ground(&["sand"], "sand")
            .wet("sand")
            .sunken(0.5, "reef", Shape::Boulder(3), REEF)
            .sunken(0.1, "arch", Shape::Arch(14, 8), REEF)
            .sea(24, "warm_ocean_vegetation")
            .sea(24, "seagrass_mid")
            .sea(4, "sea_pickle"),
        biome("thermal_vents", "deep_lukewarm_ocean", 0.5, 0.5, Ocean)
            .water("#2a6f86")
            .sight(44.0)
            .ground(&["magma_block:-0.03..0.05", "blackstone:0.3..0.5", "smooth_basalt:-0.5..-0.2", "gravel"], "basalt")
            .wet("gravel")
            .sunken(0.5, "chimney", Shape::Spire(13, 2), BURNT)
            .sunken(0.3, "columns", Shape::Columns(6, 4), BASALT),
    ]
}

pub fn caves() -> Vec<Biome> {
    use Mobs::*;
    let crystals = |size: &str| json!({"type": "minecraft:simple_block", "to_place": crate::json::state(&format!("{size}[facing=up,waterlogged=false]"))});
    vec![
        biome("fungal_caves", "lush_caves", 0.7, 0.7, Mushroom)
            .fog("#8f7f9c")
            .water("#6a5f8c")
            .sight(36.0)
            .music("lush_caves")
            .cave_patch(70, true, "mycelium", &[("red_mushroom", 2), ("brown_mushroom", 3)], 0.12)
            .cave_game(14, true, "huge_red_mushroom")
            .cave_game(14, true, "huge_brown_mushroom")
            .cave_blocks(12, false, &[("shroomlight", 1)])
            .cave_blocks(40, false, &[("hanging_roots", 1)]),
        biome("crystal_caves", "dripstone_caves", 0.6, 0.4, Cave)
            .fog("#b49ae0")
            .water("#8f7fe8")
            .sight(120.0)
            .rock(&[("calcite", 0.1, 0.35), ("amethyst_block", 0.35, 0.5), ("smooth_basalt", -0.4, -0.25)])
            .cave_feature(90, true, "cluster", crystals("amethyst_cluster"))
            .cave_feature(60, true, "bud", crystals("large_amethyst_bud"))
            .cave_blocks(70, false, &[("amethyst_cluster[facing=down,waterlogged=false]", 2), ("medium_amethyst_bud[facing=down,waterlogged=false]", 1)])
            .veins(6, "amethyst_block", 24),
        biome("ember_caves", "dripstone_caves", 1.4, 0.0, Cave)
            .fog("#7a3a28")
            .water("#6a4a3c")
            .sight(24.0)
            .rock(&[("smooth_basalt", -0.5, -0.12), ("blackstone", 0.1, 0.4), ("magma_block", 0.4, 0.46), ("basalt", 0.46, 9.0)])
            .cave_blocks(30, true, &[("magma_block", 1)])
            .cave_feature(8, true, "lava", json!({"type": "minecraft:lake", "fluid": crate::json::state("lava[level=0]"), "barrier": crate::json::state("blackstone"),
                "can_place_feature": {"type": "minecraft:true"},
                "can_replace_with_air_or_fluid": {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_block_tag", "tag": "minecraft:features_cannot_replace"}},
                "can_replace_with_barrier": {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_block_tag", "tag": "minecraft:lava_pool_stone_cannot_replace"}}})),
        biome("granite_caves", "dripstone_caves", 0.8, 0.4, Cave)
            .rock(&[("granite", -0.55, 0.5), ("dripstone_block", 0.5, 9.0)])
            .cave_game(40, true, "dripstone_cluster")
            .cave_game(60, true, "pointed_dripstone"),
        biome("marble_caves", "dripstone_caves", 0.6, 0.4, Cave)
            .fog("#d8d8e0")
            .water("#6fb8e8")
            .rock(&[("diorite", -0.5, -0.05), ("calcite", -0.05, 0.35), ("andesite", 0.6, 9.0)])
            .cave_blocks(14, false, &[("pearlescent_froglight[axis=y]", 1)]),
        biome("sandstone_caves", "dripstone_caves", 1.6, 0.0, Cave)
            .rock(&[("sandstone", -0.5, 0.25), ("smooth_sandstone", 0.25, 0.4), ("red_sandstone", 0.55, 9.0)])
            .cave_blocks(50, true, &[("dead_bush", 1)])
            .cave_feature(26, true, "sand", json!({"type": "minecraft:vegetation_patch", "surface": "floor", "ground_state": crate::json::state("sand"), "depth": 1,
                "replaceable": "#minecraft:lush_ground_replaceable", "vertical_range": 4, "xz_radius": crate::json::between(3, 6), "extra_bottom_block_chance": 0.0, "extra_edge_column_chance": 0.3,
                "vegetation_chance": 0.08, "vegetation_feature": {"feature": {"type": "minecraft:simple_block", "to_place": crate::json::state("dead_bush")}, "placement": []}})),
        biome("glowing_grotto", "lush_caves", 0.6, 0.8, WetCave)
            .fog("#3f8a90")
            .water("#30e0d0")
            .sight(110.0)
            .rock(&[("prismarine", 0.35, 0.5), ("tuff", -0.6, -0.3)])
            .cave_patch(50, true, "moss_block", &[("moss_carpet", 3), ("short_grass", 3), ("open_eyeblossom", 2), ("fern", 1)], 0.35)
            .cave_blocks(26, false, &[("ochre_froglight[axis=y]", 1), ("verdant_froglight[axis=y]", 2), ("sea_lantern", 1)])
            .cave_game(80, false, "cave_vine")
            .cave_game(14, true, "clay_pool_with_dripleaves"),
        biome("overgrown_caves", "lush_caves", 0.9, 0.9, Cave)
            .green("#4fbf3a", "#3aae2a")
            .fog("#5f8a52")
            .rock(&[("mossy_cobblestone", 0.2, 0.4), ("tuff", -0.5, -0.3)])
            .cave_patch(80, true, "grass_block[snowy=false]", &[("short_grass", 5), ("fern", 4), ("large_fern", 2), ("azalea", 1)], 0.5)
            .cave_game(12, true, "jungle_bush")
            .cave_game(50, true, "vines")
            .cave_game(60, false, "cave_vine")
            .cave_blocks(30, false, &[("hanging_roots", 3), ("spore_blossom", 1)]),
        biome("spider_den", "dripstone_caves", 0.8, 0.4, SpiderCave)
            .fog("#4a4a50")
            .rock(&[("tuff", -0.4, 0.1), ("cobbled_deepslate", 0.5, 9.0)])
            .cave_blocks(110, false, &[("cobweb", 1)])
            .cave_blocks(70, true, &[("cobweb", 1)])
            .cave_blocks(3, true, &[("bone_block[axis=x]", 1)]),
        biome("boneyard_caves", "dripstone_caves", 0.9, 0.2, Cave)
            .fog("#7f7a6c")
            .rock(&[("soul_soil", 0.4, 0.55), ("packed_mud", -0.45, -0.15), ("tuff", 0.0, 0.2)])
            .cave_feature(5, true, "ribs", json!({"type": "minecraft:block_pile", "state_provider": {"type": "minecraft:rotated", "state": crate::json::state("bone_block[axis=y]")}}))
            .cave_feature(30, true, "bone", json!({"type": "minecraft:block_column", "direction": "up", "allowed_placement": crate::json::air(), "prioritize_tip": false,
                "layers": [{"height": crate::json::between(1, 4), "provider": crate::json::state("bone_block[axis=y]")}]})),
    ]
}
