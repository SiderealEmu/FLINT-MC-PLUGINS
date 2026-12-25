//! The game's own water, as high as the waves are: it is only shown to a player.
//!
//! The sea rises and falls by half blocks near a player and by whole ones far away.

/// Heights are counted in half blocks over the still sea.
pub const HALVES: i32 = 2;
/// How many of what Flint counts heights in (`show_sea`) a half block is.
pub const EIGHTHS: i32 = 4;

/// A place at sea stays as high as it `was` until its wave is clearly nearer to another height.
/// `whole`: it goes by whole blocks.
#[inline(always)]
pub fn step(rise: f32, was: i8, whole: bool) -> i8 {
    let (by, stays) = if whole { (HALVES as f32, 0.8) } else { (1.0, 0.62) };
    let to = rise * HALVES as f32 / by;
    if (to - was as f32 / by).abs() < stays { was } else { (((to + 128.5) as i32 - 128) * by as i32) as i8 }
}

/// `step` for all places of a chunk.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn steps(rises: &[f32; 256], was: &[i8; 256], whole: bool) -> [i8; 256] {
    // (Apart, so that each is made for one kind.)
    if whole { std::array::from_fn(|k| step(rises[k], was[k], true)) } else { std::array::from_fn(|k| step(rises[k], was[k], false)) }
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
    fn no_water_stands_over_a_deck() {
        assert_eq!((under(0.0), under(2.6), under(0.1), under(-0.5), under(-1.3)), (0, 0, -1, -1, -2));
    }

    #[test]
    fn it_does_not_go_to_and_fro() {
        let near = |rise, was| step(rise, was, false);
        assert_eq!((near(0.27, 0), near(0.27, 1), near(0.35, 0), near(-1.4, 0)), (0, 1, 1, -3));
        let far = |rise, was| step(rise, was, true);
        assert_eq!((far(0.7, 0), far(0.7, 2), far(0.9, 0), far(-1.4, 0)), (0, 2, 2, -2));
        // One that was half a block high may stay so.
        assert_eq!((far(1.0, 1), far(1.4, 1)), (1, 2));
    }
}
