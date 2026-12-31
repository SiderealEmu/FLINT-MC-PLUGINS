//! The items: what they look like, how they are made and where they are found.

use flint_plugin::prelude::*;

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png"))
    };
}

/// Every item, its name in the game and a line about it.
pub static ITEMS: &[(&str, &str, &str)] = &[
    ("relic_fragment", "Relic Fragment", "Dropped by champions or found in deep chests. Used to forge relic gear."),
    ("warden_core", "Warden's Core", "Core of the Stone Warden."),
    ("watcher_eye", "Watcher's Eye", "Trophy of the Black Monolith's Watcher."),
    ("sun_heart", "Sun Heart", "Core of the Sun Devourer."),
    ("frozen_tear", "Frozen Tear", "Relic of the Winter Queen."),
    ("heartwood", "Heartwood", "Ancient core of the Rootmother."),
    ("storm_core", "Storm Core", "Charged heart of Skyhold."),
    ("buried_crown", "Buried Crown", "Crown of the King Below."),
    ("tide_pearl", "Tide Pearl", "Resonant pearl of the Sunken Cathedral."),
    ("laurel", "Laurel", "Champion's wreath of the Grand Colosseum."),
    ("stonefist", "Stonefist", "Use: slam the ground to launch nearby foes."),
    ("hollow_edge", "Hollow Edge", "Use: blink forward to where you're looking."),
    ("sunlance", "Sunlance", "Use: fire a searing beam of sunlight."),
    ("frostfang", "Frostfang", "Use: send a wave of ice that freezes enemies in place."),
    ("thornwhip", "Thornwhip", "Use: snare nearby enemies with creeping roots."),
    ("stormcaller", "Stormcaller", "Use: call down lightning where you're looking."),
    ("kings_pick", "King's Pick", "Mines a 3x3 area (sneak to mine a single block)."),
    ("tidecaller", "Tidecaller", "Use: unleash a knockback wave. Passive: Water Breathing while held."),
    ("gladius", "Gladius", "Use: dash forward and slash through enemies."),
    ("pathfinder", "Pathfinder", "Use: locate selected landmark. Sneak-use: choose destination."),
    ("feather_charm", "Feather Charm", "Use: leap into the air with Slow Falling."),
    ("delvers_lamp", "Delver's Lamp", "Use: grant Night Vision and reveal nearby mobs."),
    ("relic_helmet", "Relic Helm", "Full set: Resistance, knockback resistance, and reduced fall damage."),
    ("relic_chestplate", "Relic Chestplate", "Full set: Resistance, knockback resistance, and reduced fall damage."),
    ("relic_leggings", "Relic Leggings", "Full set: Resistance, knockback resistance, and reduced fall damage."),
    ("relic_boots", "Relic Boots", "Full set: Resistance, knockback resistance, and reduced fall damage."),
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
    let picture: &[u8] = if matches!(piece, ArmourPiece::Leggings) { art!("worn_relic_legs") } else { art!("worn_relic") };
    ArmourSpec::new(piece, ArmourLook::Netherite).knockback_resistance(0.2).worn(picture)
}

pub fn items() -> Vec<CustomItem> {
    let name = |id: &str| ITEMS.iter().find(|i| i.0 == id).map_or("", |i| i.1).to_string();
    macro_rules! item {
        ($id:literal) => {
            CustomItem::new($id, &name($id), art!($id))
        };
    }
    vec![
        item!("relic_fragment"),
        item!("warden_core").glint(),
        item!("watcher_eye").glint(),
        item!("sun_heart").glint(),
        item!("frozen_tear").glint(),
        item!("heartwood").glint(),
        item!("storm_core").glint(),
        item!("buried_crown").glint(),
        item!("tide_pearl").glint(),
        item!("laurel").glint(),
        item!("stonefist").tool(tool(ToolKind::Axe, 12.0, 0.8, 2400)),
        item!("hollow_edge").tool(tool(ToolKind::Sword, 9.0, 1.6, 2200)),
        item!("sunlance").tool(tool(ToolKind::Sword, 9.0, 1.4, 2200)),
        item!("frostfang").tool(tool(ToolKind::Sword, 8.0, 1.9, 2200)),
        item!("thornwhip").tool(tool(ToolKind::Sword, 7.0, 2.1, 2000)),
        item!("stormcaller").tool(tool(ToolKind::Sword, 8.0, 1.6, 2000)),
        item!("kings_pick").tool(ToolSpec::new(ToolKind::Pickaxe, ToolTier::Netherite).durability(4000)),
        item!("tidecaller").tool(tool(ToolKind::Sword, 9.5, 1.2, 2200)),
        item!("gladius").tool(tool(ToolKind::Sword, 10.0, 1.7, 2400)),
        item!("pathfinder").max_stack(1),
        item!("feather_charm").max_stack(1),
        item!("delvers_lamp").max_stack(1),
        item!("relic_helmet").armour(worn(ArmourPiece::Helmet)),
        item!("relic_chestplate").armour(worn(ArmourPiece::Chestplate)),
        item!("relic_leggings").armour(worn(ArmourPiece::Leggings)),
        item!("relic_boots").armour(worn(ArmourPiece::Boots)),
    ]
}

pub fn recipes() -> Vec<CustomRecipe> {
    const F: &str = "landmarks:relic_fragment";
    let mut all = Vec::new();
    for (piece, rows) in [("helmet", ["FFF", "FDF"].as_slice()), ("chestplate", &["F F", "FDF", "FFF"]), ("leggings", &["FFF", "FDF", "F F"]), ("boots", &["F F", "FDF"])] {
        all.push(CustomRecipe::shaped(&format!("relic_{piece}"), rows).key('F', F).key('D', &format!("minecraft:diamond_{piece}")).makes(&format!("landmarks:relic_{piece}"), 1));
    }
    // Every boss's weapon can be made of what it always leaves.
    for (weapon, trophy, base) in [
        ("stonefist", "warden_core", "axe"),
        ("hollow_edge", "watcher_eye", "sword"),
        ("sunlance", "sun_heart", "sword"),
        ("frostfang", "frozen_tear", "sword"),
        ("thornwhip", "heartwood", "sword"),
        ("stormcaller", "storm_core", "sword"),
        ("kings_pick", "buried_crown", "pickaxe"),
        ("tidecaller", "tide_pearl", "sword"),
        ("gladius", "laurel", "sword"),
    ] {
        all.push(
            CustomRecipe::shaped(weapon, &["FTF", "FBF", " F "]).key('F', F).key('T', &format!("landmarks:{trophy}")).key('B', &format!("minecraft:diamond_{base}")).makes(&format!("landmarks:{weapon}"), 1),
        );
    }
    all.push(CustomRecipe::shaped("pathfinder", &[" F ", "GCG", " F "]).key('F', F).key('G', "minecraft:copper_ingot").key('C', "minecraft:compass").makes("landmarks:pathfinder", 1));
    all
}

/// What the chests hold besides the game's own things: the table, the chance, and the items
/// with their most and their weight.
static CHESTS: &[(&str, f32, &[(&str, u8, u32)])] = &[
    ("bandits", 0.15, &[("pathfinder", 1, 1), ("relic_fragment", 1, 2)]),
    ("shrine", 0.2, &[("relic_fragment", 1, 1)]),
    ("tower", 0.15, &[("pathfinder", 1, 2), ("relic_fragment", 1, 3)]),
    ("castle_treasure", 0.8, &[("relic_fragment", 3, 5), ("delvers_lamp", 1, 1)]),
    ("crypt_treasure", 0.7, &[("relic_fragment", 3, 5), ("delvers_lamp", 1, 1)]),
    ("mage_treasure", 0.8, &[("relic_fragment", 3, 4), ("pathfinder", 1, 2), ("feather_charm", 1, 1)]),
    ("bandit_hoard", 0.7, &[("relic_fragment", 3, 5), ("pathfinder", 1, 2)]),
    ("pagoda_treasure", 0.8, &[("relic_fragment", 3, 5), ("feather_charm", 1, 1)]),
    ("dragon", 0.6, &[("relic_fragment", 3, 1)]),
    ("maze", 0.6, &[("relic_fragment", 2, 3), ("pathfinder", 1, 1)]),
    ("arena", 0.3, &[("relic_fragment", 2, 1)]),
    ("lighthouse", 0.3, &[("pathfinder", 1, 1)]),
    ("colossus", 0.35, &[("relic_fragment", 2, 1)]),
    ("colossus_treasure", 1.0, &[("relic_fragment", 5, 1)]),
    ("monolith", 0.35, &[("relic_fragment", 2, 1)]),
    ("monolith_treasure", 1.0, &[("relic_fragment", 5, 1)]),
    ("temple", 0.35, &[("relic_fragment", 2, 1)]),
    ("temple_treasure", 1.0, &[("relic_fragment", 5, 1)]),
    ("frost", 0.35, &[("relic_fragment", 2, 1)]),
    ("frost_treasure", 1.0, &[("relic_fragment", 5, 1)]),
    ("elder", 0.35, &[("relic_fragment", 2, 1)]),
    ("elder_treasure", 1.0, &[("relic_fragment", 5, 1)]),
    ("sky", 0.35, &[("relic_fragment", 2, 3), ("feather_charm", 1, 1)]),
    ("sky_treasure", 1.0, &[("relic_fragment", 5, 3), ("feather_charm", 1, 1)]),
    ("deep", 0.35, &[("relic_fragment", 2, 4), ("delvers_lamp", 1, 1)]),
    ("deep_treasure", 1.0, &[("relic_fragment", 5, 1)]),
    ("sea", 0.35, &[("relic_fragment", 2, 1)]),
    ("sea_treasure", 1.0, &[("relic_fragment", 5, 1)]),
    ("cloud", 0.6, &[("feather_charm", 1, 1), ("relic_fragment", 2, 2)]),
    ("islet", 0.2, &[("feather_charm", 1, 1), ("relic_fragment", 1, 2)]),
    ("corsair_treasure", 0.8, &[("relic_fragment", 3, 3), ("feather_charm", 1, 1)]),
    ("observatory", 0.8, &[("relic_fragment", 3, 2), ("pathfinder", 1, 1)]),
    ("galleon_treasure", 0.9, &[("relic_fragment", 4, 3), ("pathfinder", 1, 1)]),
    ("miners", 0.15, &[("delvers_lamp", 1, 1)]),
    ("crystal", 0.5, &[("relic_fragment", 2, 2), ("delvers_lamp", 1, 1)]),
    ("nest", 0.4, &[("relic_fragment", 2, 1)]),
    ("echo", 0.6, &[("relic_fragment", 3, 1)]),
    ("forge_treasure", 0.9, &[("relic_fragment", 4, 1)]),
    ("titan", 0.8, &[("relic_fragment", 3, 1)]),
];

pub fn loot() -> Vec<LootChange> {
    CHESTS
        .iter()
        .map(|(table, chance, things)| {
            let pool = things.iter().fold(LootPool::new().chance(*chance), |p, (item, most, weight)| p.item(&format!("landmarks:{item}"), 1..=*most, *weight));
            LootChange::table(&format!("landmarks:chests/{table}")).add(pool)
        })
        .collect()
}

/// Whether somebody wears the whole relic set.
pub fn full_set(worn: &[Option<ItemStack>]) -> bool {
    worn.len() == 4 && worn.iter().all(|w| w.as_ref().is_some_and(|s| ["helmet", "chestplate", "leggings", "boots"].iter().any(|p| s.id.strip_prefix("landmarks:relic_") == Some(p))))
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
    }

    #[test]
    fn chests_name_tables_and_items_there_are() {
        for (table, _, things) in CHESTS {
            assert!(FILES.iter().any(|(f, _)| *f == format!("landmarks/loot_table/chests/{table}.json")), "{table}");
            assert!(things.iter().all(|t| ITEMS.iter().any(|i| i.0 == t.0)), "{table}");
        }
    }

    #[test]
    fn a_set_is_four_pieces() {
        let w = |ids: [&str; 4]| ids.map(|i| Some(ItemStack::new(&format!("landmarks:{i}"), 1)));
        assert!(full_set(&w(["relic_boots", "relic_leggings", "relic_chestplate", "relic_helmet"])));
        assert!(!full_set(&w(["relic_boots", "relic_leggings", "relic_chestplate", "relic_fragment"])));
        assert!(!full_set(&[]));
    }
}
