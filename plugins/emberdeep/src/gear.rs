//! The items: what they look like, how they are made and where they are found.

use flint_plugin::prelude::*;

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png"))
    };
}

/// Every item, its name in the game and a line about it.
pub static ITEMS: &[(&str, &str, &str)] = &[
    ("ember_shard", "Ember Shard", "Still warm. Used to craft Cinder gear."),
    ("rime_shard", "Rime Shard", "Never melts. Used to craft Rime gear."),
    ("ember_sigil", "Ember Sigil", "Use on the altar in a Cinder Citadel."),
    ("pale_sigil", "Pale Sigil", "Use on the altar in a Pale Reliquary."),
    ("forge_sigil", "Forge Sigil", "Use on the altar in an Ember Foundry."),
    ("cinder_heart", "Cinder Heart", "Claimed from the Cinder King."),
    ("pale_heart", "Pale Heart", "Claimed from the Pale Abbot."),
    ("molten_heart", "Molten Heart", "Claimed from the Slagbeast."),
    ("kingsbrand", "Kingsbrand", "Use: Send a wave of fire forward."),
    ("ash_reaper", "Ash Reaper", "Use: Slash and wither all nearby enemies."),
    ("abbots_crook", "Abbot's Crook", "Use: Unleash a freezing burst around you."),
    ("foundry_maul", "Foundry Maul", "Use: Slam the ground and launch enemies upward."),
    ("smelters_pick", "Smelter's Pick", "Automatically smelts mined ores and blocks."),
    ("ember_bow", "Ember Bow", "Fires explosive flame arrows."),
    ("soul_censer", "Soul Censer", "Hold to charge, release to fire a piercing soul beam."),
    ("gale_horn", "Gale Horn", "Use: Knock nearby enemies back and launch yourself upward."),
    ("wayfinder", "Wayfinder", "Use: Locate a structure. Sneak + Use: Switch target."),
    ("cinder_helmet", "Cinder Crown", "Full set: Immune to fire and lava; ignites attackers."),
    ("cinder_chestplate", "Cinder Chestplate", "Full set: Immune to fire and lava; ignites attackers."),
    ("cinder_leggings", "Cinder Leggings", "Full set: Immune to fire and lava; ignites attackers."),
    ("cinder_boots", "Cinder Boots", "Full set: Immune to fire and lava; ignites attackers."),
    ("rime_helmet", "Rime Hood", "Full set: Speed boost, freeze immunity, and chills attackers."),
    ("rime_chestplate", "Rime Chestplate", "Full set: Speed boost, freeze immunity, and chills attackers."),
    ("rime_leggings", "Rime Leggings", "Full set: Speed boost, freeze immunity, and chills attackers."),
    ("rime_boots", "Rime Boots", "Full set: Speed boost, freeze immunity, and chills attackers."),
    ("ember_fruit", "Ember Fruit", "Grants 30 seconds of Fire Resistance."),
    ("vault_stew", "Vault Stew", "Hearty mushroom stew that grants brief Regeneration."),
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

fn worn(piece: ArmourPiece, rime: bool) -> ArmourSpec {
    let legs = matches!(piece, ArmourPiece::Leggings);
    let picture: &[u8] = match (rime, legs) {
        (false, false) => art!("worn_cinder"),
        (false, true) => art!("worn_cinder_legs"),
        (true, false) => art!("worn_rime"),
        (true, true) => art!("worn_rime_legs"),
    };
    ArmourSpec::new(piece, ArmourLook::Netherite).worn(picture)
}

pub fn items() -> Vec<CustomItem> {
    let name = |id: &str| ITEMS.iter().find(|i| i.0 == id).map_or("", |i| i.1).to_string();
    macro_rules! item {
        ($id:literal) => {
            CustomItem::new($id, &name($id), art!($id))
        };
    }
    vec![
        item!("ember_shard"),
        item!("rime_shard"),
        item!("ember_sigil").max_stack(16),
        item!("pale_sigil").max_stack(16),
        item!("forge_sigil").max_stack(16),
        item!("cinder_heart").glint(),
        item!("pale_heart").glint(),
        item!("molten_heart").glint(),
        item!("kingsbrand").tool(tool(ToolKind::Sword, 9.0, 1.6, 2400)),
        item!("ash_reaper").tool(tool(ToolKind::Sword, 11.0, 1.0, 2000)),
        item!("abbots_crook").tool(tool(ToolKind::Sword, 6.0, 1.8, 1800)),
        item!("foundry_maul").tool(tool(ToolKind::Axe, 12.0, 0.8, 2400)),
        item!("smelters_pick").tool(ToolSpec::new(ToolKind::Pickaxe, ToolTier::Netherite).durability(2400)),
        item!("ember_bow").held(HeldSpec::bow().stage(0, art!("ember_bow_1")).stage(10, art!("ember_bow_2")).stage(18, art!("ember_bow_3")).durability(900)),
        item!("soul_censer").held(HeldSpec::new(HeldPose::Block).speed(0.5).durability(600)),
        item!("gale_horn").max_stack(1),
        item!("wayfinder").max_stack(1),
        item!("cinder_helmet").armour(worn(ArmourPiece::Helmet, false)),
        item!("cinder_chestplate").armour(worn(ArmourPiece::Chestplate, false)),
        item!("cinder_leggings").armour(worn(ArmourPiece::Leggings, false)),
        item!("cinder_boots").armour(worn(ArmourPiece::Boots, false)),
        item!("rime_helmet").armour(worn(ArmourPiece::Helmet, true)),
        item!("rime_chestplate").armour(worn(ArmourPiece::Chestplate, true)),
        item!("rime_leggings").armour(worn(ArmourPiece::Leggings, true)),
        item!("rime_boots").armour(worn(ArmourPiece::Boots, true)),
        item!("ember_fruit").food(FoodSpec::new(5, 6.0).always_edible().effect(Effect::new("minecraft:fire_resistance", 30, 0), 1.0)),
        item!("vault_stew").max_stack(16).food(FoodSpec::new(10, 14.0).effect(Effect::new("minecraft:regeneration", 6, 0), 1.0)),
    ]
}

pub fn recipes() -> Vec<CustomRecipe> {
    let mut all = Vec::new();
    // Each set: a diamond piece in the middle of shards, with the boss's heart for the chest.
    for (set, shard, heart) in [("cinder", "emberdeep:ember_shard", "emberdeep:cinder_heart"), ("rime", "emberdeep:rime_shard", "emberdeep:pale_heart")] {
        for (piece, rows) in [("helmet", ["SSS", "SDS"].as_slice()), ("chestplate", &["SHS", "SDS", "SSS"]), ("leggings", &["SSS", "SDS", "S S"]), ("boots", &["S S", "SDS"])] {
            let mut r = CustomRecipe::shaped(&format!("{set}_{piece}"), rows).key('S', shard).key('D', &format!("minecraft:diamond_{piece}"));
            if piece == "chestplate" {
                r = r.key('H', heart);
            }
            all.push(r.makes(&format!("emberdeep:{set}_{piece}"), 1));
        }
    }
    let shaped = CustomRecipe::shaped;
    all.extend([
        shaped("ember_sigil", &["GEG", "EBE", "GEG"]).key('G', "minecraft:gold_ingot").key('E', "emberdeep:ember_shard").key('B', "minecraft:blaze_rod").makes("emberdeep:ember_sigil", 1),
        shaped("pale_sigil", &["GRG", "RTR", "GRG"]).key('G', "minecraft:gold_ingot").key('R', "emberdeep:rime_shard").key('T', "minecraft:ghast_tear").makes("emberdeep:pale_sigil", 1),
        shaped("forge_sigil", &["CEC", "EME", "CEC"]).key('C', "minecraft:copper_block").key('E', "emberdeep:ember_shard").key('M', "minecraft:magma_cream").makes("emberdeep:forge_sigil", 1),
        shaped("kingsbrand", &[" H ", "ESE", " G "]).key('H', "emberdeep:cinder_heart").key('E', "emberdeep:ember_shard").key('S', "minecraft:diamond_sword").key('G', "minecraft:gold_block").makes("emberdeep:kingsbrand", 1),
        shaped("abbots_crook", &["RHR", " SR", "B  "]).key('H', "emberdeep:pale_heart").key('R', "emberdeep:rime_shard").key('S', "minecraft:diamond_sword").key('B', "minecraft:bone_block").makes("emberdeep:abbots_crook", 1),
        shaped("foundry_maul", &["CHC", "EAE", " E "]).key('H', "emberdeep:molten_heart").key('C', "minecraft:copper_block").key('E', "emberdeep:ember_shard").key('A', "minecraft:diamond_axe").makes("emberdeep:foundry_maul", 1),
        shaped("smelters_pick", &["EHE", "CPC", " E "]).key('H', "emberdeep:molten_heart").key('C', "minecraft:copper_ingot").key('E', "emberdeep:ember_shard").key('P', "minecraft:diamond_pickaxe").makes("emberdeep:smelters_pick", 1),
        shaped("wayfinder", &[" E ", "GCG", " R "]).key('E', "emberdeep:ember_shard").key('R', "emberdeep:rime_shard").key('G', "minecraft:gold_ingot").key('C', "minecraft:compass").makes("emberdeep:wayfinder", 1),
        CustomRecipe::shapeless("vault_stew", &["minecraft:bowl", "minecraft:red_mushroom", "minecraft:brown_mushroom", "minecraft:cooked_porkchop"]).makes("emberdeep:vault_stew", 1),
    ]);
    all
}

/// What the chests of the buildings hold besides the game's own things: the table, the chance,
/// and the items with their most and their weight.
static CHESTS: &[(&str, f32, &[(&str, u8, u32)])] = &[
    ("citadel", 0.5, &[("ember_shard", 3, 8), ("ember_sigil", 1, 3)]),
    ("citadel_arms", 0.35, &[("ember_shard", 2, 8), ("ember_bow", 1, 2), ("ash_reaper", 1, 1)]),
    ("citadel_treasure", 1.0, &[("ember_sigil", 1, 5), ("ember_shard", 6, 4), ("ember_bow", 1, 2)]),
    ("pantry", 0.4, &[("ember_fruit", 3, 3), ("vault_stew", 1, 2)]),
    ("reliquary", 0.5, &[("rime_shard", 3, 8), ("pale_sigil", 1, 3)]),
    ("reliquary_books", 0.3, &[("pale_sigil", 1, 2), ("rime_shard", 2, 3)]),
    ("reliquary_treasure", 1.0, &[("soul_censer", 1, 3), ("rime_shard", 6, 4), ("pale_sigil", 1, 3)]),
    ("foundry", 0.5, &[("ember_shard", 3, 8), ("forge_sigil", 1, 3)]),
    ("foundry_treasure", 1.0, &[("forge_sigil", 1, 4), ("ember_shard", 6, 4), ("smelters_pick", 1, 1)]),
    ("observatory", 0.5, &[("wayfinder", 1, 2), ("rime_shard", 3, 4)]),
    ("barrow", 0.4, &[("ash_reaper", 1, 1), ("ember_shard", 3, 4)]),
    ("tower", 0.2, &[("wayfinder", 1, 1), ("ember_shard", 2, 2)]),
    ("tower_top", 0.6, &[("gale_horn", 1, 1), ("rime_shard", 3, 2)]),
    ("shrine", 0.6, &[("ember_fruit", 4, 4), ("gale_horn", 1, 1)]),
    ("hut", 0.4, &[("vault_stew", 2, 1), ("ember_fruit", 2, 1)]),
    ("camp", 0.25, &[("ember_shard", 2, 3), ("ember_fruit", 2, 2)]),
    ("ruin", 0.3, &[("ember_shard", 2, 4), ("ember_sigil", 1, 1)]),
    ("lanternhold", 0.3, &[("ember_fruit", 2, 2), ("vault_stew", 1, 2)]),
    ("hushed_camp", 0.4, &[("rime_shard", 3, 4), ("pale_sigil", 1, 1)]),
    ("hushed_shrine", 1.0, &[("rime_shard", 8, 4), ("pale_sigil", 1, 3), ("soul_censer", 1, 1)]),
    ("lost_caravan", 0.4, &[("wayfinder", 1, 1), ("ember_fruit", 3, 3), ("ember_shard", 3, 3)]),
];

/// What the traders of Lanternhold and the road sell beside the game's own things: how a trader
/// is tagged, then the item, how many, and the price in emeralds.
pub static TRADERS: &[(&str, &[(&str, u8, u8)])] = &[
    ("emberdeep_smith", &[("ember_shard", 2, 5), ("rime_shard", 2, 5), ("forge_sigil", 1, 18), ("smelters_pick", 1, 48)]),
    ("emberdeep_wayfarer", &[("ember_fruit", 2, 3), ("vault_stew", 1, 4), ("wayfinder", 1, 20), ("gale_horn", 1, 40)]),
];

pub fn loot() -> Vec<LootChange> {
    let mut all: Vec<LootChange> = CHESTS
        .iter()
        .map(|(table, chance, things)| {
            let pool = things.iter().fold(LootPool::new().chance(*chance), |p, (item, most, weight)| p.item(&format!("emberdeep:{item}"), 1..=*most, *weight));
            LootChange::table(&format!("emberdeep:chests/{table}")).add(pool)
        })
        .collect();
    // The game's own Nether buildings know the shards too.
    for table in ["minecraft:chests/nether_bridge", "minecraft:chests/bastion_treasure", "minecraft:chests/bastion_other"] {
        all.push(LootChange::table(table).add(LootPool::new().chance(0.3).item("emberdeep:ember_shard", 1..=3, 1)));
    }
    all
}

/// What a dug item is once it went through the fire.
pub fn smelted(id: &str) -> Option<&'static str> {
    Some(match id.strip_prefix("minecraft:")? {
        "raw_iron" => "minecraft:iron_ingot",
        "raw_gold" => "minecraft:gold_ingot",
        "raw_copper" => "minecraft:copper_ingot",
        "ancient_debris" => "minecraft:netherite_scrap",
        "cobblestone" => "minecraft:stone",
        "sand" | "red_sand" => "minecraft:glass",
        "clay_ball" => "minecraft:brick",
        _ => return None,
    })
}

/// The whole set somebody wears, if they do: `cinder` or `rime`.
pub fn full_set(worn: &[Option<ItemStack>]) -> Option<&'static str> {
    ["cinder", "rime"].into_iter().find(|set| {
        worn.len() == 4 && worn.iter().all(|w| w.as_ref().is_some_and(|s| s.id.strip_prefix("emberdeep:").is_some_and(|n| n.starts_with(set) && !n.ends_with("_heart"))))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn every_item_has_its_words_and_every_word_its_item() {
        let made: Vec<String> = items().iter().map(|i| i.name.clone()).collect();
        assert_eq!(made, ITEMS.iter().map(|i| i.0).collect::<Vec<_>>());
    }

    #[test]
    fn chests_name_tables_and_items_there_are() {
        for (table, _, things) in CHESTS {
            assert!(FILES.iter().any(|(f, _)| *f == format!("emberdeep/loot_table/chests/{table}.json")), "{table}");
            assert!(things.iter().all(|t| ITEMS.iter().any(|i| i.0 == t.0)), "{table}");
        }
        for (trader, goods) in TRADERS {
            assert!(goods.iter().all(|g| ITEMS.iter().any(|i| i.0 == g.0) && g.1 > 0 && (1..=64).contains(&g.2)), "{trader}");
        }
    }

    #[test]
    fn a_set_is_four_pieces_of_a_kind() {
        let w = |ids: [&str; 4]| ids.map(|i| Some(ItemStack::new(&format!("emberdeep:{i}"), 1)));
        assert_eq!(full_set(&w(["rime_boots", "rime_leggings", "rime_chestplate", "rime_helmet"])), Some("rime"));
        assert_eq!(full_set(&w(["rime_boots", "cinder_leggings", "rime_chestplate", "rime_helmet"])), None);
        assert_eq!(full_set(&[]), None);
    }
}
