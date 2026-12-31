//! What going to sea earns on the advancements screen.

use crate::blocks;
use crate::ship::Ship;
use feats::Feat;
use flint_plugin::prelude::*;

/// Blocks sailed.
pub const SAILED: [(u32, &str); 2] = [(1000, "tidewright:sailed_1000"), (10_000, "tidewright:sailed_10000")];
const DEPTHS: [(u32, &str); 3] = [(1, "dived"), (40, "dived_40"), (80, "dived_80")];

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab(blocks::HELM, "Tidewright", "Anything floats if you build it right"),
        Feat::new("cast_off", "root", blocks::HELM, "Ship Shape", "Launch a custom-built ship"),
        Feat::new("sailed_1000", "cast_off", "minecraft:compass", "Out of Sight of Land", "Sail 1,000 blocks at the helm"),
        Feat::new("sailed_10000", "sailed_1000", "minecraft:heart_of_the_sea", "Old Salt", "Sail 10,000 blocks at the helm").goal(),
        Feat::new("canvas", "cast_off", blocks::CANVAS, "Fair Wind", "Launch a ship with sails"),
        Feat::new("screw", "cast_off", blocks::SCREW, "Full Steam Ahead", "Launch a ship powered by Create-driven screws").goal(),
        Feat::new("big", "cast_off", "minecraft:iron_block", "Unsinkable, They Said", "Launch a ship of 500 blocks or more").goal(),
        Feat::new("docked", "cast_off", blocks::BOLLARD, "Safe Harbor", "Dock your ship"),
        Feat::new("dived", "cast_off", blocks::TANK, "On Purpose, This Time", "Submerge a submarine underwater"),
        Feat::new("dived_40", "dived", blocks::PLATING, "Silent Running", "Dive 40 blocks deep"),
        Feat::new("dived_80", "dived_40", blocks::LAMP, "Where No Light Goes", "Dive 80 blocks deep").challenge(),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("tidewright:{id}"));
}

pub fn cast_off(p: &Player, ship: &Ship) {
    give(p, "cast_off");
    if !ship.rig.canvas.is_empty() {
        give(p, "canvas");
    }
    if !ship.rig.screws.is_empty() && ship.power.turns() {
        give(p, "screw");
    }
    if ship.hull.blocks.len() >= 500 {
        give(p, "big");
    }
}

/// How deep a player took a ship, in whole blocks over her top.
pub fn dived(p: &Player, deep: u32) {
    for (_, id) in DEPTHS.iter().filter(|(d, _)| deep >= *d) {
        give(p, id);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        let all = super::all();
        assert_eq!(feats::problems(&all), [""; 0]);
        for (_, id) in super::SAILED {
            assert!(all.iter().any(|f| id.ends_with(&format!(":{}", f.id))));
        }
    }
}
