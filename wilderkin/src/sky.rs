//! What the plugins for seasons and weather say. Both are optional: without them there are no
//! seasons, and the only thunderstorms are the game's.

use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Season {
    Spring,
    Summer,
    #[serde(alias = "fall")]
    Autumn,
    Winter,
}

#[derive(Deserialize)]
struct Now {
    season: Season,
    #[serde(default)]
    biomes: HashSet<String>,
}

#[derive(Deserialize)]
struct Storm {
    kind: String,
    dimension: String,
    x: f64,
    z: f64,
    radius: f64,
}

#[derive(Default)]
pub struct Sky {
    season: Option<Season>,
    biomes: HashSet<String>,
    storms: Vec<Storm>,
}

impl Sky {
    /// `seasons:now` of the plugin Seasons.
    pub fn seasons(&mut self, json: &str) -> Result<(), String> {
        let now: Now = serde_json::from_str(json).map_err(|e| format!("seasons:now: {e}"))?;
        (self.season, self.biomes) = (Some(now.season), now.biomes);
        Ok(())
    }
    pub fn no_seasons(&mut self) {
        self.season = None;
    }
    /// `tempest:storms` of the plugin Tempest.
    pub fn storms(&mut self, json: &str) -> Result<(), String> {
        self.storms = serde_json::from_str(json).map_err(|e| format!("tempest:storms: {e}"))?;
        self.storms.retain(|s| s.kind.contains("thunder") || s.kind.contains("supercell") || s.kind.contains("tornado") || s.kind.contains("hurricane"));
        Ok(())
    }
    pub fn no_storms(&mut self) {
        self.storms.clear();
    }
    /// The season in a biome, if it has any.
    pub fn season_in(&self, biome: &str) -> Option<Season> {
        self.season.filter(|_| self.biomes.contains(biome))
    }
    /// Whether there is a storm with thunder over a place of the overworld.
    pub fn thunders(&self, x: f64, z: f64) -> bool {
        self.storms.iter().any(|s| s.dimension.ends_with("overworld") && (x - s.x).hypot(z - s.z) < s.radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_what_the_others_say() {
        let mut s = Sky::default();
        s.seasons(r#"{"season":"winter","progress":0.4,"day":12,"days":40,"biomes":["minecraft:plains"]}"#).unwrap();
        assert_eq!((s.season_in("minecraft:plains"), s.season_in("minecraft:desert")), (Some(Season::Winter), None));
        s.storms(r#"[{"id":1,"kind":"thunderstorm","dimension":"overworld","x":0,"z":0,"radius":90,"edge":20,"strength":1.0},{"id":2,"kind":"rain","dimension":"overworld","x":900,"z":0,"radius":90,"strength":1.0}]"#).unwrap();
        assert!(s.thunders(50.0, 0.0) && !s.thunders(900.0, 0.0));
        assert!(s.seasons("{}").is_err());
    }
}
