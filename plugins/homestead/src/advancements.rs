//! What having land earns on the advancements screen.

use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("minecraft:golden_shovel", "Homestead", "A place of your own"),
        Feat::new("first", "root", "minecraft:oak_fence", "This Land Is My Land", "Claim land of your own"),
        Feat::new("trust", "first", "minecraft:oak_door", "Make Yourself at Home", "Let somebody else do things on your land"),
        Feat::new("large", "first", "minecraft:filled_map", "Landed Gentry", "Have 5,000 blocks of land").goal(),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("homestead:{id}"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        assert_eq!(feats::problems(&super::all()), [""; 0]);
    }
}
