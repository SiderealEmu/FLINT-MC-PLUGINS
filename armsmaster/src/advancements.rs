//! What fighting earns on the advancements screen.

use crate::arms::{self, BOWS, FAMOUS, KINDS};
use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("armsmaster:diamond_claymore", "Armsmaster", "There is more to fighting than swinging a sword"),
        Feat::new("armed", "root", "armsmaster:iron_dagger", "Pointy End First", "Hold one of the new weapons"),
        Feat::new("kinds", "armed", "armsmaster:diamond_halberd", "The Whole Rack", "Have held every kind of weapon").goal().steps(KINDS.iter().map(|k| k.name).chain(BOWS.iter().map(|b| b.name))),
        Feat::new("combo", "armed", "armsmaster:iron_katana", "One, Two, Three", "Land the third blow of a combo"),
        Feat::new("crowd", "combo", "armsmaster:iron_scythe", "Room, Please", "Hit five monsters with one blow").goal(),
        Feat::new("special", "armed", "armsmaster:iron_glaive", "Showing Off", "Use a weapon's special move"),
        Feat::new("specials", "special", "armsmaster:diamond_scythe", "The Full Repertoire", "Use the special move of every blade").goal().steps(KINDS.iter().map(|k| k.name)),
        Feat::new("roll", "root", "minecraft:rabbit_foot", "Do a Barrel Roll", "Roll: hold a direction and sneak twice quickly"),
        Feat::new("dodge", "roll", "minecraft:feather", "Missed Me", "Roll or dash out of the way of a blow"),
        Feat::new("famous", "armed", "minecraft:gold_ingot", "It Has a Name", "Find one of the famous weapons"),
        Feat::new("famous_10", "famous", "minecraft:gold_block", "Private Collection", "Find ten of the famous weapons").goal(),
        Feat::new("famous_all", "famous_10", "minecraft:nether_star", "Curator of the Armoury", "Find all thirty-six famous weapons").challenge().steps(FAMOUS.iter().map(|f| f.name)),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("armsmaster:{id}"));
}

/// A player has this item of ours on them.
pub fn holds(p: &Player, id: &str) {
    let (kind, famous) = match (arms::arm(id), arms::bow(id)) {
        (Some(a), _) => (a.kind.name, a.famous),
        (_, Some(b)) => (b.kind.name, b.famous),
        _ => return,
    };
    give(p, "armed");
    feats::step(p, "armsmaster:kinds", kind);
    if let Some(f) = famous {
        give(p, "famous");
        feats::step(p, "armsmaster:famous_all", f.name);
        if feats::count(p, "armsmaster:famous_all") >= 10 {
            give(p, "famous_10");
        }
    }
}

pub fn special(p: &Player, kind: &str) {
    give(p, "special");
    feats::step(p, "armsmaster:specials", kind);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        let all = super::all();
        assert_eq!(feats::problems(&all), [""; 0]);
        let ours = crate::arms::names();
        for icon in all.iter().filter_map(|f| f.icon.strip_prefix("armsmaster:")) {
            assert!(ours.iter().any(|n| n == icon), "{icon}");
        }
        assert_eq!(super::FAMOUS.len(), 36);
    }
}
