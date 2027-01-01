//! Houses of the players' own. Whoever has helped Maren gets a set of stakes, and marks out a plot
//! near the fire with it. What stands there is theirs to build: this only keeps the plot for them,
//! and looks whether they have a roof over their heads (`room`).

use crate::land;
use flint_plugin::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, VecDeque};

/// Half of a plot without its middle: 17 by 17 blocks.
pub const HALF: i32 = 8;
/// From how near the fire to how far a plot may be.
pub const NEAR: f64 = 20.0;
pub const FAR: f64 = 100.0;
/// How far below its ground a plot goes.
const DEEP: i32 = 12;
/// A room has at least so much floor.
const FLOOR: usize = 9;
/// No room is looked at further than so many blocks.
const MOST: usize = 4000;

/// What a house is asked for (`home <what>` in a quest).
pub const ASKS: [&str; 5] = ["room", "door", "bed", "chest", "light"];

/// Somebody's plot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    /// What its owner is called.
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Who lives there too: uuid and name.
    pub with: Vec<(String, String)>,
    /// The stakes.
    pub props: Vec<[i32; 3]>,
}

impl Home {
    pub fn holds(&self, at: &BlockPos) -> bool {
        at.dimension == Dimension::Overworld && self.covers(at.x, at.z, 0) && at.y >= self.y - DEEP
    }

    /// Whether a column is on the plot, or within so many blocks of it.
    pub fn covers(&self, x: i32, z: i32, margin: i32) -> bool {
        (x - self.x).abs().max((z - self.z).abs()) <= HALF + margin
    }

    pub fn middle(&self) -> Location {
        Dimension::Overworld.at(self.x as f64 + 0.5, self.y as f64 + 1.0, self.z as f64 + 0.5)
    }

    /// The columns of its rim, and whether each is a corner.
    fn rim(&self) -> impl Iterator<Item = (i32, i32, bool)> + '_ {
        land::columns(self.x, self.z, HALF, 1).filter_map(|(x, z)| {
            let (ex, ez) = ((x - self.x).abs() == HALF, (z - self.z).abs() == HALF);
            (ex || ez).then_some((x, z, ex && ez))
        })
    }

    /// Puts up the stakes, wherever nothing is in their way.
    pub fn stake(&mut self) {
        let d = Dimension::Overworld;
        for (x, z, corner) in self.rim().collect::<Vec<_>>() {
            if !corner && ((x - self.x) % 4 != 0 || (z - self.z) % 4 != 0) {
                continue;
            }
            let Some(g) = land::ground(d, x, z).filter(|g| !g.wet && !g.built && (g.y - self.y).abs() <= 8) else { continue };
            for (k, block) in ["minecraft:oak_fence", "minecraft:torch"].into_iter().enumerate().take(1 + corner as usize) {
                let at = d.block(x, g.y + 1 + k as i32, z);
                if !land::open(&server::get_block(at)) || server::set_block(at, block).is_err() {
                    break;
                }
                self.props.push([at.x, at.y, at.z]);
            }
        }
    }

    /// Takes the stakes away, if they are still there; `corners`: those stay.
    pub fn unstake(&mut self, corners: bool) {
        let d = Dimension::Overworld;
        let (x, z) = (self.x, self.z);
        for p in std::mem::take(&mut self.props).into_iter().rev() {
            if corners && (p[0] - x).abs() == HALF && (p[2] - z).abs() == HALF {
                continue;
            }
            let at = d.block(p[0], p[1], p[2]);
            if matches!(land::short(&server::get_block(at)), "oak_fence" | "torch") {
                let _ = server::set_block(at, "minecraft:air");
            }
        }
    }

    /// Draws its rim for one player.
    pub fn outline(&self, p: &Player) {
        for (x, z, corner) in self.rim().filter(|c| c.2 || (c.0 + c.1) % 2 == 0) {
            let y = server::highest_block(Dimension::Overworld, x, z).unwrap_or(self.y).clamp(self.y - 6, self.y + 6);
            let at = Dimension::Overworld.at(x as f64 + 0.5, y as f64 + 1.2, z as f64 + 0.5);
            let _ = server::spawn_particle("minecraft:happy_villager", at, if corner { 3 } else { 1 }, Vec3::new(0.05, if corner { 0.5 } else { 0.05 }, 0.05), 0.0, Some(p.id));
        }
    }
}

/// What is round somebody who stands in their house.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub has: BTreeSet<&'static str>,
    /// Where it is open to the sky or to the outside.
    pub gap: Option<BlockPos>,
}

/// What a block is to a room.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Piece {
    /// It keeps the weather out.
    wall: bool,
    what: Option<&'static str>,
}

impl Piece {
    /// Whether things are kept in it.
    pub fn stores(&self) -> bool {
        self.what == Some("chest")
    }
}

/// What a block is, by its name; `solid` and `lit` as the server has it.
pub fn piece(block: &str, solid: bool, lit: bool) -> Piece {
    let id = land::short(block);
    let chest = id.ends_with("chest") || id == "barrel" || id.ends_with("shulker_box");
    let what = if id.ends_with("_door") {
        Some("door")
    } else if id.ends_with("_bed") {
        Some("bed")
    } else if chest && id != "ender_chest" {
        Some("chest")
    } else if lit && !matches!(id, "lava" | "fire") {
        Some("light")
    } else {
        None
    };
    // (A door that stands open is a door all the same.)
    let wall = what == Some("door") || !land::open(block) && solid;
    Piece { wall, what }
}

fn seen(at: BlockPos) -> Piece {
    let block = server::get_block(at);
    if matches!(land::short(&block), "air" | "cave_air") {
        return Piece::default();
    }
    let info = server::get_block_info(&block);
    piece(&block, info.as_ref().is_none_or(|i| i.solid), info.is_some_and(|i| i.light > 6))
}

/// Looks round from where somebody stands: goes through all that is open until there are walls. `sky`: whether there is
/// nothing over a block. It ends at the first place that lies open.
pub fn room(from: BlockPos, home: &Home, look: &dyn Fn(BlockPos) -> Piece, sky: &dyn Fn(BlockPos) -> bool) -> Room {
    let mut known: HashMap<(i32, i32, i32), Piece> = HashMap::new();
    let mut piece = |p: BlockPos| *known.entry((p.x, p.y, p.z)).or_insert_with(|| look(p));
    let mut out = Room::default();
    // (In a bed one stands in the block over it.)
    let Some(start) = (0..=1).map(|k| from.offset(0, k, 0)).find(|p| !piece(*p).wall) else { return out };
    let mut been = std::collections::HashSet::from([(start.x, start.y, start.z)]);
    let mut open = VecDeque::from([start]);
    let mut floor = 0;
    while let Some(at) = open.pop_front() {
        if !home.holds(&at) || been.len() > MOST || sky(at) {
            out.gap = Some(at);
            return out;
        }
        out.has.extend(piece(at).what);
        for (dx, dy, dz) in [(0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)] {
            let next = at.offset(dx, dy, dz);
            let there = piece(next);
            if there.wall {
                out.has.extend(there.what);
                floor += (dy == -1) as usize;
            } else if been.insert((next.x, next.y, next.z)) {
                open.push_back(next);
            }
        }
    }
    if floor >= FLOOR {
        out.has.insert("room");
    }
    out
}

/// The same in the world.
pub fn look_round(p: &Player, home: &Home) -> Room {
    let tops = std::cell::RefCell::new(HashMap::new());
    let sky = |at: BlockPos| *tops.borrow_mut().entry((at.x, at.z)).or_insert_with(|| server::highest_block(at.dimension, at.x, at.z).unwrap_or(i32::MIN)) <= at.y;
    room(p.location.block(), home, &seen, &sky)
}

/// The other half of what takes up two blocks.
pub fn other_half(at: &BlockPos, block: &str) -> Option<BlockPos> {
    let id = land::short(block);
    if id.ends_with("_bed") {
        let (x, z) = if block.contains("facing=north") { (0, -1) } else if block.contains("facing=south") { (0, 1) } else if block.contains("facing=west") { (-1, 0) } else { (1, 0) };
        let k = if block.contains("part=head") { -1 } else { 1 };
        return Some(at.offset(x * k, 0, z * k));
    }
    let tall = id.ends_with("_door") || block.contains("half=lower") || block.contains("half=upper");
    tall.then(|| at.offset(0, if block.contains("half=upper") { -1 } else { 1 }, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32, z: i32) -> BlockPos {
        Dimension::Overworld.block(x, y, z)
    }

    /// A hut with three by three blocks of floor, whose walls are two high.
    fn hut(p: BlockPos) -> &'static str {
        match (p.x.abs().max(p.z.abs()), p.y) {
            (_, ..=63) => "minecraft:dirt",
            (..=2, 66) => "minecraft:oak_planks",
            (2, 64..=65) if p.x == 0 && p.z == 2 => "minecraft:oak_door[half=lower,open=true]",
            (2, 64..=65) => "minecraft:oak_planks",
            (1, 64) if p.x == 1 && p.z == 1 => "minecraft:torch",
            (1, 64) if p.x == -1 && p.z == 1 => "minecraft:chest[facing=north]",
            _ => "minecraft:air",
        }
    }

    fn look(hole: BlockPos) -> Room {
        let home = Home { y: 63, ..Home::default() };
        let block = |p: BlockPos| if p == hole { "minecraft:air" } else { hut(p) };
        let sky = |p: BlockPos| (p.y..70).all(|y| land::open(block(at(p.x, y, p.z))));
        room(at(0, 64, 0), &home, &|p| { let b = block(p); piece(b, !b.ends_with("torch"), b.ends_with("torch")) }, &sky)
    }

    #[test]
    fn a_room_has_walls_and_a_roof() {
        let r = look(at(0, 99, 0));
        assert_eq!((r.gap, r.has), (None, BTreeSet::from(["room", "door", "chest", "light"])));
        // A hole in the roof, and one in the wall.
        assert_eq!(look(at(1, 66, 0)).gap.map(|g| g.x), Some(1));
        let r = look(at(2, 65, 0));
        assert!(r.gap.is_some_and(|g| g.x == 3) && !r.has.contains("room"), "{r:?}");
    }

    #[test]
    fn plots_have_rims_and_halves_belong_together() {
        let h = Home { x: 100, y: 64, z: -50, ..Home::default() };
        assert!(h.holds(&at(108, 64, -58)) && !h.holds(&at(109, 64, -50)) && !h.holds(&at(100, 20, -50)) && h.covers(110, -50, 2));
        assert_eq!(h.rim().count(), 64);
        assert_eq!(other_half(&at(0, 64, 0), "minecraft:red_bed[facing=west,part=foot]"), Some(at(-1, 64, 0)));
        assert_eq!(other_half(&at(0, 65, 0), "minecraft:oak_door[facing=west,half=upper]"), Some(at(0, 64, 0)));
        assert_eq!(other_half(&at(0, 65, 0), "minecraft:chest[facing=west]"), None);
    }
}
