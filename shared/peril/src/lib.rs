//! How dangerous the land is to be for each player: little for whoever has only begun the story
//! of the plugin Saga, more than usual for whoever is far on. Saga says it (`saga:peril`), and
//! plugins that bring what hurts players bring less or more of it. Without Saga all is as usual.
//!
//! It does not know the server, so that plugins built for any Flint interface can share it.
//!
//! ```text
//! server::publish(peril::ASK, "");                               // in `enable`
//! if topic == peril::TOPIC { self.peril.hear(&payload); }        // in `on_message`
//! ```

use std::collections::HashMap;

/// What Saga says: a line `<player uuid> <percent>` for everyone in the story. Empty when it stops.
pub const TOPIC: &str = "saga:peril";
/// Has Saga say it.
pub const ASK: &str = "saga:peril?";
/// As dangerous as it is without a story.
pub const USUAL: f64 = 1.0;
/// Within so many blocks everybody counts, and the land is as calm as for the one who needs it most.
pub const TOGETHER: f64 = 64.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peril(HashMap<String, f64>);

impl Peril {
    pub fn hear(&mut self, said: &str) {
        self.0 = said
            .lines()
            .filter_map(|l| {
                let (who, percent) = l.split_once(' ')?;
                Some((who.to_string(), percent.trim().parse::<u32>().ok()?.min(1000) as f64 / 100.0))
            })
            .collect();
    }

    /// Whether it is the usual for everybody, so that nobody needs to be looked for.
    pub fn is_usual(&self) -> bool {
        self.0.is_empty()
    }

    pub fn of(&self, uuid: &str) -> f64 {
        self.0.get(uuid).copied().unwrap_or(USUAL)
    }

    /// The most it is for anybody, and never less than the usual.
    pub fn most(&self) -> f64 {
        self.0.values().copied().fold(USUAL, f64::max)
    }

    /// What it is at a place, from the UUIDs of the players in its dimension and how far each is.
    pub fn at<'a>(&self, players: impl IntoIterator<Item = (&'a str, f64)>) -> f64 {
        at(players.into_iter().map(|(who, far)| (self.of(who), far)))
    }
}

/// What it is at a place: the least of those who are near, else that of the nearest.
pub fn at(players: impl IntoIterator<Item = (f64, f64)>) -> f64 {
    let (mut near, mut nearest) = (None::<f64>, None::<(f64, f64)>);
    for (p, far) in players {
        if far <= TOGETHER {
            near = Some(near.map_or(p, |n| n.min(p)));
        }
        if nearest.is_none_or(|n| far < n.1) {
            nearest = Some((p, far));
        }
    }
    near.or(nearest.map(|n| n.0)).unwrap_or(USUAL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_as_calm_as_the_newest_nearby_needs() {
        let mut p = Peril::default();
        assert!(p.is_usual() && p.most() == 1.0 && p.at([("a", 3.0)]) == 1.0);
        p.hear("a 25\nb 200\nnonsense\nc x");
        assert_eq!((p.of("a"), p.of("b"), p.of("c"), p.most()), (0.25, 2.0, 1.0, 2.0));
        assert_eq!(p.at([("a", 60.0), ("b", 5.0)]), 0.25);
        assert_eq!(p.at([("a", 90.0), ("b", 70.0)]), 2.0);
        assert_eq!(p.at([]), 1.0);
        p.hear("");
        assert!(p.is_usual());
    }
}
