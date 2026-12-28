//! The server owner's settings (`plugins/tidy/config.toml`).

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Tidy: sorts inventories and chests.
#
# Change something here, then: /plugins reload
#
# What is on for players who have not chosen for themselves (/sort menu).

# Pick a whole stack up and put it straight back: that sorts the inventory or the chest it is in.
quick = true
# The inventory is sorted by itself when something new comes into it. The hotbar never is.
inventory = false
# A chest is sorted by itself when its screen is closed.
chests = false
"#;

/// What is on, for a player or for those who have not chosen.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub quick: bool,
    pub inventory: bool,
    pub chests: bool,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice { quick: true, inventory: false, chests: false }
    }
}

impl Choice {
    /// As it is saved: a 1 or a 0 for each.
    pub fn saved(self) -> String {
        [self.quick, self.inventory, self.chests].map(|on| if on { '1' } else { '0' }).iter().collect()
    }

    pub fn read(text: &str) -> Option<Choice> {
        let on: Vec<bool> = text.chars().map(|c| c == '1').collect();
        let &[quick, inventory, chests] = on.as_slice() else { return None };
        Some(Choice { quick, inventory, chests })
    }
}

pub fn parse(text: &str) -> Result<Choice, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_that_comes_along_is_the_default() {
        assert_eq!(parse(DEFAULT), Ok(Choice::default()));
        assert_eq!(parse(""), Ok(Choice::default()));
        assert!(parse("quik = true").is_err());
    }

    #[test]
    fn a_choice_is_read_as_it_was_saved() {
        let c = Choice { quick: false, inventory: true, chests: false };
        assert_eq!((c.saved().as_str(), Choice::read(&c.saved())), ("010", Some(c)));
        assert_eq!(Choice::read("1"), None);
    }
}
