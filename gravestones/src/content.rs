//! The stone and its looks (drawn by `tools/gen_assets.py`).

use crate::advancements;
use flint_plugin::prelude::*;

pub const ID: &str = "gravestones";
pub const STONE: &str = "gravestones:gravestone";

macro_rules! png {
    ($name:expr) => {
        include_bytes!(concat!("../assets/", $name, ".png"))
    };
}

struct Look {
    name: &'static str,
    model: &'static str,
    side: &'static [u8],
    front: &'static [u8],
    earth: &'static [u8],
}

macro_rules! looks {
    ($($name:literal $shape:literal)*) => { &[$(Look {
        name: $name,
        model: include_str!(concat!("../assets/", $shape, ".json")),
        side: png!(concat!($name, "_side")),
        front: png!(concat!($name, "_front")),
        earth: png!(concat!($name, "_earth")),
    }),*] };
}

const LOOKS: &[Look] = looks! { "stone" "round" "mossy" "round" "sand" "round" "deepslate" "cross" "nether" "pointed" "end" "obelisk" };

/// The look that suits a place: what the stone stands on, the dimension and how deep it is.
pub fn look_for(ground: &str, dimension: &str, y: i32) -> &'static str {
    let ground = ground.split('[').next().unwrap_or_default();
    let has = |words: &[&str]| words.iter().any(|w| ground.contains(w));
    match dimension {
        "minecraft:the_nether" => "nether",
        "minecraft:the_end" => "end",
        _ if has(&["blackstone", "netherrack", "basalt", "magma"]) => "nether",
        _ if has(&["end_stone", "purpur"]) => "end",
        _ if has(&["sand", "terracotta"]) => "sand",
        _ if has(&["moss", "mud", "podzol", "mycelium", "mangrove"]) => "mossy",
        _ if y < 0 || has(&["deepslate", "sculk", "tuff"]) => "deepslate",
        _ => "stone",
    }
}

pub fn content() -> Content {
    let mut c = Content::new().icon(CustomIcon::new("grave", png!("icon")));
    for l in LOOKS {
        c = c.model(CustomModel::new(l.name, l.model).texture("side", l.side).texture("front", l.front).texture("earth", l.earth));
    }
    let stone = CustomBlock::new("gravestone", "Gravestone", png!("stone_side"))
        .model(LOOKS[0].name)
        .turns(BlockTurn::Horizontal)
        .property("look", LOOKS.iter().map(|l| BlockValue::new(l.name).model(l.name)))
        // No tool, drill or blast takes one away, and (as it keeps data) no piston moves it.
        .hardness(-1.0)
        .blast_resistance(3_600_000.0)
        .keeps_data()
        .drops_nothing();
    feats::content(c.block(stone), ID, "minecraft:block/cobblestone", &advancements::all())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_for_every_place() {
        for (ground, dimension, y, look) in [
            ("minecraft:grass_block[snowy=false]", "minecraft:overworld", 70, "stone"),
            ("minecraft:red_sand", "minecraft:overworld", 70, "sand"),
            ("minecraft:moss_block", "minecraft:overworld", 70, "mossy"),
            ("minecraft:stone", "minecraft:overworld", -20, "deepslate"),
            ("minecraft:soul_sand", "minecraft:the_nether", 40, "nether"),
            ("minecraft:end_stone", "minecraft:the_end", 60, "end"),
        ] {
            assert_eq!(look_for(ground, dimension, y), look, "{ground}");
            assert!(LOOKS.iter().any(|l| l.name == look));
        }
    }
}
