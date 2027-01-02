//! People go home when a storm of the plugin Tempest comes over them (or the game's own thunder, without it), and
//! before a red moon of Nightfall rises. They stay by their beds until it is over. Guards keep their watch.

use crate::{folk, talk};
use flint_plugin::prelude::*;
use std::collections::HashMap;
use winds::Storms;

/// How far from their bed they go meanwhile: no room for the other side of a wall. Nobody else gives somebody of a
/// village just this much, so one is known by it who was sent home before a crash, or was out of play when it ended.
const ROOM: f32 = 1.8125;
const PACE: f64 = 0.85;
/// How far from them a bed may be.
const BEDS: u32 = 48;
/// So many are sent home in one go.
const AT_ONCE: usize = 10;
/// Nobody asks again for so many ticks about one who has no bed, or is busy for another plugin.
const LATER: u64 = 1_200;
/// How strong a storm is when they go in, and when they dare come out again.
const COMES: f64 = 0.35;
const GOES: f64 = 0.15;

/// What they hide from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fear {
    Storm,
    Night,
}

#[derive(Default)]
pub struct Shelter {
    pub storms: Storms,
    red: bool,
    red_tonight: bool,
    /// Who is at home for it, and where that is.
    home: HashMap<i32, Location>,
    /// Who is left alone, and until when.
    left: HashMap<i32, u64>,
}

/// Drizzle, rain, fog and heat keep nobody from their work.
fn drives_in(kind: &str) -> bool {
    matches!(kind, "downpour" | "thunderstorm" | "hail" | "blizzard" | "sandstorm" | "windstorm" | "tornado")
}

/// The bed somebody sleeps in, from their data.
fn bed(data: &str) -> Option<[i32; 3]> {
    let (_, home) = data.split_once("minecraft:home")?;
    let (_, pos) = home.split_once("pos:")?;
    let (_, pos) = pos.split_once("[I;")?;
    let (pos, _) = pos.split_once(']')?;
    let n: Vec<i32> = pos.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
    n.try_into().ok()
}

/// Of beds, the nearest first, and how many go to each: the nearest of those with the fewest. In a village nobody has
/// slept in yet all of a house would stand round the same one otherwise.
fn least_crowded(beds: impl Iterator<Item = (BlockPos, u32)>) -> Option<BlockPos> {
    beds.min_by_key(|(_, n)| *n).map(|(b, _)| b)
}

fn is_ours(t: &MobTask) -> bool {
    matches!(t, MobTask::StayNear(s) if s.radius == ROOM)
}

impl Shelter {
    /// What Nightfall tells (`nightfall:now`).
    pub fn hear_night(&mut self, payload: &str) {
        let v: serde_json::Value = serde_json::from_str(payload).unwrap_or_default();
        (self.red, self.red_tonight) = (v["now"] == "red", v["tonight"] == "red");
    }

    /// Whether it is time to be at home at a place. `inside`: for who is there already.
    fn fear(&self, at: &Location, now: u64, time: u32, inside: bool) -> Option<Fear> {
        // (They start before it rises, to be in when it does.)
        if self.red || self.red_tonight && (11_500..23_500).contains(&time) {
            return Some(Fear::Night);
        }
        let enough = if inside { GOES } else { COMES };
        let storm = if self.storms.known(now) {
            self.storms.at(at.x, at.z, now).is_some_and(|(s, h)| h >= enough && drives_in(&s.kind))
        } else {
            server::weather_at(*at).thunder > 0.5
        };
        storm.then_some(Fear::Storm)
    }

    /// Looks over the people around some players, and sends home who should be there. Who says something about it, and what.
    pub fn look<'a>(&mut self, people: &[(&'a Entity, Option<&'static folk::Body>)], now: u64, time: u32, rng: &mut crate::rng::Rng) -> Option<(&'a Entity, &'static str)> {
        let mut first = None;
        let mut sent = 0;
        for (e, body) in people {
            if sent >= AT_ONCE {
                break;
            }
            if body.is_some_and(|b| b.is_guard()) || self.home.contains_key(&e.id) || self.left.get(&e.id).is_some_and(|t| *t > now) {
                continue;
            }
            // (Those in a village below the ground don't hear of any of it.)
            let Some(fear) = self.fear(&e.location, now, time, false).filter(|_| body.is_none_or(|b| b.style != "deepdelve")) else { continue };
            sent += 1;
            match self.send(e) {
                Some(home) => {
                    self.home.insert(e.id, home);
                    if home.distance(&e.location) > 5.0 {
                        first = first.or(Some((*e, talk::shelter(fear, rng))));
                    }
                }
                None => _ = self.left.insert(e.id, now + LATER),
            }
        }
        first
    }

    fn send(&self, e: &Entity) -> Option<Location> {
        if let Some(t) = e.task() {
            let MobTask::StayNear(s) = &t else { return None };
            return is_ours(&t).then(|| Location { x: s.at.x, y: s.at.y, z: s.at.z, ..e.location });
        }
        let here = e.location.block();
        let own = bed(&server::entity_data(e.id).unwrap_or_default()).map(|[x, y, z]| BlockPos { x, y, z, ..here });
        let near = |b: &BlockPos| (b.x - here.x).abs().max((b.z - here.z).abs()) <= 2 * BEDS as i32;
        let bed = own.filter(near).or_else(|| {
            let beds = here.points_of_interest(BEDS, "minecraft:home").ok()?;
            let here = |b: &BlockPos| self.home.values().filter(|h| h.block() == *b).count() as u32;
            least_crowded(beds.iter().map(|b| (b.pos, b.taken + here(&b.pos))))
        })?;
        let home = bed.center().offset(0.0, 0.06, 0.0);
        e.set_task(StayTask { at: Vec3::new(home.x, home.y, home.z), radius: ROOM, speed: PACE }).ok()?;
        Some(home)
    }

    /// Lets those out whom nothing keeps in any more.
    pub fn let_out(&mut self, now: u64, time: u32) {
        let mut home = std::mem::take(&mut self.home);
        home.retain(|id, at| {
            let stays = self.fear(at, now, time, true).is_some();
            if !stays {
                let _ = server::set_task(*id, None);
            }
            stays
        });
        self.home = home;
        self.left.retain(|_, t| *t > now);
    }

    /// One who is looked at for the first time may still be kept in by a storm of long ago.
    pub fn forgotten(&mut self, e: &Entity) {
        if !self.home.contains_key(&e.id) && e.task().is_some_and(|t| is_ours(&t)) {
            let _ = e.end_task();
        }
    }

    pub fn gone(&mut self, id: i32) {
        self.home.remove(&id);
        self.left.remove(&id);
    }

    pub fn all_out(&mut self) {
        for (id, _) in self.home.drain() {
            let _ = server::set_task(id, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bed_is_read_from_what_they_remember() {
        let data = r#"{Brain:{memories:{"minecraft:job_site":{value:{dimension:"minecraft:overworld",pos:[I;1,2,3]}},"minecraft:home":{value:{dimension:"minecraft:overworld",pos:[I; -12, 64, 230]}}}},Health:20.0f}"#;
        assert_eq!(bed(data), Some([-12, 64, 230]));
        assert_eq!(bed("{Brain:{memories:{}}}"), None);
    }

    #[test]
    fn those_without_a_bed_spread_over_the_free_ones() {
        let bed = |x: i32| BlockPos::new(x, 64, 0);
        let go = |n: [u32; 3]| least_crowded([1, 2, 3].map(bed).into_iter().zip(n));
        assert_eq!(go([0, 0, 0]), Some(bed(1)));
        assert_eq!(go([1, 0, 0]), Some(bed(2)));
        assert_eq!(go([1, 1, 1]), Some(bed(1)));
        assert_eq!(least_crowded(std::iter::empty()), None);
    }

    #[test]
    fn they_go_in_before_a_red_night_and_stay_through_a_storms_end() {
        let mut s = Shelter::default();
        s.storms.hear(r#"[{"kind":"hail","dimension":"minecraft:overworld","x":0,"z":0,"radius":200,"edge":70,"strength":0.25},
            {"kind":"rain","dimension":"minecraft:overworld","x":900,"z":0,"radius":200,"edge":70,"strength":1}]"#, 0).unwrap();
        let at = |x: f64| Location::new(x, 64.0, 0.0);
        assert_eq!(s.fear(&at(0.0), 0, 6_000, false), None);
        assert_eq!(s.fear(&at(0.0), 0, 6_000, true), Some(Fear::Storm));
        assert_eq!(s.fear(&at(900.0), 0, 6_000, false), None);
        s.hear_night(r#"{"now":"plain","tonight":"red","day":16}"#);
        assert_eq!(s.fear(&at(900.0), 0, 6_000, false), None);
        assert_eq!(s.fear(&at(900.0), 0, 12_000, false), Some(Fear::Night));
        s.hear_night(r#"{"gone":true}"#);
        assert_eq!(s.fear(&at(900.0), 0, 12_000, true), None);
    }
}
