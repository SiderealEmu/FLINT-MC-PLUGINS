//! What the plugin adds to the game: a few items, the people's skins, the Hushed, and the
//! buildings.

use flint_plugin::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const LANTERN: &str = "saga:lantern";
pub const RIBBON: &str = "saga:name_ribbon";
pub const PAGE: &str = "saga:page";
pub const RECKONING: &str = "saga:reckoning";
/// With these a player marks out the plot of their house.
pub const STAKES: &str = "saga:stakes";
/// The title of the board at the side of the screen.
pub const BOARD: &str = "§6The Long Quiet";
/// Bedrock puts a line's score beside it. This hides the scores under that title, and no others.
const BOARD_UI: &str = include_str!("../../../shared/sidebar/scoreboards.json");

macro_rules! pictures {
    ($dir:literal: $($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../assets/", $dir, "/", $name, ".png")) as &[u8])),*]
    };
}

const ICONS: [(&str, &[u8]); 24] =
    pictures!("icons": "story" "talk" "echo" "fight" "gift" "board" "main" "maren" "nell" "brannoc" "tobin" "wren" "aldous" "orla" "corvin" "ines" "isk" "petrik" "corvin_grey" "rook" "osric" "agnes" "stranger_a" "stranger_b");
const PEOPLE: [(&str, &[u8]); 21] = pictures!("skins": "maren" "nell" "brannoc" "tobin" "wren" "aldous" "orla" "corvin" "ines" "isk" "petrik" "corvin_grey" "rook" "osric" "agnes" "stranger_a" "stranger_b" "ilse" "echo_man" "echo_woman" "echo_child");

macro_rules! buildings {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../data/structure/", $name, ".nbt")) as &[u8])),*]
    };
}

const BUILDINGS: [(&str, &[u8]); 17] = buildings!("plaza" "inn" "forge" "lodge" "chapel" "workshop" "archive" "dock" "ember" "pond" "bell" "camp" "ring" "mast" "study" "cairn" "unwritten");

/// A building as `data/spots.json` has it: how large it is, where its middle is at the height
/// of the ground, and what is where, seen from there (x, y, z and which way it faces).
#[derive(Clone, Debug, Deserialize)]
pub struct Plan {
    pub size: [i32; 3],
    pub middle: [i32; 3],
    pub spots: BTreeMap<String, [f64; 4]>,
}

pub fn plan(name: &str) -> Option<&'static Plan> {
    static PLANS: OnceLock<BTreeMap<String, Plan>> = OnceLock::new();
    PLANS.get_or_init(|| serde_json::from_str(include_str!("../data/spots.json")).expect("spots.json")).get(name)
}

macro_rules! skin {
    ($name:literal) => {
        include_bytes!(concat!("../assets/skins/", $name, ".png"))
    };
}

/// The strength of the story's monsters is set as they come (`fights`), so that the owner's
/// setting counts at once.
pub fn mobs() -> Vec<CustomMob> {
    let mute = |m: CustomMob| m.sounds("minecraft:block.wool.step", "minecraft:entity.phantom.hurt", "minecraft:block.fire.extinguish").drops_nothing().burns_in_daylight(false);
    vec![
        mute(CustomMob::new("hushed", "Hushed", "minecraft:zombie").person(skin!("hushed")).health(26.0).speed(0.25).damage(4.0).attribute("minecraft:follow_range", 48.0)).experience(8),
        mute(CustomMob::new("hushed_archer", "Hushed Archer", "minecraft:skeleton").person(skin!("archer")).health(22.0).speed(0.25).damage(3.0).attribute("minecraft:follow_range", 48.0))
            .data("{equipment:{mainhand:{id:\"minecraft:bow\",count:1}},drop_chances:{mainhand:0.0f}}")
            .experience(8),
        mute(CustomMob::new("herald", "Herald of the Quiet", "minecraft:zombie").person(skin!("herald")).health(90.0).speed(0.28).damage(7.0).size(1.25).attribute("minecraft:knockback_resistance", 0.7).attribute("minecraft:follow_range", 64.0))
            .experience(40),
        mute(CustomMob::new("shade", "Keeper's Shade", "minecraft:zombie").person(skin!("shade")).health(260.0).speed(0.3).damage(9.0).size(1.5).attribute("minecraft:knockback_resistance", 1.0).attribute("minecraft:follow_range", 64.0))
            .experience(200),
        mute(CustomMob::new("scholar", "Corvin Ashe", "minecraft:zombie").person(skin!("corvin_grey")).health(240.0).speed(0.31).damage(8.0).attribute("minecraft:knockback_resistance", 0.6).attribute("minecraft:follow_range", 64.0))
            .experience(0),
        mute(CustomMob::new("quiet", "The Quiet", "minecraft:zombie").person(skin!("quiet")).health(600.0).speed(0.29).damage(11.0).size(1.9).attribute("minecraft:knockback_resistance", 1.0).attribute("minecraft:follow_range", 80.0))
            .fireproof()
            .experience(0),
    ]
}

/// The lumps of `smoke`: black over the fire, and greyer the farther they have come.
fn smoke() -> Vec<CustomModel> {
    let mut all = Vec::new();
    macro_rules! lumps {
        ($light:literal: $($shape:literal $side:literal)*) => {
            $(all.push(CustomModel::new(concat!("smoke_", $shape, "_", $side), include_str!(concat!("../assets/smoke/", $shape, ".json")))
                .texture("side", include_bytes!(concat!("../assets/smoke/", $side, ".png")))
                .texture("light", include_bytes!(concat!("../assets/smoke/", $light, ".png"))));)*
        };
    }
    lumps!("dark": "small_a" "soot" "small_b" "soot" "small_c" "soot" "small_d" "soot" "middle_a" "soot" "middle_b" "soot" "middle_c" "soot" "middle_d" "soot");
    lumps!("ash": "large_a" "dark" "large_b" "dark" "large_c" "dark" "large_d" "dark");
    lumps!("pale": "middle_a" "ash" "middle_b" "ash" "middle_c" "ash" "middle_d" "ash" "small_a" "ash" "small_b" "ash" "small_c" "ash" "small_d" "ash");
    lumps!("ash": "crumbs_a" "dark" "crumbs_b" "dark");
    lumps!("spark": "embers_a" "ember" "embers_b" "ember" "embers_c" "ember");
    all
}

/// What is painted on walls and pressed into the ground.
fn marks() -> Vec<CustomModel> {
    let upright = |name: &str, png: &[u8]| CustomModel::new(name, include_str!("../assets/marks/upright.json")).texture("side", png);
    vec![
        upright("hand", include_bytes!("../assets/marks/hand.png")),
        upright("horseshoe", include_bytes!("../assets/marks/horseshoe.png")),
        CustomModel::new("boots", include_str!("../assets/marks/lying.json")).texture("side", include_bytes!("../assets/marks/boots.png")),
    ]
}

pub fn content() -> Content {
    let mut c = panels::content(Content::new(), "saga", &ICONS, &panels::looks::SCROLL);
    let item = |name: &str, shown: &str, png: &[u8]| CustomItem::new(name, shown, png);
    c = c
        .item(item("lantern", "§6Maren's Lantern", include_bytes!("../assets/item/lantern.png")).max_stack(1).handheld())
        .item(item("name_ribbon", "Name Ribbon", include_bytes!("../assets/item/name_ribbon.png")))
        .item(item("page", "§eThe Missing Page", include_bytes!("../assets/item/page.png")).max_stack(1).glint())
        .item(item("stakes", "Plot Stakes", include_bytes!("../assets/item/stakes.png")).max_stack(1))
        .item(item("reckoning", "§6The Reckoning", include_bytes!("../assets/item/reckoning.png")).max_stack(1).glint());
    for (name, png) in PEOPLE {
        c = c.skin(name, png, false);
    }
    for m in mobs() {
        c = c.mob(m);
    }
    for m in smoke().into_iter().chain(marks()) {
        c = c.model(m);
    }
    for (name, nbt) in BUILDINGS {
        c = c.world_file(&format!("saga/structure/{name}.nbt"), nbt);
    }
    c = c.bedrock_file("ui/scoreboards.json", BOARD_UI);
    // The last place looks like the End, but no dragon and no endermen come to it.
    c = c.world_file("saga/dimension_type/unwritten.json", include_bytes!("../data/worldgen/type.json"));
    c.world_file("saga/worldgen/biome/unwritten.json", include_bytes!("../data/worldgen/biome.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_without_numbers_is_ours() {
        let ui: serde_json::Value = serde_json::from_str(BOARD_UI).unwrap();
        let shown = ui["scoreboard_sidebar_score"]["bindings"][2]["source_property_name"].as_str().unwrap();
        assert!(shown.contains(&format!("'{}'", BOARD.trim_start_matches("§6"))), "{shown}");
    }

    #[test]
    fn every_building_has_its_plan() {
        for (name, _) in BUILDINGS {
            let p = plan(name).unwrap_or_else(|| panic!("no plan of {name}"));
            assert!(p.spots.contains_key("guest"), "{name}");
            for (spot, at) in &p.spots {
                let inside = (0..3).all(|k| (-1.0..=p.size[k] as f64).contains(&(at[k] + p.middle[k] as f64)));
                assert!(inside, "{name}: {spot} lies outside");
            }
        }
    }
}
