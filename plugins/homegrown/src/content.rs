//! What the plugin adds to the game: crops, blocks, items, recipes, and what grows wild.

use crate::crops::{CROPS, Crop, OWN};
use flint_plugin::prelude::*;
use serde_json::{Value, json};

pub const WEATHER_GLASS: &str = "homegrown:weather_glass";
pub const SPRINKLER: &str = "homegrown:sprinkler";
pub const COMPOST: &str = "homegrown:compost";
pub const ALMANAC: &str = "homegrown:almanac";
pub const WITHERED: &str = "homegrown:withered_crop";

macro_rules! pic {
    ($name:expr) => {
        include_bytes!(concat!("../assets/", $name, ".png")) as &[u8]
    };
}

macro_rules! crops {
    ($($name:literal $fruit:literal $seeds:literal $fruit_name:literal;)*) => {
        /// Each crop's pictures: its name, the four ages, the seeds, the fruit; and what the last two are called.
        const LOOKS: &[(&str, [&[u8]; 4], &[u8], &[u8], &str, &str)] = &[$((
            $name,
            [pic!(concat!($name, "_0")), pic!(concat!($name, "_1")), pic!(concat!($name, "_2")), pic!(concat!($name, "_3"))],
            pic!(concat!($name, "_seeds")),
            pic!($fruit),
            $seeds,
            $fruit_name,
        )),*];
    };
}
crops! {
    "lettuce" "lettuce" "Lettuce Seeds" "Lettuce";
    "strawberry" "strawberry" "Strawberry Seeds" "Strawberry";
    "onion" "onion" "Onion Seeds" "Onion";
    "rice" "rice" "Rice Seeds" "Rice";
    "flax" "flax" "Flax Seeds" "Flax";
    "tomato" "tomato" "Tomato Seeds" "Tomato";
    "cucumber" "cucumber" "Cucumber Seeds" "Cucumber";
    "chili" "chili" "Chili Seeds" "Chili";
    "corn" "corn" "Corn Seeds" "Corn";
    "eggplant" "eggplant" "Eggplant Seeds" "Eggplant";
    "grape" "grapes" "Grape Seeds" "Grapes";
    "cabbage" "cabbage" "Cabbage Seeds" "Cabbage";
    "leek" "leek" "Leek Seeds" "Leek";
    "kale" "kale" "Kale Seeds" "Kale";
    "coffee" "coffee_cherries" "Coffee Seeds" "Coffee Cherries";
}

/// Something to eat that is made of others.
pub struct Dish {
    pub id: &'static str,
    name: &'static str,
    picture: &'static [u8],
    /// Hunger it fills and saturation.
    food: (u8, f32),
    /// Effects: which, for how many seconds.
    gives: &'static [(&'static str, u32)],
    /// What is left of it.
    leaves: Option<&'static str>,
    /// Put together from these, or cooked from the only one.
    from: &'static [&'static str],
    makes: u8,
    cooked: bool,
    about: &'static str,
}

macro_rules! dish {
    ($id:literal $name:literal $food:tt [$($gives:expr),*] $leaves:expr, $cooked:literal $makes:literal [$($from:literal),*] $about:literal) => {
        Dish { id: $id, name: $name, picture: pic!($id), food: $food, gives: &[$($gives),*], leaves: $leaves, from: &[$($from),*], makes: $makes, cooked: $cooked, about: $about }
    };
}

const BOWL: Option<&str> = Some("minecraft:bowl");
const REGEN: (&str, u32) = ("minecraft:regeneration", 5);

pub const DISHES: &[Dish] = &[
    dish!("roasted_corn" "Roasted Corn" (6, 7.2) [] None, true 1 ["homegrown:corn"] "Mind your teeth"),
    dish!("popcorn" "Popcorn" (4, 2.0) [("minecraft:jump_boost", 20)] None, false 2 ["homegrown:roasted_corn", "minecraft:paper", "minecraft:sugar"] "Gives a little extra bounce"),
    dish!("corn_bread" "Corn Bread" (7, 8.4) [] None, false 2 ["homegrown:corn", "homegrown:corn", "minecraft:wheat", "minecraft:egg"] "Better than plain bread"),
    dish!("kale_chips" "Kale Chips" (5, 6.0) [] None, true 1 ["homegrown:kale"] "Surprisingly good"),
    dish!("garden_salad" "Garden Salad" (8, 9.6) [REGEN] BOWL, false 1 ["homegrown:lettuce", "homegrown:tomato", "homegrown:cucumber", "minecraft:bowl"] "Restores a bit of health"),
    dish!("tomato_soup" "Tomato Soup" (7, 8.4) [REGEN] BOWL, false 1 ["homegrown:tomato", "homegrown:tomato", "homegrown:onion", "minecraft:bowl"] "Restores a bit of health"),
    dish!("onion_soup" "Onion Soup" (8, 9.6) [("minecraft:resistance", 15)] BOWL, false 1 ["homegrown:onion", "homegrown:onion", "minecraft:bread", "minecraft:bowl"] "Keeps everyone at a distance"),
    dish!("leek_soup" "Leek and Potato Soup" (9, 12.0) [("minecraft:resistance", 20)] BOWL, false 1 ["homegrown:leek", "homegrown:leek", "minecraft:baked_potato", "minecraft:bowl"] "Hearty and warming"),
    dish!("chili_stew" "Chili Stew" (10, 13.0) [("minecraft:fire_resistance", 60)] BOWL, false 1 ["homegrown:chili", "homegrown:tomato", "homegrown:onion", "minecraft:cooked_beef", "minecraft:bowl"] "After this, lava is nothing"),
    dish!("rice_bowl" "Bowl of Rice" (6, 7.2) [] BOWL, false 1 ["homegrown:cooked_rice", "homegrown:cooked_rice", "minecraft:bowl"] "Goes with everything"),
    dish!("sushi" "Sushi" (6, 8.0) [("minecraft:dolphins_grace", 20)] None, false 4 ["homegrown:cooked_rice", "homegrown:cooked_rice", "homegrown:cucumber", "minecraft:salmon", "minecraft:dried_kelp"] "Swim like a salmon"),
    dish!("stuffed_eggplant" "Stuffed Eggplant" (10, 14.0) [] None, false 1 ["homegrown:eggplant", "homegrown:tomato", "homegrown:onion", "minecraft:cooked_mutton"] "A hearty meal"),
    dish!("cabbage_rolls" "Cabbage Rolls" (9, 12.0) [("minecraft:strength", 20)] None, false 2 ["homegrown:cabbage", "homegrown:cooked_rice", "minecraft:cooked_porkchop"] "Grants Strength"),
    dish!("pizza" "Pizza" (12, 16.0) [] None, false 1 ["homegrown:tomato", "homegrown:tomato", "homegrown:chili", "minecraft:milk_bucket", "minecraft:bread"] "No pineapple"),
    dish!("strawberry_toast" "Strawberry Toast" (7, 6.0) [("minecraft:speed", 15)] None, false 1 ["homegrown:strawberry", "homegrown:strawberry", "minecraft:sugar", "minecraft:bread"] "A quick breakfast"),
    dish!("strawberry_tart" "Strawberry Tart" (8, 6.0) [REGEN] None, false 1 ["homegrown:strawberry", "homegrown:strawberry", "minecraft:sugar", "minecraft:egg", "minecraft:wheat"] "Worth waiting for spring"),
    dish!("grape_juice" "Grape Juice" (5, 4.0) [("minecraft:absorption", 30)] Some("minecraft:glass_bottle"), false 1 ["homegrown:grapes", "homegrown:grapes", "minecraft:glass_bottle"] "Grants two bonus hearts temporarily"),
    dish!("coffee" "Coffee" (1, 1.0) [("minecraft:speed", 120), ("minecraft:haste", 120)] BOWL, false 1 ["homegrown:coffee_beans", "homegrown:coffee_beans", "minecraft:water_bucket", "minecraft:bowl"] "Faster feet, faster hands"),
];

const DRINKS: [&str; 2] = ["grape_juice", "coffee"];

/// What the fruit itself is to eat: hunger and saturation. None: not raw.
fn raw(fruit: &str) -> Option<(u8, f32)> {
    Some(match fruit {
        "lettuce" => (2, 1.0),
        "strawberry" => (3, 1.6),
        "onion" => (1, 0.8),
        "tomato" => (3, 2.4),
        "cucumber" => (3, 1.8),
        "chili" => (1, 0.4),
        "corn" => (2, 1.2),
        "grapes" => (3, 1.8),
        "cabbage" => (3, 2.4),
        "leek" => (1, 1.0),
        "kale" => (2, 2.0),
        _ => return None,
    })
}

/// The pictures of the almanac's buttons.
const ICONS: &[(&str, &[u8])] = &[
    ("spring", pic!("icon_spring")),
    ("summer", pic!("icon_summer")),
    ("autumn", pic!("icon_autumn")),
    ("winter", pic!("icon_winter")),
    ("house", pic!("icon_greenhouse")),
    ("warmth", pic!("icon_warmth")),
    ("soil", pic!("icon_soil")),
];

fn crop(crop: &Crop, looks: &[&[u8]; 4], seeds: &[u8], name: &str) -> CustomBlock {
    let mut ages: Vec<BlockValue> = (0..4).map(|i| BlockValue::new(&i.to_string())).collect();
    ages = ages.into_iter().zip(looks).enumerate().map(|(i, (v, look))| if crop.short() == "corn" && i > 1 { v.model(&format!("corn_{i}")).texture(looks[1]) } else { v.texture(look) }).collect();
    let ripe = ages.pop().expect("four").drops(crop.fruit, crop.yields.0, crop.yields.1).drops(crop.block, 1, 2);
    ages.push(ripe);
    // On grass it only grows wild: the plugin lets nobody plant it there.
    let ground: &[&str] = if crop.paddy { &["minecraft:farmland", "minecraft:mud", "minecraft:grass_block"] } else { &["minecraft:farmland", "minecraft:grass_block"] };
    CustomBlock::plant(crop.block.trim_start_matches("homegrown:"), name, looks[0])
        .item_texture(seeds)
        .grows_on(ground.iter().copied())
        .property("age", ages)
        .grows("age", crop.pace)
        .least_light(9)
        .bone_meal()
        .item_traits(ItemTraits::new().composts(0.3))
}

pub fn content() -> Content {
    let mut c = Content::new();
    for (k, (name, looks, seeds, fruit, seeds_name, fruit_name)) in CROPS[..OWN].iter().zip(LOOKS) {
        debug_assert_eq!(k.short(), *name);
        c = c.block(crop(k, looks, seeds, seeds_name));
        let id = k.fruit.trim_start_matches("homegrown:");
        let mut item = CustomItem::new(id, fruit_name, fruit).composts(0.65);
        if let Some((n, s)) = raw(id) {
            item = item.food(FoodSpec::new(n, s));
        }
        c = c.item(item);
        // More seeds than a harvest gives, for a larger field.
        c = c.recipe(CustomRecipe::shapeless(&format!("{name}_seeds"), &[k.fruit]).makes(k.block, 1));
    }
    c = c
        .model(CustomModel::new("corn_2", include_str!("../assets/crop.json")).texture("plant", pic!("corn_2")))
        .model(CustomModel::new("corn_3", include_str!("../assets/crop.json")).texture("plant", pic!("corn_3")))
        .block(CustomBlock::plant("withered_crop", "Withered Crop", pic!("withered")).grows_on(["minecraft:farmland", "minecraft:mud", "minecraft:grass_block"]).keeps_data().item_traits(ItemTraits::new().composts(0.5)));

    // Greenhouses and tools.
    let weather_glass = |name: &str, png: &[u8]| CustomModel::new(name, include_str!("../assets/weather_glass.json")).texture("all", png);
    c = c
        .model(weather_glass("weather_glass_off", pic!("glass_off")))
        .model(weather_glass("weather_glass_on", pic!("glass_on")))
        .model(weather_glass("weather_glass_warm", pic!("glass_warm")))
        .model(CustomModel::new("sprinkler", include_str!("../assets/sprinkler.json")).texture("all", pic!("sprinkler")))
        .block(
            CustomBlock::new("weather_glass", "Weather Glass", pic!("glass_off"))
                .material(BlockMaterial::Wood)
                .hardness(0.8)
                .shape(BlockShape::Rod)
                .property("shows", [
                    BlockValue::new("nothing").model("weather_glass_off"),
                    BlockValue::new("mild").model("weather_glass_on"),
                    BlockValue::new("warm").model("weather_glass_warm").light(5),
                ]),
        )
        .block(CustomBlock::new("sprinkler", "Sprinkler", pic!("sprinkler")).material(BlockMaterial::Metal).hardness(1.5).shape(BlockShape::Rod).model("sprinkler"))
        .block(CustomBlock::new("greenhouse_glass", "Greenhouse Glass", pic!("greenhouse_glass")).material(BlockMaterial::Metal).hardness(0.6).see_through())
        .item(CustomItem::new("compost", "Compost", pic!("compost")).description("Use on farmland or a crop to\nrestore depleted soil and add\n+1 yield for three harvests."))
        .item(CustomItem::new("almanac", "Farmer's Almanac", pic!("almanac")).max_stack(1).description("Shows what grows in each season and climate.\nUse on a crop or Weather Glass to inspect it."))
        .item(CustomItem::new("cooked_rice", "Cooked Rice", pic!("rice")).food(FoodSpec::new(3, 3.6)))
        .item(CustomItem::new("coffee_beans", "Roasted Coffee Beans", pic!("coffee_beans")));

    for d in DISHES {
        let mut food = FoodSpec::new(d.food.0, d.food.1);
        if DRINKS.contains(&d.id) {
            food = food.drink().always_edible();
        }
        for (effect, seconds) in d.gives {
            food = food.effect(Effect::new(effect, *seconds, 0), 1.0);
        }
        let mut item = CustomItem::new(d.id, d.name, d.picture).food(food).description(d.about);
        if let Some(left) = d.leaves {
            item = item.leaves_eaten(left).max_stack(16);
        }
        c = c.item(item);
        let id = format!("homegrown:{}", d.id);
        c = c.recipe(if d.cooked { cook(d.id, d.from[0]).makes(&id, d.makes) } else { CustomRecipe::shapeless(d.id, d.from).makes(&id, d.makes) });
    }

    c = c
        .recipe(cook("cooked_rice", "homegrown:rice").makes("homegrown:cooked_rice", 1))
        .recipe(cook("coffee_beans", "homegrown:coffee_cherries").makes("homegrown:coffee_beans", 1))
        .recipe(CustomRecipe::shapeless("string", &["homegrown:flax"]).makes("minecraft:string", 2))
        .recipe(CustomRecipe::shapeless("almanac", &["minecraft:book", "#homegrown:seeds"]).makes(ALMANAC, 1))
        .recipe(CustomRecipe::shapeless("compost", &["minecraft:bone_meal", "minecraft:dirt", "#homegrown:greens", "#homegrown:greens"]).makes(COMPOST, 2))
        .recipe(CustomRecipe::shaped("greenhouse_glass", &["GIG", "I I", "GIG"]).key('G', "minecraft:glass").key('I', "minecraft:iron_nugget").makes("homegrown:greenhouse_glass", 4))
        .recipe(CustomRecipe::shaped("weather_glass", &[" G ", "CRC", "PPP"]).key('G', "minecraft:glass").key('C', "minecraft:copper_ingot").key('R', "minecraft:redstone").key('P', "#minecraft:planks").makes(WEATHER_GLASS, 1))
        .recipe(CustomRecipe::shaped("sprinkler", &["CIC", " I ", " B "]).key('C', "minecraft:copper_ingot").key('I', "minecraft:iron_ingot").key('B', "minecraft:brick").makes(SPRINKLER, 1));

    let seeds: Vec<&str> = CROPS[..OWN].iter().map(|k| k.block).collect();
    let greens: Vec<&str> = CROPS[..OWN].iter().map(|k| k.fruit).chain([WITHERED, "minecraft:wheat", "minecraft:carrot", "minecraft:potato", "minecraft:beetroot", "minecraft:poisonous_potato", "minecraft:rotten_flesh", "minecraft:apple"]).collect();
    c = c
        .tag(TagKind::Item, "homegrown:seeds", &seeds)
        .tag(TagKind::Item, "homegrown:greens", &greens)
        // Hens and parrots like them, and bees help them along.
        .tag(TagKind::Item, "minecraft:chicken_food", &seeds)
        .tag(TagKind::Block, "minecraft:bee_growables", &seeds);
    for w in WILD {
        c = c.land(LandAddition::surface(&format!("wild_{}", w.0), &patch(w.0, w.1)).biomes(w.2));
    }
    let c = panels::content(c, crate::ID, ICONS, &panels::looks::GARDEN);
    feats::content(c, crate::ID, "minecraft:block/farmland_moist", &crate::advancements::feats())
}

fn cook(name: &str, from: &str) -> CustomRecipe {
    CustomRecipe::cooking(name, from).stations(&[CookingStation::Furnace, CookingStation::Smoker, CookingStation::Campfire]).cook_ticks(200).experience(0.2)
}

/// Where each crop grows wild: one patch in so many chunks of these biomes.
const WILD: &[(&str, u32, &[&str])] = &[
    ("lettuce", 60, &["minecraft:plains", "minecraft:meadow", "minecraft:sunflower_plains"]),
    ("strawberry", 30, &["#minecraft:is_forest"]),
    ("onion", 60, &["minecraft:plains", "minecraft:sunflower_plains", "#minecraft:is_forest"]),
    ("rice", 14, &["minecraft:swamp", "minecraft:mangrove_swamp"]),
    ("flax", 45, &["minecraft:plains", "minecraft:sunflower_plains", "minecraft:meadow", "minecraft:flower_forest"]),
    ("tomato", 45, &["minecraft:sunflower_plains", "#minecraft:is_savanna", "minecraft:sparse_jungle"]),
    ("cucumber", 40, &["minecraft:swamp", "minecraft:sparse_jungle", "minecraft:sunflower_plains"]),
    ("chili", 40, &["#minecraft:is_savanna", "#minecraft:is_jungle"]),
    ("corn", 60, &["minecraft:plains", "minecraft:sunflower_plains", "#minecraft:is_savanna"]),
    ("eggplant", 45, &["#minecraft:is_jungle", "minecraft:flower_forest"]),
    ("grape", 40, &["minecraft:birch_forest", "minecraft:old_growth_birch_forest", "minecraft:windswept_hills", "minecraft:windswept_forest"]),
    ("cabbage", 60, &["minecraft:meadow", "minecraft:plains", "#minecraft:is_taiga"]),
    ("leek", 45, &["#minecraft:is_taiga", "minecraft:windswept_hills"]),
    ("kale", 45, &["minecraft:snowy_plains", "minecraft:snowy_taiga", "minecraft:grove"]),
    ("coffee", 30, &["#minecraft:is_jungle"]),
];

/// A few ripe plants close together, as a data pack writes it.
fn patch(crop: &str, chunks: u32) -> String {
    let near = |n: i32| json!({"type": "minecraft:trapezoid", "min": -n, "max": n, "plateau": 0});
    let placement: Vec<Value> = vec![
        json!({"type": "minecraft:rarity_filter", "chance": chunks}),
        json!({"type": "minecraft:in_square"}),
        json!({"type": "minecraft:heightmap", "heightmap": "MOTION_BLOCKING"}),
        json!({"type": "minecraft:biome"}),
        json!({"type": "minecraft:count", "count": 24}),
        json!({"type": "minecraft:offset", "x": near(4), "y": near(2), "z": near(4)}),
        json!({"type": "minecraft:block_predicate_filter", "predicate": {"type": "minecraft:all_of", "predicates": [
            {"type": "minecraft:matching_blocks", "blocks": "minecraft:air"},
            {"type": "minecraft:matching_blocks", "blocks": "minecraft:grass_block", "offset": [0, -1, 0]}]}}),
    ];
    json!({"feature": {"type": "minecraft:simple_block", "to_place": {"id": format!("homegrown:{crop}_seeds"), "properties": {"age": "3"}}}, "placement": placement}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_has_what_it_names() {
        let c = content();
        let mut names: Vec<String> = c.items.iter().map(|i| i.name.clone()).chain(c.blocks.iter().map(|b| b.name.clone())).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "a name is used twice");
        let known = |id: &str| id.strip_prefix("homegrown:").is_none_or(|i| names.iter().any(|n| n == i));
        for r in &c.recipes {
            assert!(known(&r.output), "{}", r.output);
        }
        for d in DISHES {
            assert!(d.from.iter().all(|i| known(i)) && d.from.len() <= 9, "{}", d.id);
        }
        for k in &CROPS[..OWN] {
            assert!(known(k.block) && known(k.fruit), "{}", k.name);
            assert!(DISHES.iter().any(|d| d.from.contains(&k.fruit)) || ["rice", "flax", "coffee"].contains(&k.short()), "{} is good for nothing", k.name);
            assert_eq!(WILD.iter().filter(|w| w.0 == k.short()).count(), 1);
        }
    }
}
