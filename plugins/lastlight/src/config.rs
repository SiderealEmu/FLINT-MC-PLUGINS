//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Lastlight. /lastlight reload reads this again, except for [world].

[world]
# The new land is made where nobody has been yet; chunks that exist stay as they are.
# The dragon's island and everything near it is always the game's own.
# Changes here need a server restart.
# false: only the gear and the blocks, in the End as it was.
new_end = true
# How many places there are: 2.0 is twice as many, 0.5 half as many, 0.0 none.
density = 1.0
# The same for each size.
small = 1.0
medium = 1.0
large = 1.0
colossal = 1.0
# Single places to leave out, by their ids: ["voidfarer", "rime_vault"]
without = []

[creatures]
# How many of the monsters in the new lands are the stronger kind (0.0 to 1.0).
elite_chance = 0.08
# Multiplies their health and damage.
strength = 1.0

[bosses]
# Multiplies the health and damage of bosses and champions.
strength = 1.0
# How much more health a boss has for each player beyond the first (0.5: half as much again).
health_per_player = 0.5
# In-game days until a beaten boss can be woken again. 0: at once.
return_days = 5.0
# Bosses wake only in the place they belong to. false: a seal works wherever it stands.
only_at_home = true
# Tell everyone when a boss falls.
announce = true

[players]
# Show the name of a land or a place when a player finds it for the first time. (With the
# Biome Titles plugin, that one shows the lands, by its own settings.)
titles = true
# Put places that somebody found on the maps, when the Maps plugin is there.
maps = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    pub new_end: bool,
    pub density: f64,
    pub small: f64,
    pub medium: f64,
    pub large: f64,
    pub colossal: f64,
    pub without: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Creatures {
    pub elite_chance: f64,
    pub strength: f64,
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
    pub titles: bool,
    pub maps: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub world: World,
    pub creatures: Creatures,
    pub bosses: Bosses,
    pub players: Players,
}

impl Default for World {
    fn default() -> World {
        World { new_end: true, density: 1.0, small: 1.0, medium: 1.0, large: 1.0, colossal: 1.0, without: Vec::new() }
    }
}

impl Default for Creatures {
    fn default() -> Creatures {
        Creatures { elite_chance: 0.08, strength: 1.0 }
    }
}

impl Default for Bosses {
    fn default() -> Bosses {
        Bosses { strength: 1.0, health_per_player: 0.5, return_days: 5.0, only_at_home: true, announce: true }
    }
}

impl Default for Players {
    fn default() -> Players {
        Players { titles: true, maps: true }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        let w = &c.world;
        if [w.density, w.small, w.medium, w.large, w.colossal].iter().any(|d| !(0.0..=4.0).contains(d)) {
            return Err("density and the sizes under [world] must be 0 to 4".into());
        }
        if let Some(odd) = w.without.iter().find(|id| !crate::list::PLACES.iter().any(|p| p.id == **id)) {
            return Err(format!("without: there is no place {odd}"));
        }
        if !(0.0..=1.0).contains(&c.creatures.elite_chance) {
            return Err("elite_chance must be 0 to 1".into());
        }
        if [c.creatures.strength, c.bosses.strength].iter().any(|s| !(0.1..=100.0).contains(s)) {
            return Err("strength must be 0.1 to 100".into());
        }
        if !(0.0..=10.0).contains(&c.bosses.health_per_player) {
            return Err("health_per_player must be 0 to 10".into());
        }
        if !(0.0..=10_000.0).contains(&c.bosses.return_days) {
            return Err("return_days must be 0 to 10000".into());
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
        for bad in ["[world]\ndensity = 9.0", "[world]\nwithout = [\"atlantis\"]", "[bosses]\nstrength = 0.0", "[creatures]\nelite_chance = 2.0", "[bosses]\nreturn_days = -1.0", "[world]\nhigh = true"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(Config::parse("[world]\nwithout = [\"waylight\"]").unwrap().world.without, ["waylight"]);
    }
}
