//! The server owner's settings (`plugins/seasons/config.toml`).

use crate::biomes;
use serde::Deserialize;

pub const DEFAULT: &str = r#"# Seasons: spring, summer, autumn and winter, where the climate has them.
#
# Change something here, then: /plugins reload

# How many days of the game each season lasts (1 to 365). A day is 20 minutes, less with sleep.
days = 8

# Winter: it snows instead of raining, snow settles and still water freezes. Both melt in spring.
# Without it winter is only a change of colours. (A change of this one needs a restart.)
snow = true
ice = true

# Crops under the open sky rest in winter and are slow in autumn. Under a roof, of glass too, they grow
# all year. Has no effect while a farming plugin looks after the crops.
crops = true

# Tell players when a season begins.
titles = true

# How far away from players, in chunks, snow and ice are laid and melted (4 to 32).
reach = 12
# How many chunks at most in one tick (1 to 20). More is faster and more work for the server.
chunks = 2

# Biomes that shall have no seasons although they would: ["minecraft:plains", "wildlands:steppe"]
never = []
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub days: u32,
    pub snow: bool,
    pub ice: bool,
    pub crops: bool,
    pub titles: bool,
    pub reach: i32,
    pub chunks: usize,
    pub never: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        Config { days: 8, snow: true, ice: true, crops: true, titles: true, reach: 12, chunks: 2, never: Vec::new() }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    if !(1..=365).contains(&c.days) {
        return Err(format!("days: {} is not between 1 and 365", c.days));
    }
    if !(4..=32).contains(&c.reach) {
        return Err(format!("reach: {} is not between 4 and 32", c.reach));
    }
    if !(1..=20).contains(&c.chunks) {
        return Err(format!("chunks: {} is not between 1 and 20", c.chunks));
    }
    if let Some(b) = c.never.iter().find(|b| biomes::named(b).is_none()) {
        return Err(format!("never: {b} is no biome with seasons"));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_what_is_so_without_it() {
        assert_eq!(parse(DEFAULT).unwrap(), Config::default());
    }

    #[test]
    fn mistakes_are_named() {
        assert!(parse("days = 0").unwrap_err().contains("days"));
        assert!(parse("never = [\"desert\"]").unwrap_err().contains("desert"));
        assert!(parse("snw = true").is_err());
        assert!(parse("never = [\"plains\"]").is_ok());
    }
}
