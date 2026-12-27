//! Which biomes are hot, mild or cold. This decides what grows where there are no seasons.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Climate {
    Hot,
    Mild,
    Cold,
}

impl Climate {
    pub fn name(self) -> &'static str {
        match self {
            Climate::Hot => "hot",
            Climate::Mild => "mild",
            Climate::Cold => "cold",
        }
    }
}

const HOT: &[&str] = &[
    "desert", "savanna", "jungle", "badlands", "mesa", "mangrove", "warm_ocean", "nether", "basalt", "crimson", "warped", "soul_sand", "dune", "oasis", "volcan", "tropic", "outback", "scorched", "ember", "lava", "ashen", "canyon",
    "palm", "monsoon", "bayou",
];
const COLD: &[&str] = &["snow", "frozen", "ice", "icy", "frost", "cold", "taiga", "grove", "jagged_peaks", "glacier", "glacial", "tundra", "polar", "winter", "arctic", "boreal", "siberian", "alpine"];
/// Their names say something else than they are.
const MILD: &[&str] = &["cherry_grove", "olive_grove", "maple_grove", "spice", "lattice", "price"];

/// The climate of a biome, by what it is called: `minecraft:snowy_taiga` is cold. That holds for
/// the biomes of other plugins and data packs too, and one that says nothing is mild.
pub fn of(biome: &str) -> Climate {
    let name = biome.split_once(':').map_or(biome, |b| b.1);
    let any = |list: &[&str]| list.iter().any(|w| name.contains(w));
    match () {
        _ if any(MILD) => Climate::Mild,
        _ if any(COLD) => Climate::Cold,
        _ if any(HOT) => Climate::Hot,
        _ => Climate::Mild,
    }
}

/// A biome's name for people: `Snowy Taiga`.
pub fn title(biome: &str) -> String {
    let name = biome.split_once(':').map_or(biome, |b| b.1);
    name.split(['_', '/'])
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        })
        .collect::<Vec<String>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_biomes_are_what_one_expects() {
        for (biome, is) in [
            ("minecraft:plains", Climate::Mild),
            ("minecraft:desert", Climate::Hot),
            ("minecraft:sparse_jungle", Climate::Hot),
            ("minecraft:nether_wastes", Climate::Hot),
            ("minecraft:snowy_plains", Climate::Cold),
            ("minecraft:old_growth_spruce_taiga", Climate::Cold),
            ("minecraft:grove", Climate::Cold),
            ("minecraft:cherry_grove", Climate::Mild),
            ("minecraft:lush_caves", Climate::Mild),
            ("minecraft:swamp", Climate::Mild),
        ] {
            assert_eq!(of(biome), is, "{biome}");
        }
        assert_eq!(title("minecraft:snowy_taiga"), "Snowy Taiga");
    }
}
