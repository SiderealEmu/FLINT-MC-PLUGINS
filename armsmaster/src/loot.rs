//! Where arms are found: in the chests of the game and of the plugins that build places, and
//! with the bosses that live there. The finer the place, the finer the weapon.

use crate::arms::{BOWS, FAMOUS, KINDS};
use crate::{ID, rng::Rng};
use flint_plugin::prelude::*;

/// Chests with plain arms: the table, the chance, and of which metal.
static PLAIN: &[(&str, f32, &str)] = &[
    ("landmarks:chests/bandits", 0.2, "iron"),
    ("landmarks:chests/shrine", 0.12, "iron"),
    ("landmarks:chests/tower", 0.2, "iron"),
    ("landmarks:chests/miners", 0.1, "iron"),
    ("landmarks:chests/lighthouse", 0.2, "iron"),
    ("landmarks:chests/islet", 0.15, "iron"),
    ("landmarks:chests/nest", 0.2, "iron"),
    ("landmarks:chests/arena", 0.3, "diamond"),
    ("landmarks:chests/colossus", 0.2, "diamond"),
    ("landmarks:chests/monolith", 0.2, "diamond"),
    ("landmarks:chests/temple", 0.2, "diamond"),
    ("landmarks:chests/frost", 0.2, "diamond"),
    ("landmarks:chests/elder", 0.2, "diamond"),
    ("landmarks:chests/sky", 0.2, "diamond"),
    ("landmarks:chests/deep", 0.2, "diamond"),
    ("landmarks:chests/sea", 0.2, "diamond"),
    ("emberdeep:chests/camp", 0.15, "iron"),
    ("emberdeep:chests/ruin", 0.15, "iron"),
    ("emberdeep:chests/tower", 0.2, "diamond"),
    ("emberdeep:chests/citadel", 0.15, "diamond"),
    ("emberdeep:chests/citadel_arms", 0.6, "diamond"),
    ("emberdeep:chests/reliquary", 0.15, "diamond"),
    ("emberdeep:chests/foundry", 0.15, "diamond"),
    ("fathoms:chests/bathysphere", 0.15, "iron"),
    ("fathoms:chests/drowned_village", 0.15, "iron"),
    ("fathoms:chests/wreck", 0.2, "iron"),
    ("fathoms:chests/station", 0.2, "diamond"),
    ("fathoms:chests/maw", 0.2, "diamond"),
    ("fathoms:chests/city", 0.15, "diamond"),
    ("lastlight:chests/silent", 0.15, "diamond"),
    ("lastlight:chests/ship", 0.2, "diamond"),
    ("lastlight:chests/graveyard", 0.2, "diamond"),
    ("lastlight:chests/rime", 0.2, "diamond"),
    ("lastlight:chests/vault", 0.2, "diamond"),
    ("minecraft:chests/simple_dungeon", 0.12, "iron"),
    ("minecraft:chests/abandoned_mineshaft", 0.06, "iron"),
    ("minecraft:chests/pillager_outpost", 0.2, "iron"),
    ("minecraft:chests/village/village_weaponsmith", 0.35, "iron"),
    ("minecraft:chests/shipwreck_supply", 0.1, "iron"),
    ("minecraft:chests/nether_bridge", 0.1, "diamond"),
    ("minecraft:chests/bastion_other", 0.1, "diamond"),
    ("minecraft:chests/stronghold_corridor", 0.12, "diamond"),
];

/// Chests with famous ones: the table, the chance, and which.
static FINE: &[(&str, f32, &[&str])] = &[
    ("landmarks:chests/castle_treasure", 0.5, &["kingsgrave", "gatewarden"]),
    ("landmarks:chests/crypt_treasure", 0.5, &["last_harvest", "widows_bell"]),
    ("landmarks:chests/mage_treasure", 0.5, &["monsoon_pole", "stormtongue"]),
    ("landmarks:chests/bandit_hoard", 0.45, &["adderkiss", "captains_share"]),
    ("landmarks:chests/pagoda_treasure", 0.5, &["windcutter", "crimson_dusk", "leaf_fall"]),
    ("landmarks:chests/dragon", 0.4, &["hearthsplitter", "cinderbrand"]),
    ("landmarks:chests/maze", 0.35, &["pale_gardener", "duelists_regret"]),
    ("landmarks:chests/colossus_treasure", 0.75, &["worldtamer", "badgers_grudge"]),
    ("landmarks:chests/monolith_treasure", 0.75, &["nightmower", "moonfang"]),
    ("landmarks:chests/temple_treasure", 0.75, &["skypiercer", "swarmcaller", "red_thunder"]),
    ("landmarks:chests/frost_treasure", 0.75, &["winters_needle", "rimehook", "frostwhistle", "hailmaker"]),
    ("landmarks:chests/elder_treasure", 0.75, &["old_oak", "viperlash", "sparrow"]),
    ("landmarks:chests/sky_treasure", 0.75, &["stormtalons", "skypiercer", "stormtongue"]),
    ("landmarks:chests/deep_treasure", 0.75, &["anvil_of_the_deep", "farewell"]),
    ("landmarks:chests/sea_treasure", 0.75, &["sunken_star", "saltbite"]),
    ("landmarks:chests/corsair_treasure", 0.5, &["captains_share", "thunderbox"]),
    ("landmarks:chests/galleon_treasure", 0.6, &["saltbite", "captains_share", "thunderbox"]),
    ("landmarks:chests/cloud", 0.25, &["sparrow", "windcutter"]),
    ("landmarks:chests/observatory", 0.35, &["moonfang", "farewell"]),
    ("landmarks:chests/crystal", 0.2, &["rimehook", "badgers_grudge"]),
    ("landmarks:chests/echo", 0.3, &["widows_bell", "anvil_of_the_deep"]),
    ("landmarks:chests/forge_treasure", 0.6, &["emberlash", "worldtamer", "thunderbox"]),
    ("landmarks:chests/titan", 0.4, &["badgers_grudge", "worldtamer"]),
    ("emberdeep:chests/citadel_treasure", 0.6, &["cinderbrand", "hearthsplitter", "emberlash"]),
    ("emberdeep:chests/reliquary_treasure", 0.6, &["pale_gardener", "last_harvest", "frostwhistle"]),
    ("emberdeep:chests/foundry_treasure", 0.6, &["thunderbox", "red_thunder", "emberlash"]),
    ("emberdeep:chests/tower_top", 0.3, &["stormtalons", "swarmcaller"]),
    ("emberdeep:chests/barrow", 0.2, &["nightmower", "crimson_dusk"]),
    ("emberdeep:chests/observatory", 0.2, &["moonfang", "monsoon_pole"]),
    ("fathoms:chests/station_treasure", 0.5, &["anvil_of_the_deep", "worldtamer", "thunderbox"]),
    ("fathoms:chests/city_treasure", 0.6, &["sunken_star", "monsoon_pole", "moonfang"]),
    ("fathoms:chests/whale", 0.15, &["saltbite", "widows_bell"]),
    ("lastlight:chests/ship_treasure", 0.4, &["captains_share", "saltbite", "windcutter"]),
    ("lastlight:chests/graveyard_treasure", 0.5, &["last_harvest", "hearthsplitter"]),
    ("lastlight:chests/observatory_treasure", 0.5, &["moonfang", "monsoon_pole"]),
    ("lastlight:chests/rime_treasure", 0.5, &["winters_needle", "rimehook"]),
    ("lastlight:chests/archive_treasure", 0.6, &["nightmower", "farewell"]),
    ("lastlight:chests/court_treasure", 0.6, &["duelists_regret", "crimson_dusk"]),
    ("lastlight:chests/crown_treasure", 0.75, &["skypiercer", "stormtongue", "worldtamer"]),
    ("lastlight:chests/vault_treasure", 0.5, &["anvil_of_the_deep", "gatewarden"]),
    ("minecraft:chests/end_city_treasure", 0.08, &["skypiercer", "nightmower", "farewell", "duelists_regret"]),
    ("minecraft:chests/ancient_city", 0.08, &["anvil_of_the_deep", "widows_bell", "hailmaker"]),
    ("minecraft:chests/bastion_treasure", 0.15, &["cinderbrand", "red_thunder", "captains_share"]),
    ("minecraft:chests/woodland_mansion", 0.12, &["kingsgrave", "adderkiss", "viperlash", "duelists_regret"]),
];

/// Bosses of the other plugins by their kind, and what they may leave.
static BOSSES: &[(&str, f64, &[&str])] = &[
    ("landmarks:stonewarden", 0.4, &["worldtamer", "gatewarden"]),
    ("landmarks:watcher", 0.4, &["moonfang", "nightmower"]),
    ("landmarks:devourer", 0.4, &["cinderbrand", "swarmcaller"]),
    ("landmarks:winterqueen", 0.4, &["winters_needle", "hailmaker", "frostwhistle"]),
    ("landmarks:rootmother", 0.4, &["old_oak", "viperlash"]),
    ("landmarks:regent", 0.4, &["stormtongue", "stormtalons", "skypiercer"]),
    ("landmarks:king_below", 0.4, &["anvil_of_the_deep", "kingsgrave"]),
    ("landmarks:choirmaster", 0.4, &["sunken_star", "saltbite"]),
    ("landmarks:undefeated", 0.4, &["red_thunder", "crimson_dusk", "duelists_regret"]),
    ("landmarks:baron", 0.2, &["kingsgrave", "gatewarden"]),
    ("landmarks:arcanist", 0.2, &["monsoon_pole", "stormtongue"]),
    ("landmarks:chief", 0.2, &["adderkiss", "sparrow"]),
    ("landmarks:gravekeeper", 0.2, &["last_harvest", "widows_bell"]),
    ("landmarks:captain", 0.2, &["captains_share", "saltbite"]),
    ("landmarks:corsair", 0.2, &["thunderbox", "windcutter"]),
    ("landmarks:forgemaster", 0.2, &["emberlash", "worldtamer"]),
    ("landmarks:broodmother", 0.2, &["viperlash", "adderkiss"]),
    ("fathoms:kraken", 0.4, &["anvil_of_the_deep", "saltbite"]),
    ("fathoms:empress", 0.4, &["sunken_star", "monsoon_pole"]),
    ("fathoms:foreman", 0.2, &["worldtamer", "thunderbox"]),
    ("lastlight:vesper", 0.4, &["skypiercer", "farewell", "moonfang"]),
    ("lastlight:nameless", 0.4, &["nightmower", "widows_bell"]),
    ("lastlight:shardqueen", 0.4, &["duelists_regret", "crimson_dusk"]),
    ("lastlight:shepherd", 0.2, &["last_harvest", "frostwhistle"]),
    ("lastlight:astronomer", 0.2, &["monsoon_pole", "moonfang"]),
];

/// The same by the names they bear, for those that are one of the game's own mobs.
static NAMED: &[(&str, f64, &[&str])] = &[
    ("§6The Cinder King", 0.4, &["cinderbrand", "hearthsplitter"]),
    ("§6The Pale Abbot", 0.4, &["pale_gardener", "rimehook"]),
    ("§6The Slagbeast", 0.4, &["thunderbox", "emberlash", "badgers_grudge"]),
];

fn pool(chance: f32, items: impl Iterator<Item = String>) -> LootPool {
    items.fold(LootPool::new().chance(chance), |p, i| p.item(&format!("{ID}:{i}"), 1..=1, 1))
}

pub fn chests(times: f64) -> Vec<LootChange> {
    let often = |c: f32| (c as f64 * times).min(1.0) as f32;
    if times <= 0.0 {
        return Vec::new();
    }
    let plain = PLAIN.iter().map(|(table, chance, metal)| {
        let blades = KINDS.iter().map(|k| format!("{metal}_{}", k.id));
        LootChange::table(table).add(pool(often(*chance), blades.chain(BOWS.iter().map(|b| b.id.to_string()))))
    });
    let fine = FINE.iter().map(|(table, chance, which)| LootChange::table(table).add(pool(often(*chance), which.iter().map(|w| w.to_string()))));
    plain.chain(fine).collect()
}

/// What a mob leaves when a player beat it, by its kind and its name.
pub fn left_by(kind: &str, name: Option<&str>, times: f64, rng: &mut Rng) -> Option<String> {
    let name = name.unwrap_or("");
    let known = BOSSES.iter().find(|b| b.0 == kind).or_else(|| NAMED.iter().find(|b| b.0 == name));
    if let Some((_, chance, which)) = known {
        return if rng.chance(chance * times) { rng.pick(which).map(|w| w.to_string()) } else { None };
    }
    // Unique Mobs' own, by the stars behind their names (which nobody can write on a name tag).
    let stars = name.rsplit_once("§6").map_or(0, |(_, s)| if !s.is_empty() && s.chars().all(|c| c == '★') { s.chars().count() } else { 0 });
    let (fine, plain) = *[(0.0, 0.0), (0.02, 0.1), (0.07, 0.25), (0.25, 0.5)].get(stars)?;
    if rng.chance(fine * times) {
        return rng.pick(FAMOUS).map(|f| f.id.to_string());
    }
    if rng.chance(plain * times) {
        return rng.pick(KINDS).map(|k| format!("{}_{}", if stars > 1 { "diamond" } else { "iron" }, k.id));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arms::{arm, bow};

    #[test]
    fn every_famous_one_lies_somewhere_and_is_carried_by_somebody() {
        for f in FAMOUS {
            assert!(FINE.iter().any(|t| t.2.contains(&f.id)), "no chest holds {}", f.id);
        }
        for w in FINE.iter().flat_map(|t| t.2).chain(BOSSES.iter().flat_map(|b| b.2)).chain(NAMED.iter().flat_map(|b| b.2)) {
            assert!(FAMOUS.iter().any(|f| f.id == *w), "{w}");
        }
        assert_eq!(chests(1.0).len(), PLAIN.len() + FINE.len());
        assert!(chests(0.0).is_empty());
    }

    /// The tables and bosses are other plugins': they must still be there.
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
        for (kind, ..) in BOSSES {
            let (plugin, id) = kind.split_once(':').unwrap();
            let foes = std::fs::read_to_string(format!("{root}/{plugin}/src/foes.rs")).unwrap();
            assert!(foes.contains(&format!("id: \"{id}\"")), "{kind}");
        }
        let bosses = std::fs::read_to_string(format!("{root}/emberdeep/src/bosses.rs")).unwrap();
        for (name, ..) in NAMED {
            assert!(bosses.contains(&format!("name: \"{}\"", name.trim_start_matches("§6"))), "{name}");
        }
    }

    #[test]
    fn bosses_leave_what_there_is() {
        let mut rng = Rng::new(7);
        let mut left = |kind: &str, name: Option<&str>, times| (0..400).filter_map(|_| left_by(kind, name, times, &mut rng)).collect::<Vec<_>>();
        let warden = left("landmarks:stonewarden", None, 1.0);
        assert!((100..220).contains(&warden.len()), "{}", warden.len());
        assert_eq!(left("minecraft:wither_skeleton", Some("§6The Cinder King"), 100.0).len(), 400);
        assert!(left("minecraft:zombie", Some("Bob"), 100.0).is_empty() && left("minecraft:zombie", None, 100.0).is_empty());
        let three = left("minecraft:zombie", Some("§c✦ Grim the Butcher §6★★★"), 1.0);
        let one = left("minecraft:zombie", Some("§a✦ Grim the Butcher §6★"), 1.0);
        assert!(three.len() > 180 && one.len() < 90, "{} {}", three.len(), one.len());
        for w in warden.iter().chain(&three).chain(&one) {
            let id = format!("{ID}:{w}");
            assert!(arm(&id).is_some() || bow(&id).is_some(), "{id}");
        }
    }
}
