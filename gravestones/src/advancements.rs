//! What dying earns on the advancements screen.

use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("gravestones:gravestone", "Gravestones", "Everybody gets one sooner or later"),
        Feat::new("first", "root", "minecraft:bone", "Here Lies You", "Die, and leave a gravestone behind"),
        Feat::new("back", "first", "minecraft:chest", "Grave Robber", "Take everything back out of your own grave"),
        Feat::new("quick", "back", "minecraft:clock", "Barely Cold", "Be back at your grave within a minute").goal(),
        Feat::new("three", "first", "minecraft:skeleton_skull", "Family Plot", "Have three graves at once").hidden(),
        Feat::new("far", "back", "minecraft:compass", "Pilgrimage", "Take your things back 2,000 blocks from where you woke up").goal(),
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
