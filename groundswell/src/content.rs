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

/// `edge`: with sides, for where the next tile lies lower.
pub fn model(tint: Tint, (x, z): (i32, i32), edge: bool) -> String {
    format!("groundswell:{}_{x}{z}{}", tint.name(), if edge { "_edge" } else { "" })
}

pub fn content() -> Content {
    let mut all: Vec<CustomModel> = Vec::new();
    macro_rules! sea {
        ($($tint:literal)*) => { $(sea!(@tiles $tint "00" "01" "02" "10" "11" "12" "20" "21" "22");)* };
        (@tiles $tint:literal $($tile:literal)*) => { $(sea!(@one $tint $tile ""); sea!(@one $tint $tile "_edge");)* };
        (@one $tint:literal $tile:literal $edge:literal) => {
            all.push(CustomModel::new(concat!($tint, "_", $tile, $edge), include_str!(concat!("../assets/waves/", $tile, $edge, ".json")))
                .texture("l0", include_bytes!(concat!("../assets/water/", $tint, "_l0.png")))
                .texture("l1", include_bytes!(concat!("../assets/water/", $tint, "_l1.png")))
                .texture("l2", include_bytes!(concat!("../assets/water/", $tint, "_l2.png")))
                .texture("l3", include_bytes!(concat!("../assets/water/", $tint, "_l3.png")))
                .texture("l4", include_bytes!(concat!("../assets/water/", $tint, "_l4.png")))
                .texture("side", include_bytes!(concat!("../assets/water/", $tint, "_side.png")))
                .texture("dark", include_bytes!(concat!("../assets/water/", $tint, "_dark.png")))
                .texture("end", include_bytes!(concat!("../assets/water/", $tint, "_end.png")))
                .texture("crest", include_bytes!(concat!("../assets/water/", $tint, "_crest.png")))
                .texture("froth", include_bytes!(concat!("../assets/water/", $tint, "_froth.png"))));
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
            for i in 0..18 {
                assert!(names.contains(&model(t, (i / 2 % 3, i / 6), i % 2 == 0)));
            }
        }
    }
}
