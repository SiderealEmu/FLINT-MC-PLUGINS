//! Puts everything together into the files a data pack would hold.

use crate::biome::{Biome, Ground, step};
use crate::json::full;
use crate::tags::TAGS;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// One file of a data pack.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    /// `wildlands/worldgen/biome/steppe.json`, without the `data/` in front.
    pub path: String,
    pub contents: Vec<u8>,
    /// Only the keys it has replace those of the file that is there; the rest stays.
    pub merge: bool,
}

fn when(cond: Value, then: Value) -> Value {
    json!({"type": "minecraft:condition", "if_true": cond, "then_run": then})
}

fn sequence(rules: Vec<Value>) -> Value {
    json!({"type": "minecraft:sequence", "sequence": rules})
}

/// A block as a rule; `bands` is the badlands' layered clay.
fn block(b: &str) -> Value {
    if b == "bands" { json!({"type": "minecraft:bandlands"}) } else { json!({"type": "minecraft:block", "result_state": full(b)}) }
}

/// What holds up a block that would fall where a cave lies right below.
fn firm(b: &str) -> Option<&'static str> {
    match b {
        "sand" => Some("sandstone"),
        "red_sand" => Some("red_sandstone"),
        "gravel" => Some("stone"),
        _ => None,
    }
}

fn soil(b: &str) -> Value {
    match firm(b) {
        Some(f) => sequence(vec![when("minecraft:on_ceiling".into(), block(f)), block(b)]),
        None => block(b),
    }
}

/// One entry of `Ground::top`: `block`, `block:low..high` or `block@noise:low..high`.
fn patch(entry: &str) -> Value {
    let Some((what, range)) = entry.rsplit_once(':').filter(|(_, r)| r.contains("..")) else {
        return top(entry);
    };
    let (b, noise) = what.split_once('@').unwrap_or((what, "surface"));
    let (lo, hi) = range.split_once("..").expect("low..high");
    let bound = |s: &str| s.parse::<f64>().unwrap_or_else(|_| panic!("{entry}: {s} is no number"));
    let there = json!({"type": "minecraft:noise_threshold", "noise": full(noise), "min_threshold": bound(lo), "max_threshold": bound(hi)});
    if b == "water" || b == "ice" {
        // Puddles: only in the layer just below the sea's surface.
        let above = |y: i32| json!({"type": "minecraft:y_above", "anchor": {"absolute": y}, "add_stone_depth": false, "surface_depth_multiplier": 0});
        let layer = when(above(62), when(json!({"type": "minecraft:not", "invert": above(63)}), block(b)));
        return when(there, layer);
    }
    when(there, top(b))
}

/// The topmost block. Grass and moss do not grow under water.
fn top(b: &str) -> Value {
    match b {
        "grass_block" | "podzol" | "moss_block" | "mycelium" => sequence(vec![when("minecraft:not_underwater".into(), block(b)), block("dirt")]),
        _ => soil(b),
    }
}

/// The ground of one biome, from the top down.
fn ground(g: &Ground) -> Value {
    let mut rules = Vec::new();
    let mut surface = Vec::new();
    if let Some(s) = g.steep {
        surface.push(when(json!({"type": "minecraft:steep"}), block(s)));
        rules.push(when("minecraft:under_floor".into(), when(json!({"type": "minecraft:steep"}), block(s))));
    }
    // Puddles come before what lies under water, or they would never be.
    let (puddles, dry): (Vec<&str>, Vec<&str>) = g.top.iter().partition(|t| t.starts_with("water@") || t.starts_with("ice@"));
    let mut floor: Vec<Value> = puddles.into_iter().map(patch).collect();
    if let Some(w) = g.wet {
        floor.push(when(json!({"type": "minecraft:not", "invert": "minecraft:not_underwater"}), soil(w)));
    }
    floor.append(&mut surface);
    floor.extend(dry.into_iter().map(patch));
    rules.insert(0, when("minecraft:on_floor".into(), sequence(floor)));
    rules.push(when("minecraft:not_under_deep_water".into(), when("minecraft:under_floor".into(), soil(g.under))));
    if let Some(d) = g.deep {
        rules.push(when("minecraft:very_deep_under_floor".into(), block(d)));
    }
    sequence(rules)
}

fn is(ids: &[&str]) -> Value {
    json!({"type": "minecraft:biome", "biome_is": ids.iter().map(|id| format!("wildlands:{id}")).collect::<Vec<_>>()})
}

/// The rules of many biomes, a rule each. The server asks one after the other for every block,
/// so they are in groups: it learns with one question that a block is in none of the biomes, and
/// with a few which one it is in.
fn each(mut rules: Vec<(Vec<&str>, Value)>) -> Value {
    const TOGETHER: usize = 8;
    while rules.len() > 1 {
        rules = rules
            .chunks(TOGETHER)
            .map(|some| {
                let own = some.iter().map(|(ids, rule)| when(is(ids), rule.clone())).collect();
                (some.iter().flat_map(|(ids, _)| ids).copied().collect(), sequence(own))
            })
            .collect();
    }
    rules.pop().map_or_else(|| sequence(Vec::new()), |(ids, rule)| when(is(&ids), rule))
}

/// The rock and soil of all biomes, in front of vanilla's own rules.
fn material(biomes: &[Biome]) -> Value {
    let surface = biomes.iter().filter_map(|b| b.ground.as_ref().map(|g| (vec![b.id], ground(g)))).collect();
    let rock = |b: &Biome| {
        let bands = b.rock.iter().map(|&(rock, lo, hi)| {
            when(json!({"type": "minecraft:noise_threshold", "noise": "minecraft:sulfur_cave_gradient", "is_3d": true, "min_threshold": lo as f64, "max_threshold": hi as f64}), block(rock))
        });
        sequence(bands.collect())
    };
    let rocks = biomes.iter().filter(|b| !b.rock.is_empty()).map(|b| (vec![b.id], rock(b))).collect();
    sequence(vec!["minecraft:bedrock_floor".into(), when(json!({"type": "minecraft:above_preliminary_surface"}), each(surface)), each(rocks), "minecraft:overworld".into()])
}

/// Every file but the one that says where each biome lies ([`climate::dimension`]): these are
/// the same whatever the owner chose. A biome that is off is still known, since a world may
/// hold land of it from before.
pub fn build(all: &[Biome]) -> Vec<File> {
    let mut out = Vec::new();
    let mut json = |path: String, v: Value, merge: bool| out.push(File { path, contents: v.to_string().into_bytes(), merge });
    let mut tags: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut templates = Vec::new();
    for b in all {
        json(format!("wildlands/worldgen/biome/{}.json", b.id), b.json(), false);
        for (step, name, feature) in &b.features {
            debug_assert!(*step < step::COUNT);
            json(format!("wildlands/worldgen/placed_feature/{}/{name}.json", b.id), feature.clone(), false);
        }
        let own = TAGS.iter().find(|t| t.0 == b.like).unwrap_or_else(|| panic!("{} is like {}, whose tags are not known", b.id, b.like)).1;
        for t in own {
            tags.entry(t).or_default().push(format!("wildlands:{}", b.id));
        }
        templates.extend(b.files.iter().map(|(name, bytes)| File { path: format!("wildlands/structure/{name}.nbt"), contents: bytes.clone(), merge: false }));
    }
    for (t, ids) in tags {
        // Tags add to the game's by themselves.
        json(format!("minecraft/tags/worldgen/biome/{t}.json"), json!({"values": ids}), false);
    }
    json("wildlands/worldgen/material_rule/overworld.json".into(), material(all), false);
    for settings in ["overworld", "large_biomes", "amplified"] {
        json(format!("minecraft/worldgen/noise_settings/{settings}.json"), json!({"material_rule": "wildlands:overworld"}), true);
    }
    out.extend(templates);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn files_are_whole() {
        let files = build(&crate::list::all());
        let paths: HashSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths.len(), files.len(), "two files of one name");
        // Every feature and template a file names is there.
        for f in files.iter().filter(|f| f.path.ends_with(".json")) {
            let text = std::str::from_utf8(&f.contents).unwrap();
            for name in text.split('"').filter_map(|s| s.strip_prefix("wildlands:")).filter(|s| s.contains('/')) {
                assert!(
                    paths.contains(format!("wildlands/worldgen/placed_feature/{name}.json").as_str()) || paths.contains(format!("wildlands/structure/{name}.nbt").as_str()),
                    "{} names {name}, which is nowhere",
                    f.path
                );
            }
        }
        println!("{} files, {} bytes", files.len(), files.iter().map(|f| f.contents.len()).sum::<usize>());
    }

    /// Pumpkins and melons stay where they are put, in the air too: the file has to ask for ground.
    #[test]
    fn no_fruit_floats() {
        let mut seen = 0;
        for f in build(&crate::list::all()).iter().filter(|f| f.path.contains("placed_feature") && f.path.ends_with("_plants.json")) {
            let v: Value = serde_json::from_slice(&f.contents).unwrap();
            let feature = v["feature"].to_string();
            if crate::biome::FRUIT.iter().any(|b| feature.contains(&format!("\"minecraft:{b}\""))) {
                seen += 1;
                let last = v["placement"].as_array().unwrap().last().unwrap();
                assert_eq!(last["predicate"]["offset"], json!([0, -1, 0]), "{}", f.path);
                assert!(last["predicate"]["blocks"].as_array().unwrap().contains(&json!("minecraft:grass_block")), "{}", f.path);
            }
        }
        assert_eq!(seen, 2);
    }

    /// A server that finds a larger offset in a file does not start.
    #[test]
    fn no_offset_is_too_large() {
        fn look(v: &Value, path: &str) {
            if v["type"] == "minecraft:offset" {
                for axis in ["x", "y", "z"] {
                    let of = |key: &str| v[axis].get(key).unwrap_or(&v[axis]).as_i64();
                    let ends = [["min_inclusive", "max_inclusive"], ["min", "max"]].into_iter().find_map(|[a, b]| Some([of(a)?, of(b)?]));
                    let reach = crate::json::REACH as i64;
                    assert!(ends.is_some_and(|e| e.iter().all(|n| n.abs() <= reach)), "{path}: {v}");
                }
            }
            match v {
                Value::Object(o) => o.values().for_each(|v| look(v, path)),
                Value::Array(a) => a.iter().for_each(|v| look(v, path)),
                _ => {}
            }
        }
        for f in build(&crate::list::all()).iter().filter(|f| f.path.ends_with(".json")) {
            look(&serde_json::from_slice(&f.contents).unwrap(), &f.path);
        }
    }

    #[test]
    fn far_up_goes_all_the_way() {
        for y in -40..=80 {
            let steps = crate::json::far_up(y);
            assert_eq!(steps.iter().map(|s| s["y"].as_i64().unwrap()).sum::<i64>(), y as i64);
        }
    }

    /// The groups of [`each`] lead to the rules a list of one after the other would.
    #[test]
    fn every_biome_finds_its_own_rules() {
        fn of<'a>(rule: &'a Value, biome: &str, out: &mut Vec<&'a Value>) {
            if let Some(all) = rule.get("sequence") {
                all.as_array().unwrap().iter().for_each(|r| of(r, biome, out));
            } else if let Some(ids) = rule["if_true"].get("biome_is") {
                if ids.as_array().unwrap().iter().any(|id| id == biome) {
                    of(&rule["then_run"], biome, out);
                }
            } else {
                out.push(rule);
            }
        }
        let ids: Vec<String> = (0..70).map(|i| format!("b{i}")).collect();
        for n in [0, 1, 8, 9, 70] {
            let rules = each(ids[..n].iter().map(|id| (vec![id.as_str()], block(id))).collect());
            for (i, id) in ids.iter().enumerate() {
                let mut found = Vec::new();
                of(&rules, &format!("wildlands:{id}"), &mut found);
                let own = block(id);
                assert_eq!(found, if i < n { vec![&own] } else { Vec::new() }, "{id} of {n}");
            }
        }
    }
}
