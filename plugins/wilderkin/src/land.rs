//! What kind of land a biome is, by its name: that works for the game's own biomes, for those of
//! our other plugins, and for most of anybody else's.

pub const WOOD: u32 = 1;
/// Old, gloomy woods.
pub const DARK: u32 = 1 << 1;
pub const TAIGA: u32 = 1 << 2;
pub const TAIGA_SNOW: u32 = 1 << 3;
pub const PLAIN: u32 = 1 << 4;
pub const MEADOW: u32 = 1 << 5;
pub const FLOWER: u32 = 1 << 6;
pub const BLOSSOM: u32 = 1 << 7;
pub const SAVANNA: u32 = 1 << 8;
pub const JUNGLE: u32 = 1 << 9;
pub const DESERT: u32 = 1 << 10;
pub const OASIS: u32 = 1 << 11;
pub const BADLAND: u32 = 1 << 12;
pub const VOLCANO: u32 = 1 << 13;
pub const SNOW: u32 = 1 << 14;
pub const PEAK: u32 = 1 << 15;
pub const PEAK_SNOW: u32 = 1 << 16;
pub const PEAK_WOOD: u32 = 1 << 17;
pub const SWAMP: u32 = 1 << 18;
pub const SWAMP_HOT: u32 = 1 << 19;
pub const RIVER: u32 = 1 << 20;
pub const RIVER_HOT: u32 = 1 << 21;
pub const SHORE: u32 = 1 << 22;
pub const SHORE_HOT: u32 = 1 << 23;
pub const SHORE_COLD: u32 = 1 << 24;
pub const SEA_ICE: u32 = 1 << 25;
pub const NETHER: u32 = 1 << 26;
pub const END: u32 = 1 << 27;

/// Words in a biome's name and what land they mean. All that fit count.
const WORDS: &[(&[&str], u32)] = &[
    (&["cherry_grove", "blossom", "sakura"], BLOSSOM | WOOD),
    (&["olive", "chaparral", "shrubland"], SAVANNA | WOOD),
    (&["golden_grove", "maple", "autumn", "orchard", "birch", "woodland", "bluebell", "silver_birch"], WOOD),
    (&["forest", "wood", "fernwood"], WOOD),
    (&["dark_forest", "pale_garden", "gloom", "ancient", "old_growth", "boulderwood", "redwood"], DARK | WOOD),
    (&["taiga", "pinewood", "pines", "boreal", "conifer", "redwood", "spruce", "highland"], TAIGA),
    (&["snowy_taiga", "snowy_pinewood", "snowy_birchwood", "winterberry", "snowy_cherry"], TAIGA_SNOW | TAIGA | SNOW),
    (&["plains", "prairie", "steppe", "field", "grassland", "downs", "moor", "heath"], PLAIN),
    (&["meadow", "alpine", "slopes", "highland", "boulder_meadow", "chalk_downs"], MEADOW | PLAIN),
    (&["flower", "sunflower", "lavender", "bluebell", "lilac", "bloom", "garden"], FLOWER),
    (&["savanna", "baobab", "outback", "grass_sea"], SAVANNA),
    (&["jungle", "rainforest", "bamboo", "tropical"], JUNGLE),
    (&["desert", "dune", "cactus", "salt_flats", "oasis", "sandstone_spires"], DESERT),
    (&["oasis"], OASIS | RIVER_HOT),
    (&["badlands", "mesa", "canyon", "red_desert"], BADLAND),
    (&["azalea"], WOOD | FLOWER),
    (&["geyser", "basalt_plateau"], PLAIN | PEAK),
    (&["volcan", "geyser", "ashen", "basalt_plateau", "black_beach", "basalt_shore"], VOLCANO),
    (&["snow", "frozen", "ice", "frost", "glaci", "tundra", "winter"], SNOW),
    (&["windswept", "peak", "crags", "stony", "slopes", "jagged", "heights", "alpine", "highland", "spires", "mountain", "floating_isles"], PEAK),
    (&["snowy_slopes", "frozen_peaks", "jagged_peaks", "frostspire", "glacial"], PEAK_SNOW | SNOW | PEAK),
    (&["snowy_taiga_grove", "windswept_forest", "pine_crags", "alpine_pines", "highland_pines"], PEAK_WOOD),
    (&["swamp", "bog", "fen", "marsh", "mudflats"], SWAMP),
    (&["mangrove", "bayou", "orchid_swamp"], SWAMP_HOT),
    (&["river", "lake"], RIVER),
    (&["beach", "shore", "cliffs", "mudflats"], SHORE),
    (&["palm", "tropical_isle", "warm", "volcanic_isle", "pearl_shoals"], SHORE_HOT),
    (&["snowy_beach", "frozen_ocean", "stony_shore", "chalk_cliffs", "frost_deep"], SHORE_COLD),
    (&["frozen_ocean", "glacier", "floe"], SEA_ICE),
];
/// Names that say something else than they are: the words before, and what stands for them.
const NOT: &[(&str, &str)] = &[("mushroom_field", "shroom"), ("ice_spikes", "ice floe"), ("wooded_badlands", "badlands"), ("golden_savanna", "savanna"), ("floating_isles", "floating_isles meadow"), ("salt_flats", "salt_flats"), ("snowy_plains", "snowy floe")];

/// All that a biome is, as bits.
pub fn of(biome: &str) -> u32 {
    let mut name = biome.split_once(':').map_or(biome, |b| b.1).to_string();
    if name == "grove" {
        name = "snowy_taiga_grove".into();
    }
    for (from, to) in NOT {
        name = name.replace(from, to);
    }
    let cold = ["snow", "frozen", "frost", "glaci", "ice"].iter().any(|w| name.contains(w));
    let mut l = WORDS.iter().filter(|(words, _)| words.iter().any(|w| name.contains(w))).fold(0, |l, w| l | w.1);
    if cold {
        // Nothing of a summer meadow on the ice.
        l &= !(PLAIN | FLOWER | MEADOW | RIVER);
        if l & SHORE != 0 {
            l |= SHORE_COLD;
        }
    }
    if l & (SAVANNA | JUNGLE | DESERT | BADLAND | OASIS) != 0 {
        // The woods and hills of hot land have animals of their own.
        l &= !(WOOD | FLOWER | PLAIN | MEADOW | TAIGA | DARK);
        if l & RIVER != 0 {
            l |= RIVER_HOT;
        }
    }
    l
}

/// The land at a spot: rivers and lakes take after the land around them, so `near` is what lies
/// a little farther on.
pub fn at(biome: &str, near: &str) -> u32 {
    let l = of(biome);
    if l & (RIVER | SHORE) == 0 {
        return l;
    }
    let n = of(near);
    let hot = n & (SAVANNA | JUNGLE | DESERT | BADLAND | OASIS) != 0;
    match () {
        _ if hot && l & RIVER != 0 => (l & !RIVER) | RIVER_HOT,
        _ if hot => l | SHORE_HOT,
        _ if n & SNOW != 0 => l | SHORE_COLD,
        _ => l,
    }
}

/// A biome's name for people: `Snowy Taiga`.
pub fn title(biome: &str) -> String {
    let name = biome.split_once(':').map_or(biome, |b| b.1);
    let word = |w: &str| {
        let mut c = w.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    };
    name.split(['_', '/']).map(word).collect::<Vec<String>>().join(" ")
}

const NAMES: &[(u32, &str)] = &[
    (WOOD, "forests"),
    (DARK, "dark woods"),
    (TAIGA, "taiga"),
    (TAIGA_SNOW, "snowy taiga"),
    (PLAIN, "plains"),
    (MEADOW, "mountain meadows"),
    (FLOWER, "flower land"),
    (BLOSSOM, "cherry groves"),
    (SAVANNA, "savanna"),
    (JUNGLE, "jungle"),
    (DESERT, "desert"),
    (OASIS, "oases"),
    (BADLAND, "badlands"),
    (VOLCANO, "volcanic land"),
    (SNOW, "snowy land"),
    (PEAK, "mountains"),
    (PEAK_SNOW, "snowy peaks"),
    (PEAK_WOOD, "mountain groves"),
    (SWAMP, "swamps"),
    (SWAMP_HOT, "mangroves"),
    (RIVER, "rivers"),
    (RIVER_HOT, "warm rivers"),
    (SHORE, "beaches"),
    (SHORE_HOT, "warm beaches"),
    (SHORE_COLD, "cold shores"),
    (SEA_ICE, "sea ice"),
    (NETHER, "the Nether"),
    (END, "the End"),
];

/// Where something lives, in words.
pub fn names(lands: u32) -> String {
    NAMES.iter().filter(|(l, _)| lands & l != 0).map(|(_, n)| *n).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::{BANK, SPECIES};

    const GAME: &[&str] = &[
        "plains", "sunflower_plains", "snowy_plains", "ice_spikes", "desert", "swamp", "mangrove_swamp", "forest", "flower_forest", "birch_forest", "dark_forest", "pale_garden", "old_growth_birch_forest", "old_growth_pine_taiga",
        "old_growth_spruce_taiga", "taiga", "snowy_taiga", "savanna", "savanna_plateau", "windswept_hills", "windswept_gravelly_hills", "windswept_forest", "windswept_savanna", "jungle", "sparse_jungle", "bamboo_jungle", "badlands", "eroded_badlands",
        "wooded_badlands", "meadow", "cherry_grove", "grove", "snowy_slopes", "frozen_peaks", "jagged_peaks", "stony_peaks", "river", "frozen_river", "beach", "snowy_beach", "stony_shore", "frozen_ocean",
    ];

    /// The biomes of Wildlands that have a sky.
    fn wildlands() -> Vec<String> {
        let list = include_str!("../../wildlands/src/list.rs");
        let names = list.split("biome(\"").skip(1).map(|t| t.split('"').next().unwrap().to_string());
        names.filter(|n| !["caves", "grotto", "den", "gardens", "meadows", "vents", "kelp"].iter().any(|w| n.contains(w)) || n.contains("cactus") || n.contains("boulder")).collect()
    }

    #[test]
    fn every_land_has_animals() {
        let ours = wildlands();
        assert!(ours.len() > 70, "{}", ours.len());
        let mut poor = Vec::new();
        for b in GAME.iter().map(|b| b.to_string()).chain(ours) {
            let l = of(&b);
            let here: Vec<&str> = SPECIES.iter().filter(|s| s.lands & l != 0).map(|s| s.id).collect();
            let dry = SPECIES.iter().filter(|s| s.lands & l != 0 && !s.is(BANK)).count();
            println!("{b}: {here:?}");
            if here.len() < 4 || dry < 2 && l & RIVER == 0 {
                poor.push(format!("{b} has only {here:?}"));
            }
        }
        assert!(poor.is_empty(), "{poor:#?}");
    }

    #[test]
    fn nobody_is_where_it_does_not_belong() {
        let lives = |id: &str, b: &str| SPECIES.iter().find(|s| s.id == id).unwrap().lands & of(b) != 0;
        for (id, b, does) in [
            ("elephant", "minecraft:savanna", true),
            ("elephant", "minecraft:plains", false),
            ("penguin", "minecraft:snowy_plains", true),
            ("penguin", "minecraft:beach", false),
            ("bison", "minecraft:snowy_plains", false),
            ("bison", "wildlands:prairie", true),
            ("zebra", "wildlands:golden_savanna", true),
            ("zebra", "wildlands:grass_sea", true),
            ("squirrel", "wildlands:golden_savanna", false),
            ("tiger", "minecraft:bamboo_jungle", true),
            ("doe", "minecraft:sparse_jungle", false),
            ("coyote", "minecraft:wooded_badlands", true),
            ("squirrel", "minecraft:wooded_badlands", false),
            ("yak", "minecraft:jagged_peaks", true),
            ("lion", "minecraft:mushroom_fields", false),
        ] {
            assert_eq!(lives(id, b), does, "{id} in {b}");
        }
        assert_eq!(at("minecraft:river", "minecraft:savanna") & (RIVER | RIVER_HOT), RIVER_HOT);
        assert_eq!(title("wildlands:golden_savanna"), "Golden Savanna");
    }
}
