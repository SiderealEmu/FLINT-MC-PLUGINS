//! The game's own water, as high as the waves are: blocks that are only shown to a player.
//!
//! The sea rises and falls by whole blocks. (Water of the levels between would leave holes: the
//! game draws no side where water meets water, however low that is.)

/// What a player is shown so many blocks over the sea's top layer where the sea stands `high`
/// blocks over the still one. None: what there is.
fn block(high: i32, up: i32) -> Option<&'static str> {
    match up {
        1.. if up <= high => Some("minecraft:water"),
        ..=0 if up > high => Some("minecraft:air"),
        _ => None,
    }
}

/// Which blocks change when the sea goes from one height to another.
pub fn change(was: i32, high: i32) -> impl Iterator<Item = (i32, Option<&'static str>)> {
    (was.min(high) + 1..=was.max(high)).map(move |up| (up, block(high, up)))
}

/// A place at sea stays as high as it `was` until its wave is clearly nearer to another height.
pub fn step(rise: f64, was: i32) -> i32 {
    const STAYS: f64 = 0.62;
    if (rise - was as f64).abs() < STAYS { was } else { rise.round() as i32 }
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
    fn a_wave_is_water_on_top_and_a_trough_is_air() {
        let of = |was, high| change(was, high).collect::<Vec<_>>();
        assert_eq!(of(0, 2), [(1, Some("minecraft:water")), (2, Some("minecraft:water"))]);
        assert_eq!(of(2, 1), [(2, None)]);
        assert_eq!(of(1, -1), [(0, Some("minecraft:air")), (1, None)]);
        assert_eq!(of(-1, 0), [(0, None)]);
        assert_eq!(of(1, 1), []);
    }

    #[test]
    fn no_water_stands_over_a_deck() {
        assert_eq!((under(0.0), under(2.6), under(0.1), under(-0.5), under(-1.3)), (0, 0, -1, -1, -2));
    }

    #[test]
    fn it_does_not_go_to_and_fro() {
        assert_eq!((step(0.55, 0), step(0.55, 1), step(0.7, 0), step(-1.4, 0)), (0, 1, 1, -1));
    }
}
