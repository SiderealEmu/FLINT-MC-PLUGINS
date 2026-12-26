//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Broadside. /broadside reload reads this again.

# About how many minutes pass between two ships that turn up near a player at sea. 0: none come by themselves.
minutes_between = 7.0
# How many ships may be at sea at once, on the whole server.
most_ships = 6
# The navy and traders. They leave players alone who leave them alone.
good_ships = true
# The skeletons of the Pale Fleet. They attack players and other ships.
bad_ships = true
# How often, of 1.0, a ship turns up with an enemy already on her heels.
battles = 0.2
# Multiplies what the crews' guns and blades do.
damage = 1.0
# Multiplies the health of the crews.
health = 1.0
# The crews fire round shot at players' ships, which makes holes in them. (A plank used on the hull beside a hole mends
# it.) false: they fire grape shot instead, which only hurts people.
hole_ships = true
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub minutes_between: f64,
    pub most_ships: usize,
    pub good_ships: bool,
    pub bad_ships: bool,
    pub battles: f64,
    pub damage: f64,
    pub health: f64,
    pub hole_ships: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { minutes_between: 7.0, most_ships: 6, good_ships: true, bad_ships: true, battles: 0.2, damage: 1.0, health: 1.0, hole_ships: true }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))?;
        let fits = |what: &str, v: f64, lo: f64, hi: f64| if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("config.toml: {what} must be {lo} to {hi}, not {v}")) };
        fits("minutes_between", c.minutes_between, 0.0, 10_000.0)?;
        fits("most_ships", c.most_ships as f64, 0.0, 40.0)?;
        fits("battles", c.battles, 0.0, 1.0)?;
        fits("damage", c.damage, 0.0, 20.0)?;
        fits("health", c.health, 0.1, 20.0)?;
        Ok(c)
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
        assert!(Config::parse("health = 0.0").unwrap_err().contains("health"));
        assert!(Config::parse("shipps = 1").is_err());
    }
}
