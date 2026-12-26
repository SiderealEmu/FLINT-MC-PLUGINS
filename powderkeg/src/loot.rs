//! Where guns are found: in the chests of the game and of the plugins that build places.

use crate::ID;
use flint_plugin::prelude::*;

/// Chests with plain things: the table, the chance, and what (with how many at most).
static PLAIN: &[(&str, f32, &[(&str, u8)])] = &[
    ("minecraft:chests/pillager_outpost", 0.35, &[("musket", 1), ("pistol", 1), ("paper_cartridge", 12), ("grenade", 3)]),
    ("minecraft:chests/shipwreck_supply", 0.4, &[("pistol", 1), ("paper_cartridge", 10), ("round_shot", 6), ("grape_shot", 4), ("powder_keg", 1)]),
    ("minecraft:chests/woodland_mansion", 0.25, &[("blunderbuss", 1), ("ducksfoot", 1), ("scatter_cartridge", 10)]),
    ("minecraft:chests/simple_dungeon", 0.12, &[("pistol", 1), ("grenade", 3), ("smoke_bomb", 3)]),
    ("minecraft:chests/abandoned_mineshaft", 0.15, &[("powder_keg", 2), ("powder_trail", 12), ("smoke_bomb", 2)]),
    ("minecraft:chests/village/village_weaponsmith", 0.25, &[("musket", 1), ("paper_cartridge", 8)]),
    ("minecraft:chests/nether_bridge", 0.12, &[("fire_pot", 4), ("fire_shot", 4)]),
    ("landmarks:chests/bandits", 0.3, &[("pistol", 1), ("blunderbuss", 1), ("paper_cartridge", 10), ("scatter_cartridge", 8)]),
    ("landmarks:chests/tower", 0.15, &[("musket", 1), ("paper_cartridge", 12)]),
    ("landmarks:chests/miners", 0.35, &[("powder_keg", 3), ("powder_trail", 16)]),
    ("landmarks:chests/islet", 0.25, &[("pistol", 1), ("round_shot", 6), ("rocket", 4)]),
    ("landmarks:chests/lighthouse", 0.2, &[("rocket", 6), ("linstock", 1)]),
    ("fathoms:chests/wreck", 0.35, &[("round_shot", 8), ("grape_shot", 6), ("pistol", 1), ("cannon", 1)]),
    ("lastlight:chests/ship", 0.25, &[("rocket", 8), ("shell", 4), ("rifle", 1)]),
];

/// Chests with famous ones: the table, the chance, and which.
static FINE: &[(&str, f32, &[&str])] = &[
    ("landmarks:chests/corsair_treasure", 0.4, &["last_word", "grand_quack"]),
    ("landmarks:chests/galleon_treasure", 0.4, &["last_word", "doorknocker"]),
    ("landmarks:chests/castle_treasure", 0.3, &["kings_reply"]),
    ("landmarks:chests/bandit_hoard", 0.35, &["grand_quack", "last_word"]),
    ("landmarks:chests/dragon", 0.35, &["dragons_breath"]),
    ("landmarks:chests/forge_treasure", 0.35, &["dragons_breath", "doorknocker"]),
    ("landmarks:chests/observatory", 0.3, &["far_thunder"]),
    ("landmarks:chests/sky_treasure", 0.35, &["far_thunder"]),
    ("fathoms:chests/station_treasure", 0.25, &["doorknocker"]),
    ("emberdeep:chests/foundry_treasure", 0.3, &["dragons_breath"]),
    ("lastlight:chests/ship_treasure", 0.3, &["far_thunder", "kings_reply"]),
    ("minecraft:chests/woodland_mansion", 0.06, &["kings_reply", "last_word"]),
    ("minecraft:chests/buried_treasure", 0.12, &["last_word", "grand_quack"]),
    ("minecraft:chests/end_city_treasure", 0.05, &["far_thunder"]),
];

pub fn chests(times: f64) -> Vec<LootChange> {
    if times <= 0.0 {
        return Vec::new();
    }
    let often = |c: f32| (c as f64 * times).min(1.0) as f32;
    let id = |n: &str| format!("{ID}:{n}");
    let plain = PLAIN.iter().map(|(table, chance, what)| {
        // (One pool draws twice, so that a gun comes with what it takes now and then.)
        let pool = what.iter().fold(LootPool::new().chance(often(*chance)).rolls(1, 2), |p, (n, most)| p.item(&id(n), 1.max(most / 3)..=*most, if *most == 1 { 1 } else { 3 }));
        LootChange::table(table).add(pool)
    });
    let fine = FINE.iter().map(|(table, chance, which)| LootChange::table(table).add(which.iter().fold(LootPool::new().chance(often(*chance)), |p, n| p.item(&id(n), 1..=1, 1))));
    plain.chain(fine).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arms::{GUNS, THINGS};
    use crate::ordnance::PIECES;

    #[test]
    fn every_famous_one_lies_somewhere() {
        for g in GUNS.iter().filter(|g| g.famous()) {
            assert!(FINE.iter().filter(|t| t.2.contains(&g.id)).count() >= 2, "{}", g.id);
        }
        for n in PLAIN.iter().flat_map(|t| t.2).map(|t| t.0).chain(FINE.iter().flat_map(|t| t.2).copied()) {
            let there = GUNS.iter().any(|g| g.id == n) || THINGS.iter().any(|t| t.id == n) || PIECES.iter().any(|p| p.id == n) || n.starts_with("powder_");
            assert!(there, "{n}");
        }
        assert!(chests(0.0).is_empty() && chests(1.0).len() == PLAIN.len() + FINE.len());
    }

    /// The tables are other plugins': they must still be there.
    #[test]
    fn the_places_are_there() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        for table in PLAIN.iter().map(|t| t.0).chain(FINE.iter().map(|t| t.0)) {
            let (plugin, path) = table.split_once(':').unwrap();
            if plugin != "minecraft" {
                let file = format!("{root}/{plugin}/data/{plugin}/loot_table/{path}.json");
                assert!(std::path::Path::new(&file).exists(), "{file}");
            }
        }
    }
}
