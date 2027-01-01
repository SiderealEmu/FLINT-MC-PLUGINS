//! The server owner's settings (`plugins/tempest/config.toml`).

use crate::storms::Kind;
use serde::Deserialize;

pub const DEFAULT: &str = r#"# Tempest: weather that is somewhere, and that one feels.
#
# Change something here, then: /plugins reload tempest

# About every so many minutes a new storm (or a fog, a heat wave, a calm) forms near players.
minutes_between = 9
# Kinds that never come by themselves: drizzle, rain, downpour, thunderstorm, fog, hail, blizzard,
# sandstorm, heat, windstorm, tornado, calm
never = []

# Fog and coloured air (in a sandstorm, a blizzard, a fog, below a volcano).
fog = true
# Say above the hotbar when something worse than rain begins.
tell = true
# Show storms on the maps, when the Maps plugin is there.
maps = true
# Single leaves that fly off the trees near players in strong wind.
leaves = true

# What the weather does to players and things.
[feel]
wind_pushes = true     # gusts shove players, dropped items and empty boats
blizzards_freeze = true  # unless one wears leather, stands by a fire or under a roof
hail_hurts = true      # in the open, without a helmet
heat_tires = true      # one gets hungry sooner in the sun
lightning_seeks = true # lightning goes for what is highest
rain_grows = true      # crops grow a little faster in the rain
snow_piles = true      # a blizzard leaves deep snow, which melts later

[tornado]
# What it tears up: "all", "nature" (plants, leaves, wood that grew, earth) or "nothing".
# The game rule mob_griefing keeps it from tearing up anything, too.
tears = "all"
# Blocks harder than this stay (wood is 2, stone bricks 1.5, iron 5). Chests and all else that
# holds something always stay.
hardest = 2.5
# How wide its foot is, in blocks from the middle.
foot = 9
# Whether it lifts players and mobs.
throws = true
# It never tears anything up within so many blocks of the world's spawn.
spare_spawn = 48
# Nor in these places: { x = 100, z = -200, radius = 64 }
spare = []
"#;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Tears {
    All,
    Nature,
    Nothing,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spare {
    pub x: f64,
    pub z: f64,
    pub radius: f64,
}

impl Spare {
    /// As plugins say it: `minecraft:overworld <x> <z> <radius>`. Nothing for other dimensions, which have no tornadoes.
    pub fn read(line: &str) -> Option<Spare> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (["minecraft:overworld", x, z, radius] | [x, z, radius]) = words[..] else { return None };
        let n = |w: &str| w.parse::<f64>().ok().filter(|n| n.is_finite());
        Some(Spare { x: n(x)?, z: n(z)?, radius: n(radius)? })
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Feel {
    pub wind_pushes: bool,
    pub blizzards_freeze: bool,
    pub hail_hurts: bool,
    pub heat_tires: bool,
    pub lightning_seeks: bool,
    pub rain_grows: bool,
    pub snow_piles: bool,
}

impl Default for Feel {
    fn default() -> Feel {
        Feel { wind_pushes: true, blizzards_freeze: true, hail_hurts: true, heat_tires: true, lightning_seeks: true, rain_grows: true, snow_piles: true }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Tornado {
    pub tears: Tears,
    pub hardest: f32,
    pub foot: f64,
    pub throws: bool,
    pub spare_spawn: f64,
    pub spare: Vec<Spare>,
}

impl Default for Tornado {
    fn default() -> Tornado {
        Tornado { tears: Tears::All, hardest: 2.5, foot: 9.0, throws: true, spare_spawn: 48.0, spare: Vec::new() }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub minutes_between: f64,
    pub never: Vec<Kind>,
    pub fog: bool,
    pub tell: bool,
    pub maps: bool,
    pub leaves: bool,
    pub feel: Feel,
    pub tornado: Tornado,
}

impl Default for Config {
    fn default() -> Config {
        Config { minutes_between: 9.0, never: Vec::new(), fog: true, tell: true, maps: true, leaves: true, feel: Feel::default(), tornado: Tornado::default() }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    if !(0.5..=1000.0).contains(&c.minutes_between) {
        return Err(format!("minutes_between: {} is not between 0.5 and 1000", c.minutes_between));
    }
    if !(2.0..=24.0).contains(&c.tornado.foot) {
        return Err(format!("tornado.foot: {} is not between 2 and 24", c.tornado.foot));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        assert_eq!(parse(DEFAULT).unwrap(), Config::default());
        assert!(parse("minutes_between = 0").is_err() && parse("nevr = []").is_err() && parse("never = [\"frogs\"]").is_err());
        assert_eq!(parse("never = [\"tornado\"]\n[tornado]\ntears = \"nature\"").unwrap().tornado.tears, Tears::Nature);
    }

    #[test]
    fn places_of_other_plugins_are_read() {
        assert_eq!(Spare::read("minecraft:overworld 100 -20 64"), Some(Spare { x: 100.0, z: -20.0, radius: 64.0 }));
        assert_eq!(Spare::read("5 6 7"), Some(Spare { x: 5.0, z: 6.0, radius: 7.0 }));
        assert!(Spare::read("minecraft:the_nether 1 2 3").is_none() && Spare::read("").is_none() && Spare::read("a b c").is_none());
    }
}
