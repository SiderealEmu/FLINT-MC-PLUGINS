//! The other half of a double door, and what a knock sounds like.

use crate::id_of;
use flint_plugin::{Direction, block_property};

pub fn is_door(block: &str) -> bool {
    id_of(block).ends_with("_door")
}

pub fn is_open(block: &str) -> bool {
    block_property(block, "open") == Some("true")
}

fn clockwise(d: Direction) -> Direction {
    match d {
        Direction::North => Direction::East,
        Direction::East => Direction::South,
        Direction::South => Direction::West,
        _ => Direction::North,
    }
}

/// Where the other half of a double door would be: away from the hinge.
pub fn other_way(block: &str) -> Option<Direction> {
    let right = clockwise(Direction::facing(block)?);
    Some(if block_property(block, "hinge")? == "left" { right } else { right.opposite() })
}

/// Whether two doors side by side make a double door.
pub fn pair(a: &str, b: &str) -> bool {
    let same = |p| block_property(a, p) == block_property(b, p);
    is_door(a) && is_door(b) && same("facing") && same("half") && !same("hinge")
}

pub fn knock(block: &str) -> (&'static str, f32) {
    let id = id_of(block);
    if id == "minecraft:iron_door" {
        ("minecraft:block.metal.hit", 0.7)
    } else if id.contains("copper") {
        ("minecraft:block.copper.hit", 0.8)
    } else {
        ("minecraft:block.wood.hit", 1.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs() {
        let d = |hinge, open| format!("minecraft:oak_door[facing=north,half=lower,hinge={hinge},open={open},powered=false]");
        let (left, right) = (d("left", false), d("right", true));
        assert!(pair(&left, &right) && !pair(&left, &left) && !is_open(&left) && is_open(&right));
        // Looking north, a door hung on the left has its fellow in the east.
        assert_eq!(other_way(&left), Some(Direction::East));
        assert_eq!(other_way(&right), Some(Direction::West));
        assert!(!is_door("minecraft:oak_trapdoor[facing=north]"));
    }
}
