//! What a place is, how often each kind is made, and words about directions.

use crate::config::World;
use crate::list::PLACES;
use std::collections::BTreeMap;

/// Where a place stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Wayside,
    Land,
    Sea,
    Sky,
    Under,
}

pub const GROUPS: [Group; 5] = [Group::Wayside, Group::Land, Group::Sea, Group::Sky, Group::Under];

/// How big it is, which says how far it is to the next of its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// How often it is picked among those of its group.
    pub weight: u32,
    pub boss: Option<&'static str>,
    /// The item that stands for it in a menu.
    pub icon: &'static str,
}

impl Group {
    pub fn id(self) -> &'static str {
        match self {
            Group::Wayside => "wayside",
            Group::Land => "land",
            Group::Sea => "sea",
            Group::Sky => "sky",
            Group::Under => "under",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Group::Wayside => "By the wayside",
            Group::Land => "On land",
            Group::Sea => "At sea",
            Group::Sky => "In the sky",
            Group::Under => "Below",
        }
    }

    /// The item that stands for it in a menu.
    pub fn icon(self) -> &'static str {
        match self {
            Group::Wayside => "minecraft:campfire",
            Group::Land => "minecraft:stone_bricks",
            Group::Sea => "minecraft:nautilus_shell",
            Group::Sky => "minecraft:feather",
            Group::Under => "minecraft:lantern",
        }
    }

    fn wanted(self, w: &World) -> f64 {
        match self {
            Group::Wayside => w.wayside,
            Group::Land => w.land,
            Group::Sea => w.sea,
            Group::Sky => w.sky,
            Group::Under => w.under,
        }
    }
}

pub const SIZES: [Size; 4] = [Size::Small, Size::Medium, Size::Large, Size::Colossal];

impl Size {
    pub fn id(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Medium => "medium",
            Size::Large => "large",
            Size::Colossal => "colossal",
        }
    }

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

    /// The grid of this size, in chunks: from one spot to the next on average, and the
    /// fewest between two. The bigger, the farther apart. Many spots stay empty, because the
    /// ground is too steep, so places are farther from each other than the first number says.
    fn grid(self) -> (f64, f64) {
        match self {
            Size::Small => (10.0, 6.0),
            Size::Medium => (22.0, 15.0),
            Size::Large => (36.0, 28.0),
            Size::Colossal => (63.0, 58.0),
        }
    }

    /// What keeps the grids apart from each other.
    fn salt(self) -> u32 {
        match self {
            Size::Small => 482_210_617,
            Size::Medium => 731_902_548,
            Size::Large => 120_665_934,
            Size::Colossal => 918_273_640,
        }
    }

    /// Other sets this one keeps away from, and by how many chunks. The game itself knows only
    /// the first; Flint looks at all of them.
    fn away(self, level: Level) -> &'static [(&'static str, u32)] {
        match (level, self) {
            (Level::Ground, Size::Small) => &[("landmarks:medium", 4), ("landmarks:large", 6), ("landmarks:colossal", 8)],
            (Level::Ground, Size::Medium) => &[("minecraft:villages", 6), ("landmarks:large", 8), ("landmarks:colossal", 11)],
            (Level::Ground, Size::Large) => &[("minecraft:villages", 7), ("landmarks:colossal", 11)],
            (Level::Ground, Size::Colossal) => &[("minecraft:villages", 7)],
            (Level::Sky, Size::Small) => &[("landmarks:small", 6)],
            (Level::Sky, Size::Medium) => &[("landmarks:medium", 13), ("landmarks:large", 10), ("landmarks:colossal", 13), ("landmarks:large_sky", 10)],
            (Level::Sky, Size::Large | Size::Colossal) => &[("landmarks:large", 16), ("landmarks:colossal", 16)],
            (Level::Below, _) => &[],
        }
    }
}

/// Places of one size are in one set, whatever land they like: only that keeps every two of
/// them apart. But what hangs in the sky or lies in caves fits nearly everywhere, and would
/// take every spot the ground is too steep for, so those have sets of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Ground,
    Sky,
    Below,
}

impl Level {
    const ALL: [Level; 3] = [Level::Ground, Level::Sky, Level::Below];

    fn of(group: Group) -> Level {
        match group {
            Group::Wayside | Group::Land | Group::Sea => Level::Ground,
            Group::Sky => Level::Sky,
            Group::Under => Level::Below,
        }
    }

    fn ending(self) -> &'static str {
        match self {
            Level::Ground => "",
            Level::Sky => "_sky",
            Level::Below => "_below",
        }
    }
}

/// The set of all places of a size on one level: how far apart, and the list of them. None when
/// nothing is left in it.
fn set(w: &World, size: Size, level: Level) -> Option<(f64, f64, String)> {
    let of: Vec<(&Place, f64)> = PLACES
        .iter()
        .filter(|p| p.size == size && Level::of(p.group) == level && !w.without.iter().any(|o| o == p.id))
        .map(|p| (p, p.weight as f64 * p.group.wanted(w)))
        .filter(|(_, much)| *much > 0.0)
        .collect();
    // Twice as many of one kind are also more places all together.
    let usual: u32 = of.iter().map(|(p, _)| p.weight).sum();
    let many = size.wanted(w) * of.iter().map(|(_, much)| much).sum::<f64>() / usual.max(1) as f64;
    if many < 0.01 {
        return None;
    }
    // Few things hang in the sky: nothing there is ever turned down for the ground.
    let many = if level == Level::Sky { many * 0.35 } else { many };
    let list = of.iter().map(|(p, much)| format!("{{\"structure\":\"landmarks:{}\",\"weight\":{}}}", p.id, (much * 10.0).round().max(1.0))).collect::<Vec<_>>();
    let (spacing, separation) = size.grid();
    // Twice as many need a grid finer by the root of two.
    let spacing = (spacing / many.sqrt()).round().clamp(3.0, 1500.0);
    Some((spacing, (separation / many.sqrt()).round().clamp(1.0, spacing - 1.0), list.join(",")))
}

/// The structure sets as world files.
pub fn sets(w: &World) -> BTreeMap<String, String> {
    let mut found = Vec::new();
    for size in SIZES {
        for (i, level) in Level::ALL.into_iter().enumerate() {
            if let Some(set) = set(w, size, level) {
                found.push((format!("landmarks:{}{}", size.id(), level.ending()), size.salt() + 77 * i as u32, size.away(level), set));
            }
        }
    }
    let there = |other: &str| !other.starts_with("landmarks:") || found.iter().any(|(id, ..)| id == other);
    let zone = |(other, chunks): &(&str, u32)| format!("{{\"other_set\":\"{other}\",\"chunk_count\":{chunks}}}");
    let file = |(id, salt, away, (spacing, separation, list)): &(String, u32, &[(&str, u32)], (f64, f64, String))| {
        let away: Vec<String> = away.iter().filter(|(other, _)| there(other)).map(zone).collect();
        let away = match away.as_slice() {
            [] => String::new(),
            [one] => format!(",\"exclusion_zone\":{one}"),
            [one, more @ ..] => format!(",\"exclusion_zone\":{one},\"flint:exclusion_zones\":[{}]", more.join(",")),
        };
        (
            format!("landmarks/worldgen/structure_set/{}.json", id.trim_start_matches("landmarks:")),
            format!("{{\"structures\":[{list}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":{salt}{away}}}}}"),
        )
    };
    found.iter().map(file).collect()
}

pub fn named(id: &str) -> Option<usize> {
    PLACES.iter().position(|p| p.id == id)
}

/// The place in an answer of `/locate structure`: `... is at [120, ~, -40] (55 blocks away)`.
pub fn located(answer: &str) -> Option<(f64, f64)> {
    let inside = answer.split('[').nth(1)?.split(']').next()?;
    let mut n = inside.split(',').map(|p| p.trim().parse::<f64>());
    let x = n.next()?.ok()?;
    let z = n.last()?.ok()?;
    Some((x, z))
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
    fn every_place_has_its_files() {
        for p in PLACES {
            for f in ["worldgen/structure", "tags/worldgen/biome/has_structure", "advancement/found"] {
                assert!(FILES.iter().any(|(n, _)| *n == format!("landmarks/{f}/{}.json", p.id)), "{f}/{}", p.id);
            }
        }
        let mut ids: Vec<_> = PLACES.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PLACES.len());
    }

    #[test]
    fn sets_follow_the_config() {
        let file = |all: &BTreeMap<String, String>, n: &str| all[&format!("landmarks/worldgen/structure_set/{n}.json")].clone();
        let all = sets(&World::default());
        assert_eq!(all.len(), 8);
        for p in PLACES {
            assert_eq!(all.values().filter(|s| s.contains(&format!("\"landmarks:{}\"", p.id))).count(), 1, "{}", p.id);
        }
        assert!(file(&all, "small").contains("landmarks:medium") && file(&all, "large").contains("minecraft:villages"));
        assert!(!file(&all, "medium_below").contains("exclusion"));
        let some = sets(&World { medium: 0.0, sea: 0.0, without: vec!["old_well".into()], ..World::default() });
        assert_eq!(some.len(), 5);
        let small = file(&some, "small");
        assert!(!small.contains("old_well") && !small.contains("diving_bell") && !small.contains("landmarks:medium"));
        assert!(file(&sets(&World { density: 4.0, ..World::default() }), "small").contains("\"spacing\":5,\"separation\":3"));
        // More at sea makes more places, and more of them sea places.
        let sea = file(&sets(&World { sea: 4.0, ..World::default() }), "medium");
        assert!(sea.contains("\"landmarks:coral_court\",\"weight\":400") && sea.contains("\"landmarks:windmill\",\"weight\":100") && !sea.contains("\"spacing\":22"));
    }

    #[test]
    fn the_bigger_the_farther_apart() {
        for two in SIZES.windows(2) {
            let ((a, b), (c, d)) = (two[0].grid(), two[1].grid());
            assert!(c >= a * 1.6 && d >= b * 1.8, "{two:?}");
        }
    }

    #[test]
    fn answers_of_locate_are_read() {
        assert_eq!(located("The nearest landmarks:windmill is at [120, ~, -40] (55 blocks away)"), Some((120.0, -40.0)));
        assert_eq!(located("Could not find that"), None);
        assert_eq!((bearing(0.0, -5.0), bearing(5.0, 0.0), bearing(-5.0, 5.0)), ("north", "east", "southwest"));
    }
}
