//! Looking at the world: what a player aims at, where it is safe to stand.

use flint_plugin::{BlockPos, Dimension, Location, server};

pub fn dim_title(d: Dimension) -> &'static str {
    match d {
        Dimension::Overworld => "the Overworld",
        Dimension::Nether => "the Nether",
        Dimension::TheEnd => "the End",
    }
}

/// The id vanilla's commands use.
pub fn dim_id(d: Dimension) -> &'static str {
    match d {
        Dimension::Overworld => "minecraft:overworld",
        Dimension::Nether => "minecraft:the_nether",
        Dimension::TheEnd => "minecraft:the_end",
    }
}

pub fn dim_named(s: &str) -> Option<Dimension> {
    Some(match s.to_ascii_lowercase().trim_start_matches("minecraft:") {
        "overworld" | "world" | "normal" => Dimension::Overworld,
        "nether" | "the_nether" | "world_nether" => Dimension::Nether,
        "end" | "the_end" | "world_the_end" => Dimension::TheEnd,
        _ => return None,
    })
}

/// Lowest and highest block of a dimension.
pub fn height(d: Dimension) -> (i32, i32) {
    match d {
        Dimension::Overworld => (-64, 319),
        _ => (0, 255),
    }
}

/// The block's name without namespace and state: `oak_stairs`.
pub fn name(block: &str) -> &str {
    let b = block.split('[').next().unwrap_or(block);
    b.strip_prefix("minecraft:").unwrap_or(b)
}

/// Whether a player can be inside this block (it has no shape to bump into).
pub fn passable(block: &str) -> bool {
    let n = name(block);
    matches!(
        n,
        "air" | "cave_air" | "void_air" | "water" | "lava" | "bubble_column" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush" | "short_dry_grass"
            | "tall_dry_grass" | "bush" | "firefly_bush" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant" | "vine" | "glow_lichen" | "sculk_vein" | "resin_clump"
            | "sugar_cane" | "wheat" | "carrots" | "potatoes" | "beetroots" | "torchflower_crop" | "pitcher_crop" | "nether_wart" | "sweet_berry_bush" | "cobweb"
            | "fire" | "soul_fire" | "snow" | "rail" | "powered_rail" | "detector_rail" | "activator_rail" | "redstone_wire" | "lever" | "tripwire" | "tripwire_hook"
            | "ladder" | "structure_void" | "light" | "nether_portal" | "end_portal" | "end_gateway" | "dandelion" | "poppy" | "blue_orchid" | "allium" | "azure_bluet"
            | "oxeye_daisy" | "cornflower" | "lily_of_the_valley" | "wither_rose" | "torchflower" | "pitcher_plant" | "sunflower" | "lilac" | "rose_bush" | "peony"
            | "brown_mushroom" | "red_mushroom" | "crimson_fungus" | "warped_fungus" | "crimson_roots" | "warped_roots" | "nether_sprouts" | "twisting_vines"
            | "twisting_vines_plant" | "weeping_vines" | "weeping_vines_plant" | "cave_vines" | "cave_vines_plant" | "hanging_roots" | "spore_blossom" | "pink_petals"
            | "wildflowers" | "leaf_litter" | "pale_hanging_moss" | "open_eyeblossom" | "closed_eyeblossom" | "mangrove_propagule" | "powder_snow" | "small_dripleaf"
            | "big_dripleaf_stem" | "bamboo_sapling" | "frogspawn"
    ) || n.ends_with("_sapling")
        || n.ends_with("_tulip")
        || n.ends_with("torch")
        || n.ends_with("_button")
        || n.ends_with("_pressure_plate")
        || n.ends_with("_sign")
        || n.ends_with("_banner")
        || n.ends_with("_coral")
        || n.ends_with("_coral_fan")
}

/// Blocks that hurt or trap whoever stands in or on them.
pub fn harmful(block: &str) -> bool {
    matches!(
        name(block),
        "lava" | "fire" | "soul_fire" | "cactus" | "magma_block" | "campfire" | "soul_campfire" | "sweet_berry_bush" | "wither_rose" | "powder_snow" | "cobweb"
            | "nether_portal" | "end_portal" | "end_gateway" | "pointed_dripstone"
    )
}

fn block(d: Dimension, x: i32, y: i32, z: i32) -> String {
    server::get_block(BlockPos { dimension: d, x, y, z })
}

/// Whether feet at this block are fine: two free blocks and something solid (or water)
/// underneath.
pub fn safe_at(d: Dimension, x: i32, y: i32, z: i32) -> bool {
    let (lo, hi) = height(d);
    if y <= lo || y >= hi {
        return false;
    }
    let (feet, head, below) = (block(d, x, y, z), block(d, x, y + 1, z), block(d, x, y - 1, z));
    let free = |b: &str| passable(b) && !harmful(b);
    let head_free = free(&head) && name(&head) != "water";
    free(&feet) && head_free && !harmful(&below) && (!passable(&below) || matches!(name(&below), "water" | "ladder" | "vine" | "snow"))
}

/// The nearest safe place to a point, up to a few blocks away. The point itself, exactly,
/// when it is safe or nothing there is loaded to look at. None: nothing safe near.
pub fn safe_near(l: Location) -> Option<Location> {
    let b = l.block();
    if !server::is_loaded(b) {
        return Some(l);
    }
    // Someone standing on a slab or a carpet has their feet in it.
    let stands = |y: i32| safe_at(l.dimension, b.x, y, b.z);
    if stands(b.y) || (l.y.fract() > 0.0 && stands(b.y + 1)) {
        return Some(l);
    }
    let mut spots: Vec<(i32, i32, i32)> = Vec::new();
    for dy in -4i32..=8 {
        for dx in -3i32..=3 {
            for dz in -3i32..=3 {
                spots.push((dx, dy, dz));
            }
        }
    }
    spots.sort_by_key(|(x, y, z)| x * x + y * y + z * z);
    let near = spots.into_iter().find(|(x, y, z)| safe_at(l.dimension, b.x + x, b.y + y, b.z + z));
    if let Some((dx, dy, dz)) = near {
        return Some(centered(l, b.x + dx, b.y + dy, b.z + dz));
    }
    // A drop: down to the ground below.
    let (lo, _) = height(l.dimension);
    (lo + 1..b.y).rev().find(|&y| !passable(&block(l.dimension, b.x, y, b.z))).and_then(|y| {
        safe_at(l.dimension, b.x, y + 1, b.z).then(|| centered(l, b.x, y + 1, b.z))
    })
}

/// The nearest safe height at a point or in the columns around it, for places nobody chose.
pub fn safe_column(l: Location) -> Option<Location> {
    let b = l.block();
    let (lo, hi) = height(l.dimension);
    let top = if l.dimension == Dimension::Nether { 120 } else { hi };
    let columns = [(0, 0), (6, 0), (-6, 0), (0, 6), (0, -6), (6, 6), (-6, -6), (6, -6), (-6, 6)];
    columns.into_iter().map(|(dx, dz)| (b.x + dx, b.z + dz)).find_map(|(x, z)| {
        let mut heights: Vec<i32> = (lo + 1..top).collect();
        heights.sort_by_key(|y| (y - b.y).abs());
        let dry = |y: i32| name(&block(l.dimension, x, y - 1, z)) != "water";
        heights.into_iter().find(|&y| safe_at(l.dimension, x, y, z) && dry(y)).map(|y| centered(l, x, y, z))
    })
}

fn centered(l: Location, x: i32, y: i32, z: i32) -> Location {
    Location { x: x as f64 + 0.5, y: y as f64, z: z as f64 + 0.5, ..l }
}

/// The highest safe place in a loaded column (under the Nether's roof there).
pub fn surface(d: Dimension, x: i32, z: i32) -> Option<i32> {
    let top = server::highest_block(d, x, z)?;
    let (lo, _) = height(d);
    let from = if d == Dimension::Nether { top.min(120) } else { top };
    let stop = if d == Dimension::Nether { lo } else { (from - 3).max(lo) };
    (stop..=from).rev().map(|y| y + 1).find(|&y| safe_at(d, x, y, z) && name(&block(d, x, y - 1, z)) != "water")
}

/// Which way someone looks.
pub fn aim(l: &Location) -> [f64; 3] {
    let (yaw, pitch) = ((l.yaw as f64).to_radians(), (l.pitch as f64).to_radians());
    [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()]
}

pub struct Hit {
    pub pos: BlockPos,
    pub block: String,
}

/// The block a player looks at, up to `reach` away. `stop` says which blocks count.
pub fn look_at(l: &Location, sneaking: bool, reach: f64, stop: impl Fn(&str) -> bool) -> Option<Hit> {
    let dir = aim(l);
    let eye = [l.x, l.y + if sneaking { 1.27 } else { 1.62 }, l.z];
    let mut cell = eye.map(|v| v.floor() as i32);
    let step = dir.map(|v| if v > 0.0 { 1 } else { -1 });
    let delta = dir.map(|v| if v == 0.0 { f64::INFINITY } else { (1.0 / v).abs() });
    let mut next = [0.0; 3];
    for i in 0..3 {
        let edge = if dir[i] > 0.0 { cell[i] as f64 + 1.0 - eye[i] } else { eye[i] - cell[i] as f64 };
        next[i] = if delta[i].is_infinite() { f64::INFINITY } else { edge * delta[i] };
    }
    let at = |c: [i32; 3]| BlockPos { dimension: l.dimension, x: c[0], y: c[1], z: c[2] };
    loop {
        let b = server::get_block(at(cell));
        if stop(&b) {
            return Some(Hit { pos: at(cell), block: b });
        }
        let i = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]))?;
        if next[i] > reach {
            return None;
        }
        cell[i] += step[i];
        next[i] += delta[i];
    }
}

/// The solid thing a player looks at.
pub fn target(l: &Location, sneaking: bool, reach: f64) -> Option<Hit> {
    look_at(l, sneaking, reach, |b| !passable(b))
}

/// `north-east` and so on for a yaw.
pub fn compass(yaw: f32) -> &'static str {
    const NAMES: [&str; 8] = ["south", "south-west", "west", "north-west", "north", "north-east", "east", "south-east"];
    NAMES[((yaw.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions() {
        assert_eq!(compass(0.0), "south");
        assert_eq!(compass(90.0), "west");
        assert_eq!(compass(-90.0), "east");
        assert_eq!(compass(179.9), "north");
        assert_eq!(compass(359.0), "south");
        let l = Location { dimension: Dimension::Overworld, x: 0.0, y: 0.0, z: 0.0, yaw: 0.0, pitch: 0.0 };
        assert!((aim(&l)[2] - 1.0).abs() < 1e-9);
    }

    #[test]
    fn blocks() {
        assert!(passable("minecraft:oak_wall_sign[facing=north]"));
        assert!(!passable("minecraft:stone") && !passable("minecraft:torchflower_pot"));
        assert!(harmful("minecraft:lava[level=0]"));
    }
}
