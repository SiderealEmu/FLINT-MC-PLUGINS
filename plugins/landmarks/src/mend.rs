//! What an older version of this plugin built wrong, and what is done about it in places that
//! stand in the world already.
//!
//! Until 0.1.3 the Elder Tree had lanterns that hung from leaves. Leaves hold nothing: as soon
//! as one block of the crown was broken, nearly all of them fell. In its new form there is wood
//! in those spots. An old tree gets it when somebody comes there, and its fallen lanterns come
//! back, once for each tree.

use crate::fight;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use std::collections::HashMap;

/// The lanterns under a leaf, counted from the foot of the pillar inside the trunk (the block
/// under it), as the tree was drawn.
const LANTERNS: [(i32, i32, i32); 16] = [
    (-23, 59, 5),
    (-23, 66, -7),
    (-22, 54, -6),
    (-18, 50, 4),
    (-15, 54, 3),
    (-8, 49, -25),
    (-7, 76, -15),
    (-6, 61, 19),
    (-6, 75, 15),
    (-1, 70, -18),
    (4, 56, 12),
    (12, 49, 9),
    (13, 55, -26),
    (14, 57, -27),
    (14, 65, -2),
    (20, 47, 14),
];
const PILLAR: &str = "minecraft:stripped_oak_log";
/// The pillar goes from 1 to this.
const TOP: i32 = 57;
const WOOD: &str = "minecraft:oak_wood[axis=y]";
/// So many chunks around a player the trunk can be.
const FAR: i32 = 4;
/// How long a player who stays near one spot is left alone after a look, in ticks.
const REST: u64 = 1200;

#[derive(Default)]
pub struct Mender {
    looked: HashMap<i32, (BlockPos, u64)>,
}

/// A place in the tree after quarter turns to the right.
fn turned((x, y, z): (i32, i32, i32), turns: usize) -> (i32, i32, i32) {
    (0..turns).fold((x, y, z), |(x, y, z), _| (-z, y, x))
}

fn is(at: BlockPos, id: &str) -> bool {
    server::get_block(at).split('[').next() == Some(id)
}

fn is_leaf(at: BlockPos) -> bool {
    server::get_block(at).split('[').next().is_some_and(|b| b.ends_with("_leaves"))
}

/// The foot of a tree's pillar in this column, from any height near `y`: as it is by its
/// bottom, and by its top in case somebody dug there.
fn feet(x: i32, y: i32, z: i32) -> Option<[BlockPos; 2]> {
    let pillar = |y: i32| is(BlockPos::new(x, y, z), PILLAR);
    let some = (-130..=130).step_by(TOP as usize - 7).map(|d| y + d).find(|y| pillar(*y))?;
    let bottom = (some - TOP..=some).rev().find(|y| !pillar(*y))?;
    let top = (some..=some + TOP).find(|y| !pillar(*y))?;
    Some([BlockPos::new(x, bottom, z), BlockPos::new(x, top - 1 - TOP, z)])
}

/// How the tree at this foot is turned, by its leaves (or the wood it has instead now).
fn turn_of(foot: BlockPos) -> Option<usize> {
    let fits = |turns: usize| {
        LANTERNS
            .iter()
            .filter(|c| {
                let (x, y, z) = turned(**c, turns);
                let above = foot.offset(x, y + 1, z);
                is_leaf(above) || is(above, "minecraft:oak_wood")
            })
            .count()
    };
    (0..4).map(|t| (fits(t), t)).max().filter(|(n, _)| *n >= 11).map(|(_, t)| t)
}

/// Wood first and everywhere, for the leaves around it move at once. Gives how many lanterns
/// came back.
fn mend(foot: BlockPos, turns: usize) -> usize {
    let spots = LANTERNS.map(|c| turned(c, turns)).map(|(x, y, z)| foot.offset(x, y, z));
    let old: Vec<BlockPos> = spots.into_iter().filter(|s| is_leaf(s.offset(0, 1, 0))).collect();
    for s in &old {
        let _ = server::set_block(s.offset(0, 1, 0), WOOD);
    }
    old.iter().filter(|s| is(**s, "minecraft:air") && server::set_block(**s, "minecraft:lantern[hanging=true]").is_ok()).count()
}

impl Mender {
    pub fn quit(&mut self, player: i32) {
        self.looked.remove(&player);
    }

    /// Look whether somebody is at an Elder Tree that was not looked after yet.
    pub fn look(&mut self, players: &[Player], now: u64) {
        // Hardly ever is anybody at one, and to ask that of all in one command costs far less
        // than a command for each.
        if players.is_empty() || !fight::anyone_in("elder_tree") {
            return;
        }
        for p in players.iter().filter(|p| p.location.dimension == Dimension::Overworld) {
            let here = p.location.block();
            let known = |(at, until): &(BlockPos, u64)| *until > now && (at.x - here.x).abs().max((at.z - here.z).abs()) < 100;
            if self.looked.get(&p.id).is_some_and(known) || !fight::is_in(&p.location, "elder_tree") {
                continue;
            }
            let ends = [-1, 1].map(|s| s * (FAR + 3) * 16);
            if !ends.iter().all(|x| ends.iter().all(|z| server::is_loaded(here.offset(*x, 0, *z)))) {
                continue;
            }
            self.looked.insert(p.id, (here, now + REST));
            let (cx, cz) = (here.x >> 4, here.z >> 4);
            for (x, z) in (-FAR..=FAR).flat_map(|a| (-FAR..=FAR).map(move |b| ((cx + a) * 16, (cz + b) * 16))) {
                let key = format!("mended/elder_tree/{x} {z}");
                let Some(feet) = feet(x, here.y, z).filter(|_| storage::get(&key).is_none()) else { continue };
                let Some((foot, turns)) = feet.into_iter().find_map(|f| Some((f, turn_of(f)?))) else { continue };
                let back = mend(foot, turns);
                let _ = storage::set(&key, "1");
                if back > 0 {
                    log(LogLevel::Info, &format!("the Elder Tree at {x} {} {z} has {back} fallen lanterns back", foot.y));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_turns_are_none() {
        assert_eq!(turned((5, 2, -3), 1), (3, 2, 5));
        assert!(LANTERNS.iter().all(|c| turned(*c, 4) == *c));
    }
}
