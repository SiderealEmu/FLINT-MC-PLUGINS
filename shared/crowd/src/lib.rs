//! Players who stand together. A plugin that looks around every player finds the same things
//! once for each of a crowd, and the server copies all of them over each time. So look around
//! each group once, and then sort out what is near enough to somebody.

use flint_plugin::Location;

/// Some of the places, each with how far the others of its group are from it, `together` at most:
/// whatever is within `reach` of any place is within `reach` plus that of a place given here.
pub fn groups(places: &[Location], together: f64) -> Vec<(Location, f64)> {
    let mut out: Vec<(Location, f64)> = Vec::new();
    for p in places {
        // (`distance` is infinite from one dimension to another.)
        match out.iter_mut().map(|g| (g.0.distance(p), g)).find(|(far, _)| *far <= together) {
            Some((far, g)) => g.1 = g.1.max(far),
            None => out.push((*p, 0.0)),
        }
    }
    out
}

/// A place and how far around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub middle: Location,
    pub radius: f64,
}

impl Ball {
    /// Whether all of `other` is in it.
    pub fn holds(&self, other: &Ball) -> bool {
        self.middle.distance(&other.middle) + other.radius <= self.radius + 1e-6
    }

    /// The smallest one around both. (None: they are in two dimensions.)
    pub fn with(&self, other: &Ball) -> Option<Ball> {
        let apart = self.middle.distance(&other.middle);
        if !apart.is_finite() {
            None
        } else if self.holds(other) {
            Some(*self)
        } else if other.holds(self) {
            Some(*other)
        } else {
            let radius = (apart + self.radius + other.radius) / 2.0;
            // (They are not in the same place, or one would hold the other.)
            let part = (radius - self.radius) / apart;
            let (a, b) = (&self.middle, &other.middle);
            Some(Ball { middle: Location { x: a.x + (b.x - a.x) * part, y: a.y + (b.y - a.y) * part, z: a.z + (b.z - a.z) * part, ..*a }, radius })
        }
    }

    /// About how much there is in it: most things are on the ground, so it goes by the area.
    fn holds_about(&self) -> f64 {
        self.radius * self.radius
    }
}

/// Where to look to see all that is within `reach` of any of the places, with few things seen twice:
/// two are looked around as one whenever that is less than both by themselves. For those who
/// look around often, or far, where `groups` would have them look at the same ground for each
/// group. The balls hold more than is within `reach`, so sort out what is near enough.
pub fn balls(places: &[Location], reach: f64) -> Vec<Ball> {
    let mut out: Vec<Ball> = Vec::new();
    for p in places {
        let mut new = Ball { middle: *p, radius: reach };
        // What it joins may then be worth joining with another.
        while let Some((i, both)) = best(&out, &new) {
            out.swap_remove(i);
            new = both;
        }
        out.push(new);
    }
    out
}

/// With which of them `new` is best taken together, if with any.
fn best(all: &[Ball], new: &Ball) -> Option<(usize, Ball)> {
    let spared = |b: &Ball, both: &Ball| b.holds_about() + new.holds_about() - both.holds_about();
    let joined = all.iter().enumerate().filter_map(|(i, b)| b.with(new).map(|both| (spared(b, &both), i, both)));
    joined.filter(|j| j.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i, both)| (i, both))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flint_plugin::Dimension;

    fn at(dimension: Dimension, x: f64, z: f64) -> Location {
        Location { dimension, x, y: 64.0, z, yaw: 0.0, pitch: 0.0 }
    }

    #[test]
    fn a_crowd_is_one_group_and_nobody_is_left_out() {
        let over = Dimension::Overworld;
        let players = [at(over, 0.0, 0.0), at(over, 10.0, 0.0), at(Dimension::Nether, 1.0, 0.0), at(over, 0.0, -20.0), at(over, 100.0, 0.0)];
        let found = groups(&players, 24.0);
        assert_eq!(found.iter().map(|g| (g.0.x, g.1)).collect::<Vec<_>>(), [(0.0, 20.0), (1.0, 0.0), (100.0, 0.0)]);
        for p in &players {
            assert!(found.iter().any(|g| g.0.distance(p) <= g.1));
        }
    }

    #[test]
    fn balls_leave_nobody_out_and_look_at_less() {
        // Players here and there, more and less crowded, in two dimensions.
        let mut dice = 7u32;
        let mut roll = |most: f64| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 8) as f64 / (1u32 << 24) as f64 * most
        };
        for wide in [0.0, 5.0, 40.0, 150.0, 2000.0] {
            for reach in [16.0, 48.0] {
                let players: Vec<Location> = (0..40).map(|i| at(if i % 5 == 0 { Dimension::Nether } else { Dimension::Overworld }, roll(wide), roll(wide))).collect();
                let found = balls(&players, reach);
                for p in &players {
                    assert!(found.iter().any(|b| b.middle.distance(p) + reach <= b.radius + 1e-3), "{wide} {reach}: {p:?} is left out");
                }
                let all: f64 = found.iter().map(Ball::holds_about).sum();
                assert!(all <= reach * reach * 40.0 + 1e-3, "{wide} {reach}: {all}");
                assert!(wide > 5.0 || found.len() == 2, "{wide} {reach}: a crowd is one");
            }
        }
        assert!(balls(&[], 16.0).is_empty());
    }

    #[test]
    fn those_far_apart_stay_apart() {
        let over = Dimension::Overworld;
        let found = balls(&[at(over, 0.0, 0.0), at(over, 100.0, 0.0)], 16.0);
        assert_eq!(found.iter().map(|b| (b.middle.x, b.radius)).collect::<Vec<_>>(), [(0.0, 16.0), (100.0, 16.0)]);
        // Two near each other: from 16 left of one to 16 right of the other.
        let found = balls(&[at(over, 0.0, 0.0), at(over, 10.0, 0.0)], 16.0);
        assert_eq!(found.iter().map(|b| (b.middle.x, b.radius)).collect::<Vec<_>>(), [(5.0, 21.0)]);
        assert!(found[0].holds(&Ball { middle: at(over, 10.0, 0.0), radius: 16.0 }) && !found[0].holds(&Ball { middle: at(over, 11.0, 0.0), radius: 16.0 }));
    }
}
