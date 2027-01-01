//! What kind of water a hook lies in, and what the sky is like over it. Biomes are known by what they
//! are called, so those of other plugins and data packs count too.

pub const RIVER: u8 = 1;
pub const LAKE: u8 = 2;
pub const SWAMP: u8 = 4;
pub const COAST: u8 = 8;
pub const DEEP: u8 = 16;
pub const CAVE: u8 = 32;
pub const END: u8 = 64;

pub const COLD: u8 = 1;
pub const MILD: u8 = 2;
pub const HOT: u8 = 4;
pub const ANY: u8 = 7;

/// Seasons, one bit each. A fish with none of them set does not mind.
pub const SPRING: u8 = 1;
pub const SUMMER: u8 = 2;
pub const AUTUMN: u8 = 4;
pub const WINTER: u8 = 8;

const DEEPS: &[&str] = &["deep_ocean", "deep_cold", "deep_frozen", "deep_lukewarm", "deep_warm", "abyssal", "frost_deep", "lantern_deep", "smoker", "whalefall", "thermal_vents", "void_reef"];
const COASTS: &[&str] = &[
    "ocean", "beach", "shore", "reef", "kelp", "shoals", "seagrass", "coral", "sargasso", "drowned_wood", "tropical_isle", "volcanic_isle", "floating_isles", "mushroom_fields", "salt_flats", "chalk_cliffs",
];
const CAVES: &[&str] = &["cave", "deep_dark", "grotto", "spider_den"];
const SWAMPS: &[&str] = &["swamp", "marsh", "bog", "fen", "bayou", "mudflats", "mire"];

const COLDS: &[&str] = &[
    "snow", "frozen", "ice", "icy", "frost", "cold", "taiga", "grove", "jagged_peaks", "glacier", "glacial", "tundra", "polar", "winter", "arctic", "boreal", "alpine", "pinewood", "steppe",
];
const HOTS: &[&str] = &[
    "desert", "savanna", "jungle", "badlands", "mesa", "mangrove", "warm", "dune", "oasis", "volcan", "tropic", "ember", "ashen", "palm", "bayou", "rainforest", "coral", "scorched", "basalt", "cactus", "thermal",
];
/// Their names say something else than they are.
const MILDS: &[&str] = &["cherry_grove", "olive_grove", "golden_grove", "lukewarm"];

fn named(name: &str, words: &[&str]) -> bool {
    words.iter().any(|w| name.contains(w))
}

/// Where a hook lies and when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    /// One of [`RIVER`] to [`END`].
    pub water: u8,
    /// One of [`COLD`], [`MILD`], [`HOT`].
    pub climate: u8,
    /// The biome's name without its plugin.
    pub land: String,
    /// The time of day in ticks, 0 in the morning.
    pub time: u32,
    pub rain: bool,
    pub thunder: bool,
    /// The day of the moon, 0 when it is full.
    pub moon: u8,
    /// The season, one of [`SPRING`] to [`WINTER`], 0 where there are none.
    pub season: u8,
    /// Wide and deep enough for more than small fish.
    pub open: bool,
}

impl Spot {
    /// `roofed`: no daylight reaches it. `y`: how high it lies.
    pub fn new(dimension: &str, biome: &str, y: i32, roofed: bool) -> Spot {
        let land = biome.split_once(':').map_or(biome, |b| b.1).to_string();
        let water = match () {
            _ if dimension.contains("end") => END,
            _ if named(&land, CAVES) || roofed && y < 50 => CAVE,
            _ if named(&land, DEEPS) => DEEP,
            _ if land.contains("river") => RIVER,
            _ if named(&land, SWAMPS) => SWAMP,
            _ if named(&land, COASTS) => COAST,
            _ => LAKE,
        };
        let climate = match () {
            // (The deep sea gets no warmer than that, and a mangrove is no grove.)
            _ if named(&land, &["deep_lukewarm", "mangrove"]) => HOT,
            _ if named(&land, MILDS) => MILD,
            _ if named(&land, COLDS) => COLD,
            _ if named(&land, HOTS) => HOT,
            _ => MILD,
        };
        Spot { water, climate, land, ..Spot::default() }
    }

    pub fn is_night(&self) -> bool {
        (13_000..23_000).contains(&self.time)
    }
    /// Around sunrise and sunset.
    pub fn is_twilight(&self) -> bool {
        self.time < 1_500 || self.time >= 22_500 || (11_500..13_500).contains(&self.time)
    }

    /// The water in words: `a cold river`.
    pub fn title(&self) -> String {
        let water = water_name(self.water);
        match self.water {
            CAVE | END => water.to_string(),
            _ => format!("{} {}", climate_name(self.climate), water.to_lowercase()),
        }
    }
}

pub fn water_name(water: u8) -> &'static str {
    match water {
        RIVER => "River",
        LAKE => "Lake",
        SWAMP => "Swamp",
        COAST => "Coast",
        DEEP => "Deep Sea",
        CAVE => "Cave",
        _ => "The End",
    }
}

pub fn climate_name(climate: u8) -> &'static str {
    match climate {
        COLD => "Cold",
        HOT => "Warm",
        _ => "Mild",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waters_are_what_one_expects() {
        let at = |biome: &str| {
            let s = Spot::new("minecraft:overworld", biome, 62, false);
            (s.water, s.climate)
        };
        for (biome, is) in [
            ("minecraft:river", (RIVER, MILD)),
            ("minecraft:frozen_river", (RIVER, COLD)),
            ("minecraft:plains", (LAKE, MILD)),
            ("minecraft:cherry_grove", (LAKE, MILD)),
            ("minecraft:snowy_taiga", (LAKE, COLD)),
            ("minecraft:jungle", (LAKE, HOT)),
            ("minecraft:desert", (LAKE, HOT)),
            ("minecraft:swamp", (SWAMP, MILD)),
            ("minecraft:mangrove_swamp", (SWAMP, HOT)),
            ("minecraft:ocean", (COAST, MILD)),
            ("minecraft:lukewarm_ocean", (COAST, MILD)),
            ("minecraft:warm_ocean", (COAST, HOT)),
            ("minecraft:cold_ocean", (COAST, COLD)),
            ("minecraft:deep_ocean", (DEEP, MILD)),
            ("minecraft:deep_frozen_ocean", (DEEP, COLD)),
            ("minecraft:beach", (COAST, MILD)),
            ("minecraft:deep_dark", (CAVE, MILD)),
            ("minecraft:lush_caves", (CAVE, MILD)),
            ("fathoms:abyssal_plain", (DEEP, MILD)),
            ("fathoms:frost_deep", (DEEP, COLD)),
            ("fathoms:sargasso_sea", (COAST, MILD)),
            ("wildlands:dune_sea", (LAKE, HOT)),
            ("wildlands:willow_bayou", (SWAMP, HOT)),
            ("wildlands:ember_caves", (CAVE, HOT)),
        ] {
            assert_eq!(at(biome), is, "{biome}");
        }
        assert_eq!(Spot::new("minecraft:overworld", "minecraft:plains", 20, true).water, CAVE);
        assert_eq!(Spot::new("minecraft:the_end", "minecraft:end_highlands", 60, false).water, END);
        assert_eq!(Spot::new("minecraft:overworld", "minecraft:snowy_plains", 62, false).title(), "Cold lake");
    }

    #[test]
    fn the_day_has_its_hours() {
        let at = |time| Spot { time, ..Spot::default() };
        assert!(at(18_000).is_night() && !at(6_000).is_night());
        assert!(at(23_500).is_twilight() && at(500).is_twilight() && at(12_500).is_twilight() && !at(6_000).is_twilight() && !at(18_000).is_twilight());
    }
}
