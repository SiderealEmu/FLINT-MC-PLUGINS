//! The ground: where somebody can stand, and whether a place is wild. Encounters put no blocks
//! into the world, but they do not take place in anybody's kitchen either.

use flint_plugin::prelude::*;

/// The top of the ground at a column.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub y: i32,
    pub wet: bool,
    /// Its block is not one the land itself is made of.
    pub built: bool,
    /// Something tall stands there.
    pub tree: bool,
}

pub fn short(block: &str) -> &str {
    let id = block.split(['[', '{']).next().unwrap_or(block);
    id.strip_prefix("minecraft:").unwrap_or(id)
}

fn trunk(id: &str) -> bool {
    ["_log", "_wood", "mushroom_stem", "mushroom_block", "_roots"].iter().any(|e| id.ends_with(e)) || matches!(id, "bamboo" | "cactus")
}

/// What stands on the ground and is not ground: air, plants, trees.
fn above_ground(id: &str) -> bool {
    matches!(id, "air" | "cave_air" | "void_air" | "snow" | "vine" | "bamboo" | "cactus" | "sugar_cane" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush" | "leaf_litter" | "pumpkin" | "melon" | "cocoa" | "bee_nest" | "moss_carpet" | "pink_petals" | "wildflowers" | "sweet_berry_bush" | "azalea" | "peony" | "lilac" | "sunflower" | "pitcher_plant" | "bamboo_sapling" | "cactus_flower" | "pale_hanging_moss" | "small_dripleaf" | "big_dripleaf" | "big_dripleaf_stem" | "glow_lichen" | "pale_moss_carpet" | "firefly_bush")
        || trunk(id)
        || ["_leaves", "_mushroom", "_tulip", "_sapling", "_propagule", "_bush", "_grass", "_azalea"].iter().any(|e| id.ends_with(e))
        || server::has_tag(TagKind::Block, id, "minecraft:flowers")
}

/// Blocks land is made of by itself.
fn natural(id: &str) -> bool {
    matches!(id, "grass_block" | "dirt" | "coarse_dirt" | "rooted_dirt" | "podzol" | "mycelium" | "mud" | "clay" | "gravel" | "sand" | "red_sand" | "sandstone" | "red_sandstone" | "snow_block" | "powder_snow" | "ice" | "packed_ice" | "blue_ice" | "moss_block" | "pale_moss_block" | "calcite" | "tuff" | "basalt" | "smooth_basalt" | "water" | "lava" | "bedrock" | "muddy_mangrove_roots" | "granite" | "diorite" | "andesite" | "stone" | "deepslate" | "netherrack" | "end_stone")
        || id.ends_with("terracotta") && !id.contains("glazed")
        || id.ends_with("_ore")
        || id.starts_with("infested_")
        || id.contains("kelp")
        || id.contains("seagrass")
}

pub fn ground(d: Dimension, x: i32, z: i32) -> Option<Ground> {
    let mut y = server::highest_block(d, x, z)?;
    let low = y - 40;
    let mut tree = false;
    while y > low {
        let block = server::get_block(BlockPos::in_dimension(d, x, y, z));
        let id = short(&block);
        if !above_ground(id) {
            return Some(Ground { y, wet: id == "water" || id == "lava" || id.contains("kelp") || id.contains("seagrass") || block.contains("waterlogged=true"), built: !natural(id), tree });
        }
        tree |= trunk(id);
        y -= 1;
    }
    None
}

/// Something one can stand in.
fn open(block: &str) -> bool {
    let id = short(block);
    matches!(id, "air" | "cave_air" | "void_air" | "snow" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush" | "light" | "vine" | "glow_lichen" | "crimson_roots" | "warped_roots" | "nether_sprouts" | "crimson_fungus" | "warped_fungus" | "leaf_litter" | "pink_petals" | "wildflowers" | "bush" | "firefly_bush") || id.ends_with("carpet") || !id.is_empty() && !id.contains("wither") && server::has_tag(TagKind::Block, id, "minecraft:flowers")
}

fn firm(block: &str) -> bool {
    !open(block) && !matches!(short(block), "water" | "lava" | "fire" | "magma_block" | "campfire" | "soul_campfire" | "cactus" | "lily_pad" | "powder_snow") && !block.contains("_leaves") && server::get_block_info(block).is_none_or(|i| i.solid)
}

/// The nearest place to stand at a column, some blocks up or down from a height.
pub fn footing(l: &Location, reach: i32) -> Option<Location> {
    let at = l.block();
    (0..=reach).flat_map(|n| if n == 0 { vec![0] } else { vec![n, -n] }).find_map(|dy| {
        let feet = at.offset(0, dy, 0);
        let ok = firm(&server::get_block(feet.offset(0, -1, 0))) && open(&server::get_block(feet)) && open(&server::get_block(feet.offset(0, 1, 0)));
        ok.then_some(Location { y: feet.y as f64, ..*l })
    })
}

/// The same below water: the ground a swimmer sees under them.
pub fn seabed(l: &Location, reach: i32) -> Option<Location> {
    let at = l.block();
    // Weed on the ground is no more in the way than grass is.
    let wet = |p: BlockPos| matches!(short(&server::get_block(p)), "water" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant");
    (-1..=reach).find_map(|down| {
        let feet = at.offset(0, -down, 0);
        (wet(feet) && wet(feet.offset(0, 1, 0)) && firm(&server::get_block(feet.offset(0, -1, 0)))).then_some(Location { y: feet.y as f64, ..*l })
    })
}

/// The yaw that looks from one place to another.
pub fn facing(from: &Location, to: &Location) -> f32 {
    (-(to.x - from.x)).atan2(to.z - from.z).to_degrees() as f32
}

pub fn flat(a: &Location, b: &Location) -> f64 {
    if a.dimension != b.dimension { f64::INFINITY } else { (a.x - b.x).hypot(a.z - b.z) }
}

/// A place given to the right, up and to the front of something that looks along its yaw. (To its
/// own left is to the right of whoever stands before it.)
pub fn put(at: &Location, right: f64, up: f64, front: f64) -> Location {
    let a = (at.yaw as f64).to_radians();
    let (fx, fz) = (-a.sin(), a.cos());
    at.offset(fx * front + fz * right, up, fz * front - fx * right)
}

/// So many blocks from here in a direction.
pub fn along(at: &Location, yaw: f64, far: f64) -> Location {
    let a = yaw.to_radians();
    at.offset(-a.sin() * far, 0.0, a.cos() * far)
}

/// Whether there is room for an encounter in the open: even, dry, wild ground without trees within
/// `room` blocks, and nothing built a good way round it. The place, on its ground.
pub fn clearing(at: &Location, room: f64) -> Option<Location> {
    let column = |l: &Location| ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32);
    let middle = column(at).filter(|g| !g.wet && !g.built && !g.tree)?;
    for k in 0..8 {
        let g = column(&along(at, k as f64 * 45.0, room))?;
        if g.wet || g.built || g.tree || (g.y - middle.y).abs() > 1 + (room / 3.5) as i32 {
            return None;
        }
        if room > 4.0 && column(&along(at, k as f64 * 45.0 + 22.0, room * 0.5)).is_none_or(|g| g.wet || g.built || g.tree) {
            return None;
        }
    }
    if (0..8).any(|k| column(&along(at, k as f64 * 45.0 + 11.0, room + 14.0)).is_none_or(|g| g.built)) {
        return None;
    }
    footing(&Location { x: at.x.floor() + 0.5, y: middle.y as f64 + 1.0, z: at.z.floor() + 0.5, ..*at }, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_front_is_a_front() {
        // Yaw 0 looks south, 90 west.
        let at = Location { yaw: 90.0, ..Location::new(0.0, 0.0, 0.0) };
        let l = put(&at, 0.0, 0.0, 2.0);
        assert!((l.x + 2.0).abs() < 1e-6 && l.z.abs() < 1e-6);
        let r = put(&at, 1.0, 0.0, 0.0);
        assert!((r.z - 1.0).abs() < 1e-6, "{r:?}");
        let w = along(&at, 90.0, 3.0);
        assert!((w.x + 3.0).abs() < 1e-6);
        assert!((facing(&at, &w) - 90.0).abs() < 1e-3);
    }
}
