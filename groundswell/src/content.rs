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

/// Shades of the water, from the troughs up. The highest have foam.
pub const SHADES: usize = 7;
/// How four blocks stand to each other (`tools/groundswell/gen.py`): level, in a low or a high
/// step to the east, or in low steps to the south-east.
pub const SHAPES: usize = 4;
/// By how much each rises to the east and to the south for each block.
pub const RISES: [(f64, f64); SHAPES] = [(0.0, 0.0), (0.25, 0.0), (0.5, 0.0), (0.25, 0.25)];

/// What four blocks look like: a shape and a shade, or the thin water of the shallows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look(usize);

impl Look {
    pub const SHALLOW: Look = Look(SHADES * SHAPES);

    pub fn new(shade: usize, shape: usize) -> Look {
        Look(shade.min(SHADES - 1) * SHAPES + shape.min(SHAPES - 1))
    }
}

/// (The names end in a number, so that Bedrock clients can go from one to the other: see
/// "Models" in Flint's plugin documentation.)
pub fn model(tint: Tint, look: Look) -> String {
    format!("groundswell:{}{}", tint.name(), look.0)
}

pub fn content() -> Content {
    let mut all: Vec<CustomModel> = Vec::new();
    macro_rules! sea {
        ($($tint:literal)*) => { $(sea!(@one $tint 0 1 2 3 4 5 6);)* };
        (@one $tint:literal $($shade:literal)*) => {
            $({
                let shapes = [include_str!("../assets/blocks0.json"), include_str!("../assets/blocks1.json"), include_str!("../assets/blocks2.json"), include_str!("../assets/blocks3.json")];
                for (k, shape) in shapes.into_iter().enumerate() {
                    all.push(CustomModel::new(&format!("{}{}", $tint, $shade * SHAPES + k), shape)
                        .texture("top", include_bytes!(concat!("../assets/water/", $tint, $shade, ".png")))
                        .texture("side", include_bytes!(concat!("../assets/water/", $tint, $shade, "s.png"))));
                }
            })*
            all.push(CustomModel::new(&format!("{}{}", $tint, SHADES * SHAPES), include_str!("../assets/thin.json"))
                .texture("top", include_bytes!(concat!("../assets/water/", $tint, "7.png"))));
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
            assert!((0..SHADES * SHAPES).all(|k| names.contains(&model(t, Look::new(k / SHAPES, k % SHAPES)))));
            assert!(names.contains(&model(t, Look::SHALLOW)));
        }
    }
}
