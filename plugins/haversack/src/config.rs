//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is
//! missing from it keeps its default.

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Haversack. /backpack reload reads this again.

# A worn backpack stays on its wearer when they die. Otherwise it goes where the rest of their
# things go: on the ground, or into a gravestone.
keep_on_death = false
# Standing still and sneaking twice opens the pack on your back. /backpack always does.
sneak_twice = true

[upgrades]
# Switch one off here, and it does nothing.
magnet = true
collector = true
strap = true
lunch_box = true
workbench = true
# How far the magnet reaches, in blocks (2 to 16).
magnet_reach = 6.0
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Upgrades {
    pub magnet: bool,
    pub collector: bool,
    pub strap: bool,
    pub lunch_box: bool,
    pub workbench: bool,
    pub magnet_reach: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub keep_on_death: bool,
    pub sneak_twice: bool,
    pub upgrades: Upgrades,
}

impl Default for Upgrades {
    fn default() -> Upgrades {
        Upgrades { magnet: true, collector: true, strap: true, lunch_box: true, workbench: true, magnet_reach: 6.0 }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config { keep_on_death: false, sneak_twice: true, upgrades: Upgrades::default() }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.message().to_string())?;
    if !(2.0..=16.0).contains(&c.upgrades.magnet_reach) {
        return Err("magnet_reach must be from 2 to 16".into());
    }
    Ok(c)
}

impl Config {
    pub fn load() -> Result<Config, String> {
        parse(&flint_plugin::config_text(DEFAULT)).map_err(|e| format!("config.toml: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_the_defaults() {
        assert_eq!(format!("{:?}", parse(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(parse("[upgrades]\nmagnet_reach = 400.0").is_err() && parse("keep_on_deth = true").is_err());
    }
}
