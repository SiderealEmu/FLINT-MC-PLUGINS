//! The models of the waves, in the colours of three seas.

use flint_plugin::prelude::*;

/// The colours of the water in a biome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    Mild,
    Warm,
    Cold,
}

impl Tint {
    pub fn of(biome: &str) -> Tint {
        let name = biome.rsplit(':').next().unwrap_or(biome);
        if ["warm", "tropic", "coral", "lagoon"].iter().any(|w| name.contains(w)) {
            Tint::Warm
        } else if ["cold", "frozen", "ice", "snow"].iter().any(|w| name.contains(w)) {
            Tint::Cold
        } else {
            Tint::Mild
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tint::Mild => "mild",
            Tint::Warm => "warm",
            Tint::Cold => "cold",
        }
    }
}

/// Shades of a tile, from the troughs up. The highest have foam.
pub const SHADES: usize = 11;
/// The last is for the shallows: thin, so that the ground shows.
pub const SHALLOW: usize = 10;

pub fn model(tint: Tint, shade: usize) -> String {
    format!("groundswell:{}{}", tint.name(), shade.min(SHADES - 1))
}

pub fn content() -> Content {
    let mut all: Vec<CustomModel> = Vec::new();
    macro_rules! sea {
        ($($tint:literal)*) => { $(sea!(@one $tint 0 1 2 3 4 5 6 7 8 9 10);)* };
        (@one $tint:literal $($shade:literal)*) => {
            $(all.push(CustomModel::new(concat!($tint, $shade), include_str!("../assets/tile.json"))
                .texture("a", include_bytes!(concat!("../assets/water/", $tint, $shade, "a.png")))
                .texture("b", include_bytes!(concat!("../assets/water/", $tint, $shade, "b.png")))
                .texture("c", include_bytes!(concat!("../assets/water/", $tint, $shade, "c.png")))
                .texture("d", include_bytes!(concat!("../assets/water/", $tint, $shade, "d.png")))
                .texture("e", include_bytes!(concat!("../assets/water/", $tint, $shade, "e.png"))));)*
        };
    }
    sea!("mild" "warm" "cold");
    all.into_iter().fold(Content::new(), Content::model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_biome_has_a_sea() {
        assert_eq!(Tint::of("minecraft:lukewarm_ocean"), Tint::Warm);
        assert_eq!(Tint::of("minecraft:deep_frozen_ocean"), Tint::Cold);
        assert_eq!(Tint::of("minecraft:deep_ocean"), Tint::Mild);
    }

    #[test]
    fn models_have_the_names_they_are_called_by() {
        let names: Vec<String> = content().models.iter().map(|m| format!("groundswell:{}", m.name)).collect();
        for t in [Tint::Mild, Tint::Warm, Tint::Cold] {
            assert!((0..SHADES).all(|k| names.contains(&model(t, k))));
        }
    }
}
