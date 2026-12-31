//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Caldera configuration. Run /volcano reload to apply changes ([land] changes take effect on restart).

# Allow volcanoes to erupt naturally. If false, eruptions only start via /volcano erupt.
erupts = true
# Average hours a player must spend near a volcano before it erupts (randomized).
hours = 3.0
# Minimum cooldown in hours after an eruption before the same volcano can erupt again.
rest_hours = 2.0
# Probability that an eruption is a giant eruption (0.0 to 1.0).
giant = 0.35
# Duration of an eruption in minutes, from initial blast until lava stops flowing.
minutes = 7.0

# Allow lava to flow down the mountain slopes. If false, lava stays inside the crater.
lava = true
# Maximum distance lava can flow from the crater, in blocks (64 to 320).
reach = 230
# Lava volume multiplier (0.1 to 4.0; 2.0 doubles the flow).
amount = 1.0
# Allow flowing lava to ignite flammable blocks like trees and wood.
burn = true
# Allow launched volcanic boulders to create impact craters. If false, they burst without breaking blocks.
rocks_break = true

# Protected radius around world spawn where eruptions cannot burn or destroy blocks.
spare_spawn = 64
# Additional protected areas: "x z radius" or "dimension x z radius". You can also use /volcano protect in-game.
spare = []

# Screen-shake intensity during eruptions (0.0 to 1.0).
shaking = 1.0

[land]
# Volcano spawn rate multiplier in newly generated terrain (2.0 doubles it, 0.0 disables it).
volcanoes = 1.0
# Volcanic island spawn rate multiplier in oceans.
islands = 1.0
"#;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub erupts: bool,
    pub hours: f64,
    pub rest_hours: f64,
    pub giant: f64,
    pub minutes: f64,
    pub lava: bool,
    pub reach: i32,
    pub amount: f64,
    pub burn: bool,
    pub rocks_break: bool,
    pub spare_spawn: i32,
    pub spare: Vec<String>,
    pub shaking: f64,
    pub land: Land,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Land {
    pub volcanoes: f64,
    pub islands: f64,
}

impl Default for Land {
    fn default() -> Land {
        Land { volcanoes: 1.0, islands: 1.0 }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config {
            erupts: true,
            hours: 3.0,
            rest_hours: 2.0,
            giant: 0.35,
            minutes: 7.0,
            lava: true,
            reach: 230,
            amount: 1.0,
            burn: true,
            rocks_break: true,
            spare_spawn: 64,
            spare: Vec::new(),
            shaking: 1.0,
            land: Land::default(),
        }
    }
}

impl Config {
    pub fn read(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {}", e.message()))?;
        let within = |v: &mut f64, lo: f64, hi: f64| *v = if v.is_nan() { lo } else { v.clamp(lo, hi) };
        within(&mut c.hours, 0.05, 10_000.0);
        within(&mut c.rest_hours, 0.0, 10_000.0);
        within(&mut c.giant, 0.0, 1.0);
        within(&mut c.minutes, 1.0, 60.0);
        within(&mut c.amount, 0.1, 4.0);
        within(&mut c.shaking, 0.0, 1.0);
        within(&mut c.land.volcanoes, 0.0, 10.0);
        within(&mut c.land.islands, 0.0, 10.0);
        c.reach = c.reach.clamp(64, 320);
        c.spare_spawn = c.spare_spawn.clamp(0, 10_000);
        if let Some(bad) = c.spare.iter().find(|s| spared(s).is_none()) {
            return Err(format!("config.toml: spare has \"{bad}\", which is not \"x z radius\" or \"dimension x z radius\""));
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

/// A place that stays whole: its dimension, middle and radius.
#[derive(Clone, Debug, PartialEq)]
pub struct Spare {
    pub dimension: String,
    pub x: i32,
    pub z: i32,
    pub radius: i32,
}

impl Spare {
    /// How many blocks a place is outside of it; less than 0 inside.
    pub fn off(&self, x: i32, z: i32) -> i32 {
        (((x - self.x) as f64).hypot((z - self.z) as f64)) as i32 - self.radius
    }
}

impl std::fmt::Display for Spare {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {} {} {}", self.dimension, self.x, self.z, self.radius)
    }
}

/// `x z radius` or `dimension x z radius`.
pub fn spared(text: &str) -> Option<Spare> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (dimension, rest) = match words.len() {
        3 => ("minecraft:overworld", &words[..]),
        4 => (words[0], &words[1..]),
        _ => return None,
    };
    let n = |i: usize| rest[i].parse::<i32>().ok();
    Some(Spare { dimension: dimension.to_string(), x: n(0)?, z: n(1)?, radius: n(2).filter(|r| *r >= 0)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_what_the_defaults_are() {
        assert_eq!(Config::read(DEFAULT).unwrap(), Config::default());
        assert_eq!(Config::read("").unwrap(), Config::default());
    }

    #[test]
    fn nonsense_is_refused_or_brought_within_bounds() {
        assert!(Config::read("lavva = true").is_err() && Config::read("spare = [\"here\"]").is_err());
        let c = Config::read("reach = 5000\nminutes = 0\nspare = [\"10 -20 30\"]").unwrap();
        assert_eq!((c.reach, c.minutes), (320, 1.0));
    }

    #[test]
    fn places_that_stay_whole_are_read() {
        let s = spared("minecraft:overworld 10 -20 30").unwrap();
        assert_eq!(Some(s.clone()), spared("10 -20 30"));
        assert_eq!(spared(&s.to_string()), Some(s.clone()));
        assert_eq!((s.off(10, -20), s.off(50, -20)), (-30, 10));
        assert_eq!((spared("1 2"), spared("1 2 -3"), spared("a b c")), (None, None, None));
    }
}
