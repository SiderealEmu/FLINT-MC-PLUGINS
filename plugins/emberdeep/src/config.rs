//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Emberdeep. /emberdeep reload reads this again, except for [world].

[world]
# The new land is made where nobody has been yet; chunks that exist stay as they are.
# Changes here need a server restart.
# false: only the monsters, bosses and gear, in the Nether as it was.
new_nether = true
# true: 192 blocks high instead of 128. Bedrock games show nothing above 128, so leave
# this off when Bedrock players visit.
tall = false

[monsters]
# How many of the monsters in the new biomes are the stronger kind (0.0 to 1.0).
elite_chance = 0.08
# Multiplies their health and damage.
strength = 1.0

[bosses]
# Multiplies their health and damage.
strength = 1.0
# How much more health for each player beyond the first (0.5: half as much again).
health_per_player = 0.5
# Tell everyone when a boss falls.
announce = true

[players]
# Show a biome's name when a player finds it for the first time (with the Biome Titles
# plugin, that one shows them, by its own settings).
biome_titles = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    pub new_nether: bool,
    pub tall: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Monsters {
    pub elite_chance: f64,
    pub strength: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bosses {
    pub strength: f64,
    pub health_per_player: f64,
    pub announce: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Players {
    pub biome_titles: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub world: World,
    pub monsters: Monsters,
    pub bosses: Bosses,
    pub players: Players,
}

impl Default for World {
    fn default() -> World {
        World { new_nether: true, tall: false }
    }
}

impl Default for Monsters {
    fn default() -> Monsters {
        Monsters { elite_chance: 0.08, strength: 1.0 }
    }
}

impl Default for Bosses {
    fn default() -> Bosses {
        Bosses { strength: 1.0, health_per_player: 0.5, announce: true }
    }
}

impl Default for Players {
    fn default() -> Players {
        Players { biome_titles: true }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if !(0.0..=1.0).contains(&c.monsters.elite_chance) {
            return Err("elite_chance must be 0.0 to 1.0".into());
        }
        if [c.monsters.strength, c.bosses.strength].iter().any(|s| !(0.1..=100.0).contains(s)) {
            return Err("strength must be 0.1 to 100".into());
        }
        if !(0.0..=10.0).contains(&c.bosses.health_per_player) {
            return Err("health_per_player must be 0 to 10".into());
        }
        Ok(c)
    }

    /// Read the file; write it first if there is none.
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::parse(&text).map_err(|e| format!("config.toml: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(FILE, DEFAULT).map_err(|e| format!("config.toml cannot be written: {e}"))?;
                Ok(Config::default())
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
    }

    #[test]
    fn mistakes_are_told() {
        for bad in ["[monsters]\nelite_chance = 2.0", "[bosses]\nstrength = 0.0", "[bosses]\nhealth_per_player = -1.0", "[world]\nhigh = true"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
        assert!(Config::parse("[world]\ntall = true").unwrap().world.tall);
    }
}
