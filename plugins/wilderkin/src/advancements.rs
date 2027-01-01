//! What the advancements tab says of it.

use crate::species::{RIDES, Rarity, SPECIES};
use feats::Feat;

pub fn feats() -> Vec<Feat> {
    let real = || SPECIES.iter().filter(|s| !s.is_myth());
    let mut tricks: Vec<&str> = real().map(|s| s.trick).filter(|t| *t != "call").collect();
    tricks.sort();
    tricks.dedup();
    vec![
        Feat::tab("wilderkin:field_notes", "Wilderkin", "Wildlife and rare creatures across the world"),
        Feat::new("met", "root", "minecraft:spyglass", "First Sighting", "Encounter a wild animal up close or through a spyglass"),
        Feat::new("every", "met", "wilderkin:field_notes", "Naturalist", "Log every mundane species in your Field Notes").steps(real().map(|s| s.id)).challenge(),
        Feat::new("friend", "met", "wilderkin:animal_treat", "Earned Trust", "Feed a wild animal until it trusts you"),
        Feat::new("friends", "friend", "minecraft:hay_block", "Ark", "Tame every mundane species").steps(real().map(|s| s.id)).challenge(),
        Feat::new("pet", "friend", "minecraft:pink_petals", "Gentle Hand", "Pet a tamed animal by sneaking and interacting with an empty hand"),
        Feat::new("trick", "friend", "minecraft:stick", "Good Trick", "Show a stick to a tamed animal to see its trick"),
        Feat::new("tricks", "trick", "minecraft:music_disc_cat", "Master Trainer", "See every animal trick").steps(tricks).goal(),
        Feat::new("gift", "friend", "minecraft:bundle", "Token of Trust", "Receive a gift from a tamed animal"),
        Feat::new("truffle", "gift", "wilderkin:truffle", "Truffle Hunter", "Have a tamed boar root up a truffle").goal(),
        Feat::new("brush", "friend", "wilderkin:grooming_brush", "Groomed", "Brush an animal to gather fur, plumes, or quills"),
        Feat::new("milk", "friend", "minecraft:milk_bucket", "Fresh Milk", "Milk a yak, reindeer, or other milk-bearing animal"),
        Feat::new("young", "friend", "minecraft:egg", "New Generation", "Breed two compatible tamed animals"),
        Feat::new("basket", "friend", "wilderkin:basket", "Travel Companion", "Pick up a small tamed animal in a carrying basket"),
        Feat::new("piper", "friend", "wilderkin:whistle", "Pied Piper", "Call five companions at once with the Animal Whistle").goal(),
        Feat::new("ride", "friend", "minecraft:saddle", "Unusual Steed", "Mount and ride a tamed wild animal"),
        Feat::new("rides", "ride", "minecraft:golden_horse_armor", "Master Rider", "Ride every rideable mundane species").steps(real().filter(|s| s.is(RIDES)).map(|s| s.id)).challenge(),
        Feat::new("shower", "friend", "minecraft:water_bucket", "Elephant Shower", "Give a bucket of water to a tamed elephant"),
        Feat::new("brave", "friend", "minecraft:bone", "Apex Ally", "Tame a wild predator").goal(),
        Feat::new("hunt", "met", "minecraft:rabbit_foot", "Circle of Life", "Watch a wild animal hunt another"),
        Feat::new("home", "met", "minecraft:mossy_cobblestone", "Who Lives Here?", "Find a cave, den, burrow, or lodge that animals live in"),
        Feat::new("nest", "met", "wilderkin:nest", "Bird's-Eye View", "Find a nest in a tree or among the reeds"),
        Feat::new("robbed", "met", "minecraft:bread", "Pickpocketed", "Have food stolen out of your hand by a wild animal"),
        Feat::new("skunked", "met", "minecraft:slime_ball", "Fair Warning", "Get sprayed by a skunk"),
        Feat::new("legend", "friend", "wilderkin:unicorn_hair", "Living Myth", "Tame a legendary creature").challenge().hidden(),
        Feat::new("legends", "legend", "wilderkin:griffin_plume", "Mythologist", "Log every legendary creature in your Field Notes").steps(SPECIES.iter().filter(|s| s.rarity == Rarity::Myth).map(|s| s.id)).challenge().hidden(),
        Feat::new("reborn", "met", "wilderkin:phoenix_plume", "From the Ashes", "Witness a phoenix rise from its ashes").hidden(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(feats::problems(&super::feats()), Vec::<String>::new());
    }
}
