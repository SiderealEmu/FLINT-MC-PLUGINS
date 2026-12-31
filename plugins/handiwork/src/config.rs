//! The server owner's settings (`plugins/handiwork/config.toml`).

use crate::bench::Kind;
use serde::Deserialize;

pub const DEFAULT: &str = r#"# Handiwork: 3D workstation details and visible in-world crafting items.
#
# Edit settings below, then run: /plugins reload

# Show 3D block details (furnace fronts, workbench tops, etc.).
parts = true
# Show items currently inside furnaces, on crafting tables, and on other workstations.
items = true
# Float the crafted result preview above crafting tables.
result = true
# Play spark particles and a subtle sound when crafting.
effects = true

# Distance from a player (in blocks, 8 to 64) within which details are shown.
reach = 32
# Maximum number of active workstations rendered at once across the server (nearest first).
most = 200

# Workstations to leave vanilla, e.g. ["loom", "anvil"]. Available: furnace,
# blast_furnace, smoker, crafting_table, smithing_table, cartography_table, loom,
# fletching_table, jukebox, crafter, brewing_stand, anvil, grindstone, stonecutter, enchanting_table.
leave = []
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub parts: bool,
    pub items: bool,
    pub result: bool,
    pub effects: bool,
    pub reach: f64,
    pub most: usize,
    pub leave: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        Config { parts: true, items: true, result: true, effects: true, reach: 32.0, most: 200, leave: Vec::new() }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    if !(8.0..=64.0).contains(&c.reach) {
        return Err(format!("reach: {} must be between 8 and 64", c.reach));
    }
    if c.most > 2000 {
        return Err(format!("most: {} cannot exceed 2000", c.most));
    }
    if let Some(what) = c.leave.iter().find(|l| !Kind::ALL.iter().any(|k| k.name() == l.as_str())) {
        return Err(format!("leave: unknown workstation \"{what}\""));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        assert_eq!(parse(DEFAULT).unwrap(), Config::default());
        assert!(parse("reach = 4").is_err() && parse("reech = 32").is_err() && parse("most = 9999").is_err());
        assert!(parse("leave = [\"chair\"]").is_err() && parse("leave = [\"loom\"]").is_ok());
        for k in Kind::ALL {
            assert!(DEFAULT.contains(k.name()), "{} is not named in the file", k.name());
        }
    }
}
