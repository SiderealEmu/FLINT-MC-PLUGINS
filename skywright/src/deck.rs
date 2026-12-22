//! Walking on a ship in the air: which of her blocks carry somebody, and how those who stand
//! on her are kept there.
//!
//! The blocks shown in the air are not solid to a client, but a shulker is, and one that
//! rides something may stand anywhere. So the blocks around everybody on foot get an unseen
//! shulker each. A client does not take a player along with what they stand on either: they
//! are pushed, a little each tick, by just as much as keeps them where they are on deck.

use crate::blocks;
use crate::flight;
use crate::hull::{Block, Cell};
use std::collections::HashMap;

/// How far around somebody's feet the ship is solid, sideways and up; and down.
const REACH: i32 = 2;
const DEEP: i32 = 4;
/// What is left of a speed after a tick on ordinary ground, in the air, and upwards.
const GROUND: f64 = 0.6 * 0.91;
const AIR: f64 = 0.91;
const UP: f64 = 0.98;
/// What a standing player falls each tick, only to be stopped by the ground.
const REST: f64 = 0.0784;
/// How far over a climbing deck people are held, so that it does not rise into their feet.
pub const HOVER: f64 = 0.1;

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

/// The solid blocks that somebody whose feet are at `on` could touch next.
pub fn around(solid: &HashMap<Cell, f64>, on: [f64; 3]) -> Vec<Cell> {
    let (x, y, z) = (on[0].round() as i32, on[1].round() as i32, on[2].round() as i32);
    let mut cells = Vec::new();
    for dy in -DEEP..=REACH {
        for dx in -REACH..=REACH {
            for dz in -REACH..=REACH {
                let c = [x + dx, y + dy, z + dz];
                if solid.contains_key(&c) {
                    cells.push(c);
                }
            }
        }
    }
    cells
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

/// Somebody on foot aboard a ship.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walker {
    /// The speed they were last given.
    pub given: [f64; 3],
    /// They weigh nothing while the deck climbs, or it would rise through them.
    pub light: bool,
    /// Where they are on the ship.
    pub on: [f64; 3],
}

impl Walker {
    /// The push that gives them the speed `with` of the deck: what is left of the last one is
    /// theirs already. A deck that climbs takes along who stands on it (`ground`) and holds
    /// them `HOVER` over it; one that sinks they follow by their own weight.
    pub fn push(&mut self, with: [f64; 3], ground: bool) -> [f64; 3] {
        let keep = if ground && !self.light { GROUND } else { AIR };
        let climbs = with[1] > 0.0;
        let mut up = 0.0;
        let mut more = 0.0;
        if climbs && (self.light || ground) {
            up = with[1];
            if !self.light {
                (up, more) = (up + HOVER, REST);
            }
        }
        self.light = up > 0.0;
        let want = [with[0], up, with[2]];
        let by = [want[0] - keep * self.given[0], want[1] + more - UP * self.given[1], want[2] - keep * self.given[2]];
        self.given = want;
        by
    }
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
        assert_eq!(around(&deck, [0.0, 0.5, 0.0]).len(), 25);
    }

    /// The client's own sums for somebody who stands still: each tick the push is added, they
    /// move, and part of the speed is lost.
    #[test]
    fn pushes_move_people_as_far_as_the_deck() {
        for ground in [true, false] {
            let (mut walker, mut speed, mut at, mut deck) = (Walker::default(), 0.0, 0.0, 0.0);
            for t in 0..60 {
                let v = if t < 40 { 0.01 * t as f64 } else { 0.0 };
                speed += walker.push([v, 0.0, 0.0], ground)[0];
                at += speed;
                deck += v;
                assert!((at - deck as f64).abs() < 1e-9, "tick {t}: {at} {deck}");
                speed *= if ground { GROUND } else { AIR };
            }
        }
        // Up: standing, then weightless and held over the deck.
        let (mut walker, mut speed, mut at, mut deck) = (Walker::default(), -REST, 0.0, 0.0);
        for t in 0..40 {
            speed += walker.push([0.0, 0.2, 0.0], t == 0)[1];
            at += speed;
            deck += 0.2;
            assert!((at - deck - HOVER).abs() < 1e-9, "tick {t}: {at} {deck}");
            speed *= UP;
        }
        speed += walker.push([0.0; 3], false)[1];
        assert!(speed.abs() < 1e-9 && !walker.light, "and at rest when she is");
    }
}
