//! Items and blocks: what they look like, how they are made and where they are found. What they
//! do is in `dive`.

use flint_plugin::prelude::*;

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png"))
    };
}

/// Every item, its name in the game and a line about it.
pub static ITEMS: &[(&str, &str, &str)] = &[
    ("pearl", "Pearl", "From oysters. The Sea Market takes them as money."),
    ("black_pearl", "Black Pearl", "One oyster in a hundred."),
    ("shark_tooth", "Shark Tooth", "It had hundreds more."),
    ("volt_gland", "Volt Gland", "Still tingles."),
    ("angler_light", "Angler's Light", "It glows on without the fish."),
    ("jelly", "Jelly", "Whales are fond of it."),
    ("raw_abyssal", "Raw Abyssal Ore", "From under the deepest water. Smelt it."),
    ("abyssal_ingot", "Abyssal Ingot", "Metal that never felt the sun."),
    ("ambergris", "Ambergris", "A whale's thank-you. Worth a fortune at the Sea Market."),
    ("oyster", "Oyster", "Open it with care, or put it on the fire."),
    ("grilled_oyster", "Grilled Oyster", "Lets you breathe under water for a little while."),
    ("crab_leg", "Crab Leg", "Better cooked."),
    ("cooked_crab_leg", "Cooked Crab Leg", "Worth the pinch."),
    ("chowder", "Sea Chowder", "Breathe under water and see in the dark, for three minutes."),
    ("kraken_eye", "Eye of the Kraken", "It has seen the bottom."),
    ("empress_crown", "Crown of the Empress", "Heavier than it looks."),
    ("tooth_blade", "Toothblade", "Whoever it cuts goes on bleeding."),
    ("volt_spear", "Volt Spear", "Use: lightning jumps from one to the next. Farther in water."),
    ("harpoon", "Harpoon", "For the harpoon gun."),
    ("harpoon_gun", "Harpoon Gun", "Shoots straight under water, and pulls in what it hits."),
    ("depth_charge", "Depth Charge", "Throw it. It breaks no blocks."),
    ("sea_scooter", "Sea Scooter", "Hold use under water: it pulls you where you look."),
    ("sonar", "Sonar", "Use: what is near, and which way to a place. Sneak and use: choose the place."),
    ("bottle_note", "Message in a Bottle", "Somebody wrote down where something lies. Use it to read."),
    ("maw_lash", "Maw Lash", "Use: drags what is before you to you."),
    ("moon_sceptre", "Moon Sceptre", "Use: a tide that throws foes back and heals you."),
    ("diving_helmet", "Diving Helmet", "Three minutes of air. Fill it above the water or at an air bell."),
    ("diving_suit", "Diving Suit", "Twice the air. Full set: dig and see under water."),
    ("diving_leggings", "Diving Trousers", "Full set: dig and see under water."),
    ("diving_flippers", "Flippers", "Swim faster."),
    ("abyssal_helmet", "Abyssal Helmet", "All the air you want, and glass nearly all round."),
    ("abyssal_suit", "Abyssal Suit", "Full set: dig and see under water, and nothing down there stings."),
    ("abyssal_leggings", "Abyssal Trousers", "Full set: dig and see under water, and nothing down there stings."),
    ("abyssal_flippers", "Abyssal Flippers", "Swim much faster."),
];

/// The blocks, with their names and the item each leaves (none: itself).
pub static BLOCKS: &[(&str, &str)] =
    &[("abyssal_ore", "Abyssal Ore"), ("abyssal_block", "Block of Abyssal Metal"), ("jelly_lamp", "Jelly Lamp"), ("pearl_block", "Block of Pearl"), ("oyster_bed", "Oyster Bed"), ("air_bell", "Air Bell")];

/// An item as players find it, with its line about it.
pub fn stack(name: &str, count: u8) -> ItemStack {
    let s = ItemStack::new(&format!("{}:{name}", crate::ID), count);
    match ITEMS.iter().find(|i| i.0 == name) {
        Some((_, _, about)) => s.lore(&format!("§7{about}")),
        None => s,
    }
}

fn tool(kind: ToolKind, tier: ToolTier, damage: f32, speed: f32, uses: u16) -> ToolSpec {
    ToolSpec::new(kind, tier).attack_damage(damage).attack_speed(speed).durability(uses)
}

/// The diving gear is worth what iron is; the abyssal set a little more than diamond.
fn worn(piece: ArmourPiece, abyssal: bool) -> ArmourSpec {
    let legs = matches!(piece, ArmourPiece::Leggings);
    let picture: &[u8] = match (abyssal, legs) {
        (false, false) => art!("worn_diving"),
        (false, true) => art!("worn_diving_legs"),
        (true, false) => art!("worn_abyssal"),
        (true, true) => art!("worn_abyssal_legs"),
    };
    let spec = ArmourSpec::new(piece, if abyssal { ArmourLook::Diamond } else { ArmourLook::Iron }).worn(picture);
    // Through the better helmet one sees nearly all; the other has a small round window.
    let spec = match piece {
        ArmourPiece::Helmet => spec.view(if abyssal { art!("view_abyssal") } else { art!("view_copper") }),
        _ => spec,
    };
    if abyssal { spec.toughness(2.5).knockback_resistance(0.05) } else { spec }
}

pub fn items() -> Vec<CustomItem> {
    let name = |id: &str| ITEMS.iter().find(|i| i.0 == id).map_or("", |i| i.1).to_string();
    macro_rules! item {
        ($id:literal) => {
            CustomItem::new($id, &name($id), art!($id))
        };
    }
    macro_rules! set {
        ($all:ident, $abyssal:literal, $metal:literal, $($id:literal $piece:ident),*) => {
            $($all.push(item!($id).armour(worn(ArmourPiece::$piece, $abyssal)).repaired_by(&[$metal]));)*
        };
    }
    let breath = |seconds| Effect::new("minecraft:water_breathing", seconds, 0);
    let mut all = Vec::new();
    set!(all, false, "minecraft:copper_ingot", "diving_helmet" Helmet, "diving_suit" Chestplate, "diving_leggings" Leggings, "diving_flippers" Boots);
    set!(all, true, "fathoms:abyssal_ingot", "abyssal_helmet" Helmet, "abyssal_suit" Chestplate, "abyssal_leggings" Leggings, "abyssal_flippers" Boots);
    all.extend([
        item!("sea_scooter").held(HeldSpec::new(HeldPose::Crossbow).speed(1.0).durability(900)).repaired_by(&["minecraft:copper_ingot"]),
        item!("sonar").max_stack(1),
        item!("harpoon_gun").held(HeldSpec::new(HeldPose::Crossbow).speed(0.8).durability(500)).repaired_by(&["minecraft:copper_ingot"]),
        item!("harpoon").max_stack(16).handheld(),
        item!("depth_charge").max_stack(16),
        item!("tooth_blade").tool(tool(ToolKind::Sword, ToolTier::Iron, 7.0, 1.7, 700)).repaired_by(&["fathoms:shark_tooth"]),
        item!("volt_spear").tool(tool(ToolKind::Sword, ToolTier::Diamond, 7.0, 1.4, 1400)).repaired_by(&["fathoms:abyssal_ingot"]),
        item!("maw_lash").tool(tool(ToolKind::Sword, ToolTier::Netherite, 9.0, 1.6, 2200)).repaired_by(&["fathoms:abyssal_ingot"]),
        item!("moon_sceptre").tool(tool(ToolKind::Sword, ToolTier::Netherite, 8.0, 1.8, 2200)).repaired_by(&["fathoms:abyssal_ingot"]),
        item!("bottle_note").max_stack(16),
        item!("pearl"),
        item!("black_pearl"),
        item!("ambergris"),
        item!("shark_tooth"),
        item!("volt_gland"),
        item!("angler_light"),
        item!("jelly"),
        item!("raw_abyssal"),
        item!("abyssal_ingot"),
        item!("kraken_eye").glint(),
        item!("empress_crown").glint(),
        item!("oyster").food(FoodSpec::new(2, 0.3).effect(Effect::new("minecraft:hunger", 15, 0), 0.3)),
        item!("grilled_oyster").food(FoodSpec::new(6, 0.7).effect(breath(45), 1.0)),
        item!("crab_leg").food(FoodSpec::new(2, 0.2)),
        item!("cooked_crab_leg").food(FoodSpec::new(7, 0.8)),
        item!("chowder").max_stack(1).food(FoodSpec::new(10, 1.0).always_edible().effect(breath(180), 1.0).effect(Effect::new("minecraft:night_vision", 180, 0), 1.0)),
    ]);
    all
}

pub fn blocks() -> Vec<CustomBlock> {
    let name = |id: &str| BLOCKS.iter().find(|i| i.0 == id).map_or("", |i| i.1).to_string();
    macro_rules! block {
        ($id:literal) => {
            CustomBlock::new($id, &name($id), art!($id))
        };
    }
    vec![
        block!("abyssal_ore").material(BlockMaterial::Stone).hardness(4.5).blast_resistance(3.0).needs(ToolLevel::Iron).drops("fathoms:raw_abyssal", 1, 2),
        block!("abyssal_block").material(BlockMaterial::Metal).hardness(6.0).blast_resistance(30.0).needs(ToolLevel::Iron),
        block!("jelly_lamp").material(BlockMaterial::Wool).fireproof().hardness(0.4).light(15),
        block!("pearl_block").material(BlockMaterial::Stone).hardness(1.5).light(6),
        // What a bed holds besides oysters is up to luck (`dive`).
        block!("oyster_bed").texture_sides(art!("oyster_bed_side")).material(BlockMaterial::Dirt).hardness(0.8).drops("fathoms:oyster", 1, 3),
        block!("air_bell").top(art!("air_bell_top")).bottom(art!("air_bell_top")).material(BlockMaterial::Metal).hardness(2.0).light(9),
    ]
}

/// A block whose top is its picture, and whose sides have another.
trait Sides {
    fn texture_sides(self, sides: &[u8]) -> Self;
}

impl Sides for CustomBlock {
    fn texture_sides(mut self, sides: &[u8]) -> CustomBlock {
        let top = std::mem::replace(&mut self.texture, sides.to_vec());
        self.bottom(sides).top(&top)
    }
}

pub fn recipes() -> Vec<CustomRecipe> {
    const C: &str = "minecraft:copper_ingot";
    const A: &str = "fathoms:abyssal_ingot";
    let shaped = |name: &str, rows: &[&str], keys: &[(char, &str)], count: u8| {
        let r = keys.iter().fold(CustomRecipe::shaped(name, rows), |r, (k, i)| r.key(*k, i));
        r.makes(&format!("fathoms:{name}"), count)
    };
    let mut all = vec![
        shaped("diving_helmet", &["CCC", "CGC", "L L"], &[('C', C), ('G', "minecraft:glass_pane"), ('L', "minecraft:leather")], 1),
        shaped("diving_suit", &["L L", "LCL", "LLL"], &[('C', "minecraft:copper_block"), ('L', "minecraft:leather")], 1),
        shaped("diving_leggings", &["LLL", "C C", "L L"], &[('C', C), ('L', "minecraft:leather")], 1),
        shaped("diving_flippers", &["K K", "L L"], &[('K', "minecraft:dried_kelp_block"), ('L', "minecraft:leather")], 1),
        shaped("sea_scooter", &["CGC", "CRC", " I "], &[('C', C), ('G', "minecraft:glass_pane"), ('R', "minecraft:redstone_block"), ('I', "minecraft:iron_ingot")], 1),
        shaped("sonar", &[" C ", "CEC", " R "], &[('C', C), ('E', "minecraft:compass"), ('R', "minecraft:prismarine_crystals")], 1),
        shaped("harpoon_gun", &["  I", "CC ", "SC "], &[('C', C), ('I', "minecraft:tripwire_hook"), ('S', "minecraft:stick")], 1),
        shaped("harpoon", &["I", "S", "F"], &[('I', "minecraft:iron_ingot"), ('S', "minecraft:stick"), ('F', "minecraft:string")], 4),
        shaped("depth_charge", &[" F ", "CTC", " C "], &[('F', "minecraft:string"), ('C', "minecraft:iron_nugget"), ('T', "minecraft:gunpowder")], 2),
        shaped("air_bell", &["CCC", "CPC", "C C"], &[('C', C), ('P', "fathoms:pearl")], 1),
        shaped("tooth_blade", &["TIT", "TIT", " S "], &[('T', "fathoms:shark_tooth"), ('I', "minecraft:iron_ingot"), ('S', "minecraft:stick")], 1),
        shaped("volt_spear", &["  V", " A ", "S  "], &[('V', "fathoms:volt_gland"), ('A', A), ('S', "minecraft:stick")], 1),
        // What the bosses always leave makes their weapons, too.
        shaped("maw_lash", &["AEA", "JAJ", " B "], &[('A', A), ('E', "fathoms:kraken_eye"), ('J', "fathoms:shark_tooth"), ('B', "minecraft:bone")], 1),
        shaped("moon_sceptre", &["PEP", "BAB", " A "], &[('A', A), ('E', "fathoms:empress_crown"), ('P', "fathoms:pearl"), ('B', "fathoms:black_pearl")], 1),
        shaped("abyssal_block", &["AAA", "AAA", "AAA"], &[('A', A)], 1),
        shaped("jelly_lamp", &["JJJ", "JLJ", "JJJ"], &[('J', "fathoms:jelly"), ('L', "minecraft:glowstone")], 2),
        CustomRecipe::shaped("angler_lamp", &["JJJ", "JLJ", "JJJ"]).key('J', "fathoms:jelly").key('L', "fathoms:angler_light").makes("fathoms:jelly_lamp", 4),
        shaped("pearl_block", &["PP", "PP"], &[('P', "fathoms:pearl")], 1),
        CustomRecipe::shapeless("pearls_from_block", &["fathoms:pearl_block"]).makes("fathoms:pearl", 4),
        CustomRecipe::shapeless("ingots_from_block", &["fathoms:abyssal_block"]).makes("fathoms:abyssal_ingot", 9),
        CustomRecipe::shapeless("chowder", &["minecraft:bowl", "fathoms:oyster", "fathoms:crab_leg", "minecraft:kelp", "minecraft:potato"]).makes("fathoms:chowder", 1),
        CustomRecipe::cooking("abyssal_ingot", "fathoms:raw_abyssal").stations(&[CookingStation::Furnace, CookingStation::BlastFurnace]).experience(1.0).makes("fathoms:abyssal_ingot", 1),
        CustomRecipe::cooking("abyssal_ingot_from_ore", "fathoms:abyssal_ore").stations(&[CookingStation::Furnace, CookingStation::BlastFurnace]).experience(1.0).makes("fathoms:abyssal_ingot", 1),
        CustomRecipe::cooking("grilled_oyster", "fathoms:oyster").stations(&[CookingStation::Furnace, CookingStation::Smoker, CookingStation::Campfire]).experience(0.35).makes("fathoms:grilled_oyster", 1),
        CustomRecipe::cooking("cooked_crab_leg", "fathoms:crab_leg").stations(&[CookingStation::Furnace, CookingStation::Smoker, CookingStation::Campfire]).experience(0.35).makes("fathoms:cooked_crab_leg", 1),
    ];
    for piece in ["helmet", "suit", "leggings", "flippers"] {
        all.push(shaped(&format!("abyssal_{piece}"), &["AAA", "ADA", " A "], &[('A', A), ('D', &format!("fathoms:diving_{piece}"))], 1));
    }
    all
}

/// What lies in the ground: ore under the deep sea, oysters where it is shallow.
pub fn land() -> Vec<LandAddition> {
    let deep = ["#fathoms:deep_sea"];
    vec![
        LandAddition::ore("abyssal_ore").replaces("#minecraft:stone_ore_replaceables", "fathoms:abyssal_ore").replaces("#minecraft:deepslate_ore_replaceables", "fathoms:abyssal_ore").biomes(&deep).heights(-50, 20).veins(7.0).size(6),
        LandAddition::ore("oysters").replaces("minecraft:sand", "fathoms:oyster_bed").biomes(&["#minecraft:is_ocean"]).heights(34, 60).veins(9.0).size(9),
        LandAddition::ore("pearl_oysters").replaces("minecraft:sand", "fathoms:oyster_bed").biomes(&["fathoms:pearl_shoals"]).heights(34, 60).veins(40.0).size(12),
    ]
}

/// What the chests hold besides the game's own things: the table, the chance, and the items
/// with their most and their weight.
static CHESTS: &[(&str, f32, &[(&str, u8, u32)])] = &[
    ("flotsam", 0.5, &[("bottle_note", 1, 3), ("harpoon", 4, 3), ("jelly", 3, 2)]),
    ("amphora", 0.4, &[("pearl", 2, 5), ("bottle_note", 1, 2), ("black_pearl", 1, 1)]),
    ("shrine", 0.6, &[("pearl", 3, 5), ("bottle_note", 1, 2)]),
    ("bathysphere", 1.0, &[("diving_helmet", 1, 2), ("diving_flippers", 1, 3), ("harpoon", 6, 4), ("sonar", 1, 2)]),
    ("drowned_village", 0.6, &[("pearl", 3, 4), ("bottle_note", 1, 2), ("harpoon", 5, 3)]),
    ("whale", 0.8, &[("ambergris", 1, 1), ("shark_tooth", 4, 3), ("pearl", 3, 2)]),
    ("wreck", 0.8, &[("depth_charge", 6, 4), ("harpoon", 8, 4), ("sea_scooter", 1, 1), ("abyssal_ingot", 2, 2)]),
    ("station", 0.7, &[("abyssal_ingot", 2, 4), ("depth_charge", 4, 3), ("diving_suit", 1, 2), ("diving_leggings", 1, 2), ("raw_abyssal", 4, 3)]),
    ("station_treasure", 1.0, &[("abyssal_ingot", 5, 3), ("sea_scooter", 1, 2), ("sonar", 1, 1)]),
    ("maw", 0.8, &[("shark_tooth", 5, 3), ("raw_abyssal", 5, 3), ("black_pearl", 1, 1)]),
    ("city", 0.7, &[("pearl", 5, 5), ("abyssal_ingot", 2, 2), ("bottle_note", 1, 1)]),
    ("city_treasure", 1.0, &[("black_pearl", 2, 3), ("abyssal_ingot", 5, 3), ("volt_gland", 2, 1)]),
];

pub fn loot() -> Vec<LootChange> {
    CHESTS
        .iter()
        .map(|(table, chance, things)| {
            let pool = things.iter().fold(LootPool::new().chance(*chance), |p, (item, most, weight)| p.item(&format!("fathoms:{item}"), 1..=*most, *weight));
            LootChange::table(&format!("fathoms:chests/{table}")).add(pool)
        })
        .chain([
            // Now and then the sea gives one of its own to a fisher.
            LootChange::table("minecraft:gameplay/fishing/treasure").add(LootPool::new().chance(0.25).item("fathoms:bottle_note", 1..=1, 3).item("fathoms:pearl", 1..=2, 3)),
            LootChange::table("minecraft:chests/shipwreck_treasure").add(LootPool::new().chance(0.5).item("fathoms:pearl", 1..=4, 4).item("fathoms:diving_helmet", 1..=1, 1).item("fathoms:bottle_note", 1..=1, 2)),
        ])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn every_item_has_its_words_and_every_word_its_item() {
        let mut made: Vec<String> = items().iter().map(|i| i.name.clone()).collect();
        let mut told: Vec<&str> = ITEMS.iter().map(|i| i.0).collect();
        made.sort();
        told.sort();
        assert_eq!(made, told);
        let made: Vec<String> = blocks().iter().map(|b| b.name.clone()).collect();
        assert_eq!(made, BLOCKS.iter().map(|b| b.0).collect::<Vec<_>>());
    }

    #[test]
    fn chests_name_tables_and_items_there_are() {
        for (table, _, things) in CHESTS {
            assert!(FILES.iter().any(|(f, _)| *f == format!("fathoms/loot_table/chests/{table}.json")), "{table}");
            assert!(things.iter().all(|t| ITEMS.iter().any(|i| i.0 == t.0)), "{table}");
        }
    }

    #[test]
    fn recipes_use_what_there_is() {
        let known = |id: &str| id.strip_prefix("fathoms:").is_none_or(|own| ITEMS.iter().any(|i| i.0 == own) || BLOCKS.iter().any(|b| b.0 == own));
        let mut names = std::collections::HashSet::new();
        for r in recipes() {
            assert!(known(&r.output), "{}", r.output);
            assert!(names.insert(r.name.clone()), "{} twice", r.name);
        }
    }
}
