//! The game's own water, as high as the waves are: it is only shown to a player.
//!
//! The sea rises and falls by half blocks near a player and by whole ones far away.

use crate::coast::ACROSS;
use crate::swell::GRID;

/// Heights are counted in half blocks over the still sea.
pub const HALVES: i32 = 2;
/// How many of what Flint counts heights in (`show_sea`) a half block is.
pub const EIGHTHS: i32 = 4;

/// How high all places of a chunk are, in half blocks (index: x + 16 z).
pub enum Heights {
    Each(Box<[i8; 256]>),
    /// The lowest, and then two in each byte: how far over it they are. There are thousands of these, and a
    /// plugin has only so much memory.
    Near(Box<[u8; 129]>),
}

impl Heights {
    /// `small`: in half the room if they are near enough to each other, as they are far away mostly. It takes
    /// a little longer.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn new(high: &[i8; 256], small: bool) -> Heights {
        let (low, top) = if small { high.iter().fold((i8::MAX, i8::MIN), |(low, top), h| (low.min(*h), top.max(*h))) } else { (0, 16) };
        if top as i32 - low as i32 >= 16 {
            return Heights::Each(Box::new(*high));
        }
        let over = high.map(|h| h.wrapping_sub(low) as u8);
        let mut all = [low as u8; 129];
        for (i, both) in all[1..].iter_mut().enumerate() {
            *both = over[i] | over[i + 128] << 4;
        }
        Heights::Near(Box::new(all))
    }

    pub fn set(&mut self, high: &[i8; 256], small: bool) {
        match self {
            Heights::Each(all) if !small => **all = *high,
            _ => *self = Heights::new(high, small),
        }
    }

    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn all(&self) -> [i8; 256] {
        match self {
            Heights::Each(all) => **all,
            Heights::Near(near) => {
                let mut out = [0; 256];
                let (first, last) = out.split_at_mut(128);
                for ((first, last), both) in first.iter_mut().zip(last).zip(&near[1..]) {
                    *first = near[0].wrapping_add(both & 15) as i8;
                    *last = near[0].wrapping_add(both >> 4) as i8;
                }
                out
            }
        }
    }

    pub fn at(&self, k: usize) -> i8 {
        match self {
            Heights::Each(all) => all[k],
            Heights::Near(near) => near[0].wrapping_add(near[1 + k % 128] >> (k / 128 * 4) & 15) as i8,
        }
    }
}

/// A place at sea stays as high as it `was` until its wave is clearly nearer to another height.
/// `whole`: it goes by whole blocks.
#[inline(always)]
pub fn step(rise: f32, was: i8, whole: bool) -> i8 {
    let (by, stays) = if whole { (HALVES as f32, 0.8) } else { (1.0, 0.62) };
    // (Added to this a number is rounded, and stands in the last bits: `as` and `round` take longer in WASM.)
    const ROUNDS: f32 = 12_582_912.0;
    let to = rise * HALVES as f32 / by;
    if (to - was as f32 / by).abs() < stays { was } else { ((to + ROUNDS).to_bits() as i8).wrapping_mul(by as i8) }
}

/// `step` for all places of a chunk.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn steps(rises: &[f32; 256], was: &[i8; 256], whole: bool) -> [i8; 256] {
    // (Apart, so that each is made for one kind.)
    if whole { std::array::from_fn(|k| step(rises[k], was[k], true)) } else { std::array::from_fn(|k| step(rises[k], was[k], false)) }
}

/// Whether two chunks are alike in all places. (`==` goes byte by byte in WASM.)
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn same<T: Copy + std::ops::BitXor<Output = T> + std::ops::BitOr<Output = T> + Default + PartialEq>(a: &[T; 256], b: &[T; 256]) -> bool {
    a.iter().zip(b).fold(T::default(), |other, (a, b)| other | (*a ^ *b)) == T::default()
}

/// How high each place of a chunk is (index: x + 16 z), from the heights `at` every fourth block and at
/// its far edges. `deep` is how deep the water is in each square, where 0 is land and stays as
/// it is, and `columns` the same for each place, where that is known.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn between(at: &[f32; GRID * GRID], deep: &[u8; ACROSS * ACROSS], columns: Option<&[u8; 256]>) -> [f32; 256] {
    const PART: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
    let mut out = [0.0; 256];
    let rows = at.as_chunks::<GRID>().0;
    for (j, (four, deep)) in out.as_chunks_mut::<64>().0.iter_mut().zip(deep.as_chunks::<ACROSS>().0).enumerate() {
        let (north, south) = (&rows[j], &rows[j + 1]);
        for (z, row) in four.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            let line: [f32; GRID] = std::array::from_fn(|i| north[i] + (south[i] - north[i]) * PART[z]);
            let known = columns.map(|c| &c.as_chunks::<16>().0[j * 4 + z].as_chunks::<4>().0[..ACROSS]);
            for (i, four) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let sea = deep[i];
                if sea == 0 { continue; }
                let deep = known.map_or([sea; 4], |k| k[i]);
                let (west, more) = (line[i], line[i + 1] - line[i]);
                for x in 0..4 {
                    let (high, low) = (west + more * PART[x], 1.0 - deep[x] as f32);
                    four[x] = if high < low { low } else { high };
                }
            }
        }
    }
    out
}

/// How high the water may stand under a ship that the waves lift so far, for her deck to stay dry.
/// (A little lower than she needs, as she goes on sinking until the sea is told again.)
pub fn under(lift: f64) -> i32 {
    if lift.abs() < 0.05 { 0 } else { ((lift - 0.4).floor() as i32).min(0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_other_place_makes_a_chunk_another() {
        let a: [i8; 256] = std::array::from_fn(|k| k as u8 as i8);
        assert!(same(&a, &a.clone()));
        for k in [0, 15, 16, 200, 255] {
            let mut b = a;
            b[k] = b[k].wrapping_add(1);
            assert!(!same(&a, &b), "{k}");
        }
    }

    #[test]
    fn heights_come_back_as_they_were() {
        let even: [i8; 256] = std::array::from_fn(|k| (k * 7 % 16) as i8 - 18);
        let mut steep = even;
        steep[255] = 36;
        let mut kept = Heights::new(&steep, false);
        for (high, small, near) in [(even, true, true), (even, false, false), (steep, true, false), ([i8::MIN; 256], true, true)] {
            kept.set(&high, small);
            assert_eq!((matches!(kept, Heights::Near(_)), kept.all()), (near, high));
            assert!((0..256).all(|k| kept.at(k) == high[k]));
        }
    }

    #[test]
    fn no_water_stands_over_a_deck() {
        assert_eq!((under(0.0), under(2.6), under(0.1), under(-0.5), under(-1.3)), (0, 0, -1, -1, -2));
    }

    #[test]
    fn a_chunk_is_even_between_the_places_that_are_known() {
        // (East it rises by 0.5 a block, and south it falls by 0.25.)
        let at = std::array::from_fn(|i| (i % GRID) as f32 * 2.0 - (i / GRID) as f32);
        let mut deep = [20; ACROSS * ACROSS];
        (deep[1], deep[ACROSS * 3]) = (0, 2);
        let goal = |x: usize, z: usize| x as f32 * 0.5 + 0.25 - (z as f32 * 0.25 + 0.125);
        for (i, h) in between(&at, &deep, None).into_iter().enumerate() {
            let (x, z) = (i % 16, i / 16);
            let goal = match (x / 4, z / 4) {
                (1, 0) => 0.0,
                (0, 3) => goal(x, z).max(-1.0),
                _ => goal(x, z),
            };
            assert!((h - goal).abs() < 1e-5, "{x} {z}: {h} {goal}");
        }
        let mut columns = [20; 256];
        columns[15 * 16] = 1;
        assert_eq!(between(&at, &deep, Some(&columns))[15 * 16], 0.0);
    }

    #[test]
    fn it_does_not_go_to_and_fro() {
        let near = |rise, was| step(rise, was, false);
        assert_eq!((near(0.27, 0), near(0.27, 1), near(0.35, 0), near(-1.4, 0)), (0, 1, 1, -3));
        let far = |rise, was| step(rise, was, true);
        assert_eq!((far(0.7, 0), far(0.7, 2), far(0.9, 0), far(-1.4, 0)), (0, 2, 2, -2));
        for i in -600..450 {
            let rise = i as f32 * 0.1 + 0.03;
            assert_eq!((near(rise, 100), far(rise, 126)), ((rise * 2.0).round() as i8, rise.round() as i8 * 2), "{rise}");
        }
        // One that was half a block high may stay so.
        assert_eq!((far(1.0, 1), far(1.4, 1)), (1, 2));
    }
}
