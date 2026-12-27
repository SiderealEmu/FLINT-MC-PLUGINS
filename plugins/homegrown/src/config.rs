//! The server owner's settings (`plugins/homegrown/config.toml`).

use serde::Deserialize;

const FILE: &str = "config.toml";

pub const DEFAULT: &str = r#"# Homegrown: farming with more to it.
#
# Change something here, then: /plugins reload homegrown

# Crops grow only in their seasons. (Needs a plugin that makes seasons, such as Seasons. Without
# one, what grows where goes by whether the land is hot, mild or cold.)
seasons = true
# Whether that is so for the game's own crops too: wheat, carrots, melons...
game_crops = true
# Frost and hail kill tomatoes and other tender crops under the open sky. With false they only rest.
frost_kills = true
# The same crop again and again tires the soil: it grows more slowly and gives less.
tired_soil = true
# How fast the plugin's own crops grow: 1.0 as they are meant to, 0.5 half as fast. At most 1.0.
speed = 1.0
# How often short grass gives seeds of the new crops, 0 to 1.
grass_seeds = 0.07
# Wandering traders sell seeds of the new crops.
trader_seeds = true
# How many blocks of air a greenhouse may have.
greenhouse_size = 6000
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub seasons: bool,
    pub game_crops: bool,
    pub frost_kills: bool,
    pub tired_soil: bool,
    pub speed: f32,
    pub grass_seeds: f32,
    pub trader_seeds: bool,
    pub greenhouse_size: usize,
}

impl Default for Config {
    fn default() -> Config {
        Config { seasons: true, game_crops: true, frost_kills: true, tired_soil: true, speed: 1.0, grass_seeds: 0.07, trader_seeds: true, greenhouse_size: 6000 }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {e}"))?;
        c.speed = c.speed.clamp(0.0, 1.0);
        c.greenhouse_size = c.greenhouse_size.min(50_000);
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
    fn the_default_file_says_the_defaults() {
        assert_eq!(Config::read(DEFAULT).unwrap(), Config::default());
        assert!(Config::read("sped = 1.0").is_err());
        assert_eq!(Config::read("speed = 3.0").unwrap().speed, 1.0);
    }
}
