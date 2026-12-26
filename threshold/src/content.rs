//! The key, and the veil that stands for a sky far behind a gate (drawn by `tools/gen_assets.py`).

use flint_plugin::prelude::*;

pub const KEY: &str = "threshold:key";

/// Skies: name, picture, how much light it gives.
const SKIES: [(&str, &[u8], u8); 4] = [
    ("day", include_bytes!("../assets/day.png"), 15),
    ("night", include_bytes!("../assets/night.png"), 5),
    ("nether", include_bytes!("../assets/nether.png"), 7),
    ("end", include_bytes!("../assets/end.png"), 5),
];

pub fn veil(sky: &str) -> String {
    format!("threshold:veil[sky={sky}]")
}

pub fn content() -> Content {
    let veil = CustomBlock::new("veil", "Far Sky", SKIES[0].1)
        .property("sky", SKIES.iter().map(|(name, picture, light)| BlockValue::new(name).texture(picture).light(*light)))
        .hardness(-1.0)
        .drops_nothing();
    Content::new()
        .block(veil)
        .item(CustomItem::new("key", "Threshold Key", include_bytes!("../assets/key.png")).max_stack(16).glint())
        .recipe(
            CustomRecipe::shaped("key", &[" P ", "AGA", " P "])
                .key('P', "minecraft:ender_pearl")
                .key('A', "minecraft:amethyst_shard")
                .key('G', "minecraft:gold_ingot")
                .makes(KEY, 1),
        )
}
