//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Threshold. /threshold reload reads this again.

# How many blocks one sees into the other side, 8 to 64. More is more work for the server and for the players' games.
depth = 64
# From how far away one sees through a gate, in blocks. Farther off a Nether portal is purple as ever.
range = 28
# One sees through Nether portals too, and steps through them without waiting.
nether_portals = true
# A Nether portal that nobody has been through yet has no portal at its other end. true: the game makes it as soon as
# somebody comes near, so that one sees through from the start. false: when the first one goes through, as ever.
make_other_side = true
# Mobs, players and all else that is no block can be seen on the other side too.
mobs = true
# To try out: no shadows of your own world on what one sees of the Nether and the End, for Bedrock players with Vibrant
# Visuals. A dark shell around the picture, where the frame hides it, keeps the sun off. That is more work for their
# games. `/threshold shade` turns it on and off at once.
shade = false
# The widest and highest a doorway can be to be linked, 2 to 21.
largest = 9
# Players can link doorways with a Threshold Key. Without this only operators can.
players_link = true
# false: no loading screen on the way to the Nether and back. For Bedrock players, and for Java players with the newest
# version of the game or with Flint's companion mod; Java needs a Flint from 2026-12-27 on. A change holds from the next
# start of the server on.
nether_loading_screen = false
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub depth: i32,
    pub range: f64,
    pub nether_portals: bool,
    pub make_other_side: bool,
    pub mobs: bool,
    pub shade: bool,
    pub largest: i32,
    pub players_link: bool,
    pub nether_loading_screen: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { depth: 64, range: 28.0, nether_portals: true, make_other_side: true, mobs: true, shade: false, largest: 9, players_link: true, nether_loading_screen: false }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))?;
        Ok(Config { depth: c.depth.clamp(8, 64), range: c.range.clamp(4.0, 64.0), largest: c.largest.clamp(2, 21), ..c })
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
        assert!(Config::parse("deep = 3").is_err());
    }
}
