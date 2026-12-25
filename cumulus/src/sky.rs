//! Where clouds are: a field of places that drifts with the wind, the same for everybody.

use crate::shape::{FAIR, KINDS, chance};

/// Blocks between two places where a cloud can be.
pub const APART: f64 = 120.0;
/// How many blocks one cube of a cloud is wide.
pub const CUBE: f64 = 4.0;

/// Which cloud stands at a place of the field, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    /// In `KINDS`.
    pub kind: usize,
    /// Quarter turns.
    pub turns: u8,
    /// Its middle, in blocks from the field's own zero.
    pub x: f64,
    pub z: f64,
    /// Its underside, above the height all have.
    pub up: f64,
}

/// The cloud of one place, if there is one when this much of the sky is cloud.
pub fn cloud(place: (i32, i32), cover: f64) -> Option<Cloud> {
    let pick = |n: u32| chance(7919 * (n + 1), place.0, place.1);
    // (Neighbours have much the same chance, so clouds stand in groups with open sky between.)
    let group = chance(5, place.0.div_euclid(3), place.1.div_euclid(3));
    if pick(0) * 0.7 + group * 0.3 >= cover {
        return None;
    }
    let kind = ((pick(1).powf(0.7) * FAIR as f64) as usize).min(FAIR - 1);
    let sway = APART * 0.3;
    Some(Cloud {
        kind,
        turns: (pick(2) * 4.0) as u8 % 4,
        x: (place.0 as f64 + 0.5) * APART + (pick(3) - 0.5) * 2.0 * sway,
        z: (place.1 as f64 + 0.5) * APART + (pick(4) - 0.5) * 2.0 * sway,
        up: (pick(5) * 5.0).floor() * CUBE,
    })
}

/// The places round a spot of the field, as far as `reach`.
pub fn places(x: f64, z: f64, reach: f64) -> impl Iterator<Item = (i32, i32)> {
    let to = |v: f64| (v / APART).floor() as i32;
    let near = move |p: &(i32, i32)| ((p.0 as f64 + 0.5) * APART - x).hypot((p.1 as f64 + 0.5) * APART - z) <= reach;
    (to(x - reach)..=to(x + reach)).flat_map(move |i| (to(z - reach)..=to(z + reach)).map(move |j| (i, j))).filter(near)
}

/// The model of a kind of cloud in one of the tones.
pub fn model(kind: usize, tone: usize) -> String {
    format!("cumulus:cloud{}", kind + tone * KINDS.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fuller_sky_has_more_clouds_and_keeps_those_it_had() {
        let many = |cover: f64| places(0.0, 0.0, 3000.0).filter(|p| cloud(*p, cover).is_some()).count();
        assert_eq!(many(0.0), 0);
        assert!(many(0.3) < many(0.5) && many(0.5) < many(0.9));
        let all = places(0.0, 0.0, 3000.0).count();
        assert_eq!(many(1.0), all);
        assert!((0.25..0.6).contains(&(many(0.45) as f64 / all as f64)));
        for p in places(0.0, 0.0, 3000.0) {
            assert!(cloud(p, 0.3).is_none() || cloud(p, 0.3) == cloud(p, 0.8));
        }
    }
}
