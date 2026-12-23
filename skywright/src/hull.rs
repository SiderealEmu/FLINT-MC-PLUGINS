//! A ship's hull: which blocks belong to it, how much hot air it can hold, and what of it
//! can be seen.
//!
//! Places on a ship are whole-block offsets from its helm, as the ship stood when it was
//! launched.

use crate::blocks;
use std::collections::{HashMap, HashSet, VecDeque};

pub type Cell = [i32; 3];

/// The most blocks a ship may have.
pub const MAX_BLOCKS: usize = 1280;
/// How far a ship may reach from its helm.
pub const REACH: i32 = 48;
/// Cells of hot air one ember box can keep warm.
pub const CELLS_PER_BOX: usize = 150;

pub const SIDES: [Cell; 6] = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];

pub fn add(a: Cell, b: Cell) -> Cell {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// One block of a ship.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub at: Cell,
    pub state: String,
    /// What the block held (a chest's items), as SNBT.
    pub data: Option<String>,
    /// Ember boxes and engines: fuel left, in furnace ticks. Mainsprings: how far wound.
    pub charge: f64,
}

#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// More than `MAX_BLOCKS` blocks hang together.
    TooBig,
    TooWide,
    TwoHelms,
}

/// Every block that hangs together with the helm at [0, 0, 0], sides touching. The land and
/// chocks (and a harbour's bells and lookouts) are left behind.
pub fn gather(mut look: impl FnMut(Cell) -> String) -> Result<Vec<(Cell, String)>, Trouble> {
    let mut seen: HashSet<Cell> = HashSet::from([[0; 3]]);
    let mut queue = VecDeque::from([[0; 3]]);
    let mut out = Vec::new();
    while let Some(c) = queue.pop_front() {
        let state = look(c);
        if c != [0; 3] {
            if blocks::is_land(&state) || blocks::stays(&state) {
                continue;
            }
            if blocks::id(&state) == blocks::HELM {
                return Err(Trouble::TwoHelms);
            }
        }
        if c.iter().any(|v| v.abs() > REACH) {
            return Err(Trouble::TooWide);
        }
        out.push((c, state));
        if out.len() > MAX_BLOCKS {
            return Err(Trouble::TooBig);
        }
        for s in SIDES {
            let n = add(c, s);
            if seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    Ok(out)
}

/// The cells that hold warm air: empty places it cannot rise or drift out of. Hot air goes
/// up and sideways, never down, so an envelope may be open underneath.
pub fn pockets(hull: &[Block]) -> HashSet<Cell> {
    let tight: HashSet<Cell> = hull.iter().filter(|b| blocks::is_full(&b.state)).map(|b| b.at).collect();
    if tight.is_empty() {
        return HashSet::new();
    }
    let edge = |i: usize, far: bool| {
        let vs = tight.iter().map(|c| c[i]);
        if far { vs.max().unwrap() + 1 } else { vs.min().unwrap() - 1 }
    };
    let lo = [edge(0, false), edge(1, false), edge(2, false)];
    let hi = [edge(0, true), edge(1, true), edge(2, true)];
    let inside = |c: &Cell| (0..3).all(|i| c[i] >= lo[i] && c[i] <= hi[i]);
    // Start from the open sky around the hull (its sides and top) and walk the air's way
    // backwards: what can drift into a leak leaks too.
    let mut leaks: HashSet<Cell> = HashSet::new();
    let mut queue = VecDeque::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                let c = [x, y, z];
                if x == lo[0] || x == hi[0] || z == lo[2] || z == hi[2] || y == hi[1] {
                    leaks.insert(c);
                    queue.push_back(c);
                }
            }
        }
    }
    while let Some(c) = queue.pop_front() {
        for s in SIDES {
            if s == [0, 1, 0] {
                continue; // air above a leak does not sink into it
            }
            let n = add(c, s);
            if inside(&n) && !tight.contains(&n) && leaks.insert(n) {
                queue.push_back(n);
            }
        }
    }
    let mut held = HashSet::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                let c = [x, y, z];
                if !tight.contains(&c) && !leaks.contains(&c) {
                    held.insert(c);
                }
            }
        }
    }
    held
}

/// The pockets of air of a hull, with how many ember boxes stand under (or in) each.
fn bags(hull: &[Block]) -> Vec<(Vec<Cell>, usize)> {
    let held = pockets(hull);
    let full: HashSet<Cell> = hull.iter().filter(|b| blocks::is_full(&b.state)).map(|b| b.at).collect();
    let mut bag_of: HashMap<Cell, usize> = HashMap::new();
    let mut bags: Vec<(Vec<Cell>, usize)> = Vec::new();
    for &start in &held {
        if bag_of.contains_key(&start) {
            continue;
        }
        let n = bags.len();
        let mut cells = vec![start];
        let mut done = 0;
        bag_of.insert(start, n);
        while done < cells.len() {
            for s in SIDES {
                let m = add(cells[done], s);
                if held.contains(&m) && !bag_of.contains_key(&m) {
                    bag_of.insert(m, n);
                    cells.push(m);
                }
            }
            done += 1;
        }
        bags.push((cells, 0));
    }
    for b in hull.iter().filter(|b| blocks::id(&b.state) == blocks::EMBER_BOX) {
        let mut c = add(b.at, [0, 1, 0]);
        for _ in 0..REACH * 2 {
            if let Some(&n) = bag_of.get(&c) {
                bags[n].1 += 1;
                break;
            }
            if full.contains(&c) {
                break;
            }
            c[1] += 1;
        }
    }
    bags
}

/// How many cells of air the ship's ember boxes can heat: those of every pocket an ember
/// box stands under (or in), up to what the boxes under it can manage.
pub fn heated_cells(hull: &[Block]) -> usize {
    bags(hull).iter().map(|(cells, boxes)| cells.len().min(boxes * CELLS_PER_BOX)).sum()
}

/// The blocks that can be seen from somewhere: not walled in on all six sides, by other
/// blocks or by the hot air of a bag, which nobody looks into. (One with a window in it is
/// looked into.)
pub fn visible(hull: &[Block]) -> Vec<usize> {
    let mut walls: HashSet<Cell> = hull.iter().filter(|b| blocks::hides(&b.state)).map(|b| b.at).collect();
    let windows: HashSet<Cell> = hull.iter().filter(|b| blocks::is_full(&b.state) && !blocks::hides(&b.state)).map(|b| b.at).collect();
    for (cells, _) in bags(hull).iter().filter(|(_, boxes)| *boxes > 0) {
        if !cells.iter().any(|c| SIDES.iter().any(|s| windows.contains(&add(*c, *s)))) {
            walls.extend(cells);
        }
    }
    (0..hull.len()).filter(|&i| SIDES.iter().any(|s| !walls.contains(&add(hull[i].at, *s)))).collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn block(at: Cell, state: &str) -> Block {
        Block { at, state: state.into(), data: None, charge: 0.0 }
    }

    /// A helm on a plank deck, an ember box beside it, and a cloth envelope `n` wide inside
    /// and `n` high above, open underneath.
    pub fn balloon(n: i32) -> Vec<Block> {
        let mut out = vec![block([0, 0, 0], "skywright:helm[facing=south]"), block([0, 0, -1], "skywright:ember_box")];
        for x in -1..=1 {
            for z in -2..=1 {
                out.push(block([x, -1, z], "minecraft:oak_planks"));
            }
        }
        let r = n / 2;
        for y in 4..4 + n {
            for x in -r - 1..=r + 1 {
                for z in -r - 1..=r + 1 {
                    if x.abs() == r + 1 || z.abs() == r + 1 {
                        out.push(block([x, y, z], blocks::SAILCLOTH));
                    }
                }
            }
        }
        for x in -r - 1..=r + 1 {
            for z in -r - 1..=r + 1 {
                out.push(block([x, 4 + n, z], blocks::SAILCLOTH));
            }
        }
        out
    }

    #[test]
    fn an_envelope_open_below_holds_its_air() {
        assert_eq!(pockets(&balloon(5)).len(), 125);
        assert_eq!(heated_cells(&balloon(5)), 125);
        // One box cannot heat a bigger one all through.
        assert_eq!(heated_cells(&balloon(7)), CELLS_PER_BOX);
    }

    #[test]
    fn a_hole_in_the_top_lets_it_all_out_and_one_in_the_side_what_is_below() {
        let mut b = balloon(5);
        b.retain(|c| c.at != [0, 9, 0]);
        assert_eq!(pockets(&b).len(), 0);
        let mut b = balloon(5);
        b.retain(|c| c.at != [3, 6, 0]);
        // The two layers above the hole's still hold.
        assert_eq!(pockets(&b).len(), 50);
    }

    #[test]
    fn no_ember_box_below_means_no_heat() {
        let mut b = balloon(5);
        b.retain(|c| blocks::id(&c.state) != blocks::EMBER_BOX);
        assert_eq!(heated_cells(&b), 0);
    }

    #[test]
    fn gathering_leaves_the_land_and_chocks_and_refuses_too_much() {
        let world = |c: Cell| match c {
            [0, 0, 0] => "skywright:helm[facing=north]".to_string(),
            [x, -1, 0] if (-2..=2).contains(&x) => "minecraft:oak_planks".into(),
            [3, -1, 0] => blocks::CHOCK.into(),
            [x, -1, 0] if x > 3 => "minecraft:oak_planks".into(),
            [_, y, _] if y < -1 => "minecraft:grass_block[snowy=false]".into(),
            _ => "minecraft:air".into(),
        };
        assert_eq!(gather(world).unwrap().len(), 6);
        assert_eq!(gather(|c| if c == [0; 3] { "skywright:helm".into() } else { "minecraft:oak_planks".into() }), Err(Trouble::TooBig));
        assert_eq!(gather(|c| if c[1] == 0 && c[2] == 0 { "minecraft:oak_planks".into() } else { "minecraft:air".into() }), Err(Trouble::TooWide));
        assert_eq!(gather(|c| if c[0] == 1 { "skywright:helm".into() } else { "minecraft:air".into() }), Err(Trouble::TwoHelms));
    }

    #[test]
    fn walled_in_blocks_are_not_seen() {
        let mut cube = Vec::new();
        for x in 0..3 {
            for y in 0..3 {
                for z in 0..3 {
                    cube.push(block([x, y, z], "minecraft:oak_planks"));
                }
            }
        }
        assert_eq!(visible(&cube).len(), 26);
    }

    #[test]
    fn what_hangs_inside_a_bag_is_not_seen_but_the_bag_is() {
        let mut ship = balloon(5);
        let bag = visible(&ship).len();
        assert_eq!(bag, ship.len());
        let held = pockets(&ship);
        let mid = *held.iter().find(|c| SIDES.iter().all(|s| held.contains(&add(**c, *s)))).unwrap();
        ship.push(block(mid, "minecraft:white_wool"));
        assert_eq!(visible(&ship).len(), bag);
        // Behind glass it would be.
        let i = ship.iter().position(|b| blocks::is_full(&b.state) && blocks::id(&b.state) != blocks::EMBER_BOX && SIDES.iter().any(|s| held.contains(&add(b.at, *s)))).unwrap();
        ship[i].state = "minecraft:glass".into();
        assert_eq!(visible(&ship).len(), bag + 1);
    }
}
