//! Who likes to be petted, and the sound they make.

/// The sound of a petted animal. (Horses and their kin are not here: the same click opens
/// their bags.)
pub fn sound(kind: &str) -> Option<&'static str> {
    Some(match kind.strip_prefix("minecraft:")? {
        "cow" | "mooshroom" => "minecraft:entity.cow.ambient",
        "pig" => "minecraft:entity.pig.ambient",
        "sheep" => "minecraft:entity.sheep.ambient",
        "chicken" => "minecraft:entity.chicken.ambient",
        "rabbit" => "minecraft:entity.rabbit.ambient",
        "cat" => "minecraft:entity.cat.purr",
        "ocelot" => "minecraft:entity.ocelot.ambient",
        "wolf" => "minecraft:entity.wolf.pant",
        "fox" => "minecraft:entity.fox.ambient",
        "panda" => "minecraft:entity.panda.ambient",
        "turtle" => "minecraft:entity.turtle.ambient_land",
        "goat" => "minecraft:entity.goat.ambient",
        "axolotl" => "minecraft:entity.axolotl.idle_air",
        "bee" => "minecraft:entity.bee.pollinate",
        "frog" => "minecraft:entity.frog.ambient",
        "parrot" => "minecraft:entity.parrot.ambient",
        "sniffer" => "minecraft:entity.sniffer.happy",
        "armadillo" => "minecraft:entity.armadillo.ambient",
        "dolphin" => "minecraft:entity.dolphin.ambient",
        "strider" => "minecraft:entity.strider.happy",
        "snow_golem" => "minecraft:entity.snow_golem.ambient",
        _ => return None,
    })
}

/// A click with an empty hand tells these to sit or stand up, whether one sneaks or not.
pub fn obeys(kind: &str) -> bool {
    matches!(kind, "minecraft:cat" | "minecraft:wolf" | "minecraft:parrot")
}
