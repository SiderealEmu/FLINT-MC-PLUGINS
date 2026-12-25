//! The server owner's settings (`plugins/groundswell/config.toml`).

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Groundswell: waves on the oceans.
#
# Change something here, then: /plugins reload

# How high the crests of the open sea are, in blocks, when it is clear, when it rains and in a
# thunderstorm (1.5 to 14), counted from the deepest trough.
clear = 8
rain = 9.5
thunder = 12
# And in the worst storm of the weather plugin, Tempest (up to 20). With it the sea goes by its wind: flat in a
# dead calm, `clear` high on a usual day, `thunder` high in strong wind.
storm = 18

# How far from land, in blocks, the waves begin to grow, and how far out they are at their full
# height. Nearer to land than `begin` there are only small ones, one block high.
begin = 20
full = 80

# How far round a player the waves run at their full pace, in blocks (48 to 160). Less is easier on
# phones.
reach = 112

# How far away waves are to be seen at all, in blocks (up to 1024; 0: no farther than `reach`).
# Beyond `reach` they move slowly. No player sees them farther than their game shows the sea.
far = 512

# Whether waves carry boats.
boats = true

# Height of the sea: the y of its highest blocks of water.
sea_level = 62
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub clear: f64,
    pub rain: f64,
    pub thunder: f64,
    pub storm: f64,
    pub begin: f64,
    pub full: f64,
    pub reach: f64,
    pub far: f64,
    pub boats: bool,
    /// (From before 0.2, when a swimmer had to be carried.)
    pub swimmers: Option<bool>,
    pub sea_level: i32,
}

impl Default for Config {
    fn default() -> Config {
        Config { clear: 8.0, rain: 9.5, thunder: 12.0, storm: 18.0, begin: 20.0, full: 80.0, reach: 112.0, far: 512.0, boats: true, swimmers: None, sea_level: 62 }
    }
}

pub fn read(text: &str) -> Result<Config, String> {
    let mut c: Config = toml::from_str(text).map_err(|e| e.message().to_string())?;
    if c.swimmers.is_some() {
        // A file that 0.1 wrote: what nobody changed in it is as it is now.
        let new = Config::default();
        for (v, was, now) in [
            (&mut c.clear, 5.0, new.clear),
            (&mut c.rain, 6.0, new.rain),
            (&mut c.thunder, 7.5, new.thunder),
            (&mut c.begin, 12.0, new.begin),
            (&mut c.full, 64.0, new.full),
            (&mut c.reach, 104.0, new.reach),
        ] {
            if *v == was {
                *v = now;
            }
        }
    }
    let within = |v: &mut f64, lo: f64, hi: f64| *v = if v.is_nan() { lo } else { v.clamp(lo, hi) };
    for v in [&mut c.clear, &mut c.rain, &mut c.thunder] {
        within(v, 1.5, 14.0);
    }
    within(&mut c.storm, 1.5, 20.0);
    within(&mut c.begin, 8.0, 96.0);
    let begin = c.begin;
    within(&mut c.full, begin + 16.0, 128.0);
    within(&mut c.reach, 48.0, 160.0);
    within(&mut c.far, 0.0, 1024.0);
    c.far = c.far.max(c.reach);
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
    fn a_file_of_the_first_version_gets_the_new_heights() {
        let c = read("clear = 5\nrain = 3\nthunder = 7.5\nbegin = 12\nfull = 64\nreach = 104\nboats = true\nswimmers = true\nsea_level = 62").unwrap();
        assert_eq!((c.clear, c.rain, c.thunder, c.full, c.reach), (8.0, 3.0, 12.0, 80.0, 112.0));
        assert_eq!(read("clear = 5").unwrap().clear, 5.0);
    }

    #[test]
    fn nonsense_is_refused_or_brought_within_bounds() {
        assert!(read("clera = 1").is_err());
        let c = read("clear = 90.0\nbegin = 90.0\nfull = 1.0\nreach = 500.0\nfar = 0").unwrap();
        assert_eq!((c.clear, c.full, c.reach, c.far), (14.0, 106.0, 160.0, 160.0));
    }
}
