//! Where leaves shake as in a storm. That they move in the wind at all, and how, says `content`; here is
//! which chunks round a player are in a strong wind, by what the weather plugin (Tempest) tells of it.
//! Without that plugin a thunderstorm of the game's own is one everywhere.

use flint_plugin::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

/// What Tempest tells of, and what it is asked with.
pub const TOPIC: &str = "tempest:wind";
pub const ASK: &str = "tempest:ask";
/// It tells of the wind about once a minute at least. After so many ticks of silence it is gone.
const SILENT: u64 = 3600;

/// Leaves begin to shake as in a storm in so strong a wind (0 to 1; 0.3 is a usual day, 0.8 a
/// thunderstorm), and stop below the second.
const BEGINS: f64 = 0.58;
const ENDS: f64 = 0.48;
/// The square of how far round a player they do, in chunks.
const NEAR: i32 = 20;
/// And how far away they are left alone. (Else a step to and fro would draw chunks again each time.)
const FAR: i32 = 34;
/// In how many chunks that changes at a time: the game draws each of them anew.
const AT_ONCE: usize = 4;

/// The wind of one dimension. (What it does not know is passed over: there may be more in it one day.)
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

#[derive(Deserialize)]
struct Patch {
    x: f64,
    z: f64,
    radius: f64,
    #[serde(default)]
    edge: f64,
    strength: f64,
    /// Blocks a second.
    #[serde(default)]
    vx: f64,
    #[serde(default)]
    vz: f64,
    #[serde(default)]
    to_x: f64,
    #[serde(default)]
    to_z: f64,
}

struct Blowing {
    /// Where to, times how strongly.
    way: (f64, f64),
    patches: Vec<Patch>,
    /// When that was told.
    at: u64,
}

impl Blowing {
    /// How strong it is at a place (0 to 1).
    fn strength(&self, x: f64, z: f64, now: u64) -> f64 {
        let seconds = now.saturating_sub(self.at) as f64 / 20.0;
        let (x, z) = self.patches.iter().fold(self.way, |wind, p| {
            let far = (x - p.x - p.vx * seconds).hypot(z - p.z - p.vz * seconds);
            let t = ((p.radius - far) / p.edge.max(1.0)).clamp(0.0, 1.0);
            let share = t * t * (3.0 - 2.0 * t);
            (wind.0 * (1.0 - share) + p.to_x * p.strength * share, wind.1 * (1.0 - share) + p.to_z * p.strength * share)
        });
        x.hypot(z)
    }

    fn is_strong_anywhere(&self) -> bool {
        self.way.0.hypot(self.way.1) >= ENDS || self.patches.iter().any(|p| p.strength >= ENDS)
    }
}

/// The dimension's name, and which chunk of it.
type Chunk = (&'static str, i32, i32);

/// (Nobody tells of the wind in dimensions of data packs.)
fn name(d: Dimension) -> &'static str {
    match d {
        Dimension::Overworld => "minecraft:overworld",
        Dimension::Nether => "minecraft:the_nether",
        Dimension::TheEnd => "minecraft:the_end",
        Dimension::Other(_) => "",
    }
}

#[derive(Default)]
pub struct Leaves {
    /// By the dimension's name.
    wind: HashMap<String, Blowing>,
    /// The chunks in which each player sees leaves shake.
    shown: HashMap<i32, BTreeSet<Chunk>>,
    /// Leaves cannot move here: nothing to try again.
    off: bool,
}

impl Leaves {
    pub fn hear(&mut self, payload: &str, now: u64) -> Result<(), String> {
        let told: Told = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        if told.gone {
            self.wind.clear();
            return Ok(());
        }
        // (The way counts too: the wind of a storm adds up with the one round it at its edge.)
        let by = told.strength / told.x.hypot(told.z).max(1e-6);
        let way = if told.x == 0.0 && told.z == 0.0 { (told.strength, 0.0) } else { (told.x * by, told.z * by) };
        self.wind.insert(told.dimension, Blowing { way, patches: told.patches, at: now });
        Ok(())
    }

    pub fn left(&mut self, id: i32) {
        self.shown.remove(&id);
    }

    /// Whether anybody may have to be told of anything.
    fn is_calm(&self, thunder: bool) -> bool {
        self.shown.is_empty() && !self.wind.values().any(Blowing::is_strong_anywhere) && (!thunder || !self.wind.is_empty())
    }

    /// The chunks a player who stands in this one sees them shake in from now on. None: as before.
    fn step(&mut self, id: i32, dimension: &'static str, (cx, cz): (i32, i32), thunder: bool, now: u64) -> Option<&BTreeSet<Chunk>> {
        let wind = self.wind.get(dimension);
        let strong = |x: i32, z: i32, from: f64| match wind {
            Some(w) => w.strength((x * 16 + 8) as f64, (z * 16 + 8) as f64, now) >= from,
            None => thunder && dimension == "minecraft:overworld",
        };
        let far = |x: i32, z: i32| (x - cx) * (x - cx) + (z - cz) * (z - cz);
        let shown = self.shown.entry(id).or_default();
        let before = shown.len();
        // (Those of elsewhere are not to be seen, and cost nobody anything.)
        shown.retain(|(d, x, z)| *d == dimension && far(*x, *z) <= FAR);
        let mut changed = shown.len() != before;
        let mut calm: Vec<Chunk> = shown.iter().filter(|(_, x, z)| !strong(*x, *z, ENDS)).cloned().collect();
        calm.sort_by_key(|(_, x, z)| far(*x, *z));
        for chunk in calm.into_iter().take(AT_ONCE) {
            changed |= shown.remove(&chunk);
        }
        let mut new: Vec<(i32, i32)> = (-5..=5).flat_map(|x| (-5..=5).map(move |z| (cx + x, cz + z))).filter(|(x, z)| far(*x, *z) <= NEAR).collect();
        new.retain(|(x, z)| !shown.contains(&(dimension, *x, *z)) && strong(*x, *z, BEGINS));
        new.sort_by_key(|(x, z)| far(*x, *z));
        for (x, z) in new.into_iter().take(AT_ONCE) {
            changed |= shown.insert((dimension, x, z));
        }
        if shown.is_empty() {
            self.shown.remove(&id);
            static NONE: BTreeSet<Chunk> = BTreeSet::new();
            return changed.then_some(&NONE);
        }
        changed.then(|| &self.shown[&id])
    }

    /// Now and then: tell all players' games where leaves are in a storm.
    pub fn look(&mut self, now: u64) {
        if self.off {
            return;
        }
        self.wind.retain(|_, w| now <= w.at + SILENT);
        let thunder = self.wind.is_empty() && server::get_weather() == Weather::Thunder;
        if self.is_calm(thunder) {
            return;
        }
        for p in server::online_players() {
            let l = &p.location;
            let at = ((l.x.floor() as i32) >> 4, (l.z.floor() as i32) >> 4);
            let Some(chunks) = self.step(p.id, name(l.dimension), at, thunder, now) else { continue };
            let list: Vec<ChunkPos> = chunks.iter().map(|(_, x, z)| ChunkPos { dimension: l.dimension, x: *x, z: *z }).collect();
            if let Err(e) = p.show_storm_leaves(&list) {
                flint_plugin::warn!("no leaves shake in a storm: {e}");
                self.off = true;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &'static str = "minecraft:overworld";
    const STORM: &str = r#"{"dimension":"minecraft:overworld","x":0.18,"z":-0.24,"strength":0.3,"new":1,"patches":[
        {"id":7,"x":1000,"z":0,"radius":400,"edge":200,"to_x":1,"to_z":0,"strength":0.8,"vx":2,"vz":0},
        {"id":8,"x":-1000,"z":0,"radius":300,"edge":100,"to_x":1,"to_z":0,"strength":0}]}"#;

    fn chunks(l: &Leaves) -> usize {
        l.shown.get(&1).map_or(0, BTreeSet::len)
    }

    #[test]
    fn leaves_shake_near_a_player_in_a_storm() {
        let mut l = Leaves::default();
        l.hear(STORM, 0).unwrap();
        let w = &l.wind[HOME];
        assert!((w.strength(0.0, 0.0, 0) - 0.3).abs() < 1e-9 && (w.strength(1000.0, 0.0, 0) - 0.8).abs() < 1e-9 && w.strength(-1000.0, 0.0, 0) < 1e-9);
        // It drifts on by itself.
        assert!((w.strength(1450.0, 0.0, 0) - 0.3).abs() < 1e-9 && (w.strength(1450.0, 0.0, 6000) - 0.8).abs() < 1e-9);
        // Nothing on a fair day; in the storm a few chunks at a time, the nearest first.
        assert!(!l.is_calm(false) && l.step(1, HOME, (0, 0), false, 0).is_none() && l.shown.is_empty());
        assert!(l.step(1, HOME, (62, 0), false, 0).is_some_and(|c| c.len() == AT_ONCE && c.contains(&(HOME, 62, 0))));
        let steps = (0..100).take_while(|_| l.step(1, HOME, (62, 0), false, 0).is_some()).count();
        assert_eq!((chunks(&l), steps), (69, 17));
        // One who walks takes them along, and a step to and fro changes nothing.
        assert!(l.step(1, HOME, (63, 0), false, 0).is_some());
        while l.step(1, HOME, (63, 0), false, 0).is_some() {}
        assert!(l.step(1, HOME, (62, 0), false, 0).is_none() && chunks(&l) < 90);
        // In another dimension there are none.
        assert!(l.step(1, "minecraft:the_nether", (62, 0), false, 0).is_some_and(BTreeSet::is_empty) && l.shown.is_empty());
    }

    #[test]
    fn it_ends_bit_by_bit() {
        let mut l = Leaves::default();
        l.hear(STORM, 0).unwrap();
        while l.step(1, HOME, (62, 0), false, 0).is_some() {}
        l.hear(r#"{"dimension":"minecraft:overworld","x":0.5,"z":0,"strength":0.5}"#, 20).unwrap();
        assert!(l.step(1, HOME, (62, 0), false, 20).is_none(), "it dies down a little first");
        l.hear(r#"{"dimension":"minecraft:overworld","x":0.2,"z":0,"strength":0.2}"#, 40).unwrap();
        let steps = (0..100).take_while(|_| l.step(1, HOME, (62, 0), false, 40).is_some()).count();
        assert_eq!((steps, l.is_calm(false)), (69usize.div_ceil(AT_ONCE), true));
        assert!(l.hear("no", 0).is_err());
        l.hear("{\"gone\":true}", 60).unwrap();
        assert!(l.wind.is_empty());
    }

    /// Without a weather plugin the game's own thunder counts, on the ground where there is weather.
    #[test]
    fn thunder_is_a_storm_too() {
        let mut l = Leaves::default();
        assert!(l.is_calm(false) && !l.is_calm(true));
        assert!(l.step(1, HOME, (0, 0), true, 0).is_some());
        assert!(l.step(2, "minecraft:the_end", (0, 0), true, 0).is_none());
        assert!(l.step(1, HOME, (0, 0), false, 0).is_some_and(BTreeSet::is_empty));
        // Where one tells of its wind, only that does.
        l.hear(r#"{"dimension":"minecraft:overworld","strength":0.3}"#, 0).unwrap();
        assert!(l.is_calm(true));
    }
}
