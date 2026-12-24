//! What each player has met, and what they did there. People they met may come back to it.

use flint_plugin::{LogLevel, log, storage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many of the last ones do not come again yet.
pub const RECENT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Past {
    /// How often each encounter took place.
    pub met: BTreeMap<String, u32>,
    pub recent: Vec<String>,
    /// What the player did, and at which time of the world (ticks) they did it.
    pub deeds: BTreeMap<String, u64>,
    /// They want to be left alone.
    pub quiet: bool,
    /// What a fortune teller saw coming: the next one, by its name.
    pub fate: Option<String>,
    /// Seconds on the road until something happens again.
    pub road: Option<f64>,
}

fn key(uuid: &str) -> String {
    format!("past/{uuid}")
}

impl Past {
    pub fn load(uuid: &str) -> Past {
        storage::get(&key(uuid)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, uuid: &str) {
        if let Err(e) = serde_json::to_string(self).map_err(|e| e.to_string()).and_then(|t| storage::set(&key(uuid), t)) {
            log(LogLevel::Warn, &format!("what a player met cannot be kept: {e}"));
        }
    }

    pub fn note(&mut self, id: &str) {
        *self.met.entry(id.into()).or_default() += 1;
        self.pass(id);
    }

    /// It was there, whether or not they took notice: not that one again soon.
    pub fn pass(&mut self, id: &str) {
        self.recent.retain(|r| r != id);
        self.recent.push(id.into());
        if self.recent.len() > RECENT {
            self.recent.remove(0);
        }
    }

    pub fn times(&self, id: &str) -> u32 {
        self.met.get(id).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_ones_are_remembered() {
        let mut p = Past::default();
        for n in 0..12 {
            p.note(&format!("e{n}"));
        }
        p.note("e11");
        assert_eq!(p.recent.len(), RECENT);
        assert_eq!((p.times("e11"), p.times("e3"), p.times("x")), (2, 1, 0));
        let back: Past = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }
}
