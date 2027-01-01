//! The server owner's settings (`plugins/wilderkin/config.toml`).

use serde::Deserialize;

const FILE: &str = "config.toml";

pub const DEFAULT: &str = r#"# Wilderkin: animals in the lands they belong to.
#
# Change something here, then: /plugins reload wilderkin

# How many wild animals there are around a player. 1.0 is about a dozen within 64 blocks, 0 none.
animals = 1.0
# Whether some of them attack: tigers, crocodiles, lions and hyenas by night, the yeti. With false
# they only defend themselves.
hunters = true
# Whether animals hunt each other: wolves rabbits, lionesses gazelles. Never pets, farm animals, named ones, or
# on claimed land.
hunts = true
# How many caves, burrows and nests there are, from 0 (no new ones, and nobody in the old ones) to 1.5.
homes = 1.0
# Whether the grass they eat is gone until it grows back after some minutes. With false they only look like it.
eat_plants = true
# Whether boars, geese and others go at those who come too close, after a warning.
territorial = true
# Whether raccoons, monkeys, crows and seagulls take food out of the hand.
thieves = true
# The rare animals out of legends: unicorn, griffin, phoenix...
myths = true
# Whether friends bring something now and then, and after how many minutes with their owner.
gifts = true
gift_minutes = 12
# Animals that are not to come, by their names in commands: ["goose", "hyena"]
without = []
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub animals: f64,
    pub hunters: bool,
    pub hunts: bool,
    pub homes: f64,
    pub eat_plants: bool,
    pub territorial: bool,
    pub thieves: bool,
    pub myths: bool,
    pub gifts: bool,
    pub gift_minutes: u64,
    pub without: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        Config { animals: 1.0, hunters: true, hunts: true, homes: 1.0, eat_plants: true, territorial: true, thieves: true, myths: true, gifts: true, gift_minutes: 12, without: Vec::new() }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {e}"))?;
        c.animals = c.animals.clamp(0.0, 4.0);
        c.homes = c.homes.clamp(0.0, 1.5);
        c.gift_minutes = c.gift_minutes.max(1);
        if let Some(n) = c.without.iter().find(|n| crate::species::of(&format!("wilderkin:{n}")).is_none()) {
            return Err(format!("config.toml: there is no animal \"{n}\" (in `without`)"));
        }
        Ok(c)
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
    fn the_file_we_write_says_what_we_do_without_it() {
        assert_eq!(Config::read(DEFAULT), Ok(Config::default()));
        assert!(Config::read("without = [\"gose\"]").is_err());
        assert_eq!(Config::read("animals = 99").unwrap().animals, 4.0);
    }
}
