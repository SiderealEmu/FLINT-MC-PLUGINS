//! The names of the new lands, and a line about each.

/// A biome of the new End: its id below `lastlight:`, its name, its colour, a line about it.
pub static LANDS: &[(&str, &str, &str, &str)] = &[
    ("void_reef", "Void Reef", "§5", "Where the land comes apart. Rays swim between the pieces."),
    ("gloamwood", "Gloamwood", "§5", "A forest of dusk. Something small is looking at you."),
    ("moonmoss_meadow", "Moonmoss Meadow", "§b", "Soft ground, and herds that have never seen anyone."),
    ("chorus_tangle", "Chorus Tangle", "§d", "Chorus as thick as a jungle."),
    ("starfall_fields", "Starfall Fields", "§e", "The stars came down here. Some of them are still warm."),
    ("glass_wastes", "Glass Wastes", "§d", "Blades of amethyst, and what scuttles between them."),
    ("dust_sea", "Dust Sea", "§e", "Pale dunes over the bones of dragons."),
    ("rimeglass_shelf", "Rimeglass Shelf", "§f", "Snow fell here once. Nobody knows from where."),
    ("umbral_reach", "Umbral Reach", "§8", "Not even your steps make a sound."),
    ("lumen_hollows", "Lumen Hollows", "§b", "Halls inside the islands, lit by mushrooms as tall as trees."),
    ("aerie", "The Aerie", "§f", "Small green isles, high above everything."),
];

pub fn named(biome: &str) -> Option<usize> {
    let short = biome.strip_prefix("lastlight:")?;
    LANDS.iter().position(|l| l.0 == short)
}

/// All of them as Biome Titles reads them.
pub fn told() -> String {
    LANDS.iter().map(|(id, name, colour, about)| format!("lastlight:{id}|{name}|{colour}|{about}")).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn every_land_has_its_words() {
        let of: Vec<&str> = FILES.iter().filter_map(|f| f.0.strip_prefix("lastlight/worldgen/biome/")?.strip_suffix(".json")).collect();
        assert_eq!(of.len(), LANDS.len());
        assert!(LANDS.iter().all(|l| of.contains(&l.0)));
        assert!(told().lines().all(|l| l.split('|').count() == 4));
    }
}
