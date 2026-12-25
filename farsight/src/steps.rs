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
pub fn twice(before: Option<Sneak>, now: Sneak) -> bool {
    before.is_some_and(|b| {
        let moved = (b.place[0] - now.place[0]).hypot(b.place[1] - now.place[1]);
        now.at.saturating_sub(b.at) <= QUICK && moved <= STANDS
    })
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
        assert!(!twice(None, s(5, 0.0)));
        assert!(twice(Some(s(5, 0.0)), s(12, 0.0)));
        assert!(!twice(Some(s(5, 0.0)), s(14, 0.0)), "too slow");
        assert!(!twice(Some(s(5, 0.0)), s(10, 0.8)), "on the run");
    }
}
