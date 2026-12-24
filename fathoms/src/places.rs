//! What a place under the sea is, how often each kind is made, and words about directions.

use crate::config::World;
use crate::list::PLACES;
use flint_plugin::storage;
use std::collections::{BTreeMap, HashSet};

/// How big it is, which says how far it is to the next of its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

pub const SIZES: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

pub struct Place {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub size: Size,
    /// How often it is picked among those of its size.
    pub weight: u32,
    pub boss: Option<&'static str>,
    /// The item that stands for it in a menu.
    pub icon: &'static str,
}

impl Size {
    pub fn id(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Medium => "medium",
            Size::Large => "large",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Size::Small => "Small",
            Size::Medium => "Medium",
            Size::Large => "Large",
        }
    }

    /// From one spot to the next on average, and the fewest between two, in chunks. Many spots
    /// stay empty: they are on land, or something else is there.
    fn grid(self) -> (f64, f64) {
        match self {
            Size::Small => (8.0, 5.0),
            Size::Medium => (12.0, 9.0),
            Size::Large => (24.0, 17.0),
        }
    }

    fn salt(self) -> u32 {
        match self {
            Size::Small => 206_114_873,
            Size::Medium => 655_830_219,
            Size::Large => 873_402_956,
        }
    }

    /// Other sets this one keeps away from, and by how many chunks from start to start. No set
    /// may keep off one that, by whatever way, keeps off it. The server counts every spot of a set,
    /// also where nothing is made, so one chunk more than needed makes the great places vanish.
    fn away(self) -> Vec<(&'static str, u32)> {
        match self {
            Size::Small => vec![("fathoms:large", 5), ("fathoms:medium", 4), ("landmarks:large", 6), ("landmarks:colossal", 7), ("landmarks:medium", 4), ("landmarks:small", 2), ("minecraft:ocean_monuments", 3), ("townsfolk:afloat", 6)],
            Size::Medium => vec![("fathoms:large", 7), ("landmarks:large", 7), ("landmarks:colossal", 8), ("landmarks:medium", 5), ("landmarks:small", 3), ("minecraft:ocean_monuments", 5), ("townsfolk:afloat", 8)],
            Size::Large => vec![("landmarks:large", 8), ("landmarks:colossal", 9), ("landmarks:medium", 5), ("landmarks:small", 3), ("minecraft:ocean_monuments", 5), ("townsfolk:afloat", 9)],
        }
    }
}

/// The structure sets as world files, one for each size. `landmarks`: whether that plugin is on
/// the server, whose places ours keep off. (A set that is named must be there, or the world does
/// not open; Landmarks always has those four.) `townsfolk`: the same for its floating villages.
pub fn sets(w: &World, landmarks: bool, townsfolk: bool) -> BTreeMap<String, String> {
    let of = |size: Size| PLACES.iter().filter(move |p| p.size == size && !w.without.iter().any(|o| o == p.id));
    let there = |other: &str| match other.split_once(':') {
        Some(("landmarks", _)) => landmarks,
        Some(("townsfolk", _)) => townsfolk,
        Some(("fathoms", own)) => SIZES.iter().any(|s| s.id() == own && of(*s).next().is_some()),
        _ => true,
    };
    let mut out = BTreeMap::new();
    if w.places < 0.01 {
        return out;
    }
    for size in SIZES {
        let list: Vec<String> = of(size).map(|p| format!("{{\"structure\":\"fathoms:{}\",\"weight\":{}}}", p.id, p.weight)).collect();
        if list.is_empty() {
            continue;
        }
        // Twice as many need a grid finer by the root of two.
        let finer = w.places.sqrt();
        let (spacing, separation) = size.grid();
        let spacing = (spacing / finer).round().clamp(3.0, 1500.0);
        let separation = (separation / finer).round().clamp(1.0, spacing - 1.0);
        let zone = |(other, chunks): &(&str, u32)| format!("{{\"other_set\":\"{other}\",\"chunk_count\":{chunks}}}");
        let zones: Vec<String> = size.away().iter().filter(|(other, _)| there(other)).map(zone).collect();
        // The game itself reads one; Flint reads them all.
        let first = zones.first().map_or(String::new(), |z| format!(",\"exclusion_zone\":{z}"));
        out.insert(
            format!("fathoms/worldgen/structure_set/{}.json", size.id()),
            format!(
                "{{\"structures\":[{}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":{}{first},\"flint:exclusion_zones\":[{}]}}}}",
                list.join(","),
                size.salt(),
                zones[1.min(zones.len())..].join(",")
            ),
        );
    }
    out
}

pub fn named(id: &str) -> Option<usize> {
    PLACES.iter().position(|p| p.id == id)
}

/// Which places a player has found, by their UUID.
pub fn found_by(uuid: &str) -> HashSet<String> {
    storage::get(&format!("found/{uuid}")).unwrap_or_default().split(',').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

pub fn bearing(dx: f64, dz: f64) -> &'static str {
    let turn = (dx.atan2(-dz).to_degrees() + 360.0 + 22.5) % 360.0;
    ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"][(turn / 45.0) as usize % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;
    use crate::foes::FOES;

    #[test]
    fn every_place_has_its_files() {
        for p in PLACES {
            for f in ["worldgen/structure", "tags/worldgen/biome/has_structure", "advancement/found"] {
                assert!(FILES.iter().any(|(n, _)| *n == format!("fathoms/{f}/{}.json", p.id)), "{f}/{}", p.id);
            }
        }
        let mut ids: Vec<_> = PLACES.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PLACES.len());
        for f in FOES.iter().filter(|f| f.is_boss()) {
            assert_eq!(PLACES.iter().filter(|p| p.boss == Some(f.id)).count(), 1, "{}", f.id);
            assert!(FILES.iter().any(|(n, _)| *n == format!("fathoms/advancement/beaten/{}.json", f.id)), "{}", f.id);
        }
    }

    #[test]
    fn sets_follow_the_config() {
        let file = |all: &BTreeMap<String, String>, n: &str| all[&format!("fathoms/worldgen/structure_set/{n}.json")].clone();
        let all = sets(&World::default(), true, true);
        assert_eq!(all.len(), 3);
        for text in all.values().chain(sets(&World::default(), false, false).values()) {
            assert!(serde_json::from_str::<serde_json::Value>(text).is_ok(), "{text}");
        }
        assert!(file(&all, "small").contains("landmarks:medium"));
        assert!(!sets(&World::default(), false, false).values().any(|s| s.contains("landmarks:")));
        assert!(sets(&World { places: 0.0, ..World::default() }, true, true).is_empty());
        let without = PLACES.iter().filter(|p| p.size == Size::Medium).map(|p| p.id.to_string()).collect();
        let some = sets(&World { without, ..World::default() }, true, true);
        assert_eq!(some.len(), 2);
        assert!(!file(&some, "small").contains("fathoms:medium"));
        assert!(file(&sets(&World { places: 4.0, ..World::default() }, true, true), "small").contains("\"spacing\":4,\"separation\":3"));
    }

    #[test]
    fn directions_have_names() {
        assert_eq!((bearing(0.0, -5.0), bearing(5.0, 0.0), bearing(-5.0, 5.0)), ("north", "east", "southwest"));
    }
}
