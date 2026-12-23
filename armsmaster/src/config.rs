//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is
//! missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Armsmaster. /armsmaster reload reads this again.

[blows]
# Blows also strike the monsters beside the one that was aimed at, and as far as the weapon is long.
sweeping = true
# Multiplies what blows do to the others, and what special moves do.
strength = 1.0
# Three blows in a row, the third one stronger.
combos = true
# Special moves (use the weapon).
specials = true
# Sweeping blows and special moves strike players too.
players = false

[roll]
# Sneak twice quickly to roll.
enabled = true
# About how many blocks far.
distance = 4.0
# Seconds until the next one.
rest = 1.2
# Ticks (20 a second) in which nobody can hurt who rolls.
safe = 9

[looks]
# Animations of the body. Bedrock players see them, and Java players with the companion mod.
animations = true
# Large weapons are carried over the shoulder or in both hands.
stances = true
# The trail of a blow.
trails = true

[loot]
# Multiplies the chance that a boss leaves a weapon. (Chests are fixed when the server starts.)
bosses = 1.0
# Multiplies how often chests hold one. Counts from the next start.
chests = 1.0
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Blows {
    pub sweeping: bool,
    pub strength: f32,
    pub combos: bool,
    pub specials: bool,
    pub players: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Roll {
    pub enabled: bool,
    pub distance: f64,
    pub rest: f64,
    pub safe: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Looks {
    pub animations: bool,
    pub stances: bool,
    pub trails: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Loot {
    pub bosses: f64,
    pub chests: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub blows: Blows,
    pub roll: Roll,
    pub looks: Looks,
    pub loot: Loot,
}

impl Default for Blows {
    fn default() -> Blows {
        Blows { sweeping: true, strength: 1.0, combos: true, specials: true, players: false }
    }
}

impl Default for Roll {
    fn default() -> Roll {
        Roll { enabled: true, distance: 4.0, rest: 1.2, safe: 9 }
    }
}

impl Default for Looks {
    fn default() -> Looks {
        Looks { animations: true, stances: true, trails: true }
    }
}

impl Default for Loot {
    fn default() -> Loot {
        Loot { bosses: 1.0, chests: 1.0 }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))?;
        let fits = |what: &str, v: f64, lo: f64, hi: f64| if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("config.toml: {what} must be {lo} to {hi}, not {v}")) };
        fits("blows.strength", c.blows.strength as f64, 0.0, 20.0)?;
        fits("roll.distance", c.roll.distance, 1.0, 10.0)?;
        fits("roll.rest", c.roll.rest, 0.0, 60.0)?;
        fits("roll.safe", c.roll.safe as f64, 0.0, 40.0)?;
        fits("loot.bosses", c.loot.bosses, 0.0, 100.0)?;
        fits("loot.chests", c.loot.chests, 0.0, 100.0)?;
        Ok(c)
    }

    /// Read the file, or write it if there is none yet.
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
    fn the_file_says_the_defaults() {
        assert_eq!(format!("{:?}", Config::parse(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(Config::parse("[roll]\ndistance = 40.0").unwrap_err().contains("roll.distance"));
        assert!(Config::parse("[rolls]").is_err());
    }
}
