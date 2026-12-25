//! What each kind of block does to sound.

/// One kind of block, as sound meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stuff {
    /// How much quieter a block of it makes what goes through, in decibels.
    pub stops: f32,
    /// The part of what hits it that does not come back, 0 to 1.
    pub swallows: f32,
    /// Whether sound goes round and past it as through air.
    pub open: bool,
}

pub const AIR: Stuff = Stuff { stops: 0.0, swallows: 0.0, open: true };

/// `state` as Flint names it (`minecraft:oak_door[open=false]`), and whether the block is solid and
/// fills its space.
pub fn stuff(state: &str, solid: bool, full: bool) -> Stuff {
    let id = state.split('[').next().unwrap_or(state);
    let name = id.split_once(':').map_or(id, |n| n.1);
    let is = |parts: &[&str]| parts.iter().any(|p| name.contains(p));
    // A door is a wall as long as it is closed.
    let shut = (name.ends_with("door")) && state.contains("open=false");
    if !shut && (!solid || !full && !is(&["glass_pane", "leaves"])) {
        return if solid { Stuff { stops: 1.0, ..AIR } } else { AIR };
    }
    let (stops, swallows) = if is(&["leaves"]) {
        (2.0, 0.6)
    } else if is(&["wool", "moss", "hay_block", "sponge"]) {
        (9.0, 0.75)
    } else if is(&["glass", "ice"]) {
        (8.0, 0.06)
    } else if shut && !name.starts_with("iron") {
        (6.0, 0.15)
    } else if is(&["iron", "gold", "copper", "netherite", "obsidian"]) {
        (20.0, 0.04)
    } else if is(&["planks", "log", "wood", "stem", "hyphae", "bookshelf", "barrel", "crafting_table", "bamboo"]) {
        (8.0, 0.15)
    } else if is(&["dirt", "grass", "sand", "gravel", "mud", "clay", "snow", "podzol", "mycelium", "farmland", "path"]) {
        (13.0, 0.4)
    } else {
        // Stone, and whatever else there is.
        (15.0, 0.05)
    };
    Stuff { stops, swallows, open: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doors_count_while_they_are_shut() {
        assert!(!stuff("minecraft:oak_door[facing=east,open=false]", true, false).open);
        assert_eq!(stuff("minecraft:oak_door[facing=east,open=true]", true, false).stops, 1.0);
        assert!(stuff("minecraft:iron_door[open=false]", true, false).stops > stuff("minecraft:oak_door[open=false]", true, false).stops);
    }

    #[test]
    fn stone_stops_more_than_wood_and_wool_gives_nothing_back() {
        let [stone, wood, wool] = ["minecraft:stone", "minecraft:oak_planks", "minecraft:white_wool"].map(|b| stuff(b, true, true));
        assert!(stone.stops > wood.stops && wool.swallows > wood.swallows && wood.swallows > stone.swallows);
        assert_eq!(stuff("minecraft:air", false, false), AIR);
        assert_eq!(stuff("minecraft:water[level=0]", false, false), AIR);
    }
}
