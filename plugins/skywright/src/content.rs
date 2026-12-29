//! What Skywright adds to the game: its blocks and their recipes. Pictures are drawn by
//! `tools/gen_skywright_textures.py`.

use flint_plugin::prelude::*;

macro_rules! tex {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png")) as &'static [u8]
    };
}

fn road_wheel() -> CustomModel {
    CustomModel::new("road_wheel", include_str!("../assets/road_wheel.json"))
        .texture("tire", tex!("wheel_tire"))
        .texture("spoke", tex!("wheel_spoke"))
        .texture("boss", tex!("airscrew_boss"))
}

/// The airscrew, or a part of it: they share their pictures.
fn airscrew(name: &str, shape: &str) -> CustomModel {
    let mut m = CustomModel::new(name, shape);
    for (key, picture) in [("side", tex!("airscrew_side")), ("blade", tex!("airscrew_blade")), ("boss", tex!("airscrew_boss"))] {
        if shape.contains(&format!("#{key}\"")) {
            m = m.texture(key, picture);
        }
    }
    m
}

pub fn content() -> Content {
    use BlockMaterial::{Metal, Stone, Wood, Wool};
    panels::content(Content::new(), "skywright", &[], &panels::looks::SKY)
        .block(
            CustomBlock::new("helm", "Helm", tex!("helm_side"))
                .top(tex!("helm_top"))
                .bottom(tex!("brasswood"))
                .front(tex!("helm_front"))
                .material(Wood)
                .turns(BlockTurn::Horizontal),
        )
        .block(CustomBlock::new("bench", "Crew Bench", tex!("bench_side")).top(tex!("bench_top")).bottom(tex!("brasswood")).material(Wood))
        .block(
            CustomBlock::new("ember_box", "Ember Box", tex!("ember_box_side"))
                .top(tex!("ember_box_top"))
                .bottom(tex!("rivets"))
                .material(Metal)
                .hardness(2.5)
                .light(9),
        )
        .block(CustomBlock::new("sailcloth", "Sailcloth", tex!("sailcloth")).material(Wool).hardness(0.6))
        .block(
            CustomBlock::new("airscrew", "Airscrew", tex!("airscrew_side"))
                .top(tex!("airscrew_side"))
                .bottom(tex!("airscrew_side"))
                .front(tex!("airscrew_front"))
                .material(Wood)
                .turns(BlockTurn::Facing)
                .model("airscrew"),
        )
        .model(airscrew("airscrew", include_str!("../assets/airscrew.json")))
        // In the air the housing and the blades are two models, so that the blades can spin.
        .model(airscrew("airscrew_body", include_str!("../assets/airscrew_body.json")))
        .model(airscrew("airscrew_blades", include_str!("../assets/airscrew_blades.json")))
        .block(
            CustomBlock::new("clatter_engine", "Clatter Engine", tex!("engine_side"))
                .top(tex!("engine_top"))
                .bottom(tex!("rivets"))
                .front(tex!("engine_front"))
                .material(Metal)
                .hardness(3.0)
                .turns(BlockTurn::Horizontal),
        )
        .block(CustomBlock::new("mainspring", "Mainspring", tex!("mainspring")).top(tex!("rivets")).bottom(tex!("rivets")).material(Metal).hardness(3.0))
        .block(CustomBlock::new("buoystone", "Buoystone", tex!("buoystone")).material(Stone).hardness(2.0).light(5))
        .block(CustomBlock::new("fin", "Fin", tex!("fin")).material(Wool).hardness(0.8))
        .block(
            CustomBlock::new("road_wheel", "Road Wheel", tex!("wheel_tire"))
                .front(tex!("wheel_front"))
                .material(Wood)
                .turns(BlockTurn::Horizontal)
                .model("road_wheel"),
        )
        .model(road_wheel())
        .block(
            CustomBlock::new("telegraph", "Order Telegraph", tex!("telegraph_side"))
                .top(tex!("telegraph_stop"))
                .bottom(tex!("brasswood"))
                .material(Wood)
                .property(
                    "order",
                    [
                        BlockValue::new("stop"),
                        BlockValue::new("slow").top(tex!("telegraph_slow")),
                        BlockValue::new("half").top(tex!("telegraph_half")),
                        BlockValue::new("full").top(tex!("telegraph_full")),
                        BlockValue::new("astern").top(tex!("telegraph_astern")),
                    ],
                ),
        )
        .block(CustomBlock::new("weatherglass", "Weatherglass", tex!("weatherglass")).top(tex!("brasswood")).bottom(tex!("brasswood")).material(Wood))
        .block(
            CustomBlock::new("harbour_lookout", "Harbour Lookout", tex!("lookout"))
                .top(tex!("rivets"))
                .bottom(tex!("rivets"))
                .material(Metal)
                .hardness(2.0)
                .emits_redstone(),
        )
        .block(CustomBlock::new("harbour_bell", "Harbour Bell", tex!("bell")).top(tex!("rivets")).bottom(tex!("rivets")).material(Metal).hardness(2.0))
        .block(CustomBlock::new("chock", "Chock", tex!("chock")).material(Wood).hardness(1.0))
        .recipe(
            CustomRecipe::shaped("helm", &[" S ", "SCS", "PPP"])
                .key('S', "minecraft:stick")
                .key('C', "minecraft:compass")
                .key('P', "#minecraft:planks")
                .makes("skywright:helm", 1),
        )
        .recipe(CustomRecipe::shaped("bench", &["WW", "PP"]).key('W', "#minecraft:wool").key('P', "#minecraft:planks").makes("skywright:bench", 2))
        .recipe(
            CustomRecipe::shaped("ember_box", &["I I", "ICI", "III"])
                .key('I', "minecraft:iron_ingot")
                .key('C', "minecraft:campfire")
                .makes("skywright:ember_box", 1),
        )
        .recipe(
            CustomRecipe::shaped("sailcloth", &["SWS", "W W", "SWS"])
                .key('S', "minecraft:string")
                .key('W', "#minecraft:wool")
                .makes("skywright:sailcloth", 16),
        )
        .recipe(
            CustomRecipe::shaped("airscrew", &["P P", " I ", "P P"])
                .key('P', "#minecraft:planks")
                .key('I', "minecraft:iron_ingot")
                .makes("skywright:airscrew", 1),
        )
        .recipe(
            CustomRecipe::shaped("road_wheel", &["KPK", "PIP", "KPK"])
                .key('K', "minecraft:dried_kelp")
                .key('P', "#minecraft:planks")
                .key('I', "minecraft:iron_ingot")
                .makes("skywright:road_wheel", 2),
        )
        .recipe(
            CustomRecipe::shaped("clatter_engine", &["IPI", "CFC", "III"])
                .key('I', "minecraft:iron_ingot")
                .key('P', "minecraft:piston")
                .key('C', "minecraft:copper_ingot")
                .key('F', "minecraft:furnace")
                .makes("skywright:clatter_engine", 1),
        )
        .recipe(
            CustomRecipe::shaped("mainspring", &["CCC", "CBC", "CCC"])
                .key('C', "minecraft:copper_ingot")
                .key('B', "minecraft:iron_block")
                .makes("skywright:mainspring", 1),
        )
        .recipe(
            CustomRecipe::shaped("buoystone", &["AMA", "MSM", "AMA"])
                .key('A', "minecraft:amethyst_shard")
                .key('M', "minecraft:phantom_membrane")
                .key('S', "minecraft:calcite")
                .makes("skywright:buoystone", 4),
        )
        .recipe(CustomRecipe::shaped("fin", &["CC", "CC", "S "]).key('C', "skywright:sailcloth").key('S', "minecraft:stick").makes("skywright:fin", 2))
        .recipe(
            CustomRecipe::shaped("telegraph", &[" C ", "RPR", "PPP"])
                .key('C', "minecraft:clock")
                .key('R', "minecraft:redstone")
                .key('P', "#minecraft:planks")
                .makes("skywright:telegraph", 1),
        )
        .recipe(
            CustomRecipe::shaped("weatherglass", &["PGP", "PQP", "PRP"])
                .key('P', "#minecraft:planks")
                .key('G', "minecraft:glass_pane")
                .key('Q', "minecraft:quartz")
                .key('R', "minecraft:redstone")
                .makes("skywright:weatherglass", 1),
        )
        .recipe(
            CustomRecipe::shaped("harbour_lookout", &["CSC", "CRC", "CCC"])
                .key('C', "minecraft:copper_ingot")
                .key('S', "minecraft:spyglass")
                .key('R', "minecraft:redstone")
                .makes("skywright:harbour_lookout", 1),
        )
        .recipe(
            CustomRecipe::shaped("harbour_bell", &["CCC", "CGC", "CRC"])
                .key('C', "minecraft:copper_ingot")
                .key('G', "minecraft:gold_ingot")
                .key('R', "minecraft:redstone")
                .makes("skywright:harbour_bell", 1),
        )
        .recipe(CustomRecipe::shaped("chock", &["S  ", "SS ", "SSS"]).key('S', "minecraft:stick").makes("skywright:chock", 4))
}
