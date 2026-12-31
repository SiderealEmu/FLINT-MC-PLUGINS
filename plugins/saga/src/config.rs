//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Saga configuration. Run /saga reload to apply changes.

[story]
# Automatically start the story for players when they join. If false, players start manually with /saga begin.
begins_by_itself = true
# Custom quest .toml files can be added in plugins/saga/quests (see the README).

[village]
# Protect the Hearth from block changes (except creative-mode admins) and explosions.
protected = true
# Prevent natural hostile mob spawns inside the Hearth.
safe = true
# Allow Hearth NPCs to defend players from nearby monsters.
defended = true
# Distance range (in blocks) from world spawn to search for an unexplored site for the Hearth.
# Searches further out if everything in range is already explored. Admins can override with /saga hearth here.
nearest = 90
farthest = 520

[world]
# Scale world difficulty with story progress: calmer in early chapters, normal by Chapter 5, and harder afterward.
# When players are grouped together, the lowest chapter counts. Set to false for normal vanilla difficulty.
grows = true

[places]
# If a story structure is farther than this many blocks from the Hearth, generate a closer one in unexplored land.
# Set to 0 to disable generating closer copies.
farthest = 2600

[fights]
# Multiplier for custom story mob health and attack damage.
strength = 1.0
# Extra mob scaling per additional player in a fight (e.g. 0.4 = +40% per extra player).
more_per_player = 0.4
# Spawn frequency multiplier for nighttime Hushed patrols starting in Chapter 4 (0 = disabled, 1 = default).
hushed_at_night = 1.0
"#;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct StoryPart {
    pub begins_by_itself: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Village {
    pub protected: bool,
    pub safe: bool,
    pub defended: bool,
    pub nearest: u32,
    pub farthest: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct WorldPart {
    pub grows: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct PlacesPart {
    pub farthest: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Fights {
    pub strength: f64,
    pub more_per_player: f64,
    pub hushed_at_night: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub story: StoryPart,
    pub village: Village,
    pub world: WorldPart,
    pub places: PlacesPart,
    pub fights: Fights,
}

impl Default for StoryPart {
    fn default() -> Self {
        StoryPart { begins_by_itself: true }
    }
}

impl Default for Village {
    fn default() -> Self {
        Village { protected: true, safe: true, defended: true, nearest: 90, farthest: 520 }
    }
}

impl Default for WorldPart {
    fn default() -> Self {
        WorldPart { grows: true }
    }
}

impl Default for PlacesPart {
    fn default() -> Self {
        PlacesPart { farthest: 2600 }
    }
}

impl Default for Fights {
    fn default() -> Self {
        Fights { strength: 1.0, more_per_player: 0.4, hushed_at_night: 1.0 }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if c.village.farthest < c.village.nearest || c.village.farthest > 20_000 {
            return Err("village.farthest must be at most 20000 and at least village.nearest".into());
        }
        if !(0.1..=20.0).contains(&c.fights.strength) {
            return Err("fights.strength must be between 0.1 and 20.0".into());
        }
        if !(0.0..=5.0).contains(&c.fights.more_per_player) || !(0.0..=10.0).contains(&c.fights.hushed_at_night) {
            return Err("fights.more_per_player must be 0..=5 and fights.hushed_at_night must be 0..=10".into());
        }
        Ok(c)
    }

    /// Reads the file; writes it first if there is none.
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::parse(&text).map_err(|e| format!("config.toml: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(FILE, DEFAULT).map_err(|e| format!("Failed to write config.toml: {e}"))?;
                Ok(Config::default())
            }
            Err(e) => Err(format!("Failed to read config.toml: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_file_says_the_defaults() {
        assert_eq!(Config::parse(DEFAULT).unwrap(), Config::default());
    }

    #[test]
    fn mistakes_are_told() {
        for bad in ["[village]\nnearest = 900", "[fights]\nstrength = 0.0", "[fights]\nmore = 1", "[places]\nfarthest = -1"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
    }
}
