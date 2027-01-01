//! Bait, lines, reels and hooks.

use crate::fight::Tackle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bait {
    Worm,
    Dough,
    Minnow,
    CutBait,
    Grub,
    Spinner,
}

pub const BAITS: [Bait; 6] = [Bait::Worm, Bait::Dough, Bait::Minnow, Bait::CutBait, Bait::Grub, Bait::Spinner];

impl Bait {
    pub fn id(self) -> &'static str {
        ["worm", "dough", "tin_minnow", "cut_bait", "glow_grub", "golden_spinner"][self as usize]
    }
    pub fn name(self) -> &'static str {
        ["Worm", "Dough Ball", "Tin Minnow", "Cut Bait", "Glow Grub", "Golden Spinner"][self as usize]
    }
    pub fn about(self) -> &'static str {
        match self {
            Bait::Worm => "Dig in dirt to find some",
            Bait::Dough => "For quiet fish like carp",
            Bait::Minnow => "For fish with good eyes",
            Bait::CutBait => "For fish with a good nose",
            Bait::Grub => "For fish of dark waters",
            Bait::Spinner => "For rare fish and trophies",
        }
    }
    pub fn of(item: &str) -> Option<Bait> {
        let id = item.strip_prefix("creel:")?;
        BAITS.into_iter().find(|b| b.id() == id)
    }
}

/// The three places of a tackle box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Line,
    Reel,
    Hook,
}

pub const PLACES: [Place; 3] = [Place::Line, Place::Reel, Place::Hook];

impl Place {
    pub fn name(self) -> &'static str {
        ["Line", "Reel", "Hook"][self as usize]
    }
}

pub struct Part {
    pub id: &'static str,
    pub name: &'static str,
    pub place: Place,
    /// How much better than without.
    pub gives: f64,
    pub about: &'static str,
}

pub const PARTS: [Part; 6] = [
    Part { id: "silk_line", name: "Silk Line", place: Place::Line, gives: 1.2, about: "Holds a fifth more than string" },
    Part { id: "steel_line", name: "Steel Line", place: Place::Line, gives: 1.45, about: "Holds almost half more than string" },
    Part { id: "iron_reel", name: "Iron Reel", place: Place::Reel, gives: 1.25, about: "Reels in a quarter faster" },
    Part { id: "diamond_reel", name: "Diamond Reel", place: Place::Reel, gives: 1.5, about: "Reels in half again as fast" },
    Part { id: "barbed_hook", name: "Barbed Hook", place: Place::Hook, gives: 1.8, about: "Holds longer when the line is slack" },
    Part { id: "golden_hook", name: "Golden Hook", place: Place::Hook, gives: 1.4, about: "Brings luck: larger and rarer fish" },
];

pub fn part(id: &str) -> Option<usize> {
    PARTS.iter().position(|p| p.id == id)
}
pub fn part_of(item: &str) -> Option<usize> {
    part(item.strip_prefix("creel:")?)
}

/// What is in an angler's tackle box, by place.
pub type Fitted = [Option<usize>; 3];

pub fn tackle(f: &Fitted) -> Tackle {
    let gives = |p: Place| f[p as usize].map_or(1.0, |i| PARTS[i].gives);
    Tackle { line: gives(Place::Line), reel: gives(Place::Reel), hook: gives(Place::Hook) }
}

pub fn is_lucky(f: &Fitted) -> bool {
    f[Place::Hook as usize].is_some_and(|i| PARTS[i].id == "golden_hook")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_found_by_its_item() {
        for b in BAITS {
            assert_eq!(Bait::of(&format!("creel:{}", b.id())), Some(b));
        }
        for (i, p) in PARTS.iter().enumerate() {
            assert_eq!(part_of(&format!("creel:{}", p.id)), Some(i));
        }
        assert_eq!(Bait::of("minecraft:dough"), None);
        assert_eq!(tackle(&[None; 3]), Tackle::default());
        let t = tackle(&[part("steel_line"), None, part("golden_hook")]);
        assert_eq!((t.line, t.reel, t.hook), (1.45, 1.0, 1.4));
        assert!(is_lucky(&[None, None, part("golden_hook")]) && !is_lucky(&[None; 3]));
    }
}
