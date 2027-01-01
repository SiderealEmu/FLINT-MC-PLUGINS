//! Walking on a ship in the air: which of her blocks carry somebody, and how those who stand
//! on her are kept there.
//!
//! Her blocks in the air are not solid. So while somebody on foot is near, unseen
//! structures of Flint's go along with her, with a barrier in the place of each block that
//! one could stand on. Flint makes them solid for players of both editions and carries along
//! who is on them.

use crate::blocks;
use crate::flight;
use crate::hull::{Block, Cell};
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// How near to one of her solid blocks somebody has to be for her to be solid to them.
pub const NEAR: i32 = 8;
/// How far below somebody's feet the deck may be for them to be on her.
const DEEP: i32 = 4;

/// Where a ship is shown: the middle of her helm, and how far she has turned.
pub type Pose = ([f64; 3], f64);

/// The turn from one heading to another, the short way.
fn turn(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// How a client shows a ship on her way from one pose to the next.
pub fn between(a: Pose, b: Pose, share: f64) -> Pose {
    (std::array::from_fn(|i| a.0[i] + (b.0[i] - a.0[i]) * share), a.1 + turn(a.1, b.1) * share)
}

/// Which way a structure of hers heads that has been turned about the upright line alone.
pub fn heading(turn: &Turn) -> f64 {
    -2.0 * turn.y.atan2(turn.w).to_degrees()
}

/// How a structure of hers has to move to get from one pose to another in so many ticks; none if it is so far behind
/// that it has to be put there.
pub fn drive(from: Pose, to: Pose, ticks: u64) -> Option<StructureMotion> {
    let way: [f64; 3] = std::array::from_fn(|i| (to.0[i] - from.0[i]) / ticks as f64);
    if way.iter().any(|v| v.abs() > 4.0) {
        return None;
    }
    let velocity = Vec3::new(way[0], way[1], way[2]);
    Some(StructureMotion { velocity, ..StructureMotion::turning(Vec3::new(0.0, 1.0, 0.0), -turn(from.1, to.1) / ticks as f64) })
}

/// A place in the world as one on the ship, counted from the middle of her helm.
pub fn aboard(p: Pose, at: [f64; 3]) -> [f64; 3] {
    let [x, z] = flight::turned([at[0] - p.0[0], at[2] - p.0[2]], -p.1);
    [x, at[1] - p.0[1], z]
}

/// And back.
pub fn ashore(p: Pose, on: [f64; 3]) -> [f64; 3] {
    let [x, z] = flight::turned([on[0], on[2]], p.1);
    [p.0[0] + x, p.0[1] + on[1], p.0[2] + z]
}

/// How much lower than a whole block the solid part of a block ends; none for one that
/// carries nobody.
pub fn footing(state: &str) -> Option<f64> {
    if blocks::is_full(state) {
        return Some(0.0);
    }
    let p = blocks::id(state);
    if p.ends_with("_slab") {
        return Some(if blocks::prop(state, "type") == Some("top") { 0.0 } else { 0.5 });
    }
    // Fences, chests and the like stop people too; what is thin or lies flat does not.
    let solid = ["_stairs", "_fence", "_wall", "chest", "barrel", "_grate", "anvil", "cauldron", "lectern"];
    solid.iter().any(|s| p.ends_with(s)).then_some(0.0)
}

/// The solid blocks of a hull, and how low each ends.
pub fn solid(hull: &[Block]) -> HashMap<Cell, f64> {
    hull.iter().filter_map(|b| footing(&b.state).map(|low| (b.at, low))).collect()
}

/// The lowest and the highest corner of the box around the solid blocks.
pub fn corners(solid: &HashMap<Cell, f64>) -> [Cell; 2] {
    let along = |i: usize| solid.keys().map(move |c| c[i]);
    [std::array::from_fn(|i| along(i).min().unwrap_or(0)), std::array::from_fn(|i| along(i).max().unwrap_or(0))]
}

/// Whether somebody whose feet are at `on` could get to one of the solid blocks soon. (Most are not even near the box
/// around them, which spares a look at each block.)
pub fn is_near(solid: &HashMap<Cell, f64>, [low, high]: [Cell; 2], on: [f64; 3]) -> bool {
    (0..3).all(|i| low[i] as f64 - on[i] <= NEAR as f64 && on[i] - high[i] as f64 <= NEAR as f64) && solid.keys().any(|c| (0..3).all(|i| (c[i] as f64 - on[i]).abs() <= NEAR as f64))
}

/// How high the deck under somebody's feet is, on the ship; none where there is none. Feet
/// that have sunk into a block by less than most of it still count as on it.
pub fn under(solid: &HashMap<Cell, f64>, on: [f64; 3]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for dy in -DEEP..=1 {
        for x in [on[0] - 0.29, on[0] + 0.29] {
            for z in [on[2] - 0.29, on[2] + 0.29] {
                let c = [x.round() as i32, on[1].round() as i32 + dy, z.round() as i32];
                if let Some(low) = solid.get(&c) {
                    let top = c[1] as f64 + 0.5 - low;
                    if top <= on[1] + 0.7 && best.is_none_or(|b| top > b) {
                        best = Some(top);
                    }
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn places_on_the_ship_and_in_the_world_match() {
        let p = ([10.5, 70.0, -4.5], 37.0);
        let at = [13.2, 71.5, -2.0];
        assert!(near(ashore(p, aboard(p, at)), at));
        assert!(near(ashore(p, [2.0, 0.0, 1.0]), flight::place(&flight::Motion { pos: p.0, yaw: p.1, vel: [0.0; 3], spin: 0.0 }, [2, 0, 1])));
        assert!((between((p.0, 350.0), (p.0, 10.0), 0.5).1.rem_euclid(360.0)).abs() < 1e-9, "the short way round");
    }

    #[test]
    fn decks_carry_and_torches_do_not() {
        assert_eq!(footing("minecraft:oak_planks"), Some(0.0));
        assert_eq!(footing("minecraft:oak_slab[type=bottom,waterlogged=false]"), Some(0.5));
        assert_eq!(footing("minecraft:oak_slab[type=top,waterlogged=false]"), Some(0.0));
        assert_eq!(footing("minecraft:oak_fence[east=false]"), Some(0.0));
        assert_eq!(footing("minecraft:torch"), None);
        assert_eq!(footing("minecraft:white_carpet"), None);
    }

    #[test]
    fn feet_find_the_deck() {
        let deck: HashMap<Cell, f64> = (-3..=3).flat_map(|x| (-3..=3).map(move |z| ([x, 0, z], 0.0))).collect();
        assert_eq!(under(&deck, [0.2, 0.5, 0.0]), Some(0.5));
        assert_eq!(under(&deck, [0.2, 0.1, 0.0]), Some(0.5), "sunk in a little");
        assert_eq!(under(&deck, [0.2, 2.5, 0.0]), Some(0.5), "jumping");
        assert_eq!(under(&deck, [3.7, 0.5, 0.0]), Some(0.5), "on the edge");
        assert_eq!(under(&deck, [4.0, 0.5, 0.0]), None);
        assert_eq!(under(&deck, [0.0, -1.0, 0.0]), None, "below her");
        let bounds = corners(&deck);
        assert_eq!(bounds, [[-3, 0, -3], [3, 0, 3]]);
        let near = |on| is_near(&deck, bounds, on);
        assert!(near([10.5, 2.0, 0.0]) && !near([11.5, 2.0, 0.0]) && !near([0.0, -9.0, 0.0]));
        assert!(near([-11.0, 0.0, 11.0]) && !near([-11.1, 0.0, 0.0]) && near([0.0, 8.0, 0.0]) && !near([0.0, 8.1, 0.0]));
        assert!(!is_near(&HashMap::new(), corners(&HashMap::new()), [0.0; 3]));
    }

    #[test]
    fn a_structure_gets_where_she_is() {
        let from = ([1.0, 70.0, -3.0], 170.0);
        let to = ([2.0, 70.5, -5.0], -172.0);
        let m = drive(from, to, 4).unwrap();
        assert_eq!((m.velocity.x, m.velocity.y, m.velocity.z), (0.25, 0.125, -0.5));
        // (The short way round, and a heading goes the other way than a turn about the line up.)
        assert!((m.degrees + 4.5).abs() < 1e-9);
        assert!((heading(&Turn::about(Direction::Up, 35.0)) + 35.0).abs() < 1e-6);
        assert!(drive(from, ([40.0, 70.0, -3.0], 170.0), 4).is_none());
    }
}
