//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Landmarks. /landmarks reload reads this again, except for [world].

[world]
# Places are made in land where nobody has been yet; chunks that exist stay as they are.
# Changes here need a server restart.
# How many there are: 2.0 is twice as many, 0.5 half as many.
density = 1.0
# The same for each size. The bigger a place is, the farther it is to the next of its size:
# never less than 80 blocks for small ones, 225 for medium, 430 for large, 900 for colossal,
# and mostly half as much again or more. (A Flint server from before 2026-12-23: 400 for all but the small ones.)
small = 1.0
medium = 1.0
large = 1.0
colossal = 1.0
# Leave whole kinds out, or say how many there are of each (0 is none).
# wayside: camps, wells, cabins, stones and other small things
wayside = 1.0
# land: castles, towers, inns, and the colossal ones
land = 1.0
sea = 1.0
sky = 1.0
under = 1.0
# Single places to leave out, by their ids: ["windmill", "hedge_maze"]
without = []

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
# Show a place's name when a player finds it for the first time.
titles = true
# Put places that somebody found on the maps, when the Maps plugin is there.
maps = true

[moving]
# Some places have parts that move when another plugin is there to move them. false: they
# stand still, as they do without that plugin.
# The Create plugin: clocks, mills, the wheel and the roundabout of the fairground.
create = true
# The Skywright plugin: airships fly their rounds. Whoever takes the helm of one has her.
skywright = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    pub density: f64,
    pub small: f64,
    pub medium: f64,
    pub large: f64,
    pub colossal: f64,
    pub wayside: f64,
    pub land: f64,
    pub sea: f64,
    pub sky: f64,
    pub under: f64,
    pub without: Vec<String>,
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

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Moving {
    pub create: bool,
    pub skywright: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub world: World,
    pub bosses: Bosses,
    pub players: Players,
    pub moving: Moving,
}

impl Default for World {
    fn default() -> World {
        World { density: 1.0, small: 1.0, medium: 1.0, large: 1.0, colossal: 1.0, wayside: 1.0, land: 1.0, sea: 1.0, sky: 1.0, under: 1.0, without: Vec::new() }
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

impl Default for Moving {
    fn default() -> Moving {
        Moving { create: true, skywright: true }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        let w = &c.world;
        if [w.density, w.small, w.medium, w.large, w.colossal, w.wayside, w.land, w.sea, w.sky, w.under].iter().any(|d| !(0.0..=4.0).contains(d)) {
            return Err("density, the sizes and the kinds under [world] must be 0 to 4".into());
        }
        if let Some(odd) = w.without.iter().find(|id| !crate::list::PLACES.iter().any(|p| p.id == **id)) {
            return Err(format!("without: there is no place {odd}"));
        }
        if !(0.1..=100.0).contains(&c.bosses.strength) {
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
        for bad in ["[world]\ndensity = 9.0", "[world]\nwithout = [\"atlantis\"]", "[bosses]\nstrength = 0.0", "[bosses]\nreturn_days = -1.0", "[world]\nhigh = true"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(Config::parse("[world]\nwithout = [\"windmill\"]").unwrap().world.without, ["windmill"]);
    }
}
