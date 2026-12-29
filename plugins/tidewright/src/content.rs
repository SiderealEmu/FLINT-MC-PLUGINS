//! What Tidewright adds to the game: its blocks and their recipes. Pictures and models are
//! made by `tools/gen_tidewright_textures.py`.

use flint_plugin::prelude::*;

macro_rules! tex {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png")) as &'static [u8]
    };
}

/// A model with those of the pictures it names.
fn model(name: &str, shape: &str) -> CustomModel {
    let pictures = [
        ("plate", tex!("plate")),
        ("front", tex!("screw_front")),
        ("hole", tex!("shaft_hole")),
        ("blade", tex!("blade")),
        ("brass", tex!("brass")),
        ("oak", tex!("oak")),
    ];
    pictures
        .into_iter()
        .filter(|(key, _)| shape.contains(&format!("#{key}\"")))
        .fold(CustomModel::new(name, shape), |m, (key, picture)| m.texture(key, picture))
}

pub fn content() -> Content {
    use BlockMaterial::{Metal, Wood, Wool};
    panels::content(Content::new(), "tidewright", &[], &panels::looks::HELM)
        .block(CustomBlock::new("helm", "Ship's Wheel", tex!("oak")).material(Wood).turns(BlockTurn::Horizontal).model("helm"))
        .model(model("helm", include_str!("../assets/helm.json")))
        .block(CustomBlock::new("screw", "Ship's Screw", tex!("blade")).material(Metal).hardness(2.5).turns(BlockTurn::Facing).model("screw"))
        .model(model("screw", include_str!("../assets/screw.json")))
        // At sea the housing is a block of the ship and the blades are a model that turns.
        .block(
            CustomBlock::new("screw_housing", "Screw Housing", tex!("plate"))
                .front(tex!("screw_front"))
                .material(Metal)
                .hardness(2.5)
                .turns(BlockTurn::Facing)
                .drops("tidewright:screw", 1, 1),
        )
        .model(model("screw_blades", include_str!("../assets/screw_blades.json")))
        .block(CustomBlock::new("rudder", "Rudder", tex!("oak")).material(Wood).turns(BlockTurn::Horizontal).model("rudder"))
        .model(model("rudder", include_str!("../assets/rudder.json")))
        .block(CustomBlock::new("oar", "Oar", tex!("oak")).material(Wood).turns(BlockTurn::Horizontal).model("oar"))
        .model(model("oar", include_str!("../assets/oar.json")))
        .block(CustomBlock::new("canvas", "Canvas", tex!("canvas")).material(Wool).hardness(0.6))
        .block(CustomBlock::new("black_canvas", "Black Canvas", tex!("black_canvas")).material(Wool).hardness(0.6))
        .block(CustomBlock::new("red_canvas", "Red Canvas", tex!("red_canvas")).material(Wool).hardness(0.6))
        .block(CustomBlock::new("blue_canvas", "Blue Canvas", tex!("blue_canvas")).material(Wool).hardness(0.6))
        .block(CustomBlock::new("ballast_tank", "Ballast Tank", tex!("tank")).top(tex!("tank_top")).bottom(tex!("plate")).material(Metal).hardness(2.5))
        .block(CustomBlock::new("bilge_pump", "Bilge Pump", tex!("pump")).top(tex!("tank_top")).bottom(tex!("plate")).material(Metal).hardness(2.5))
        .block(CustomBlock::new("plating", "Pressure Plating", tex!("plating")).material(Metal).hardness(3.0))
        .block(CustomBlock::new("deep_lamp", "Deep Lamp", tex!("lamp")).material(Metal).hardness(1.0).light(15))
        .block(CustomBlock::new("sounder", "Echo Sounder", tex!("plate")).top(tex!("sounder")).bottom(tex!("plate")).material(Metal).hardness(2.0))
        .block(CustomBlock::new("bollard", "Bollard", tex!("bollard")).top(tex!("bollard_top")).bottom(tex!("bollard_top")).material(Wood).hardness(1.0))
        .recipe(
            CustomRecipe::shaped("helm", &["SPS", "PCP", " P "])
                .key('S', "minecraft:stick")
                .key('C', "minecraft:compass")
                .key('P', "#minecraft:planks")
                .makes("tidewright:helm", 1),
        )
        .recipe(
            CustomRecipe::shaped("screw", &["C C", " I ", "C C"])
                .key('C', "minecraft:copper_ingot")
                .key('I', "minecraft:iron_block")
                .makes("tidewright:screw", 1),
        )
        .recipe(CustomRecipe::shaped("rudder", &["PPI", "PPI"]).key('P', "#minecraft:planks").key('I', "minecraft:iron_ingot").makes("tidewright:rudder", 1))
        .recipe(CustomRecipe::shaped("oar", &["  S", " S ", "P  "]).key('S', "minecraft:stick").key('P', "#minecraft:planks").makes("tidewright:oar", 2))
        .recipe(CustomRecipe::shaped("canvas", &["SWS", "WWW", "SWS"]).key('S', "minecraft:string").key('W', "#minecraft:wool").makes("tidewright:canvas", 12))
        .recipe(CustomRecipe::shaped("black_canvas", &["CCC", "CDC", "CCC"]).key('C', "tidewright:canvas").key('D', "minecraft:black_dye").makes("tidewright:black_canvas", 8))
        .recipe(CustomRecipe::shaped("red_canvas", &["CCC", "CDC", "CCC"]).key('C', "tidewright:canvas").key('D', "minecraft:red_dye").makes("tidewright:red_canvas", 8))
        .recipe(CustomRecipe::shaped("blue_canvas", &["CCC", "CDC", "CCC"]).key('C', "tidewright:canvas").key('D', "minecraft:blue_dye").makes("tidewright:blue_canvas", 8))
        .recipe(
            CustomRecipe::shaped("ballast_tank", &["CIC", "I I", "CIC"])
                .key('C', "minecraft:copper_ingot")
                .key('I', "minecraft:iron_ingot")
                .makes("tidewright:ballast_tank", 2),
        )
        .recipe(
            CustomRecipe::shaped("bilge_pump", &["CBC", "CRC", "CIC"])
                .key('C', "minecraft:copper_ingot")
                .key('B', "minecraft:bucket")
                .key('R', "minecraft:redstone")
                .key('I', "minecraft:iron_ingot")
                .makes("tidewright:bilge_pump", 1),
        )
        .recipe(
            CustomRecipe::shaped("plating", &["ICI", "CBC", "ICI"])
                .key('I', "minecraft:iron_ingot")
                .key('C', "minecraft:copper_ingot")
                .key('B', "minecraft:dried_kelp_block")
                .makes("tidewright:plating", 16),
        )
        .recipe(
            CustomRecipe::shaped("deep_lamp", &["CGC", "GLG", "CGC"])
                .key('C', "minecraft:copper_ingot")
                .key('G', "minecraft:glass")
                .key('L', "minecraft:glowstone")
                .makes("tidewright:deep_lamp", 2),
        )
        .recipe(
            CustomRecipe::shaped("sounder", &["CAC", "RNR", "CCC"])
                .key('C', "minecraft:copper_ingot")
                .key('A', "minecraft:amethyst_shard")
                .key('R', "minecraft:redstone")
                .key('N', "minecraft:note_block")
                .makes("tidewright:sounder", 1),
        )
        .recipe(CustomRecipe::shaped("bollard", &[" T ", " P ", "PPP"]).key('T', "minecraft:string").key('P', "#minecraft:planks").makes("tidewright:bollard", 4))
}
