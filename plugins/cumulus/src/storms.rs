//! What Tempest tells of the weather (`tempest:storms`, `tempest:wind`), and the clouds that belong to it: every
//! storm has a field of its own that goes along with it, so that no rain falls from an open sky.
//!
//! None of it comes or goes in the middle of the sky: where a storm forms, all its clouds together roll in from
//! beyond everybody's sight, and where it dies they roll away with the wind (`Roll`).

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
/// Storms near each other have their clouds at heights of their own, so many blocks apart. (With `LOWER`,
/// never a whole number of cubes, or faces of two of them or of a fair cloud could lie in one plane.)
const STOREY: f64 = 25.0;
const STOREYS: i32 = 3;
/// Storms further from each other than this don't meet.
const NEAR: f64 = 2500.0;
/// Blocks a cloud may be further away than one that is new, until it goes.
const KEPT: f64 = 100.0;
/// Blocks between the underside of a storm's clouds, if no other is near, and that of fair weather's, which is higher.
pub const LOWER: f64 = 41.5;
/// As far as a storm may be from where it was thought to be before its clouds are moved over.
const OFF: f64 = 3.0;
/// Blocks a second that the strongest wind there is takes fair weather's clouds along.
const FASTEST: f64 = 2.5;
/// Seconds for which clouds that roll go at one speed.
const SLOT: f64 = 2.0;
/// Blocks a second they make on the whole, and the least and the most seconds it takes them.
const ROLLING: f64 = 20.0;
const ROLL: [f64; 2] = [45.0, 80.0];
/// A storm this much weaker than it was is over: its clouds set off.
const SPENT: f64 = 0.35;
/// One that is weaker than this when it is first heard of has only begun, and its clouds are still to come.
const YOUNG: f64 = 0.3;
/// The numbers of the game's own weathers, beyond Tempest's.
const OWN: u64 = 1 << 40;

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
    #[serde(skip)]
    roll: Roll,
    /// The strongest it has been.
    #[serde(skip)]
    peak: f64,
    /// It is not in Tempest's list any more, only its clouds are left.
    #[serde(skip)]
    ghost: bool,
}

/// What its clouds are doing.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Phase {
    #[default]
    There,
    Coming,
    Going,
}

/// Where a storm's clouds are on their way in or out.
#[derive(Clone, Debug, PartialEq, Default)]
struct Roll {
    phase: Phase,
    /// The way they go, of length 1.
    to: [f64; 2],
    /// Blocks along it from the storm to its clouds, below 0 as they come, and how many a second they go now.
    off: f64,
    speed: f64,
    /// Where they set off, how many blocks they have to go in all, in how many seconds, and for how many they have been going.
    start: f64,
    far: f64,
    time: f64,
    age: f64,
    /// Seconds since the speed changed, and how often it has.
    since: f64,
    step: u32,
    /// Of a weather that is everywhere: the lines where it ends, as blocks along `to` from its middle.
    band: Option<[f64; 2]>,
}

impl Roll {
    fn begin(&mut self, phase: Phase, far: f64) {
        self.phase = phase;
        (self.start, self.far) = (self.off, far);
        self.time = (far / ROLLING).clamp(ROLL[0], ROLL[1]);
        (self.age, self.since) = (0.0, 0.0);
        self.pick_speed();
    }

    /// Where they are to be then: they slow down as they arrive, and leave slowly at first.
    fn at(&self, age: f64) -> f64 {
        let part = age / self.time;
        match self.phase {
            Phase::There => 0.0,
            Phase::Coming => self.start * (1.0 - part.min(1.0)).powi(2),
            Phase::Going => self.start + self.far * part.powi(2),
        }
    }

    fn pick_speed(&mut self) {
        self.speed = (self.at(self.age + SLOT) - self.off) / SLOT;
        self.step += 1;
    }

    fn pass(&mut self, secs: f64) {
        if self.phase == Phase::There {
            return;
        }
        self.off += self.speed * secs;
        self.age += secs;
        self.since += secs;
        if self.since + 1e-6 < SLOT {
            return;
        }
        self.since = 0.0;
        if self.phase == Phase::Coming && self.age + 1e-6 >= self.time {
            (self.phase, self.off, self.band) = (Phase::There, 0.0, None);
        }
        self.pick_speed();
    }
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
    /// Another number than before: it goes at another speed since.
    pub step: u32,
}

/// The game's own weather, where no Tempest is: the same everywhere, and it goes with the wind.
fn everywhere(id: u64, thunder: bool, at: [f64; 2], way: [f64; 2]) -> Storm {
    Storm { id, dimension: String::new(), x: at[0], z: at[1], radius: 1e9, edge: 1.0, strength: 1.0, cover: 1.0, dark: if thunder { 0.9 } else { 0.45 }, vx: way[0], vz: way[1], kind: String::new(), storey: 0, roll: Roll::default(), peak: 1.0, ghost: false }
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Storm {
    /// The middle of its clouds.
    fn middle(&self) -> [f64; 2] {
        [self.x + self.roll.to[0] * self.roll.off, self.z + self.roll.to[1] * self.roll.off]
    }

    /// Blocks along the way of its clouds from their middle to a place.
    fn along(&self, x: f64, z: f64) -> f64 {
        let m = self.middle();
        (x - m[0]) * self.roll.to[0] + (z - m[1]) * self.roll.to[1]
    }

    /// Blocks from a place to the end of the rain, if it were where the clouds are. Below 0: outside.
    fn inside(&self, x: f64, z: f64) -> f64 {
        let m = self.middle();
        match self.roll.band {
            Some([tail, front]) => (front - self.along(x, z)).min(self.along(x, z) - tail),
            None => self.radius - (x - m[0]).hypot(z - m[1]),
        }
    }

    /// How much of the sky over a place its clouds take, 0 to 1.
    fn over(&self, x: f64, z: f64) -> f64 {
        let cover = if self.closed() { 1.0 } else { self.cover };
        cover * smooth((self.inside(x, z) + RIM) / (RIM - CLOSED))
    }

    /// It hides what is above it there.
    pub fn hides(&self, x: f64, z: f64) -> bool {
        self.closed() && self.inside(x, z) > 0.0
    }

    /// Have its clouds come from beyond the sight of all these, who see `reach` blocks.
    fn come(&mut self, eyes: &[[f64; 2]], reach: f64, wind: [f64; 2]) {
        self.head(wind);
        let far = self.beyond(eyes, reach, -1.0);
        if far > 0.0 {
            self.roll.off = -far;
            self.roll.begin(Phase::Coming, far);
        }
    }

    /// Have them go, until none of these sees them.
    fn go(&mut self, eyes: &[[f64; 2]], reach: f64, wind: [f64; 2]) {
        if self.roll.phase == Phase::There {
            self.head(wind);
        }
        // (One that has not quite arrived is a little behind: it goes on from there.)
        let far = self.beyond(eyes, reach + KEPT, 1.0);
        self.roll.begin(Phase::Going, far.max(1.0));
    }

    fn head(&mut self, wind: [f64; 2]) {
        let own = [self.vx, self.vz];
        let way = if own[0].hypot(own[1]) > 0.05 { own } else { wind };
        let long = way[0].hypot(way[1]);
        self.roll.to = if long > 1e-6 { way.map(|v| v / long) } else { [1.0, 0.0] };
    }

    /// How far its clouds have to be moved, forwards or (`side` -1) back, for nobody to see them.
    fn beyond(&mut self, eyes: &[[f64; 2]], reach: f64, side: f64) -> f64 {
        let sight = RIM + reach;
        let along = eyes.iter().map(|e| self.along(e[0], e[1]));
        if self.radius >= 1e9 {
            let (lo, hi) = along.fold((f64::MAX, f64::MIN), |(lo, hi), a| (lo.min(a), hi.max(a)));
            if eyes.is_empty() {
                return 0.0;
            }
            self.roll.band = Some(if side < 0.0 { [-1e9, hi + sight] } else { [lo - sight, self.roll.band.map_or(1e9, |b| b[1])] });
            return hi - lo + 2.0 * sight;
        }
        let m = self.middle();
        let all = along.zip(eyes).filter_map(|(a, e)| {
            let across = (e[0] - m[0]).hypot(e[1] - m[1]).powi(2) - a * a;
            let half = ((self.radius + sight).powi(2) - across).max(0.0).sqrt();
            // (Who does not see them now does not count.)
            (a.abs() < half).then_some(half + side * a)
        });
        all.fold(0.0, f64::max)
    }

    fn seen(&self, eyes: &[[f64; 2]], reach: f64) -> bool {
        // (Of those still on their way in, none has been in sight.)
        let kept = if self.roll.off > 0.0 { KEPT } else { 0.0 };
        eyes.iter().any(|e| self.inside(e[0], e[1]) > -(RIM + reach + kept))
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
        let [mx, mz] = self.middle();
        let (dx, dz) = (x - mx, z - mz);
        let nobody = self.cover <= 0.0 || self.inside(x, z) < -(RIM + far);
        let way = [self.vx + self.roll.to[0] * self.roll.speed, self.vz + self.roll.to[1] * self.roll.speed];
        let across = if nobody { 1..=0 } else { to(dx - far)..=to(dx + far) };
        across.flat_map(move |i| (to(dz - far)..=to(dz + far)).map(move |j| (i, j))).flat_map(move |(i, j)| {
            let key = (self.id, i, j, false);
            let pick = |n: u32| chance(4513 * (n + 1) + self.id as u32, i, j);
            let [cx, cz] = [mx + i as f64 * APART, mz + j as f64 * APART];
            let away = (cx - x).hypot(cz - z);
            let seen = (away <= reach || away <= far && there(key)) && pick(0) < self.over(cx, cz);
            let height = self.storey as f64 * STOREY;
            let cloud = |key, kind: usize, [dx, up, dz]: [f64; 3]| Cloud {
                key,
                kind,
                tone: self.tone(),
                turns: (pick(3) * 4.0) as u8 % 4,
                at: [cx + dx, height + up * CUBE, cz + dz],
                way,
                step: self.roll.step,
            };
            let sheet = self.closed() && self.inside(cx, cz) > -CLOSED;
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

/// The weather as Tempest last told it, or else the game's own.
#[derive(Default)]
pub struct Told {
    /// There is a Tempest: the game's own weather does not count.
    tempest: bool,
    storms: Vec<Storm>,
    /// Which way fair weather's clouds go, in blocks a second, and how cloudy it is (0 to 1).
    wind: Option<([f64; 2], f64)>,
    /// Where players are, how far they see a storm's clouds, and where these go if the storm itself stands still.
    pub eyes: Vec<[f64; 2]>,
    reach: f64,
    usual: [f64; 2],
    /// How many weathers of its own the game has had.
    owns: u64,
}

impl Told {
    pub fn new(reach: f64, usual: [f64; 2]) -> Told {
        Told { reach, usual, ..Told::default() }
    }

    pub fn storms(&self) -> &[Storm] {
        &self.storms
    }

    pub fn tempest(&self) -> bool {
        self.tempest
    }

    pub fn wind(&self) -> Option<([f64; 2], f64)> {
        self.wind
    }

    fn way(&self) -> [f64; 2] {
        self.wind.map_or(self.usual, |w| w.0)
    }

    /// They go on by themselves from one message to the next.
    pub fn pass(&mut self, secs: f64) {
        for s in &mut self.storms {
            s.x += s.vx * secs;
            s.z += s.vz * secs;
            s.roll.pass(secs);
        }
        let (eyes, reach) = (&self.eyes, self.reach);
        self.storms.retain(|s| !(s.ghost && s.roll.phase == Phase::Going) || s.seen(eyes, reach));
    }

    /// What the game's own weather is now: None, or whether it thunders.
    pub fn hear_game(&mut self, weather: Option<bool>, at: [f64; 2]) {
        let (way, reach) = (self.way(), self.reach);
        let as_it_is = |s: &Storm| !s.ghost && weather.is_some_and(|thunder| s.dark == everywhere(0, thunder, at, way).dark);
        if self.storms.iter().any(as_it_is) {
            return;
        }
        self.leave(|_| true);
        if let Some(thunder) = weather {
            self.owns += 1;
            let mut s = everywhere(OWN + self.owns, thunder, at, way);
            s.storey = (self.owns % 2) as i32;
            s.come(&self.eyes, reach, way);
            self.storms.push(s);
        }
    }

    /// Those that are over: only their clouds are still there, and go.
    fn leave(&mut self, over: impl Fn(&Storm) -> bool) {
        let way = self.way();
        for s in self.storms.iter_mut().filter(|s| !s.ghost && over(s)) {
            s.ghost = true;
            if s.roll.phase != Phase::Going {
                s.go(&self.eyes, self.reach, way);
            }
        }
    }

    pub fn hear_storms(&mut self, text: &str) -> Result<(), String> {
        let mut new: Vec<Storm> = serde_json::from_str(text).map_err(|e| e.to_string())?;
        new.retain(|s| s.dimension.is_empty() || s.dimension == "minecraft:overworld");
        self.tempest = true;
        self.leave(|s| !new.iter().any(|n| n.id == s.id));
        let way = self.way();
        // A storm keeps its height. A new one takes the lowest that none near it has.
        let mut placed: Vec<(f64, f64, i32)> = self.storms.iter().map(|s| (s.x, s.z, s.storey)).collect();
        for s in &mut new {
            if let Some(o) = self.storms.iter().position(|o| o.id == s.id).map(|n| self.storms.swap_remove(n)) {
                // Places are told in whole blocks: where it was thought to be is the smoother way.
                if (o.x - s.x).hypot(o.z - s.z) < OFF {
                    (s.x, s.z) = (o.x, o.z);
                }
                (s.storey, s.roll, s.peak) = (o.storey, o.roll, o.peak.max(s.strength));
                if s.roll.phase != Phase::Going && s.strength < s.peak * SPENT {
                    s.go(&self.eyes, self.reach, way);
                } else if o.ghost {
                    // (Tempest was away for a moment.)
                    s.roll.begin(Phase::Coming, s.roll.off.abs());
                }
                continue;
            }
            let free = |n: &i32| !placed.iter().any(|p| p.2 == *n && (p.0 - s.x).hypot(p.1 - s.z) < NEAR);
            // (A tornado's funnel ends at the usual height, so its clouds can be lower but not higher.)
            let n = match s.kind.as_str() {
                "tornado" if free(&0) => 0,
                "tornado" => -1,
                _ => (0..STOREYS).find(free).unwrap_or((s.id % STOREYS as u64) as i32),
            };
            placed.push((s.x, s.z, n));
            (s.storey, s.peak) = (n, s.strength);
            if s.strength < YOUNG {
                s.come(&self.eyes, self.reach, way);
            }
        }
        self.storms.extend(new);
        Ok(())
    }

    pub fn hear_wind(&mut self, text: &str) -> Result<(), String> {
        let w: Wind = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if w.gone {
            self.leave(|_| true);
            (self.tempest, self.wind) = (false, None);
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
        t.storms()[0].clone()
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
        let own = everywhere(1, true, [5000.0, 5000.0], [0.0; 2]);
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
        let storeys = |t: &Told| t.storms().iter().map(|s| s.storey).collect::<Vec<_>>();
        t.hear_storms(&format!("[{},{},{},{}]", one(4, 0, "rain"), one(8, 200, "hail"), one(9, 90000, "rain"), one(10, 50, "tornado"))).unwrap();
        assert_eq!(storeys(&t), [0, 1, 0, -1]);
        // The first has passed, and the second stays where it is.
        t.hear_storms(&format!("[{}]", one(8, 200, "hail"))).unwrap();
        t.pass(1.0);
        t.hear_storms(&format!("[{},{}]", one(11, 100, "rain"), one(8, 200, "hail"))).unwrap();
        assert_eq!(storeys(&t), [0, 1]);
    }

    #[test]
    fn a_storm_keeps_its_clouds_on_its_way() {
        let mut t = Told::default();
        t.hear_storms(r#"[{"id":1,"x":0,"z":0,"radius":300,"edge":100,"strength":1,"cover":1,"dark":0.9,"vx":1,"vz":0}]"#).unwrap();
        let first: Vec<Cloud> = t.storms()[0].clouds(0.0, 0.0, 300.0, none).collect();
        t.pass(1.4);
        t.hear_storms(r#"[{"id":1,"x":1,"z":0,"radius":300,"edge":100,"strength":1,"cover":1,"dark":0.9,"vx":1,"vz":0}]"#).unwrap();
        let s = t.storms()[0].clone();
        assert_eq!(s.x, 1.4);
        let then: Vec<Cloud> = s.clouds(1.4, 0.0, 300.0, none).collect();
        assert_eq!(first.iter().map(|c| c.key).collect::<Vec<_>>(), then.iter().map(|c| c.key).collect::<Vec<_>>());
        assert!(first.iter().zip(&then).all(|(a, b)| (b.at[0] - a.at[0] - 1.4).abs() < 1e-6));
        t.hear_wind(r#"{"dimension":"minecraft:overworld","x":0.6,"z":-0.8,"strength":0.4,"cover":0.5,"patches":[]}"#).unwrap();
        assert!((t.wind().unwrap().0[0] - 0.6).abs() < 1e-9);
        t.hear_wind(r#"{"gone":true}"#).unwrap();
        assert!(!t.tempest() && t.wind().is_none());
    }

    /// Goes on for so many seconds, as the plugin does. Of the clouds a player at 0, 0 sees: no new one appears and
    /// none goes nearer than `least`, none jumps, and all keep their distances.
    fn watch(t: &mut Told, secs: f64, least: f64) {
        let see = |t: &Told, had: &[Cloud]| t.storms().iter().flat_map(|s| s.clouds(0.0, 0.0, 640.0, |k| had.iter().any(|c| c.key == k)).collect::<Vec<_>>()).collect::<Vec<_>>();
        let mut had = see(t, &[]);
        for _ in 0..(secs * 2.0) as usize {
            t.pass(0.5);
            let now = see(t, &had);
            let away = |c: &Cloud| c.at[0].hypot(c.at[2]);
            for c in &now {
                match had.iter().find(|h| h.key == c.key) {
                    Some(h) => {
                        let [dx, dz] = [c.at[0] - h.at[0] - h.way[0] * 0.5, c.at[2] - h.at[2] - h.way[1] * 0.5];
                        assert!(dx.hypot(dz) < 1.5, "jumps {dx} {dz}");
                        assert!(h.step != c.step || h.way == c.way);
                    }
                    None => assert!(away(c) > least, "appears {}", away(c)),
                }
            }
            assert!(had.iter().filter(|h| !now.iter().any(|c| c.key == h.key)).all(|h| away(h) > least), "goes");
            had = now;
        }
    }

    fn overhead(t: &Told) -> bool {
        t.storms().iter().any(|s| s.hides(0.0, 0.0))
    }

    #[test]
    fn a_storm_rolls_in_and_away() {
        for (x, z, vx) in [(0, 0, 1.0), (150, 120, -0.6), (-200, 90, 0.0)] {
            let mut t = Told { eyes: vec![[0.0; 2]], reach: 640.0, usual: [-0.8, 0.2], ..Told::default() };
            let tell = |t: &mut Told, strength: f64| {
                let [x, z] = t.storms().first().map_or([x as f64, z as f64], |s| [s.x.round(), s.z.round()]);
                t.hear_storms(&format!(r#"[{{"id":1,"x":{x},"z":{z},"radius":300,"strength":{strength},"cover":1,"dark":0.9,"vx":{vx},"vz":0.1}}]"#)).unwrap();
            };
            tell(&mut t, 0.0);
            assert_eq!(t.storms()[0].clouds(0.0, 0.0, 640.0, none).count(), 0);
            watch(&mut t, 30.0, 560.0);
            tell(&mut t, 0.6);
            watch(&mut t, 60.0, 560.0);
            assert!(overhead(&t) && t.storms()[0].roll.phase == Phase::There);
            tell(&mut t, 0.1);
            watch(&mut t, 12.0, 560.0);
            t.hear_storms("[]").unwrap();
            watch(&mut t, 100.0, 560.0);
            assert!(t.storms().is_empty());
        }
    }

    #[test]
    fn the_games_own_rain_rolls_in_and_away_too() {
        let mut t = Told { eyes: vec![[0.0; 2], [900.0, 300.0]], reach: 640.0, usual: [-0.8, 0.2], ..Told::default() };
        t.hear_game(Some(false), [0.0; 2]);
        watch(&mut t, 100.0, 560.0);
        assert!(overhead(&t));
        t.hear_game(Some(true), [0.0; 2]);
        assert_eq!(t.storms().len(), 2);
        watch(&mut t, 120.0, 560.0);
        assert_eq!(t.storms().len(), 1);
        t.hear_game(None, [0.0; 2]);
        watch(&mut t, 120.0, 560.0);
        assert!(t.storms().is_empty());
    }

    #[test]
    fn one_nobody_sees_or_that_was_there_already_is_there_at_once() {
        let mut t = Told { eyes: vec![[0.0; 2]], reach: 640.0, ..Told::default() };
        t.hear_storms(r#"[{"id":1,"x":0,"z":0,"radius":300,"strength":0.8,"cover":1,"dark":0.9,"vx":1},{"id":2,"x":5000,"z":0,"radius":300,"strength":0,"cover":1,"dark":0.9,"vx":1}]"#).unwrap();
        assert!(overhead(&t) && t.storms().iter().all(|s| s.roll.phase == Phase::There));
    }
}
