//! The land around players grows more dangerous as their story goes on. Whoever has only just woken
//! up on the hillside meets few monsters, and hardly any of the nasty ones; from the fifth chapter
//! on it is the plain game's, and later there is more of what the story and other plugins bring.
//! Those hear of it by `saga:peril` (see `shared/peril`).

use flint_plugin::prelude::*;
use std::collections::HashMap;

/// By chapter, in percent of what is usual.
const BY_CHAPTER: [u32; 11] = [25, 45, 65, 85, 100, 115, 130, 145, 160, 180, 200];
/// How many monsters the game has around a player, and how far from them it puts any.
const MOST: f64 = 70.0;
const AROUND: f64 = 128.0;
/// Players this near each other are looked around once for all of them.
const TOGETHER: f64 = 32.0;
/// Those that a beginner should hardly meet: they burst, poison, fly or come in a band.
const NASTY: [&str; 6] = ["creeper", "cave_spider", "enderman", "witch", "phantom", "pillager"];

/// What it is in a chapter. Whoever is not in the first yet is as new as can be.
pub fn percent(chapter: u32) -> u32 {
    BY_CHAPTER[(chapter.max(1) as usize - 1).min(BY_CHAPTER.len() - 1)]
}

/// How many of those the game would bring are let in, by kind.
fn share(kind: &str, peril: f64) -> f64 {
    if NASTY.contains(&kind) { (peril * peril).min(1.0) } else { 1.0 }
}

struct Around {
    at: Location,
    peril: f64,
    /// How many more monsters there may be around them. Only counted for beginners.
    room: f64,
}

#[derive(Default)]
pub struct Calm {
    of: HashMap<String, u32>,
    here: Vec<Around>,
}

impl Calm {
    /// Who is how far. True if that is news.
    pub fn know(&mut self, of: HashMap<String, u32>) -> bool {
        let news = self.of != of;
        self.of = of;
        news
    }

    pub fn said(&self) -> String {
        let mut lines: Vec<String> = self.of.iter().map(|(who, n)| format!("{who} {n}")).collect();
        lines.sort();
        lines.join("\n")
    }

    pub fn peril(&self, uuid: &str) -> f64 {
        self.of.get(uuid).map_or(peril::USUAL, |n| *n as f64 / 100.0)
    }

    /// Where everybody is, and how many monsters are around the beginners among them.
    pub fn look(&mut self, players: &[Player], monster: impl Fn(&Entity) -> bool) {
        let there = players.iter().filter(|p| p.location.dimension == Dimension::Overworld && p.game_mode != GameMode::Spectator);
        self.here = there.map(|p| Around { at: p.location, peril: self.peril(&p.uuid), room: f64::INFINITY }).collect();
        let beginners: Vec<Location> = self.here.iter().filter(|a| a.peril < peril::USUAL).map(|a| a.at).collect();
        let groups: Vec<(Location, f64, Vec<Location>)> = crowd::groups(&beginners, TOGETHER)
            .into_iter()
            .map(|(at, far)| (at, far, server::entities_near(at, AROUND + far + 0.01).iter().filter(|e| monster(e)).map(|e| e.location).collect()))
            .collect();
        for a in self.here.iter_mut().filter(|a| a.peril < peril::USUAL) {
            let Some((.., monsters)) = groups.iter().find(|(at, far, _)| at.distance(&a.at) <= *far) else { continue };
            a.room = MOST * a.peril - monsters.iter().filter(|m| m.distance(&a.at) <= AROUND).count() as f64;
        }
    }

    /// Whether a monster that comes up by itself may.
    pub fn lets_in(&mut self, kind: &str, at: &Location, dice: f64) -> bool {
        if at.dimension != Dimension::Overworld || self.here.iter().all(|a| a.peril >= peril::USUAL) {
            return true;
        }
        let far = |a: &Around| a.at.distance(at);
        let peril = peril::at(self.here.iter().map(|a| (a.peril, far(a))));
        if peril >= peril::USUAL {
            return true;
        }
        let full = self.here.iter().any(|a| a.peril <= peril && a.room < 1.0 && far(a) <= AROUND);
        if full || dice >= share(kind, peril) {
            return false;
        }
        for a in self.here.iter_mut().filter(|a| a.at.distance(at) <= AROUND) {
            a.room -= 1.0;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calm(all: &[(f64, f64, f64)]) -> Calm {
        Calm { of: HashMap::new(), here: all.iter().map(|(x, peril, room)| Around { at: Location::new(*x, 64.0, 0.0), peril: *peril, room: *room }).collect() }
    }

    #[test]
    fn it_only_ever_gets_harder() {
        assert_eq!((percent(0), percent(1), percent(5), percent(11), percent(99)), (25, 25, 100, 200, 200));
        assert!(BY_CHAPTER.is_sorted());
    }

    #[test]
    fn beginners_meet_few_and_others_as_many_as_ever() {
        let at = Location::new(30.0, 64.0, 0.0);
        let mut c = calm(&[(0.0, 0.25, 2.0)]);
        assert!(!c.lets_in("creeper", &at, 0.5) && c.lets_in("creeper", &at, 0.01));
        assert!(c.lets_in("zombie", &at, 0.99) && !c.lets_in("zombie", &at, 0.0), "no room is left");
        assert!(calm(&[(0.0, 1.3, f64::INFINITY)]).lets_in("creeper", &at, 0.99) && calm(&[]).lets_in("creeper", &at, 0.99));
        // Far from the beginner, next to somebody who is further on.
        let mut both = calm(&[(0.0, 0.25, 0.0), (300.0, 2.0, f64::INFINITY)]);
        assert!(both.lets_in("creeper", &Location::new(290.0, 64.0, 0.0), 0.99) && !both.lets_in("zombie", &at, 0.0));
        assert!(both.lets_in("zombie", &Location { dimension: Dimension::Nether, ..at }, 0.99));
    }
}
