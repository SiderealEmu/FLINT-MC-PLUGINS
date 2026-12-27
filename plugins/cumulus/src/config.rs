//! The server owner's settings (`plugins/cumulus/config.toml`).

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Cumulus: clouds made of blocks, in place of the game's own.
#
# Change something here, then: /plugins reload

# The height of the clouds' flat underside.
base = 256

# How far away from a player clouds are shown, in blocks (128 to 800). Both games let them fade
# into the haze near the edge of the player's own view distance.
reach = 384

# How much of a fair sky is cloud, 0 to 1.
cover = 0.45

# The wind in fair weather, in blocks a second to the east and to the south.
wind = [-0.8, 0.2]
"#;

/// The file as it is, or, where an owner has left that of 0.1 as it was, today's in its place.
pub fn renewed(text: String) -> String {
    if text.trim() != DEFAULT.replace("base = 256", "base = 192").trim() {
        return text;
    }
    if let Err(e) = std::fs::write(flint_plugin::data_dir().join("config.toml"), DEFAULT) {
        flint_plugin::warn!("cannot write config.toml: {e}");
    }
    DEFAULT.to_string()
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub base: f64,
    pub reach: f64,
    pub cover: f64,
    pub wind: [f64; 2],
}

impl Default for Config {
    fn default() -> Config {
        Config { base: 256.0, reach: 384.0, cover: 0.45, wind: [-0.8, 0.2] }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    let within = |name: &str, v: f64, lo: f64, hi: f64| if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("{name}: {v} is not between {lo} and {hi}")) };
    within("base", c.base, -64.0, 1000.0)?;
    within("reach", c.reach, 128.0, 800.0)?;
    within("cover", c.cover, 0.0, 1.0)?;
    c.wind.iter().try_for_each(|v| within("wind", *v, -10.0, 10.0))?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_an_owner_gets_says_the_defaults() {
        assert_eq!(parse(DEFAULT), Ok(Config::default()));
        assert!(parse("reach = 5").is_err());
        assert!(parse("reech = 200").is_err());
    }
}
