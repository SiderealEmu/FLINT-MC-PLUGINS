//! Tiles of the 3D map: the blocks of 32 by 32 columns (2 by 2 chunks) that can be seen from
//! the open, each with the sides that show. The web page builds the picture from them.
//!
//! A file is made as `tile::join` does it and packed like the flat ones, marked `FMV1`, with the
//! header `{"p": [...]}`: what the blocks look like, each `shape;top colour;side colour`. A shape is
//!
//! - `c` a full block, `g` a full block to see through, `w` water, `x` two crossed planes;
//! - `b` and boxes in sixteenths of a block, `x0,y0,z0,x1,y1,z1` with `/` between them.
//!
//! Then, for each block, four bytes for its place (x in bits 0-4, z in 5-9, y plus 64 in
//! 10-18, the sides that show in 19-24: down, up, north, south, west, east), two for its look
//! and one for its light (blocks' in the low four bits, the sky's in the high four); all
//! first bytes come first, then all second bytes, and so on, which packs better.

use crate::colors::{self, Biome, Rgb};
use crate::scan::{Chunk, Kind};
use crate::tile::join;
use std::rc::Rc;

pub const SIDE: usize = 32;
/// The tile with one more block around it.
const WIDE: usize = SIDE + 2;

#[derive(serde::Serialize)]
struct Header<'a> {
    p: &'a [String],
}

/// What stands in a chunk's place for the mesh: its own chunks and those around, 4 by 4, from
/// one chunk north west of the tile.
pub type Around = [Option<Rc<Chunk>>; 16];

/// A row of cells from west to east, the tile's own and one more on each side: a bit for each, so that
/// what shows is found for all of them at once.
#[derive(Clone, Copy, Default)]
struct Row {
    opaque: u64,
    /// Air or something to see through that the sky or the open above reaches.
    open: u64,
    water: u64,
    /// Something to draw if a side of it shows: no air, and not cut off with the roof.
    seen: u64,
}

/// The tile's own cells in a row.
const OWN: u64 = ((1 << SIDE) - 1) << 1;
/// What a block state is, as a bit in each 16 of a number, so that a row's are gathered in one go.
const OPAQUE: u64 = 1;
const WATER: u64 = 1 << 16;
const AIR: u64 = 1 << 32;

/// The file of a 3D tile, not packed yet; None when there is nothing to show. `roof`: cut the bedrock roof
/// off (the Nether).
pub fn build(around: &Around, roof: bool) -> Option<Vec<u8>> {
    let own = [5, 6, 9, 10].map(|i| around[i].as_ref());
    let bottom = own.iter().flatten().map(|c| c.data.min_y).min()?;
    let top = own.iter().flatten().flat_map(|c| c.data.surface.iter().copied()).max()?;
    if top < bottom {
        return None;
    }
    // One layer of open sky over the highest block and one of ground under the lowest.
    let layers = (top - bottom + 3) as usize;
    let mut rows = vec![Row::default(); layers * WIDE];
    // The Nether: where in each column the roof ends that is cut off.
    let ends: Vec<[i32; WIDE]> = (0..if roof { WIDE } else { 0 }).map(|z| std::array::from_fn(|x| end_of_roof(around, x + 15, z + 15))).collect();
    // What each block state is, once for a chunk.
    let marks: Vec<Vec<u64>> = around
        .iter()
        .map(|c| {
            let c = c.iter().flat_map(|c| c.kinds.iter().zip(&c.opaque));
            c.map(|(kind, solid)| if *solid { OPAQUE } else { 0 } | if *kind == Kind::Water { WATER } else { 0 } | if *kind == Kind::Air { AIR } else { 0 }).collect()
        })
        .collect();
    // Downwards, layer by layer as the chunks have them: the columns still open to the sky, or to the view
    // from above.
    let mut above = [u64::MAX; WIDE];
    for l in (0..layers).rev() {
        let y = bottom + l as i32 - 1;
        for (z, above) in above.iter_mut().enumerate() {
            let (mut row, mut lit, mut air) = (Row::default(), 0, 0);
            // The row's pieces: the last column of one chunk, all of two, the first of the next.
            for (cx, from, n) in [(0, 0, 1), (1, 1, 16), (2, 17, 16), (3, 33, 1)] {
                let which = (z + 15) / 16 * 4 + cx;
                let bits = ((1 << n) - 1) << from;
                let Some(chunk) = around[which].as_ref().filter(|c| y >= c.data.min_y) else {
                    // Not made yet: shut, so the edge of the world has no walls.
                    row.opaque |= bits;
                    continue;
                };
                let at = (y - chunk.data.min_y) as usize * 256 + (z + 15) % 16 * 16 + (from + 15) % 16;
                let Some(states) = chunk.data.blocks.get(at..at + n) else {
                    air |= bits;
                    lit |= bits;
                    continue;
                };
                let marks = marks[which].as_slice();
                // (With a number known beforehand there is no loop left, which costs more than what is done in it.)
                let m = match states.first_chunk::<16>() {
                    Some(states) => (0..16).fold(0, |m, i| m | marks[states[i] as usize] << i),
                    None => marks[states[0] as usize],
                };
                row.opaque |= (m & 0xffff) << from;
                row.water |= (m >> 16 & 0xffff) << from;
                air |= (m >> 32) << from;
                // Under the first solid block only the light of the sky tells.
                if !roof && bits & *above & !row.opaque != bits & !row.opaque {
                    lit |= in_light(&chunk.data.light[at..at + n]) << from;
                }
            }
            // The roof: gone, but nothing behind it opens either. (`lit` is over the highest block here.)
            let cut = ends.get(z).map_or(0, |e| e.iter().enumerate().fold(0, |m, (x, end)| m | ((y > *end) as u64) << x)) & !lit;
            row.water &= !cut;
            *above &= !row.opaque | cut;
            row.open = !row.opaque & !cut & (*above | lit);
            row.seen = !cut & (row.opaque | row.open & !air);
            rows[l * WIDE + z] = row;
        }
    }

    let mut looks: Vec<String> = Vec::new();
    // The place in `looks` of each block state in each biome of a chunk, or `NEW`.
    const NEW: u16 = u16::MAX;
    let mut numbers = own.map(|c| c.map_or(Vec::new(), |c| vec![NEW; c.data.palette.len() * c.data.biomes.len()]));
    let mut out: Vec<(u32, u16, u8)> = Vec::new();
    for l in 1..layers - 1 {
        let y = bottom + l as i32 - 1;
        for z in 0..SIDE {
            let r = l * WIDE + z + 1;
            let me = rows[r];
            let mut left = me.seen & OWN;
            if left == 0 {
                continue;
            }
            let (west, east) = (|b: u64| b << 1, |b: u64| b >> 1);
            let side = |n: Row| me.opaque & n.open | me.water & !(n.opaque | n.water) | !(me.opaque | me.water) & !n.opaque;
            let moved = |by: fn(u64) -> u64| Row { opaque: by(me.opaque), open: by(me.open), water: by(me.water), seen: by(me.seen) };
            // Down, up, north, south, west, east.
            let sides = [rows[r - WIDE], rows[r + WIDE], rows[r - 1], rows[r + 1], moved(west), moved(east)].map(side);
            left &= sides.iter().fold(0, |m, s| m | s);
            while left != 0 {
                let bit = left.trailing_zeros();
                left &= left - 1;
                let x = bit as usize - 1;
                let which = z / 16 * 2 + x / 16;
                let Some(chunk) = own[which] else { continue };
                let (bx, bz) = (x % 16, z % 16);
                let solid = me.opaque >> bit & 1 == 1;
                let sides = sides.iter().enumerate().fold(0u32, |m, (i, s)| m | ((s >> bit & 1) as u32) << i);
                let Some(s) = chunk.state(bx, y, bz) else { continue };
                let biome = chunk.data.surface_biomes[bz * 16 + bx];
                let number = &mut numbers[which][s as usize * chunk.data.biomes.len() + biome as usize];
                let look = match *number {
                    NEW => {
                        let state = &chunk.data.palette[s as usize];
                        let text = look(state, chunk.data.map_colors[s as usize], colors::biome(&chunk.data.biomes[biome as usize]));
                        let n = looks.iter().position(|l| *l == text).unwrap_or_else(|| {
                            looks.push(text);
                            looks.len() - 1
                        }) as u16;
                        *number = n;
                        n
                    }
                    n => n,
                };
                // The light on it is the light of the brightest place it borders on.
                let mut light = chunk.light_at(bx, y, bz);
                let i = (y - chunk.data.min_y) as usize * 256 + bz * 16 + bx;
                if solid && (1..15).contains(&bx) && (1..15).contains(&bz) && i >= 256 && i + 256 < chunk.data.light.len() {
                    // All of them in the same chunk, as most are.
                    for n in [i - 256, i + 256, i - 16, i + 16, i - 1, i + 1].map(|i| chunk.data.light[i]) {
                        light = (light.0.max(n >> 4), light.1.max(n & 15));
                    }
                } else if solid {
                    for (dx, dy, dz) in [(0, -1, 0), (0, 1, 0), (0, 0, -1i32), (0, 0, 1), (-1i32, 0, 0), (1, 0, 0)] {
                        let (wx, wz) = ((x as i32 + dx + 16) as usize, (z as i32 + dz + 16) as usize);
                        if let Some(c) = &around[wz / 16 * 4 + wx / 16] {
                            let n = c.light_at(wx % 16, y + dy, wz % 16);
                            light = (light.0.max(n.0), light.1.max(n.1));
                        }
                    }
                }
                let place = x as u32 | (z as u32) << 5 | ((y + 64) as u32 & 511) << 10 | sides << 19;
                out.push((place, look, light.0 << 4 | light.1));
            }
        }
    }
    if out.is_empty() {
        return None;
    }
    let n = out.len();
    let mut body = vec![0u8; n * 7];
    for (i, (place, look, light)) in out.into_iter().enumerate() {
        let [a, b, c, d] = place.to_le_bytes();
        let [e, f] = look.to_le_bytes();
        for (p, v) in [a, b, c, d, e, f, light].into_iter().enumerate() {
            body[p * n + i] = v;
        }
    }
    Some(join(b"FMV1", &Header { p: &looks }, &body))
}

/// Which cells of a row the light of the sky reaches, a bit each.
fn in_light(light: &[u8]) -> u64 {
    let some = |l: u8| (l >> 4 != 0) as u64;
    match light.first_chunk::<16>() {
        Some(light) => (0..16).fold(0, |m, i| m | some(light[i]) << i),
        None => some(light[0]),
    }
}

/// The y from which down a column under the roof of the Nether is open to the view from above, until
/// something solid. `x` and `z` count from the corner of `around`.
fn end_of_roof(around: &Around, x: usize, z: usize) -> i32 {
    let Some(chunk) = &around[z / 16 * 4 + x / 16] else { return i32::MAX };
    let (x, z) = (x % 16, z % 16);
    let mut y = chunk.data.surface[z * 16 + x].min(127);
    while y >= chunk.data.min_y && chunk.kind_at(x, y, z) != Kind::Air {
        y -= 1;
    }
    y
}

/// Names of blocks that fill their place but let the view through.
fn see_through(name: &str) -> bool {
    name.ends_with("glass") || matches!(name, "ice" | "frosted_ice" | "slime_block" | "honey_block")
}

/// Whether a block hides all behind it.
pub fn opaque(state: &str) -> bool {
    !see_through(colors::base_name(state)) && shape(state).is_none()
}

/// A property of a block state (`facing` in `oak_stairs[facing=east]`).
fn prop<'a>(state: &'a str, key: &str) -> Option<&'a str> {
    let list = state.split_once('[')?.1.trim_end_matches(']');
    list.split(',').find_map(|p| p.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v))
}

fn look(state: &str, map_color: u32, biome: &Biome) -> String {
    let name = colors::base_name(state);
    let (top, side): (Rgb, Rgb) = match colors::look(name) {
        Some(l) => (colors::tinted(l.top, l.tint[0], biome), colors::tinted(l.side, l.tint[1], biome)),
        None => (colors::rgb(map_color), colors::shade(colors::rgb(map_color), 90)),
    };
    // A log on its side shows its bark on top.
    let top = if matches!(prop(state, "axis"), Some("x" | "z")) { side } else { top };
    let shape = match shape(state) {
        _ if crate::scan::kind(state) == Kind::Water => "w".to_string(),
        Some(s) => s,
        None if see_through(name) => "g".into(),
        None => "c".into(),
    };
    format!("{shape};{:06x};{:06x}", colors::number(top), colors::number(side))
}

/// Turn a box made for `north` to another facing.
fn turn(b: [i32; 6], facing: &str) -> [i32; 6] {
    let [x0, y0, z0, x1, y1, z1] = b;
    match facing {
        "south" => [16 - x1, y0, 16 - z1, 16 - x0, y1, 16 - z0],
        "west" => [z0, y0, 16 - x1, z1, y1, 16 - x0],
        "east" => [16 - z1, y0, x0, 16 - z0, y1, x1],
        "up" => [x0, 16 - z1, y0, x1, 16 - z0, y1],
        "down" => [x0, z0, y0, x1, z1, y1],
        _ => b,
    }
}

const PLANTS: [&str; 46] = [
    "dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "oxeye_daisy", "cornflower", "lily_of_the_valley", "wither_rose", "torchflower",
    "sunflower", "lilac", "rose_bush", "peony", "pitcher_plant", "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "bush", "firefly_bush",
    "short_dry_grass", "tall_dry_grass", "sugar_cane", "wheat", "carrots", "potatoes", "beetroots", "nether_wart", "sweet_berry_bush", "cobweb",
    "crimson_roots", "warped_roots", "nether_sprouts", "crimson_fungus", "warped_fungus", "weeping_vines", "weeping_vines_plant", "twisting_vines",
    "twisting_vines_plant", "cave_vines", "cave_vines_plant", "hanging_roots", "spore_blossom", "pale_hanging_moss",
];

/// The shape of a block as the tiles write it; None for one that fills its place.
fn shape(state: &str) -> Option<String> {
    let name = colors::base_name(state);
    let is = |s: &str| name.ends_with(s);
    let has = |k: &str| matches!(prop(state, k), Some("true" | "low" | "tall"));
    let facing = prop(state, "facing").unwrap_or("north");
    let mut boxes: Vec<[i32; 6]> = Vec::new();
    // Posts with arms to the sides they are joined on.
    let mut arms = |post: [i32; 6], arm: &[[i32; 6]]| {
        boxes.push(post);
        for side in ["north", "south", "west", "east"] {
            if has(side) {
                boxes.extend(arm.iter().map(|b| turn(*b, side)));
            }
        }
    };
    if PLANTS.contains(&name) || is("_tulip") || is("_sapling") || is("_coral_fan") || is("_coral") || is("_stem") && prop(state, "axis").is_none() && name.contains("melon") || is("pumpkin_stem") || matches!(name, "red_mushroom" | "brown_mushroom" | "mangrove_propagule" | "small_dripleaf" | "pointed_dripstone" | "small_amethyst_bud" | "medium_amethyst_bud" | "large_amethyst_bud" | "amethyst_cluster" | "fire" | "soul_fire") {
        return Some("x".into());
    }
    if is("_slab") {
        match prop(state, "type") {
            Some("double") => return None,
            Some("top") => boxes.push([0, 8, 0, 16, 16, 16]),
            _ => boxes.push([0, 0, 0, 16, 8, 16]),
        }
    } else if is("_stairs") {
        let top = prop(state, "half") == Some("top");
        let (low, high) = if top { ([0, 8, 0, 16, 16, 16], (0, 8)) } else { ([0, 0, 0, 16, 8, 16], (8, 16)) };
        boxes.push(low);
        let step = |x0, z0, x1, z1| turn([x0, high.0, z0, x1, high.1, z1], facing);
        match prop(state, "shape").unwrap_or("straight") {
            "outer_left" => boxes.push(step(0, 0, 8, 8)),
            "outer_right" => boxes.push(step(8, 0, 16, 8)),
            "inner_left" => boxes.extend([step(0, 0, 16, 8), step(0, 8, 8, 16)]),
            "inner_right" => boxes.extend([step(0, 0, 16, 8), step(8, 8, 16, 16)]),
            _ => boxes.push(step(0, 0, 16, 8)),
        }
    } else if is("_fence") {
        arms([6, 0, 6, 10, 16, 10], &[[7, 12, 0, 9, 15, 6], [7, 6, 0, 9, 9, 6]]);
    } else if is("_wall") {
        arms([4, 0, 4, 12, 16, 12], &[[5, 0, 0, 11, 14, 4]]);
    } else if is("_pane") || is("_bars") || name == "iron_bars" {
        arms([7, 0, 7, 9, 16, 9], &[[7, 0, 0, 9, 16, 7]]);
    } else if is("_fence_gate") {
        let gate: &[[i32; 6]] = if has("open") { &[[0, 5, 7, 2, 16, 9], [14, 5, 7, 16, 16, 9], [0, 6, 0, 2, 15, 7], [14, 6, 0, 16, 15, 7]] } else { &[[0, 5, 7, 2, 16, 9], [14, 5, 7, 16, 16, 9], [2, 6, 7, 14, 9, 9], [2, 12, 7, 14, 15, 9]] };
        boxes.extend(gate.iter().map(|b| turn(*b, facing)));
    } else if is("_trapdoor") {
        boxes.push(if has("open") {
            turn([0, 0, 13, 16, 16, 16], facing)
        } else if prop(state, "half") == Some("top") {
            [0, 13, 0, 16, 16, 16]
        } else {
            [0, 0, 0, 16, 3, 16]
        });
    } else if is("_door") {
        let shut = turn([0, 0, 13, 16, 16, 16], facing);
        let side = if prop(state, "hinge") == Some("right") { [13, 0, 0, 16, 16, 16] } else { [0, 0, 0, 3, 16, 16] };
        boxes.push(if has("open") { turn(side, facing) } else { shut });
    } else if is("_carpet") || matches!(name, "lily_pad" | "leaf_litter" | "pink_petals" | "wildflowers" | "redstone_wire" | "glow_lichen" | "sculk_vein" | "resin_clump") || is("rail") {
        boxes.push([0, 0, 0, 16, 1, 16]);
    } else if name == "snow" {
        let n: i32 = prop(state, "layers").and_then(|l| l.parse().ok()).unwrap_or(1);
        if n >= 8 {
            return None;
        }
        boxes.push([0, 0, 0, 16, n * 2, 16]);
    } else if matches!(name, "farmland" | "dirt_path") {
        boxes.push([0, 0, 0, 16, 15, 16]);
    } else if is("_pressure_plate") {
        boxes.push([1, 0, 1, 15, 1, 15]);
    } else if is("_button") {
        boxes.push(match prop(state, "face") {
            Some("floor") => [5, 0, 6, 11, 2, 10],
            Some("ceiling") => [5, 14, 6, 11, 16, 10],
            _ => turn([5, 6, 14, 11, 10, 16], facing),
        });
    } else if is("wall_torch") || is("wall_sign") || is("wall_banner") || is("wall_hanging_sign") {
        boxes.push(turn(if is("torch") { [7, 3, 11, 9, 13, 14] } else { [0, 4, 14, 16, 12, 16] }, facing));
    } else if is("torch") {
        boxes.push([7, 0, 7, 9, 10, 9]);
    } else if is("lantern") {
        boxes.push(if has("hanging") { [5, 1, 5, 11, 8, 11] } else { [5, 0, 5, 11, 7, 11] });
    } else if is("_bed") {
        boxes.push([0, 3, 0, 16, 9, 16]);
    } else if is("chest") {
        boxes.push([1, 0, 1, 15, 14, 15]);
    } else if name == "cactus" {
        boxes.push([1, 0, 1, 15, 16, 15]);
    } else if name == "ladder" {
        boxes.push(turn([0, 0, 15, 16, 16, 16], facing));
    } else if name == "vine" {
        for side in ["north", "south", "west", "east"] {
            if has(side) {
                boxes.push(turn([0, 0, 0, 16, 16, 1], side));
            }
        }
        if boxes.is_empty() {
            boxes.push([0, 15, 0, 16, 16, 16]);
        }
    } else if is("chain") || name == "end_rod" || name == "lightning_rod" || is("_lightning_rod") {
        boxes.push(match (prop(state, "axis"), facing) {
            (Some("x"), _) | (None, "east" | "west") => [0, 6, 6, 16, 10, 10],
            (Some("z"), _) | (None, "north" | "south") if name != "chain" || prop(state, "axis").is_some() => [6, 6, 0, 10, 10, 16],
            _ => [6, 0, 6, 10, 16, 10],
        });
    } else if is("_sign") {
        boxes.extend([[7, 0, 7, 9, 9, 9], [0, 9, 7, 16, 16, 9]]);
    } else if is("_banner") {
        boxes.extend([[7, 0, 7, 9, 16, 9], [2, 0, 6, 14, 14, 7]]);
    } else if is("campfire") {
        boxes.push([0, 0, 0, 16, 7, 16]);
    } else if is("candle") || name == "sea_pickle" || name == "flower_pot" || name.starts_with("potted_") || name == "turtle_egg" {
        boxes.push([5, 0, 5, 11, 6, 11]);
    } else if is("_head") || is("_skull") {
        boxes.push(if name.contains("wall_") { turn([4, 4, 8, 12, 12, 16], facing) } else { [4, 0, 4, 12, 8, 12] });
    } else if name == "bamboo" {
        boxes.push([6, 0, 6, 9, 16, 9]);
    } else if is("cake") {
        boxes.push([1, 0, 1, 15, 8, 15]);
    } else if is("anvil") {
        boxes.extend([[2, 0, 2, 14, 4, 14], [6, 4, 5, 10, 10, 11], [3, 10, 0, 13, 16, 16]]);
    } else if matches!(name, "enchanting_table" | "daylight_detector" | "stonecutter" | "sculk_sensor" | "calibrated_sculk_sensor" | "sculk_shrieker" | "repeater" | "comparator" | "end_portal_frame") {
        let high = match name {
            "enchanting_table" => 12,
            "end_portal_frame" => 13,
            "daylight_detector" => 6,
            "repeater" | "comparator" => 2,
            _ => 8,
        };
        boxes.push([0, 0, 0, 16, high, 16]);
    } else if name == "lectern" {
        boxes.extend([[0, 0, 0, 16, 2, 16], [4, 2, 4, 12, 14, 12], [0, 12, 0, 16, 16, 16]]);
    } else if name == "hopper" {
        boxes.extend([[0, 10, 0, 16, 16, 16], [4, 4, 4, 12, 10, 12]]);
    } else if is("cauldron") || name == "composter" {
        return None;
    } else if name == "brewing_stand" || name == "bell" || name == "conduit" || name == "decorated_pot" || name == "dragon_egg" || name == "heavy_core" {
        boxes.push([4, 0, 4, 12, 14, 12]);
    } else if name == "lever" || name == "tripwire_hook" || name == "tripwire" || name == "chorus_plant" || name == "big_dripleaf_stem" || name == "scaffolding" {
        boxes.push([5, 0, 5, 11, 16, 11]);
    } else if name == "big_dripleaf" {
        boxes.push([0, 11, 0, 16, 15, 16]);
    } else if name == "nether_portal" {
        boxes.push(if prop(state, "axis") == Some("z") { [6, 0, 0, 10, 16, 16] } else { [0, 0, 6, 16, 16, 10] });
    } else if name == "end_portal" {
        boxes.push([0, 0, 0, 16, 12, 16]);
    } else if matches!(crate::scan::kind(state), Kind::Water | Kind::Air) || matches!(name, "barrier" | "light" | "structure_void") {
        boxes.push([0; 6]);
    } else {
        return None;
    }
    let text: Vec<String> = boxes.iter().map(|b| b.map(|n| n.to_string()).join(",")).collect();
    Some(format!("b{}", text.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::tests::chunk;

    fn read(file: &[u8]) -> Vec<(usize, i32, usize, u32, String, u8)> {
        let raw = file;
        assert_eq!(&raw[..4], b"FMV1");
        let head = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
        let looks: serde_json::Value = serde_json::from_slice(&raw[8..8 + head]).unwrap();
        let b = &raw[8 + head..];
        let n = b.len() / 7;
        (0..n)
            .map(|i| {
                let p = u32::from_le_bytes([b[i], b[n + i], b[2 * n + i], b[3 * n + i]]);
                let l = b[4 * n + i] as usize | (b[5 * n + i] as usize) << 8;
                ((p & 31) as usize, (p >> 10 & 511) as i32 - 64, (p >> 5 & 31) as usize, p >> 19, looks["p"][l].as_str().unwrap().into(), b[6 * n + i])
            })
            .collect()
    }

    #[test]
    fn only_what_shows_is_kept() {
        // Flat stone with one block on it, a slab, and a shut hall below.
        let c = Rc::new(chunk(|x, y, z| match (x, y, z) {
            (5, 5, 5) => "minecraft:stone",
            (8, 5, 8) => "minecraft:oak_slab[type=bottom,waterlogged=false]",
            (10..=12, 2, 10..=12) => "minecraft:air",
            (_, 0..=4, _) => "minecraft:stone",
            _ => "minecraft:air",
        }));
        let around: Around = std::array::from_fn(|_| Some(c.clone()));
        let v = read(&build(&around, false).unwrap());
        let at = |x, y, z| v.iter().find(|b| (b.0, b.1, b.2) == (x, y, z)).cloned();
        assert_eq!(v.len(), 1024 + 4, "the floor but for what the stone covers, and two things on each of the four chunks");
        assert_eq!(at(5, 5, 5).unwrap().3, 0b111110, "all sides but the one it stands on");
        assert!(at(4, 4, 4).unwrap().4.starts_with("c;7e7e7e"));
        assert!(at(8, 5, 8).unwrap().4.starts_with("b0,0,0,16,8,16;"));
        assert_eq!(at(0, 4, 0).unwrap().3, 0b10);
        assert_eq!(at(0, 4, 0).unwrap().5 >> 4, 15);
        assert_eq!(at(11, 1, 11), None, "nobody sees into the hall");

        // The edge of what was made shows no wall down to the bottom.
        let mut lone: Around = Default::default();
        lone[5] = Some(c);
        let v = read(&build(&lone, false).unwrap());
        assert_eq!(v.len(), 256 + 1);
        assert!(build(&Default::default(), false).is_none());
    }

    #[test]
    fn the_nether_is_seen_without_its_roof() {
        let c = Rc::new(chunk(|_, y, _| if y < 4 || y > 20 { "minecraft:netherrack" } else { "minecraft:air" }));
        let around: Around = std::array::from_fn(|_| Some(c.clone()));
        let v = read(&build(&around, true).unwrap());
        assert!(v.iter().all(|b| b.1 == 3 && b.3 == 0b10) && v.len() == 1024, "{:?}", &v[..3]);
    }

    #[test]
    fn shapes_follow_the_state() {
        assert_eq!(shape("minecraft:stone"), None);
        assert_eq!(shape("minecraft:oak_slab[type=double,waterlogged=false]"), None);
        assert_eq!(shape("minecraft:oak_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]").unwrap(), "b0,0,0,16,8,16/8,8,0,16,16,16");
        assert_eq!(shape("minecraft:oak_fence[east=true,north=false,south=false,waterlogged=false,west=false]").unwrap(), "b6,0,6,10,16,10/10,12,7,16,15,9/10,6,7,16,9,9");
        assert_eq!(shape("minecraft:poppy").unwrap(), "x");
        assert_eq!(shape("minecraft:crimson_stem[axis=y]"), None);
        assert_eq!(shape("gems:ruby_block"), None);
        assert!(!opaque("minecraft:water[level=0]") && !opaque("minecraft:glass") && opaque("minecraft:oak_leaves[distance=1]"));
    }
}
