//! Places where a mob comes back some time after it was beaten.

use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::collections::BTreeMap;

/// Somebody has to be this near for a mob to come.
const NEAR: f64 = 48.0;
pub const KEY: &str = "place/";

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub mob: String,
    pub at: Location,
    /// Seconds until one comes back.
    pub every: u64,
    pub most: usize,
    /// How far they go from it before they are brought back; 0: as far as they like.
    pub leash: f64,
    /// The game's time from which on the next may come.
    pub due: u64,
}

impl Place {
    fn save(&self) -> String {
        let l = &self.at;
        format!("{} {} {:.2} {:.2} {:.2} {:.0} {} {} {} {}", self.mob, l.dimension.id(), l.x, l.y, l.z, l.yaw, self.every, self.most, self.leash, self.due)
    }

    fn read(t: &str) -> Option<Place> {
        let w: Vec<&str> = t.split(' ').collect();
        let [mob, dimension, x, y, z, yaw, every, most, leash, due] = w[..] else { return None };
        let at = dimension_named(dimension)?.at(x.parse().ok()?, y.parse().ok()?, z.parse().ok()?);
        Some(Place { mob: mob.into(), at: Location { yaw: yaw.parse().ok()?, ..at }, every: every.parse().ok()?, most: most.parse().ok()?, leash: leash.parse().ok()?, due: due.parse().ok()? })
    }
}

/// `Dimension::named`, which asks the server only for those it does not have by itself.
pub fn dimension_named(id: &str) -> Option<Dimension> {
    [Dimension::Overworld, Dimension::Nether, Dimension::TheEnd].into_iter().find(|d| d.id() == id).or_else(|| Dimension::named(id))
}

#[derive(Default)]
pub struct Places(pub BTreeMap<u32, Place>);

impl Places {
    pub fn load() -> Places {
        Places(storage::keys(KEY).into_iter().filter_map(|k| Some((k[KEY.len()..].parse().ok()?, Place::read(&storage::get(&k)?)?))).collect())
    }

    pub fn set(&mut self, n: u32, p: Place) {
        if let Err(e) = storage::set(&format!("{KEY}{n}"), p.save()) {
            warn!("place {n} cannot be saved: {e}");
        }
        self.0.insert(n, p);
    }

    pub fn add(&mut self, p: Place) -> u32 {
        let n = self.0.keys().next_back().map_or(1, |n| n + 1);
        self.set(n, p);
        n
    }

    pub fn remove(&mut self, n: u32) -> Option<Place> {
        storage::delete(&format!("{KEY}{n}"));
        self.0.remove(&n)
    }

    /// One of a place's mobs is gone: the next comes after its time.
    pub fn lost(&mut self, n: u32, time: u64) {
        if let Some(p) = self.0.get(&n).cloned() {
            self.set(n, Place { due: time + p.every * 20, ..p });
        }
    }

    /// The places where one is to come now. `there` says how many a place has.
    pub fn ready(&self, players: &[Player], time: u64, there: impl Fn(u32) -> usize) -> Vec<u32> {
        let near = |p: &Place| players.iter().any(|x| x.game_mode != GameMode::Spectator && x.location.dimension == p.at.dimension && x.location.distance(&p.at) < NEAR);
        self.0.iter().filter(|(n, p)| time >= p.due && near(p) && there(**n) < p.most && server::is_in_play(p.at.block())).map(|(n, _)| *n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_as_it_was_saved() {
        let p = Place { mob: "frostking".into(), at: Location { yaw: 90.0, ..Dimension::Nether.at(1.5, 64.0, -7.25) }, every: 600, most: 2, leash: 24.0, due: 1234 };
        assert_eq!(Place::read(&p.save()), Some(p));
        assert_eq!(Place::read("frostking minecraft:overworld 1"), None);
    }
}
