//! The server owner's settings: `plugins/pangaea/config.toml`.

pub const DEFAULT: &str = r#"# Pangaea settings: the shape of new land. They are read when the server starts.
#
# Set them before the world is made. Land that is already there never changes, so a change
# later leaves cliffs where old land meets new.

# How wide continents are, roughly, in blocks (2000 to 60000).
continent_size = 9000
# How much of the world is land, from 0.1 to 0.9.
land = 0.5
# Islands in the oceans: 0 has none, 2 has many.
islands = 1.0
# How deep the open sea goes: 1 is about 80 blocks of water, 0 is vanilla's 30.
ocean_depth = 1.0

# Mountain ranges: how far apart they run, in blocks (3000 to 60000), how wide they are (0.3
# to 3) and how high (0.3 to 1.2; 1 has peaks near the top of the world).
range_spacing = 9000
range_width = 1.0
mountain_height = 1.0

# How wide hills, valleys and rivers are, and how large the climate zones biomes follow
# (1 is vanilla's size; 0.5 to 6).
valley_size = 2.5
climate_size = 1.3

# Single kinds of landscape.
# Rivers that go on through the mountains, underground.
underground_rivers = true
# Rivers of lava, deep down.
lava_rivers = true
# Steps of cliffs on high plains.
plateaus = true
# Rolling dunes in deserts.
dunes = true
# Pillars of stone in some jungles.
jungle_pillars = true
"#;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub continent_size: f64,
    pub land: f64,
    pub islands: f64,
    pub ocean_depth: f64,
    pub range_spacing: f64,
    pub range_width: f64,
    pub mountain_height: f64,
    pub valley_size: f64,
    pub climate_size: f64,
    pub underground_rivers: bool,
    pub lava_rivers: bool,
    pub plateaus: bool,
    pub dunes: bool,
    pub jungle_pillars: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            continent_size: 9000.0,
            land: 0.5,
            islands: 1.0,
            ocean_depth: 1.0,
            range_spacing: 9000.0,
            range_width: 1.0,
            mountain_height: 1.0,
            valley_size: 2.5,
            climate_size: 1.3,
            underground_rivers: true,
            lava_rivers: true,
            plateaus: true,
            dunes: true,
            jungle_pillars: true,
        }
    }
}

fn number(v: &str, lo: f64, hi: f64, to: &mut f64) -> Result<(), String> {
    match v.parse::<f64>() {
        Ok(n) if (lo..=hi).contains(&n) => {
            *to = n;
            Ok(())
        }
        _ => Err(format!("\"{v}\" is not a number from {lo} to {hi}")),
    }
}

fn flag(v: &str, to: &mut bool) -> Result<(), String> {
    *to = match v {
        "true" => true,
        "false" => false,
        _ => return Err(format!("\"{v}\" is neither true nor false")),
    };
    Ok(())
}

impl Config {
    /// Reads the settings; a line that is wrong keeps its default and is reported.
    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut problems = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                problems.push(format!("line {}: not `name = value`", n + 1));
                continue;
            };
            if let Err(e) = c.set(key.trim(), value.trim().trim_matches('"').trim()) {
                problems.push(format!("line {} ({}): {e}", n + 1, key.trim()));
            }
        }
        (c, problems)
    }

    fn set(&mut self, key: &str, v: &str) -> Result<(), String> {
        match key {
            "continent_size" => number(v, 2000.0, 60000.0, &mut self.continent_size),
            "land" => number(v, 0.1, 0.9, &mut self.land),
            "islands" => number(v, 0.0, 2.0, &mut self.islands),
            "ocean_depth" => number(v, 0.0, 1.0, &mut self.ocean_depth),
            "range_spacing" => number(v, 3000.0, 60000.0, &mut self.range_spacing),
            "range_width" => number(v, 0.3, 3.0, &mut self.range_width),
            "mountain_height" => number(v, 0.3, 1.2, &mut self.mountain_height),
            "valley_size" => number(v, 0.5, 6.0, &mut self.valley_size),
            "climate_size" => number(v, 0.5, 6.0, &mut self.climate_size),
            "underground_rivers" => flag(v, &mut self.underground_rivers),
            "lava_rivers" => flag(v, &mut self.lava_rivers),
            "plateaus" => flag(v, &mut self.plateaus),
            "dunes" => flag(v, &mut self.dunes),
            "jungle_pillars" => flag(v, &mut self.jungle_pillars),
            _ => Err("no such setting".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_and_the_defaults_agree() {
        assert_eq!(Config::parse(DEFAULT), (Config::default(), Vec::new()));
    }

    #[test]
    fn wrong_lines_are_reported() {
        let (c, p) = Config::parse("land = 2\ndunes = maybe\nislands = 0 # none\nhills = 3\nwhat");
        assert_eq!(c, Config { islands: 0.0, ..Config::default() });
        assert_eq!(p.len(), 4, "{p:?}");
    }
}
