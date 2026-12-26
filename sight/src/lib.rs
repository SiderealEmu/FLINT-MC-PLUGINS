//! Whether a player can see a mob. A boss's bar waits for that, so that nobody learns what is
//! behind a wall from it.

use flint_plugin::{BlockPos, Location, Player, RayStops, RayTarget, Vec3, server};
use std::collections::HashMap;

/// See-through blocks one look goes through at most (a field of tall grass has many).
const THROUGH: usize = 32;

/// Which players saw which mobs, and when they last did.
pub struct Sight {
    kept: u64,
    last: HashMap<(i32, i32), u64>,
    /// The tick `tall` is of, and how tall each mob looked at is: the same for all who look.
    tick: u64,
    tall: HashMap<i32, f64>,
}

impl Sight {
    /// A mob that went out of sight still counts as seen for `kept` ticks: long enough for a
    /// pillar in the way.
    pub fn new(kept: u64) -> Sight {
        Sight { kept, last: HashMap::new(), tick: 0, tall: HashMap::new() }
    }

    /// The player knows of the mob without seeing it: it was announced to them.
    pub fn told(&mut self, player: i32, mob: i32, now: u64) {
        self.last.insert((player, mob), now);
    }

    /// Whether the player sees the mob that stands at `at`, or did a moment ago.
    pub fn sees(&mut self, player: &Player, mob: i32, at: &Location, now: u64) -> bool {
        if self.tick != now {
            self.tick = now;
            self.last.retain(|_, last| now < *last + self.kept);
            self.tall.clear();
        }
        let seen = player.location.dimension == at.dimension && in_view_of(player, *self.tall.entry(mob).or_insert_with(|| height(mob, at)), at);
        if seen {
            self.last.insert((player.id, mob), now);
        }
        seen || self.last.contains_key(&(player.id, mob))
    }
}

/// Whether nothing is between a player's eyes and some part of a mob. It does not matter
/// which way the player looks.
pub fn in_view(player: &Player, mob: i32, at: &Location) -> bool {
    player.location.dimension == at.dimension && in_view_of(player, height(mob, at), at)
}

/// How high the eyes of a mob that stands at `at` are.
fn height(mob: i32, at: &Location) -> f64 {
    server::eye_location(mob).map_or(1.6, |e| e.y - at.y).max(0.3)
}

/// `in_view` of a mob as tall as that.
fn in_view_of(player: &Player, tall: f64, at: &Location) -> bool {
    let eyes = player.eyes();
    let (dx, dz) = (at.x - eyes.x, at.z - eyes.z);
    let far = dx.hypot(dz).max(0.01);
    // To its left and right, as the player sees it, but not beyond its body.
    let (sx, sz) = (-dz / far * tall * 0.15, dx / far * tall * 0.15);
    [(0.0, 1.0), (0.0, 0.5), (1.0, 0.75), (-1.0, 0.75), (0.0, 0.1)]
        .into_iter()
        .any(|(side, up)| clear(eyes, at.offset(sx * side, tall * up, sz * side)))
}

/// Whether a look from one point to another meets only what can be seen through.
fn clear(from: Location, to: Location) -> bool {
    let whole = from.distance(&to);
    if whole < 0.01 {
        return true;
    }
    let way = Vec3::new((to.x - from.x) / whole, (to.y - from.y) / whole, (to.z - from.z) / whole);
    let mut gone = 0.0;
    for _ in 0..THROUGH {
        let start = from.offset(way.x * gone, way.y * gone, way.z * gone);
        let Some(hit) = server::raycast(start, way, whole - gone, RayStops::BLOCKS, None) else { return true };
        let RayTarget::Block(b) = hit.target else { return true };
        if !see_through(&b.block, server::get_block_info(&b.block).is_none_or(|i| i.solid)) {
            return false;
        }
        gone = gone.max(leaves(&from, &way, &b.pos)) + 0.001;
        if gone >= whole {
            return true;
        }
    }
    false
}

/// Whether a block hides nothing: what one can walk through, and glass and bars.
fn see_through(block: &str, solid: bool) -> bool {
    let id = block.split(['[', '{']).next().unwrap_or(block);
    let glass = (id.contains("glass") && !id.ends_with("tinted_glass")) || id.ends_with("_bars") || id.ends_with("chain");
    glass || (!solid && !id.ends_with("powder_snow"))
}

/// How far along a line it leaves the space of a block it goes through.
fn leaves(from: &Location, way: &Vec3, block: &BlockPos) -> f64 {
    let side = |from: f64, way: f64, low: i32| match way {
        w if w > 1e-9 => (low as f64 + 1.0 - from) / w,
        w if w < -1e-9 => (low as f64 - from) / w,
        _ => f64::INFINITY,
    };
    side(from.x, way.x, block.x).min(side(from.y, way.y, block.y)).min(side(from.z, way.z, block.z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flint_plugin::Dimension;

    #[test]
    fn walls_hide_and_glass_does_not() {
        for (block, solid) in [("minecraft:glass", true), ("minecraft:red_stained_glass_pane[north=true]", true), ("minecraft:iron_bars", true), ("minecraft:short_grass", false), ("minecraft:oak_door[open=true]", false)] {
            assert!(see_through(block, solid), "{block}");
        }
        for (block, solid) in [("minecraft:stone", true), ("minecraft:tinted_glass", true), ("minecraft:oak_leaves", true), ("minecraft:powder_snow", false)] {
            assert!(!see_through(block, solid), "{block}");
        }
    }

    #[test]
    fn a_line_leaves_a_block_on_its_far_side() {
        let from = Location::new(0.5, 0.5, 0.5);
        let block = |x, y, z| BlockPos { dimension: Dimension::Overworld, x, y, z };
        assert!((leaves(&from, &Vec3::new(1.0, 0.0, 0.0), &block(3, 0, 0)) - 3.5).abs() < 1e-9);
        assert!((leaves(&from, &Vec3::new(0.0, 0.0, -1.0), &block(0, 0, -2)) - 2.5).abs() < 1e-9);
        let d = 0.5f64.sqrt();
        assert!((leaves(&from, &Vec3::new(d, d, 0.0), &block(1, 1, 0)) - 1.5 / d).abs() < 1e-9);
    }
}
