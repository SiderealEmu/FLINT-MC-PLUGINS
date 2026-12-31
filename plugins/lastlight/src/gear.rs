//! The items: what they look like, how they are made and where they are found.

use flint_plugin::prelude::*;

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png"))
    };
}

/// Every item, its name in the game and a line about it.
pub static ITEMS: &[(&str, &str, &str)] = &[
    ("raw_star", "Raw Star", "Radiant ore. Smelt into Starmetal Ingots."),
    ("star_ingot", "Starmetal Ingot", "Used to forge starmetal gear."),
    ("void_silk", "Void Silk", "Weightless fabric spun in the End."),
    ("queen_facet", "Queen's Facet", "Crystal trophy of the Shard Queen."),
    ("blank_page", "The First Blank Page", "Relic of the Nameless Keeper."),
    ("last_ember", "Last Ember", "Dying starlight recovered from Vesper."),
    ("dawnbreaker", "Dawnbreaker", "Use: call down a falling star where you're looking."),
    ("prismblade", "Prismblade", "Use: unleash a fan of crystal shards ahead."),
    ("unwriter", "Unwriter", "Use: freeze nearby enemies in place."),
    ("starfall_bow", "Starfall Bow", "Arrows detonate in bursts of starlight."),
    ("herders_crook", "Herder's Crook", "Use: pull nearby mobs toward you."),
    ("star_pick", "Starmetal Pick", "Vein-mines connected ore (sneak to mine a single block)."),
    ("starhook", "Starhook", "Use: grapple toward where you're looking."),
    ("void_feather", "Void Feather", "Keep in inventory to rescue yourself from the void once."),
    ("star_compass", "Star Compass", "Use: locate selected End landmark. Sneak-use: choose destination."),
    ("star_helmet", "Starmetal Helm", "Full set: Night Vision and automatic rescue from the void."),
    ("star_chestplate", "Starmetal Chestplate", "Full set: Night Vision and automatic rescue from the void."),
    ("star_leggings", "Starmetal Leggings", "Full set: Night Vision and automatic rescue from the void."),
    ("star_boots", "Starmetal Boots", "Full set: Night Vision and automatic rescue from the void."),
    ("raw_venison", "Raw Star Venison", "Raw venison from the End."),
    ("cooked_venison", "Star Venison", "Cooked venison with a faint shimmer."),
    ("moth_honey", "Moth Honey", "Grants Night Vision and Slow Falling."),
    ("lumen_stew", "Lumen Stew", "Warm, glowing stew."),
];

/// An item as players find it, with its line about it.
pub fn stack(name: &str, count: u8) -> ItemStack {
    let s = ItemStack::new(&format!("{}:{name}", crate::ID), count);
    match ITEMS.iter().find(|i| i.0 == name) {
        Some((_, _, about)) => s.lore(&format!("§7{about}")),
        None => s,
    }
}

fn tool(kind: ToolKind, damage: f32, speed: f32, uses: u16) -> ToolSpec {
    ToolSpec::new(kind, ToolTier::Netherite).attack_damage(damage).attack_speed(speed).durability(uses)
}

fn worn(piece: ArmourPiece) -> ArmourSpec {
    let picture: &[u8] = if matches!(piece, ArmourPiece::Leggings) { art!("worn_star_legs") } else { art!("worn_star") };
    ArmourSpec::new(piece, ArmourLook::Netherite).worn(picture)
}

pub fn items() -> Vec<CustomItem> {
    let name = |id: &str| ITEMS.iter().find(|i| i.0 == id).map_or("", |i| i.1).to_string();
    macro_rules! item {
        ($id:literal) => {
            CustomItem::new($id, &name($id), art!($id))
        };
    }
    let night = |seconds| Effect::new("minecraft:night_vision", seconds, 0);
    vec![
        item!("raw_star"),
        item!("star_ingot"),
        item!("void_silk"),
        item!("queen_facet").glint(),
        item!("blank_page").glint(),
        item!("last_ember").glint(),
        item!("dawnbreaker").tool(tool(ToolKind::Sword, 11.0, 1.6, 2800)),
        item!("prismblade").tool(tool(ToolKind::Sword, 9.0, 2.0, 2400)),
        item!("unwriter").tool(tool(ToolKind::Sword, 12.0, 1.0, 2400)),
        item!("starfall_bow").held(HeldSpec::bow().stage(0, art!("starfall_bow_1")).stage(10, art!("starfall_bow_2")).stage(18, art!("starfall_bow_3")).durability(1200)),
        item!("herders_crook").tool(tool(ToolKind::Sword, 7.0, 1.8, 2000)),
        item!("star_pick").tool(ToolSpec::new(ToolKind::Pickaxe, ToolTier::Netherite).durability(3200)),
        item!("starhook").max_stack(1),
        item!("void_feather").max_stack(16),
        item!("star_compass").max_stack(1),
        item!("star_helmet").armour(worn(ArmourPiece::Helmet)),
        item!("star_chestplate").armour(worn(ArmourPiece::Chestplate)),
        item!("star_leggings").armour(worn(ArmourPiece::Leggings)),
        item!("star_boots").armour(worn(ArmourPiece::Boots)),
        item!("raw_venison").food(FoodSpec::new(3, 1.8)),
        item!("cooked_venison").food(FoodSpec::new(9, 14.0).effect(night(20), 1.0)),
        item!("moth_honey").max_stack(16).food(FoodSpec::new(4, 3.0).always_edible().effect(night(90), 1.0).effect(Effect::new("minecraft:slow_falling", 45, 0), 1.0)),
        item!("lumen_stew").max_stack(16).food(FoodSpec::new(9, 11.0).effect(Effect::new("minecraft:regeneration", 8, 0), 1.0).effect(night(60), 1.0)),
    ]
}

pub fn recipes() -> Vec<CustomRecipe> {
    const S: &str = "lastlight:star_ingot";
    let mut all = vec![
        CustomRecipe::cooking("star_ingot", "lastlight:raw_star").makes("lastlight:star_ingot", 1),
        CustomRecipe::cooking("cooked_venison", "lastlight:raw_venison").makes("lastlight:cooked_venison", 1),
        CustomRecipe::shaped("starmetal_block", &["SSS", "SSS", "SSS"]).key('S', S).makes("lastlight:starmetal_block", 1),
        CustomRecipe::shapeless("star_ingots", &["lastlight:starmetal_block"]).makes("lastlight:star_ingot", 9),
        CustomRecipe::shapeless("gloam_planks", &["lastlight:gloam_log"]).makes("lastlight:gloam_planks", 4),
        CustomRecipe::shaped("sticks", &["P", "P"]).key('P', "lastlight:gloam_planks").makes("minecraft:stick", 4),
        CustomRecipe::shaped("crafting_table", &["PP", "PP"]).key('P', "lastlight:gloam_planks").makes("minecraft:crafting_table", 1),
        CustomRecipe::shaped("chest", &["PPP", "P P", "PPP"]).key('P', "lastlight:gloam_planks").makes("minecraft:chest", 1),
        CustomRecipe::shaped("hushstone_bricks", &["HH", "HH"]).key('H', "lastlight:hushstone").makes("lastlight:hushstone_bricks", 4),
        CustomRecipe::shaped("star_pick", &["SSS", " P ", " / "]).key('S', S).key('P', "minecraft:diamond_pickaxe").key('/', "minecraft:end_rod").makes("lastlight:star_pick", 1),
        CustomRecipe::shaped("starhook", &["  S", " V ", "V  "]).key('S', S).key('V', "lastlight:void_silk").makes("lastlight:starhook", 1),
        CustomRecipe::shaped("void_feather", &["V", "F", "P"]).key('V', "lastlight:void_silk").key('F', "minecraft:feather").key('P', "minecraft:ender_pearl").makes("lastlight:void_feather", 1),
        CustomRecipe::shaped("star_compass", &[" S ", "RCR", " S "]).key('S', S).key('R', "minecraft:end_rod").key('C', "minecraft:compass").makes("lastlight:star_compass", 1),
        CustomRecipe::shaped("starfall_bow", &[" SV", "S V", " SV"]).key('S', S).key('V', "lastlight:void_silk").makes("lastlight:starfall_bow", 1),
        CustomRecipe::shapeless("lumen_stew", &["minecraft:bowl", "lastlight:lumen_shroom", "lastlight:lumen_shroom", "minecraft:chorus_fruit"]).makes("lastlight:lumen_stew", 1),
    ];
    for (piece, rows) in [("helmet", ["SSS", "SDS"].as_slice()), ("chestplate", &["S S", "SDS", "SSS"]), ("leggings", &["SSS", "SDS", "S S"]), ("boots", &["S S", "SDS"])] {
        all.push(CustomRecipe::shaped(&format!("star_{piece}"), rows).key('S', S).key('D', &format!("minecraft:diamond_{piece}")).makes(&format!("lastlight:star_{piece}"), 1));
    }
    // Every boss's weapon can be made of what it always leaves.
    for (weapon, trophy) in [("dawnbreaker", "last_ember"), ("unwriter", "blank_page"), ("prismblade", "queen_facet")] {
        all.push(CustomRecipe::shaped(weapon, &["STS", "SBS", " S "]).key('S', S).key('T', &format!("lastlight:{trophy}")).key('B', "minecraft:diamond_sword").makes(&format!("lastlight:{weapon}"), 1));
    }
    all
}

/// What the chests hold besides the game's own things: the table, the chance, and the items
/// with their most and their weight.
static CHESTS: &[(&str, f32, &[(&str, u8, u32)])] = &[
    ("rest", 0.6, &[("void_feather", 1, 3), ("star_compass", 1, 2), ("cooked_venison", 4, 3)]),
    ("shrine", 0.6, &[("raw_star", 2, 4), ("void_feather", 1, 1)]),
    ("waylight", 0.4, &[("void_feather", 1, 2), ("raw_star", 2, 2)]),
    ("waylight_top", 1.0, &[("star_compass", 1, 2), ("starhook", 1, 1), ("raw_star", 3, 2)]),
    ("silent", 0.4, &[("raw_star", 2, 1)]),
    ("ship", 0.4, &[("void_silk", 4, 3), ("void_feather", 1, 1)]),
    ("ship_treasure", 1.0, &[("starhook", 1, 2), ("raw_star", 4, 3), ("void_feather", 2, 1)]),
    ("graveyard", 0.4, &[("raw_star", 2, 1)]),
    ("graveyard_treasure", 1.0, &[("raw_star", 5, 3), ("star_ingot", 2, 2)]),
    ("observatory", 0.5, &[("star_compass", 1, 1), ("raw_star", 2, 2)]),
    ("observatory_treasure", 1.0, &[("star_ingot", 3, 3), ("starfall_bow", 1, 1)]),
    ("garden", 0.5, &[("moth_honey", 2, 2), ("lumen_stew", 1, 1)]),
    ("rime", 0.4, &[("raw_star", 2, 1)]),
    ("rime_treasure", 1.0, &[("star_ingot", 3, 3), ("star_pick", 1, 1)]),
    ("lodge", 0.6, &[("moth_honey", 2, 2), ("cooked_venison", 4, 2), ("void_silk", 2, 1)]),
    ("archive", 0.35, &[("raw_star", 2, 2), ("star_compass", 1, 1)]),
    ("archive_treasure", 1.0, &[("star_ingot", 4, 3), ("star_helmet", 1, 1)]),
    ("court_treasure", 1.0, &[("star_ingot", 4, 3), ("star_boots", 1, 1)]),
    ("crown", 0.7, &[("raw_star", 4, 3), ("void_feather", 1, 1)]),
    ("crown_treasure", 1.0, &[("star_ingot", 5, 3), ("star_leggings", 1, 1)]),
    ("cloister", 0.8, &[("void_feather", 2, 2), ("moth_honey", 3, 2), ("starhook", 1, 1)]),
    ("vault", 0.5, &[("raw_star", 3, 1)]),
    ("vault_treasure", 1.0, &[("star_ingot", 4, 3), ("star_chestplate", 1, 1)]),
];

/// The plants of the new lands, in the chests of those who grew them.
static PLANTS: &[(&str, u8, u32)] = &[("dusk_bloom", 4, 7), ("lumen_shroom", 4, 7), ("gloam_leaves", 12, 5)];
const GARDENERS: [&str; 3] = ["garden", "lodge", "cloister"];

/// `new_end`: the places are there too.
pub fn loot(new_end: bool) -> Vec<LootChange> {
    let mut all = Vec::new();
    if new_end {
        all.extend(CHESTS.iter().map(|(table, chance, things)| {
            let pool = things.iter().fold(LootPool::new().chance(*chance), |p, (item, most, weight)| p.item(&format!("lastlight:{item}"), 1..=*most, *weight));
            let change = LootChange::table(&format!("lastlight:chests/{table}")).add(pool);
            if !GARDENERS.contains(table) {
                return change;
            }
            change.add(PLANTS.iter().fold(LootPool::new().rolls(1, 2), |p, (plant, most, weight)| p.item(&format!("lastlight:{plant}"), 1..=*most, *weight)))
        }));
    }
    // The game's own End cities know the stars too.
    all.push(LootChange::table("minecraft:chests/end_city_treasure").add(LootPool::new().chance(0.35).item("lastlight:raw_star", 1..=3, 3).item("lastlight:void_feather", 1..=1, 1)));
    all
}

/// Whether somebody wears the whole starmetal set.
pub fn full_set(worn: &[Option<ItemStack>]) -> bool {
    worn.len() == 4 && worn.iter().all(|w| w.as_ref().is_some_and(|s| ["helmet", "chestplate", "leggings", "boots"].iter().any(|p| s.id.strip_prefix("lastlight:star_") == Some(p))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn every_item_has_its_words_and_every_word_its_item() {
        assert_eq!(items().iter().map(|i| i.name.clone()).collect::<Vec<_>>(), ITEMS.iter().map(|i| i.0).collect::<Vec<_>>());
    }

    #[test]
    fn chests_name_tables_and_items_there_are() {
        let tables: Vec<&str> = FILES.iter().filter_map(|f| f.0.strip_prefix("lastlight/loot_table/chests/")?.strip_suffix(".json")).collect();
        assert_eq!(tables.len(), CHESTS.len());
        for (table, _, things) in CHESTS {
            assert!(tables.contains(table), "{table}");
            assert!(things.iter().all(|t| ITEMS.iter().any(|i| i.0 == t.0)), "{table}");
        }
        // A plugin's own things in these files stop older servers from reading any data pack.
        for (name, bytes) in FILES.iter().filter(|f| f.0.contains("/loot_table/")) {
            assert!(!String::from_utf8_lossy(bytes).contains("\"name\":\"lastlight:"), "{name}");
        }
    }

    #[test]
    fn a_set_is_four_pieces() {
        let w = |ids: [&str; 4]| ids.map(|i| Some(ItemStack::new(&format!("lastlight:{i}"), 1)));
        assert!(full_set(&w(["star_boots", "star_leggings", "star_chestplate", "star_helmet"])));
        assert!(!full_set(&w(["star_boots", "star_leggings", "star_chestplate", "star_compass"])));
        assert!(!full_set(&[]));
    }
}
