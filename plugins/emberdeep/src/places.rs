//! Names and a line about each biome and building.

/// A biome of the new Nether: its id below `emberdeep:`, its name, its colour, a line about it.
pub static BIOMES: &[(&str, &str, &str, &str)] = &[
    ("quartz_steppe", "Quartz Steppe", "§f", "Pale crystal caverns rich in quartz."),
    ("ashfall", "Ashfall", "§7", "Gray dunes beneath an endless ashfall."),
    ("sulfur_fens", "Sulfur Fens", "§e", "Sulfurous mud, bubbling pools, and slimes."),
    ("red_dunes", "Red Dunes", "§6", "Subterranean crimson desert dotted with giant fossils."),
    ("charwood", "Charwood", "§8", "A scorched forest that never stopped burning."),
    ("mushroom_vault", "Mushroom Vault", "§d", "Quiet caverns of giant mushrooms with few hostiles."),
    ("hanging_gardens", "Hanging Gardens", "§a", "Overgrown caverns with moss and trees growing from the ceiling."),
    ("magma_rifts", "Magma Rifts", "§c", "Deep volcanic fissures above churning magma."),
    ("soulfrost", "Soulfrost", "§b", "A rare frozen expanse deep in the Nether."),
    ("gilded_hollows", "Gilded Hollows", "§6", "Gold-veined caverns heavily guarded by piglins."),
    ("weeping_spires", "Weeping Spires", "§5", "Crying obsidian towers haunted by endermen."),
];

/// The buildings the wayfinder knows: the id below `emberdeep:` and the name.
pub static BUILDINGS: &[(&str, &str)] = &[
    ("cinder_citadel", "Cinder Citadel"),
    ("pale_reliquary", "Pale Reliquary"),
    ("ember_foundry", "Ember Foundry"),
    ("glass_observatory", "Glass Observatory"),
    ("bone_barrow", "Bone Barrow"),
    ("wayfarers_tower", "Wayfarer's Tower"),
    ("hanging_shrine", "Hanging Shrine"),
    ("gold_camp", "Gold Camp"),
    ("fen_hut", "Fen Hut"),
    ("charred_ruin", "Charred Ruin"),
    ("lanternhold", "Lanternhold"),
    ("hushed_shrine", "Hushed Shrine"),
    ("lost_caravan", "Lost Caravan"),
];

pub fn biome(id: &str) -> Option<usize> {
    let short = id.strip_prefix("emberdeep:")?;
    BIOMES.iter().position(|b| b.0 == short)
}

/// Which way something lies: `north-west`. South is +z, east is +x.
pub fn bearing(dx: f64, dz: f64) -> &'static str {
    const WAYS: [&str; 8] = ["south", "south-west", "west", "north-west", "north", "north-east", "east", "south-east"];
    let turn = (-dx).atan2(dz).to_degrees().rem_euclid(360.0);
    WAYS[((turn + 22.5) / 45.0) as usize % 8]
}

/// The x and z in what `/locate` answers: `... is at [120, ~, -48] (129 blocks away)`.
pub fn located(answer: &str) -> Option<(f64, f64)> {
    let inside = answer.split_once('[')?.1.split_once(']')?.0;
    let mut parts = inside.split(',').map(str::trim);
    let x = parts.next()?.parse().ok()?;
    let z = parts.next_back()?.parse().ok()?;
    Some((x, z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn every_place_has_its_files() {
        let has = |p: String| FILES.iter().any(|(f, _)| *f == p);
        for b in BIOMES {
            assert!(has(format!("emberdeep/worldgen/biome/{}.json", b.0)), "{}", b.0);
        }
        for b in BUILDINGS {
            assert!(has(format!("emberdeep/worldgen/structure/{}.json", b.0)), "{}", b.0);
        }
        for id in BIOMES.iter().map(|b| b.0).chain(BUILDINGS.iter().map(|b| b.0)) {
            assert!(has(format!("emberdeep/advancement/found/{id}.json")), "{id}");
        }
        for b in crate::bosses::BOSSES {
            assert!(has(format!("emberdeep/advancement/beat/{}.json", b.id)), "{}", b.id);
        }
        let count = |folder: &str| FILES.iter().filter(|(f, _)| f.starts_with(folder)).count();
        assert_eq!(count("emberdeep/worldgen/biome/"), BIOMES.len());
        assert_eq!(count("emberdeep/worldgen/structure/"), BUILDINGS.len());
    }

    #[test]
    fn the_advancements_use_the_same_names() {
        let text = |id: &str| std::str::from_utf8(FILES.iter().find(|(f, _)| *f == format!("emberdeep/advancement/{id}.json")).unwrap().1).unwrap();
        for (id, name) in BIOMES.iter().map(|b| (b.0, b.1)).chain(BUILDINGS.iter().copied()) {
            assert!(text(&format!("found/{id}")).contains(&format!("\"title\":\"{name}\"")), "{id}");
        }
        assert!(crate::elites::ELITES.iter().all(|e| text("every_elite").contains(&format!("\"{}\":", e.id))));
        assert_eq!(text("every_elite").matches("impossible").count(), crate::elites::ELITES.len());
    }

    #[test]
    fn bearings_follow_the_compass() {
        assert_eq!([bearing(0.0, -9.0), bearing(9.0, 0.0), bearing(0.0, 9.0), bearing(-9.0, 0.0)], ["north", "east", "south", "west"]);
        assert_eq!([bearing(5.0, -5.0), bearing(-5.0, 5.0)], ["north-east", "south-west"]);
    }

    #[test]
    fn locate_answers_are_read() {
        assert_eq!(located("The nearest emberdeep:gold_camp is at [336, ~, -480] (12 blocks away)"), Some((336.0, -480.0)));
        assert_eq!(located("Could not find a structure"), None);
    }
}
