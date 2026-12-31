//! What the advancements tab says of the encounters.

use crate::scenes::SCENES;
use feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("minecraft:leather_boots", "Byways", "Strange encounters along the road"),
        Feat::new("first", "root", "minecraft:oak_sign", "Excuse Me", "Run into your first encounter on the road"),
        Feat::new("ten", "first", "minecraft:campfire", "Well Travelled", "Experience ten different encounters").goal(),
        Feat::new("twenty_five", "ten", "minecraft:spyglass", "Tall Tales", "Experience twenty-five different encounters").goal(),
        Feat::new("all", "twenty_five", "minecraft:filled_map", "Everybody Knows You", "Experience every encounter on the open road").steps(SCENES.iter().filter(|s| s.with.is_empty()).map(|s| s.id)).challenge(),
        Feat::new("again", "first", "minecraft:clock", "Old Acquaintance", "Run into someone you met before"),
        Feat::new("elsewhere", "first", "minecraft:lodestone", "Off the Beaten Path", "Trigger an encounter in an unusual place"),
        Feat::new("signed_on", "elsewhere", "minecraft:soul_lantern", "Signed On", "Answer to your own name aboard the ghost ship").hidden(),
        Feat::new("promise", "first", "minecraft:lily_of_the_valley", "Eyes Front", "Walk Elsbeth home without looking back").hidden(),
        Feat::new("knight", "first", "minecraft:egg", "Knight of the Egg", "Be knighted by Her Majesty").hidden(),
        Feat::new("star", "first", "minecraft:nether_star", "Back Where It Belongs", "Return a fallen star to the sky").hidden(),
        Feat::new("mercy", "first", "minecraft:beetroot", "Honest Work", "Give a highwayman a second chance").hidden(),
        Feat::new("cannonball", "first", "minecraft:firework_rocket", "Human Cannonball", "Land squarely on the target").hidden(),
        Feat::new("stare", "first", "minecraft:ender_eye", "Didn't Blink", "Outstare old Gus").hidden(),
        Feat::new("two_bits", "first", "minecraft:raw_gold", "Two Bits", "Answer the knocking in the stone").hidden(),
    ]
}

/// The advancement for something a player did.
pub fn of_deed(deed: &str) -> Option<&'static str> {
    Some(match deed {
        "elsbeth_home" => "byways:promise",
        "knight_of_the_egg" => "byways:knight",
        "star_back" => "byways:star",
        "signed_on" => "byways:signed_on",
        "magpie" => "byways:mercy",
        "cannonball" => "byways:cannonball",
        "stare" => "byways:stare",
        "knocker" => "byways:two_bits",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(feats::problems(&super::feats()), Vec::<String>::new());
    }
}
