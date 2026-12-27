//! What other plugins say of the sky: which season it is (Seasons), and where which weather is
//! (Tempest).

use flint_plugin::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Storm {
    pub kind: String,
    pub dimension: String,
    pub x: f64,
    pub z: f64,
    pub radius: f64,
}

#[derive(Default)]
pub struct Sky {
    pub season: Option<String>,
    /// None: nobody but the game makes weather.
    storms: Option<Vec<Storm>>,
}

impl Storm {
    fn away(&self, at: &Location) -> f64 {
        (self.x - at.x).hypot(self.z - at.z)
    }
}

impl Sky {
    /// Whether a message was about the sky.
    pub fn hear(&mut self, topic: &str, payload: &str) -> bool {
        #[derive(Deserialize)]
        struct Now {
            season: String,
        }
        match topic {
            "seasons:now" => self.season = serde_json::from_str::<Now>(payload).ok().map(|n| n.season),
            "tempest:storms" => self.storms = serde_json::from_str(payload).ok(),
            _ => return false,
        }
        true
    }

    /// The plugins that run may be others now.
    pub fn without(&mut self, runs: impl Fn(&str) -> bool) {
        if !runs("seasons") {
            self.season = None;
        }
        if !runs("tempest") {
            self.storms = None;
        }
    }

    /// The kinds of weather somebody out in the open there is in.
    pub fn over(&self, at: &Location) -> Vec<String> {
        match &self.storms {
            Some(all) => all.iter().filter(|s| s.dimension == at.dimension.id() && s.away(at) < s.radius * 0.9).map(|s| s.kind.clone()).collect(),
            None if at.dimension != Dimension::Overworld => Vec::new(),
            None => match server::get_weather() {
                Weather::Clear => Vec::new(),
                Weather::Rain => vec!["rain".into()],
                Weather::Thunder => vec!["rain".into(), "thunderstorm".into()],
            },
        }
    }

    /// Where the nearest weather of these kinds is.
    pub fn nearest(&self, at: &Location, kinds: &[String]) -> Option<Location> {
        let of = |s: &&Storm| s.dimension == at.dimension.id() && kinds.contains(&s.kind);
        self.storms.iter().flatten().filter(of).min_by(|a, b| a.away(at).total_cmp(&b.away(at))).map(|s| Location { x: s.x, z: s.z, ..*at })
    }
}

/// Whether somebody looks at a point far off: not at what is under their nose, and nearly straight.
pub fn aims(eye: &Location, at: &Location) -> bool {
    let (dx, dz) = (at.x - eye.x, at.z - eye.z);
    let far = dx.hypot(dz);
    let (yaw, pitch) = ((-dx).atan2(dz).to_degrees(), (-(at.y - eye.y)).atan2(far).to_degrees());
    let turn = (yaw - eye.yaw as f64 + 540.0).rem_euclid(360.0) - 180.0;
    eye.dimension == at.dimension && (48.0..900.0).contains(&far) && turn.abs() < 6.0 && (pitch - eye.pitch as f64).abs() < 9.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storms_are_read_and_found() {
        let mut sky = Sky::default();
        let all = r#"[{"id":1,"kind":"hail","dimension":"minecraft:overworld","x":0.0,"z":300,"radius":100,"edge":40,"strength":1.0,"cover":1,"dark":1,"vx":0,"vz":0},
            {"id":2,"kind":"fog","dimension":"minecraft:overworld","x":10,"z":0,"radius":50}]"#;
        assert!(sky.hear("tempest:storms", all) && sky.hear("seasons:now", r#"{"season":"winter","progress":0.5,"biomes":[]}"#) && !sky.hear("maps:ready", ""));
        let here = Location::new(0.0, 64.0, 0.0);
        assert_eq!((sky.over(&here), sky.season.as_deref()), (vec!["fog".to_string()], Some("winter")));
        let hail = sky.nearest(&here, &["hail".into()]).unwrap();
        assert_eq!((hail.x, hail.z), (0.0, 300.0));
        assert!(sky.nearest(&here, &["tornado".into()]).is_none());
        sky.without(|p| p == "tempest");
        assert!(sky.season.is_none() && sky.storms.is_some());
    }

    #[test]
    fn one_looks_at_what_is_far_off() {
        let eye = |yaw, pitch| Location { yaw, pitch, ..Location::new(0.0, 100.0, 0.0) };
        let bell = Location::new(-200.0, 100.0, 0.0);
        assert!(aims(&eye(90.0, 0.0), &bell) && aims(&eye(-267.0, 4.0), &bell));
        assert!(!aims(&eye(-90.0, 0.0), &bell) && !aims(&eye(90.0, 40.0), &bell) && !aims(&eye(90.0, 0.0), &Location::new(-10.0, 100.0, 0.0)));
    }
}
