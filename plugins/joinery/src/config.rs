//! The server owner's settings (`plugins/joinery/config.toml`).

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Joinery: furniture. Change something here, then: /plugins reload

# Put things on tables: click the top with something that is not a block. Sneak to use it instead.
set_tables = true
# Tables of one wood and sofas that stand side by side look like one piece.
join = true
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub set_tables: bool,
    pub join: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { set_tables: true, join: true }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        toml::from_str(text).map_err(|e| format!("config.toml: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        assert_eq!(Config::read(DEFAULT).unwrap(), Config::default());
        assert!(Config::read("joins = true").is_err());
    }
}
