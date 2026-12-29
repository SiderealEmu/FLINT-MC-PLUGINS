//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Relish. Read when the plugin starts.

# Our own pictures for the game's food. false: the food looks as it always did.
pictures = true
# Under the name of every food: how much hunger and saturation it gives. Food of other plugins too.
lines = true
# On the hunger bar and the hearts: your saturation, and what the food in your hand would fill and heal.
# Each player can switch this off for themselves with /relish off.
bars = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub pictures: bool,
    pub lines: bool,
    pub bars: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { pictures: true, lines: true, bars: true }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))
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
        assert_eq!(format!("{:?}", Config::parse(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(Config::parse("bar = true").is_err());
    }
}
