//! What fighting earns on the advancements screen.

use crate::arms::{self, BOWS, FAMOUS, KINDS};
use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("armsmaster:diamond_claymore", "Armsmaster", "Master weapons, combos, and special attacks"),
        Feat::new("armed", "root", "armsmaster:iron_dagger", "Pointy End First", "Equip an Armsmaster weapon"),
        Feat::new("kinds", "armed", "armsmaster:diamond_halberd", "The Whole Rack", "Wield every weapon type").goal().steps(KINDS.iter().map(|k| k.name).chain(BOWS.iter().map(|b| b.name))),
        Feat::new("combo", "armed", "armsmaster:iron_katana", "One, Two, Three", "Land the third hit of a combo"),
        Feat::new("crowd", "combo", "armsmaster:iron_scythe", "Room, Please", "Hit five enemies with a single swing").goal(),
        Feat::new("special", "armed", "armsmaster:iron_glaive", "Showing Off", "Use a weapon's special attack"),
        Feat::new("specials", "special", "armsmaster:diamond_scythe", "The Full Repertoire", "Use every melee weapon's special attack").goal().steps(KINDS.iter().map(|k| k.name)),
        Feat::new("roll", "root", "minecraft:rabbit_foot", "Do a Barrel Roll", "Double-tap sneak while moving to dodge-roll"),
        Feat::new("dodge", "roll", "minecraft:feather", "Missed Me", "Dodge an incoming attack with a roll or dash"),
        Feat::new("famous", "armed", "minecraft:gold_ingot", "It Has a Name", "Find a legendary weapon"),
        Feat::new("famous_10", "famous", "minecraft:gold_block", "Private Collection", "Find ten legendary weapons").goal(),
        Feat::new("famous_all", "famous_10", "minecraft:nether_star", "Curator of the Armory", "Find all 36 legendary weapons").challenge().steps(FAMOUS.iter().map(|f| f.name)),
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
