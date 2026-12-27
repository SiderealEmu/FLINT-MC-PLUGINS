//! Whether a room is a greenhouse: closed on all sides, with a roof of glass under the sky.
//!
//! The room is found from the weather glass that stands in it, as air would flow. This looks at a
//! copy of the land around it ([`Grid`]) and knows nothing of the server.

use std::collections::VecDeque;

/// What a kind of block is to the air in a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    /// Air flows through it: plants, water, a chest, a fence.
    Open,
    Wall,
    Glass,
}

/// A box of land: how large it is, what kinds of blocks there are, and which kind stands where, by
/// x, then z, then y.
pub struct Grid {
    pub size: [i32; 3],
    /// What each kind is, and whether it gives warmth.
    pub kinds: Vec<(Is, bool)>,
    pub blocks: Vec<u16>,
}

impl Grid {
    /// Which kind stands there; none outside the box.
    pub fn id(&self, p: [i32; 3]) -> Option<u16> {
        let inside = (0..3).all(|i| p[i] >= 0 && p[i] < self.size[i]);
        inside.then(|| self.blocks[(p[0] + (p[2] + p[1] * self.size[2]) * self.size[0]) as usize])
    }
    fn kind(&self, p: [i32; 3]) -> Option<(Is, bool)> {
        self.id(p).map(|n| self.kinds[n as usize])
    }
}

/// Some places of a box: a bit for each, as a room is looked up for every plant that grows near it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cells {
    size: [i32; 3],
    bits: Vec<u64>,
    count: usize,
}

impl Cells {
    fn new(size: [i32; 3]) -> Cells {
        let places: usize = size.iter().map(|n| *n as usize).product();
        Cells { size, bits: vec![0; places.div_ceil(64)], count: 0 }
    }
    fn bit(&self, p: [i32; 3]) -> Option<(usize, u64)> {
        let inside = (0..3).all(|i| p[i] >= 0 && p[i] < self.size[i]);
        let n = || (p[0] + (p[2] + p[1] * self.size[2]) * self.size[0]) as usize;
        inside.then(n).map(|n| (n / 64, 1 << (n % 64)))
    }
    /// True if it was not among them yet.
    fn insert(&mut self, p: [i32; 3]) -> bool {
        let Some((word, bit)) = self.bit(p) else { return false };
        let new = self.bits[word] & bit == 0;
        self.bits[word] |= bit;
        self.count += new as usize;
        new
    }
    pub fn contains(&self, p: [i32; 3]) -> bool {
        self.bit(p).is_some_and(|(word, bit)| self.bits[word] & bit != 0)
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Room {
    Closed(Found),
    /// The air gets out here, into the open.
    Leaks([i32; 3]),
    /// It goes on beyond the box, or is larger than allowed.
    TooLarge,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub cells: Cells,
    /// How much of its ceiling is glass, 0 to 1.
    pub glass: f32,
    pub warm: bool,
    /// The places right under the glass, where there should be daylight.
    pub panes: Vec<[i32; 3]>,
}

const WAYS: [[i32; 3]; 6] = [[0, 1, 0], [0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

/// `roofed(x, y, z)`: whether something lies over a place that is above everything in the box.
pub fn explore(grid: &Grid, from: [i32; 3], most: usize, mut roofed: impl FnMut([i32; 3]) -> bool) -> Room {
    // The highest thing that closes each column. Whatever is above it stands in the open.
    let [w, _, d] = grid.size;
    let mut lid = vec![-1; (w * d) as usize];
    for (y, layer) in grid.blocks.chunks_exact(lid.len()).enumerate() {
        for (top, kind) in lid.iter_mut().zip(layer) {
            if grid.kinds[*kind as usize].0 != Is::Open {
                *top = y as i32;
            }
        }
    }
    let mut found = Found { cells: Cells::new(grid.size), ..Default::default() };
    let mut ceiling = 0;
    let mut next = VecDeque::from([from]);
    found.cells.insert(from);
    while let Some(p) = next.pop_front() {
        if p[1] > lid[(p[0] + p[2] * w) as usize] && !roofed(p) {
            // Through a hole in the roof the floor sees the sky already: the hole is what they look for.
            let beside = WAYS[2..].iter().map(|w| [p[0] + w[0], p[2] + w[2]]).map(|[x, z]| if x < 0 || z < 0 || x >= w || z >= d { -1 } else { lid[(x + z * w) as usize] });
            return Room::Leaks([p[0], beside.min().unwrap_or(-1).max(p[1]), p[2]]);
        }
        for way in WAYS {
            let q = [p[0] + way[0], p[1] + way[1], p[2] + way[2]];
            let Some((is, warm)) = grid.kind(q) else { return Room::TooLarge };
            found.warm |= warm;
            match is {
                Is::Open => {
                    if found.cells.insert(q) {
                        next.push_back(q);
                    }
                }
                _ if way[1] == 1 => {
                    ceiling += 1;
                    if is == Is::Glass {
                        found.panes.push(p);
                    }
                }
                _ => {}
            }
        }
        if found.cells.len() > most {
            return Room::TooLarge;
        }
    }
    found.glass = found.panes.len() as f32 / ceiling.max(1) as f32;
    Room::Closed(found)
}

/// How much of the ceiling has to be glass.
pub const GLASS: f32 = 0.5;

/// Whether a block closes a room, by its name alone; none where its shape has to say.
pub fn by_name(block: &str) -> Option<Is> {
    let id = crate::id_of(block);
    let name = id.split_once(':').map_or(id, |b| b.1);
    let ends = |list: &[&str]| list.iter().any(|w| name.ends_with(w));
    match name {
        "air" | "cave_air" | "void_air" | "water" | "lava" | "weather_glass" => Some(Is::Open),
        "tinted_glass" => Some(Is::Wall),
        _ if name.contains("glass") || ends(&["_window", "_window_pane"]) => Some(Is::Glass),
        // Doors are taken for shut, or a greenhouse would stop with everyone who goes in.
        _ if ends(&["door", "_gate"]) => Some(Is::Wall),
        _ if ends(&["_fence", "_wall", "_bars", "chest", "chain", "lantern", "campfire"]) => Some(Is::Open),
        _ => None,
    }
}

/// By its shape: whatever is as wide and deep, or as wide and high, as a block closes a room.
pub fn by_shape(boxes: &[[f64; 6]]) -> Is {
    let full = |b: &[f64; 6], i: usize| b[i] <= 0.01 && b[i + 3] >= 0.99;
    if boxes.iter().any(|b| (0..3).filter(|i| full(b, *i)).count() >= 2) { Is::Wall } else { Is::Open }
}

/// Whether it keeps a greenhouse warm.
pub fn warms(block: &str) -> bool {
    let id = crate::id_of(block);
    let lit = || flint_plugin::block_property(block, "lit") == Some("true");
    match id {
        "minecraft:lava" | "minecraft:magma_block" | "minecraft:fire" | "minecraft:soul_fire" | "minecraft:lava_cauldron" => true,
        "minecraft:campfire" | "minecraft:soul_campfire" | "minecraft:furnace" | "minecraft:blast_furnace" | "minecraft:smoker" => lit(),
        "create:blaze_burner" | "create:lit_blaze_burner" => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room of 5 by 5 with 3 blocks of air, a floor, walls and a glass roof, in the middle of open land.
    fn house(change: impl Fn([i32; 3]) -> Option<u16>) -> Grid {
        let size = [13, 9, 13];
        let mut blocks = Vec::new();
        for y in 0..size[1] {
            for z in 0..size[2] {
                for x in 0..size[0] {
                    let (dx, dz) = ((x - 6i32).abs(), (z - 6i32).abs());
                    let kind = match y {
                        0..=1 => 1,
                        2..=4 if dx.max(dz) == 3 => 1,
                        5 if dx.max(dz) <= 3 => 2,
                        _ => 0,
                    };
                    blocks.push(change([x, y, z]).unwrap_or(kind));
                }
            }
        }
        Grid { size, kinds: vec![(Is::Open, false), (Is::Wall, false), (Is::Glass, false), (Is::Open, true)], blocks }
    }
    const MIDDLE: [i32; 3] = [6, 2, 6];

    #[test]
    fn a_closed_room_with_a_glass_roof() {
        let Room::Closed(f) = explore(&house(|_| None), MIDDLE, 999, |_| false) else { panic!("it is closed") };
        assert_eq!((f.cells.len(), f.glass, f.warm), (75, 1.0, false));
        assert!(f.panes.len() == 25 && f.panes.contains(&[6, 4, 6]));
        let Room::Closed(f) = explore(&house(|p| (p == [5, 2, 5]).then_some(3)), MIDDLE, 999, |_| false) else { panic!("it is closed") };
        assert!(f.warm);
    }

    #[test]
    fn cells_are_told_apart() {
        let mut c = Cells::new([5, 4, 7]);
        assert!(c.is_empty() && c.insert([4, 3, 6]) && c.insert([0, 1, 0]) && !c.insert([0, 1, 0]) && !c.insert([5, 0, 0]));
        let all = (-1..=5).flat_map(|x| (-1..=4).flat_map(move |y| (-1..=7).map(move |z| [x, y, z])));
        assert_eq!(all.filter(|p| c.contains(*p)).collect::<Vec<_>>(), [[0, 1, 0], [4, 3, 6]]);
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn a_hole_is_found_where_it_is() {
        // In the roof: right below it.
        let hole = explore(&house(|p| (p == [7, 5, 6]).then_some(0)), MIDDLE, 999, |_| false);
        assert_eq!(hole, Room::Leaks([7, 5, 6]));
        // In a wall: just outside.
        let hole = explore(&house(|p| (p == [9, 3, 6]).then_some(0)), MIDDLE, 999, |_| false);
        assert_eq!(hole, Room::Leaks([10, 3, 6]));
        assert_eq!(explore(&house(|_| None), MIDDLE, 40, |_| false), Room::TooLarge);
        // Under a high cave ceiling the same hole leads on and on.
        assert_eq!(explore(&house(|p| (p == [9, 3, 6]).then_some(0)), MIDDLE, 9999, |_| true), Room::TooLarge);
    }

    #[test]
    fn what_closes_a_room() {
        assert_eq!(by_name("minecraft:oak_door[open=true]"), Some(Is::Wall));
        assert_eq!(by_name("minecraft:glass_pane[east=true]"), Some(Is::Glass));
        assert_eq!(by_name("minecraft:tinted_glass"), Some(Is::Wall));
        assert_eq!(by_name("minecraft:stone"), None);
        assert_eq!(by_shape(&[]), Is::Open);
        assert_eq!(by_shape(&[[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]]), Is::Wall);
        assert_eq!(by_shape(&[[0.0625, 0.0, 0.0625, 0.9375, 0.875, 0.9375]]), Is::Open);
        assert!(warms("minecraft:furnace[facing=north,lit=true]") && !warms("minecraft:campfire[lit=false]"));
    }
}
