//! Which pieces of furniture there are, and how those that stand side by side join.

use flint_plugin::{BlockPos, Direction, block_property};

/// Every wood: its name in ids, what players read, and the picture of its stripped trunk.
pub const WOODS: [(&str, &str, &str); 12] = [
    ("oak", "Oak", "stripped_oak_log"),
    ("spruce", "Spruce", "stripped_spruce_log"),
    ("birch", "Birch", "stripped_birch_log"),
    ("jungle", "Jungle", "stripped_jungle_log"),
    ("acacia", "Acacia", "stripped_acacia_log"),
    ("dark_oak", "Dark Oak", "stripped_dark_oak_log"),
    ("mangrove", "Mangrove", "stripped_mangrove_log"),
    ("cherry", "Cherry", "stripped_cherry_log"),
    ("pale_oak", "Pale Oak", "stripped_pale_oak_log"),
    ("bamboo", "Bamboo", "stripped_bamboo_block"),
    ("crimson", "Crimson", "stripped_crimson_stem"),
    ("warped", "Warped", "stripped_warped_stem"),
];

pub const COLOURS: [(&str, &str); 16] = [
    ("white", "White"),
    ("light_gray", "Light Gray"),
    ("gray", "Gray"),
    ("black", "Black"),
    ("brown", "Brown"),
    ("red", "Red"),
    ("orange", "Orange"),
    ("yellow", "Yellow"),
    ("lime", "Lime"),
    ("green", "Green"),
    ("cyan", "Cyan"),
    ("light_blue", "Light Blue"),
    ("blue", "Blue"),
    ("purple", "Purple"),
    ("magenta", "Magenta"),
    ("pink", "Pink"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Chair,
    Stool,
    Table,
    Shelf,
    Cabinet,
    Sofa,
    TableLamp,
    FloorLamp,
    HangingLamp,
    WallLamp,
}

impl Kind {
    pub const ALL: [Kind; 10] = [Kind::Chair, Kind::Stool, Kind::Table, Kind::Shelf, Kind::Cabinet, Kind::Sofa, Kind::TableLamp, Kind::FloorLamp, Kind::HangingLamp, Kind::WallLamp];

    /// Its name, which ids end with.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Chair => "chair",
            Kind::Stool => "stool",
            Kind::Table => "table",
            Kind::Shelf => "display_shelf",
            Kind::Cabinet => "cabinet",
            Kind::Sofa => "sofa",
            Kind::TableLamp => "table_lamp",
            Kind::FloorLamp => "floor_lamp",
            Kind::HangingLamp => "hanging_lamp",
            Kind::WallLamp => "wall_lamp",
        }
    }

    /// What kind of piece a block of ours is.
    pub fn of(block: &str) -> Option<Kind> {
        let name = crate::id_of(block).strip_prefix("joinery:")?;
        Kind::ALL.into_iter().find(|k| name.strip_suffix(k.name()).is_some_and(|rest| rest.is_empty() || rest.ends_with('_')))
    }

    pub fn is_lamp(self) -> bool {
        matches!(self, Kind::TableLamp | Kind::FloorLamp | Kind::HangingLamp | Kind::WallLamp)
    }

    pub fn is_seat(self) -> bool {
        matches!(self, Kind::Chair | Kind::Stool | Kind::Sofa)
    }

    /// Whether it changes with what stands beside it.
    pub fn joins(self) -> bool {
        matches!(self, Kind::Table | Kind::Sofa)
    }
}

const ROUND: [Direction; 4] = [Direction::North, Direction::East, Direction::South, Direction::West];

/// How many quarters to the right of the north a way is.
pub fn quarter(d: Direction) -> usize {
    ROUND.iter().position(|r| *r == d).unwrap_or(0)
}

/// Two properties of a block and the values they should have.
pub type Look = [(&'static str, &'static str); 2];

fn way(quarter: usize) -> &'static str {
    ["north", "east", "south", "west"][quarter % 4]
}

/// How `block` at `at` should look for what stands beside it. `beside` tells the block of ours at a
/// place, if it may join there. None: it does not join at all.
pub fn look(at: BlockPos, block: &str, beside: impl Fn(BlockPos) -> Option<String>) -> Option<Look> {
    match Kind::of(block)? {
        Kind::Table => {
            let id = crate::id_of(block);
            let joined = ROUND.map(|d| beside(at.next(d)).is_some_and(|b| crate::id_of(&b) == id));
            // (The grain runs the same way in all of them: they are turned half round at most, and so two of
            // the ways have shapes of their own.)
            let (legs, turned) = match joined {
                [false, false, false, false] => ("4", 0),
                [false, false, true, false] => ("2", 0),
                [true, false, false, false] => ("2", 2),
                [false, true, false, false] => ("2_side", 0),
                [false, false, false, true] => ("2_side", 2),
                // One leg is left in the outer corner.
                [false, true, true, false] => ("1", 0),
                [true, false, false, true] => ("1", 2),
                [false, false, true, true] => ("1_side", 0),
                [true, true, false, false] => ("1_side", 2),
                _ => ("0", 0),
            };
            Some([("legs", legs), ("facing", way(turned))])
        }
        Kind::Sofa => {
            let facing = Direction::facing(block)?;
            let q = quarter(facing);
            let joined = |turn: usize| beside(at.next(ROUND[(q + turn) % 4])).is_some_and(|b| Kind::of(&b) == Some(Kind::Sofa) && Direction::facing(&b) == Some(facing));
            // (As it is made, with its front to the north, a quarter to the right is the east.)
            let arms = match (joined(1), joined(3)) {
                (false, false) => "both",
                (false, true) => "east",
                (true, false) => "west",
                (true, true) => "none",
            };
            Some([("arms", arms), ("facing", way(q))])
        }
        _ => None,
    }
}

/// Whether it looks like that already.
pub fn has(block: &str, look: &Look) -> bool {
    look.iter().all(|(name, value)| block_property(block, name) == Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(block: &str, around: &[(i32, i32, &str)]) -> (&'static str, &'static str) {
        let at = BlockPos::new(0, 64, 0);
        let look = look(at, block, |p| around.iter().find(|(x, z, _)| (p.x, p.y, p.z) == (*x, 64, *z)).map(|a| a.2.to_string())).unwrap();
        (look[0].1, look[1].1)
    }

    #[test]
    fn kinds_go_by_the_end_of_the_id() {
        assert_eq!(Kind::of("joinery:dark_oak_table[facing=north,legs=4]"), Some(Kind::Table));
        assert_eq!(Kind::of("joinery:table_lamp[lit=true]"), Some(Kind::TableLamp));
        assert_eq!(Kind::of("joinery:oak_display_shelf"), Some(Kind::Shelf));
        assert_eq!(Kind::of("joinery:light_blue_sofa[facing=east]"), Some(Kind::Sofa));
        assert_eq!(Kind::of("minecraft:crafting_table"), None);
    }

    #[test]
    fn tables_keep_the_legs_at_the_outside() {
        const T: &str = "joinery:oak_table[facing=north,legs=4]";
        assert_eq!(of(T, &[]), ("4", "north"));
        assert_eq!(of(T, &[(1, 0, "joinery:birch_table")]), ("4", "north"));
        // One to the south leaves those in the north, as they are made.
        assert_eq!(of(T, &[(0, 1, T)]), ("2", "north"));
        assert_eq!(of(T, &[(1, 0, T)]), ("2_side", "north"));
        assert_eq!(of(T, &[(1, 0, T), (-1, 0, T)]), ("0", "north"));
        // The north-west corner of a large one, as it is made, and the others.
        assert_eq!(of(T, &[(1, 0, T), (0, 1, T)]), ("1", "north"));
        assert_eq!(of(T, &[(-1, 0, T), (0, 1, T)]), ("1_side", "north"));
        assert_eq!(of(T, &[(-1, 0, T), (0, -1, T)]), ("1", "south"));
        assert_eq!(of(T, &[(1, 0, T), (0, -1, T)]), ("1_side", "south"));
        assert_eq!(of(T, &[(1, 0, T), (0, -1, T), (0, 1, T)]), ("0", "north"));
    }

    #[test]
    fn sofas_of_any_colour_join_along_their_back() {
        const N: &str = "joinery:red_sofa[arms=both,facing=north]";
        const E: &str = "joinery:blue_sofa[arms=both,facing=east]";
        assert_eq!(of(N, &[]), ("both", "north"));
        assert_eq!(of(N, &[(1, 0, "joinery:lime_sofa[arms=both,facing=north]")]), ("west", "north"));
        assert_eq!(of(N, &[(-1, 0, N)]), ("east", "north"));
        assert_eq!(of(N, &[(-1, 0, N), (1, 0, N)]), ("none", "north"));
        assert_eq!(of(N, &[(1, 0, E), (0, 1, N)]), ("both", "north"));
        // Turned to the east, its east end is the south.
        assert_eq!(of(E, &[(0, 1, E)]), ("west", "east"));
    }
}
