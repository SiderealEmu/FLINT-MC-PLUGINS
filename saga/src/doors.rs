//! The portals each player has gone through, so that whoever dies on the other side is told the
//! way back to them.

use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use std::collections::{BTreeMap, HashMap};

/// By the dimension a portal is in and the one it leads to.
type Known = BTreeMap<String, (i32, i32, i32)>;

#[derive(Default)]
pub struct Doors {
    known: HashMap<String, Known>,
    /// Who has just gone through one, and out of which dimension.
    passing: HashMap<String, Dimension>,
}

fn key(uuid: &str) -> String {
    format!("door/{uuid}")
}

fn name(at: Dimension, to: Dimension) -> String {
    format!("{} {}", at.id(), to.id())
}

impl Doors {
    fn of(&mut self, uuid: &str) -> &mut Known {
        self.known.entry(uuid.into()).or_insert_with(|| storage::get(&key(uuid)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
    }

    fn keep(&mut self, uuid: &str, at: &Location, to: Dimension) {
        let b = at.block();
        let known = self.of(uuid);
        if known.insert(name(at.dimension, to), (b.x, b.y, b.z)) == Some((b.x, b.y, b.z)) {
            return;
        }
        if let Err(e) = serde_json::to_string(known).map_err(|e| e.to_string()).and_then(|t| storage::set(&key(uuid), t)) {
            log(LogLevel::Warn, &format!("the portals of {uuid} cannot be saved: {e}"));
        }
    }

    /// A player goes through a portal.
    pub fn through(&mut self, uuid: &str, at: &Location, to: Dimension) {
        if at.dimension == to {
            return;
        }
        self.keep(uuid, at, to);
        self.passing.insert(uuid.into(), at.dimension);
    }

    /// Where a player is, once a second: whoever has come out of a portal stands in the one that
    /// leads back. (Nobody comes out of one in the End.)
    pub fn look(&mut self, p: &Player) {
        self.of(&p.uuid);
        let Some(from) = self.passing.get(&p.uuid).copied().filter(|d| *d != p.location.dimension) else { return };
        self.passing.remove(&p.uuid);
        if p.location.dimension != Dimension::TheEnd && from != Dimension::TheEnd {
            self.keep(&p.uuid, &p.location, from);
        }
    }

    /// The portal that a player knows from one dimension to another.
    pub fn from(&self, uuid: &str, at: Dimension, to: Dimension) -> Option<Location> {
        self.known.get(uuid)?.get(&name(at, to)).map(|(x, y, z)| at.block(*x, *y, *z).center())
    }

    pub fn quit(&mut self, uuid: &str) {
        self.known.remove(uuid);
        self.passing.remove(uuid);
    }

    /// They were all in another world.
    pub fn forget(&mut self) {
        for k in storage::keys("door/") {
            storage::delete(&k);
        }
        self.known.values_mut().for_each(BTreeMap::clear);
        self.passing.clear();
    }
}
