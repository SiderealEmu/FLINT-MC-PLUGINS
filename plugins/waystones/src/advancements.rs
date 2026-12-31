//! What travelling earns on the advancements screen.

use crate::content::{MEMORIAL_CHARM, PORTAL_SCROLL, TETHER_FEATHER, WARP_PLATE, WARP_SCROLL};
use crate::travel::{Dest, Via};
use feats::Feat;
use flint_plugin::prelude::*;

const FOUND: [(usize, &str); 3] = [(1, "found"), (10, "found_10"), (25, "found_25")];

pub fn all() -> Vec<Feat> {
    let way = "waystones:waystone";
    vec![
        Feat::tab(way, "Waystones", "Fast travel across a vast world"),
        Feat::new("found", "root", way, "You Are Here", "Discover your first waystone"),
        Feat::new("found_10", "found", "minecraft:map", "Well Connected", "Discover 10 waystones"),
        Feat::new("found_25", "found_10", "minecraft:filled_map", "All Roads Lead There", "Discover 25 waystones").goal(),
        Feat::new("built", "found", "minecraft:obsidian", "Put It on the Map", "Place a waystone of your own"),
        Feat::new("travel", "found", "minecraft:ender_pearl", "In the Blink of an Eye", "Fast-travel using a waystone"),
        Feat::new("far", "travel", "minecraft:leather_boots", "Long Distance", "Travel 5,000 blocks in a single warp").goal(),
        Feat::new("dimension", "travel", "minecraft:crying_obsidian", "Who Needs a Portal?", "Travel across dimensions with a waystone").goal(),
        Feat::new("company", "travel", "minecraft:lead", "Leash Included", "Bring a leashed animal along when warping"),
        Feat::new("plate", "travel", WARP_PLATE, "Mind Your Step", "Teleport using a warp plate"),
        Feat::new("scroll", "travel", WARP_SCROLL, "Light Reading", "Teleport using a scroll"),
        Feat::new("portal", "scroll", PORTAL_SCROLL, "After You", "Open a portal using a Portal Scroll"),
        Feat::new("tether", "travel", TETHER_FEATHER, "Never Far Apart", "Teleport to a player using a Tether Feather"),
        Feat::new("memorial", "travel", MEMORIAL_CHARM, "Back for My Gear", "Return to your death location"),
    ]
}

/// How many waystones a player knows.
pub fn known(p: &Player, n: usize) {
    for (_, id) in FOUND.iter().filter(|(least, _)| n >= *least) {
        feats::give(p, &format!("waystones:{id}"));
    }
}

/// A trip is made.
pub fn travelled(p: &Player, from: &Location, to: &Location, dest: &Dest, via: &Via, friends: usize) {
    let give = |id: &str| feats::give(p, &format!("waystones:{id}"));
    give("travel");
    if from.dimension != to.dimension {
        give("dimension");
    } else if from.distance(to) >= 5000.0 {
        give("far");
    }
    if friends > 0 {
        give("company");
    }
    match via {
        Via::Plate(_) => give("plate"),
        Via::WarpScroll | Via::ReturnScroll | Via::Bound(_) => give("scroll"),
        Via::Tether(_) => give("tether"),
        _ => {}
    }
    if *dest == Dest::Memorial {
        give("memorial");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        assert_eq!(feats::problems(&super::all()), [""; 0]);
    }
}
