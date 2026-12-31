//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Byways configuration. Run /byways reload after editing.

# Minimum and maximum minutes of active travel between road encounters.
# Only time spent actually moving counts—standing still, being near home, or sitting in menus won't tick the timer.
least_minutes = 5.0
most_minutes = 11.0

# Minimum distance (in blocks) from a player's respawn point before encounters can spawn.
from_home = 72.0

# Chance (0.0 to 1.0) of triggering a location-specific encounter at places like
# ghost ships, inns, or villages. Encounters a player has already seen appear less often.
at_places = 0.5

# Allow encounters that can lead to combat with bandits or creatures.
fights = true
# Health and damage multiplier for encounter enemies (2.0 = twice as strong).
strength = 1.0

# Allow the pickpocket encounter. Stolen items are always returned if the player disconnects or dies.
pickpocket = true

# Encounter IDs to disable (see /byways list), e.g. ["scarecrow", "double"].
without = []
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub least_minutes: f64,
    pub most_minutes: f64,
    pub from_home: f64,
    pub at_places: f64,
    pub fights: bool,
    pub strength: f64,
    pub pickpocket: bool,
    pub without: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        Config { least_minutes: 5.0, most_minutes: 11.0, from_home: 72.0, at_places: 0.5, fights: true, strength: 1.0, pickpocket: true, without: Vec::new() }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {e}"))?;
        c.least_minutes = c.least_minutes.clamp(0.1, 600.0);
        c.most_minutes = c.most_minutes.clamp(c.least_minutes, 600.0);
        c.at_places = c.at_places.clamp(0.0, 1.0);
        c.strength = c.strength.clamp(0.1, 10.0);
        Ok(c)
    }

    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::read(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(FILE, DEFAULT).map_err(|e| format!("Could not write config.toml: {e}"))?;
                Ok(Config::default())
            }
            Err(e) => Err(format!("Could not read config.toml: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_what_the_defaults_are() {
        assert_eq!(format!("{:?}", Config::read(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(Config::read("nonsense = 1").is_err());
        assert_eq!(Config::read("least_minutes = 20.0\nmost_minutes = 3.0").unwrap().most_minutes, 20.0);
    }
}
