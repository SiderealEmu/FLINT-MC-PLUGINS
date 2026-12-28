//! When something happens to a player, what it is, and where. It comes to those who are on
//! their way: only time in which they get somewhere counts.

use crate::config::Config;
use crate::land::{self, along, facing, flat};
use crate::past::Past;
use crate::rng::Rng;
use crate::scenes::{Place, SCENES, Scene, When};
use flint_plugin::prelude::*;
use std::collections::VecDeque;

/// Players this near to each other have an encounter together.
pub const TOGETHER: f64 = 48.0;
/// So many ticks pass until somebody one has met comes back: a day.
pub const LATER: u64 = 24_000;

/// Where a player has been in the last seconds.
#[derive(Default)]
pub struct Way {
    spots: VecDeque<Location>,
    health: f32,
    /// Ticks at which they were last hurt.
    hurt: u64,
}

impl Way {
    /// Once a second. True: this second was one on the road.
    pub fn step(&mut self, p: &Player, now: u64) -> bool {
        if p.health < self.health - 0.5 {
            self.hurt = now;
        }
        self.health = p.health;
        let gone = self.spots.back().map_or(0.0, |l| flat(l, &p.location));
        if gone > 60.0 {
            // That was not on foot.
            self.spots.clear();
        }
        self.spots.push_back(p.location);
        if self.spots.len() > 7 {
            self.spots.pop_front();
        }
        gone > 1.4 && gone < 60.0
    }

    /// Blocks a second, lately.
    pub fn speed(&self) -> f64 {
        let n = self.spots.len();
        if n < 2 { 0.0 } else { flat(&self.spots[0], &self.spots[n - 1]) / (n - 1) as f64 }
    }

    /// Which way they go.
    pub fn heading(&self, p: &Player) -> f64 {
        match self.spots.front() {
            Some(l) if flat(l, &p.location) > 5.0 => facing(l, &p.location) as f64,
            _ => p.location.yaw as f64,
        }
    }

    pub fn is_calm(&self, now: u64) -> bool {
        now > self.hurt + 200 || self.hurt == 0
    }
}

/// Whether somebody stands on something that moves: an airship, a boat built of blocks.
fn on_ship(p: &Player) -> bool {
    (crate::plugin::runs("skywright") || crate::plugin::runs("tidewright")) && server::structures().into_iter().any(|s| server::structure_standing(s).contains(&p.id))
}

/// What kind of place a player is in, if any encounter knows it.
pub fn place_of(p: &Player) -> Option<Place> {
    let l = p.location;
    match l.dimension {
        Dimension::Nether => (l.y < 122.0).then_some(Place::Nether),
        Dimension::Overworld => {
            let g = land::ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32)?;
            let over = l.y - (g.y + 1) as f64;
            if over > 18.0 {
                // Whoever steers sits, and does not count as standing there.
                return (server::vehicle(p.id).is_some() || on_ship(p)).then_some(Place::Aloft);
            }
            if over < -14.0 {
                return (l.y < 50.0).then_some(Place::Deep);
            }
            if !(-2.5..6.0).contains(&over) {
                return None;
            }
            if g.wet { (server::vehicle(p.id).is_some() || on_ship(p)).then_some(Place::Sea) } else { Some(Place::Road) }
        }
        _ => None,
    }
}

fn fits_time(when: When) -> bool {
    let t = server::time_of_day() % 24_000;
    match when {
        When::Any => true,
        When::Day => !(11_800..23_400).contains(&t),
        When::Night => (13_000..22_000).contains(&t),
    }
}

fn fits_season(wants: Option<&str>, is: Option<&str>) -> bool {
    wants.is_none_or(|w| is.is_some_and(|i| w == "any" || w == i))
}

/// Whether this server has what it is about.
pub fn is_here(scene: &Scene) -> bool {
    scene.with.is_empty() || scene.with.iter().any(|p| crate::plugin::runs(p))
}

/// What a fortune teller sees coming for a player.
pub fn fate(past: &Past, cfg: &Config, now: u64, rng: &mut Rng) -> Option<&'static Scene> {
    let of: Vec<_> = choices(Place::Road, None, past, cfg, now).into_iter().filter(|(s, _)| s.when == When::Any && s.place == Place::Road).collect();
    pick(&of, rng)
}

/// Whether a player can have this one now, wherever it would be.
pub fn may(scene: &Scene, past: &Past, cfg: &Config, now: u64) -> bool {
    if cfg.without.iter().any(|w| w == scene.id) || scene.fight && !cfg.fights && scene.after.is_none() || scene.id == "pickpocket" && !cfg.pickpocket {
        return false;
    }
    if past.recent.iter().any(|r| r == scene.id) || !is_here(scene) {
        return false;
    }
    match scene.after {
        // (A deed from the future is from a world that is gone.)
        Some(deed) => past.deeds.get(deed).is_some_and(|at| *at > now || now - at >= LATER),
        None => true,
    }
}

/// How likely one is: what they have not seen yet comes first, and old acquaintances even more so.
pub fn weight(scene: &Scene, past: &Past) -> f64 {
    match past.times(scene.id) {
        0 if scene.after.is_some() => 14.0,
        0 => 6.0,
        n => 1.0 / n as f64,
    }
}

/// Fights come less often to whoever is to have it calm, and more often to whoever is far on.
pub fn by_peril(mut from: Vec<(&'static Scene, f64)>, peril: f64) -> Vec<(&'static Scene, f64)> {
    from.iter_mut().filter(|f| f.0.fight).for_each(|f| f.1 *= peril);
    from
}

/// Picks one of these by their weights.
pub fn pick<'a>(from: &[(&'a Scene, f64)], rng: &mut Rng) -> Option<&'a Scene> {
    let all: f64 = from.iter().map(|f| f.1).sum();
    let mut at = rng.unit() * all;
    from.iter()
        .find(|f| {
            at -= f.1;
            at <= 0.0
        })
        .or(from.last())
        .map(|f| f.0)
}

/// The yaw from one place to another, square to the world.
fn square(from: &Location, to: &Location) -> f32 {
    (facing(from, to) / 90.0).round() * 90.0
}

/// Somewhere to stand near a player, in full view, inside of a place.
fn near(scene: &Scene, me: &Location, heading: f64) -> Option<Location> {
    let from = me.offset(0.0, 1.5, 0.0);
    let deep = scene.place == Place::Site("drowned");
    [1.0, 0.75, 1.3, 0.55].into_iter().flat_map(|f| [0.0, 30.0, -30.0, 60.0, -60.0, 95.0, -95.0, 135.0, -135.0, 180.0].map(|t| (f, t))).find_map(|(f, turn)| {
        let at = along(me, heading + turn, scene.far * f);
        let at = Location { x: at.x.floor() + 0.5, z: at.z.floor() + 0.5, ..at };
        let l = if deep { land::seabed(&at, 7) } else { land::footing(&at, 2) }?;
        let d = Vec3::new(l.x - from.x, l.y + 1.0 - from.y, l.z - from.z);
        let seen = server::raycast(from, d, (d.x * d.x + d.y * d.y + d.z * d.z).sqrt(), RayStops::BLOCKS, None).is_none();
        let room = scene.room < 1.0 || (0..4).filter(|k| land::footing(&along(&l, *k as f64 * 90.0, scene.room), 1).is_some()).count() >= 3;
        (seen && room).then_some(l)
    })
}

/// Where this one can be for a player who goes that way, if anywhere.
pub fn spot(scene: &Scene, p: &Player, heading: f64, speed: f64, rng: &mut Rng) -> Option<Location> {
    let me = p.location;
    let wet = |l: &Location| land::ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32).filter(|g| g.wet).map(|g| g.y);
    let far = scene.far + (speed * 2.5).min(18.0);
    let first = rng.unit() * 24.0 - 12.0;
    let turned = |l: Location| Location { yaw: square(&l, &me), pitch: 0.0, ..l };
    [0.0, 18.0, -18.0, 34.0, -34.0].into_iter().find_map(|turn| {
        let at = along(&me, heading + first + turn, far);
        match scene.place {
            Place::Road => land::clearing(&at, scene.room).filter(|l| (l.y - me.y).abs() < 14.0).map(turned),
            Place::Shore => {
                let l = land::clearing(&at, scene.room)?;
                let water = (0..8).filter(|k| wet(&along(&l, *k as f64 * 45.0, 7.0)).is_some()).count();
                (water >= 2 && (l.y - me.y).abs() < 14.0).then(|| turned(l))
            }
            Place::Sea => {
                let y = wet(&at)?;
                let open = (0..8).all(|k| wet(&along(&at, k as f64 * 45.0, scene.room + 3.0)) == Some(y));
                open.then(|| turned(Location { y: y as f64 + 0.9, ..at }))
            }
            Place::Deep | Place::Aloft => Some(turned(me)),
            Place::Site(_) | Place::Arrival => near(scene, &me, heading).map(turned),
            Place::Nether => {
                // There is a roof, so the floor is looked for at the player's own height.
                let l = land::footing(&at, 8)?;
                let even = (0..4).all(|k| land::footing(&along(&l, k as f64 * 90.0, scene.room), 1).is_some());
                even.then(|| turned(Location { x: l.x.floor() + 0.5, z: l.z.floor() + 0.5, ..l }))
            }
        }
    })
}

/// Which encounters there are for somebody in such a place, now, where it is this season.
pub fn choices(place: Place, season: Option<&str>, past: &Past, cfg: &Config, now: u64) -> Vec<(&'static Scene, f64)> {
    let there = |s: &Scene| s.place == place || place == Place::Road && s.place == Place::Shore;
    SCENES.iter().filter(|s| there(s) && fits_time(s.when) && fits_season(s.season, season) && may(s, past, cfg, now)).map(|s| (s, weight(s, past) * if s.place == Place::Shore { 3.0 } else { 1.0 })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::named;

    #[test]
    fn what_is_new_comes_first_and_nothing_twice_in_a_row() {
        let (cfg, mut past) = (Config::default(), Past::default());
        let bees = named("bees").unwrap();
        assert!(may(bees, &past, &cfg, 0));
        let fresh = weight(bees, &past);
        past.note("bees");
        assert!(!may(bees, &past, &cfg, 0) && weight(bees, &past) < fresh);
        for s in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            past.note(s);
        }
        assert!(may(bees, &past, &cfg, 0));
    }

    #[test]
    fn friends_take_a_day() {
        let (mut cfg, mut past) = (Config::default(), Past::default());
        let again = named("tonic_again").unwrap();
        assert!(!may(again, &past, &cfg, 90_000));
        past.deeds.insert("tonic".into(), 80_000);
        assert!(!may(again, &past, &cfg, 90_000) && may(again, &past, &cfg, 80_000 + LATER));
        assert!(may(again, &past, &cfg, 10), "a new world");
        cfg.without = vec!["tonic_again".into()];
        assert!(!may(again, &past, &cfg, 10));
        cfg.fights = false;
        assert!(!may(named("knight").unwrap(), &past, &cfg, 10));
    }

    #[test]
    fn snow_is_for_winter() {
        assert!(fits_season(None, None) && fits_season(None, Some("winter")) && fits_season(Some("winter"), Some("winter")) && fits_season(Some("any"), Some("spring")));
        assert!(!fits_season(Some("winter"), Some("summer")) && !fits_season(Some("winter"), None) && !fits_season(Some("any"), None));
    }

    #[test]
    fn every_weight_has_its_share() {
        let mut rng = Rng::new(7);
        let of = [(named("bees").unwrap(), 9.0), (named("star").unwrap(), 1.0)];
        let bees = (0..1000).filter(|_| pick(&of, &mut rng).unwrap().id == "bees").count();
        assert!((850..950).contains(&bees), "{bees}");
        assert!(pick(&[], &mut rng).is_none());
    }
}
