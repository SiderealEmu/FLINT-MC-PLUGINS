//! The wind at a place, for plugins that the plugin Tempest's wind is to move: sails, airships. Without Tempest there
//! is none here, and each plugin goes by what it had before.
//!
//! `Storms` is the same for the storms themselves (topic `STORMS`).
//!
//! Hand `hear` what comes with the topic `TOPIC` from the plugin `tempest`, and publish `ASK` once at the start.

use serde::Deserialize;

pub const TOPIC: &str = "tempest:wind";
pub const ASK: &str = "tempest:ask";
pub const STORMS: &str = "tempest:storms";
/// It tells of the wind once a minute at least. After so many ticks of silence it is gone.
const SILENT: u64 = 3600;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Told {
    gone: bool,
    dimension: String,
    x: f64,
    z: f64,
    strength: f64,
    patches: Vec<Patch>,
}

/// A storm (or a calm) with a wind of its own, which drifts by so many blocks a second.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Patch {
    x: f64,
    z: f64,
    radius: f64,
    edge: f64,
    to_x: f64,
    to_z: f64,
    strength: f64,
    vx: f64,
    vz: f64,
}

/// The wind over the overworld.
#[derive(Default)]
pub struct Winds {
    told: Option<(Told, u64)>,
}

impl Winds {
    /// Takes what Tempest tells, at the tick `now`.
    pub fn hear(&mut self, payload: &str, now: u64) -> Result<(), String> {
        let told: Told = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        if told.gone {
            self.told = None;
        } else if told.dimension == "minecraft:overworld" {
            self.told = Some((told, now));
        }
        Ok(())
    }

    /// Where it blows to at a place in the overworld (x and z), as long as it is strong: 0 is dead calm, 0.3 a usual
    /// day, 1 the worst storm. None without Tempest.
    pub fn at(&self, x: f64, z: f64, now: u64) -> Option<[f64; 2]> {
        let (told, since) = self.told.as_ref()?;
        let ticks = now.saturating_sub(*since);
        if ticks > SILENT {
            return None;
        }
        let seconds = ticks as f64 / 20.0;
        let open = [told.x * told.strength, told.z * told.strength];
        let wind = told.patches.iter().fold(open, |w, p| {
            let far = (x - p.x - p.vx * seconds).hypot(z - p.z - p.vz * seconds);
            let share = share(p.radius - far, p.edge);
            [w[0] * (1.0 - share) + p.to_x * p.strength * share, w[1] * (1.0 - share) + p.to_z * p.strength * share]
        });
        wind.iter().all(|v| v.is_finite()).then_some(wind)
    }
}

/// A storm of Tempest's, as it was told.
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Storm {
    /// `thunderstorm`, `hail`...: the README of Tempest has them all.
    pub kind: String,
    dimension: String,
    x: f64,
    z: f64,
    radius: f64,
    edge: f64,
    strength: f64,
    vx: f64,
    vz: f64,
}

/// The storms over the overworld.
#[derive(Default)]
pub struct Storms {
    told: Option<(Vec<Storm>, u64)>,
}

impl Storms {
    /// Takes what Tempest tells, at the tick `now`.
    pub fn hear(&mut self, payload: &str, now: u64) -> Result<(), String> {
        let mut all: Vec<Storm> = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        all.retain(|s| s.dimension == "minecraft:overworld");
        self.told = Some((all, now));
        Ok(())
    }

    /// Whether Tempest is there and tells.
    pub fn known(&self, now: u64) -> bool {
        self.told.as_ref().is_some_and(|(_, since)| now.saturating_sub(*since) <= SILENT)
    }

    /// The storm that is strongest at a place in the overworld, and how strong it is there, from 0 to 1.
    pub fn at(&self, x: f64, z: f64, now: u64) -> Option<(&Storm, f64)> {
        let (all, since) = self.told.as_ref()?;
        let ticks = now.saturating_sub(*since);
        if ticks > SILENT {
            return None;
        }
        let seconds = ticks as f64 / 20.0;
        let here = |s: &Storm| s.strength * share(s.radius - (x - s.x - s.vx * seconds).hypot(z - s.z - s.vz * seconds), s.edge);
        all.iter().map(|s| (s, here(s))).filter(|(_, h)| *h > 0.0).max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// How much there is of a storm so many blocks inside its rim.
fn share(inside: f64, edge: f64) -> f64 {
    let t = (inside / edge.max(1.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storms_drift_and_the_strongest_counts() {
        let mut s = Storms::default();
        assert!(s.at(0.0, 0.0, 0).is_none());
        s.hear(r#"[{"id":1,"kind":"rain","dimension":"minecraft:overworld","x":0,"z":0,"radius":300,"edge":100,"strength":0.5,"cover":1,"dark":0.4,"vx":0,"vz":0},
            {"id":2,"kind":"hail","dimension":"minecraft:overworld","x":400,"z":0,"radius":200,"edge":70,"strength":1,"vx":-2,"vz":0}]"#, 100).unwrap();
        assert_eq!(s.at(0.0, 0.0, 100).map(|(s, h)| (s.kind.as_str(), h)), Some(("rain", 0.5)));
        assert_eq!(s.at(0.0, 0.0, 3600).map(|(s, _)| s.kind.as_str()), Some("hail"));
        assert!(s.at(-900.0, 0.0, 100).is_none() && s.at(0.0, 0.0, 9000).is_none());
        s.hear("[]", 200).unwrap();
        assert!(s.at(0.0, 0.0, 200).is_none() && s.hear("{", 0).is_err());
    }

    const TOLD: &str = r#"{"dimension":"minecraft:overworld","x":0,"z":-1,"strength":0.3,"cover":0.5,"patches":[
        {"id":7,"x":1000,"z":0,"radius":600,"edge":250,"to_x":1,"to_z":0,"strength":1,"vx":20,"vz":0}]}"#;

    #[test]
    fn a_storm_has_a_wind_of_its_own_and_drifts() {
        let mut w = Winds::default();
        assert_eq!(w.at(0.0, 0.0, 0), None);
        w.hear(TOLD, 100).unwrap();
        assert_eq!(w.at(0.0, 0.0, 100), Some([0.0, -0.3]));
        assert_eq!(w.at(1000.0, 0.0, 100), Some([1.0, 0.0]));
        // Forty seconds later it is 800 blocks further.
        assert_eq!(w.at(1000.0, 0.0, 900), Some([0.0, -0.3]));
        assert_eq!(w.at(1800.0, 0.0, 900), Some([1.0, 0.0]));
        // Between the two it turns from one to the other.
        let edge = w.at(525.0, 0.0, 100).unwrap();
        assert!(edge[0] > 0.3 && edge[0] < 0.7 && edge[1] < -0.1, "{edge:?}");
    }

    #[test]
    fn it_ends_when_tempest_does() {
        let mut w = Winds::default();
        w.hear(TOLD, 0).unwrap();
        w.hear(r#"{"dimension":"minecraft:the_nether","strength":1}"#, 1).unwrap();
        assert!(w.at(0.0, 0.0, 3600).is_some() && w.at(0.0, 0.0, 3601).is_none());
        w.hear("{\"gone\":true}", 5).unwrap();
        assert!(w.at(0.0, 0.0, 6).is_none() && w.hear("no", 0).is_err());
    }
}
