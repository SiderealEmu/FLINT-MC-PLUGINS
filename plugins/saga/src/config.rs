//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Saga. /saga reload reads this again.

[story]
# The story begins by itself for everyone who joins. false: it waits for /saga begin.
begins_by_itself = true
# More quests can lie in plugins/saga/quests as .toml files (see the README).

[village]
# Nobody but operators in creative mode can change the Hearth, and explosions leave it whole.
protected = true
# No monsters come up by themselves in it.
safe = true
# Its people fight monsters that come near it.
defended = true
# How far from the world spawn it is looked for, in blocks. It only ever goes into land that
# nobody has been in, so that nothing players built is in its way. Where all of this is
# explored, it goes further out. An operator can choose the spot: /saga hearth here.
nearest = 90
farthest = 520

[world]
# The land is calm for whoever has only begun the story, and grows more dangerous with each
# chapter: from the fifth on it is as usual, and later harder than that. Where players are
# together, the one who is least far counts. false: it is as usual for everyone.
grows = true

[places]
# A place of the story that is farther than this from the Hearth is built nearer, in land
# where nobody has been. 0: never build any.
farthest = 2600

[fights]
# Multiplies the health and damage of the story's own monsters.
strength = 1.0
# How many more of them there are for each player beyond the first (0.4: 40 in 100).
more_per_player = 0.4
# From the fourth chapter on, the Hushed come at night. 0: never, 1: as meant, 2: twice as often.
hushed_at_night = 1.0
"#;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct StoryPart {
    pub begins_by_itself: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Village {
    pub protected: bool,
    pub safe: bool,
    pub defended: bool,
    pub nearest: u32,
    pub farthest: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct WorldPart {
    pub grows: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct PlacesPart {
    pub farthest: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Fights {
    pub strength: f64,
    pub more_per_player: f64,
    pub hushed_at_night: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub story: StoryPart,
    pub village: Village,
    pub world: WorldPart,
    pub places: PlacesPart,
    pub fights: Fights,
}

impl Default for StoryPart {
    fn default() -> Self {
        StoryPart { begins_by_itself: true }
    }
}

impl Default for Village {
    fn default() -> Self {
        Village { protected: true, safe: true, defended: true, nearest: 90, farthest: 520 }
    }
}

impl Default for WorldPart {
    fn default() -> Self {
        WorldPart { grows: true }
    }
}

impl Default for PlacesPart {
    fn default() -> Self {
        PlacesPart { farthest: 2600 }
    }
}

impl Default for Fights {
    fn default() -> Self {
        Fights { strength: 1.0, more_per_player: 0.4, hushed_at_night: 1.0 }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if c.village.farthest < c.village.nearest || c.village.farthest > 20_000 {
            return Err("farthest under [village] must be 20000 at most, and not less than nearest".into());
        }
        if !(0.1..=20.0).contains(&c.fights.strength) {
            return Err("strength must be 0.1 to 20".into());
        }
        if !(0.0..=5.0).contains(&c.fights.more_per_player) || !(0.0..=10.0).contains(&c.fights.hushed_at_night) {
            return Err("more_per_player must be 0 to 5, and hushed_at_night 0 to 10".into());
        }
        Ok(c)
    }

    /// Reads the file; writes it first if there is none.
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
        assert_eq!(Config::parse(DEFAULT).unwrap(), Config::default());
    }

    #[test]
    fn mistakes_are_told() {
        for bad in ["[village]\nnearest = 900", "[fights]\nstrength = 0.0", "[fights]\nmore = 1", "[places]\nfarthest = -1"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
    }
}
