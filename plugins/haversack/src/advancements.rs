//! What there is to earn on the advancements screen.

use crate::packs::{UPGRADES, Upgrade};
use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("haversack:leather_backpack", "Haversack", "Backpacks to wear and upgrade"),
        Feat::new("wear", "root", "haversack:leather_backpack", "Pack Your Things", "Put a backpack on"),
        Feat::new("color", "wear", "minecraft:cyan_dye", "Matches My Boots", "Dye a backpack"),
        Feat::new("iron", "wear", "haversack:iron_backpack", "Sturdier Seams", "Wear an iron backpack"),
        Feat::new("diamond", "iron", "haversack:diamond_backpack", "Room for One More", "Wear a diamond backpack"),
        Feat::new("netherite", "diamond", "haversack:netherite_backpack", "Everything I Own", "Wear a netherite backpack").goal(),
        Feat::new("upgrade", "wear", "haversack:magnet", "Batteries Included", "Put an upgrade into a backpack"),
        Feat::new("upgrades", "upgrade", "haversack:workbench", "Fully Equipped", "Have used all five upgrades").challenge().steps(UPGRADES.iter().map(|u| u.name())),
        Feat::new("full", "wear", "minecraft:chest", "It Still Closes", "Fill every slot of a backpack"),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("haversack:{id}"));
}

pub fn fitted(p: &Player, u: Upgrade) {
    give(p, "upgrade");
    feats::step(p, "haversack:upgrades", u.name());
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        let all = super::all();
        assert_eq!(feats::problems(&all), [""; 0]);
        let items = crate::things::items();
        for icon in all.iter().filter_map(|f| f.icon.strip_prefix("haversack:")) {
            assert!(items.iter().any(|i| i.name == icon), "{icon}");
        }
    }
}
