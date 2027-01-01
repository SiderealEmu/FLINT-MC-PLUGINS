//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Undergrowth. A change takes a restart of the server.

# How the plants look that are there, everywhere, also in land you have long explored. Players get the new looks when
# they join again.
[looks]
# Short grass: "fuller" (costs as much to draw as the game's), "thick", "very_thick", or "off" for the game's own.
grass = "fuller"
# Tall grass as a thick clump up to the waist.
tall_grass = true
# The dry grass of deserts and badlands.
dry_grass = true
# How many flowers, mushrooms, ferns and corals stand on one block: 1 (the game's own look) to 4. Each more is more to draw.
flowers = 3
mushrooms = 3
ferns = 2
coral = 2
# Little shoots on moss carpets.
moss = true
# The roots and sprouts of the Nether.
nether = true
# Grass moves in the wind. (Flowers do if the plugin Daybreak is there.)
wind = true

# How much more grows in land that is made from now on: 1.0 as intended, 0 nothing more, 2.0 twice as much, up to 4.0.
[land]
grass = 1.0
flowers = 1.0
caves = 1.0
ocean = 1.0
nether = 1.0
end = 1.0
# The biomes that are very thick with grass, and how much of it they get.
very_thick = 1.0
very_thick_biomes = [
    "minecraft:savanna", "minecraft:sunflower_plains", "minecraft:sparse_jungle",
    "wildlands:grass_sea", "wildlands:prairie", "wildlands:wildflower_prairie", "wildlands:golden_savanna", "wildlands:reed_fen",
]
"#;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Grass {
    Off,
    Fuller,
    Thick,
    VeryThick,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub looks: Looks,
    pub land: Land,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Looks {
    pub grass: Grass,
    pub tall_grass: bool,
    pub dry_grass: bool,
    pub flowers: u8,
    pub mushrooms: u8,
    pub ferns: u8,
    pub coral: u8,
    pub moss: bool,
    pub nether: bool,
    pub wind: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Land {
    pub grass: f32,
    pub flowers: f32,
    pub caves: f32,
    pub ocean: f32,
    pub nether: f32,
    pub end: f32,
    pub very_thick: f32,
    pub very_thick_biomes: Vec<String>,
}

impl Default for Looks {
    fn default() -> Self {
        Looks { grass: Grass::Fuller, tall_grass: true, dry_grass: true, flowers: 3, mushrooms: 3, ferns: 2, coral: 2, moss: true, nether: true, wind: true }
    }
}

impl Default for Land {
    fn default() -> Self {
        let thick = ["minecraft:savanna", "minecraft:sunflower_plains", "minecraft:sparse_jungle", "wildlands:grass_sea", "wildlands:prairie", "wildlands:wildflower_prairie", "wildlands:golden_savanna", "wildlands:reed_fen"];
        Land { grass: 1.0, flowers: 1.0, caves: 1.0, ocean: 1.0, nether: 1.0, end: 1.0, very_thick: 1.0, very_thick_biomes: thick.map(String::from).to_vec() }
    }
}

/// What the owner wants, and why some of it cannot be had if it cannot.
pub fn read(text: &str) -> (Config, Option<String>) {
    let mut config = match toml::from_str::<Config>(text) {
        Ok(config) => config,
        Err(e) => return (Config::default(), Some(format!("config.toml is not read, all is as by default: {}", e.message()))),
    };
    let mut wrong = Vec::new();
    let l = &mut config.looks;
    for (name, n) in [("flowers", &mut l.flowers), ("mushrooms", &mut l.mushrooms), ("ferns", &mut l.ferns), ("coral", &mut l.coral)] {
        if !(1..=4).contains(n) {
            *n = (*n).clamp(1, 4);
            wrong.push(format!("looks.{name} is 1 to 4"));
        }
    }
    let l = &mut config.land;
    let amounts = [("grass", &mut l.grass), ("flowers", &mut l.flowers), ("caves", &mut l.caves), ("ocean", &mut l.ocean), ("nether", &mut l.nether), ("end", &mut l.end), ("very_thick", &mut l.very_thick)];
    for (name, n) in amounts {
        if !(0.0..=4.0).contains(n) {
            *n = if n.is_nan() { 1.0 } else { n.clamp(0.0, 4.0) };
            wrong.push(format!("land.{name} is 0 to 4"));
        }
    }
    let good = |b: &String| {
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.' | '/'));
        b.split_once(':').is_some_and(|(ns, name)| plain(ns) && plain(name))
    };
    let (fine, bad): (Vec<String>, Vec<String>) = std::mem::take(&mut l.very_thick_biomes).into_iter().partition(good);
    l.very_thick_biomes = fine;
    wrong.extend(bad.iter().map(|b| format!("\"{b}\" is no biome's name, as \"minecraft:plains\" is")));
    (config, (!wrong.is_empty()).then(|| format!("config.toml: {}", wrong.join("; "))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_the_defaults() {
        assert_eq!(read(DEFAULT), (Config::default(), None));
        assert_eq!(read(""), (Config::default(), None));
    }

    #[test]
    fn what_is_wrong_is_told_and_mended() {
        let (c, why) = read("[looks]\nflowers = 9\ngrass = \"very_thick\"\n[land]\nend = -1.0\nnether = nan\nvery_thick_biomes = [\"minecraft:plains\", \"Plains\"]");
        assert_eq!((c.looks.flowers, c.looks.grass, c.land.end, c.land.nether), (4, Grass::VeryThick, 0.0, 1.0));
        assert_eq!(c.land.very_thick_biomes, ["minecraft:plains"]);
        assert_eq!(why.unwrap().split(';').count(), 4);
        let (c, why) = read("[looks]\ngras = \"off\"");
        assert!(c == Config::default() && why.is_some());
    }
}
