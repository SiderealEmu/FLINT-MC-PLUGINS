//! The parts that stand out of the blocks (`tools/gen_handiwork.py` draws them).

use flint_plugin::prelude::*;

macro_rules! pictures {
    ($($name:literal)*) => { &[$(($name, include_bytes!(concat!("../assets/", $name, ".png")))),*] };
}
macro_rules! shapes {
    ($($name:literal)*) => { &[$(($name, include_str!(concat!("../assets/", $name, ".json")))),*] };
}

const PICTURES: &[(&str, &[u8])] = pictures!["stone" "slab" "soot" "ash" "ember" "flames" "iron" "steel" "bark" "oak" "beam" "table_top" "slate" "redwood" "umber" "yarn" "cloth" "chart" "paper" "straw" "target" "feather" "brass" "casing"];
const SHAPES: &[(&str, &str)] = shapes!["furnace" "furnace_lit" "blast_furnace" "blast_furnace_lit" "smoker" "smoker_lit" "loom" "crafting_table" "smithing_table" "cartography_table" "fletching_table" "jukebox"];
const RECORDS: &[(&str, &[u8])] = pictures!["record_red" "record_orange" "record_yellow" "record_green" "record_teal" "record_blue" "record_purple" "record_white"];
const DISC: &str = include_str!("../assets/disc.json");

pub fn models() -> Vec<CustomModel> {
    let parts = SHAPES.iter().map(|(name, shape)| {
        let named = PICTURES.iter().filter(|(key, _)| shape.contains(&format!("\"#{key}\"")));
        named.fold(CustomModel::new(name, shape), |m, (key, png)| m.texture(key, png))
    });
    let records = RECORDS.iter().map(|(name, png)| CustomModel::new(name, DISC).texture("record", png));
    parts.chain(records).collect()
}

/// The model of a music disc: with a label of about the colour the disc has in the game.
pub fn record(disc: &str) -> &'static str {
    match disc.trim_start_matches("minecraft:music_disc_") {
        "blocks" | "chirp" | "pigstep" | "precipice" | "tears" => "record_red",
        "13" | "relic" | "lava_chicken" => "record_orange",
        "creator" | "creator_music_box" | "otherside" => "record_yellow",
        "cat" | "far" => "record_green",
        "wait" | "ward" | "5" => "record_teal",
        "mellohi" => "record_purple",
        "stal" | "strad" | "11" => "record_white",
        "mall" => "record_blue",
        // Of a plugin or a data pack: the same one every time.
        other => RECORDS[other.bytes().fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize)) % RECORDS.len()].0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::Kind;

    #[test]
    fn every_part_there_is_has_its_model_and_pictures() {
        let all = models();
        for k in Kind::ALL {
            for lit in [false, true] {
                if let Some(name) = k.part(lit) {
                    assert!(all.iter().any(|m| m.name == name), "{name}");
                }
            }
        }
        for m in &all {
            // (Flint takes 16 pictures and 256 boxes for a model.)
            assert!((1..=16).contains(&m.textures.len()), "{}", m.name);
            assert!(m.model.matches("\"from\"").count() <= 256);
            let named: std::collections::HashSet<&str> = m.model.split("\"#").skip(1).filter_map(|s| s.split('"').next()).collect();
            assert_eq!(named.len(), m.textures.len(), "{}: {named:?}", m.name);
        }
        for disc in ["minecraft:music_disc_cat", "other:tune", "minecraft:music_disc_new"] {
            assert!(all.iter().any(|m| m.name == record(disc)));
        }
    }
}
