//! White tops on high waves: a sheet of foam that lies on the water of a crest, for whoever sees the wave.

use flint_plugin::prelude::*;

/// How many looks there are, from a few flecks to nearly closed.
const LOOKS: [(&str, &[u8]); 3] = [("flecks", include_bytes!("../assets/flecks.png")), ("foam", include_bytes!("../assets/foam.png")), ("cap", include_bytes!("../assets/cap.png"))];
/// It lies over a whole block of water or over a half one.
const OVER: [(&str, &str); 2] = [("whole", include_str!("../assets/over_whole.json")), ("half", include_str!("../assets/over_half.json"))];

/// The foam in one chunk: the place (x + 16 z), how many blocks over the still sea, and the look.
pub type Foam = Vec<(u8, i8, u8)>;

pub fn content() -> Content {
    let kinds = || OVER.iter().flat_map(|o| LOOKS.iter().map(move |l| (format!("{}_{}", l.0, o.0), l.1, o.1)));
    let foam = CustomBlock::thin("foam", "Sea Foam", LOOKS[1].1).property("look", kinds().map(|(name, ..)| BlockValue::new(&name).model(&name)));
    kinds().fold(Content::new().block(foam), |c, (name, picture, model)| c.model(CustomModel::new(&name, model).texture("foam", picture)))
}

/// The block with each look. (Hundreds are shown at a time, so none is put together then.)
const BLOCKS: [&str; LOOKS.len() * OVER.len()] = [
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

/// Where foam lies in a chunk, whose places rise so high (`rises`, in blocks) and are shown so high (`steps`,
/// in half blocks). `runs`: how high the sea runs there. The higher, the more of it is white.
pub fn on((cx, cz): (i32, i32), rises: &[f32; 256], steps: &[i8; 256], runs: f32) -> Foam {
    let from = (runs * (0.57 - 0.0165 * runs)).max(2.6);
    let most = runs * 0.58 - from;
    if most < 0.5 {
        return Vec::new();
    }
    let mut foam = Vec::new();
    for (k, (rise, step)) in rises.iter().zip(steps).enumerate().filter(|(_, r)| *r.0 > from - most * 0.6) {
        let (x, z) = (cx * 16 + (k as i32 & 15), cz * 16 + (k as i32 >> 4));
        let much = (rise - from) / most + streaky(x, z) * 1.2 - 0.6;
        if much > 0.0 {
            foam.extend(lies(k as u8, *step, if much > 0.5 { 2 } else { (much > 0.2) as u8 }));
        }
    }
    foam
}

/// Foam that lies as high as before keeps its look: it changes as the wave rises and falls. (Each change is a
/// block to be sent.)
pub fn keeps(was: &Foam, now: &mut Foam) {
    for f in now {
        if let Ok(i) = was.binary_search_by_key(&f.0, |w| w.0)
            && was[i].1 == f.1
            && was[i].2 / LOOKS.len() as u8 == f.2 / LOOKS.len() as u8
        {
            f.2 = was[i].2;
        }
    }
}

/// Foam on water shown so high.
fn lies(k: u8, step: i8, look: u8) -> Option<(u8, i8, u8)> {
    // (A ship may hold the water down.)
    (step > 2).then(|| (k, (step + 1) / 2 + 1, look + (step & 1) as u8 * LOOKS.len() as u8))
}

/// The same foam on water that is this high by now: it only goes up and down with it.
pub fn rides(was: &Foam, steps: &[i8; 256]) -> Foam {
    was.iter().filter_map(|f| lies(f.0, steps[f.0 as usize], f.2 % LOOKS.len() as u8)).collect()
}

/// What to show for one chunk to have this foam in place of what it `was`.
pub fn changes((cx, cz): (i32, i32), sea: i32, was: &Foam, now: &Foam, out: &mut Vec<ShownBlock>) {
    let at = |f: &(u8, i8, u8)| BlockPos::in_dimension(Dimension::Overworld, cx * 16 + (f.0 as i32 & 15), sea + f.1 as i32, cz * 16 + (f.0 as i32 >> 4));
    // (Both go by place.)
    let find = |of: &Foam, f: &(u8, i8, u8)| of.binary_search_by_key(&f.0, |o| o.0).ok().map(|i| of[i]);
    out.extend(was.iter().filter(|f| find(now, f).is_none_or(|n| n.1 != f.1)).map(|f| ShownBlock { pos: at(f), block: None }));
    out.extend(now.iter().filter(|f| find(was, f) != Some(**f)).map(|f| ShownBlock { pos: at(f), block: Some(BLOCKS[f.2 as usize].to_string()) }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_high_crests_are_white() {
        let rises: [f32; 256] = std::array::from_fn(|k| (k % 16) as f32 - 5.0);
        let steps = rises.map(|r| (r * 2.0) as i8);
        let white = |runs: f32| on((3, -2), &rises, &steps, runs);
        assert!(white(0.0).is_empty() && white(4.0).is_empty());
        let storm = white(18.0);
        assert!(storm.iter().all(|f| f.0 % 16 >= 7) && storm.iter().filter(|f| f.0 % 16 == 15 && f.2 == 2).count() > 8);
        assert_eq!(storm.iter().filter(|f| f.0 % 16 == 15).count(), 16);
        // It lies in the block over the water.
        assert!(storm.iter().all(|f| f.1 as i32 == f.0 as i32 % 16 - 5 + 1));
    }

    #[test]
    fn it_goes_up_and_down_with_the_water() {
        let mut steps = [8; 256];
        (steps[4], steps[5], steps[6]) = (6, 7, 1);
        assert_eq!(rides(&vec![(3, 5, 2), (4, 5, 0), (5, 5, 4), (6, 5, 1)], &steps), [(3, 5, 2), (4, 4, 0), (5, 5, 4)]);
        let mut now = vec![(3, 5, 1), (4, 5, 1), (5, 5, 1), (6, 5, 0)];
        keeps(&vec![(3, 5, 2), (4, 4, 2), (5, 5, 5)], &mut now);
        assert_eq!(now, [(3, 5, 2), (4, 5, 1), (5, 5, 1), (6, 5, 0)]);
        for (look, name) in BLOCKS.iter().enumerate() {
            assert_eq!(*name, format!("groundswell:foam[look={}_{}]", LOOKS[look % LOOKS.len()].0, OVER[look / LOOKS.len()].0));
        }
    }

    #[test]
    fn only_what_is_different_is_told() {
        let (was, now) = (vec![(1, 4, 0), (2, 4, 1), (9, 5, 0)], vec![(1, 4, 0), (2, 5, 1), (9, 5, 2), (20, 5, 4)]);
        let mut out = Vec::new();
        changes((1, 1), 62, &was, &now, &mut out);
        let out: Vec<_> = out.iter().map(|s| (s.pos.x, s.pos.y, s.pos.z, s.block.as_deref())).collect();
        assert_eq!(
            out,
            [
                (18, 66, 16, None),
                (18, 67, 16, Some("groundswell:foam[look=foam_whole]")),
                (25, 67, 16, Some("groundswell:foam[look=cap_whole]")),
                (20, 67, 17, Some("groundswell:foam[look=foam_half]")),
            ]
        );
    }
}
