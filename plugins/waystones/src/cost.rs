//! What a trip costs, and vanilla's experience arithmetic.

use crate::config::Config;

/// The price of a trip in points or levels. `distance` is none for another dimension.
pub fn price(c: &Config, distance: Option<f64>) -> i32 {
    if !c.costs {
        return 0;
    }
    match distance {
        None => c.dimension_cost,
        Some(d) => ((d / c.blocks_per_cost as f64) as i32).min(c.max_cost),
    }
}

/// Points from `level` to the next (vanilla `Player.getXpNeededForNextLevel`).
pub fn needed(level: i32) -> i32 {
    match level {
        30.. => 112 + (level - 30) * 9,
        15..=29 => 37 + (level - 15) * 5,
        _ => 7 + level * 2,
    }
}

/// All the points a player at `level` with the bar at `progress` has.
pub fn points(level: i32, progress: f32) -> i32 {
    (0..level.min(20_000)).fold(0i32, |a, l| a.saturating_add(needed(l))).saturating_add((progress * needed(level) as f32).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        let c = Config::default();
        assert_eq!(price(&c, Some(99.0)), 0);
        assert_eq!(price(&c, Some(1250.0)), 12);
        assert_eq!(price(&c, Some(1e7)), 27);
        assert_eq!(price(&c, None), 27);
        assert_eq!(price(&Config { costs: false, ..c }, None), 0);
    }

    #[test]
    fn experience_adds_up_as_in_the_game() {
        // From the game's own table: level 16 is 352 points, level 30 is 1395.
        assert_eq!(points(16, 0.0), 352);
        assert_eq!(points(30, 0.0), 1395);
        assert_eq!(points(0, 3.0 / 7.0), 3);
    }
}
