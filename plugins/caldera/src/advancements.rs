//! What the advancements tab says of volcanoes.

use crate::feats::{self, Feat};
use serde_json::json;

pub fn feats() -> Vec<Feat> {
    let near = |what: &str| feats::at(json!({"structures": what}));
    vec![
        Feat::tab("minecraft:magma_block", "Caldera", "Explore volcanoes and survive their eruptions"),
        Feat::new("found", "root", "minecraft:basalt", "Sleeping Giant", "Discover a volcano").when(near("#caldera:volcano")),
        Feat::new("island", "found", "minecraft:heart_of_the_sea", "Born from the Sea", "Set foot on a volcanic island").when(near("caldera:volcano_island")),
        Feat::new("rim", "found", "minecraft:lava_bucket", "Don't Lean Over", "Stand on the rim of a volcanic crater"),
        Feat::new("inside", "found", "minecraft:lantern", "Into the Mountain", "Discover the chamber beneath a crater"),
        Feat::new("witness", "found", "minecraft:campfire", "Here It Comes", "Witness a volcanic eruption"),
        Feat::new("rock", "witness", "minecraft:fire_charge", "Mind Your Head", "Survive a volcanic boulder landing right next to you"),
        Feat::new("giant", "witness", "minecraft:blaze_powder", "The Sky Went Dark", "Witness a giant volcanic eruption").goal(),
        Feat::new("brave", "giant", "minecraft:netherite_boots", "Front Row", "Stand on the crater rim during an eruption").challenge().hidden(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(crate::feats::problems(&super::feats()), Vec::<String>::new());
    }
}
