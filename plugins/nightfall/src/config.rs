//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Nightfall. After a change: /plugins reload nightfall

# How much darker than the game's own a night without a moon gets, from 0 (all alike) to 1. It is how far one sees, the
# same for Java and Bedrock players; the brightest nights are the game's own.
contrast = 1.0
# How much of that is chance (clear or hazy air) and not the moon, from 0 to 1.
chance = 0.25

[red]
# How many of the full moons are red, from 0 (none) to 1 (each). There is a full moon every 8 days.
often = 0.5
# No red moon before this day of the world.
first_day = 5
# How many monsters there may be then, against the usual.
monsters = 1.7
# How much stronger they are: 1 is half as much health again, a third more damage and a little more speed.
# 0 leaves them as they are.
strength = 1.0
# Whether one can sleep through it. (Whoever has only begun the story of Saga always can.)
sleep = false
# A title as it rises.
tell = true
"#;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Red {
    pub often: f64,
    pub first_day: u64,
    pub monsters: f64,
    pub strength: f64,
    pub sleep: bool,
    pub tell: bool,
}

impl Default for Red {
    fn default() -> Red {
        Red { often: 0.5, first_day: 5, monsters: 1.7, strength: 1.0, sleep: false, tell: true }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub contrast: f64,
    pub chance: f64,
    pub red: Red,
}

impl Default for Config {
    fn default() -> Config {
        Config { contrast: 1.0, chance: 0.25, red: Red::default() }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))?;
        let within = |what: &str, v: f64, most: f64| if (0.0..=most).contains(&v) { Ok(()) } else { Err(format!("config.toml: {what} goes from 0 to {most}")) };
        within("contrast", c.contrast, 1.0)?;
        within("chance", c.chance, 1.0)?;
        within("often", c.red.often, 1.0)?;
        within("monsters", c.red.monsters, 10.0)?;
        within("strength", c.red.strength, 10.0)?;
        Ok(c)
    }

    /// Reads the file, or writes it if there is none yet.
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::parse(&text),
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
    fn the_file_says_the_defaults() {
        assert_eq!(Config::parse(DEFAULT).unwrap(), Config::default());
        assert!(Config::parse("contrst = 1").is_err() && Config::parse("contrast = 2").is_err() && Config::parse("[red]\noften = nan").is_err());
    }
}
