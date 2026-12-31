//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is
//! missing from it keeps its default.

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Regalia. /regalia reload reads this again.

[learning]
# Multiplies the levels that learning something takes.
levels = 1.0
# Everything is open from the start, without the four circles. It still takes levels.
all_circles = false

[essences]
# The chance that a monster slain by a player leaves one.
monsters = 0.35
# Multiplies how often the game's own chests hold some. Counts from the next start.
chests = 1.0
# A foe with at least this many half hearts is a great one: it leaves several, and opens the later circles.
great = 100

[powers]
# Multiplies the harm that spells and the Briar Set do.
strength = 1.0
# The Shade Set and the Briar Set work against players too.
players = false
# The sets and talismans rest in these worlds: ["minecraft:the_end"].
not_in = []
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Learning {
    pub levels: f64,
    pub all_circles: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Essences {
    pub monsters: f64,
    pub chests: f32,
    pub great: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Powers {
    pub strength: f32,
    pub players: bool,
    pub not_in: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub learning: Learning,
    pub essences: Essences,
    pub powers: Powers,
}

impl Default for Learning {
    fn default() -> Learning {
        Learning { levels: 1.0, all_circles: false }
    }
}

impl Default for Essences {
    fn default() -> Essences {
        Essences { monsters: 0.35, chests: 1.0, great: 100.0 }
    }
}

impl Default for Powers {
    fn default() -> Powers {
        Powers { strength: 1.0, players: false, not_in: Vec::new() }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    toml::from_str(text).map_err(|e| e.message().to_string())
}

impl Config {
    pub fn load() -> Result<Config, String> {
        parse(&flint_plugin::config_text(DEFAULT)).map_err(|e| format!("config.toml: {e}"))
    }

    /// The levels something takes here.
    pub fn levels(&self, usual: i32) -> i32 {
        (usual as f64 * self.learning.levels).round().max(0.0) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_the_defaults() {
        assert_eq!(format!("{:?}", parse(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(parse("[powers]\nstrenght = 1.0").is_err());
    }
}
