//! What the advancements tab says of the encounters.

use crate::scenes::SCENES;
use feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("minecraft:leather_boots", "Byways", "Things happen to those who travel"),
        Feat::new("first", "root", "minecraft:oak_sign", "Excuse Me", "Have an encounter on the road"),
        Feat::new("ten", "first", "minecraft:campfire", "Well Travelled", "Have ten different encounters").goal(),
        Feat::new("twenty_five", "ten", "minecraft:spyglass", "You Won't Believe This", "Have twenty-five different encounters").goal(),
        Feat::new("all", "twenty_five", "minecraft:filled_map", "Everybody Knows You", "Have every encounter of the open road").steps(SCENES.iter().filter(|s| s.with.is_empty()).map(|s| s.id)).challenge(),
        Feat::new("again", "first", "minecraft:clock", "We've Met", "Run into somebody you met before"),
        Feat::new("elsewhere", "first", "minecraft:lodestone", "They Get Everywhere", "Have an encounter somewhere one would not expect it"),
        Feat::new("signed_on", "elsewhere", "minecraft:soul_lantern", "Signed On", "Answer to your own name on the ghost ship").hidden(),
        Feat::new("promise", "first", "minecraft:lily_of_the_valley", "Eyes Front", "Bring Elsbeth home without looking round").hidden(),
        Feat::new("knight", "first", "minecraft:egg", "Knight of the Egg", "Be knighted by Her Majesty").hidden(),
        Feat::new("star", "first", "minecraft:nether_star", "Back Where It Belongs", "Throw a star back into the sky").hidden(),
        Feat::new("mercy", "first", "minecraft:beetroot", "Honest Work", "Give a robber a second chance").hidden(),
        Feat::new("cannonball", "first", "minecraft:firework_rocket", "Human Cannonball", "Come down exactly where you were aimed").hidden(),
        Feat::new("stare", "first", "minecraft:ender_eye", "Didn't Blink", "Outstare a man who cannot lose").hidden(),
        Feat::new("two_bits", "first", "minecraft:raw_gold", "Two Bits", "Finish what the rock has begun").hidden(),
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
