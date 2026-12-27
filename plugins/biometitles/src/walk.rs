//! When a player has truly come into a biome: not on a step over its edge, and not when
//! they were there a moment ago. Times are in ticks.

use std::collections::HashMap;

/// How long things take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// How long they must be in it.
    pub settle: u64,
    /// The same after joining or changing the dimension, while the world still loads.
    pub arrive: u64,
    /// How long after leaving a biome its name stays away.
    pub repeat: u64,
    /// The least time between two titles.
    pub gap: u64,
}

pub struct Walk {
    dimension: String,
    /// They came from another dimension and it was not said yet.
    crossed: bool,
    /// Where they are, and since when.
    here: String,
    since: u64,
    wait: u64,
    /// The biome that counts as theirs until they settle in another.
    home: Option<String>,
    /// When they left the biomes they were in lately.
    left: HashMap<String, u64>,
    shown: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub enum Entered {
    Biome,
    /// The biome, and the dimension with it.
    Dimension,
    /// They are in it now, but were a moment ago too.
    Again,
}

impl Walk {
    pub fn new(now: u64, dimension: &str, biome: &str, pace: Pace) -> Walk {
        Walk {
            dimension: dimension.into(),
            crossed: false,
            here: biome.into(),
            since: now,
            wait: pace.arrive,
            home: None,
            left: HashMap::new(),
            shown: None,
        }
    }

    /// Where the player is now. Answers once for each biome they come into.
    pub fn step(&mut self, now: u64, dimension: &str, biome: &str, pace: Pace) -> Option<Entered> {
        if self.dimension != dimension {
            self.dimension = dimension.into();
            self.crossed = true;
            self.leave(now);
            (self.here, self.since, self.wait) = (biome.into(), now, pace.arrive);
        } else if self.here != biome {
            (self.here, self.since) = (biome.into(), now);
            // Someone who still arrives keeps the longer wait.
            if self.home.is_some() {
                self.wait = pace.settle;
            }
        }
        if self.home.as_deref() == Some(biome) || now < self.since + self.wait {
            return None;
        }
        if !self.crossed && self.shown.is_some_and(|t| now < t + pace.gap) {
            return None;
        }
        self.leave(self.since);
        self.left.retain(|_, t| now < *t + pace.repeat);
        self.home = Some(biome.into());
        let again = self.left.contains_key(biome);
        Some(if std::mem::take(&mut self.crossed) {
            Entered::Dimension
        } else if again {
            Entered::Again
        } else {
            Entered::Biome
        })
    }

    /// A title went out.
    pub fn told(&mut self, now: u64) {
        self.shown = Some(now);
    }

    fn leave(&mut self, when: u64) {
        if let Some(b) = self.home.take() {
            self.left.insert(b, when);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACE: Pace = Pace { settle: 30, arrive: 60, repeat: 1000, gap: 100 };
    const LAND: &str = "minecraft:overworld";

    /// Stands in a biome from `from` to `to` and says what was entered when.
    fn stay(w: &mut Walk, from: u64, to: u64, dimension: &str, biome: &str) -> Vec<(u64, Entered)> {
        let mut out = Vec::new();
        for now in (from..to).step_by(10) {
            if let Some(e) = w.step(now, dimension, biome, PACE) {
                if e != Entered::Again {
                    w.told(now);
                }
                out.push((now, e));
            }
        }
        out
    }

    #[test]
    fn a_biome_is_entered_once() {
        let mut w = Walk::new(0, LAND, "plains", PACE);
        assert_eq!(stay(&mut w, 0, 500, LAND, "plains"), [(60, Entered::Biome)]);
        assert_eq!(stay(&mut w, 500, 900, LAND, "forest"), [(530, Entered::Biome)]);
    }

    #[test]
    fn a_step_over_the_edge_is_nothing() {
        let mut w = Walk::new(0, LAND, "plains", PACE);
        stay(&mut w, 0, 500, LAND, "plains");
        assert_eq!(stay(&mut w, 500, 520, LAND, "forest"), []);
        assert_eq!(stay(&mut w, 520, 2000, LAND, "plains"), []);
    }

    #[test]
    fn coming_back_soon_is_quiet_and_later_is_not() {
        let mut w = Walk::new(0, LAND, "plains", PACE);
        stay(&mut w, 0, 3000, LAND, "plains");
        stay(&mut w, 3000, 3200, LAND, "river");
        assert_eq!(stay(&mut w, 3200, 3500, LAND, "plains"), [(3230, Entered::Again)]);
        assert_eq!(stay(&mut w, 3500, 5000, LAND, "forest"), [(3530, Entered::Biome)]);
        assert_eq!(stay(&mut w, 5000, 5200, LAND, "plains"), [(5030, Entered::Biome)]);
    }

    #[test]
    fn titles_keep_their_distance_but_are_not_lost() {
        let mut w = Walk::new(0, LAND, "plains", PACE);
        stay(&mut w, 0, 70, LAND, "plains");
        assert_eq!(stay(&mut w, 70, 400, LAND, "forest"), [(160, Entered::Biome)]);
    }

    #[test]
    fn a_dimension_is_always_told() {
        let mut w = Walk::new(0, LAND, "plains", PACE);
        stay(&mut w, 0, 500, LAND, "plains");
        assert_eq!(stay(&mut w, 500, 600, "minecraft:the_nether", "nether_wastes"), [(560, Entered::Dimension)]);
        assert_eq!(stay(&mut w, 600, 700, LAND, "plains"), [(660, Entered::Dimension)]);
        assert_eq!(stay(&mut w, 700, 2500, LAND, "plains"), []);
    }
}
