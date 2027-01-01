//! Where each biome lies. The game gives every place six climate values (temperature,
//! humidity, how far inland it is, how worn down the land is, how strange it is, and how
//! deep), and a dimension holds a list that says which biome owns which box of them. This
//! writes that list for the overworld, vanilla's biomes included, over the values vanilla
//! uses. The shape of the land follows the same values, so the biomes suit it, also where
//! another plugin builds larger continents and mountains from them.

use seas::Zone;
use std::collections::HashMap;
use std::fmt::Write;

/// Bounds of the five steps of temperature and of humidity.
const TEMPERATURE: [f32; 6] = [-1.0, -0.45, -0.15, 0.2, 0.55, 1.0];
const HUMIDITY: [f32; 6] = [-1.0, -0.35, -0.1, 0.1, 0.3, 1.0];
/// Bounds of the seven steps of erosion: mountains first, flat land last.
const EROSION: [f32; 8] = [-1.0, -0.78, -0.375, -0.2225, 0.05, 0.45, 0.55, 1.0];
/// Bounds of coast, near inland, mid inland and far inland.
const INLAND: [f32; 5] = [-0.19, -0.11, 0.03, 0.3, 1.0];
/// Bounds of the slices between two valleys, from one ridge to the next.
const RIDGES: [f32; 14] = [-1.0, -0.9333, -0.7666, -0.5666, -0.4, -0.2666, -0.05, 0.05, 0.2666, 0.4, 0.5666, 0.7666, 0.9333, 1.0];
const SLICES: [Slice; 13] = [Slice::Mid, Slice::High, Slice::Peak, Slice::High, Slice::Mid, Slice::Low, Slice::Valley, Slice::Low, Slice::Mid, Slice::High, Slice::Peak, Slice::High, Slice::Mid];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slice {
    Valley,
    Low,
    Mid,
    High,
    Peak,
}

/// Rows are temperature, columns humidity. Ids without a namespace are vanilla's; `~` marks
/// this plugin's.
type Table = [[&'static str; 5]; 5];

/// Ordinary land: by which side of the rivers it lies on, near the coast and far inland.
const LAND: [[Table; 2]; 2] = [
    [
        [
            ["snowy_plains", "snowy_plains", "snowy_plains", "snowy_taiga", "snowy_taiga"],
            ["~steppe", "plains", "forest", "taiga", "old_growth_spruce_taiga"],
            ["flower_forest", "plains", "forest", "birch_forest", "dark_forest"],
            ["savanna", "savanna", "forest", "jungle", "jungle"],
            ["desert", "desert", "desert", "~scrub_desert", "~palm_oasis"],
        ],
        [
            ["~frozen_steppe", "snowy_plains", "~snowy_birchwood", "~snowy_pinewood", "~snowy_pinewood"],
            ["~steppe", "~wildflower_prairie", "~mixed_woodland", "taiga", "~redwood_forest"],
            ["~prairie", "~wildflower_prairie", "~maple_forest", "~silver_birch_dell", "~ancient_oakwood"],
            ["~grass_sea", "~golden_savanna", "~olive_grove", "~rainforest", "~rainforest"],
            ["~dune_sea", "~dune_sea", "desert", "~cactus_garden", "~cactus_garden"],
        ],
    ],
    [
        [
            ["ice_spikes", "~frostbloom_meadow", "~snowy_birchwood", "snowy_taiga", "~winterberry_forest"],
            ["dappled_forest", "~heather_moor", "~golden_grove", "~mossy_boulderwood", "old_growth_pine_taiga"],
            ["sunflower_plains", "~lavender_fields", "~maple_forest", "old_growth_birch_forest", "~gloomwood"],
            ["~chaparral", "~olive_grove", "plains", "sparse_jungle", "bamboo_jungle"],
            ["~red_desert", "~red_desert", "~scrub_desert", "~cactus_garden", "~palm_oasis"],
        ],
        [
            ["~frozen_steppe", "~frostbloom_meadow", "~snowy_cherry_grove", "~winterberry_forest", "snowy_taiga"],
            ["dappled_forest", "~heather_moor", "~golden_grove", "~fernwood", "~redwood_forest"],
            ["~prairie", "~lavender_fields", "~blossom_orchard", "~bluebell_wood", "~gloomwood"],
            ["~baobab_savanna", "~chaparral", "~azalea_thicket", "~azalea_thicket", "~flowering_jungle"],
            ["~salt_flats", "~salt_flats", "~red_desert", "~rocky_desert", "~rocky_desert"],
        ],
    ],
];

/// High flat land.
const PLATEAU: [Table; 2] = [
    [
        ["snowy_plains", "snowy_plains", "snowy_plains", "snowy_taiga", "~snowy_pinewood"],
        ["meadow", "~alpine_meadow", "forest", "~highland_pines", "old_growth_spruce_taiga"],
        ["meadow", "~lilac_heights", "meadow", "~birch_heights", "pale_garden"],
        ["savanna_plateau", "savanna_plateau", "~floating_isles", "~jungle_highlands", "jungle"],
        ["badlands", "badlands", "~painted_mesa", "wooded_badlands", "wooded_badlands"],
    ],
    [
        ["ice_spikes", "~glacier", "~glacier", "~snowy_cherry_grove", "snowy_taiga"],
        ["~geyser_basin", "~geyser_basin", "~alpine_meadow", "~golden_grove", "~redwood_forest"],
        ["cherry_grove", "~amethyst_heights", "cherry_grove", "~floating_isles", "~lilac_heights"],
        ["~basalt_plateau", "~basalt_plateau", "~birch_heights", "~jungle_highlands", "~flowering_jungle"],
        ["~ashen_mesa", "~ashen_mesa", "~white_mesa", "~blooming_mesa", "~blooming_mesa"],
    ],
];

/// Broken hills.
const HILLS: [Table; 2] = [
    [
        ["windswept_gravelly_hills", "~frostspire_crags", "~frostspire_crags", "windswept_forest", "windswept_forest"],
        ["windswept_gravelly_hills", "~granite_crags", "windswept_hills", "windswept_forest", "~pine_crags"],
        ["windswept_hills", "~boulder_meadow", "windswept_hills", "windswept_forest", "windswept_forest"],
        ["windswept_savanna", "windswept_savanna", "~granite_crags", "~karst_jungle", "~karst_jungle"],
        ["~sandstone_spires", "~sandstone_spires", "desert", "~rocky_desert", "windswept_savanna"],
    ],
    [
        ["~frostspire_crags", "~frostspire_crags", "~frostspire_crags", "windswept_forest", "~pine_crags"],
        ["~granite_crags", "~granite_crags", "~boulder_meadow", "~pine_crags", "~mossy_crags"],
        ["~chalk_downs", "~chalk_downs", "~boulder_meadow", "~mossy_crags", "~mossy_crags"],
        ["windswept_savanna", "~basalt_plateau", "~chalk_downs", "~karst_jungle", "~karst_jungle"],
        ["~sandstone_spires", "~sandstone_spires", "~sandstone_spires", "~rocky_desert", "~rocky_desert"],
    ],
];

/// The sides of mountains.
const SLOPES: [Table; 2] = [
    [
        ["snowy_slopes", "snowy_slopes", "grove", "grove", "grove"],
        ["snowy_slopes", "snowy_slopes", "grove", "~alpine_pines", "~alpine_pines"],
        ["snowy_slopes", "~wildflower_slopes", "grove", "grove", "~alpine_pines"],
        ["savanna_plateau", "~rocky_highlands", "~wildflower_slopes", "~jungle_highlands", "~jungle_highlands"],
        ["badlands", "badlands", "~painted_mesa", "wooded_badlands", "wooded_badlands"],
    ],
    [
        ["snowy_slopes", "~glacier", "snowy_slopes", "grove", "~snowy_pinewood"],
        ["~rocky_highlands", "~rocky_highlands", "~alpine_meadow", "~alpine_pines", "~alpine_pines"],
        ["~rocky_highlands", "~amethyst_heights", "~wildflower_slopes", "~mossy_crags", "~mossy_crags"],
        ["~volcanic_slopes", "~volcanic_slopes", "~volcanic_slopes", "~karst_jungle", "~karst_jungle"],
        ["~volcanic_slopes", "eroded_badlands", "~white_mesa", "~blooming_mesa", "~blooming_mesa"],
    ],
];

const PEAKS: [Table; 2] = [
    [
        ["jagged_peaks", "jagged_peaks", "jagged_peaks", "~glacial_spires", "~glacial_spires"],
        ["~granite_peaks", "~granite_peaks", "jagged_peaks", "jagged_peaks", "jagged_peaks"],
        ["jagged_peaks", "jagged_peaks", "jagged_peaks", "~emerald_peaks", "~emerald_peaks"],
        ["stony_peaks", "stony_peaks", "stony_peaks", "~emerald_peaks", "~emerald_peaks"],
        ["badlands", "badlands", "~painted_peaks", "~painted_peaks", "wooded_badlands"],
    ],
    [
        ["frozen_peaks", "~glacial_spires", "~glacial_spires", "frozen_peaks", "frozen_peaks"],
        ["~granite_peaks", "~granite_peaks", "~granite_peaks", "frozen_peaks", "frozen_peaks"],
        ["~granite_peaks", "~granite_peaks", "frozen_peaks", "~emerald_peaks", "~emerald_peaks"],
        ["~volcanic_peaks", "~volcanic_peaks", "~volcanic_peaks", "stony_peaks", "~emerald_peaks"],
        ["~volcanic_peaks", "~volcanic_peaks", "~painted_peaks", "~painted_peaks", "~painted_peaks"],
    ],
];

const WETLAND: [Table; 2] = [
    [
        ["snowy_plains", "~frozen_marsh", "~frozen_marsh", "~frozen_marsh", "~frozen_marsh"],
        ["swamp", "swamp", "swamp", "~peat_bog", "~peat_bog"],
        ["~reed_fen", "~reed_fen", "swamp", "swamp", "~willow_bayou"],
        ["mangrove_swamp", "mangrove_swamp", "mangrove_swamp", "mangrove_swamp", "mangrove_swamp"],
        ["~mudflats", "~mudflats", "~mudflats", "mangrove_swamp", "mangrove_swamp"],
    ],
    [
        ["~frozen_marsh", "~frozen_marsh", "~frozen_marsh", "~frozen_marsh", "~frozen_marsh"],
        ["~reed_fen", "~peat_bog", "~peat_bog", "~peat_bog", "swamp"],
        ["~reed_fen", "swamp", "~orchid_swamp", "~orchid_swamp", "~willow_bayou"],
        ["~reed_fen", "~orchid_swamp", "~willow_bayou", "~willow_bayou", "~willow_bayou"],
        ["~mudflats", "~mudflats", "~palm_oasis", "~palm_oasis", "mangrove_swamp"],
    ],
];

const BEACH: [[&str; 5]; 2] = [["snowy_beach", "beach", "beach", "beach", "desert"], ["snowy_beach", "~pebble_beach", "~black_beach", "~palm_beach", "~palm_beach"]];
const SHORE: [[&str; 5]; 2] = [["stony_shore"; 5], ["stony_shore", "~basalt_shore", "~chalk_cliffs", "~chalk_cliffs", "~basalt_shore"]];
/// Islands far out in the ocean.
const ISLES: [[&str; 5]; 2] = [
    ["mushroom_fields", "mushroom_fields", "mushroom_fields", "~tropical_isle", "~tropical_isle"],
    ["mushroom_fields", "mushroom_fields", "~volcanic_isle", "~volcanic_isle", "~volcanic_isle"],
];
const OCEAN: [&str; 5] = ["frozen_ocean", "cold_ocean", "ocean", "lukewarm_ocean", "warm_ocean"];
const DEEP_OCEAN: [&str; 5] = ["deep_frozen_ocean", "deep_cold_ocean", "deep_ocean", "deep_lukewarm_ocean", "warm_ocean"];

fn at(t: &Table, i: (usize, usize)) -> &'static str {
    t[i.0][i.1]
}

/// The biome of dry land. `i` is temperature and humidity, `c` how far inland (0 the
/// coast), `e` the step of erosion, `side` which side of the ridges' middle.
#[allow(overlapping_range_endpoints)]
fn land(i: (usize, usize), c: usize, e: usize, slice: Slice, side: usize) -> &'static str {
    use Slice::*;
    let plain = || at(&LAND[side][(c == 3) as usize], i);
    let plateau = || at(&PLATEAU[side], i);
    let hills = || at(&HILLS[side], i);
    let slope = || at(&SLOPES[side], i);
    // Hot land breaks into mesas wherever it is somewhat high; elsewhere it stays as it is.
    let mesa = || if i.0 == 4 { plateau() } else { plain() };
    let cold_slope = || if i.0 == 0 { slope() } else { mesa() };
    let shore = || SHORE[side][i.0];
    let beach = || BEACH[side][i.0];
    let river = || if i.0 == 0 { "frozen_river" } else { "river" };
    let broken_coast = || if i.0 > 1 && i.1 < 4 && side == 1 { "windswept_savanna" } else { plain() };
    match (slice, c, e) {
        (Valley, 0, 0..=1) => if side == 0 { shore() } else { river() },
        (Valley, 1, 0..=1) => river(),
        (Valley, 2..=3, 0..=1) => mesa(),
        (Valley, 1..=3, 6) => at(&WETLAND[side], i),
        (Valley, ..) => river(),

        (Low, 0, 0..=2) => shore(),
        (Low, 0, 3..=4) => beach(),
        (Low, 0, 5) => if side == 0 { beach() } else { broken_coast() },
        (Low, 0, _) => beach(),
        (Low, _, 0..=1) => cold_slope(),
        (Low, 1, 2..=3) => plain(),
        (Low, _, 2..=3) => mesa(),
        (Low, _, 6) => at(&WETLAND[side], i),
        (Low, ..) => plain(),

        (Mid, 0, 0..=2) => shore(),
        (Mid, 0, 5) => broken_coast(),
        (Mid, 0, _) => if side == 0 { beach() } else { plain() },
        (Mid, 1, 0) | (Mid, 2..=3, 0) => slope(),
        (Mid, 1, 1) | (Mid, 2, 1) => cold_slope(),
        (Mid, 3, 1) => slope(),
        (Mid, 3, 2) => plateau(),
        (Mid, 1, 2..=3) => plain(),
        (Mid, _, 2..=3) => mesa(),
        (Mid, _, 5) => hills(),
        (Mid, _, 6) => at(&WETLAND[side], i),
        (Mid, ..) => plain(),

        (High, 0, 5) | (Peak, 0, 5) => broken_coast(),
        (High, 0, _) => plain(),
        (High, 1, 0) => slope(),
        (High, 1, 1) => cold_slope(),
        (High, _, 0) => at(&PEAKS[side], i),
        (High, 2..=3, 1) => slope(),
        (High, 2..=3, 2) | (High, 3, 3) => plateau(),
        (High, 2, 3) => mesa(),
        (High, _, 5) => hills(),
        (High, ..) => plain(),

        (Peak, _, 0) => at(&PEAKS[side], i),
        (Peak, 0..=1, 1) => cold_slope(),
        (Peak, _, 1) => at(&PEAKS[side], i),
        (Peak, 2..=3, 2) | (Peak, 3, 3) => plateau(),
        (Peak, 2, 3) => mesa(),
        (Peak, 1..=3, 5) => hills(),
        (Peak, ..) => plain(),
    }
}

/// Out at sea: temperature, deep or not, and which side.
fn sea(t: usize, h: usize, deep: bool, side: usize) -> &'static str {
    match (t, deep, side) {
        (1..=2, false, 1) if h >= 2 => "~kelp_forest",
        (3, false, 1) => "~seagrass_meadows",
        (4, _, 1) => "~coral_gardens",
        (2..=3, true, 1) if h <= 1 => "~thermal_vents",
        (_, true, _) => DEEP_OCEAN[t],
        _ => OCEAN[t],
    }
}

/// A box: the biome's id, and the lowest and highest of temperature, humidity, inland,
/// erosion, depth and strangeness.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub biome: String,
    pub span: [(f32, f32); 6],
}

/// Caves: vanilla's, and this plugin's in the climates vanilla leaves plain.
const CAVES: [(&str, [(f32, f32); 6]); 17] = {
    const ALL: (f32, f32) = (-1.0, 1.0);
    const DEPTH: (f32, f32) = (0.2, 0.9);
    [
        ("dripstone_caves", [ALL, (-1.0, 0.7), (0.8, 1.0), ALL, DEPTH, ALL]),
        ("lush_caves", [(-1.0, 0.35), (0.7, 1.0), ALL, ALL, DEPTH, ALL]),
        ("~overgrown_caves", [(0.35, 1.0), (0.7, 1.0), ALL, ALL, DEPTH, ALL]),
        ("sulfur_caves", [ALL, (-1.0, 0.7), (-0.19, 0.55), (0.45, 1.0), DEPTH, (-1.1, -0.85)]),
        ("ice_caves", [(-1.0, -0.8), (-1.0, 0.7), (-1.05, -0.19), ALL, DEPTH, (0.5, 1.1)]),
        ("deep_dark", [ALL, ALL, ALL, (-1.0, -0.375), (1.1, 1.1), ALL]),
        ("~crystal_caves", [(-0.45, 0.2), (-1.0, -0.4), (-0.1, 0.8), (-1.0, 0.0), DEPTH, (0.35, 1.0)]),
        ("~marble_caves", [(-0.45, 0.2), (-1.0, -0.35), (-0.1, 0.8), (-1.0, 0.0), DEPTH, (-0.8, -0.3)]),
        ("~fungal_caves", [(-0.3, 0.45), (0.42, 0.7), (-0.1, 0.8), ALL, DEPTH, (0.0, 1.0)]),
        ("~glowing_grotto", [(-0.3, 0.45), (0.42, 0.7), (-0.1, 0.8), ALL, DEPTH, (-0.8, 0.0)]),
        ("~ember_caves", [(0.6, 1.0), (-1.0, 0.1), (-0.1, 0.8), (-1.0, 0.1), DEPTH, (0.2, 1.0)]),
        ("~sandstone_caves", [(0.6, 1.0), (-1.0, 0.3), (-0.1, 0.8), (0.1, 1.0), DEPTH, (0.0, 1.0)]),
        ("~boneyard_caves", [(0.6, 1.0), (-1.0, 0.1), (-0.1, 0.8), ALL, DEPTH, (-0.8, -0.2)]),
        ("~granite_caves", [(0.25, 0.55), (-1.0, -0.2), (-0.1, 0.8), ALL, DEPTH, (0.1, 0.9)]),
        ("~spider_den", [(-0.2, 0.5), (0.15, 0.4), (0.05, 0.8), ALL, DEPTH, (0.45, 1.0)]),
        ("~granite_caves", [(-1.0, -0.5), (-0.2, 0.6), (0.05, 0.8), (-0.4, 0.4), DEPTH, (0.3, 0.9)]),
        ("~spider_den", [(-0.2, 0.5), (0.15, 0.4), (0.05, 0.8), ALL, DEPTH, (-0.8, -0.5)]),
    ]
};

/// The whole list. `stand_in` names the vanilla biome in the place of one of this plugin's
/// that is off. `fathoms`: the plugin of that name is here too, and its biomes get the parts
/// of the sea that [`seas`] gives them.
pub fn entries(stand_in: &dyn Fn(&str) -> Option<&'static str>, fathoms: bool) -> Vec<Entry> {
    let id = |b: &str| match b.strip_prefix('~') {
        None if b.contains(':') => b.to_string(),
        None => format!("minecraft:{b}"),
        Some(own) => stand_in(own).map_or_else(|| format!("wildlands:{own}"), |v| format!("minecraft:{v}")),
    };
    // Dry land as a grid of the steps, then joined to boxes as large as they get.
    let (nt, nh, nc, ne, nw) = (5, 5, 4, 7, 13);
    let mut names: Vec<String> = Vec::new();
    let mut index: HashMap<String, u16> = HashMap::new();
    let index_at = |t: usize, h: usize, c: usize, e: usize, w: usize| (((t * nh + h) * nc + c) * ne + e) * nw + w;
    let mut grid = vec![0u16; nt * nh * nc * ne * nw];
    for t in 0..nt {
        for h in 0..nh {
            for c in 0..nc {
                for e in 0..ne {
                    for w in 0..nw {
                        let b = id(land((t, h), c, e, SLICES[w], (w > 6) as usize));
                        let n = *index.entry(b.clone()).or_insert_with(|| {
                            names.push(b);
                            names.len() as u16 - 1
                        });
                        grid[index_at(t, h, c, e, w)] = n;
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut done = vec![false; grid.len()];
    let size = [nt, nh, nc, ne, nw];
    let cell = |p: [usize; 5]| index_at(p[0], p[1], p[2], p[3], p[4]);
    for start in 0..grid.len() {
        if done[start] {
            continue;
        }
        let mut lo = [0; 5];
        let mut rest = start;
        for d in (0..5).rev() {
            lo[d] = rest % size[d];
            rest /= size[d];
        }
        let mut hi = lo;
        // Grow along each axis in turn: the ridges and erosion first, where vanilla's
        // tables repeat most.
        for d in [4, 3, 2, 1, 0] {
            while hi[d] + 1 < size[d] {
                let mut next = (lo, hi);
                next.0[d] = hi[d] + 1;
                next.1[d] = hi[d] + 1;
                if !cells(next.0, next.1).iter().all(|&p| !done[cell(p)] && grid[cell(p)] == grid[start]) {
                    break;
                }
                hi[d] += 1;
            }
        }
        for p in cells(lo, hi) {
            done[cell(p)] = true;
        }
        let span = |bounds: &[f32], d: usize| (bounds[lo[d]], bounds[hi[d] + 1]);
        for depth in [0.0, 1.0] {
            out.push(Entry {
                biome: names[grid[start] as usize].clone(),
                span: [span(&TEMPERATURE, 0), span(&HUMIDITY, 1), span(&INLAND, 2), span(&EROSION, 3), (depth, depth), span(&RIDGES, 4)],
            });
        }
    }
    // The sea, and the isles in it.
    for depth in [0.0, 1.0] {
        let mut water = |b: &str, t: (f32, f32), h: (f32, f32), c: (f32, f32), w: (f32, f32)| {
            out.push(Entry { biome: id(b), span: [t, h, c, (-1.0, 1.0), (depth, depth), w] });
        };
        for t in 0..5 {
            let warm = (TEMPERATURE[t], TEMPERATURE[t + 1]);
            for (side, w) in [(0, (-1.0, 0.0)), (1, (0.0, 1.0))] {
                water(ISLES[side][t], warm, (-1.0, 1.0), (-1.2, -1.05), w);
            }
            for (zone, c) in seas::ZONES {
                for (side, w) in [(0, (-1.0, 0.0)), (1, (0.0, 1.0))] {
                    for h in 0..5 {
                        let theirs = seas::biome(zone, t, h, side).filter(|_| fathoms).map(|b| format!("{}:{b}", seas::PLUGIN));
                        let b = theirs.unwrap_or_else(|| sea(t, h, zone != Zone::Shallow, side).into());
                        water(&b, warm, (HUMIDITY[h], HUMIDITY[h + 1]), c, w);
                    }
                }
            }
        }
    }
    for (b, span) in CAVES {
        let own = b.strip_prefix('~');
        // A cave that is off leaves its place to the biome above.
        if own.is_none_or(|b| stand_in(b).is_none()) {
            out.push(Entry { biome: id(b), span });
        }
    }
    out
}

fn cells(lo: [usize; 5], hi: [usize; 5]) -> Vec<[usize; 5]> {
    let mut out = vec![lo];
    for d in 0..5 {
        out = out.into_iter().flat_map(|p| (lo[d]..=hi[d]).map(move |v| { let mut p = p; p[d] = v; p })).collect();
    }
    out
}

/// The change to the overworld that puts the biomes there, for all but those `stand_in` names
/// another for. Written straight to text: it has thousands of entries, and the server is
/// waiting to start.
pub fn dimension(stand_in: &dyn Fn(&str) -> Option<&'static str>, fathoms: bool) -> String {
    // Vanilla's own source names a preset; that must go for the list to count.
    let mut out = String::from(r#"{"generator":{"biome_source":{"type":"minecraft:multi_noise","preset":null,"biomes":["#);
    for (n, e) in entries(stand_in, fathoms).iter().enumerate() {
        out.push_str(if n == 0 { "" } else { "," });
        let _ = write!(out, r#"{{"biome":"{}","parameters":{{"offset":0.0"#, e.biome);
        for (name, (lo, hi)) in ["temperature", "humidity", "continentalness", "erosion", "depth", "weirdness"].iter().zip(e.span) {
            let _ = write!(out, r#","{name}":[{lo:?},{hi:?}]"#);
        }
        out.push_str("}}");
    }
    out.push_str("]}}}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn overlap(a: &Entry, b: &Entry) -> bool {
        a.span.iter().zip(&b.span).all(|(a, b)| a == b || a.0.max(b.0) < a.1.min(b.1))
    }

    /// The game refuses a list in which two biomes own the same climate.
    #[test]
    fn no_climate_has_two_biomes() {
        for fathoms in [false, true] {
            let l = entries(&|_| None, fathoms);
            for (i, a) in l.iter().enumerate() {
                for b in &l[i + 1..] {
                    assert!(a.biome == b.biome || !overlap(a, b), "{a:?}\n{b:?}");
                }
            }
        }
    }

    #[test]
    fn every_biome_has_a_place() {
        let used: HashSet<String> = entries(&|_| None, false).into_iter().map(|e| e.biome).collect();
        for b in crate::list::all() {
            assert!(used.contains(&format!("wildlands:{}", b.id)), "{} is nowhere", b.id);
        }
        let own: HashSet<String> = crate::list::all().iter().map(|b| format!("wildlands:{}", b.id)).collect();
        for u in used.iter().filter(|u| u.starts_with("wildlands:")) {
            assert!(own.contains(u), "{u} is not a biome");
        }
    }

    /// Vanilla's own overworld biomes are all still found somewhere, and ours, also beside
    /// those of Fathoms.
    #[test]
    fn vanillas_biomes_stay() {
        let used = |fathoms| entries(&|_| None, fathoms).into_iter().map(|e| e.biome).collect::<HashSet<String>>();
        let (alone, beside) = (used(false), used(true));
        for b in crate::tags::OVERWORLD {
            assert!(alone.contains(&format!("minecraft:{b}")), "{b} is gone");
        }
        assert!(alone.iter().all(|b| beside.contains(b) && !b.starts_with("fathoms:")));
        assert!(seas::BIOMES.iter().all(|b| beside.contains(&format!("fathoms:{b}"))));
    }

    #[test]
    fn a_biome_that_is_off_gives_its_place_away() {
        let with = dimension(&|_| None, false);
        let without = dimension(&|b| (b == "steppe").then_some("plains"), false);
        assert!(with.contains("wildlands:steppe") && !without.contains("wildlands:steppe"));
        let v: serde_json::Value = serde_json::from_str(&with).unwrap();
        assert_eq!(v["generator"]["biome_source"]["biomes"].as_array().unwrap().len(), entries(&|_| None, false).len());
    }
}
