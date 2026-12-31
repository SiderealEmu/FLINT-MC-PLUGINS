//! The server owner's settings (`plugins/heft/config.toml`).

use crate::weight::Weight;
use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT: &str = r#"# Heft: dropped item physics — items tumble, land, and rest flat on the ground.
#
# Edit settings below, then run: /plugins reload

# Enable weight physics (heavy items fall faster and stop quickly; light items drift).
# If false, items use vanilla motion and only render flat on the ground.
weight = true
# Heavy items sink in still water (flowing water still carries items normally).
sink = true
# Play landing impact sounds for dropped items.
sounds = true
# Number of visual pieces rendered for a full stack (1 to 5). Lower values help performance.
pile = 3
# Maximum number of physics-managed dropped items across the server. Extra items use
# vanilla bobbing until space frees up.
most = 400

# Override item weight: "heavy", "medium", or "light". Unlisted items are inferred by ID.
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
