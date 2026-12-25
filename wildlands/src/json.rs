//! Small helpers that write what a data pack holds: block states, state providers, number
//! providers and placements.

use serde_json::{Map, Value, json};

/// `minecraft:` in front of an id that names no namespace.
pub fn full(id: &str) -> String {
    if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") }
}

/// A block state written the way commands do: `oak_log[axis=y]`.
pub fn state(s: &str) -> Value {
    let (id, props) = s.split_once('[').map_or((s, ""), |(id, p)| (id, p.trim_end_matches(']')));
    let mut o = Map::new();
    o.insert("id".into(), Value::from(full(id)));
    if !props.is_empty() {
        let p = props.split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), Value::from(v))).collect();
        o.insert("properties".into(), Value::Object(p));
    }
    Value::Object(o)
}

/// Plants that grow as one to four pieces lying in any direction.
fn pieces(id: &str) -> Option<&'static str> {
    match id {
        "pink_petals" | "wildflowers" => Some("flower_amount"),
        "leaf_litter" => Some("segment_amount"),
        _ => None,
    }
}

/// A provider that picks among blocks by weight.
pub fn pick(blocks: &[(&str, i32)]) -> Value {
    if let [(one, _)] = blocks {
        if pieces(one).is_none() {
            return state(one);
        }
    }
    let mut entries = Vec::new();
    for &(b, w) in blocks {
        match pieces(b) {
            Some(prop) => {
                for (n, facing) in ["north", "east", "south", "west"].iter().enumerate() {
                    entries.push(json!({"data": state(&format!("{b}[facing={facing},{prop}={}]", n + 1)), "weight": w}));
                }
            }
            // Among pieces, which count four times.
            None if blocks.iter().any(|(b, _)| pieces(b).is_some()) => entries.push(json!({"data": state(b), "weight": w * 4})),
            None => entries.push(json!({"data": state(b), "weight": w})),
        }
    }
    json!({"type": "minecraft:weighted", "entries": entries})
}

/// A whole number between two, both included.
pub fn between(lo: i32, hi: i32) -> Value {
    if lo == hi { Value::from(lo) } else { json!({"type": "minecraft:uniform", "min_inclusive": lo, "max_inclusive": hi}) }
}

fn around(n: i32) -> Value {
    json!({"type": "minecraft:trapezoid", "min": -n, "max": n, "plateau": 0})
}

/// So many a chunk on average; below one, some chunks get none.
pub fn rate(per_chunk: f32) -> Value {
    let whole = per_chunk.floor() as i32;
    let more = ((per_chunk - per_chunk.floor()) * 100.0).round() as i32;
    if more == 0 {
        return json!({"type": "minecraft:count", "count": whole});
    }
    json!({"type": "minecraft:count", "count": {"type": "minecraft:weighted_list", "distribution": [
        {"data": whole, "weight": 100 - more}, {"data": whole + 1, "weight": more}]}})
}

pub fn square() -> Value {
    json!({"type": "minecraft:in_square"})
}

/// Only where the feature's own biome is.
pub fn here() -> Value {
    json!({"type": "minecraft:biome"})
}

pub fn heightmap(name: &str) -> Value {
    json!({"type": "minecraft:heightmap", "heightmap": name})
}

pub fn up(y: i32) -> Value {
    json!({"type": "minecraft:offset", "x": 0, "y": y, "z": 0})
}

/// The most blocks one offset may move by. The server does not start with a larger one in it.
pub const REACH: i32 = 16;

/// So many blocks up (or down), in as many steps as that takes.
pub fn far_up(mut y: i32) -> Vec<Value> {
    let mut steps = Vec::new();
    while y.abs() > REACH {
        let step = y.clamp(-REACH, REACH);
        steps.push(up(step));
        y -= step;
    }
    steps.push(up(y));
    steps
}

pub fn only(predicate: Value) -> Value {
    json!({"type": "minecraft:block_predicate_filter", "predicate": predicate})
}

pub fn air() -> Value {
    json!({"type": "minecraft:matching_block_tag", "tag": "minecraft:air"})
}

/// On dry land.
pub fn dry() -> Value {
    json!({"type": "minecraft:surface_water_depth_filter", "max_water_depth": 0})
}

/// The block below is one of these.
pub fn on(blocks: &[&str]) -> Value {
    let b: Vec<String> = blocks.iter().map(|b| full(b)).collect();
    only(json!({"type": "minecraft:matching_blocks", "blocks": b, "offset": [0, -1, 0]}))
}

/// Ground on every side at this distance, so that water doesn't hang over a cliff.
pub fn level(distance: i32) -> Value {
    let sides = [(distance, 0), (-distance, 0), (0, distance), (0, -distance)];
    let solid: Vec<Value> = sides.iter().map(|(x, z)| json!({"type": "minecraft:solid", "offset": [x, -2, z]})).collect();
    only(json!({"type": "minecraft:all_of", "predicates": solid}))
}

/// `tries` places around the one before.
pub fn scatter(tries: i32, spread: i32, height: i32) -> Vec<Value> {
    vec![
        json!({"type": "minecraft:count", "count": tries}),
        json!({"type": "minecraft:offset", "x": around(spread), "y": around(height), "z": around(spread)}),
    ]
}

/// A cave's floor or ceiling: `n` tries a chunk at any height below the ground.
pub fn cave(n: i32, floor: bool) -> Vec<Value> {
    vec![
        json!({"type": "minecraft:count", "count": n}),
        square(),
        json!({"type": "minecraft:height_range", "height": {"type": "minecraft:uniform", "min_inclusive": {"above_bottom": 0}, "max_inclusive": {"absolute": 120}}}),
        json!({"type": "minecraft:environment_scan", "direction_of_search": if floor { "down" } else { "up" }, "max_steps": 12,
            "target_condition": {"type": "minecraft:solid"}, "allowed_search_condition": air()}),
        up(if floor { 1 } else { -1 }),
        here(),
    ]
}
