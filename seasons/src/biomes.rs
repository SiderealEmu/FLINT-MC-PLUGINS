//! The biomes that have seasons: temperate land. Deserts, savannas, jungles, badlands, lands of
//! eternal ice, volcanoes, floating isles, caves, oceans and the other dimensions have none.

/// What grows there, which says how it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Trees that turn and lose their colour.
    Leafy,
    /// Mostly needles: the ground changes, the trees hardly do.
    Evergreen,
    /// Open land.
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biome {
    /// With its namespace.
    pub id: &'static str,
    pub kind: Kind,
    /// Its own temperature.
    pub warm: f64,
    /// Its own colours, as 0xRRGGBB.
    pub grass: u32,
    pub leaves: u32,
}

use Kind::{Evergreen, Leafy, Open};

const fn b(id: &'static str, kind: Kind, warm: f64, grass: u32, leaves: u32) -> Biome {
    Biome { id, kind, warm, grass, leaves }
}

pub const ALL: &[Biome] = &[
    b("minecraft:plains", Open, 0.8, 0x91bd59, 0x77ab2f),
    b("minecraft:sunflower_plains", Open, 0.8, 0x91bd59, 0x77ab2f),
    b("minecraft:forest", Leafy, 0.7, 0x79c05a, 0x59ae30),
    b("minecraft:flower_forest", Leafy, 0.7, 0x79c05a, 0x59ae30),
    b("minecraft:birch_forest", Leafy, 0.6, 0x88bb67, 0x6ba941),
    b("minecraft:old_growth_birch_forest", Leafy, 0.6, 0x88bb67, 0x6ba941),
    b("minecraft:dappled_forest", Leafy, 0.6, 0x88bb67, 0x6ba941),
    b("minecraft:dark_forest", Leafy, 0.7, 0x507a32, 0x59ae30),
    b("minecraft:cherry_grove", Leafy, 0.5, 0xb6db61, 0xb6db61),
    b("minecraft:meadow", Open, 0.5, 0x83bb6d, 0x63a948),
    b("minecraft:swamp", Leafy, 0.8, 0x6a7039, 0x6a7039),
    b("minecraft:river", Open, 0.5, 0x8eb971, 0x71a74d),
    b("minecraft:beach", Open, 0.8, 0x91bd59, 0x77ab2f),
    b("minecraft:stony_shore", Open, 0.2, 0x8ab689, 0x6da36b),
    b("minecraft:windswept_hills", Evergreen, 0.2, 0x8ab689, 0x6da36b),
    b("minecraft:windswept_gravelly_hills", Evergreen, 0.2, 0x8ab689, 0x6da36b),
    b("minecraft:windswept_forest", Evergreen, 0.2, 0x8ab689, 0x6da36b),
    b("minecraft:taiga", Evergreen, 0.25, 0x86b783, 0x68a464),
    b("minecraft:old_growth_pine_taiga", Evergreen, 0.3, 0x86b87f, 0x68a55f),
    b("minecraft:old_growth_spruce_taiga", Evergreen, 0.25, 0x86b783, 0x68a464),
    // Those of Wildlands.
    b("wildlands:steppe", Open, 0.35, 0xb3b061, 0xa3a557),
    b("wildlands:heather_moor", Open, 0.35, 0x8f9a5c, 0x7d8a4e),
    b("wildlands:golden_grove", Leafy, 0.45, 0xa9ad4a, 0xc9a93a),
    b("wildlands:mossy_boulderwood", Evergreen, 0.3, 0x6fa05a, 0x5f9150),
    b("wildlands:wildflower_prairie", Open, 0.6, 0x9bc25a, 0x86b34f),
    b("wildlands:mixed_woodland", Leafy, 0.5, 0x77a851, 0x6c9f48),
    b("wildlands:redwood_forest", Evergreen, 0.45, 0x6b9a4e, 0x5c8a45),
    b("wildlands:fernwood", Evergreen, 0.3, 0x79ab5e, 0x699c52),
    b("wildlands:lavender_fields", Open, 0.75, 0x9dbb74, 0x8fb068),
    b("wildlands:maple_forest", Leafy, 0.6, 0xa9a44c, 0xd0702c),
    b("wildlands:gloomwood", Leafy, 0.65, 0x4f6b3c, 0x47602f),
    b("wildlands:prairie", Open, 0.8, 0xc4b757, 0xa8a24c),
    b("wildlands:silver_birch_dell", Leafy, 0.6, 0x93b97b, 0xa5bd8c),
    b("wildlands:ancient_oakwood", Leafy, 0.7, 0x5f9a3f, 0x4f8a35),
    b("wildlands:blossom_orchard", Leafy, 0.7, 0x98cf62, 0x8cc757),
    b("wildlands:bluebell_wood", Leafy, 0.65, 0x6fb35a, 0x63a850),
    b("wildlands:alpine_meadow", Open, 0.35, 0x7fc56a, 0x6fb85c),
    b("wildlands:highland_pines", Evergreen, 0.3, 0x86b87f, 0x68a55f),
    b("wildlands:birch_heights", Leafy, 0.5, 0x8fbf62, 0x86b85a),
    b("wildlands:lilac_heights", Leafy, 0.65, 0x8dbf6d, 0x83b563),
    b("wildlands:granite_crags", Evergreen, 0.3, 0x96a761, 0x86985a),
    b("wildlands:pine_crags", Evergreen, 0.25, 0x8ab689, 0x6da36b),
    b("wildlands:mossy_crags", Leafy, 0.55, 0x62a84a, 0x549a3e),
    b("wildlands:chalk_downs", Open, 0.6, 0xa3c56a, 0x93b85d),
    b("wildlands:boulder_meadow", Open, 0.55, 0x8abf62, 0x7db257),
    b("wildlands:rocky_highlands", Open, 0.35, 0x94ab66, 0x849c5a),
    b("wildlands:alpine_pines", Evergreen, 0.2, 0x86b783, 0x68a464),
    b("wildlands:wildflower_slopes", Open, 0.5, 0x82c862, 0x74bb55),
    b("wildlands:peat_bog", Leafy, 0.4, 0x8a7f4a, 0x7b7340),
    b("wildlands:reed_fen", Open, 0.7, 0xa3b15c, 0x93a350),
    b("wildlands:pebble_beach", Open, 0.5, 0x8eb971, 0x71a74d),
    b("wildlands:black_beach", Open, 0.7, 0x91bd59, 0x77ab2f),
    b("wildlands:basalt_shore", Open, 0.4, 0x8ab689, 0x6da36b),
    b("wildlands:chalk_cliffs", Open, 0.6, 0xa3c56a, 0x93b85d),
];

/// One by its name, `minecraft:` left out or not.
pub fn named(id: &str) -> Option<&'static Biome> {
    ALL.iter().find(|b| b.id == id || b.id.strip_prefix("minecraft:") == Some(id))
}

/// Whether a place is so high that snow lies there all year, by the game's own rule but for the
/// little it changes from place to place.
pub fn always_snowy(b: &Biome, y: i32) -> bool {
    // (The game's line wanders up and down by 8 blocks: the lower end of it counts.)
    b.warm - (y - 80 + 8).max(0) as f64 * 0.05 / 40.0 < 0.15
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_there_once() {
        let mut ids: Vec<&str> = ALL.iter().map(|b| b.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
        // What is as cold as that has winter already, and what is hot never has.
        assert!(ALL.iter().all(|b| (0.15..=0.8).contains(&b.warm)));
        assert!(["desert", "jungle", "savanna", "badlands", "snowy_plains", "ocean", "lush_caves", "mushroom_fields"].iter().all(|b| named(b).is_none()));
        assert_eq!(named("plains"), named("minecraft:plains"));
    }

    #[test]
    fn mountains_keep_their_snow() {
        let taiga = named("taiga").unwrap();
        assert!(!always_snowy(taiga, 90) && always_snowy(taiga, 170));
        assert!(!always_snowy(named("plains").unwrap(), 319));
    }
}
