//! Where the biomes of Fathoms lie in the sea.
//!
//! The overworld has one list that says which biome owns which climate, and a list in a data
//! pack replaces another whole. So only one plugin may write it: Wildlands where it is
//! installed, Fathoms where it is not. Both ask here which part of the sea is whose.
//!
//! An id that is in this table must stay a biome of Fathoms for good, and one may only be
//! added in the same release of both plugins: the server does not open a world whose list
//! names a biome that does not exist.

/// The plugin these biomes belong to, and the namespace of their ids.
pub const PLUGIN: &str = "fathoms";

/// Every biome this table can answer with.
pub const BIOMES: [&str; 9] =
    ["abyssal_plain", "drowned_wood", "frost_deep", "lantern_deep", "pearl_shoals", "sargasso_sea", "smoker_fields", "titan_kelp_forest", "whalefall_flats"];

/// How far out at sea.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    /// Farthest from land, where Pangaea digs its trenches.
    Abyss,
    Deep,
    Shallow,
}

/// The zones, each with its part of the game's scale of how far inland a place is.
pub const ZONES: [(Zone, (f32, f32)); 3] = [(Zone::Abyss, (-1.05, -0.75)), (Zone::Deep, (-0.75, -0.455)), (Zone::Shallow, (-0.455, -0.19))];

/// The biome of a part of the sea, without its namespace, or none where the sea stays as it
/// was. `temperature` and `humidity` are the game's five steps, from 0; `side` is 0 where
/// the game's value for strangeness is below zero, else 1.
pub fn biome(zone: Zone, temperature: usize, humidity: usize, side: usize) -> Option<&'static str> {
    Some(match (zone, temperature, humidity, side) {
        (Zone::Abyss | Zone::Deep, 0, _, 1) => "frost_deep",
        (Zone::Abyss, 1..=4, _, 0) => "abyssal_plain",
        (Zone::Abyss, 1..=3, 0..=1, _) => "smoker_fields",
        (Zone::Abyss, 1..=4, _, _) => "lantern_deep",
        (Zone::Deep, 1..=2, 3..=4, 1) => "titan_kelp_forest",
        (Zone::Deep, 1..=2, 0..=1, 0) => "whalefall_flats",
        (Zone::Deep, 2..=3, 3..=4, 0) => "sargasso_sea",
        (Zone::Shallow, 3, 0..=2, 0) => "pearl_shoals",
        (Zone::Shallow, 1..=2, 3..=4, 0) => "drowned_wood",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_biome_has_a_place_and_no_other_is_named() {
        let mut seen = std::collections::BTreeSet::new();
        for (zone, _) in ZONES {
            for t in 0..5 {
                for h in 0..5 {
                    seen.extend((0..2).filter_map(|side| biome(zone, t, h, side)));
                }
            }
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), BIOMES);
    }

    #[test]
    fn zones_meet() {
        assert!(ZONES.windows(2).all(|z| z[0].1.1 == z[1].1.0));
    }
}
