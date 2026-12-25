//! What the advancements tab says of volcanoes.

use crate::feats::{self, Feat};
use serde_json::json;

pub fn feats() -> Vec<Feat> {
    let near = |what: &str| feats::at(json!({"structures": what}));
    vec![
        Feat::tab("minecraft:magma_block", "Caldera", "Some mountains only sleep"),
        Feat::new("found", "root", "minecraft:basalt", "Sleeping Giant", "Find a volcano").when(near("#caldera:volcano")),
        Feat::new("island", "found", "minecraft:heart_of_the_sea", "Born from the Sea", "Set foot on a volcano in the ocean").when(near("caldera:volcano_island")),
        Feat::new("rim", "found", "minecraft:lava_bucket", "Do Not Lean Over", "Stand at the edge of a crater"),
        Feat::new("inside", "found", "minecraft:lantern", "Into the Mountain", "Find the chamber below a crater"),
        Feat::new("witness", "found", "minecraft:campfire", "Here It Comes", "See a volcano erupt"),
        Feat::new("rock", "witness", "minecraft:fire_charge", "Mind Your Head", "Have a rock from a volcano land next to you, and live"),
        Feat::new("giant", "witness", "minecraft:blaze_powder", "The Sky Went Dark", "See a giant eruption").goal(),
        Feat::new("brave", "giant", "minecraft:netherite_boots", "Front Row", "Stand at the crater while it erupts").challenge().hidden(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(crate::feats::problems(&super::feats()), Vec::<String>::new());
    }
}
