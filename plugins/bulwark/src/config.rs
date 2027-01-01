//! The server owner's settings (`plugins/bulwark/config.toml`), and what each player chose.

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Bulwark: your armor and tools on the screen, and how much they can still take.
#
# Apply changes with: /plugins reload
#
# Default settings for players who haven't customized them in /armorhud menu.

# Show the display.
on = true
# Also show tools and weapons in both hands, and how many arrows are left for a bow.
hands = true
# What stands below each item: "left" (uses left), "percent", or "bar" (only the colored bar).
numbers = "left"
"#;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Numbers {
    Left,
    Percent,
    Bar,
}

impl Numbers {
    pub fn next(self) -> Numbers {
        match self {
            Numbers::Left => Numbers::Percent,
            Numbers::Percent => Numbers::Bar,
            Numbers::Bar => Numbers::Left,
        }
    }
}

/// What is on, for a player or for those who have not chosen.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub on: bool,
    pub hands: bool,
    pub numbers: Numbers,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice { on: true, hands: true, numbers: Numbers::Left }
    }
}

impl Choice {
    /// As it is saved: a digit for each.
    pub fn saved(self) -> String {
        format!("{}{}{}", self.on as u8, self.hands as u8, self.numbers as u8)
    }

    pub fn read(text: &str) -> Option<Choice> {
        let &[on, hands, numbers] = text.as_bytes() else { return None };
        let numbers = [Numbers::Left, Numbers::Percent, Numbers::Bar].into_iter().find(|n| *n as u8 + b'0' == numbers)?;
        Some(Choice { on: on == b'1', hands: hands == b'1', numbers })
    }
}

pub fn parse(text: &str) -> Result<Choice, String> {
    toml::from_str(text).map_err(|e| e.message().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_that_comes_along_is_the_default() {
        assert_eq!((parse(DEFAULT), parse("")), (Ok(Choice::default()), Ok(Choice::default())));
        assert!(parse("hand = true").is_err() && parse("numbers = \"all\"").is_err());
    }

    #[test]
    fn a_choice_is_read_as_it_was_saved() {
        let mut c = Choice { on: false, ..Choice::default() };
        for _ in 0..3 {
            c.numbers = c.numbers.next();
            assert_eq!(Choice::read(&c.saved()), Some(c));
        }
        assert_eq!(c.numbers, Numbers::Left);
        assert!(["", "11", "113", "1111"].iter().all(|t| Choice::read(t).is_none()));
    }
}
