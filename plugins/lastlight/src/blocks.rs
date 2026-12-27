//! The blocks and plants of the new land.

use flint_plugin::prelude::*;

macro_rules! pic {
    ($name:literal) => {
        include_bytes!(concat!("../assets/blocks/", $name, ".png"))
    };
}

/// What the plants of the End hold on to.
const SOIL: [&str; 6] = ["minecraft:end_stone", "lastlight:gloam_turf", "lastlight:moonmoss", "lastlight:dust", "lastlight:hushstone", "minecraft:sculk"];

pub fn blocks() -> Vec<CustomBlock> {
    use BlockMaterial::{Dirt, Metal, Wood, Wool};
    vec![
        CustomBlock::new("gloam_turf", "Gloam Turf", pic!("gloam_turf_side")).top(pic!("gloam_turf_top")).bottom(pic!("rind")).hardness(2.0),
        CustomBlock::new("moonmoss", "Moonmoss", pic!("moonmoss")).material(Dirt).hardness(0.4),
        CustomBlock::new("dust", "Pale Dust", pic!("dust")).material(Dirt),
        CustomBlock::new("hushstone", "Hushstone", pic!("hushstone")).hardness(2.5).needs(ToolLevel::Wood),
        CustomBlock::new("hushstone_bricks", "Hushstone Bricks", pic!("hushstone_bricks")).hardness(2.5).needs(ToolLevel::Wood),
        CustomBlock::new("star_ore", "Star Ore", pic!("star_ore")).hardness(4.0).light(5).needs(ToolLevel::Diamond).drops("lastlight:raw_star", 1, 2),
        CustomBlock::new("starmetal_block", "Block of Starmetal", pic!("starmetal_block")).material(Metal).hardness(8.0).blast_resistance(1200.0).light(7).needs(ToolLevel::Iron),
        CustomBlock::new("gloam_log", "Gloam Log", pic!("gloam_log")).top(pic!("gloam_log_top")).bottom(pic!("gloam_log_top")).material(Wood).turns(BlockTurn::Axis).fireproof(),
        CustomBlock::new("gloam_planks", "Gloam Planks", pic!("gloam_planks")).material(Wood).fireproof(),
        CustomBlock::new("gloam_leaves", "Gloam Leaves", pic!("gloam_leaves")).material(Wool).hardness(0.2).fireproof(),
        CustomBlock::new("lumen_cap", "Lumen Cap", pic!("lumen_cap")).material(Wool).hardness(0.3).light(14).fireproof(),
        plant("dusk_bloom", "Dusk Bloom", pic!("dusk_bloom")),
        plant("gloam_fern", "Gloam Fern", pic!("gloam_fern")).replaceable(),
        plant("moon_sprout", "Moon Sprouts", pic!("moon_sprout")).replaceable(),
        plant("lumen_shroom", "Lumen Shroom", pic!("lumen_shroom")).light(9),
        plant("hush_reed", "Hush Reed", pic!("hush_reed")).replaceable(),
    ]
}

fn plant(id: &str, name: &str, picture: &[u8]) -> CustomBlock {
    CustomBlock::plant(id, name, picture).item_texture(picture).grows_on(SOIL)
}
