//! What beating mini-bosses earns on the advancements screen.

use crate::bosses::{KINDS, Kind};
use feats::Feat;
use flint_plugin::prelude::*;

/// The least of all mini-bosses beaten.
const HUNTS: [(u32, &str); 2] = [(10, "ten"), (50, "fifty")];

fn icon(k: &Kind) -> String {
    match k.id {
        "broodmother" => "minecraft:spider_eye".into(),
        "dreadweaver" => "minecraft:cobweb".into(),
        "walking_bomb" => "minecraft:tnt".into(),
        _ => k.weapon.as_ref().map_or("minecraft:iron_sword", |w| w.item).to_string(),
    }
}

pub fn all() -> Vec<Feat> {
    let mut v = vec![
        Feat::tab("minecraft:zombie_head", "Unique Mobs", "Some monsters have a face, and some of those a name"),
        Feat::new("first", "root", "minecraft:iron_sword", "Nothing Personal", "Beat a mini-boss"),
        Feat::new("ten", "first", "minecraft:diamond_sword", "Star Hunter", "Beat ten mini-bosses"),
        Feat::new("fifty", "ten", "minecraft:netherite_sword", "Nobody Left to Name", "Beat fifty mini-bosses").goal(),
        Feat::new("nightmare", "first", "minecraft:wither_skeleton_skull", "Sweet Dreams", "Beat a Nightmare, a mini-boss of three stars").goal(),
    ];
    for k in KINDS {
        v.push(Feat::new(&format!("beaten/{}", k.id), "first", &icon(k), k.title, &format!("Beat the {}", k.title)));
    }
    v.push(Feat::new("all", "first", "minecraft:writable_book", "The Bestiary Is Full", "Beat every kind of mini-boss").challenge().steps(KINDS.iter().map(|k| k.title)));
    v
}

/// How often a player has beaten each kind. Also when they join, for what they did before
/// there were advancements.
pub fn beaten(p: &Player, count: impl Fn(&str) -> u32) {
    let mut total = 0;
    for k in KINDS {
        let n = count(k.id);
        if n > 0 {
            feats::give(p, "uniquemobs:first");
            feats::give(p, &format!("uniquemobs:beaten/{}", k.id));
            feats::step(p, "uniquemobs:all", k.title);
        }
        total += n;
    }
    for (_, id) in HUNTS.iter().filter(|(least, _)| total >= *least) {
        feats::give(p, &format!("uniquemobs:{id}"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        assert_eq!(feats::problems(&super::all()), [""; 0]);
    }
}
