//! What Tempest tells of the weather (`tempest:storms`, `tempest:wind`), and the clouds that belong to it: every
//! storm has a field of its own that goes along with it, so that no rain falls from an open sky.

use crate::shape::{FAIR, FLOOR_TOP, KINDS, SHEETS, WIDEST, chance};
use crate::sky::CUBE;
use serde::Deserialize;

/// Blocks between two places of a storm's field: as wide as a sheet, so that sheets touch and none lies in
/// another. (Where two did, the games drew now the one, now the other: it flashed.)
const APART: f64 = WIDEST as f64 * CUBE;
/// Blocks beyond the rain with sheets, which leaves no rain without one, and with single clouds, a ragged rim.
const CLOSED: f64 = 90.0;
const RIM: f64 = 230.0;
/// A cover from here on is a closed one.
const ALL: f64 = 0.75;
/// Storms near each other have their clouds at heights of their own, so many blocks apart. (Not a whole number of
/// cubes, or faces of two of them could lie in one plane.)
const STOREY: f64 = 25.5;
const STOREYS: i32 = 3;
/// Storms further from each other than this don't meet.
const NEAR: f64 = 2500.0;
/// Blocks a cloud may be further away than one that is new, until it goes.
const KEPT: f64 = 100.0;
/// Blocks between the underside of a storm's clouds, if no other is near, and that of fair weather's, which is higher.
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
    #[serde(default)]
    kind: String,
    /// Which of the heights its clouds have.
    #[serde(skip)]
    storey: i32,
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
    /// Its storm, its place in that one's field, and whether it is a tower on top of the cover.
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
    Storm { id: 0, dimension: String::new(), x: at[0], z: at[1], radius: 1e9, edge: 1.0, strength: 1.0, cover: 1.0, dark: if thunder { 0.9 } else { 0.45 }, vx: way[0], vz: way[1], kind: String::new(), storey: 0 }
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Storm {
    /// How much of the sky over a place its clouds take, 0 to 1. They are there before it rains.
    pub fn over(&self, x: f64, z: f64) -> f64 {
        let inside = (self.radius + RIM - (x - self.x).hypot(z - self.z)) / (RIM - CLOSED);
        let cover = if self.closed() { 1.0 } else { self.cover };
        cover * smooth(inside) * (self.strength * 4.0).min(1.0)
    }

    fn closed(&self) -> bool {
        self.cover >= ALL
    }

    pub fn tone(&self) -> usize {
        match self.dark {
            d if d < 0.2 => 0,
            d if d < 0.6 => 1,
            _ => 2,
        }
    }

    /// Its clouds within `reach` of a place, and a little further those that are `there` already.
    pub fn clouds(&self, x: f64, z: f64, reach: f64, there: impl Fn((u64, i32, i32, bool)) -> bool) -> impl Iterator<Item = Cloud> {
        let far = reach + KEPT;
        let to = |v: f64| (v / APART).round() as i32;
        let (dx, dz) = (x - self.x, z - self.z);
        let nobody = self.cover <= 0.0 || dx.hypot(dz) > self.radius + RIM + far;
        let across = if nobody { 1..=0 } else { to(dx - far)..=to(dx + far) };
        across.flat_map(move |i| (to(dz - far)..=to(dz + far)).map(move |j| (i, j))).flat_map(move |(i, j)| {
            let key = (self.id, i, j, false);
            let pick = |n: u32| chance(4513 * (n + 1) + self.id as u32, i, j);
            let [cx, cz] = [self.x + i as f64 * APART, self.z + j as f64 * APART];
            let away = (cx - x).hypot(cz - z);
            let seen = (away <= reach || away <= far && there(key)) && pick(0) < self.over(cx, cz);
            let height = self.storey as f64 * STOREY;
            let cloud = |key, kind: usize, [dx, up, dz]: [f64; 3]| Cloud {
                key,
                kind,
                tone: self.tone(),
                turns: (pick(3) * 4.0) as u8 % 4,
                at: [cx + dx, height + up * CUBE, cz + dz],
                way: [self.vx, self.vz],
            };
            let sheet = self.closed() && (cx - self.x).hypot(cz - self.z) < self.radius + CLOSED;
            // What is dark has towers on it, for those who see it come.
            let tower = sheet && self.tone() == 2 && pick(7) < 0.3;
            let first = if sheet {
                cloud(key, SHEETS + tower as usize, [0.0; 3])
            } else {
                // One like fair weather's, somewhere in its place but not beyond.
                let kind = FAIR - 1 - (pick(4) * 3.0) as usize % 3;
                let free = (WIDEST - KINDS[kind].size[0].max(KINDS[kind].size[2])) as f64 * CUBE;
                cloud(key, kind, [(pick(1) - 0.5) * free, (pick(5) * 3.0).floor(), (pick(2) - 0.5) * free])
            };
            let second = cloud((self.id, i, j, true), SHEETS - 1 - (pick(6) * 2.0) as usize % 2, [0.0, FLOOR_TOP, 0.0]);
            [seen.then_some(first), (seen && tower).then_some(second)].into_iter().flatten()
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
        let had = |id: u64| self.storms.iter().flatten().find(|o| o.id == id);
        for s in &mut new {
            // Places are told in whole blocks: where it was thought to be is the smoother way.
            if let Some(o) = had(s.id).filter(|o| (o.x - s.x).hypot(o.z - s.z) < OFF) {
                (s.x, s.z) = (o.x, o.z);
            }
        }
        // A storm keeps its height. A new one takes the lowest that none near it has.
        let mut placed: Vec<(f64, f64, i32)> = new.iter().filter_map(|s| Some((s.x, s.z, had(s.id)?.storey))).collect();
        for s in &mut new {
            s.storey = match had(s.id) {
                Some(o) => o.storey,
                None => {
                    let free = |n: &i32| !placed.iter().any(|p| p.2 == *n && (p.0 - s.x).hypot(p.1 - s.z) < NEAR);
                    // (A tornado's funnel ends at the usual height, so its clouds can be lower but not higher.)
                    let n = match s.kind.as_str() {
                        "tornado" if free(&0) => 0,
                        "tornado" => -1,
                        _ => (0..STOREYS).find(free).unwrap_or((s.id % STOREYS as u64) as i32),
                    };
                    placed.push((s.x, s.z, n));
                    n
                }
            };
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

    /// A cloud's cubes, as the numbers of the squares they stand over, and their lowest and highest.
    fn squares(c: &Cloud) -> Vec<([i64; 2], [i64; 2])> {
        let k = &KINDS[c.kind];
        let shape = crate::shape::cubes(k);
        let half = [k.size[0] as i64 / 2, k.size[2] as i64 / 2];
        let base = (c.at[1] / CUBE).floor() as i64;
        let mut out = Vec::new();
        for (x, z) in (0..k.size[0]).flat_map(|x| (0..k.size[2]).map(move |z| (x, z))) {
            let full: Vec<i64> = (0..k.size[1]).filter(|&y| shape.has([x as i32, y as i32, z as i32])).map(|y| base + y as i64).collect();
            if let (Some(&lo), Some(&hi)) = (full.first(), full.last()) {
                // (Turned round its middle, in quarters.)
                let mut p = [x as i64 - half[0], z as i64 - half[1]];
                for _ in 0..c.turns {
                    p = [-p[1] - 1, p[0]];
                }
                let at = [c.at[0], c.at[2]].map(|v| (v / CUBE).round() as i64);
                out.push(([p[0] + at[0], p[1] + at[1]], [lo, hi]));
            }
        }
        out
    }

    fn none(_: (u64, i32, i32, bool)) -> bool {
        false
    }

    /// How much of the sky over the rain is cloud.
    fn covered(s: &Storm) -> f64 {
        let over: std::collections::HashSet<[i64; 2]> = s.clouds(s.x, s.z, 800.0, none).flat_map(|c| squares(&c)).map(|q| q.0).collect();
        let to = |v: f64| (v / CUBE).floor() as i64;
        let spots: Vec<(f64, f64)> = (-20..=20).flat_map(|i| (-20..=20).map(move |j| (i as f64 * 10.0, j as f64 * 10.0))).filter(|p| p.0.hypot(p.1) < 200.0).collect();
        spots.iter().filter(|p| over.contains(&[to(s.x + p.0), to(s.z + p.1)])).count() as f64 / spots.len() as f64
    }

    #[test]
    fn it_rains_from_clouds_only() {
        for s in [storm(1.0, 0.45, 0.8), storm(1.0, 0.9, 0.3), storm(0.8, 0.25, 0.8)] {
            assert_eq!(covered(&s), 1.0);
        }
        assert!((0.1..0.9).contains(&covered(&storm(0.6, 0.3, 0.8))));
        assert_eq!(storm(0.0, 0.0, 1.0).clouds(100.0, -50.0, 400.0, none).count(), 0);
        assert_eq!(storm(1.0, 0.5, 1.0).clouds(2000.0, -50.0, 400.0, none).count(), 0);
        let own = everywhere(true, [5000.0, 5000.0], [0.0; 2]);
        assert!(own.clouds(0.0, 0.0, 384.0, none).count() > 10);
    }

    #[test]
    fn no_cloud_lies_in_another() {
        for dark in [0.45, 0.9] {
            let mut taken = std::collections::HashMap::new();
            for c in storm(1.0, dark, 1.0).clouds(100.0, -50.0, 700.0, none) {
                for (square, [lo, hi]) in squares(&c) {
                    for y in lo..=hi {
                        assert_eq!(taken.insert((square, y), c.key), None, "{c:?}");
                    }
                }
            }
            assert!(taken.len() > 10_000);
        }
    }

    #[test]
    fn storms_that_meet_have_heights_of_their_own() {
        let one = |id: u32, x: i32, kind: &str| format!(r#"{{"id":{id},"kind":"{kind}","x":{x},"z":0,"radius":300,"strength":1,"cover":1,"dark":0.9}}"#);
        let mut t = Told::default();
        let storeys = |t: &Told| t.storms().unwrap().iter().map(|s| s.storey).collect::<Vec<_>>();
        t.hear_storms(&format!("[{},{},{},{}]", one(4, 0, "rain"), one(8, 200, "hail"), one(9, 90000, "rain"), one(10, 50, "tornado"))).unwrap();
        assert_eq!(storeys(&t), [0, 1, 0, -1]);
        // The first has passed, and the second stays where it is.
        t.hear_storms(&format!("[{},{}]", one(11, 100, "rain"), one(8, 200, "hail"))).unwrap();
        assert_eq!(storeys(&t), [0, 1]);
    }

    #[test]
    fn a_storm_keeps_its_clouds_on_its_way() {
        let mut t = Told::default();
        t.hear_storms(r#"[{"id":1,"x":0,"z":0,"radius":300,"edge":100,"strength":1,"cover":1,"dark":0.9,"vx":1,"vz":0}]"#).unwrap();
        let first: Vec<Cloud> = t.storms().unwrap()[0].clouds(0.0, 0.0, 300.0, none).collect();
        t.pass(1.4);
        t.hear_storms(r#"[{"id":1,"x":1,"z":0,"radius":300,"edge":100,"strength":1,"cover":1,"dark":0.9,"vx":1,"vz":0}]"#).unwrap();
        let s = t.storms().unwrap()[0].clone();
        assert_eq!(s.x, 1.4);
        let then: Vec<Cloud> = s.clouds(1.4, 0.0, 300.0, none).collect();
        assert_eq!(first.iter().map(|c| c.key).collect::<Vec<_>>(), then.iter().map(|c| c.key).collect::<Vec<_>>());
        assert!(first.iter().zip(&then).all(|(a, b)| (b.at[0] - a.at[0] - 1.4).abs() < 1e-6));
        t.hear_wind(r#"{"dimension":"minecraft:overworld","x":0.6,"z":-0.8,"strength":0.4,"cover":0.5,"patches":[]}"#).unwrap();
        assert!((t.wind().unwrap().0[0] - 0.6).abs() < 1e-9);
        t.hear_wind(r#"{"gone":true}"#).unwrap();
        assert!(t.storms().is_none() && t.wind().is_none());
    }
}
