//! White tops on high waves: a sheet of foam that lies on the water of a crest, for whoever sees the wave.

use flint_plugin::prelude::*;

/// How many looks there are, from a few flecks to nearly closed.
const LOOKS: [(&str, &[u8]); 3] = [("flecks", include_bytes!("../assets/flecks.png")), ("foam", include_bytes!("../assets/foam.png")), ("cap", include_bytes!("../assets/cap.png"))];
/// It lies over a whole block of water or over a half one.
const OVER: [(&str, &str); 2] = [("whole", include_str!("../assets/over_whole.json")), ("half", include_str!("../assets/over_half.json"))];

/// The foam in one chunk, by place (x + 16 z): 0 for none, or how thick it is, from 1.
pub type Foam = Box<[u8; 256]>;

pub fn content() -> Content {
    let kinds = || OVER.iter().flat_map(|o| LOOKS.iter().map(move |l| (format!("{}_{}", l.0, o.0), l.1, o.1)));
    let foam = CustomBlock::thin("foam", "Sea Foam", LOOKS[1].1).property("look", kinds().map(|(name, ..)| BlockValue::new(&name).model(&name)));
    kinds().fold(Content::new().block(foam), |c, (name, picture, model)| c.model(CustomModel::new(&name, model).texture("foam", picture)))
}

/// The block with each look, as Flint is told of them with every sea.
pub const BLOCKS: [&str; LOOKS.len() * OVER.len()] = [
    "groundswell:foam[look=flecks_whole]",
    "groundswell:foam[look=foam_whole]",
    "groundswell:foam[look=cap_whole]",
    "groundswell:foam[look=flecks_half]",
    "groundswell:foam[look=foam_half]",
    "groundswell:foam[look=cap_half]",
];

/// From 0 to 1, always the same at a place: so foam has no straight edge.
fn ragged(x: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (z as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    ((h ^ h >> 13) & 0xffff) as f32 / 65535.0
}

/// The same, but in streaks some blocks long, with only a part of it by the place alone: so the pictures, which
/// are all alike, make no grid.
fn streaky(x: i32, z: i32) -> f32 {
    let (i, j) = (x.div_euclid(3), z.div_euclid(6));
    let (u, v) = (x.rem_euclid(3) as f32 / 3.0, z.rem_euclid(6) as f32 / 6.0);
    let row = |j| ragged(i, j) * (1.0 - u) + ragged(i + 1, j) * u;
    (row(j) * (1.0 - v) + row(j + 1) * v) * 0.55 + ragged(x, z) * 0.45
}

/// `streaky` for a whole chunk. It stays the same, so it is worked out once.
pub fn grain((cx, cz): (i32, i32)) -> Box<[f32; 256]> {
    Box::new(std::array::from_fn(|k| streaky(cx * 16 + (k as i32 & 15), cz * 16 + (k as i32 >> 4))))
}

/// Where foam lies in a chunk whose places rise so high (`rises`, in blocks), if there is any. `runs`: how high the
/// sea runs there. The higher, the more of it is white. `grain`: that of the chunk.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn on<'a>(rises: &[f32; 256], runs: f32, grain: impl FnOnce() -> &'a Box<[f32; 256]>) -> Option<Foam> {
    let from = (runs * (0.57 - 0.0165 * runs)).max(2.6);
    let most = runs * 0.58 - from;
    let low = from - most * 0.6;
    if most < 0.5 || !rises.iter().fold(false, |any, r| any | (*r > low)) {
        return None;
    }
    let (grain, part) = (grain(), 1.0 / most);
    let (mut foam, mut any): (Foam, u8) = (Box::new([0; 256]), 0);
    // (No place waits for another, so that the processor does several at once. The same in `cover`.)
    for ((foam, rise), grain) in foam.iter_mut().zip(rises).zip(grain.iter()) {
        let much = (rise - from) * part + grain * 1.2 - 0.6;
        *foam = (much > 0.0) as u8 + (much > 0.2) as u8 + (much > 0.5) as u8;
        any |= *foam;
    }
    (any > 0).then_some(foam)
}

/// What lies on water that is shown so high (`steps`, in half blocks): 0 for nothing, or which of the `BLOCKS`,
/// from 1.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn cover(foam: &Foam, steps: &[i8; 256]) -> Vec<u8> {
    // (A ship may hold the water down.)
    let mut out = [0; 256];
    for ((out, look), step) in out.iter_mut().zip(foam.iter()).zip(steps) {
        let some = (*look > 0) as u8 & (*step > 2) as u8;
        *out = some * (look + (step & 1) as u8 * LOOKS.len() as u8);
    }
    out.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_high_crests_are_white() {
        let rises: [f32; 256] = std::array::from_fn(|k| (k % 16) as f32 - 5.0);
        let grain = grain((3, -2));
        let white = |runs: f32| on(&rises, runs, || &grain);
        assert!(white(0.0).is_none() && white(4.0).is_none());
        let storm = white(18.0).unwrap();
        assert!((0..256).all(|k| k % 16 >= 7 || storm[k] == 0));
        let top: Vec<u8> = (0..16).map(|z| storm[z * 16 + 15]).collect();
        assert!(top.iter().all(|f| *f > 0) && top.iter().filter(|f| **f == 3).count() > 8, "{top:?}");
    }

    #[test]
    fn it_lies_on_whole_and_on_half_blocks() {
        let mut foam: Foam = Box::new([0; 256]);
        let mut steps = [8; 256];
        foam[3..8].copy_from_slice(&[3, 1, 1, 2, 0]);
        (steps[5], steps[6]) = (7, 1);
        assert_eq!(cover(&foam, &steps)[2..9], [0, 3, 1, 4, 0, 0, 0]);
        for (look, name) in BLOCKS.iter().enumerate() {
            assert_eq!(*name, format!("groundswell:foam[look={}_{}]", LOOKS[look % LOOKS.len()].0, OVER[look / LOOKS.len()].0));
        }
    }
}
