//! The chests and boxes that can be sorted, and what is in them.

use flint_plugin::prelude::*;

/// What holds the things a player saw on a screen.
#[derive(Debug, PartialEq)]
pub enum Holder {
    /// A chest, a barrel or a box; both halves of a double chest, as its screen has them.
    Blocks(Vec<BlockPos>),
    /// The player's own ender chest.
    Ender,
}

/// Where the other half of a chest is, if it has one, and whether that comes first on the screen.
fn half(state: &str) -> Option<(Direction, bool)> {
    let says = |key: &str| state.split(['[', ',', ']']).find_map(|p| p.strip_prefix(key));
    let left = match says("type=")? {
        "left" => true,
        "right" => false,
        _ => return None,
    };
    // (The left half's other one is to the right of where the chest looks.)
    let to = match (says("facing=")?, left) {
        ("north", true) | ("south", false) => Direction::East,
        ("north", false) | ("south", true) => Direction::West,
        ("east", true) | ("west", false) => Direction::South,
        ("east", false) | ("west", true) => Direction::North,
        _ => return None,
    };
    Some((to, left))
}

/// Boxes people keep things in. In others (furnaces, hoppers, plugins' machines) the slots mean something.
fn holds(id: &str) -> bool {
    id.strip_prefix("minecraft:").is_some_and(|n| n == "barrel" || n == "chest" || n == "trapped_chest" || n.ends_with("copper_chest") || n.ends_with("shulker_box"))
}

pub fn at(pos: BlockPos) -> Option<Holder> {
    let state = server::get_block(pos);
    let id = state.split('[').next().unwrap_or_default();
    if id == "minecraft:ender_chest" {
        return Some(Holder::Ender);
    }
    if !holds(id) {
        return None;
    }
    let mut blocks = vec![pos];
    if let Some((to, first)) = half(&state) {
        blocks.insert(if first { 0 } else { 1 }, pos.next(to));
    }
    Some(Holder::Blocks(blocks))
}

impl Holder {
    pub fn items(&self, p: &Player) -> Option<Vec<Option<ItemStack>>> {
        match self {
            Holder::Ender => Some(server::ender_chest(p.id)),
            Holder::Blocks(all) => all.iter().map(|b| server::container(*b)).collect::<Option<Vec<_>>>().map(|v| v.concat()),
        }
    }

    /// Put these there in place of `was`: all of them, or none.
    pub fn put(&self, p: &Player, items: &[Option<ItemStack>], was: &[Option<ItemStack>]) -> Result<(), String> {
        let blocks = match self {
            Holder::Ender => return server::set_ender_chest(p.id, items),
            Holder::Blocks(all) => all,
        };
        let size = items.len() / blocks.len();
        for (n, b) in blocks.iter().enumerate() {
            if let Err(e) = server::set_container(*b, &items[n * size..][..size]) {
                // (Half a chest sorted would have some things twice and others not at all.)
                for (n, b) in blocks[..n].iter().enumerate() {
                    server::set_container(*b, &was[n * size..][..size])?;
                }
                return Err(e);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_chest_is_found_from_both_halves() {
        assert_eq!(half("minecraft:chest[facing=north,type=left,waterlogged=false]"), Some((Direction::East, true)));
        assert_eq!(half("minecraft:chest[facing=north,type=right,waterlogged=false]"), Some((Direction::West, false)));
        assert_eq!(half("minecraft:chest[type=left,facing=west]"), Some((Direction::North, true)));
        assert_eq!(half("minecraft:chest[facing=north,type=single]"), None);
        assert_eq!(half("minecraft:barrel[facing=up,open=false]"), None);
    }

    #[test]
    fn only_boxes_are_sorted() {
        for id in ["minecraft:chest", "minecraft:waxed_oxidized_copper_chest", "minecraft:red_shulker_box", "minecraft:barrel"] {
            assert!(holds(id), "{id}");
        }
        for id in ["minecraft:hopper", "minecraft:furnace", "create:chest", "minecraft:crafter"] {
            assert!(!holds(id), "{id}");
        }
    }
}
