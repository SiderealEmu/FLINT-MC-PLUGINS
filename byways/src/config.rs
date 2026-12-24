//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Byways. /byways reload reads this again.

# How many minutes on the road there are between two encounters, at least and at most. Only time
# in which a player really travels counts: not what they spend at home, in a menu or standing about.
least_minutes = 5.0
most_minutes = 11.0

# No encounter begins nearer than this to where a player wakes up after dying (their bed).
from_home = 72.0

# How likely it is, 0.0 to 1.0, that somebody waits at a place that has an encounter of its own,
# such as a ghost ship, an inn or a village. Those one has met already come more rarely.
at_places = 0.5

# Encounters that end in a fight with robbers or beasts.
fights = true
# How strong those are: 2.0 is twice the health and damage.
strength = 1.0

# The pickpocket. He never keeps what he takes: it always comes back.
pickpocket = true

# Encounters this server does not want, by their names (/byways list), such as ["scarecrow", "double"].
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
    fn the_file_says_what_the_defaults_are() {
        assert_eq!(format!("{:?}", Config::read(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(Config::read("nonsense = 1").is_err());
        assert_eq!(Config::read("least_minutes = 20.0\nmost_minutes = 3.0").unwrap().most_minutes, 20.0);
    }
}
