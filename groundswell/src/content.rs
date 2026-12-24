//! The models of the waves, in the colours of three seas.

use crate::shape::Piece;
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

pub fn model(tint: Tint, rank: usize, piece: Piece) -> String {
    format!("groundswell:{}_{rank}_{}", tint.name(), piece.name())
}

pub fn spray(second: bool) -> &'static str {
    if second { "groundswell:spray_b" } else { "groundswell:spray_a" }
}

pub fn content() -> Content {
    let mut all: Vec<CustomModel> = Vec::new();
    macro_rules! waves {
        ($($tint:literal)*) => { $(waves!(@ranks $tint "0" "1" "2" "3" "4");)* };
        (@ranks $tint:literal $($rank:literal)*) => { $(waves!(@pieces $tint $rank "one" "left" "mid" "right");)* };
        (@pieces $tint:literal $rank:literal $($piece:literal)*) => {
            $(all.push(CustomModel::new(concat!($tint, "_", $rank, "_", $piece), include_str!(concat!("../assets/waves/", $rank, "_", $piece, ".json")))
                .texture("s0", include_bytes!(concat!("../assets/water/", $tint, "0.png")))
                .texture("s1", include_bytes!(concat!("../assets/water/", $tint, "1.png")))
                .texture("s2", include_bytes!(concat!("../assets/water/", $tint, "2.png")))
                .texture("s3", include_bytes!(concat!("../assets/water/", $tint, "3.png")))
                .texture("foam", include_bytes!("../assets/water/foam.png")).texture("spill", include_bytes!("../assets/water/spill.png")));)*
        };
    }
    waves!("mild" "warm" "cold");
    all.push(CustomModel::new("spray_a", include_str!("../assets/waves/spray_a.json")).texture("foam", include_bytes!("../assets/water/foam.png")).texture("spill", include_bytes!("../assets/water/spill.png")));
    all.push(CustomModel::new("spray_b", include_str!("../assets/waves/spray_b.json")).texture("foam", include_bytes!("../assets/water/foam.png")).texture("spill", include_bytes!("../assets/water/spill.png")));
    all.into_iter().fold(Content::new(), Content::model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::{PIECES, RANKS};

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
            for r in 0..RANKS {
                for (p, _) in PIECES {
                    assert!(names.contains(&model(t, r, p)));
                }
            }
        }
        assert!(names.iter().any(|n| n == spray(true)) && names.iter().any(|n| n == spray(false)));
    }
}
