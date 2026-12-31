//! The server owner's settings (`plugins/farsight/config.toml`).

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Farsight: multi-level spyglass zoom and standalone camera zoom.
#
# Edit settings below, then run: /plugins reload

# Spyglass zoom levels on Java (1.5 to 10), cycled by sneaking while looking through it.
# 10 is vanilla spyglass zoom.
spyglass = [2, 4, 7, 10]
# Spyglass zoom levels on Bedrock (5.5 to 20).
bedrock_spyglass = [6, 10, 15, 20]

# Standalone zoom without a spyglass (double-tap sneak while standing still):
# "creative" = Creative and Spectator only, "everyone" = all players, "nobody" = disabled.
zoom = "creative"
# Standalone zoom levels cycled by sneaking, then off (Bedrock supports up to 2x).
steps = [2, 4, 8]
"#;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    Creative,
    Everyone,
    Nobody,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub spyglass: Vec<f32>,
    pub bedrock_spyglass: Vec<f32>,
    pub zoom: Who,
    pub steps: Vec<f32>,
}

impl Default for Config {
    fn default() -> Config {
        Config { spyglass: vec![2.0, 4.0, 7.0, 10.0], bedrock_spyglass: vec![6.0, 10.0, 15.0, 20.0], zoom: Who::Creative, steps: vec![2.0, 4.0, 8.0] }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    for (name, list, least, most) in [("spyglass", &c.spyglass, 1.5, 10.0), ("bedrock_spyglass", &c.bedrock_spyglass, 5.5, 20.0), ("steps", &c.steps, 1.5, 10.0)] {
        if list.is_empty() || list.len() > 16 {
            return Err(format!("`{name}` must contain 1 to 16 values"));
        }
        if let Some(n) = list.iter().find(|n| !(least..=most).contains(*n)) {
            return Err(format!("`{name}` contains {n}, which must be between {least} and {most}"));
        }
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_that_comes_along_is_the_default() {
        assert_eq!(parse(DEFAULT), Ok(Config::default()));
        assert_eq!(parse(""), Ok(Config::default()));
    }

    #[test]
    fn slips_are_told() {
        for bad in ["spyglass = []", "steps = [1]", "steps = [11]", "bedrock_spyglass = [2]", "zoom = \"all\"", "zom = 1"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert_eq!(parse("zoom = \"everyone\"\nsteps = [1.5]").unwrap().zoom, Who::Everyone);
    }
}
