//! What the advancements tab says of it.

use feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("minecraft:oak_stairs", "Pastimes", "Small things to do with the world"),
        Feat::new("sit", "root", "minecraft:spruce_stairs", "Take a Seat", "Sit down on something that was not made for it"),
        Feat::new("fire", "sit", "minecraft:campfire", "Fireside", "Warm yourself at a campfire"),
        Feat::new("together", "fire", "minecraft:cake", "Good Company", "Sit by the same fire as somebody else"),
        Feat::new("pet", "root", "minecraft:wheat", "Who's a Good Cow", "Pet an animal"),
        Feat::new("knock", "root", "minecraft:oak_door", "Were You Born in a Barn?", "Knock on a door"),
        Feat::new("five", "root", "minecraft:rabbit_foot", "Up High", "Give somebody a high five"),
        Feat::new("read", "root", "minecraft:bookshelf", "Just One Page", "Leaf through a bookshelf"),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(feats::problems(&super::feats()), Vec::<String>::new());
    }
}
