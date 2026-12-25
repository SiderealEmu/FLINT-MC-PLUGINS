//! What the advancements tab says of it.

use crate::species::{RIDES, Rarity, SPECIES};
use feats::Feat;

pub fn feats() -> Vec<Feat> {
    let real = || SPECIES.iter().filter(|s| !s.is_myth());
    let mut tricks: Vec<&str> = real().map(|s| s.trick).filter(|t| *t != "call").collect();
    tricks.sort();
    tricks.dedup();
    vec![
        Feat::tab("wilderkin:field_notes", "Wilderkin", "You are not alone out here"),
        Feat::new("met", "root", "minecraft:spyglass", "Oh, Hello", "Meet one of the new animals: come close, or watch it through a spyglass"),
        Feat::new("every", "met", "wilderkin:field_notes", "Naturalist", "Note down every animal there is, but for the legends").steps(real().map(|s| s.id)).challenge(),
        Feat::new("friend", "met", "wilderkin:animal_treat", "Friends for Food", "Feed a wild animal what it likes until it trusts you"),
        Feat::new("friends", "friend", "minecraft:hay_block", "Ark", "Befriend every animal there is, but for the legends").steps(real().map(|s| s.id)).challenge(),
        Feat::new("pet", "friend", "minecraft:pink_petals", "Who's a Good Moose?", "Pet a friend: sneak and click it with an empty hand"),
        Feat::new("trick", "friend", "minecraft:stick", "Show Me", "Have a friend do its trick: hold out a stick"),
        Feat::new("tricks", "trick", "minecraft:music_disc_cat", "Circus", "See every trick there is").steps(tricks).goal(),
        Feat::new("gift", "friend", "minecraft:bundle", "For Me?", "Get something from a friend that found it for you"),
        Feat::new("truffle", "gift", "wilderkin:truffle", "The Nose Knows", "Have a boar find you a truffle").goal(),
        Feat::new("brush", "friend", "wilderkin:grooming_brush", "Best in Show", "Brush an animal until something comes off"),
        Feat::new("milk", "friend", "minecraft:milk_bucket", "Not from a Cow", "Milk a yak, a reindeer, or something else you should not"),
        Feat::new("young", "friend", "minecraft:egg", "Small Feet", "Feed two friends that fit together, and wait a moment"),
        Feat::new("basket", "friend", "wilderkin:basket", "Room for One", "Carry a small friend in a basket"),
        Feat::new("piper", "friend", "wilderkin:whistle", "Pied Piper", "Call five friends at once with the whistle").goal(),
        Feat::new("ride", "friend", "minecraft:saddle", "Not a Horse", "Ride an animal nobody has ridden before"),
        Feat::new("rides", "ride", "minecraft:golden_horse_armor", "Anything with a Back", "Ride every animal that lets you, but for the legends").steps(real().filter(|s| s.is(RIDES)).map(|s| s.id)).challenge(),
        Feat::new("shower", "friend", "minecraft:water_bucket", "Elephant Shower", "Give an elephant a bucket of water"),
        Feat::new("brave", "friend", "minecraft:bone", "Here, Kitty", "Befriend an animal that wanted to eat you").goal(),
        Feat::new("robbed", "met", "minecraft:bread", "Daylight Robbery", "Have the food taken out of your hand"),
        Feat::new("skunked", "met", "minecraft:slime_ball", "You Were Warned", "Get too close to a skunk"),
        Feat::new("legend", "friend", "wilderkin:unicorn_hair", "They'll Never Believe You", "Befriend an animal out of a legend").challenge().hidden(),
        Feat::new("legends", "legend", "wilderkin:griffin_plume", "All of It Was True", "Meet every animal out of the legends").steps(SPECIES.iter().filter(|s| s.rarity == Rarity::Myth).map(|s| s.id)).challenge().hidden(),
        Feat::new("reborn", "met", "wilderkin:phoenix_plume", "From the Ashes", "See a phoenix come back").hidden(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(feats::problems(&super::feats()), Vec::<String>::new());
    }
}
