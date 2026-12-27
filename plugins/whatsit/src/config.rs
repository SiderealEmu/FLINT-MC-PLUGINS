//! The server owner's settings (`plugins/whatsit/config.toml`), and what each player chose.

use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT: &str = r#"# Whatsit: says what block or mob a player looks at.
#
# Change something here, then: /plugins reload

# How far away it still says so, in blocks (a player reaches 4.5; at most 64).
reach = 5.0
# How often it looks, in ticks (20 a second).
every_ticks = 4

# What players have until they change it for themselves with /whatsit.
[at_first]
on = true
# "top" (a bar at the top of the screen) or "hotbar" (text above the hotbar).
place = "top"
# Also name mobs, with their health.
mobs = true
# The tool a block needs, and whether it is in the hand.
tool = true
# How grown a crop is, how far a furnace is, and the like.
details = true
# The plugin a block is from.
source = true

# Other names for blocks and mobs: "minecraft:tnt" = "Boom"
[names]
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub reach: f64,
    pub every_ticks: u32,
    pub at_first: Choice,
    pub names: HashMap<String, String>,
}

impl Default for Config {
    fn default() -> Config {
        Config { reach: 5.0, every_ticks: 4, at_first: Choice::default(), names: HashMap::new() }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Top,
    Hotbar,
}

/// What one player wants to see.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub on: bool,
    pub place: Place,
    pub mobs: bool,
    pub tool: bool,
    pub details: bool,
    pub source: bool,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice { on: true, place: Place::Top, mobs: true, tool: true, details: true, source: true }
    }
}

impl Choice {
    /// How it is stored: a digit for each setting.
    pub fn to_text(self) -> String {
        [self.on, self.place == Place::Hotbar, self.mobs, self.tool, self.details, self.source].map(|b| if b { '1' } else { '0' }).iter().collect()
    }

    pub fn from_text(s: &str) -> Option<Choice> {
        let bits: Vec<bool> = s.chars().map(|c| c == '1').collect();
        let [on, hotbar, mobs, tool, details, source] = bits[..] else { return None };
        Some(Choice { on, place: if hotbar { Place::Hotbar } else { Place::Top }, mobs, tool, details, source })
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    if !(1.0..=64.0).contains(&c.reach) {
        return Err(format!("reach: {} is not between 1 and 64", c.reach));
    }
    if !(1..=100).contains(&c.every_ticks) {
        return Err(format!("every_ticks: {} is not between 1 and 100", c.every_ticks));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        assert_eq!(parse(DEFAULT).unwrap(), Config::default());
        assert!(parse("reach = 500.0").is_err());
        assert!(parse("raech = 5.0").is_err());
        assert_eq!(parse("[at_first]\nplace = \"hotbar\"").unwrap().at_first.place, Place::Hotbar);
        assert_eq!(parse("[names]\n\"minecraft:tnt\" = \"Boom\"").unwrap().names["minecraft:tnt"], "Boom");
    }

    #[test]
    fn choices_come_back_as_they_were_stored() {
        let c = Choice { place: Place::Hotbar, mobs: false, source: false, ..Choice::default() };
        assert_eq!(Choice::from_text(&c.to_text()), Some(c));
        assert_eq!(Choice::from_text("11"), None);
    }
}
