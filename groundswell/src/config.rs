//! The server owner's settings (`plugins/groundswell/config.toml`).

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Groundswell: waves on the oceans.
#
# Change something here, then: /plugins reload

# How high the crests of the open sea are, in blocks, when it is clear, when it rains and in a
# thunderstorm (1.5 to 8). Higher waves are also longer and faster.
clear = 5
rain = 6
thunder = 7.5

# How far from land, in blocks, the waves begin to grow, and how far out they are at their full
# height. Nearer to land than `begin` there are only small ones, half a block high.
begin = 12
full = 64

# How far round a player the sea moves, in blocks (48 to 160). Less is easier on phones.
reach = 104

# Whether waves lift boats, and whether they lift swimmers.
boats = true
swimmers = true

# Height of the sea: the y of its highest blocks of water.
sea_level = 62
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub clear: f64,
    pub rain: f64,
    pub thunder: f64,
    pub begin: f64,
    pub full: f64,
    pub reach: f64,
    pub boats: bool,
    pub swimmers: bool,
    pub sea_level: i32,
}

impl Default for Config {
    fn default() -> Config {
        Config { clear: 5.0, rain: 6.0, thunder: 7.5, begin: 12.0, full: 64.0, reach: 104.0, boats: true, swimmers: true, sea_level: 62 }
    }
}

pub fn read(text: &str) -> Result<Config, String> {
    let mut c: Config = toml::from_str(text).map_err(|e| e.message().to_string())?;
    let within = |v: &mut f64, lo: f64, hi: f64| *v = if v.is_nan() { lo } else { v.clamp(lo, hi) };
    for v in [&mut c.clear, &mut c.rain, &mut c.thunder] {
        within(v, 1.5, 8.0);
    }
    within(&mut c.begin, 8.0, 96.0);
    let begin = c.begin;
    within(&mut c.full, begin + 16.0, 128.0);
    within(&mut c.reach, 48.0, 160.0);
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_what_the_defaults_are() {
        assert_eq!(read(DEFAULT).unwrap(), Config::default());
        assert_eq!(read("").unwrap(), Config::default());
    }

    #[test]
    fn nonsense_is_refused_or_brought_within_bounds() {
        assert!(read("clera = 1").is_err());
        let c = read("clear = 90.0\nbegin = 90.0\nfull = 1.0\nreach = 500.0").unwrap();
        assert_eq!((c.clear, c.full, c.reach), (8.0, 106.0, 160.0));
    }
}
