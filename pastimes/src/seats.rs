//! Which blocks one can sit on, how high, and which way one looks then.

use crate::config::Config;
use crate::id_of;
use flint_plugin::{BlockPos, Direction, block_property};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Stairs: a chair with a back to it.
    Chair,
    Slab,
    /// A log that lies, or a stump.
    Log,
    Carpet,
    /// Hay, and what the owner allows besides.
    Block,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub kind: Kind,
    /// How high above the block's underside one sits.
    pub high: f64,
    /// The ways one can look from it.
    pub ways: Vec<Direction>,
}

const ROUND: [Direction; 4] = [Direction::North, Direction::East, Direction::South, Direction::West];

fn is_log(id: &str) -> bool {
    ["_log", "_stem", "_wood", "_hyphae", ":bamboo_block", ":stripped_bamboo_block"].iter().any(|end| id.ends_with(end)) && !matches!(id, "minecraft:mushroom_stem" | "minecraft:melon_stem" | "minecraft:pumpkin_stem")
}

fn is_carpet(id: &str) -> bool {
    id.ends_with("_carpet") && !matches!(id, "minecraft:moss_carpet" | "minecraft:pale_moss_carpet")
}

fn lies(block: &str) -> bool {
    is_log(id_of(block)) && matches!(block_property(block, "axis"), Some("x" | "z"))
}

fn is_air(block: &str) -> bool {
    matches!(id_of(block), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:light")
}

/// What kind of seat a block would be if all around it were right.
fn seat(block: &str, cfg: &Config) -> Option<Seat> {
    let id = id_of(block);
    let is = |list: &[String]| list.iter().any(|l| l == id);
    if is(&cfg.sit_never) || block_property(block, "waterlogged") == Some("true") {
        return None;
    }
    let s = |kind, high, ways: &[Direction]| Some(Seat { kind, high, ways: ways.to_vec() });
    if id.ends_with("_stairs") {
        let back = Direction::facing(block)?;
        return (block_property(block, "half") == Some("bottom")).then(|| Seat { kind: Kind::Chair, high: 0.5, ways: vec![back.opposite()] });
    }
    if id.ends_with("_slab") {
        return match block_property(block, "type")? {
            "bottom" => s(Kind::Slab, 0.5, &ROUND),
            "top" => s(Kind::Slab, 1.0, &ROUND),
            _ => None,
        };
    }
    if is_log(id) {
        return match block_property(block, "axis") {
            Some("x") => s(Kind::Log, 1.0, &[Direction::North, Direction::South]),
            Some("z") => s(Kind::Log, 1.0, &[Direction::East, Direction::West]),
            _ => s(Kind::Log, 1.0, &ROUND),
        };
    }
    if is_carpet(id) {
        return s(Kind::Carpet, 1.0 / 16.0, &ROUND);
    }
    if id == "minecraft:hay_block" || is(&cfg.sit_also) {
        return s(Kind::Block, 1.0, &ROUND);
    }
    None
}

/// Whether one can sit on `block`, which is at `at`. Staircases, roofs, floors and trees are no seats,
/// though they are made of the same blocks. `world` tells the block at a place, `solid` whether
/// a block is in somebody's way.
pub fn find(at: BlockPos, block: &str, cfg: &Config, world: impl Fn(BlockPos) -> String, solid: impl Fn(&str) -> bool) -> Option<Seat> {
    let seat = seat(block, cfg)?;
    let up = at.offset(0, 1, 0);
    if !is_air(&world(up)) || seat.high > 0.5 && solid(&world(up.offset(0, 1, 0))) {
        return None;
    }
    let beside = |like: &dyn Fn(&str) -> bool| ROUND.iter().filter(|d| like(&world(at.next(**d)))).count();
    let under = || world(at.offset(0, -1, 0));
    let good = match seat.kind {
        Kind::Chair => {
            let back = seat.ways[0].opposite();
            let step = |p: BlockPos| {
                let b = world(p);
                id_of(&b).ends_with("_stairs") && block_property(&b, "half") == Some("bottom") && Direction::facing(&b) == Some(back)
            };
            !step(at.next(back).offset(0, 1, 0)) && !step(at.next(back.opposite()).offset(0, -1, 0))
        }
        // A bench is a row of them; more is a floor.
        Kind::Slab => beside(&|b| id_of(b).ends_with("_slab") && block_property(b, "type") == block_property(block, "type")) <= 2,
        Kind::Carpet => {
            let u = under();
            beside(&|b| is_carpet(id_of(b))) <= 2 && !["_fence", "_wall", "_pane", ":iron_bars"].iter().any(|t| id_of(&u).ends_with(t))
        }
        Kind::Log if !lies(block) => !is_log(id_of(&under())) && beside(&|b| is_log(id_of(b))) == 0,
        // A raft or a floor of trunks is none.
        Kind::Log => beside(&|b| lies(b)) <= 2,
        Kind::Block => true,
    };
    good.then_some(seat)
}

/// Of the ways one can look, the one nearest to `to` (from the seat, east and south).
pub fn look(ways: &[Direction], to: (f64, f64)) -> Direction {
    let toward = |d: &Direction| {
        let (x, _, z) = d.step();
        x as f64 * to.0 + z as f64 * to.1
    };
    ways.iter().copied().max_by(|a, b| toward(a).total_cmp(&toward(b))).unwrap_or(Direction::South)
}

pub fn yaw(d: Direction) -> f32 {
    match d {
        Direction::West => 90.0,
        Direction::North => 180.0,
        Direction::East => -90.0,
        _ => 0.0,
    }
}

/// How far from the block's middle one sits, the way one looks: before the back of a chair, and
/// near the edge of what the legs hang down from.
pub fn forward(kind: Kind) -> f64 {
    match kind {
        Kind::Chair => 0.2,
        Kind::Carpet => 0.0,
        _ => 0.15,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn at(blocks: &[(i32, i32, i32, &str)]) -> Option<Seat> {
        let m: HashMap<_, _> = blocks.iter().map(|(x, y, z, b)| ((*x, *y, *z), format!("minecraft:{b}"))).collect();
        let world = |p: BlockPos| m.get(&(p.x, p.y, p.z)).cloned().unwrap_or("minecraft:air".into());
        let origin = BlockPos::new(0, 0, 0);
        find(origin, &world(origin), &Config::default(), world, |b| !is_air(b))
    }

    const STAIR: &str = "oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]";
    const SLAB: &str = "oak_slab[type=bottom,waterlogged=false]";

    #[test]
    fn chairs_look_away_from_their_back() {
        let s = at(&[(0, 0, 0, STAIR)]).unwrap();
        assert_eq!((s.kind, s.high, s.ways), (Kind::Chair, 0.5, vec![Direction::South]));
        // Two chairs beside each other are a bench.
        assert!(at(&[(0, 0, 0, STAIR), (1, 0, 0, STAIR)]).is_some());
    }

    #[test]
    fn staircases_and_roofs_are_no_chairs() {
        assert!(at(&[(0, 0, 0, STAIR), (0, 1, -1, STAIR)]).is_none());
        assert!(at(&[(0, 0, 0, STAIR), (0, -1, 1, STAIR)]).is_none());
        assert!(at(&[(0, 0, 0, &STAIR.replace("bottom", "top"))]).is_none());
        assert!(at(&[(0, 0, 0, STAIR), (0, 1, 0, "stone")]).is_none());
    }

    #[test]
    fn benches_are_seats_and_floors_are_not() {
        assert!(at(&[(0, 0, 0, SLAB), (1, 0, 0, SLAB), (-1, 0, 0, SLAB)]).is_some());
        assert!(at(&[(0, 0, 0, SLAB), (1, 0, 0, SLAB), (-1, 0, 0, SLAB), (0, 0, 1, SLAB)]).is_none());
        assert!(at(&[(0, 0, 0, "oak_slab[type=double,waterlogged=false]")]).is_none());
        // A cloth on a fence post is a table.
        assert!(at(&[(0, 0, 0, "red_carpet"), (0, -1, 0, "oak_fence[east=false]")]).is_none());
        assert!(at(&[(0, 0, 0, "red_carpet"), (0, -1, 0, "stone")]).is_some());
    }

    #[test]
    fn logs_that_lie_and_stumps_but_no_trees() {
        let lying = at(&[(0, 0, 0, "stripped_spruce_log[axis=z]"), (0, 0, 1, "stripped_spruce_log[axis=z]")]).unwrap();
        assert_eq!(lying.ways, [Direction::East, Direction::West]);
        assert!(at(&[(0, 0, 0, "oak_log[axis=y]")]).is_some());
        assert!(at(&[(0, 0, 0, "oak_log[axis=y]"), (0, -1, 0, "oak_log[axis=y]")]).is_none());
        assert!(at(&[(0, 0, 0, "oak_log[axis=y]"), (0, 1, 0, "oak_log[axis=y]")]).is_none());
        assert!(at(&[(0, 0, 0, "melon_stem[age=3]")]).is_none());
        // Room for the head as well.
        assert!(at(&[(0, 0, 0, "oak_log[axis=x]"), (0, 2, 0, "stone")]).is_none());
    }

    #[test]
    fn one_looks_at_the_fire() {
        assert_eq!(look(&[Direction::East, Direction::West], (-3.0, 1.0)), Direction::West);
        assert_eq!(look(&ROUND, (0.5, -2.0)), Direction::North);
    }
}
