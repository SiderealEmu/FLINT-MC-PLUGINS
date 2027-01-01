//! What the plugin adds to the game: the animals, and the things for them and from them.

use crate::ID;
use crate::species::SPECIES;
use flint_plugin::prelude::*;

pub const TREAT: &str = "wilderkin:animal_treat";
pub const BRUSH: &str = "wilderkin:grooming_brush";
pub const WHISTLE: &str = "wilderkin:whistle";
pub const BASKET: &str = "wilderkin:basket";
pub const BASKET_FULL: &str = "wilderkin:full_basket";
pub const NOTES: &str = "wilderkin:field_notes";
pub const VENOM: &str = "wilderkin:venom";
pub const ANTIDOTE: &str = "wilderkin:antidote";
pub const DRAUGHT: &str = "wilderkin:clear_draught";
pub const TRUFFLE: &str = "wilderkin:truffle";

macro_rules! pic {
    ($name:literal) => {
        include_bytes!(concat!("../assets/items/", $name, ".png")) as &[u8]
    };
}

macro_rules! block {
    ($name:literal) => {
        include_str!(concat!("../assets/blocks/", $name))
    };
}
const TWIGS: &[u8] = include_bytes!("../assets/blocks/twigs.png");
const EGG: &[u8] = include_bytes!("../assets/blocks/egg.png");
const CHICK: &[u8] = include_bytes!("../assets/blocks/chick.png");

/// The pictures of the field notes' tabs.
const ICONS: &[(&str, &[u8])] = &[("paw", pic!("icon_paw")), ("tree", pic!("icon_tree")), ("sun", pic!("icon_sun")), ("snow", pic!("icon_snow")), ("bird", pic!("icon_bird")), ("horn", pic!("icon_horn"))];

pub fn content() -> Content {
    let mut c = SPECIES.iter().fold(Content::new(), |c, s| c.mob(s.mob()));
    let item = |name: &str, title: &str, png: &[u8], about: &str| {
        let i = CustomItem::new(name, title, png);
        if about.is_empty() { i } else { i.description(about) }
    };
    c = c
        // For them.
        .item(item("animal_treat", "Animal Treat", pic!("treat"), "Liked by all wild animals.\nCounts double toward taming."))
        .item(item("grooming_brush", "Grooming Brush", pic!("brush"), "Use on a friendly animal to gather\nfur, feathers, or quills.").tool(ToolSpec::new(ToolKind::Shovel, ToolTier::Wood).durability(160).attack_damage(1.0)))
        .item(item("whistle", "Animal Whistle", pic!("whistle"), "Calls nearby tamed animals to follow.\nSneak and use to order them to stay.").max_stack(1))
        .item(item("basket", "Carrying Basket", pic!("basket"), "Use on a small tamed animal\nto pick it up and carry it.").max_stack(16))
        .item(item("full_basket", "Occupied Basket", pic!("basket_full"), "Use on the ground to release the animal inside.").max_stack(1))
        .item(item("field_notes", "Field Notes", pic!("notes"), "Records every species you encounter.\nSpot animals through a spyglass to log them.").max_stack(1))
        // From them.
        .item(item("venison", "Raw Venison", pic!("venison"), "").food(FoodSpec::new(3, 1.8)))
        .item(item("cooked_venison", "Cooked Venison", pic!("cooked_venison"), "").food(FoodSpec::new(8, 12.8)))
        .item(item("antler", "Antler", pic!("antler"), "Shed naturally by friendly stags."))
        .item(item("quill", "Quill", pic!("quill"), "Stiff and barbed. Useful for crafting arrows."))
        .item(item("soft_fur", "Soft Fur", pic!("soft_fur"), "Thick winter fur gathered with a grooming brush."))
        .item(item("plume", "Fine Plume", pic!("plume"), "A fine feather, prized for fletching and crafts."))
        .item(item("peacock_plume", "Peacock Plume", pic!("peacock_plume"), "Iridescent tail feather with an eye-like pattern."))
        .item(item("griffin_plume", "Griffin Plume", pic!("griffin_plume"), "Light as air and charged with wind.").rarity(Rarity::Rare))
        .item(item("phoenix_plume", "Phoenix Plume", pic!("phoenix_plume"), "Radiates steady warmth and never burns.").rarity(Rarity::Epic).fireproof().glint())
        .item(item("unicorn_hair", "Unicorn Hair", pic!("unicorn_hair"), "Silver-white strand prized for cleansing brews.").rarity(Rarity::Rare))
        .item(item("truffle", "Truffle", pic!("truffle"), "Earthy forest fungus rooted up by tame boars.").food(FoodSpec::new(3, 6.0)))
        .item(item("truffle_omelette", "Truffle Omelette", pic!("truffle_omelette"), "").food(FoodSpec::new(10, 16.0).effect(Effect::new("minecraft:saturation", 1, 0), 1.0)).leaves_eaten("minecraft:bowl").max_stack(16))
        .item(item("ostrich_egg", "Ostrich Egg", pic!("ostrich_egg"), "Large speckled egg, enough to yield four regular eggs.").max_stack(16))
        .item(item("venom", "Rattlesnake Venom", pic!("venom"), "Carefully milked from a friendly rattlesnake.").max_stack(16))
        .item(item("antidote", "Antidote", pic!("antidote"), "Cures Poison and Wither immediately.").max_stack(16).food(FoodSpec::new(0, 0.0).drink().always_edible()).leaves_eaten("minecraft:glass_bottle"))
        .item(
            item("clear_draught", "Draught of Clear Water", pic!("clear_draught"), "Cleanses negative effects and restores vigor.")
                .max_stack(16)
                .rarity(Rarity::Rare)
                .food(FoodSpec::new(0, 0.0).drink().always_edible().effect(Effect::new("minecraft:regeneration", 15, 1), 1.0).effect(Effect::new("minecraft:absorption", 90, 1), 1.0))
                .leaves_eaten("minecraft:glass_bottle"),
        );

    let nest = |what: &str| CustomModel::new(&format!("nest_{what}"), match what { "none" => block!("nest_bare.json"), "eggs" => block!("nest_eggs.json"), _ => block!("nest_chicks.json") }).texture("twigs", TWIGS).texture("egg", EGG).texture("chick", CHICK);
    c = ["none", "eggs", "chicks"].into_iter().fold(c, |c, w| c.model(nest(w))).block(CustomBlock::thin("nest", "Bird's Nest", TWIGS).item_texture(pic!("nest")).property("young", ["none", "eggs", "chicks"].map(|w| BlockValue::new(w).model(&format!("nest_{w}")))));

    let mix = |name: &str, from: &[&str], makes: &str, n: u8| CustomRecipe::shapeless(name, from).makes(makes, n);
    c = c
        .recipe(mix("animal_treat", &["minecraft:wheat", "minecraft:wheat_seeds", "minecraft:sweet_berries"], TREAT, 3))
        .recipe(mix("animal_treat_apple", &["minecraft:wheat", "minecraft:wheat_seeds", "minecraft:apple"], TREAT, 3))
        .recipe(CustomRecipe::shaped("grooming_brush", &["WWW", "PPP", " S "]).key('W', "#minecraft:wool").key('P', "#minecraft:planks").key('S', "minecraft:stick").makes(BRUSH, 1))
        .recipe(CustomRecipe::shaped("whistle", &["CC ", " CS"]).key('C', "minecraft:copper_ingot").key('S', "minecraft:string").makes(WHISTLE, 1))
        .recipe(CustomRecipe::shaped("basket", &["S S", "KWK", "KKK"]).key('S', "minecraft:string").key('K', "minecraft:stick").key('W', "minecraft:wheat").makes(BASKET, 1))
        .recipe(mix("field_notes", &["minecraft:book", "minecraft:feather", "minecraft:wheat_seeds"], NOTES, 1))
        .recipe(CustomRecipe::cooking("cooked_venison", "wilderkin:venison").makes("wilderkin:cooked_venison", 1).experience(0.35))
        .recipe(mix("bone_meal_from_antler", &["wilderkin:antler"], "minecraft:bone_meal", 5))
        .recipe(CustomRecipe::shaped("quill_arrows", &["Q", "S", "P"]).key('Q', "wilderkin:quill").key('S', "minecraft:stick").key('P', "wilderkin:plume").makes("minecraft:arrow", 8))
        .recipe(CustomRecipe::shaped("feathered_arrows", &["Q", "S", "P"]).key('Q', "wilderkin:quill").key('S', "minecraft:stick").key('P', "minecraft:feather").makes("minecraft:arrow", 6))
        .recipe(CustomRecipe::shaped("wool_from_fur", &["FF", "FF"]).key('F', "wilderkin:soft_fur").makes("minecraft:brown_wool", 2))
        .recipe(mix("feathers_from_plume", &["wilderkin:plume"], "minecraft:feather", 3))
        .recipe(mix("cyan_dye_from_plume", &["wilderkin:peacock_plume"], "minecraft:cyan_dye", 4))
        .recipe(mix("wind_charges", &["wilderkin:griffin_plume", "minecraft:gunpowder", "minecraft:string"], "minecraft:wind_charge", 12))
        .recipe(CustomRecipe::shaped("totem", &["EPE", "GGG", " G "]).key('E', "minecraft:emerald").key('P', "wilderkin:phoenix_plume").key('G', "minecraft:gold_ingot").makes("minecraft:totem_of_undying", 1))
        .recipe(mix("truffle_omelette", &[TRUFFLE, "minecraft:egg", "minecraft:egg", "minecraft:bowl"], "wilderkin:truffle_omelette", 1))
        .recipe(mix("eggs_from_ostrich", &["wilderkin:ostrich_egg"], "minecraft:egg", 4))
        .recipe(mix("antidote", &[VENOM, "minecraft:honey_bottle", "minecraft:glow_berries"], ANTIDOTE, 2))
        .recipe(mix("clear_draught", &["wilderkin:unicorn_hair", "minecraft:honey_bottle", "minecraft:glistering_melon_slice"], DRAUGHT, 2));
    let c = panels::content(c, ID, ICONS, &panels::looks::SKETCH);
    feats::content(c, ID, "minecraft:block/moss_block", &crate::advancements::feats())
}
