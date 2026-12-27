//! The server owner's settings (`plugins/heft/config.toml`).

use crate::weight::Weight;
use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT: &str = r#"# Heft: dropped items tumble, land and lie on the ground.
#
# Change something here, then: /plugins reload

# Heavy things fall faster and stop where they land, light ones drift down. Off: everything
# moves as in the plain game and only looks different.
weight = true
# Heavy things sink in still water. (Never in water that flows, so item streams go on working.)
sink = true
# The sound of something landing.
sounds = true
# How many pieces a full stack is drawn as, 1 to 5. Fewer are less work for players' devices.
pile = 3
# At most this many items lie on the ground at a time, in the whole world. Any beyond it float
# and turn as in the plain game, until there is room again.
most = 400

# How heavy single items are: "heavy", "medium" or "light". What is not here goes by its name.
[weights]
# "minecraft:cake" = "heavy"
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub weight: bool,
    pub sink: bool,
    pub sounds: bool,
    pub pile: usize,
    pub most: usize,
    pub weights: HashMap<String, Weight>,
}

impl Default for Config {
    fn default() -> Config {
        Config { weight: true, sink: true, sounds: true, pile: 3, most: 400, weights: HashMap::new() }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    if !(1..=5).contains(&c.pile) {
        return Err(format!("pile: {} is not between 1 and 5", c.pile));
    }
    if c.most > 5000 {
        return Err(format!("most: {} is more than 5000", c.most));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        assert_eq!(parse(DEFAULT).unwrap(), Config::default());
        assert!(parse("pile = 9").is_err() && parse("pyle = 2").is_err() && parse("most = 9999").is_err());
        assert_eq!(parse("[weights]\n\"minecraft:cake\" = \"heavy\"").unwrap().weights["minecraft:cake"], Weight::Heavy);
    }
}
