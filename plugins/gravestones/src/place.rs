//! Where a gravestone can stand: near where somebody died, on firm ground and within reach.

use flint_plugin::prelude::*;

/// What there is to know of a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Nothing, or grass and the like that a stone may take the place of.
    Open,
    Water,
    Lava,
    /// Nothing a stone may take the place of.
    Taken,
    /// The same, and a stone can stand on it.
    Ground,
}

/// How far below them the bottom of the water may be; from farther up it goes to the surface instead.
const DIVE: i32 = 8;

pub fn spot(pos: BlockPos) -> Spot {
    let block = server::get_block(pos);
    match block.split('[').next().unwrap_or_default() {
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => Spot::Open,
        "minecraft:water" | "minecraft:bubble_column" | "minecraft:seagrass" | "minecraft:tall_seagrass" | "minecraft:kelp" | "minecraft:kelp_plant" => Spot::Water,
        "minecraft:lava" => Spot::Lava,
        // (Fire goes out for it.)
        "minecraft:fire" | "minecraft:soul_fire" => Spot::Open,
        _ => match server::get_block_info(&block) {
            Some(i) if i.replaceable && server::get_fluid(pos).is_none() => Spot::Open,
            Some(i) if i.solid => Spot::Ground,
            _ => Spot::Taken,
        },
    }
}

type At = (i32, i32, i32);

/// The nearest place for a stone to one who died at `at`; `low` and `high` are the world's lowest and highest blocks.
pub fn find(at: At, low: i32, high: i32, see: &impl Fn(At) -> Spot) -> Option<At> {
    let (x, _, z) = at;
    let mut y = at.1.clamp(low, high);
    match see((x, y, z)) {
        Spot::Open => {
            while y > low && see((x, y - 1, z)) == Spot::Open {
                y -= 1;
            }
            // Nothing below but the void.
            if y == low {
                return None;
            }
            match see((x, y - 1, z)) {
                Spot::Water => return find((x, y - 1, z), low, high, see),
                Spot::Lava => return shore((x, y, z), low, high, see),
                _ => {}
            }
        }
        Spot::Water => {
            let floor = (1..=DIVE).find(|d| y - d < low || see((x, y - d, z)) != Spot::Water);
            if let Some(d) = floor
                && y - d >= low
                && see((x, y - d, z)) != Spot::Open
            {
                y -= d - 1;
            } else {
                while y < high && see((x, y, z)) == Spot::Water {
                    y += 1;
                }
                // (Ice, or a roof: right below it.)
                if see((x, y, z)) != Spot::Open {
                    y -= 1;
                }
            }
        }
        Spot::Lava => {
            while y < high && see((x, y, z)) == Spot::Lava {
                y += 1;
            }
            return shore((x, y, z), low, high, see);
        }
        Spot::Taken | Spot::Ground => {}
    }
    let free = |p: At| matches!(see(p), Spot::Open | Spot::Water);
    if free((x, y, z)) {
        return Some((x, y, z));
    }
    // In a doorway, on a rail, or in a wall: beside it, on the ground if there is any.
    near((x, y, z), 3, low, high, |p| free(p) && see((p.0, p.1 - 1, p.2)) == Spot::Ground).or_else(|| near((x, y, z), 3, low, high, free)).or_else(|| (y..=high).map(|y| (x, y, z)).find(|p| free(*p)))
}

/// Beside lava: on ground that is near, or else on top of it.
fn shore(at: At, low: i32, high: i32, see: &impl Fn(At) -> Spot) -> Option<At> {
    let dry = |p: At| see(p) == Spot::Open;
    near(at, 5, low, high, |p| dry(p) && see((p.0, p.1 - 1, p.2)) == Spot::Ground).or_else(|| dry(at).then_some(at)).or_else(|| near(at, 3, low, high, dry))
}

/// The nearest place that is right, at most so far away.
fn near(at: At, far: i32, low: i32, high: i32, right: impl Fn(At) -> bool) -> Option<At> {
    let mut all: Vec<(i32, At)> = Vec::new();
    for dx in -far..=far {
        for dz in -far..=far {
            for dy in -2..=2i32 {
                all.push((dx * dx + dz * dz + 2 * dy * dy + i32::from(dy < 0), (at.0 + dx, at.1 + dy, at.2 + dz)));
            }
        }
    }
    all.sort();
    all.into_iter().map(|(_, p)| p).find(|p| (low..=high).contains(&p.1) && right(*p))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground up to y 9, and what `more` says above it.
    fn on(more: impl Fn(At) -> Option<Spot>) -> impl Fn(At) -> Spot {
        move |p| more(p).unwrap_or(if p.1 < 10 { Spot::Ground } else { Spot::Open })
    }

    fn found(at: At, see: impl Fn(At) -> Spot) -> Option<At> {
        find(at, 0, 99, &see)
    }

    #[test]
    fn where_they_died() {
        assert_eq!(found((3, 10, 4), on(|_| None)), Some((3, 10, 4)));
    }

    #[test]
    fn who_dies_in_the_air_lies_below() {
        assert_eq!(found((3, 60, 4), on(|_| None)), Some((3, 10, 4)));
    }

    #[test]
    fn nothing_is_replaced_that_somebody_built() {
        let rail = on(|p| (p == (0, 10, 0)).then_some(Spot::Taken));
        let at = found((0, 10, 0), rail).unwrap();
        assert!(at != (0, 10, 0) && at.1 == 10, "{at:?}");
        let wall = on(|p| (p.0.abs() <= 5 && p.2.abs() <= 5 && p.1 < 30).then_some(Spot::Ground));
        assert_eq!(found((0, 12, 0), wall), Some((0, 30, 0)), "in the middle of a hill");
    }

    #[test]
    fn water() {
        let sea = |deep: i32| on(move |p| if p.1 < 40 - deep { Some(Spot::Ground) } else { (p.1 < 40).then_some(Spot::Water) });
        assert_eq!(found((0, 35, 0), sea(10)), Some((0, 30, 0)), "the bottom is near");
        assert_eq!(found((0, 35, 0), sea(30)), Some((0, 40, 0)), "too deep: on the surface");
        assert_eq!(found((0, 50, 0), sea(4)), Some((0, 36, 0)), "fallen into the water");
        assert_eq!(found((0, 30, 0), on(|p| Some(if p.1 < 40 { Spot::Water } else { Spot::Ground }))), Some((0, 39, 0)), "under ice");
    }

    #[test]
    fn lava() {
        let lake = |wide: i32| on(move |p| (p.0.abs() <= wide && p.2.abs() <= wide && (5..10).contains(&p.1)).then_some(Spot::Lava));
        let at = found((0, 6, 0), lake(3)).unwrap();
        assert!(at.1 == 10 && at.0.abs().max(at.2.abs()) == 4, "on the shore: {at:?}");
        assert_eq!(found((0, 6, 0), lake(20)), Some((0, 10, 0)), "far from any: on top");
    }

    #[test]
    fn the_void() {
        assert_eq!(found((0, -30, 0), |_| Spot::Open), None);
    }
}
