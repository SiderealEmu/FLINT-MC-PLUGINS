//! What flying earns on the advancements screen.

use crate::blocks;
use feats::Feat;
use flint_plugin::prelude::*;

/// Blocks flown.
pub const FLOWN: [(u32, &str); 2] = [(1000, "skywright:flown_1000"), (10_000, "skywright:flown_10000")];
/// Above the clouds, and near the top of the world.
const HEIGHTS: [(f64, &str); 2] = [(200.0, "clouds"), (300.0, "ceiling")];

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab(blocks::HELM, "Skywright", "Why walk when your house can fly?"),
        Feat::new("launched", "root", blocks::HELM, "Cast Off", "Launch a custom-built airship"),
        Feat::new("flying", "launched", blocks::SAILCLOTH, "She Flies!", "Lift an airship off the ground"),
        Feat::new("flown_1000", "flying", "minecraft:compass", "Over the Hills", "Fly 1,000 blocks"),
        Feat::new("flown_10000", "flown_1000", "minecraft:elytra", "Far Away", "Fly 10,000 blocks").goal(),
        Feat::new("clouds", "flying", "minecraft:white_wool", "Head in the Clouds", "Fly an airship above Y=200"),
        Feat::new("ceiling", "clouds", blocks::WEATHERGLASS, "There Is a Ceiling", "Fly an airship above Y=300").goal(),
        Feat::new("docked", "launched", blocks::CHOCK, "Gently Does It", "Dock your airship"),
        Feat::new("bell", "docked", blocks::BELL, "Ring for Service", "Dock or launch an airship with a Harbour Bell"),
        Feat::new("crew", "flying", blocks::BENCH, "All Aboard", "Fly with another player aboard your airship"),
        Feat::new("autopilot", "flying", blocks::TELEGRAPH, "Look, No Hands", "Fly on an airship under autopilot with nobody at the helm").goal(),
        Feat::new("big", "launched", "minecraft:oak_planks", "They Said It Would Never Fly", "Launch an airship of 500 blocks or more").goal(),
        Feat::new("cart", "launched", blocks::WHEEL, "Sunday Drive", "Launch a wheeled vehicle"),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("skywright:{id}"));
}

/// Somebody is up in the air aboard a ship.
pub fn aloft(p: &Player, crew: usize, unmanned: bool) {
    give(p, "flying");
    for (_, id) in HEIGHTS.iter().filter(|(y, _)| p.location.y >= *y) {
        give(p, id);
    }
    if crew > 1 {
        give(p, "crew");
    }
    if unmanned {
        give(p, "autopilot");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        let all = super::all();
        assert_eq!(feats::problems(&all), [""; 0]);
        for (_, id) in super::FLOWN {
            assert!(all.iter().any(|f| id.ends_with(&format!(":{}", f.id))));
        }
    }
}
