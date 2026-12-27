//! What a boat (or a swimmer) does on a wave. The world's water does not rise, so they are thrown
//! up the front of it and caught on its back: they are given a speed every few ticks, and fly from
//! one to the next by themselves, on the server and in a player's own game alike.

/// Ticks from one push to the next.
pub const EVERY: u64 = 3;
/// No push is stronger than this, up or down.
const MOST: f64 = 0.55;

/// The speed (blocks a tick, up) that brings one up by `rise` blocks within `ticks`, when each
/// tick takes `weight` off it.
pub fn push(rise: f64, ticks: f64, weight: f64) -> f64 {
    (rise / ticks + weight * (ticks + 1.0) / 2.0).clamp(-MOST, MOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_brings_it_where_it_is_to_be() {
        for rise in [-1.0, 0.0, 0.7, 1.5] {
            let (mut v, mut y) = (push(rise, 4.0, 0.04), 0.0);
            for _ in 0..4 {
                v -= 0.04;
                y += v;
            }
            assert!((y - rise).abs() < 1e-9, "{rise}: {y}");
        }
        assert_eq!(push(90.0, 4.0, 0.04), MOST);
    }
}
