//! What a place is, how often each kind is made, and words about directions.

use crate::config::World;
use crate::list::PLACES;
use std::collections::BTreeMap;

/// Where a place stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Wayside,
    Land,
    /// On the isles high above.
    Sky,
    /// In the halls inside the islands.
    Under,
}

/// How big it is, which says how far it is to the next of its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Small,
    Medium,
    Large,
    Colossal,
}

pub struct Place {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub group: Group,
    pub size: Size,
    /// How often it is picked among those of its set.
    pub weight: u32,
    pub boss: Option<&'static str>,
    /// The item that stands for it in a menu.
    pub icon: &'static str,
}

impl Size {
    pub fn title(self) -> &'static str {
        match self {
            Size::Small => "Small",
            Size::Medium => "Medium",
            Size::Large => "Large",
            Size::Colossal => "Colossal",
        }
    }

    fn wanted(self, w: &World) -> f64 {
        w.density
            * match self {
                Size::Small => w.small,
                Size::Medium => w.medium,
                Size::Large => w.large,
                Size::Colossal => w.colossal,
            }
    }
}

/// A structure set: places that share one grid, so that no two of them are close.
struct Set {
    id: &'static str,
    of: fn(&Place) -> bool,
    size: Size,
    /// In chunks: from one spot to the next on average, and the fewest between two. Half of the
    /// End is void and much of the rest is steep, so most spots stay empty.
    spacing: f64,
    separation: f64,
    salt: u32,
    /// Sets it keeps away from, and by how many chunks. None may keep off one that keeps off it.
    away: &'static [(&'static str, u32)],
}

const CITIES: (&str, u32) = ("minecraft:end_cities", 5);

static SETS: [Set; 6] = [
    Set { id: "small", of: |p| above(p) && p.size == Size::Small, size: Size::Small, spacing: 9.0, separation: 5.0, salt: 482_377_101, away: &[("lastlight:medium", 4), ("lastlight:large", 7), ("lastlight:colossal", 6), CITIES] },
    Set { id: "medium", of: |p| above(p) && p.size == Size::Medium, size: Size::Medium, spacing: 13.0, separation: 8.0, salt: 482_377_202, away: &[("lastlight:large", 7), ("lastlight:colossal", 7), CITIES] },
    Set { id: "large", of: |p| above(p) && p.size == Size::Large, size: Size::Large, spacing: 22.0, separation: 14.0, salt: 482_377_303, away: &[("lastlight:colossal", 9), CITIES] },
    Set { id: "colossal", of: |p| above(p) && p.size == Size::Colossal, size: Size::Colossal, spacing: 34.0, separation: 24.0, salt: 482_377_404, away: &[CITIES] },
    Set { id: "sky", of: |p| p.group == Group::Sky, size: Size::Medium, spacing: 16.0, separation: 9.0, salt: 482_377_505, away: &[] },
    Set { id: "under", of: |p| p.group == Group::Under, size: Size::Medium, spacing: 19.0, separation: 10.0, salt: 482_377_606, away: &[("lastlight:large", 5), ("lastlight:colossal", 5)] },
];

fn above(p: &Place) -> bool {
    matches!(p.group, Group::Wayside | Group::Land)
}

/// The structure sets as world files.
pub fn sets(w: &World) -> BTreeMap<String, String> {
    let made = |s: &Set| s.size.wanted(w) >= 0.01 && PLACES.iter().any(|p| (s.of)(p) && !w.without.iter().any(|o| o == p.id));
    let there = |other: &str| other.strip_prefix("lastlight:").is_none_or(|o| SETS.iter().any(|s| s.id == o && made(s)));
    SETS.iter()
        .filter(|s| made(s))
        .map(|s| {
            let list: Vec<String> = PLACES
                .iter()
                .filter(|p| (s.of)(p) && !w.without.iter().any(|o| o == p.id))
                .map(|p| format!("{{\"structure\":\"lastlight:{}\",\"weight\":{}}}", p.id, p.weight))
                .collect();
            // Twice as many need a grid finer by the root of two.
            let finer = s.size.wanted(w).sqrt();
            let spacing = (s.spacing / finer).round().clamp(3.0, 1500.0);
            let separation = (s.separation / finer).round().clamp(1.0, spacing - 1.0);
            let zones: Vec<String> = s.away.iter().filter(|z| there(z.0)).map(|(other, chunks)| format!("{{\"other_set\":\"{other}\",\"chunk_count\":{chunks}}}")).collect();
            // The game knows one zone only; Flint reads the list.
            let zones = match zones.last() {
                Some(last) => format!(",\"exclusion_zone\":{last},\"flint:exclusion_zones\":[{}]", zones.join(",")),
                None => String::new(),
            };
            (
                format!("lastlight/worldgen/structure_set/{}.json", s.id),
                format!("{{\"structures\":[{}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":{}{zones}}}}}", list.join(","), s.salt),
            )
        })
        .collect()
}

pub fn named(id: &str) -> Option<usize> {
    PLACES.iter().position(|p| p.id == id)
}

pub fn bearing(dx: f64, dz: f64) -> &'static str {
    let turn = (dx.atan2(-dz).to_degrees() + 360.0 + 22.5) % 360.0;
    ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"][(turn / 45.0) as usize % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn every_place_has_its_files_and_one_set() {
        for p in PLACES {
            for f in ["worldgen/structure", "tags/worldgen/biome/has_structure", "advancement/found"] {
                assert!(FILES.iter().any(|(n, _)| *n == format!("lastlight/{f}/{}.json", p.id)), "{f}/{}", p.id);
            }
            assert_eq!(SETS.iter().filter(|s| (s.of)(p)).count(), 1, "{}", p.id);
        }
    }

    #[test]
    fn sets_follow_the_config() {
        let all = sets(&World::default());
        assert_eq!(all.len(), 6);
        let file = |all: &BTreeMap<String, String>, n: &str| all[&format!("lastlight/worldgen/structure_set/{n}.json")].clone();
        assert!(file(&all, "large").contains("lastlight:unwritten_archive") && file(&all, "large").contains("minecraft:end_cities"));
        let some = sets(&World { large: 0.0, without: vec!["starfall_crown".into(), "star_shrine".into()], ..World::default() });
        assert_eq!(some.len(), 4);
        assert!(!file(&some, "small").contains("lastlight:large") && !file(&some, "small").contains("star_shrine") && !file(&some, "medium").contains("colossal"));
        assert!(file(&sets(&World { density: 4.0, ..World::default() }), "medium").contains("\"spacing\":7,\"separation\":4"));
        assert!(sets(&World { density: 0.0, ..World::default() }).is_empty());
    }

    /// The server would never find an answer if sets asked in a circle.
    #[test]
    fn no_set_keeps_off_itself() {
        fn reach(id: &str, depth: u8) -> bool {
            depth > 8 || SETS.iter().find(|s| format!("lastlight:{}", s.id) == id).is_some_and(|s| s.away.iter().any(|z| reach(z.0, depth + 1)))
        }
        assert!(SETS.iter().all(|s| !reach(&format!("lastlight:{}", s.id), 0)));
    }

    #[test]
    fn ways_have_names() {
        assert_eq!((bearing(0.0, -5.0), bearing(5.0, 0.0), bearing(-5.0, 5.0)), ("north", "east", "southwest"));
    }
}
