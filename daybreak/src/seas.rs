//! The colour of each sea of the game, and how far one sees in every water: seas, rivers, lakes, swamps.
//!
//! The colour belongs to the biome, on both editions, so everybody sees it: also who plays without
//! shaders or Vibrant Visuals. The shaders and the Vibrant Visuals pack take it from there, and so do
//! the waves of Groundswell, which are water like any other. How far one sees is the biome's too. Seas of other plugins (Fathoms,
//! Wildlands) bring colours of their own in the same way.

use serde_json::{Value, json};

/// Haze in the air over a biome in Vibrant Visuals. All of these are Mojang's: a fog of ours stands for
/// the game's whole one, so it has to say them again.
pub struct Air {
    pub thick: f64,
    pub scatters: f64,
    /// How much of what it scatters goes on ahead.
    pub forward: f64,
    /// What it takes of red, green and blue.
    pub takes: [f64; 3],
}

const NOTHING: [f64; 3] = [0.0; 3];
const fn air(thick: f64, scatters: f64, forward: f64, takes: [f64; 3]) -> Option<Air> {
    Some(Air { thick, scatters, forward, takes })
}
const DRY: Option<Air> = air(0.0, 0.0, 0.75, NOTHING);
const HUMID: Option<Air> = air(0.05, 0.04, 0.6, NOTHING);

/// How far one sees in water that is neither clear nor murky (the most there is on Java by itself).
pub const USUAL: f64 = 96.0;

/// A biome of the game and its water.
pub struct Sea {
    pub name: &'static str,
    bedrock: &'static str,
    /// Java has it too.
    pub java: bool,
    /// The water from above.
    pub water: &'static str,
    /// What the distance fades into under water.
    pub under: &'static str,
    /// How many blocks one sees under water.
    pub sight: f64,
    pub haze: Option<Air>,
    /// It is a sea, a river or a shore: its colour is ours, not Mojang's.
    pub ours: bool,
    /// Which of Mojang's lights and colour gradings it has in Vibrant Visuals.
    light: &'static str,
    grading: &'static str,
}

const fn sea(name: &'static str, water: &'static str, under: &'static str, sight: f64, haze: Option<Air>, light: &'static str, grading: &'static str) -> Sea {
    Sea { name, bedrock: name, java: true, water, under, sight, haze, ours: true, light, grading }
}

/// Other land with rivers and lakes in it. The colours are Mojang's on Bedrock, now on Java too, where
/// all of them are one blue. Only how far one sees is ours.
const fn land(name: &'static str, bedrock: &'static str, water: &'static str, under: &'static str, sight: f64, haze: Option<Air>) -> Sea {
    Sea { bedrock, ours: false, ..sea(name, water, under, sight, haze, "", "") }
}

/// The temperate ocean has the blue the shaders' own water has (`WATER_USUAL` in the companion mod).
pub const WATERS: [Sea; 43] = [
    sea("warm_ocean", "#1fd6d0", "#12a5b0", 128.0, HUMID, "warmish", "warmish"),
    Sea { java: false, ..sea("deep_warm_ocean", "#17b8c4", "#0c8098", 110.0, HUMID, "warmish", "warmish") },
    sea("lukewarm_ocean", "#27b4e0", "#1187bb", 110.0, HUMID, "warmish", "warmish"),
    sea("deep_lukewarm_ocean", "#1c93c9", "#0c6797", 92.0, HUMID, "warmish", "warmish"),
    sea("ocean", "#3891d5", "#1a6ba6", 84.0, None, "default", "default"),
    sea("deep_ocean", "#2566b4", "#0e4488", 70.0, None, "default", "default"),
    sea("cold_ocean", "#2f8c94", "#175f6c", 52.0, None, "default", "coolish"),
    sea("deep_cold_ocean", "#226c7a", "#104654", 44.0, None, "default", "coolish"),
    sea("frozen_ocean", "#7db3cf", "#41789a", 72.0, DRY, "default", "cold"),
    sea("deep_frozen_ocean", "#4b83ab", "#265372", 60.0, DRY, "default", "cold"),
    sea("river", "#3487a8", "#1d5f7c", 48.0, None, "default", "default"),
    sea("frozen_river", "#7db3cf", "#41789a", 60.0, DRY, "default", "cold"),
    sea("beach", "#3a9fd2", "#157cab", 96.0, HUMID, "default", "default"),
    Sea { bedrock: "cold_beach", ..sea("snowy_beach", "#7db3cf", "#41789a", 72.0, None, "default", "cold") },
    land("plains", "plains", "#44aff5", "#44aff5", 72.0, None),
    land("sunflower_plains", "sunflower_plains", "#44aff5", "#44aff5", 72.0, DRY),
    land("forest", "forest", "#1e97f2", "#1e97f2", 64.0, None),
    land("flower_forest", "flower_forest", "#20a3cc", "#20a3cc", 72.0, DRY),
    land("birch_forest", "birch_forest", "#0677ce", "#0677ce", 72.0, None),
    land("dark_forest", "roofed_forest", "#3b6cd1", "#3b6cd1", 36.0, air(0.05, 0.04, 0.75, NOTHING)),
    land("taiga", "taiga", "#287082", "#287082", 48.0, HUMID),
    land("old_growth_pine_taiga", "mega_taiga", "#2d6d77", "#2d6d77", 40.0, HUMID),
    land("snowy_taiga", "cold_taiga", "#205e83", "#205e83", 56.0, HUMID),
    land("snowy_plains", "ice_plains", "#14559b", "#14559b", 72.0, DRY),
    land("ice_spikes", "ice_plains_spikes", "#14559b", "#14559b", 88.0, air(0.05, 0.02, 0.3, NOTHING)),
    land("windswept_hills", "extreme_hills", "#007bf7", "#007bf7", 110.0, None),
    land("windswept_forest", "extreme_hills_plus_trees", "#0e63ab", "#0e63ab", 90.0, HUMID),
    land("windswept_gravelly_hills", "extreme_hills_mutated", "#0e63ab", "#0e63ab", 110.0, None),
    land("cherry_grove", "cherry_grove", "#5db7ef", "#5db7ef", 110.0, None),
    land("jungle", "jungle", "#14a2c5", "#14a2c5", 44.0, air(0.05, 0.06, 0.4, NOTHING)),
    land("sparse_jungle", "jungle_edge", "#0d8ae3", "#0d8ae3", 52.0, HUMID),
    land("bamboo_jungle", "bamboo_jungle", "#14a2c5", "#14a2c5", 44.0, air(0.05, 0.06, 0.4, NOTHING)),
    land("savanna", "savanna", "#2c8b9c", "#2c8b9c", 44.0, None),
    land("savanna_plateau", "savanna_plateau", "#2590a8", "#2590a8", 44.0, None),
    land("windswept_savanna", "savanna_mutated", "#2590a8", "#2590a8", 48.0, None),
    land("desert", "desert", "#32a598", "#32a598", 52.0, DRY),
    land("badlands", "mesa", "#4e7f81", "#4e7f81", 30.0, DRY),
    land("eroded_badlands", "mesa_bryce", "#497f99", "#497f99", 30.0, DRY),
    land("wooded_badlands", "mesa_plateau_stone", "#55809e", "#55809e", 34.0, DRY),
    land("swamp", "swampland", "#617b64", "#232317", 18.0, air(0.05, 0.06, 0.4, [0.255, 0.13, 0.189])),
    land("mangrove_swamp", "mangrove_swamp", "#3a7a6a", "#4d7a60", 24.0, air(0.05, 0.06, 0.4, NOTHING)),
    land("mushroom_fields", "mushroom_island", "#8a8997", "#8a8997", 28.0, air(0.05, 0.01, 0.3, [0.042, 0.137, 0.012])),
    land("stony_shore", "stone_beach", "#0d67bb", "#0d67bb", 84.0, None),
];

impl Sea {
    /// What changes in the biome's file on Java. (Bedrock's biomes are the game's own and only
    /// take their looks from the pack.)
    pub fn java_file(&self) -> Value {
        json!({ "effects": { "water_color": self.water }, "attributes": {
            "minecraft:visual/water_fog_color": self.under,
            // The shaders go by the start: the game makes the end nearer for eyes that are new to the water.
            "minecraft:visual/water_fog_start_distance": -self.sight / 12.0,
            "minecraft:visual/water_fog_end_distance": self.sight,
        } })
    }

    /// The fog this biome has on Bedrock.
    pub fn fog(&self) -> String {
        format!("minecraft:fog_{}", self.bedrock)
    }

    pub fn fog_path(&self) -> String {
        format!("fogs/daybreak_{}.json", self.bedrock)
    }

    pub fn bedrock_path(&self) -> String {
        format!("biomes/{}.client_biome.json", self.bedrock)
    }

    /// The biome's looks on Bedrock: a pack's file stands for the game's whole one, so all of it has to
    /// be said. Only the water's colour is new.
    pub fn bedrock_file(&self) -> Value {
        let mut water = json!({ "surface_color": self.water });
        if self.name == "warm_ocean" {
            water["surface_opacity"] = json!(0.55);
        }
        let mut file = json!({
            "format_version": "1.21.120",
            "minecraft:client_biome": {
                "description": { "identifier": format!("minecraft:{}", self.bedrock) },
                "components": {
                    "minecraft:fog_appearance": { "fog_identifier": self.fog() },
                    "minecraft:water_appearance": water,
                    "minecraft:atmosphere_identifier": { "atmosphere_identifier": format!("minecraft:{}_atmospherics", self.light) },
                    "minecraft:color_grading_identifier": { "color_grading_identifier": format!("minecraft:{}_color_grading", self.grading) },
                    "minecraft:lighting_identifier": { "lighting_identifier": format!("minecraft:{}_lighting", self.light) },
                    "minecraft:water_identifier": { "water_identifier": "minecraft:default_water" },
                    "minecraft:ambient_sounds": {
                        "underwater_addition": { "asset": "ambient.underwater.additions", "chance": 0.01 },
                        "underwater_loop": "ambient.underwater.loop",
                    },
                },
            },
        });
        if !self.name.ends_with("beach") {
            file["minecraft:client_biome"]["components"]["minecraft:biome_music"] = json!({ "underwater_music": true });
        }
        file
    }
}

/// Seas whose colours a diver's clear fog can have (`clear_kind`): the fog lies over the biome's, and
/// has to say a colour itself.
pub const KINDS: [&str; 5] = ["blue", "warm", "lukewarm", "cold", "frozen"];

/// Which of `KINDS` goes with a biome, the seas of our other plugins too.
pub fn kind(biome: &str) -> usize {
    match biome.trim_start_matches("minecraft:") {
        "warm_ocean" | "deep_warm_ocean" | "fathoms:pearl_shoals" | "wildlands:coral_gardens" => 1,
        "lukewarm_ocean" | "deep_lukewarm_ocean" | "wildlands:seagrass_meadows" => 2,
        "cold_ocean" | "deep_cold_ocean" | "fathoms:titan_kelp_forest" | "fathoms:sargasso_sea" | "wildlands:kelp_forest" => 3,
        "frozen_ocean" | "deep_frozen_ocean" | "frozen_river" | "snowy_beach" | "fathoms:frost_deep" => 4,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_ocean_is_there_with_a_colour_of_its_own() {
        let oceans: Vec<&Sea> = WATERS.iter().filter(|s| s.name.ends_with("ocean")).collect();
        let colors: BTreeSet<&str> = oceans.iter().map(|s| s.water).collect();
        assert_eq!((oceans.len(), colors.len()), (10, 10));
        let names: BTreeSet<&str> = WATERS.iter().map(|s| s.bedrock).collect();
        assert_eq!(names.len(), WATERS.len(), "two for one biome");
    }

    #[test]
    fn waters_differ_in_how_far_one_sees() {
        let sight = |name: &str| WATERS.iter().find(|s| s.name == name).unwrap().sight;
        assert!(sight("swamp") < sight("river") && sight("river") < sight("ocean") && sight("ocean") < sight("warm_ocean"));
        assert!(WATERS.iter().all(|s| (16.0..=128.0).contains(&s.sight)));
        // The shaders take it from here.
        let swamp = WATERS.iter().find(|s| s.name == "swamp").unwrap().java_file();
        assert_eq!(swamp["attributes"]["minecraft:visual/water_fog_start_distance"], -1.5);
    }
}
