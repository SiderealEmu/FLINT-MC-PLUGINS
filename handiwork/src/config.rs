//! The server owner's settings (`plugins/handiwork/config.toml`).

use crate::bench::Kind;
use serde::Deserialize;

pub const DEFAULT: &str = r#"# Handiwork: workbenches with depth, that show what lies in them and on them.
#
# Change something here, then: /plugins reload

# The parts that stand out of the blocks: the mouth of a furnace, the top of a workbench.
parts = true
# The items in a furnace, on a crafting table and so on.
items = true
# What would come of the things on a crafting table floats over it.
result = true
# A few sparks and a quiet knock when somebody crafts something.
effects = true

# How near a player has to be to see all this, in blocks (8 to 64).
reach = 32
# At most this many benches show it at a time, in the whole world, the nearest first.
most = 200

# Benches to leave as they are in the plain game, such as ["loom", "anvil"]. There are: furnace,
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
        return Err(format!("reach: {} is not between 8 and 64", c.reach));
    }
    if c.most > 2000 {
        return Err(format!("most: {} is more than 2000", c.most));
    }
    if let Some(what) = c.leave.iter().find(|l| !Kind::ALL.iter().any(|k| k.name() == l.as_str())) {
        return Err(format!("leave: there is no bench \"{what}\""));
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
