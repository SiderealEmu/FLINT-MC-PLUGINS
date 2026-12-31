//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Gravestones configuration. Run /graves reload to apply changes.

# Minutes before other players can open a gravestone (0 = owner and admins only).
others_after_minutes = 0
# Store all of the player's XP in the gravestone instead of vanilla death drops (max 100 XP).
all_experience = false
# Show faint soul-flame wisps rising from your own gravestone when nearby.
wisps = true
# Show a directional marker on the HUD pointing toward your gravestones.
marks = true
# Dimensions where gravestones are disabled (items drop normally), e.g.: ["minecraft:the_end"]
not_in = []
# Items kept in inventory on death instead of going into a gravestone.
keep = ["guide:menu"]
# Items that drop on the ground normally instead of going into a gravestone.
leave = ["waystones:memorial_charm", "saga:lantern", "saga:page"]
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub others_after_minutes: u64,
    pub all_experience: bool,
    pub wisps: bool,
    pub marks: bool,
    pub not_in: Vec<String>,
    pub keep: Vec<String>,
    pub leave: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        let all = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Config {
            others_after_minutes: 0,
            all_experience: false,
            wisps: true,
            marks: true,
            not_in: Vec::new(),
            keep: all(&["guide:menu"]),
            leave: all(&["waystones:memorial_charm", "saga:lantern", "saga:page"]),
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))
    }

    /// Reads the file, or writes it if there is none yet.
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(FILE, DEFAULT).map_err(|e| format!("config.toml cannot be written: {e}"))?;
                Ok(Config::default())
            }
            Err(e) => Err(format!("config.toml cannot be read: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_the_defaults() {
        assert_eq!(format!("{:?}", Config::parse(DEFAULT).unwrap()), format!("{:?}", Config::default()));
        assert!(Config::parse("wisp = true").is_err());
    }
}
