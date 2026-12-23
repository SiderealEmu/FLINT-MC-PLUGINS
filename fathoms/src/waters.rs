//! How the nine sea biomes get into the overworld: its list of which biome lies where, and the
//! rules of what its ground is made of. The biomes themselves are world files (`data`).

use seas::ZONES;
use std::fmt::Write;

/// The game's own list without its seas, as tools/fathoms/gen.py packs it.
static LAND: &[u8] = include_bytes!("vanilla.bin");

/// The steps of temperature and of humidity in the game's list.
const TEMPERATURE: [f32; 6] = [-1.0, -0.45, -0.15, 0.2, 0.55, 1.0];
const HUMIDITY: [f32; 6] = [-1.0, -0.35, -0.1, 0.1, 0.3, 1.0];
const SHALLOW: [&str; 5] = ["frozen_ocean", "cold_ocean", "ocean", "lukewarm_ocean", "warm_ocean"];
const DEEP: [&str; 5] = ["deep_frozen_ocean", "deep_cold_ocean", "deep_ocean", "deep_lukewarm_ocean", "warm_ocean"];

/// A biome, and the lowest and highest of temperature, humidity, how far inland, erosion, depth
/// and strangeness where it lies.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub biome: String,
    pub span: [(f32, f32); 6],
}

fn land() -> Vec<Entry> {
    let mut at = 0;
    let mut take = |n: usize| {
        at += n;
        &LAND[at - n..at]
    };
    let names: Vec<String> = (0..take(1)[0]).map(|_| {
        let n = take(1)[0] as usize;
        format!("minecraft:{}", String::from_utf8_lossy(take(n)))
    }).collect();
    let count = u16::from_le_bytes([take(1)[0], take(1)[0]]);
    (0..count)
        .map(|_| {
            let biome = names[take(1)[0] as usize].clone();
            let mut number = || i16::from_le_bytes([take(1)[0], take(1)[0]]) as f32 / 10_000.0;
            Entry { biome, span: std::array::from_fn(|_| (number(), number())) }
        })
        .collect()
}

/// Every biome of the overworld where no plugin but this one adds any.
pub fn entries() -> Vec<Entry> {
    let mut all = land();
    for depth in [0.0, 1.0] {
        for (zone, inland) in ZONES {
            for t in 0..5 {
                for h in 0..5 {
                    for (side, strange) in [(0, (-1.0, 0.0)), (1, (0.0, 1.0))] {
                        let biome = match seas::biome(zone, t, h, side) {
                            Some(b) => format!("{}:{b}", seas::PLUGIN),
                            None => format!("minecraft:{}", if zone == seas::Zone::Shallow { SHALLOW[t] } else { DEEP[t] }),
                        };
                        all.push(Entry { biome, span: [(TEMPERATURE[t], TEMPERATURE[t + 1]), (HUMIDITY[h], HUMIDITY[h + 1]), inland, (-1.0, 1.0), (depth, depth), strange] });
                    }
                }
            }
        }
    }
    all
}

/// The change to the overworld that puts the biomes there. Written straight to text: it has
/// thousands of entries, and the server is waiting to start.
pub fn dimension() -> String {
    // Vanilla's own source names a preset; that must go for the list to count.
    let mut out = String::from(r#"{"generator":{"biome_source":{"type":"minecraft:multi_noise","preset":null,"biomes":["#);
    for (n, e) in entries().iter().enumerate() {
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

/// The files that lay our ground: a rule of our own that has the rest from Wildlands where that
/// is installed, else from the game, and the kinds of overworld that follow it.
pub fn ground(wildlands: bool) -> Vec<(String, String)> {
    let rest = if wildlands { "wildlands:overworld" } else { "minecraft:overworld" };
    let rule = format!(r#"{{"type":"minecraft:sequence","sequence":["minecraft:bedrock_floor","fathoms:sea_floor","{rest}"]}}"#);
    let mut out = vec![("fathoms/worldgen/material_rule/overworld.json".to_string(), rule)];
    for kind in ["overworld", "large_biomes", "amplified"] {
        out.push((format!("minecraft/worldgen/noise_settings/{kind}.json"), r#"{"material_rule":"fathoms:overworld"}"#.to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// The game refuses a list in which two biomes own the same climate.
    #[test]
    fn the_seas_do_not_overlap_the_land() {
        let all = entries();
        let (sea, land): (Vec<&Entry>, Vec<&Entry>) = all.iter().partition(|e| e.biome.contains("ocean") || e.biome.starts_with("fathoms:"));
        assert!(land.len() > 7000);
        let overlap = |a: &Entry, b: &Entry| a.span.iter().zip(&b.span).all(|(a, b)| a == b || a.0.max(b.0) < a.1.min(b.1));
        for (i, a) in sea.iter().enumerate() {
            assert!(land.iter().chain(&sea[i + 1..]).all(|b| !overlap(a, b)), "{a:?}");
        }
    }

    #[test]
    fn every_sea_is_there() {
        let all: HashSet<String> = entries().into_iter().map(|e| e.biome).collect();
        assert!(seas::BIOMES.iter().all(|b| all.contains(&format!("fathoms:{b}"))));
        assert!(SHALLOW.iter().chain(&DEEP).all(|b| all.contains(&format!("minecraft:{b}"))));
        for b in seas::BIOMES {
            assert!(crate::files::FILES.iter().any(|(f, _)| *f == format!("fathoms/worldgen/biome/{b}.json")), "{b}");
        }
    }

    #[test]
    fn the_texts_are_json() {
        let v: serde_json::Value = serde_json::from_str(&dimension()).unwrap();
        assert_eq!(v["generator"]["biome_source"]["biomes"].as_array().unwrap().len(), entries().len());
        for (path, text) in ground(true).into_iter().chain(ground(false)) {
            assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok(), "{path}");
        }
    }
}
