//! The server owner's settings: `plugins/biometitles/config.toml`.

use crate::names::short;
use crate::walk::Pace;
use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT: &str = r#"# Biome Titles configuration. Run /biometitles reload to apply changes.

# Only show titles the first time a player discovers a biome.
only_new = false
# Show the dimension name when entering another dimension (Nether, End, custom dimensions).
dimensions = true

# ----- timing -----
# Seconds a player must stay in a biome before its title appears.
settle_seconds = 1.5
# Cooldown (in seconds) before showing the same biome title again after leaving it.
repeat_seconds = 120
# Minimum seconds between consecutive biome titles.
gap_seconds = 8

# ----- animation -----
fade_in_seconds = 0.5
stay_seconds = 4.5
fade_out_seconds = 1.0

# ----- sounds -----
# Minecraft sound ID, or "" to disable.
new_sound = "minecraft:block.amethyst_block.chime"
sound = ""
dimension_sound = ""

# Biomes that never trigger a title, e.g.: ["river", "beach", "somepack:thicket"].
skip = []

# Custom display names and colours for biomes and dimensions.
# Valid colours: black, dark_blue, dark_green, dark_aqua, dark_red, dark_purple,
# gold, gray, dark_gray, blue, green, aqua, red, light_purple, yellow, white.
[names]
# "plains" = "The Green Fields"
# "somepack:moon" = "The Moon"

[colours]
# "plains" = "yellow"
"#;

/// The file the first version wrote. Where nobody changed it, the new one takes its place.
const FIRST: &str = include_str!("first_config.toml");

/// The text of the settings file.
pub fn text() -> String {
    let text = flint_plugin::config_text(DEFAULT);
    if text != FIRST {
        return text;
    }
    if let Err(e) = std::fs::write(flint_plugin::data_dir().join("config.toml"), DEFAULT) {
        flint_plugin::warn!("config.toml cannot be written: {e}");
    }
    DEFAULT.into()
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub only_new: bool,
    pub dimensions: bool,
    settle_seconds: f64,
    repeat_seconds: f64,
    gap_seconds: f64,
    fade_in_seconds: f64,
    stay_seconds: f64,
    fade_out_seconds: f64,
    pub new_sound: String,
    pub sound: String,
    pub dimension_sound: String,
    skip: Vec<String>,
    /// Says nothing any more; files of the first version have it.
    #[allow(dead_code)]
    big: Option<String>,
    names: HashMap<String, String>,
    colours: HashMap<String, String>,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            big: None,
            only_new: false,
            dimensions: true,
            settle_seconds: 1.5,
            repeat_seconds: 120.0,
            gap_seconds: 8.0,
            fade_in_seconds: 0.5,
            stay_seconds: 4.5,
            fade_out_seconds: 1.0,
            new_sound: "minecraft:block.amethyst_block.chime".into(),
            sound: String::new(),
            dimension_sound: String::new(),
            skip: Vec::new(),
            names: HashMap::new(),
            colours: HashMap::new(),
        }
    }
}

const COLOURS: [&str; 16] = [
    "black", "dark_blue", "dark_green", "dark_aqua", "dark_red", "dark_purple", "gold", "gray", "dark_gray", "blue", "green", "aqua", "red", "light_purple",
    "yellow", "white",
];

fn colour(name: &str) -> Option<char> {
    COLOURS.iter().position(|c| *c == name).and_then(|n| char::from_digit(n as u32, 16))
}

/// At most an hour, so that no setting is out of range.
fn ticks(seconds: f64) -> u32 {
    (seconds.clamp(0.0, 3600.0) * 20.0).round() as u32
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if let Some((biome, wrong)) = c.colours.iter().find(|(_, v)| colour(v).is_none()) {
            return Err(format!("invalid colour \"{wrong}\" for \"{biome}\"; expected one of: {}", COLOURS.join(", ")));
        }
        // Each is found by the short id, however it was written.
        c.skip = c.skip.iter().map(|b| short(b).to_string()).collect();
        c.names = c.names.into_iter().map(|(k, v)| (short(&k).to_string(), v)).collect();
        c.colours = c.colours.into_iter().map(|(k, v)| (short(&k).to_string(), v)).collect();
        Ok(c)
    }

    pub fn pace(&self) -> Pace {
        let t = |s| ticks(s) as u64;
        Pace { settle: t(self.settle_seconds), arrive: t(self.settle_seconds).max(60), repeat: t(self.repeat_seconds), gap: t(self.gap_seconds) }
    }

    /// Fade in, stay, fade out.
    pub fn times(&self) -> [u32; 3] {
        [ticks(self.fade_in_seconds), ticks(self.stay_seconds), ticks(self.fade_out_seconds)]
    }

    pub fn skips(&self, id: &str) -> bool {
        self.skip.iter().any(|b| b == short(id))
    }

    pub fn name(&self, id: &str) -> Option<&str> {
        self.names.get(short(id)).map(String::as_str)
    }

    pub fn colour(&self, id: &str) -> Option<char> {
        colour(self.colours.get(short(id))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_is_the_default() {
        assert_eq!(Config::parse(DEFAULT), Ok(Config::default()));
    }

    #[test]
    fn biomes_are_found_with_and_without_their_namespace() {
        let c = Config::parse("skip = [\"minecraft:river\"]\n[names]\nplains = \"Fields\"\n[colours]\n\"minecraft:plains\" = \"gold\"").unwrap();
        assert!(c.skips("minecraft:river") && c.skips("river") && !c.skips("mypack:river"));
        assert_eq!(c.name("minecraft:plains"), Some("Fields"));
        assert_eq!(c.colour("minecraft:plains"), Some('6'));
    }

    #[test]
    fn mistakes_are_told() {
        assert!(Config::parse(FIRST).is_ok(), "a file of the first version still reads");
        assert!(Config::parse("bigg = \"new\"").is_err());
        assert!(Config::parse("[colours]\nplains = \"pinkish\"").unwrap_err().contains("pinkish"));
        let c = Config::parse("stay_seconds = -4\nrepeat_seconds = 1e300").unwrap();
        assert_eq!((c.times()[1], c.pace().repeat), (0, 72000));
    }
}
