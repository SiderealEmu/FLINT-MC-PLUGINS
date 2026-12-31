//! The server owner's settings (`plugins/seasons/config.toml`).

use crate::biomes;
use serde::Deserialize;

pub const DEFAULT: &str = r#"# Seasons: dynamic spring, summer, autumn, and winter in temperate biomes.
#
# Apply changes with: /plugins reload

# Length of each season in Minecraft days (1 to 365). One day is 20 minutes (less if players sleep).
days = 8

# Winter weather: rain turns to snow, snow accumulates, and water freezes (melts in spring).
# If disabled, winter only changes biome foliage colors. Changing `snow` requires a restart.
snow = true
ice = true

# Outdoor crops grow slower in autumn and stop growing in winter. Indoor/greenhouse crops
# (under any roof, including glass) grow year-round. Ignored if a farming plugin manages crops.
crops = true

# Show a title announcement when a new season begins.
titles = true

# Radius around players (in chunks) where snow and ice update (4 to 32).
reach = 12
# Maximum chunks updated per tick (1 to 20). Higher values update faster at more CPU cost.
chunks = 2

# Biomes excluded from seasonal changes, e.g.: ["minecraft:plains", "wildlands:steppe"]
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
        return Err(format!("days must be between 1 and 365 (got {})", c.days));
    }
    if !(4..=32).contains(&c.reach) {
        return Err(format!("reach must be between 4 and 32 (got {})", c.reach));
    }
    if !(1..=20).contains(&c.chunks) {
        return Err(format!("chunks must be between 1 and 20 (got {})", c.chunks));
    }
    if let Some(b) = c.never.iter().find(|b| biomes::named(b).is_none()) {
        return Err(format!("never: \"{b}\" is not a seasonal biome"));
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
