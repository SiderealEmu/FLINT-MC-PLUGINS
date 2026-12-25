//! What the plugins for seasons and weather say. Both are optional: without them there are no
//! seasons and no storms.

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

impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
            Season::Winter => "winter",
        }
    }
}

/// The storms that matter to a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storm {
    Hail,
    Blizzard,
    Heat,
}

#[derive(Deserialize)]
struct Now {
    season: Season,
    #[serde(default)]
    biomes: HashSet<String>,
}

#[derive(Deserialize)]
struct Told {
    kind: String,
    dimension: String,
    x: f64,
    z: f64,
    radius: f64,
    strength: f64,
}

#[derive(Default)]
pub struct Sky {
    season: Option<Season>,
    biomes: HashSet<String>,
    storms: Vec<(Storm, Told)>,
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
        let told: Vec<Told> = serde_json::from_str(json).map_err(|e| format!("tempest:storms: {e}"))?;
        self.storms = told
            .into_iter()
            .filter_map(|t| {
                let kind = match t.kind.as_str() {
                    "hail" => Storm::Hail,
                    "blizzard" => Storm::Blizzard,
                    "heat" => Storm::Heat,
                    _ => return None,
                };
                Some((kind, t))
            })
            .collect();
        Ok(())
    }
    pub fn no_storms(&mut self) {
        self.storms.clear();
    }

    pub fn season(&self) -> Option<Season> {
        self.season
    }
    /// The season in a biome, if it has any.
    pub fn season_in(&self, biome: &str) -> Option<Season> {
        self.season.filter(|_| self.biomes.contains(biome))
    }
    pub fn has_storms(&self) -> bool {
        !self.storms.is_empty()
    }
    /// The storm over a place, where it is strong enough to do something.
    pub fn storm_at(&self, dimension: &str, x: f64, z: f64) -> Option<Storm> {
        self.storms
            .iter()
            .find(|(_, t)| t.dimension == dimension && t.radius > 0.0 && t.strength * (1.0 - ((x - t.x).hypot(z - t.z) / t.radius)) > 0.25)
            .map(|(kind, _)| *kind)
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
        assert!(s.seasons("{}").is_err() && s.season().is_some());
        s.no_seasons();
        assert_eq!(s.season_in("minecraft:plains"), None);

        s.storms(r#"[{"id":7,"kind":"hail","dimension":"minecraft:overworld","x":100.0,"z":0.0,"radius":100.0,"strength":0.8},
            {"id":8,"kind":"rain","dimension":"minecraft:overworld","x":900.0,"z":0.0,"radius":100.0,"strength":1.0}]"#)
            .unwrap();
        assert_eq!(s.storm_at("minecraft:overworld", 110.0, 0.0), Some(Storm::Hail));
        assert_eq!(s.storm_at("minecraft:overworld", 190.0, 0.0), None);
        assert_eq!(s.storm_at("minecraft:the_nether", 110.0, 0.0), None);
        assert_eq!(s.storm_at("minecraft:overworld", 900.0, 0.0), None);
        s.storms("[]").unwrap();
        assert!(!s.has_storms());
    }
}
