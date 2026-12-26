//! From one strength to the next.

/// The strength after `now`: the next in the list, or the first again.
pub fn next(list: &[f32], now: f32) -> f32 {
    let at = list.iter().position(|n| (n - now).abs() < 0.01);
    at.and_then(|i| list.get(i + 1)).or(list.first()).copied().unwrap_or(1.0)
}

/// The strength after `now` where the last one is followed by none.
pub fn next_or_off(list: &[f32], now: f32) -> Option<f32> {
    let at = list.iter().position(|n| (n - now).abs() < 0.01)?;
    list.get(at + 1).copied()
}

/// "4x", "2.5x".
pub fn said(times: f32) -> String {
    format!("{}x", (times * 10.0).round() / 10.0)
}

/// Ticks from one sneak to the next that make it two quick ones.
const QUICK: u64 = 8;
/// The same for Bedrock, where sneaking may take a press to begin and one to end.
const QUICK_BEDROCK: u64 = 16;
/// Blocks somebody may have moved between them and still stands. (A roll of Armsmaster's is two
/// quick sneaks on the run.)
const STANDS: f64 = 0.1;

/// The last time somebody sneaked: when, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sneak {
    pub at: u64,
    pub place: [f64; 2],
}

/// Whether this sneak is the second of two quick ones by somebody who stands still.
pub fn twice(before: Option<Sneak>, now: Sneak, bedrock: bool) -> bool {
    before.is_some_and(|b| {
        let moved = (b.place[0] - now.place[0]).hypot(b.place[1] - now.place[1]);
        now.at.saturating_sub(b.at) <= if bedrock { QUICK_BEDROCK } else { QUICK } && moved <= STANDS
    })
}

/// Ticks after which the end of sneaking is a press of its own.
const PRESS: u64 = 10;

/// Whether somebody pressed the button as they began or ended to sneak. On a controller or a touch screen,
/// Bedrock's game takes one press to begin and another to end; with a key held down, the end comes right after.
pub fn pressed(bedrock: bool, sneaking: bool, began: Option<u64>, now: u64) -> bool {
    sneaking || bedrock && began.is_some_and(|b| now.saturating_sub(b) >= PRESS)
}

/// What Bedrock's game shows from top to bottom unless a player set it otherwise, in degrees.
const USUAL: f32 = 60.0;
/// What its spyglass does then.
const FULL: f32 = 10.0;

/// The angle of view, in degrees, with which Bedrock's spyglass brings things `times` as near. (The game goes on
/// making the angle it has narrower; it takes 30 to 110.) None: the player's own.
pub fn angle(times: f32) -> Option<f32> {
    ((times - FULL).abs() > 0.01).then(|| (USUAL * FULL / times).clamp(30.0, 110.0).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strengths_go_round_or_end() {
        let list = [2.0, 4.0, 10.0];
        assert_eq!([next(&list, 2.0), next(&list, 10.0), next(&list, 3.0)], [4.0, 2.0, 2.0]);
        assert_eq!([next_or_off(&list, 2.0), next_or_off(&list, 10.0), next_or_off(&list, 3.0)], [Some(4.0), None, None]);
        assert_eq!([said(4.0), said(2.5)], ["4x", "2.5x"]);
    }

    #[test]
    fn two_quick_ones_on_the_spot() {
        let s = |at, x| Sneak { at, place: [x, 0.0] };
        assert!(!twice(None, s(5, 0.0), false));
        assert!(twice(Some(s(5, 0.0)), s(12, 0.0), false));
        assert!(!twice(Some(s(5, 0.0)), s(14, 0.0), false), "too slow");
        assert!(twice(Some(s(5, 0.0)), s(14, 0.0), true), "with a press between them");
        assert!(!twice(Some(s(5, 0.0)), s(10, 0.8), false), "on the run");
    }

    #[test]
    fn every_press_counts_once() {
        assert!(pressed(false, true, None, 5) && pressed(true, true, None, 5));
        assert!(!pressed(false, false, Some(5), 50), "a key let go");
        assert!(!pressed(true, false, Some(5), 9), "a key let go on Bedrock");
        assert!(pressed(true, false, Some(5), 30), "a second press on a controller");
    }

    #[test]
    fn angles_for_bedrock() {
        assert_eq!([6.0, 10.0, 15.0, 20.0, 5.5].map(angle), [Some(100.0), None, Some(40.0), Some(30.0), Some(109.0)]);
    }
}
