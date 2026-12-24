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
            Size::Medium => (18.0, 15.0),
            Size::Large => (31.0, 28.0),
            Size::Colossal => (60.0, 58.0),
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

    /// Other sets this one keeps away from, and by how many chunks from start to start: enough
    /// for the biggest of both. No set may keep off one that, by whatever way, keeps off it.
    fn away(self, level: Level) -> Vec<(&'static str, u32)> {
        let ours: &[(&str, u32)] = match (level, self) {
            (Level::Ground, Size::Small) => &[
                ("landmarks:medium", 6),
                ("landmarks:large", 8),
                ("landmarks:colossal", 8),
                ("landmarks:ghost_galleon", 7),
                ("landmarks:diving_bell", 3),
                ("landmarks:medium_below", 4),
                ("landmarks:large_below", 5),
                ("townsfolk:afloat", 7),
                ("townsfolk:below", 3),
            ],
            (Level::Ground, Size::Medium) => &[("landmarks:large", 9), ("landmarks:ghost_galleon", 9), ("landmarks:colossal", 11), ("townsfolk:afloat", 9)],
            (Level::Ground, Size::Large) => &[("landmarks:colossal", 11)],
            (Level::Ground, Size::Colossal) => &[],
            (Level::Sky, Size::Small) => &[("landmarks:small", 6)],
            (Level::Sky, Size::Medium) => &[("landmarks:medium", 13), ("landmarks:large", 10), ("landmarks:colossal", 13), ("landmarks:ghost_galleon", 10), ("landmarks:large_sky", 10)],
            (Level::Sky, Size::Large | Size::Colossal) => &[("landmarks:large", 16), ("landmarks:colossal", 16), ("landmarks:ghost_galleon", 12)],
            (Level::Below, Size::Small | Size::Medium) => &[("townsfolk:below", 9), ("landmarks:large_below", 7), ("landmarks:medium", 6), ("landmarks:large", 7), ("landmarks:colossal", 7)],
            (Level::Below, Size::Large | Size::Colossal) => &[("townsfolk:below", 10), ("landmarks:medium", 6), ("landmarks:large", 7), ("landmarks:colossal", 7)],
        };
        // The game's own, which reach that far themselves.
        let wide = if self == Size::Small { 1 } else { 3 };
        let game: &[(&str, u32)] = match level {
            Level::Ground => &GAME_ABOVE,
            Level::Sky => &[],
            Level::Below => &GAME_BELOW,
        };
        // The server counts every spot of a set, also where nothing is made: too long a list
        // leaves no room for the big ones.
        let game = game.iter().filter(|(_, reach)| *reach > 0 || self != Size::Colossal);
        ours.iter().copied().chain(game.map(|&(set, reach)| (set, reach + wide))).collect()
    }
}

/// A place with a set of its own, on a wider grid than its size has.
///
/// Where a place does not fit, the server tries the others of the same set until one does. The
/// ship and the bell are the only ones of their size at sea, so all the spots there were theirs:
/// a bell every 180 blocks. Like the four sizes above the ground, these sets are always there, if
/// need be with nothing in them, since Fathoms names them.
struct Alone {
    id: &'static str,
    /// As `Size::grid`.
    grid: (f64, f64),
    salt: u32,
    away: &'static [(&'static str, u32)],
}

const ALONE: [Alone; 2] = [
    Alone {
        id: "ghost_galleon",
        grid: (64.0, 50.0),
        salt: 264_907_113,
        away: &[("landmarks:large", 11), ("landmarks:colossal", 11), ("townsfolk:afloat", 10), ("minecraft:villages", 10), ("minecraft:ocean_monuments", 5)],
    },
    Alone {
        id: "diving_bell",
        grid: (40.0, 28.0),
        salt: 590_318_427,
        away: &[
            ("landmarks:large", 8),
            ("landmarks:colossal", 8),
            ("landmarks:ghost_galleon", 7),
            ("landmarks:medium", 6),
            ("landmarks:medium_below", 4),
            ("landmarks:large_below", 5),
            ("townsfolk:afloat", 7),
            ("townsfolk:below", 3),
            ("minecraft:ocean_monuments", 3),
            ("minecraft:shipwrecks", 1),
        ],
    },
];

fn alone(p: &Place) -> bool {
    ALONE.iter().any(|a| a.id == p.id)
}

/// The game's own structures at the surface, and how many chunks they reach from their start.
const GAME_ABOVE: [(&str, u32); 12] = [
    ("minecraft:villages", 7),
    ("minecraft:pillager_outposts", 2),
    ("minecraft:woodland_mansions", 4),
    ("minecraft:ocean_monuments", 2),
    ("minecraft:trail_ruins", 1),
    ("minecraft:abandoned_camp", 1),
    ("minecraft:ruined_portals", 0),
    ("minecraft:desert_pyramids", 0),
    ("minecraft:jungle_temples", 0),
    ("minecraft:igloos", 0),
    ("minecraft:swamp_huts", 0),
    ("minecraft:shipwrecks", 0),
];

/// And those below the ground.
const GAME_BELOW: [(&str, u32); 4] = [("minecraft:trial_chambers", 5), ("minecraft:ancient_cities", 6), ("minecraft:strongholds", 5), ("minecraft:ocean_monuments", 1)];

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

/// One set: how far apart its places are, in chunks, and the list of them.
struct Set {
    spacing: f64,
    separation: f64,
    list: String,
}

/// The set of the places `which` picks with how much of each, on this grid. None when nothing
/// is left in it.
fn set(w: &World, grid: (f64, f64), thin: f64, which: impl Fn(&Place) -> Option<f64>) -> Option<Set> {
    let all = || PLACES.iter().filter_map(|p| Some((p, which(p)?)));
    let of: Vec<(&Place, f64)> = all()
        .filter(|(p, _)| !w.without.iter().any(|o| o == p.id))
        .map(|(p, share)| (p, share * p.weight as f64 * p.size.wanted(w) * p.group.wanted(w)))
        .filter(|(_, much)| *much > 0.0)
        .collect();
    // Twice as many of one kind are also more places all together.
    let usual: f64 = of.iter().map(|(p, _)| which(p).unwrap_or(0.0) * p.weight as f64).sum();
    let many = of.iter().map(|(_, much)| much).sum::<f64>() / usual.max(f64::MIN_POSITIVE);
    if of.is_empty() || many < 0.01 {
        return None;
    }
    let many = many * thin;
    let list = of.iter().map(|(p, much)| format!("{{\"structure\":\"landmarks:{}\",\"weight\":{}}}", p.id, (much * 10.0).round().max(1.0))).collect::<Vec<_>>();
    let (spacing, separation) = grid;
    // Twice as many need a grid finer by the root of two.
    let spacing = (spacing / many.sqrt()).round().clamp(3.0, 1500.0);
    Some(Set { spacing, separation: (separation / many.sqrt()).round().clamp(1.0, spacing - 1.0), list: list.join(",") })
}

/// Few things hang in the sky: nothing there is ever turned down for the ground.
const SKY: f64 = 0.35;
/// And below it much is in the way: caves full of the game's own places, and cellars.
const BELOW: f64 = 2.0;

/// In every chunk; without a structure in it.
const EVERYWHERE: &str = "landmarks:everywhere";
/// In every chunk where the server looks only at the game's own `exclusion_zone`, else nowhere.
const ONE_ZONE: &str = "landmarks:one_zone";

/// The structure sets as world files.
///
/// There are two arrangements, and the server's own rules pick one. A set can keep off only one
/// other in the game (`exclusion_zone`), which is too few to have four sizes at distances of
/// their own: a castle and a fort would stand in one another. Flint also reads a longer list
/// (`flint:exclusion_zones`) since its PR 41. So:
/// - `landmarks:<size>` and so on, one for each size, keep off `ONE_ZONE`: a server that does not
///   know the longer list makes none of them.
/// - `landmarks:one_*` have everything of some size on one grid, so that one zone is enough. On
///   the longer list they keep off `EVERYWHERE`: a server that knows it makes none of these.
///
/// `townsfolk`: whether that plugin is there, whose villages afloat and below ours keep off.
/// (The game's own set of villages is always there.)
pub fn sets(w: &World, townsfolk: bool) -> BTreeMap<String, String> {
    let mut found: Vec<(String, u32, Vec<(&str, u32)>, Vec<(&str, u32)>, Set)> = Vec::new();
    for size in SIZES {
        for (i, level) in Level::ALL.into_iter().enumerate() {
            let thin = [1.0, SKY, BELOW][i];
            let made = set(w, size.grid(), thin, |p| (p.size == size && Level::of(p.group) == level && !alone(p)).then_some(1.0));
            // The four above the ground are always there, if need be with nothing in them: other
            // plugins (Fathoms) keep their places off them by name.
            let made = made.or_else(|| (level == Level::Ground).then(|| Set { spacing: 1500.0, separation: 1499.0, list: String::new() }));
            if let Some(set) = made {
                found.push((format!("landmarks:{}{}", size.id(), level.ending()), size.salt() + 77 * i as u32, vec![(ONE_ZONE, 1)], size.away(level), set));
            }
        }
    }
    for a in &ALONE {
        let made = set(w, a.grid, 1.0, |p| (p.id == a.id).then_some(1.0));
        let made = made.unwrap_or_else(|| Set { spacing: 1500.0, separation: 1499.0, list: String::new() });
        found.push((format!("landmarks:{}", a.id), a.salt, vec![(ONE_ZONE, 1)], a.away.to_vec(), made));
    }
    // On one grid the bigger ones are the rarer ones.
    let rare = |size: Size| match size {
        Size::Small => 1.0,
        Size::Medium => 0.66,
        Size::Large => 0.26,
        Size::Colossal => 0.08,
    };
    // How much of a size there is, evenly shared among the places that have it.
    let share = |p: &Place, level: Level| {
        let all: u32 = PLACES.iter().filter(|q| q.size == p.size && Level::of(q.group) == level).map(|q| q.weight).sum();
        100.0 * rare(p.size) / all.max(1) as f64
    };
    // The Diving Bell is small, but reaches down to where the places below are.
    let wide = |p: &Place| p.size != Size::Small || p.id == "diving_bell";
    let big = |p: &Place| (Level::of(p.group) == Level::Ground && wide(p)).then(|| share(p, Level::Ground));
    let small = |p: &Place| (Level::of(p.group) == Level::Ground && !wide(p)).then(|| share(p, Level::Ground));
    let below = |p: &Place| (Level::of(p.group) == Level::Below).then(|| share(p, Level::Below));
    let sky = |p: &Place| (Level::of(p.group) == Level::Sky).then(|| share(p, Level::Sky));
    for (id, salt, zone, set) in [
        ("landmarks:one_big", 340_118_207, ("minecraft:villages", 8), set(w, (33.0, 27.0), 1.0, big)),
        ("landmarks:one_small", 340_118_284, ("landmarks:one_big", 8), set(w, (10.0, 6.0), 1.0, small)),
        ("landmarks:one_below", 340_118_361, ("landmarks:one_big", 8), set(w, (20.0, 12.0), 1.0, below)),
        ("landmarks:one_sky", 340_118_438, ("landmarks:one_big", 11), set(w, (22.0, 15.0), SKY, sky)),
    ] {
        if let Some(set) = set {
            found.push((id.into(), salt, vec![zone], vec![(EVERYWHERE, 1)], set));
        }
    }
    let every = || Set { spacing: 1.0, separation: 0.0, list: String::new() };
    found.push((EVERYWHERE.into(), 1, vec![], vec![], every()));
    found.push((ONE_ZONE.into(), 2, vec![], vec![(EVERYWHERE, 1)], every()));

    let there = |other: &str| match other.split_once(':') {
        Some(("landmarks", _)) => found.iter().any(|(id, ..)| id == other),
        Some(("townsfolk", _)) => townsfolk,
        _ => true,
    };
    let zones = |of: &[(&str, u32)]| -> Vec<String> { of.iter().filter(|(other, _)| there(other)).map(|(other, chunks)| format!("{{\"other_set\":\"{other}\",\"chunk_count\":{chunks}}}")).collect() };
    found
        .iter()
        .map(|(id, salt, one, more, Set { spacing, separation, list })| {
            let one = zones(one).first().map_or(String::new(), |z| format!(",\"exclusion_zone\":{z}"));
            let more = zones(more);
            let more = if more.is_empty() { String::new() } else { format!(",\"flint:exclusion_zones\":[{}]", more.join(",")) };
            (
                format!("landmarks/worldgen/structure_set/{}.json", id.trim_start_matches("landmarks:")),
                format!("{{\"structures\":[{list}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":{salt}{one}{more}}}}}"),
            )
        })
        .collect()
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
        let all = sets(&World::default(), true);
        assert_eq!(all.len(), 16);
        // Once in each of the two arrangements.
        for p in PLACES {
            let (one, own): (Vec<_>, Vec<_>) = all.iter().filter(|(_, s)| s.contains(&format!("\"structure\":\"landmarks:{}\"", p.id))).partition(|(n, _)| n.contains("/one_"));
            assert_eq!((one.len(), own.len()), (1, 1), "{}", p.id);
        }
        assert!(file(&all, "small").contains("landmarks:medium") && file(&all, "large").contains("minecraft:villages"));
        let some = sets(&World { medium: 0.0, sea: 0.0, without: vec!["old_well".into()], ..World::default() }, true);
        assert_eq!(some.len(), 6 + 2 + 4 + 2);
        assert!(file(&some, "medium").contains("\"structures\":[]"));
        let small = file(&some, "small");
        assert!(!small.contains("old_well") && file(&some, "diving_bell").contains("\"structures\":[]") && !small.contains("landmarks:medium_below"));
        assert!(!file(&some, "one_big").contains("windmill"));
        assert!(file(&sets(&World { density: 4.0, ..World::default() }, true), "small").contains("\"spacing\":5,\"separation\":3"));
        // More at sea makes more places, and more of them sea places.
        let sea = file(&sets(&World { sea: 4.0, ..World::default() }, true), "medium");
        assert!(sea.contains("\"landmarks:coral_court\",\"weight\":400") && sea.contains("\"landmarks:windmill\",\"weight\":100") && !sea.contains("\"spacing\":18"));
    }

    /// Every two sizes above the ground keep off each other, in whichever arrangement the server
    /// makes, and no set asks in a circle (the server would never find an answer).
    #[test]
    fn nothing_stands_in_another() {
        let all = sets(&World::default(), true);
        let zones = |text: &str| -> Vec<String> { text.split("\"other_set\":\"").skip(1).map(|t| t.split('"').next().unwrap().to_string()).collect() };
        let of = |id: &str| zones(&all[&format!("landmarks/worldgen/structure_set/{}.json", id.trim_start_matches("landmarks:"))]);
        let sizes = ["small", "medium", "large", "colossal", "medium_below", "large_below"].map(|s| format!("landmarks:{s}"));
        for (i, a) in sizes.iter().enumerate() {
            for b in &sizes[i + 1..] {
                assert!(of(a).contains(b) || of(b).contains(a), "{a} and {b}");
            }
        }
        // And those with a set of their own.
        for (a, b) in [("ghost_galleon", &sizes[..4]), ("diving_bell", &sizes[..])] {
            let a = format!("landmarks:{a}");
            for b in b {
                assert!(of(&a).contains(b) || of(b).contains(&a), "{a} and {b}");
            }
        }
        for (path, text) in &all {
            let own = path.rsplit('/').next().unwrap().trim_end_matches(".json");
            let one = zones(text.split("flint:exclusion_zones").next().unwrap());
            match own {
                "everywhere" => assert!(zones(text).is_empty()),
                "one_zone" => assert_eq!((one.len(), zones(text)), (0, vec![EVERYWHERE.to_string()])),
                _ if own.starts_with("one_") => assert_eq!((one.len(), zones(text).last().unwrap().as_str()), (1, EVERYWHERE)),
                _ => assert_eq!(one, [ONE_ZONE]),
            }
            let mut next = zones(text);
            for _ in 0..all.len() {
                assert!(!next.contains(&format!("landmarks:{own}")), "{own} keeps off itself");
                next = next.iter().filter(|n| n.starts_with("landmarks:")).flat_map(|n| of(n)).collect();
                next.sort();
                next.dedup();
            }
            assert!(next.iter().all(|n| !n.starts_with("landmarks:")), "{own} asks in a circle");
        }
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
