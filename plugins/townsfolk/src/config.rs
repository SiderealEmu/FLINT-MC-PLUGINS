//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;
use std::collections::BTreeMap;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Townsfolk. /townsfolk reload reads this again, except for [villages].

[villages]
# Villages are made in land where nobody has been yet; chunks that exist stay as they are.
# Changes here need a server restart.
# How many there are: 2.0 is twice as many, 0.5 half as many.
density = 1.0
# How often each size is picked: a hamlet has a few houses, a city about sixty and a wide square.
hamlet = 1.0
village = 1.0
town = 1.0
city = 1.0
# The game's own villages in between: 0.0 is none, 1.0 as many as of one of the kinds here.
vanilla = 0.0
# Villages that float on the sea, and villages below the ground.
afloat = true
below = true
# Pillager outposts in the look of the land they stand in, in place of the game's one tower.
outposts = true

# How often single kinds are picked: 0.0 leaves one out, 2.0 is twice as often.
# [kinds]
# sunmarket = 2.0
# capholm = 0.0

[people]
# People have names.
names = true
# They say something now and then when a player is near.
talk = true
# They sell things of their own village besides the usual ones.
goods = true

# They go home in a storm and under a red moon (of the plugins Tempest and Nightfall), and stay there until it is over.
shelter = true

[players]
# Show a village's name when a player walks into it.
titles = true
# Put villages that somebody found on the maps, when the Maps plugin is there.
maps = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Villages {
    pub density: f64,
    pub hamlet: f64,
    pub village: f64,
    pub town: f64,
    pub city: f64,
    pub vanilla: f64,
    pub afloat: bool,
    pub below: bool,
    pub outposts: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct People {
    pub names: bool,
    pub talk: bool,
    pub goods: bool,
    pub shelter: bool,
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
    pub villages: Villages,
    pub kinds: BTreeMap<String, f64>,
    pub people: People,
    pub players: Players,
}

impl Default for Villages {
    fn default() -> Villages {
        Villages { density: 1.0, hamlet: 1.0, village: 1.0, town: 1.0, city: 1.0, vanilla: 0.0, afloat: true, below: true, outposts: true }
    }
}

impl Default for People {
    fn default() -> People {
        People { names: true, talk: true, goods: true, shelter: true }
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
        let v = &c.villages;
        if !(0.05..=4.0).contains(&v.density) {
            return Err("density must be 0.05 to 4".into());
        }
        if [v.hamlet, v.village, v.town, v.city, v.vanilla].iter().chain(c.kinds.values()).any(|d| !(0.0..=10.0).contains(d)) {
            return Err("sizes, vanilla and kinds must be 0 to 10".into());
        }
        if let Some(odd) = c.kinds.keys().find(|id| crate::towns::named(id).is_none()) {
            return Err(format!("kinds: there is no {odd}"));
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
        for bad in ["[villages]\ndensity = 9.0", "[villages]\ncity = -1.0", "[kinds]\natlantis = 1.0", "[people]\nloud = true"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(Config::parse("[kinds]\ncapholm = 0.0").unwrap().kinds["capholm"], 0.0);
    }
}
