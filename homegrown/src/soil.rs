//! What the ground remembers of the last harvests. The same crop again and again tires it; another
//! crop, time, or compost brings it back.

use flint_plugin::db;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

pub const TABLE: &str = "soil";
const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS soil (dim TEXT NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL, crop INTEGER NOT NULL, wear INTEGER NOT NULL, fed INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (dim, x, y, z)) WITHOUT ROWID";

/// How tired it gets.
pub const MOST: u8 = 4;
/// Compost lasts so many harvests.
pub const FED: u8 = 3;
/// It comes back by one step in this time: two days.
const REST: u64 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Soil {
    /// The last crop, by its number.
    pub crop: u8,
    pub wear: u8,
    pub fed: u8,
    /// The game time of the last harvest.
    pub at: u64,
}

impl Soil {
    fn new(crop: u8, now: u64) -> Soil {
        Soil { crop, wear: 0, fed: 0, at: now }
    }
    /// How it is by now.
    fn rested(mut self, now: u64) -> Soil {
        let steps = now.saturating_sub(self.at) / REST;
        if steps > 0 {
            self.wear = self.wear.saturating_sub(steps.min(MOST as u64) as u8);
            self.at += steps * REST;
        }
        self
    }
    /// How tired it is of a crop. Another crop minds only half of it.
    pub fn wear_for(&self, crop: u8) -> u8 {
        if crop == self.crop { self.wear } else { self.wear / 2 }
    }
    fn harvest(&mut self, crop: u8, now: u64) {
        if self.fed > 0 {
            self.fed -= 1;
        } else if crop == self.crop {
            self.wear = (self.wear + 1).min(MOST);
        } else {
            self.wear = self.wear.saturating_sub(2);
        }
        (self.crop, self.at) = (crop, now);
    }
    /// Nothing left to remember.
    fn is_fresh(&self) -> bool {
        self.wear == 0 && self.fed == 0
    }
}

#[derive(Default)]
pub struct Ground {
    all: HashMap<BlockPos, Soil>,
    changed: HashSet<BlockPos>,
}

impl Ground {
    pub fn load(now: u64) -> Result<Ground, String> {
        db::batch(SCHEMA)?;
        let mut g = Ground::default();
        for r in db::query("SELECT dim, x, y, z, crop, wear, fed, at FROM soil", &[])?.rows {
            let n = |i: usize| r[i].as_i64().unwrap_or(0);
            let Some(dim) = r[0].as_str().and_then(Dimension::named) else { continue };
            let at = BlockPos::in_dimension(dim, n(1) as i32, n(2) as i32, n(3) as i32);
            let soil = Soil { crop: n(4) as u8, wear: n(5) as u8, fed: n(6) as u8, at: n(7) as u64 }.rested(now);
            if soil.is_fresh() {
                g.changed.insert(at);
            } else {
                g.all.insert(at, soil);
            }
        }
        Ok(g)
    }

    pub fn at(&self, pos: BlockPos, now: u64) -> Option<Soil> {
        self.all.get(&pos).map(|s| s.rested(now))
    }

    /// Whether there is anything to remember of it.
    pub fn knows(&self, pos: BlockPos) -> bool {
        self.all.contains_key(&pos)
    }

    /// A harvest on it. Gives how it is now, and whether compost was in it.
    pub fn harvest(&mut self, pos: BlockPos, crop: u8, now: u64) -> (Soil, bool) {
        let mut soil = self.at(pos, now).unwrap_or(Soil::new(crop, now));
        // (The first harvest on fresh ground is free.)
        let fed = soil.fed > 0;
        if self.all.contains_key(&pos) || fed {
            soil.harvest(crop, now);
        } else {
            soil.wear = 1;
        }
        self.put(pos, soil);
        (soil, fed)
    }

    /// Compost. False when it has plenty already.
    pub fn feed(&mut self, pos: BlockPos, now: u64) -> bool {
        let mut soil = self.at(pos, now).unwrap_or(Soil::new(u8::MAX, now));
        if soil.fed >= FED && soil.wear == 0 {
            return false;
        }
        (soil.fed, soil.wear) = (FED, 0);
        self.put(pos, soil);
        true
    }

    fn put(&mut self, pos: BlockPos, soil: Soil) {
        self.changed.insert(pos);
        if soil.is_fresh() {
            self.all.remove(&pos);
        } else {
            self.all.insert(pos, soil);
        }
    }

    pub fn save(&mut self) -> Result<(), String> {
        if self.changed.is_empty() {
            return Ok(());
        }
        let changed = std::mem::take(&mut self.changed);
        let done = db::transaction(|| {
            for pos in &changed {
                let key = [dims::id(pos.dimension).into(), (pos.x as i64).into(), (pos.y as i64).into(), (pos.z as i64).into()];
                match self.all.get(pos) {
                    Some(s) => {
                        let values: Vec<_> = key.into_iter().chain([(s.crop as i64).into(), (s.wear as i64).into(), (s.fed as i64).into(), (s.at as i64).into()]).collect();
                        db::execute("INSERT OR REPLACE INTO soil VALUES (?,?,?,?,?,?,?,?)", &values)?
                    }
                    None => db::execute("DELETE FROM soil WHERE dim=? AND x=? AND y=? AND z=?", &key)?,
                };
            }
            Ok(())
        });
        if done.is_err() {
            self.changed.extend(changed);
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_again_tires_it_and_change_helps() {
        let mut g = Ground::default();
        let p = BlockPos::new(1, 64, 1);
        for n in 1..=6 {
            assert_eq!(g.harvest(p, 3, 100).0.wear, n.min(MOST));
        }
        assert_eq!(g.at(p, 100).unwrap().wear_for(5), 2);
        assert_eq!(g.harvest(p, 5, 100).0.wear, 2);
        assert_eq!(g.harvest(p, 3, 100).0.wear, 0);
        assert!(g.at(p, 100).is_none(), "fresh ground is not kept");
    }

    #[test]
    fn rest_and_compost_help_too() {
        let mut g = Ground::default();
        let p = BlockPos::new(1, 64, 1);
        g.harvest(p, 3, 0);
        g.harvest(p, 3, 0);
        assert_eq!(g.at(p, REST + 5).unwrap().wear, 1);
        assert_eq!(g.at(p, REST * 9).unwrap().wear, 0);
        assert!(g.feed(p, 0) && !g.feed(p, 0));
        for _ in 0..FED {
            assert_eq!(g.harvest(p, 3, 0), (Soil { wear: 0, ..g.at(p, 0).unwrap_or(Soil::new(3, 0)) }, true));
        }
        assert_eq!(g.harvest(p, 3, 0).0.wear, 1);
    }
}
