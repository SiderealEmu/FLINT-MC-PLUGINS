//! What dying earns on the advancements screen.

use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("gravestones:gravestone", "Gravestones", "Keep your items safe after death"),
        Feat::new("first", "root", "minecraft:bone", "Here Lies You", "Die and leave a gravestone behind"),
        Feat::new("back", "first", "minecraft:chest", "Grave Robber", "Recover all of your items from your gravestone"),
        Feat::new("quick", "back", "minecraft:clock", "Barely Cold", "Recover your gravestone within 60 seconds of dying").goal(),
        Feat::new("three", "first", "minecraft:skeleton_skull", "Family Plot", "Have three active gravestones at the same time").hidden(),
        Feat::new("far", "back", "minecraft:compass", "Pilgrimage", "Recover a gravestone at least 2,000 blocks from your respawn point").goal(),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("gravestones:{id}"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        assert_eq!(feats::problems(&super::all()), [""; 0]);
    }
}
