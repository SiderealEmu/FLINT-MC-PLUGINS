//! The server owner's settings (`plugins/pastimes/config.toml`).

use serde::Deserialize;

const FILE: &str = "config.toml";

pub const DEFAULT: &str = r#"# Pastimes: small things to do with the world. Each can be switched off.
#
# Change something here, then: /plugins reload

# Sit down on stairs, slabs, lying logs, stumps, carpets and hay, with an empty hand or
# with a sword, pickaxe or shovel in it.
sit = true
# Also on more blocks, or never on some. Ids such as "minecraft:oak_log".
sit_also = []
sit_never = []
# Sit on the ground: /sit, or sneak, look at your feet and click with an empty hand.
sit_on_ground = true
# Whoever sits by a burning campfire slowly gets better: half a heart every so many seconds.
# 0 switches it off.
warmth_seconds = 4
# Poke a burning campfire with a stick.
poke = true
# Sneak and click an animal with an empty hand to pet it.
pet = true
# Click a player with an empty hand; if they do the same, it is a high five.
high_five = true
# Hit a door with an empty hand to knock.
knock = true
# Both halves of a double door open together.
double_doors = true
# Click a ripe crop with an empty hand or a hoe to harvest it and plant it again.
harvest = true
# Click a bookshelf with an empty hand to leaf through it.
read = true
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub sit: bool,
    pub sit_also: Vec<String>,
    pub sit_never: Vec<String>,
    pub sit_on_ground: bool,
    pub warmth_seconds: u32,
    pub poke: bool,
    pub pet: bool,
    pub high_five: bool,
    pub knock: bool,
    pub double_doors: bool,
    pub harvest: bool,
    pub read: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            sit: true,
            sit_also: Vec::new(),
            sit_never: Vec::new(),
            sit_on_ground: true,
            warmth_seconds: 4,
            poke: true,
            pet: true,
            high_five: true,
            knock: true,
            double_doors: true,
            harvest: true,
            read: true,
        }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        toml::from_str(text).map_err(|e| format!("config.toml: {e}"))
    }

    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::read(&text),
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
    fn the_default_file_says_the_defaults() {
        assert_eq!(Config::read(DEFAULT).unwrap(), Config::default());
        assert!(Config::read("sitt = true").is_err());
    }
}
