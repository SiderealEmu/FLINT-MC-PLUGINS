//! Standing orders, which a ship follows with nobody at the helm: the order telegraph's
//! throttle and the weatherglass's height. And how a harbour lookout sees ships.

use crate::blocks;
use crate::flight::Helm;
use crate::hull::{Block, Cell};

/// The orders of a telegraph, as its block's `order` property names them.
pub const ORDERS: [&str; 5] = ["stop", "slow", "half", "full", "astern"];

/// How far a lookout sees and a bell is heard.
pub const EARSHOT: f64 = 32.0;
/// How far from where she cast off a ship has to go before lookouts report her again:
/// otherwise the harbour she leaves would at once call her back.
pub const AWAY: f64 = 40.0;

/// A weatherglass keeps its height as its charge, moved up so that none is below 1 (0: it
/// holds no height).
const RAISED: f64 = 1000.0;

pub fn order(state: &str) -> &'static str {
    let is = blocks::prop(state, "order").unwrap_or("stop");
    ORDERS.into_iter().find(|o| *o == is).unwrap_or("stop")
}

pub fn next_order(now: &str) -> &'static str {
    let i = ORDERS.iter().position(|o| *o == now).unwrap_or(0);
    ORDERS[(i + 1) % ORDERS.len()]
}

/// The order a redstone signal gives; none changes nothing.
pub fn order_of_signal(power: u8) -> Option<&'static str> {
    match power {
        0 => None,
        1..=3 => Some("slow"),
        4..=7 => Some("half"),
        8..=11 => Some("full"),
        12..=14 => Some("astern"),
        _ => Some("stop"),
    }
}

fn throttle(order: &str) -> f64 {
    match order {
        "slow" => 0.3,
        "half" => 0.6,
        "full" => 1.0,
        "astern" => -1.0,
        _ => 0.0,
    }
}

pub fn height(charge: f64) -> Option<f64> {
    (charge > 0.0).then_some(charge - RAISED)
}

pub fn charge(height: Option<f64>) -> f64 {
    height.map_or(0.0, |h| h + RAISED)
}

/// What the helm asks for once the standing orders have filled in what the pilot leaves
/// alone. `y` is the height of the ship's helm.
pub fn follow<'a>(hull: impl IntoIterator<Item = &'a Block> + Clone, y: f64, pilot: Helm) -> Helm {
    let mut h = pilot;
    if h.throttle == 0.0 {
        h.throttle = hull.clone().into_iter().filter(|b| blocks::id(&b.state) == blocks::TELEGRAPH).map(|b| throttle(order(&b.state))).find(|t| *t != 0.0).unwrap_or(0.0);
    }
    if h.climb == 0.0 {
        if let Some(goal) = hull.into_iter().filter(|b| blocks::id(&b.state) == blocks::WEATHERGLASS).find_map(|b| height(b.charge)) {
            let off = goal - y;
            h.climb = if off.abs() < 0.3 { 0.0 } else { (off / 6.0).clamp(-1.0, 1.0) };
        }
    }
    h
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// How far a ship is from the middle of a block.
pub fn off(block: Cell, ship: [f64; 3]) -> f64 {
    distance(block.map(|v| v as f64 + 0.5), ship)
}

/// The signal a lookout gives for its nearest ship, 15 right beside it and 1 at the edge of
/// its sight.
pub fn sighting(nearest: Option<f64>) -> u8 {
    match nearest {
        Some(d) if d <= EARSHOT => (15.0 - d / EARSHOT * 14.0).round().clamp(1.0, 15.0) as u8,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hull::tests::block;

    #[test]
    fn a_telegraph_holds_the_throttle_until_the_pilot_takes_it() {
        let hull = vec![block([0; 3], "skywright:helm"), block([1, 0, 0], "skywright:telegraph[order=half]")];
        assert_eq!(follow(&hull, 70.0, Helm::default()).throttle, 0.6);
        assert_eq!(follow(&hull, 70.0, Helm { throttle: -1.0, ..Helm::default() }).throttle, -1.0);
        assert_eq!(ORDERS.iter().fold("stop", |o, _| next_order(o)), "stop", "it goes round");
        assert_eq!((order_of_signal(0), order_of_signal(9), order_of_signal(15)), (None, Some("full"), Some("stop")));
    }

    #[test]
    fn a_weatherglass_brings_her_to_its_height() {
        let glass = |h| vec![block([0; 3], "skywright:helm"), Block { charge: charge(h), ..block([1, 0, 0], "skywright:weatherglass") }];
        let climb = |h, y| follow(&glass(h), y, Helm::default()).climb;
        assert_eq!(climb(Some(100.0), 70.0), 1.0);
        assert_eq!(climb(Some(-60.0), 70.0), -1.0);
        assert_eq!(climb(Some(70.0), 70.1), 0.0);
        assert_eq!(climb(None, 70.0), 0.0);
        assert_eq!(height(charge(Some(-64.0))), Some(-64.0));
    }

    #[test]
    fn a_lookout_sees_a_ship_come_nearer() {
        assert_eq!((sighting(None), sighting(Some(33.0)), sighting(Some(32.0)), sighting(Some(0.0))), (0, 0, 1, 15));
        assert!(sighting(Some(10.0)) > sighting(Some(20.0)));
    }
}
