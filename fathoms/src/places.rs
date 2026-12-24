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

    /// What tells the grids of the sizes apart.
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
            Size::Small => vec![
                ("fathoms:large", 5),
                ("fathoms:krakens_maw", 5),
                ("fathoms:sea_market", 4),
                ("fathoms:drifters_raft", 2),
                ("fathoms:medium", 4),
                ("landmarks:large", 6),
                ("landmarks:ghost_galleon", 5),
                ("landmarks:colossal", 7),
                ("landmarks:medium", 4),
                ("landmarks:small", 2),
                ("landmarks:diving_bell", 2),
                ("minecraft:ocean_monuments", 3),
                ("townsfolk:afloat", 6),
            ],
            Size::Medium => vec![
                ("fathoms:large", 7),
                ("fathoms:krakens_maw", 7),
                ("fathoms:sea_market", 5),
                ("fathoms:drifters_raft", 3),
                ("landmarks:large", 7),
                ("landmarks:ghost_galleon", 6),
                ("landmarks:colossal", 8),
                ("landmarks:medium", 5),
                ("landmarks:small", 3),
                ("landmarks:diving_bell", 3),
                ("minecraft:ocean_monuments", 5),
                ("townsfolk:afloat", 8),
            ],
            Size::Large => vec![
                ("fathoms:krakens_maw", 9),
                ("landmarks:large", 8),
                ("landmarks:ghost_galleon", 7),
                ("landmarks:colossal", 9),
                ("landmarks:medium", 5),
                ("landmarks:small", 3),
                ("landmarks:diving_bell", 3),
                ("minecraft:ocean_monuments", 5),
                ("townsfolk:afloat", 9),
            ],
        }
    }
}

/// A place with a set of its own, on a wider grid than its size has.
///
/// Where a place does not fit, the server tries the others of the same set until one does. So one
/// that fits nearly anywhere, because it floats or does not mind a slope, gets every spot the
/// others are turned down at, however low its weight is: there was a Sea Market every 190 blocks.
struct Alone {
    id: &'static str,
    /// As `Size::grid`.
    grid: (f64, f64),
    salt: u32,
    /// What it keeps off of this plugin's; the sets of other plugins are those its size keeps off.
    away: &'static [(&'static str, u32)],
}

const ALONE: [Alone; 3] = [
    Alone { id: "krakens_maw", grid: (48.0, 36.0), salt: 418_260_551, away: &[] },
    Alone { id: "sea_market", grid: (72.0, 56.0), salt: 290_771_364, away: &[("fathoms:large", 7), ("fathoms:krakens_maw", 7)] },
    Alone { id: "drifters_raft", grid: (40.0, 28.0), salt: 731_045_918, away: &[("fathoms:large", 5), ("fathoms:krakens_maw", 5), ("fathoms:sea_market", 5)] },
];

impl Alone {
    fn of(id: &str) -> Option<&'static Alone> {
        ALONE.iter().find(|a| a.id == id)
    }

    fn away(&self, size: Size) -> Vec<(&'static str, u32)> {
        let others = size.away().into_iter().filter(|(set, _)| !set.starts_with("fathoms:"));
        self.away.iter().copied().chain(others).collect()
    }
}

/// Which sets of Landmarks there are to keep off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landmarks {
    Absent,
    /// Before 0.1.5: a set for each size.
    Sizes,
    /// Since then the ship and the bell at sea have sets of their own.
    Alone,
}

impl Landmarks {
    /// Of that version of the plugin, if it is there.
    pub fn of(version: Option<&str>) -> Landmarks {
        let Some(version) = version else { return Landmarks::Absent };
        let mut n = version.split(['.', '-', '+']).map(|n| n.parse::<u32>().unwrap_or(0));
        let mut next = || n.next().unwrap_or(0);
        if (next(), next(), next()) >= (0, 1, 5) { Landmarks::Alone } else { Landmarks::Sizes }
    }
}

/// The structure sets as world files: one for each size, and those of the places that are alone.
/// `landmarks`: what of that plugin is on the server, whose places ours keep off. (A set that is
/// named must be there, or the world does not open; Landmarks always has those it names here.)
/// `townsfolk`: whether that one is there, with its floating villages.
pub fn sets(w: &World, landmarks: Landmarks, townsfolk: bool) -> BTreeMap<String, String> {
    let made = |p: &&Place| !w.without.iter().any(|o| o == p.id);
    let of = |size: Size| PLACES.iter().filter(move |p| p.size == size && Alone::of(p.id).is_none()).filter(made);
    let there = |other: &str| match other.split_once(':') {
        Some(("landmarks", own)) => match landmarks {
            Landmarks::Absent => false,
            Landmarks::Sizes => !matches!(own, "ghost_galleon" | "diving_bell"),
            Landmarks::Alone => true,
        },
        Some(("townsfolk", _)) => townsfolk,
        Some(("fathoms", own)) => match SIZES.into_iter().find(|s| s.id() == own) {
            Some(size) => of(size).next().is_some(),
            None => PLACES.iter().filter(made).any(|p| p.id == own),
        },
        _ => true,
    };
    let mut out = BTreeMap::new();
    if w.places < 0.01 {
        return out;
    }
    // Twice as many need a grid finer by the root of two.
    let finer = w.places.sqrt();
    let mut add = |id: &str, list: &[&Place], (spacing, separation): (f64, f64), salt: u32, away: Vec<(&str, u32)>| {
        if list.is_empty() {
            return;
        }
        let list: Vec<String> = list.iter().map(|p| format!("{{\"structure\":\"fathoms:{}\",\"weight\":{}}}", p.id, p.weight)).collect();
        let spacing = (spacing / finer).round().clamp(3.0, 1500.0);
        let separation = (separation / finer).round().clamp(1.0, spacing - 1.0);
        let zone = |(other, chunks): &(&str, u32)| format!("{{\"other_set\":\"{other}\",\"chunk_count\":{chunks}}}");
        let zones: Vec<String> = away.iter().filter(|(other, _)| there(other)).map(zone).collect();
        // The game itself reads one; Flint reads them all.
        let first = zones.first().map_or(String::new(), |z| format!(",\"exclusion_zone\":{z}"));
        out.insert(
            format!("fathoms/worldgen/structure_set/{id}.json"),
            format!(
                "{{\"structures\":[{}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":{salt}{first},\"flint:exclusion_zones\":[{}]}}}}",
                list.join(","),
                zones[1.min(zones.len())..].join(",")
            ),
        );
    };
    for size in SIZES {
        add(size.id(), &of(size).collect::<Vec<_>>(), size.grid(), size.salt(), size.away());
    }
    for p in PLACES.iter().filter(made) {
        if let Some(a) = Alone::of(p.id) {
            add(a.id, &[p], a.grid, a.salt, a.away(p.size));
        }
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

    fn file(all: &BTreeMap<String, String>, n: &str) -> String {
        all[&format!("fathoms/worldgen/structure_set/{n}.json")].clone()
    }

    fn zones(text: &str) -> Vec<String> {
        text.split("\"other_set\":\"").skip(1).map(|t| t.split('"').next().unwrap().to_string()).collect()
    }

    #[test]
    fn sets_follow_the_config() {
        let all = sets(&World::default(), Landmarks::Alone, true);
        assert_eq!(all.len(), 3 + ALONE.len());
        let none = sets(&World::default(), Landmarks::Absent, false);
        for text in all.values().chain(none.values()) {
            assert!(serde_json::from_str::<serde_json::Value>(text).is_ok(), "{text}");
        }
        assert!(file(&all, "small").contains("landmarks:medium"));
        assert!(!none.values().any(|s| s.contains("landmarks:")));
        assert!(sets(&World { places: 0.0, ..World::default() }, Landmarks::Alone, true).is_empty());
        let without = PLACES.iter().filter(|p| p.size == Size::Medium).map(|p| p.id.to_string()).collect();
        let some = sets(&World { without, ..World::default() }, Landmarks::Alone, true);
        assert_eq!(some.len(), 4);
        assert!(!some.values().any(|s| s.contains("fathoms:medium") || s.contains("fathoms:sea_market")));
        assert!(file(&sets(&World { places: 4.0, ..World::default() }, Landmarks::Alone, true), "small").contains("\"spacing\":4,\"separation\":3"));
    }

    /// A set that is named and not there keeps the world from opening.
    #[test]
    fn only_sets_that_are_there_are_named() {
        assert_eq!([None, Some("0.1.4"), Some("0.1.5"), Some("0.2.0"), Some("1.0")].map(Landmarks::of), [Landmarks::Absent, Landmarks::Sizes, Landmarks::Alone, Landmarks::Alone, Landmarks::Alone]);
        let older = sets(&World::default(), Landmarks::Sizes, true);
        assert!(!older.values().any(|s| s.contains("ghost_galleon") || s.contains("diving_bell")));
        assert!(file(&sets(&World::default(), Landmarks::Alone, true), "medium").contains("ghost_galleon"));
        let all = sets(&World::default(), Landmarks::Alone, true);
        for other in all.values().flat_map(|s| zones(s)).filter(|z| z.starts_with("fathoms:")) {
            assert!(all.contains_key(&format!("fathoms/worldgen/structure_set/{}.json", &other[8..])), "{other}");
        }
    }

    /// Each place is in one set, what fits anywhere is alone, and no set asks in a circle.
    #[test]
    fn nothing_fills_the_spots_of_others() {
        let all = sets(&World::default(), Landmarks::Alone, true);
        for p in PLACES {
            let of: Vec<_> = all.values().filter(|s| s.contains(&format!("{{\"structure\":\"fathoms:{}\"", p.id))).collect();
            assert_eq!(of.len(), 1, "{}", p.id);
            assert_eq!(of[0].matches("\"structure\":").count() == 1, Alone::of(p.id).is_some(), "{}", p.id);
        }
        for own in all.keys().map(|k| k.rsplit('/').next().unwrap().trim_end_matches(".json")) {
            let mut next = zones(&file(&all, own));
            for _ in 0..all.len() {
                assert!(!next.contains(&format!("fathoms:{own}")), "{own} asks in a circle");
                next = next.iter().filter_map(|n| n.strip_prefix("fathoms:")).flat_map(|n| zones(&file(&all, n))).collect();
                next.sort();
                next.dedup();
            }
        }
    }

    #[test]
    fn directions_have_names() {
        assert_eq!((bearing(0.0, -5.0), bearing(5.0, 0.0), bearing(-5.0, 5.0)), ("north", "east", "southwest"));
    }
}
