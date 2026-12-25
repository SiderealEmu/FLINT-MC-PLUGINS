//! What is ripe, and what is planted again.

use crate::id_of;
use flint_plugin::block_property;

/// What a ripe crop is planted again with, and the block it is then.
pub fn ripe(block: &str) -> Option<(&'static str, String)> {
    let (last, seed) = match id_of(block) {
        "minecraft:wheat" => ("7", "minecraft:wheat_seeds"),
        "minecraft:carrots" => ("7", "minecraft:carrot"),
        "minecraft:potatoes" => ("7", "minecraft:potato"),
        "minecraft:beetroots" => ("3", "minecraft:beetroot_seeds"),
        "minecraft:nether_wart" => ("3", "minecraft:nether_wart"),
        "minecraft:cocoa" => ("2", "minecraft:cocoa_beans"),
        _ => return None,
    };
    (block_property(block, "age") == Some(last)).then(|| (seed, block.replacen(&format!("age={last}"), "age=0", 1)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_what_is_ripe() {
        assert_eq!(super::ripe("minecraft:wheat[age=7]"), Some(("minecraft:wheat_seeds", "minecraft:wheat[age=0]".into())));
        assert_eq!(super::ripe("minecraft:cocoa[age=2,facing=east]").unwrap().1, "minecraft:cocoa[age=0,facing=east]");
        assert!(super::ripe("minecraft:wheat[age=6]").is_none() && super::ripe("minecraft:stone").is_none());
    }
}
