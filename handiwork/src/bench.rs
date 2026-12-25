//! The kinds of benches, and where on each of them its items lie.
//!
//! Places are in sixteenths of the bench's block, as it is when its front is to the north (z = 0).
//! `quarter` turns all of it: 0 north, 1 east, 2 south, 3 west.

/// A bench.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Furnace,
    BlastFurnace,
    Smoker,
    CraftingTable,
    SmithingTable,
    CartographyTable,
    Loom,
    FletchingTable,
    Jukebox,
    Crafter,
    BrewingStand,
    Anvil,
    Grindstone,
    Stonecutter,
    EnchantingTable,
}

/// Where what is on a bench can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// The block holds it.
    Block,
    /// It lies on the screen of whoever works there, and goes back to them.
    Screen,
    Nothing,
}

/// In which place the parts and items of a bench are, for their light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    Front,
    Above,
}

/// How a bench stands in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bench {
    pub kind: Kind,
    pub quarter: u8,
    pub lit: bool,
    /// It stands so that one can lay things on it. (A crafter can lie on its side.)
    pub upright: bool,
}

impl Kind {
    pub const ALL: [Kind; 15] = [
        Kind::Furnace,
        Kind::BlastFurnace,
        Kind::Smoker,
        Kind::CraftingTable,
        Kind::SmithingTable,
        Kind::CartographyTable,
        Kind::Loom,
        Kind::FletchingTable,
        Kind::Jukebox,
        Kind::Crafter,
        Kind::BrewingStand,
        Kind::Anvil,
        Kind::Grindstone,
        Kind::Stonecutter,
        Kind::EnchantingTable,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Furnace => "furnace",
            Kind::BlastFurnace => "blast_furnace",
            Kind::Smoker => "smoker",
            Kind::CraftingTable => "crafting_table",
            Kind::SmithingTable => "smithing_table",
            Kind::CartographyTable => "cartography_table",
            Kind::Loom => "loom",
            Kind::FletchingTable => "fletching_table",
            Kind::Jukebox => "jukebox",
            Kind::Crafter => "crafter",
            Kind::BrewingStand => "brewing_stand",
            Kind::Anvil => "anvil",
            Kind::Grindstone => "grindstone",
            Kind::Stonecutter => "stonecutter",
            Kind::EnchantingTable => "enchanting_table",
        }
    }

    /// The game's blocks that are such a bench.
    pub fn blocks(self) -> &'static [&'static str] {
        match self {
            Kind::Furnace => &["minecraft:furnace"],
            Kind::BlastFurnace => &["minecraft:blast_furnace"],
            Kind::Smoker => &["minecraft:smoker"],
            Kind::CraftingTable => &["minecraft:crafting_table"],
            Kind::SmithingTable => &["minecraft:smithing_table"],
            Kind::CartographyTable => &["minecraft:cartography_table"],
            Kind::Loom => &["minecraft:loom"],
            Kind::FletchingTable => &["minecraft:fletching_table"],
            Kind::Jukebox => &["minecraft:jukebox"],
            Kind::Crafter => &["minecraft:crafter"],
            Kind::BrewingStand => &["minecraft:brewing_stand"],
            Kind::Anvil => &["minecraft:anvil", "minecraft:chipped_anvil", "minecraft:damaged_anvil"],
            Kind::Grindstone => &["minecraft:grindstone"],
            Kind::Stonecutter => &["minecraft:stonecutter"],
            Kind::EnchantingTable => &["minecraft:enchanting_table"],
        }
    }

    pub fn keeps(self) -> Keeps {
        match self {
            Kind::Furnace | Kind::BlastFurnace | Kind::Smoker | Kind::Jukebox | Kind::Crafter | Kind::BrewingStand => Keeps::Block,
            Kind::FletchingTable => Keeps::Nothing,
            _ => Keeps::Screen,
        }
    }

    /// The model of what stands out of it.
    pub fn part(self, lit: bool) -> Option<&'static str> {
        Some(match (self, lit) {
            (Kind::Furnace, true) => "furnace_lit",
            (Kind::BlastFurnace, true) => "blast_furnace_lit",
            (Kind::Smoker, true) => "smoker_lit",
            (Kind::Crafter | Kind::BrewingStand | Kind::Anvil | Kind::Grindstone | Kind::Stonecutter | Kind::EnchantingTable, _) => return None,
            _ => self.name(),
        })
    }

    /// Where its parts are.
    pub fn room(self) -> Room {
        match self {
            Kind::Furnace | Kind::BlastFurnace | Kind::Smoker | Kind::Loom => Room::Front,
            _ => Room::Above,
        }
    }

    /// Where its items are, if a block there would hide them. (They lie on a loom, for one.)
    pub fn items_room(self) -> Option<Room> {
        match self {
            Kind::Furnace | Kind::BlastFurnace | Kind::Smoker => Some(Room::Front),
            Kind::Stonecutter | Kind::EnchantingTable => None,
            _ => Some(Room::Above),
        }
    }
}

/// The bench a block is, by its state as the server writes it.
pub fn read(block: &str) -> Option<Bench> {
    let (id, state) = block.split_once('[').unwrap_or((block, ""));
    let kind = Kind::ALL.into_iter().find(|k| k.blocks().contains(&id))?;
    let of = |key: &str| state.trim_end_matches(']').split(',').find_map(|p| p.strip_prefix(key)?.strip_prefix('='));
    let (faces, upright) = match of("orientation").and_then(|o| o.split_once('_')) {
        Some((front, top)) => (Some(front), top == "up"),
        None => (of("facing"), true),
    };
    let quarter = match faces {
        Some("east") => 1,
        Some("south") => 2,
        Some("west") => 3,
        _ => 0,
    };
    Some(Bench { kind, quarter, lit: of("lit") == Some("true"), upright })
}

/// From which side somebody looks at a block, `x` and `z` from its middle.
pub fn side_of(x: f64, z: f64) -> u8 {
    match (x.abs() > z.abs(), x > 0.0, z > 0.0) {
        (true, true, _) => 1,
        (true, false, _) => 3,
        (false, _, true) => 2,
        _ => 0,
    }
}

/// Turns a place about the middle of the block.
pub fn turned(at: [f32; 3], quarter: u8) -> [f32; 3] {
    let (x, z) = (at[0] - 8.0, at[2] - 8.0);
    let (x, z) = match quarter % 4 {
        1 => (-z, x),
        2 => (-x, -z),
        3 => (z, -x),
        _ => (x, z),
    };
    [x + 8.0, at[1], z + 8.0]
}

/// How an item is put somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Flat things on their side, others as they are placed.
    Lies,
    /// Upright, its picture to the front.
    Stands,
}

/// A place for the items of one slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The middle of what it stands on.
    pub at: [f32; 3],
    pub way: Way,
    /// How wide a flat item is there.
    pub size: f32,
    /// How many of a stack are shown, and how far apart.
    pub pieces: usize,
    pub apart: f32,
}

const fn lies(x: f32, y: f32, z: f32, size: f32) -> Place {
    Place { at: [x, y, z], way: Way::Lies, size, pieces: 1, apart: 0.0 }
}

const fn row(at: [f32; 3], way: Way, size: f32) -> Place {
    Place { at, way, size, pieces: 3, apart: 3.1 }
}

/// Where a crafting table's result floats.
pub const RESULT: Place = Place { at: [8.0, 20.0, 8.0], way: Way::Stands, size: 6.0, pieces: 1, apart: 0.0 };

/// Three rows of three, the first at the far left of who stands at the front.
fn grid(slot: usize, y: f32, step: f32, size: f32) -> Option<Place> {
    let (r, c) = ((slot / 3) as f32, (slot % 3) as f32);
    (slot < 9).then(|| lies(8.0 + (1.0 - c) * step, y, 8.0 + (1.0 - r) * step, size))
}

/// Where the items of a slot go. (Slots are counted as the screen or the block counts them.)
pub fn place(kind: Kind, slot: usize) -> Option<Place> {
    Some(match (kind, slot) {
        // In the mouth, in the fire, and on the shelf.
        (Kind::Furnace | Kind::BlastFurnace | Kind::Smoker, 0) => row([8.0, 9.0, -1.9], Way::Stands, 4.8),
        (Kind::Furnace | Kind::BlastFurnace | Kind::Smoker, 1) => row([8.0, 0.5, -3.4], Way::Stands, 4.8),
        (Kind::Furnace | Kind::BlastFurnace | Kind::Smoker, 2) => Place { apart: 4.0, ..row([8.0, 9.0, -5.0], Way::Lies, 4.0) },
        (Kind::CraftingTable, n) => return grid(n, 16.4, 4.0, 3.8),
        (Kind::Crafter, n) => return grid(n, 16.0, 3.2, 3.0),
        // From the left, as on the screen: template, piece, metal.
        (Kind::SmithingTable, n @ 0..=2) => lies(12.7 - n as f32 * 4.7, 16.5, 8.0, 4.4),
        (Kind::CartographyTable, 0) => lies(10.5, 16.3, 6.5, 7.0),
        (Kind::CartographyTable, 1) => lies(4.0, 16.3, 5.5, 5.0),
        (Kind::Loom, n @ 0..=2) => lies(12.6 - n as f32 * 4.6, 16.0, 8.0, 4.4),
        (Kind::BrewingStand, 3) => Place { at: [8.0, 14.5, 8.0], way: Way::Stands, size: 5.0, pieces: 1, apart: 0.0 },
        (Kind::Anvil, 0) => lies(8.0, 16.0, 11.6, 7.0),
        (Kind::Anvil, 1) => lies(8.0, 16.0, 4.2, 6.0),
        (Kind::Grindstone, 0) => lies(8.0, 16.0, 10.6, 6.0),
        (Kind::Grindstone, 1) => lies(8.0, 16.0, 5.0, 6.0),
        (Kind::Stonecutter, 0) => lies(8.0, 9.0, 4.2, 6.0),
        (Kind::EnchantingTable, 0) => lies(10.8, 12.0, 3.2, 6.0),
        (Kind::EnchantingTable, 1) => lies(4.6, 12.0, 3.0, 4.2),
        _ => return None,
    })
}

/// How many pieces are shown of a stack.
pub fn pieces(count: u8, most: usize) -> usize {
    (match count {
        0 => 0,
        1 => 1,
        2..=16 => 2,
        _ => 3,
    })
    .min(most)
}

/// How far piece `i` of `n` is from the middle: sideways, and to the front.
pub fn beside(i: usize, n: usize, apart: f32) -> [f32; 2] {
    let x = (i as f32 - (n as f32 - 1.0) / 2.0) * apart;
    // Every other one stands a little further back.
    [x, if n > 1 && i % 2 == 0 { 0.45 } else { -0.35 * (n > 1) as u8 as f32 }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_read() {
        let b = read("minecraft:furnace[facing=west,lit=true]").unwrap();
        assert_eq!((b.kind, b.quarter, b.lit, b.upright), (Kind::Furnace, 3, true, true));
        let b = read("minecraft:crafter[crafting=false,orientation=south_up,triggered=false]").unwrap();
        assert_eq!((b.quarter, b.upright), (2, true));
        assert!(!read("minecraft:crafter[crafting=false,orientation=down_east,triggered=false]").unwrap().upright);
        assert_eq!(read("minecraft:crafting_table").unwrap().quarter, 0);
        assert_eq!(read("minecraft:chipped_anvil[facing=east]").unwrap().kind, Kind::Anvil);
        assert_eq!(read("minecraft:stone"), None);
    }

    #[test]
    fn a_recipe_reads_the_right_way_from_every_side() {
        // Who stands at a side sees the first slot at the far left, and the third at the far right.
        for (quarter, far, left) in [(0u8, [0.0, 1.0], [1.0, 0.0]), (1, [-1.0, 0.0], [0.0, 1.0]), (2, [0.0, -1.0], [-1.0, 0.0]), (3, [1.0, 0.0], [0.0, -1.0])] {
            let at = |slot| turned(place(Kind::CraftingTable, slot).unwrap().at, quarter);
            let along = |p: [f32; 3], d: [f32; 2]| (p[0] - 8.0) * d[0] + (p[2] - 8.0) * d[1];
            assert_eq!((along(at(0), far), along(at(0), left)), (4.0, 4.0), "{quarter}");
            assert_eq!((along(at(2), far), along(at(2), left)), (4.0, -4.0), "{quarter}");
            assert_eq!((along(at(6), far), along(at(6), left)), (-4.0, 4.0), "{quarter}");
        }
    }

    #[test]
    fn sides_are_those_of_the_quarters() {
        for q in 0..4 {
            let front = turned([8.0, 0.0, -20.0], q);
            assert_eq!(side_of(front[0] as f64 - 8.0, front[2] as f64 - 8.0), q);
        }
    }

    #[test]
    fn a_hearth_holds_what_is_put_in() {
        // The mouths are ten wide: three pieces fit.
        for slot in [0, 1] {
            let p = place(Kind::Furnace, slot).unwrap();
            for i in 0..3 {
                let x = p.at[0] + beside(i, 3, p.apart)[0];
                assert!(x - p.size / 2.0 > 2.4 && x + p.size / 2.0 < 13.6, "{x}");
            }
        }
        assert_eq!([0, 1, 2, 16, 17, 64].map(|c| pieces(c, 3)), [0, 1, 2, 2, 3, 3]);
        assert_eq!(beside(0, 1, 3.0), [0.0, 0.0]);
    }
}
