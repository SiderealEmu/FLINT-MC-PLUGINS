//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Gravestones. /graves reload reads this again.

# After so many minutes anybody may open a grave. 0: never, only its owner (and operators).
others_after_minutes = 0
# The grave keeps all the levels of who died. Without this it keeps what the game would drop: 7 points for each level,
# at most 100.
all_experience = false
# Faint wisps rise from your own grave when you are near. Nobody else sees them.
wisps = true
# A mark on the bar above the hotbar shows you which way your graves are.
marks = true
# Worlds without graves, where things drop as they always did: ["minecraft:the_end"]
not_in = []
# Items you still have when you come back, and that never go into a grave.
keep = ["guide:menu"]
# Items that drop on the ground as ever, because their own plugins look for them there.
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
