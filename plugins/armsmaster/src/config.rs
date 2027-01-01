//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is
//! missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Armsmaster configuration. Run /armsmaster reload to apply changes.

[blows]
# Sweeping melee swings also hit nearby enemies within the weapon's reach and arc.
sweeping = true
# Damage multiplier for sweeping hits and special attacks.
strength = 1.0
# Enable 3-hit combos with a stronger third hit.
combos = true
# Enable weapon special attacks (use/right-click).
specials = true
# Allow sweeping hits and special attacks to damage other players.
players = false

[roll]
# Double-tap sneak while moving to dodge-roll.
enabled = true
# Approximate roll distance in blocks.
distance = 4.0
# Cooldown in seconds between rolls.
rest = 1.2
# Invulnerability window during a roll, in ticks (20 ticks = 1 second).
safe = 9

[looks]
# Play weapon attack and roll animations (visible on Bedrock and Java with the companion mod).
animations = true
# Use two-handed and shoulder stances for heavy weapons.
stances = true
# Show particle trails on weapon swings.
trails = true
# After a roll, show three arrows beside the hotbar that fill up until you can roll again.
roll_bar = true

[loot]
# Multiplier for legendary weapon drop rates from bosses.
bosses = 1.0
# Multiplier for weapon spawn rates in loot chests (takes effect on restart).
chests = 1.0
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Blows {
    pub sweeping: bool,
    pub strength: f32,
    pub combos: bool,
    pub specials: bool,
    pub players: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Roll {
    pub enabled: bool,
    pub distance: f64,
    pub rest: f64,
    pub safe: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Looks {
    pub animations: bool,
    pub stances: bool,
    pub trails: bool,
    pub roll_bar: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Loot {
    pub bosses: f64,
    pub chests: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub blows: Blows,
    pub roll: Roll,
    pub looks: Looks,
    pub loot: Loot,
}

impl Default for Blows {
    fn default() -> Blows {
        Blows { sweeping: true, strength: 1.0, combos: true, specials: true, players: false }
    }
}

impl Default for Roll {
    fn default() -> Roll {
        Roll { enabled: true, distance: 4.0, rest: 1.2, safe: 9 }
    }
}

impl Default for Looks {
    fn default() -> Looks {
        Looks { animations: true, stances: true, trails: true, roll_bar: true }
    }
}

impl Default for Loot {
    fn default() -> Loot {
        Loot { bosses: 1.0, chests: 1.0 }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))?;
        let fits = |what: &str, v: f64, lo: f64, hi: f64| if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("config.toml: {what} must be {lo} to {hi}, not {v}")) };
        fits("blows.strength", c.blows.strength as f64, 0.0, 20.0)?;
        fits("roll.distance", c.roll.distance, 1.0, 10.0)?;
        fits("roll.rest", c.roll.rest, 0.0, 60.0)?;
        fits("roll.safe", c.roll.safe as f64, 0.0, 40.0)?;
        fits("loot.bosses", c.loot.bosses, 0.0, 100.0)?;
        fits("loot.chests", c.loot.chests, 0.0, 100.0)?;
        Ok(c)
    }

    /// Read the file, or write it if there is none yet.
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(FILE, DEFAULT).map_err(|e| format!("config.toml cannot be written: {e}"))?;
                Config::parse(DEFAULT)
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
        assert!(Config::parse("[roll]\ndistance = 40.0").unwrap_err().contains("roll.distance"));
        assert!(Config::parse("[rolls]").is_err());
    }
}
