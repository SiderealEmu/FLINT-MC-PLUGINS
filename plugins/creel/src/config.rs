//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is
//! missing from it keeps its default.

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Creel. /fish reload reads this again.

[fight]
# Whether strong fish have to be fought. Without it every bite is a catch, as in the game.
on = true
# Multiplies how strong they are: 0.5 is easy, 1.5 hard.
strength = 1.0

[bites]
# Multiplies how long it takes until a fish comes. Lure, rain and the like count besides.
wait = 1.0
# How much sooner they come to bait: 0.25 is a quarter of the time less.
bait = 0.25
# The chance of something else on the hook of a fish that was fought for, such as treasure.
treasure = 0.06

[bait]
# The chance that a worm turns up when somebody digs in dirt, and how many times that in the rain.
worms = 0.06
rain = 2.5

[records]
# Tell everybody when somebody beats a record of the server.
announce = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FightRules {
    pub on: bool,
    pub strength: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bites {
    pub wait: f64,
    pub bait: f64,
    pub treasure: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Worms {
    pub worms: f64,
    pub rain: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecordRules {
    pub announce: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub fight: FightRules,
    pub bites: Bites,
    pub bait: Worms,
    pub records: RecordRules,
}

impl Default for FightRules {
    fn default() -> Self {
        FightRules { on: true, strength: 1.0 }
    }
}
impl Default for Bites {
    fn default() -> Self {
        Bites { wait: 1.0, bait: 0.25, treasure: 0.06 }
    }
}
impl Default for Worms {
    fn default() -> Self {
        Worms { worms: 0.06, rain: 2.5 }
    }
}
impl Default for RecordRules {
    fn default() -> Self {
        RecordRules { announce: true }
    }
}

fn parse(text: &str) -> Result<Config, toml::de::Error> {
    toml::from_str(text)
}

impl Config {
    pub fn load() -> Result<Config, String> {
        parse(&flint_plugin::config_text(DEFAULT)).map_err(|e| format!("config.toml: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_the_defaults() {
        assert_eq!(format!("{:?}", parse(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(parse("[fight]\nstrenght = 1.0").is_err());
    }
}
