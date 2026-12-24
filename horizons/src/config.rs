//! The server owner's settings: `plugins/horizons/config.toml`.

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Horizons settings. Restart the server to apply them.

# How far away players with Distant Horizons see land, in chunks (32 to 1024). The farther
# away land is, the coarser it is made and sent.
distance = 128
# The most each player is sent, in kilobytes a second. (Less for players with a slow connection.)
kilobytes_per_second = 8000
"#;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub distance: i32,
    pub kilobytes_per_second: i32,
}

impl Default for Config {
    fn default() -> Self {
        Config { distance: 128, kilobytes_per_second: 8000 }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        Ok(Config { distance: c.distance.clamp(32, 1024), kilobytes_per_second: c.kilobytes_per_second.clamp(50, 100_000) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_written_first_is_the_default() {
        assert_eq!(Config::read(DEFAULT), Ok(Config::default()));
        assert_eq!(Config::read("distance = 9000").unwrap().distance, 1024);
    }
}
