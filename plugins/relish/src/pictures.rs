//! New pictures for the game's food, drawn by `tools/gen_relish.py`.

use flint_plugin::PictureChange;

macro_rules! foods {
    ($($name:literal),* $(,)?) => {
        const FOODS: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../assets/food/", $name, ".png")))),*];
    };
}
foods![
    "apple",
    "baked_potato",
    "beef",
    "beetroot",
    "beetroot_soup",
    "bread",
    "cake",
    "carrot",
    "chicken",
    "chorus_fruit",
    "cod",
    "cooked_beef",
    "cooked_chicken",
    "cooked_cod",
    "cooked_mutton",
    "cooked_porkchop",
    "cooked_rabbit",
    "cooked_salmon",
    "cookie",
    "dried_kelp",
    "glow_berries",
    "golden_apple",
    "golden_carrot",
    "honey_bottle",
    "melon_slice",
    "mushroom_stew",
    "mutton",
    "poisonous_potato",
    "porkchop",
    "potato",
    "pufferfish",
    "pumpkin_pie",
    "rabbit",
    "rabbit_stew",
    "rotten_flesh",
    "salmon",
    "spider_eye",
    "suspicious_stew",
    "sweet_berries",
    "tropical_fish",
];

pub fn changes() -> impl Iterator<Item = PictureChange> {
    FOODS.iter().map(|(name, png)| PictureChange::new(&format!("item/{name}"), *png))
}
