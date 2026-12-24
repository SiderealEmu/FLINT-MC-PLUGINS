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
}
