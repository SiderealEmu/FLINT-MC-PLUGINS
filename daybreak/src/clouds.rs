//! The clouds for players who do not get the soft ones, which the companion mod's shaders draw:
//! rounder shapes on both editions, and on Java warm colours while the sun is low.

use flint_plugin::prelude::*;
use serde_json::{Value, json};

/// Where there is cloud (tools/gen_clouds.py). Both editions read it alike.
const SHAPES: &[u8] = include_bytes!("../assets/clouds.png");

/// What the time of day does to their colour on Java, on top of what the game does itself (they
/// darken from 11867 on and are bright again at 133). It is a timeline of its own, so no other
/// plugin's or data pack's day, dimension or biome is touched.
fn colours() -> Value {
    let key = |ticks: u32, value: &str| json!({ "ticks": ticks, "value": value });
    json!({
        "clock": "minecraft:overworld",
        "period_ticks": 24000,
        "tracks": {
            "minecraft:visual/cloud_color": {
                "modifier": "multiply",
                "keyframes": [
                    key(600, "#ffffe4d2"), key(1800, "#ffffffff"), key(10600, "#ffffffff"), key(11700, "#ffffdcc0"),
                    key(12700, "#ffffb49c"), key(13600, "#ffffffff"), key(22200, "#ffffffff"), key(23300, "#ffffb8a8"),
                ],
            }
        }
    })
}

pub fn add(c: Content) -> Content {
    c.java_file("minecraft/textures/environment/clouds.png", SHAPES)
        .bedrock_file("textures/environment/clouds.png", SHAPES)
        .world_file("daybreak/timeline/clouds.json", colours().to_string())
        .world_file("minecraft/tags/timeline/in_overworld.json", json!({ "values": ["daybreak:clouds"] }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_goes_round() {
        let day = colours();
        let keys = day["tracks"]["minecraft:visual/cloud_color"]["keyframes"].as_array().unwrap();
        let at: Vec<u64> = keys.iter().map(|k| k["ticks"].as_u64().unwrap()).collect();
        assert!(at.is_sorted_by(|a, b| a < b) && at.last() < Some(&24000), "{at:?}");
        assert!(keys.iter().all(|k| k["value"].as_str().unwrap().len() == 9));
    }
}
