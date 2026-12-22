//! What a place is, how often each kind is made, and words about directions.

use crate::config::World;
use crate::list::PLACES;
use std::collections::BTreeMap;

/// Where a place stands. Each kind has a grid of its own, so they do not crowd out each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Wayside,
    Land,
    Sea,
    Sky,
    Under,
}

pub const GROUPS: [Group; 5] = [Group::Wayside, Group::Land, Group::Sea, Group::Sky, Group::Under];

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

    /// The grid: chunks from one to the next on average, the fewest between two, and a number
    /// that keeps it apart from other grids.
    fn grid(self) -> (f64, f64, u32) {
        match self {
            Group::Wayside => (9.0, 4.0, 482_210_617),
            Group::Land => (17.0, 9.0, 731_902_548),
            Group::Sea => (24.0, 9.0, 120_665_934),
            Group::Sky => (30.0, 12.0, 918_273_640),
            Group::Under => (13.0, 5.0, 365_024_771),
        }
    }

    fn wanted(self, w: &World) -> f64 {
        w.density
            * match self {
                Group::Wayside => w.wayside,
                Group::Land => w.land,
                Group::Sea => w.sea,
                Group::Sky => w.sky,
                Group::Under => w.under,
            }
    }

    /// The structure set of this group, or none when it is left out. `with_land`: there is a
    /// set for `land` that small things keep away from.
    pub fn set(self, w: &World, with_land: bool) -> Option<String> {
        let many = self.wanted(w);
        let of: Vec<String> = PLACES
            .iter()
            .filter(|p| p.group == self && !w.without.iter().any(|o| o == p.id))
            .map(|p| format!("{{\"structure\":\"landmarks:{}\",\"weight\":{}}}", p.id, p.weight))
            .collect();
        if many < 0.01 || of.is_empty() {
            return None;
        }
        let (spacing, separation, salt) = self.grid();
        // Twice as many need a grid finer by the root of two.
        let spacing = (spacing / many.sqrt()).round().clamp(3.0, 400.0);
        let separation = (separation / many.sqrt()).round().clamp(1.0, spacing - 1.0);
        let away = match self {
            // Villages first: nothing large is put into one.
            Group::Land => ",\"exclusion_zone\":{\"other_set\":\"minecraft:villages\",\"chunk_count\":8}",
            Group::Wayside if with_land => ",\"exclusion_zone\":{\"other_set\":\"landmarks:land\",\"chunk_count\":5}",
            _ => "",
        };
        Some(format!(
            "{{\"structures\":[{}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":{salt}{away}}}}}",
            of.join(",")
        ))
    }
}

/// The structure sets as world files.
pub fn sets(w: &World) -> BTreeMap<String, String> {
    let with_land = Group::Land.set(w, false).is_some();
    GROUPS.iter().filter_map(|g| Some((format!("landmarks/worldgen/structure_set/{}.json", g.id()), g.set(w, with_land)?))).collect()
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
        let all = sets(&World::default());
        assert_eq!(all.len(), 5);
        assert!(all["landmarks/worldgen/structure_set/wayside.json"].contains("landmarks:land"));
        let some = sets(&World { land: 0.0, without: vec!["old_well".into()], ..World::default() });
        assert_eq!(some.len(), 4);
        let wayside = &some["landmarks/worldgen/structure_set/wayside.json"];
        assert!(!wayside.contains("old_well") && !wayside.contains("landmarks:land"));
        let many = sets(&World { density: 4.0, ..World::default() });
        assert!(many["landmarks/worldgen/structure_set/wayside.json"].contains("\"spacing\":5,\"separation\":2"), "{many:?}");
    }

    #[test]
    fn answers_of_locate_are_read() {
        assert_eq!(located("The nearest landmarks:windmill is at [120, ~, -40] (55 blocks away)"), Some((120.0, -40.0)));
        assert_eq!(located("Could not find that"), None);
        assert_eq!((bearing(0.0, -5.0), bearing(5.0, 0.0), bearing(-5.0, 5.0)), ("north", "east", "southwest"));
    }
}
