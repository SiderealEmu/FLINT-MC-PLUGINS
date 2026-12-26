//! What Tempest tells of the weather (`tempest:storms`, `tempest:wind`), and the clouds that belong to it: every
//! storm has a field of its own that goes along with it, so that no rain falls from an open sky.

use crate::shape::{KINDS, SHEETS, chance};
use crate::sky::CUBE;
use serde::Deserialize;

/// Blocks between two sheets of a storm's cover. (A sheet is 192 wide, so they leave no gap.)
const APART: f64 = 140.0;
/// The clouds reach so many blocks further than the rain.
const RIM: f64 = 70.0;
/// Blocks between the underside of a storm's clouds and that of fair weather's, which is higher.
pub const LOWER: f64 = 40.0;
/// As far as a storm may be from where it was thought to be before its clouds are moved over.
const OFF: f64 = 3.0;
/// Blocks a second that the strongest wind there is takes fair weather's clouds along.
const FASTEST: f64 = 2.5;

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Storm {
    pub id: u64,
    #[serde(default)]
    dimension: String,
    pub x: f64,
    pub z: f64,
    radius: f64,
    #[serde(default)]
    edge: f64,
    strength: f64,
    /// How much of the sky is cloud, and how dark that is.
    #[serde(default)]
    cover: f64,
    #[serde(default)]
    dark: f64,
    #[serde(default)]
    pub vx: f64,
    #[serde(default)]
    pub vz: f64,
}

#[derive(Deserialize, Debug)]
struct Wind {
    #[serde(default)]
    x: f64,
    #[serde(default)]
    z: f64,
    #[serde(default)]
    strength: f64,
    cover: Option<f64>,
    #[serde(default)]
    gone: bool,
}

/// One cloud of a storm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    /// Its place in the storm's field, and whether it is a tower on top of the cover.
    pub key: (u64, i32, i32, bool),
    pub kind: usize,
    pub tone: usize,
    pub turns: u8,
    /// The middle of its underside: `y` above that of all storm clouds.
    pub at: [f64; 3],
    /// The way it goes, in blocks a second.
    pub way: [f64; 2],
}

/// The game's own weather, where no Tempest is: the same everywhere, and it goes with the wind.
pub fn everywhere(thunder: bool, at: [f64; 2], way: [f64; 2]) -> Storm {
    Storm { id: 0, dimension: String::new(), x: at[0], z: at[1], radius: 1e9, edge: 1.0, strength: 1.0, cover: 1.0, dark: if thunder { 0.9 } else { 0.45 }, vx: way[0], vz: way[1] }
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Storm {
    /// How much of the sky over a place its clouds take, 0 to 1. They are there before it rains.
    pub fn over(&self, x: f64, z: f64) -> f64 {
        let inside = (self.radius + RIM - (x - self.x).hypot(z - self.z)) / (RIM + self.edge * 0.5).max(1.0);
        self.cover * smooth(inside * 1.6) * (self.strength * 4.0).min(1.0)
    }

    pub fn tone(&self) -> usize {
        match self.dark {
            d if d < 0.2 => 0,
            d if d < 0.6 => 1,
            _ => 2,
        }
    }

    /// Its clouds within `reach` of a place.
    pub fn clouds(&self, x: f64, z: f64, reach: f64) -> impl Iterator<Item = Cloud> {
        let to = |v: f64| (v / APART).round() as i32;
        let (dx, dz) = (x - self.x, z - self.z);
        let nobody = self.cover <= 0.0 || dx.hypot(dz) > self.radius + RIM + reach;
        let across = if nobody { 1..=0 } else { to(dx - reach)..=to(dx + reach) };
        across.flat_map(move |i| (to(dz - reach)..=to(dz + reach)).map(move |j| (i, j))).flat_map(move |(i, j)| {
            let pick = |n: u32| chance(4513 * (n + 1) + self.id as u32, i, j);
            let [cx, cz] = [i, j].map(|v| v as f64 * APART);
            let (cx, cz) = (self.x + cx + (pick(1) - 0.5) * 30.0, self.z + cz + (pick(2) - 0.5) * 30.0);
            let much = self.over(cx, cz);
            let there = (cx - x).hypot(cz - z) <= reach && pick(0) < much;
            let cloud = |tower: bool, kind: usize, up: f64| Cloud {
                key: (self.id, i, j, tower),
                kind,
                tone: self.tone(),
                turns: (pick(3) * 4.0) as u8 % 4,
                at: [cx, up * CUBE, cz],
                way: [self.vx, self.vz],
            };
            let sheet = cloud(false, SHEETS + (pick(4) * 2.0) as usize % 2, (pick(5) * 3.0).floor());
            // What is dark has towers on it, for those who see it come.
            let tower = cloud(true, SHEETS - 1 - (pick(6) * 2.0) as usize % 2, 2.0);
            [there.then_some(sheet), (there && self.tone() == 2 && pick(7) < 0.22).then_some(tower)].into_iter().flatten()
        })
    }
}

/// The weather as Tempest last told it.
#[derive(Default)]
pub struct Told {
    /// None: there is no Tempest, and the game's own weather counts.
    storms: Option<Vec<Storm>>,
    /// Which way fair weather's clouds go, in blocks a second, and how cloudy it is (0 to 1).
    wind: Option<([f64; 2], f64)>,
}

impl Told {
    pub fn storms(&self) -> Option<&[Storm]> {
        self.storms.as_deref()
    }

    pub fn wind(&self) -> Option<([f64; 2], f64)> {
        self.wind
    }

    /// They go on by themselves from one message to the next.
    pub fn pass(&mut self, secs: f64) {
        for s in self.storms.iter_mut().flatten() {
            s.x += s.vx * secs;
            s.z += s.vz * secs;
        }
    }

    pub fn hear_storms(&mut self, text: &str) -> Result<(), String> {
        let mut new: Vec<Storm> = serde_json::from_str(text).map_err(|e| e.to_string())?;
        new.retain(|s| s.dimension.is_empty() || s.dimension == "minecraft:overworld");
        for s in &mut new {
            // Places are told in whole blocks: where it was thought to be is the smoother way.
            if let Some(o) = self.storms.iter().flatten().find(|o| o.id == s.id && (o.x - s.x).hypot(o.z - s.z) < OFF) {
                (s.x, s.z) = (o.x, o.z);
            }
        }
        self.storms = Some(new);
        Ok(())
    }

    pub fn hear_wind(&mut self, text: &str) -> Result<(), String> {
        let w: Wind = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if w.gone {
            *self = Told::default();
        } else {
            self.wind = Some(([w.x, w.z].map(|v| v * w.strength * FASTEST), w.cover.unwrap_or(0.35)));
        }
        Ok(())
    }
}

const _: () = assert!(SHEETS + 2 == KINDS.len());

#[cfg(test)]
mod tests {
    use super::*;

    fn storm(cover: f64, dark: f64, strength: f64) -> Storm {
        let mut t = Told::default();
        // As Tempest writes it.
        let text = format!(
            r#"[{{"id":7,"kind":"rain","dimension":"minecraft:overworld","x":100.0,"z":-50.0,"radius":200.0,"edge":70.0,"strength":{strength},"cover":{cover},"dark":{dark},"vx":0.5,"vz":-0.2}}]"#
        );
        t.hear_storms(&text).unwrap();
        t.storms().unwrap()[0].clone()
    }

    /// How much of the sky over the rain is cloud, by the middles of the clouds' cubes.
    fn covered(s: &Storm) -> f64 {
        let clouds: Vec<Cloud> = s.clouds(s.x, s.z, 600.0).filter(|c| !c.key.3).collect();
        let spots: Vec<(f64, f64)> = (-20..=20).flat_map(|i| (-20..=20).map(move |j| (i as f64 * 10.0, j as f64 * 10.0))).filter(|p| p.0.hypot(p.1) < 200.0).collect();
        let under = |p: &&(f64, f64)| {
            clouds.iter().any(|c| {
                let shape = crate::shape::cubes(&KINDS[c.kind]);
                let to = |v: f64| (v / CUBE).floor() as i32 + 24;
                (0..5).any(|y| shape.has([to(s.x + p.0 - c.at[0]), y, to(s.z + p.1 - c.at[2])]))
            })
        };
        spots.iter().filter(under).count() as f64 / spots.len() as f64
    }

    #[test]
    fn it_rains_from_clouds_only() {
        assert!(covered(&storm(1.0, 0.45, 0.8)) > 0.97, "{}", covered(&storm(1.0, 0.45, 0.8)));
        assert!(covered(&storm(1.0, 0.9, 0.3)) > 0.97);
        assert!((0.5..1.0).contains(&covered(&storm(0.8, 0.25, 0.8))));
        assert_eq!(storm(0.0, 0.0, 1.0).clouds(100.0, -50.0, 400.0).count(), 0);
        assert_eq!(storm(1.0, 0.5, 1.0).clouds(2000.0, -50.0, 400.0).count(), 0);
        let own = everywhere(true, [5000.0, 5000.0], [0.0; 2]);
        assert!(own.clouds(0.0, 0.0, 384.0).count() > 20);
    }

    #[test]
    fn a_storm_keeps_its_clouds_on_its_way() {
        let mut t = Told::default();
        t.hear_storms(r#"[{"id":1,"x":0,"z":0,"radius":300,"edge":100,"strength":1,"cover":1,"dark":0.9,"vx":1,"vz":0}]"#).unwrap();
        let first: Vec<Cloud> = t.storms().unwrap()[0].clouds(0.0, 0.0, 300.0).collect();
        t.pass(1.4);
        t.hear_storms(r#"[{"id":1,"x":1,"z":0,"radius":300,"edge":100,"strength":1,"cover":1,"dark":0.9,"vx":1,"vz":0}]"#).unwrap();
        let s = t.storms().unwrap()[0].clone();
        assert_eq!(s.x, 1.4);
        let then: Vec<Cloud> = s.clouds(1.4, 0.0, 300.0).collect();
        assert_eq!(first.iter().map(|c| c.key).collect::<Vec<_>>(), then.iter().map(|c| c.key).collect::<Vec<_>>());
        assert!(first.iter().zip(&then).all(|(a, b)| (b.at[0] - a.at[0] - 1.4).abs() < 1e-6));
        t.hear_wind(r#"{"dimension":"minecraft:overworld","x":0.6,"z":-0.8,"strength":0.4,"cover":0.5,"patches":[]}"#).unwrap();
        assert!((t.wind().unwrap().0[0] - 0.6).abs() < 1e-9);
        t.hear_wind(r#"{"gone":true}"#).unwrap();
        assert!(t.storms().is_none() && t.wind().is_none());
    }
}
