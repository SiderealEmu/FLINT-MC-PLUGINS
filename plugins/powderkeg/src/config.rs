//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Powderkeg. /powderkeg reload reads this again.

# Cannonballs, shells, rockets, grenades and powder kegs break blocks, and bullets break glass.
break_blocks = true
# Fire shot, fire pots and burning powder set things on fire.
fire = true
# Bullets hurt other players. (Without it, and where the game rule for fights between players is off, they do not.
# Explosions hurt everybody, as those of TNT do.)
players = true
# Multiplies what bullets and cannonballs do.
damage = 1.0
# The view shakes beside a cannon that fires.
shake = true
# How much smoke there is: 0.0 for none, 2.0 for twice as much.
smoke = 1.0
# Multiplies how often chests hold guns and powder. Counts from the next start.
chests = 1.0
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub break_blocks: bool,
    pub fire: bool,
    pub players: bool,
    pub damage: f32,
    pub shake: bool,
    pub smoke: f64,
    pub chests: f64,
}

impl Default for Config {
    fn default() -> Config {
        Config { break_blocks: true, fire: true, players: true, damage: 1.0, shake: true, smoke: 1.0, chests: 1.0 }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))?;
        let fits = |what: &str, v: f64, hi: f64| if (0.0..=hi).contains(&v) { Ok(()) } else { Err(format!("config.toml: {what} must be 0 to {hi}, not {v}")) };
        fits("damage", c.damage as f64, 20.0)?;
        fits("smoke", c.smoke, 3.0)?;
        fits("chests", c.chests, 100.0)?;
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
        assert!(Config::parse("damage = 40.0").unwrap_err().contains("damage"));
        assert!(Config::parse("dammage = 1.0").is_err());
    }
}
