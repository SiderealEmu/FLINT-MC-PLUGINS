//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Fathoms. /fathoms reload reads this again, except for [world].

[world]
# Everything here is about land that is made from now on, and needs a server restart.
# The nine sea biomes. With the Wildlands plugin on the server this is set in the config of
# Wildlands (`fathoms`), because that decides which biome lies where.
biomes = true
# How many places there are under the sea: 2.0 is twice as many, 0.5 half as many, 0 none.
places = 1.0
# Single places to leave out, by their ids: ["lost_anchor", "whale_fall"]
without = []

[life]
# Animals and monsters of the sea around players. 2.0 is twice as many, 0 none.
animals = 1.0
monsters = 1.0

[bosses]
# Multiplies the health and damage of the bosses and the champion.
strength = 1.0
# How much more health a boss has for each player beyond the first (0.5: half as much again).
health_per_player = 0.5
# In-game days until a beaten boss can be called again. 0: at once.
return_days = 5.0
# A bell calls its boss only in the place it belongs to. false: wherever it hangs.
only_at_home = true
# Tell everyone when a boss falls.
announce = true

[players]
# How long the tank of the diving helmet lasts, in seconds. With the diving suit it is twice that.
air_seconds = 180
# Show a place's name when a player finds it for the first time.
titles = true
# Put places that somebody found on the maps, when the Maps plugin is there.
maps = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    pub biomes: bool,
    pub places: f64,
    pub without: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Life {
    pub animals: f64,
    pub monsters: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bosses {
    pub strength: f64,
    pub health_per_player: f64,
    pub return_days: f64,
    pub only_at_home: bool,
    pub announce: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Players {
    pub air_seconds: u32,
    pub titles: bool,
    pub maps: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub world: World,
    pub life: Life,
    pub bosses: Bosses,
    pub players: Players,
}

impl Default for World {
    fn default() -> World {
        World { biomes: true, places: 1.0, without: Vec::new() }
    }
}

impl Default for Life {
    fn default() -> Life {
        Life { animals: 1.0, monsters: 1.0 }
    }
}

impl Default for Bosses {
    fn default() -> Bosses {
        Bosses { strength: 1.0, health_per_player: 0.5, return_days: 5.0, only_at_home: true, announce: true }
    }
}

impl Default for Players {
    fn default() -> Players {
        Players { air_seconds: 180, titles: true, maps: true }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {e}"))?;
        let clean = |v: &mut f64, most: f64| *v = if v.is_finite() { v.clamp(0.0, most) } else { 1.0 };
        clean(&mut c.world.places, 4.0);
        clean(&mut c.life.animals, 5.0);
        clean(&mut c.life.monsters, 5.0);
        c.bosses.strength = if c.bosses.strength.is_finite() { c.bosses.strength.clamp(0.1, 10.0) } else { 1.0 };
        clean(&mut c.bosses.health_per_player, 5.0);
        clean(&mut c.bosses.return_days, 10_000.0);
        c.players.air_seconds = c.players.air_seconds.clamp(10, 86_400);
        if let Some(unknown) = c.world.without.iter().find(|id| crate::places::named(id).is_none()) {
            return Err(format!("config.toml: `without` names \"{unknown}\", and there is no such place"));
        }
        Ok(c)
    }

    /// Reads the file, and writes the default one when there is none.
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(FILE, DEFAULT).map_err(|e| format!("config.toml cannot be written: {e}"))?;
                Config::parse(DEFAULT)
            }
            Err(e) => Err(format!("config.toml cannot be read: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_file_says_the_defaults() {
        assert_eq!(format!("{:?}", Config::parse(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert_eq!(format!("{:?}", Config::parse("").unwrap()), format!("{:?}", Config::default()));
    }

    #[test]
    fn nonsense_is_refused_or_kept_in_bounds() {
        assert!(Config::parse("[life]\nsharks = 3").is_err());
        let c = Config::parse("[bosses]\nstrength = 0.0\n[life]\nmonsters = 99.0\n[players]\nair_seconds = 0").unwrap();
        assert_eq!((c.bosses.strength, c.life.monsters, c.players.air_seconds), (0.1, 5.0, 10));
    }
}
