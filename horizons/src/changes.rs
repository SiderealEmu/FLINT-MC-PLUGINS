//! What changed since players got it. Flint tells which chunks had a block changed; when the building
//! at a place pauses, its section counts as changed from then on. The times are kept over restarts,
//! so who was away hears of it too.

use crate::wire::{BLOCKS, Section};
use std::collections::{HashMap, HashSet};

/// Which of vanilla's three dimensions: 0 the overworld, 1 the Nether, 2 the End.
pub type World = u8;

/// A changed section is told of after so long without a change, in milliseconds,
const QUIET: i64 = 8_000;
/// or after so long when there is no end to it,
const LONGEST: i64 = 60_000;
/// and not again before so long. Twice that, and twice again, where nothing one sees had changed
/// (leaves that decay, water that runs).
const PAUSE: i64 = 30_000;
const CALM: u8 = 3;

/// Sections along a side of what is saved together.
const REGION: i32 = 32;

#[derive(Default)]
struct Waiting {
    first: i64,
    last: i64,
}

/// A section of single blocks: its world, x and z.
type Place = (World, i32, i32);

#[derive(Default)]
pub struct Changes {
    waiting: HashMap<Place, Waiting>,
    /// When a section was last told of, and how often in a row for nothing.
    told: HashMap<Place, (i64, u8)>,
    /// When each section changed, by region.
    times: HashMap<Place, HashMap<(i32, i32), i64>>,
    unsaved: HashSet<Place>,
}

fn region((world, x, z): Place) -> Place {
    (world, x.div_euclid(REGION), z.div_euclid(REGION))
}

fn section(x: i32, z: i32) -> Section {
    Section { level: BLOCKS, x, z }
}

impl Changes {
    /// A block changed in the chunk.
    pub fn saw(&mut self, world: World, chunk: (i32, i32), now: i64) {
        let w = self.waiting.entry((world, chunk.0.div_euclid(4), chunk.1.div_euclid(4))).or_insert(Waiting { first: now, last: now });
        w.last = now;
    }

    /// The sections that are to be told of now. `all`: every one that waits, as the server stops.
    pub fn settle(&mut self, now: i64, all: bool) -> Vec<(World, Section)> {
        let told = &self.told;
        let done: Vec<Place> = (self.waiting.iter())
            .filter(|(p, w)| {
                let (before, calm) = told.get(p).copied().unwrap_or((i64::MIN / 2, 0));
                all || (now - w.last >= QUIET || now - w.first >= LONGEST) && now - before >= PAUSE << calm
            })
            .map(|(p, _)| *p)
            .collect();
        for &p in &done {
            self.waiting.remove(&p);
            self.told.entry(p).or_insert((now, 0)).0 = now;
            self.times.entry(region(p)).or_default().insert((p.1, p.2), now);
            self.unsaved.insert(region(p));
        }
        done.into_iter().map(|(world, x, z)| (world, section(x, z))).collect()
    }

    /// Whether what one sees of the section was another than before, once somebody looked.
    pub fn looked(&mut self, world: World, s: Section, other: bool) {
        if let Some((_, calm)) = self.told.get_mut(&(world, s.x, s.z)) {
            *calm = if other { 0 } else { (*calm + 1).min(CALM) };
        }
    }

    /// What changed inside a section after `since`.
    pub fn within(&self, world: World, s: Section, since: i64) -> Vec<Section> {
        if s.level < BLOCKS || s.level > 30 {
            return Vec::new();
        }
        let wide = 1i64 << (s.level - BLOCKS);
        let (x, z) = (s.x as i64 * wide, s.z as i64 * wide);
        let inside = |at: i32, from: i64, wide: i64| (from..from + wide).contains(&(at as i64));
        // (There are far fewer regions with changes than a large section has places for.)
        let near = |at: i32, from: i64| (from.div_euclid(REGION as i64)..=(from + wide - 1).div_euclid(REGION as i64)).contains(&(at as i64));
        (self.times.iter())
            .filter(|((w, rx, rz), _)| *w == world && near(*rx, x) && near(*rz, z))
            .flat_map(|(_, times)| times)
            .filter(|((sx, sz), time)| **time > since && inside(*sx, x, wide) && inside(*sz, z, wide))
            .map(|((sx, sz), _)| section(*sx, *sz))
            .collect()
    }

    /// What has to be saved: a key and a text for each region that changed since the last time.
    pub fn to_save(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.unsaved)
            .into_iter()
            .map(|r| {
                let text: Vec<String> = self.times[&r].iter().map(|((x, z), time)| format!("{x} {z} {time}")).collect();
                (format!("changes/{} {} {}", r.0, r.1, r.2), text.join("\n"))
            })
            .collect()
    }

    /// One of the texts of `to_save`. What does not look like one is left out.
    pub fn load(&mut self, key: &str, text: &str) {
        let Some(world) = key.strip_prefix("changes/").and_then(|k| k.split(' ').next()).and_then(|w| w.parse().ok()) else { return };
        for line in text.lines() {
            let mut n = line.split(' ').map(str::parse::<i64>);
            if let (Some(Ok(x)), Some(Ok(z)), Some(Ok(time))) = (n.next(), n.next(), n.next()) {
                let (x, z) = (x as i32, z as i32);
                self.times.entry(region((world, x, z))).or_default().insert((x, z), time);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_is_told_of_when_the_building_pauses() {
        let mut c = Changes::default();
        c.saw(0, (-1, 5), 1_000);
        c.saw(0, (-4, 4), 5_000);
        assert!(c.settle(12_000, false).is_empty());
        assert_eq!(c.settle(13_000, false), [(0, section(-1, 1))]);
        assert!(c.settle(100_000, false).is_empty());
        // Not again at once, and rarer where nothing is to be seen of it.
        c.saw(0, (-1, 5), 14_000);
        assert!(c.settle(42_000, false).is_empty());
        assert_eq!(c.settle(43_000, false).len(), 1);
        c.looked(0, section(-1, 1), false);
        c.saw(0, (-1, 5), 44_000);
        assert!(c.settle(102_000, false).is_empty());
        assert_eq!(c.settle(103_000, false).len(), 1);
    }

    #[test]
    fn endless_changes_are_told_of_too() {
        let mut c = Changes::default();
        let told: usize = (0..200).map(|s| {
            c.saw(2, (0, 0), s * 1_000);
            c.settle(s * 1_000, false).len()
        }).sum();
        assert_eq!(told, 3);
        assert_eq!(c.settle(200_000, true).len(), 1, "and the last of them when the server stops");
    }

    #[test]
    fn changes_are_found_in_wider_sections_and_after_a_restart() {
        let mut c = Changes::default();
        c.saw(1, (-130, 9), 0);
        c.saw(1, (200, 9), 0);
        c.settle(10_000, false);
        let mut again = Changes::default();
        c.to_save().iter().for_each(|(k, t)| again.load(k, t));
        assert!(c.to_save().is_empty());
        for c in [c, again] {
            let wide = Section { level: 9, x: -5, z: 0 };
            assert_eq!(c.within(1, wide, 9_999), [section(-33, 2)]);
            assert!(c.within(1, wide, 10_000).is_empty(), "known already");
            assert!(c.within(0, wide, 0).is_empty(), "another world");
            assert_eq!(c.within(1, Section { level: 16, x: 0, z: 0 }, 0), [section(50, 2)]);
        }
    }
}
