//! How high the wind lets the sea run, and where. The weather plugin (Tempest) tells of its wind; without
//! it the sea goes by the world's own weather. A sea is slow to follow: it takes a minute or more to build
//! up, and as long to lie down again.

use crate::config::Config;
use serde::Deserialize;

/// What Tempest tells of, and what it is asked with.
pub const TOPIC: &str = "tempest:wind";
pub const ASK: &str = "tempest:ask";
/// It tells of the wind about once a minute at least. After so many ticks of silence it is gone.
const SILENT: u64 = 3600;
/// Blocks a tick by which the height changes.
const TURNS: f64 = 0.01;
/// How much of itself a storm (or a calm) that came or went gains or loses each tick.
const COMES: f64 = 1.0 / 1200.0;

/// The wind of one dimension. (What it does not know is passed over: there may be more in it one day.)
#[derive(Deserialize, Default)]
#[serde(default)]
struct Told {
    gone: bool,
    dimension: String,
    strength: f64,
    patches: Vec<ToldPatch>,
}

#[derive(Deserialize)]
struct ToldPatch {
    id: i64,
    x: f64,
    z: f64,
    radius: f64,
    #[serde(default)]
    edge: f64,
    strength: f64,
    #[serde(default)]
    vx: f64,
    #[serde(default)]
    vz: f64,
}

/// A round part of the sea with a height of its own.
struct Patch {
    id: i64,
    x: f64,
    z: f64,
    radius: f64,
    edge: f64,
    /// Blocks a tick.
    drift: (f64, f64),
    high: f64,
    goal: f64,
    /// How much of it there is by now, and whether it is still told of.
    part: f64,
    stays: bool,
}

impl Patch {
    fn share(&self, x: f64, z: f64) -> f64 {
        // (Most places are deep in it or far out of it. `hypot` is slow in WASM.)
        let (dx, dz) = (x - self.x, z - self.z);
        let (far, deep) = (dx * dx + dz * dz, self.radius - self.edge);
        if far >= self.radius * self.radius {
            return 0.0;
        }
        if deep > 0.0 && far <= deep * deep {
            return self.part;
        }
        let far = far.sqrt();
        let t = ((self.radius - far) / self.edge).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t) * self.part
    }
}

pub struct Wind {
    /// How high the sea is by now, from the lowest trough to the highest crest, where no patch is.
    high: f64,
    patches: Vec<Patch>,
    /// What Tempest said of the open sea, and when. None: it is not there.
    told: Option<(f64, u64)>,
}

/// How high the sea runs with a wind so strong: 0 is dead calm, 0.3 a usual day, 1 the worst storm.
fn high(strength: f64, c: &Config) -> f64 {
    let points = [(0.0, 0.0), (0.3, c.clear), (0.6, c.thunder.max(c.clear)), (1.0, c.storm.max(c.clear))];
    let s = if strength.is_finite() { strength.clamp(0.0, 1.0) } else { 0.3 };
    let i = points.iter().skip(1).take(2).filter(|p| s > p.0).count();
    let (a, b) = (points[i], points[i + 1]);
    a.1 + (b.1 - a.1) * (s - a.0) / (b.0 - a.0)
}

impl Wind {
    pub fn new(high: f64) -> Wind {
        Wind { high, patches: Vec::new(), told: None }
    }

    /// Hears what Tempest tells.
    pub fn hear(&mut self, payload: &str, now: u64, c: &Config) -> Result<(), String> {
        let told: Told = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        if told.gone {
            self.forget();
            return Ok(());
        }
        if told.dimension != "minecraft:overworld" {
            return Ok(());
        }
        // (The first time the sea is at once as it says: nobody has seen another one yet.)
        let first = self.told.is_none() && self.patches.is_empty();
        self.told = Some((high(told.strength, c), now));
        if first {
            self.high = high(told.strength, c);
        }
        self.patches.iter_mut().for_each(|p| p.stays = false);
        for t in told.patches {
            let goal = high(t.strength, c);
            let at = self.patches.iter().position(|p| p.id == t.id).unwrap_or_else(|| {
                let part = if first { 1.0 } else { 0.0 };
                self.patches.push(Patch { id: t.id, x: 0.0, z: 0.0, radius: 0.0, edge: 1.0, drift: (0.0, 0.0), high: goal, goal, part, stays: true });
                self.patches.len() - 1
            });
            let p = &mut self.patches[at];
            (p.x, p.z, p.radius, p.edge) = (t.x, t.z, t.radius, t.edge.max(32.0));
            (p.drift, p.goal, p.stays) = ((t.vx / 20.0, t.vz / 20.0), goal, true);
        }
        Ok(())
    }

    /// Tempest is gone.
    fn forget(&mut self) {
        self.told = None;
        self.patches.iter_mut().for_each(|p| p.stays = false);
    }

    /// A tick goes by. `weather`: how high the sea runs in the world's own weather.
    pub fn blow(&mut self, now: u64, weather: impl FnOnce() -> f64) {
        if self.told.is_some_and(|t| now > t.1 + SILENT) {
            self.forget();
        }
        let near = |v: &mut f64, goal: f64| *v += (goal - *v).clamp(-TURNS, TURNS);
        near(&mut self.high, self.told.map_or_else(weather, |t| t.0));
        for p in &mut self.patches {
            near(&mut p.high, p.goal);
            p.x += p.drift.0;
            p.z += p.drift.1;
            p.part = (p.part + if p.stays { COMES } else { -COMES }).clamp(0.0, 1.0);
        }
        self.patches.retain(|p| p.stays || p.part > 0.0);
    }

    /// How high the sea runs at a place, from the lowest trough to the highest crest.
    pub fn high(&self, x: f64, z: f64) -> f64 {
        self.patches.iter().fold(self.high, |high, p| high + (p.high - high) * p.share(x, z))
    }

    /// The same where it is even all over a chunk with this middle.
    pub fn even(&self, x: f64, z: f64) -> Option<f64> {
        let all = |p: &Patch| {
            let (dx, dz, deep) = (x - p.x, z - p.z, p.radius - p.edge - 16.0);
            let (far, out) = (dx * dx + dz * dz, p.radius + 16.0);
            far > out * out || deep > 0.0 && far < deep * deep
        };
        self.patches.iter().all(all).then(|| self.high(x, z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORM: &str = r#"{"dimension":"minecraft:overworld","x":0.8,"z":-0.6,"strength":0.3,"new":1,"patches":[
        {"id":7,"x":1000,"z":0,"radius":600,"edge":250,"to_x":1,"to_z":0,"strength":1,"vx":20,"vz":0},
        {"id":8,"x":-1000,"z":0,"radius":300,"edge":100,"to_x":1,"to_z":0,"strength":0}]}"#;

    #[test]
    fn a_storm_is_high_a_calm_is_flat() {
        let c = Config::default();
        assert_eq!([0.0, 0.3, 0.6, 1.0, 7.0].map(|s| high(s, &c)), [0.0, c.clear, c.thunder, c.storm, c.storm]);
        let mut w = Wind::new(c.clear);
        w.hear(STORM, 5, &c).unwrap();
        assert_eq!([0.0, 1000.0, -1000.0].map(|x| w.high(x, 0.0)), [c.clear, c.storm, 0.0]);
        let edge = w.high(520.0, 0.0);
        assert!(edge > c.clear + 1.0 && edge < c.storm - 1.0, "{edge}");
        assert_eq!((w.even(0.0, 0.0), w.even(500.0, 0.0)), (Some(c.clear), None));
        // It drifts on by itself.
        (0..400).for_each(|i| w.blow(6 + i, || 0.0));
        assert_eq!((w.high(1000.0, 0.0), w.high(1400.0, 0.0)), (w.high(1800.0, 0.0), c.storm));
    }

    #[test]
    fn it_takes_its_time() {
        let c = Config::default();
        let mut w = Wind::new(c.clear);
        w.hear(r#"{"dimension":"minecraft:overworld","strength":0.3}"#, 0, &c).unwrap();
        w.hear(STORM, 1, &c).unwrap();
        w.hear(r#"{"dimension":"minecraft:the_nether","strength":0}"#, 1, &c).unwrap();
        assert_eq!(w.high(1000.0, 0.0), c.clear);
        let mut was = c.clear;
        for i in 0..1500 {
            w.blow(2 + i, || 0.0);
            let h = w.high(1000.0 + i as f64, 0.0);
            assert!((h - was).abs() < 0.05);
            was = h;
        }
        assert_eq!(was, c.storm);
        // Nothing is heard of it any more: the world's weather counts again.
        for i in 0..6000 {
            w.blow(1500 + i, || c.rain);
        }
        assert!((w.high(1000.0, 0.0) - c.rain).abs() < 1e-6 && w.patches.is_empty());
        w.hear("{\"gone\":true}", 0, &c).unwrap();
        assert!(w.hear("no", 0, &c).is_err());
    }
}
