//! Whom a blow meets: a slice of a round cake in front of whoever strikes.

use flint_plugin::prelude::*;

/// How a blow goes: how far, how wide (degrees, all in all), and how high and deep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub reach: f64,
    pub arc: f64,
}

/// How far something is from the eyes along the ground, and how many degrees beside where they
/// look (positive to the right); and how much higher.
pub fn seen_from(eyes: &Location, e: &Location) -> (f64, f64, f64) {
    let (dx, dz) = (e.x - eyes.x, e.z - eyes.z);
    let away = dx.hypot(dz);
    let to = (-dx).atan2(dz).to_degrees();
    let beside = (to - eyes.yaw as f64 + 540.0).rem_euclid(360.0) - 180.0;
    (away, beside, e.y - eyes.y)
}

/// Whether somebody with feet at `e` is met. Bodies are taken for half a block thick.
pub fn meets(eyes: &Location, e: &Location, s: Sweep) -> bool {
    let (away, beside, high) = seen_from(eyes, e);
    if away > s.reach + 0.5 || !(-3.6..=1.6).contains(&high) {
        return false;
    }
    // Right in front of the nose the angle says little.
    let thick = (0.5 / away.max(0.5)).asin().to_degrees();
    beside.abs() <= s.arc / 2.0 + thick
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, z: f64) -> Location {
        Location::new(x, 64.0, z)
    }

    #[test]
    fn a_blow_meets_who_is_in_front() {
        // Yaw 0 looks to the south, +z; right of that is the west.
        let eyes = Location { y: 65.6, ..at(0.0, 0.0) };
        let wide = Sweep { reach: 3.5, arc: 120.0 };
        let thin = Sweep { reach: 4.5, arc: 20.0 };
        assert!(meets(&eyes, &at(0.0, 3.8), wide) && !meets(&eyes, &at(0.0, 4.2), wide));
        assert!(meets(&eyes, &at(-2.0, 1.5), wide) && !meets(&eyes, &at(-2.0, 1.5), thin));
        assert!(!meets(&eyes, &at(0.0, -2.0), wide), "nobody behind");
        assert!(meets(&eyes, &at(0.2, 4.6), thin));
        assert!(!meets(&eyes, &Location { y: 70.0, ..at(0.0, 2.0) }, wide), "nor far above");
        assert!(seen_from(&eyes, &at(-1.0, 1.0)).1 > 44.0);
        let turned = Location { yaw: 270.0, ..eyes };
        assert!(meets(&turned, &at(3.0, 0.0), wide));
    }
}
