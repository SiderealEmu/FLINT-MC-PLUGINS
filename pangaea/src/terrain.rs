//! The shape of the land: the files of a data pack that take the place of vanilla's terrain
//! functions.
//!
//! What decides which biome grows where stays vanilla's climate: temperature, vegetation,
//! continentalness, erosion, weirdness ("ridges") and depth keep the meaning and the range
//! they have there. Only where they are high and low, and what height follows from them, is
//! new. So vanilla's biomes, or another plugin's or data pack's that go by the same climate,
//! fit this land without knowing of it: peaks where erosion is low, beaches at the coast.
//!
//! Heights are written as vanilla writes them: 0 is just above the sea (y 63.5) and 1 is 128
//! blocks more.

use crate::config::Config;
use crate::df::*;
use serde_json::{Value, json};

const C: &str = "minecraft:overworld/continents";
const E: &str = "minecraft:overworld/erosion";
const W: &str = "minecraft:overworld/ridges";
/// Peaks and valleys: -1 in a valley's river, 1 on the ridge.
const PV: &str = "minecraft:overworld/ridges_folded";
const T: &str = "minecraft:overworld/temperature";
const V: &str = "minecraft:overworld/vegetation";

/// How far from a tunnel's middle a place is that has nothing to do with it: a tunnel's
/// wall is at 1, and what it does to the water around it ends at 6.
const FAR: f64 = 64.0;
/// From here on `FAR` stands in for how far above or below the middle a place is.
const NEAR_UP: f64 = 9.0;

/// A file: its path below `data/`, its contents, and whether it only changes parts of
/// vanilla's.
pub struct File {
    pub path: String,
    pub json: Value,
    pub merge: bool,
}

struct Files(Vec<File>);

impl Files {
    fn put(&mut self, path: String, json: Value, merge: bool) {
        self.0.push(File { path, json, merge });
    }
    /// One of vanilla's functions, made anew.
    fn vanilla(&mut self, name: &str, f: Value) {
        self.put(format!("minecraft/worldgen/density_function/overworld/{name}.json"), f, false);
    }
    /// A function of our own; gives its name.
    fn own(&mut self, name: &str, f: Value) -> String {
        self.put(format!("pangaea/worldgen/density_function/{name}.json"), f, false);
        format!("pangaea:{name}")
    }
    /// A noise of our own; gives its name.
    fn noise(&mut self, name: &str, base: i32, strengths: &[f64]) -> String {
        self.put(format!("pangaea/worldgen/noise/{name}.json"), noise_file(base, strengths), false);
        format!("pangaea:{name}")
    }
}

pub fn files(c: &Config) -> Vec<File> {
    let mut f = Files(Vec::new());
    climate(&mut f, c);
    height(&mut f, c);
    roughness(&mut f, c);
    underground(&mut f, c);
    f.0
}

/// Where the climate's values are high and low.
fn climate(f: &mut Files, c: &Config) {
    let scale = 0.25 / c.climate_size;
    f.vanilla("temperature", flat_noise("minecraft:temperature", scale));
    f.vanilla("vegetation", flat_noise("minecraft:vegetation", scale));

    // Continents: a very wide noise with finer ones for the coasts, and always land around
    // the middle of the world, where players start.
    let n = f.noise("continents", -12, &[1.0, 0.9, 1.0, 1.2, 1.3, 1.2, 1.0, 1.0, 1.0]);
    let home = curve(from_origin(), &[(600.0, 0.45), (c.continent_size * 0.35, 0.0)]);
    let raw = add(add(flat_noise(&n, 4096.0 / c.continent_size), home), (c.land - 0.5) * 1.3);
    let main = curve(raw, &[(-0.84, -1.19), (-0.74, -1.02), (-0.4, -0.8), (-0.2, -0.455), (-0.07, -0.19), (0.0, -0.11), (0.1, 0.03), (0.35, 0.3), (0.9, 0.85), (1.3, 1.0)]);
    let main = f.own("continents", cache(main));
    let all = if c.islands > 0.0 {
        let n = f.noise("islands", -10, &[1.0, 1.0, 1.2, 1.0, 1.0, 1.0]);
        // More islands: a lower part of the noise is above water.
        let up = 0.62 - 0.17 * c.islands;
        let isles = curve(flat_noise(&n, 1024.0 / 1700.0), &[(up - 0.35, -1.2), (up - 0.25, -1.0), (up - 0.08, -0.455), (up, -0.19), (up + 0.04, -0.11), (up + 0.14, 0.03), (up + 0.4, 0.28)]);
        // (No island is higher than its curve's end.)
        within(main.as_str(), -1e6, 0.28, max(main.as_str(), isles), main.as_str())
    } else {
        Value::from(main)
    };
    f.vanilla("continents", cache(all));

    // Mountain ranges follow the lines where a wide noise is 0: long, winding, and never
    // ending of themselves. A second noise and the coast say where they rise.
    let lines = f.noise("ranges", -12, &[1.0, 0.8, 0.7, 0.6, 0.6, 0.5, 0.5]);
    let gate = f.noise("range_gate", -11, &[1.0, 1.0, 0.5]);
    let w = 0.13 * c.range_width;
    let near = curve(abs(flat_noise(&lines, 4096.0 / c.range_spacing)), &[(0.0, 1.0), (w * 0.45, 0.93), (w, 0.45), (w * 1.8, 0.0)]);
    let rises = curve(flat_noise(&gate, 2048.0 / (c.range_spacing * 0.6)), &[(-0.45, 0.0), (-0.22, 0.85), (0.0, 1.0)]);
    let inland = curve(C, &[(-0.19, 0.0), (-0.1, 0.45), (0.15, 0.9), (0.3, 1.0)]);
    let range = f.own("range", cache(only_at(inland, |inland| mul(mul(near, rises), inland))));
    let n = f.noise("erosion", -11, &[1.0, 1.1, 0.6, 0.8, 0.8]);
    let base = curve(flat_noise(&n, 2048.0 / 3600.0), &[(-0.9, -0.42), (-0.5, -0.33), (-0.25, -0.17), (0.0, 0.12), (0.3, 0.42), (0.5, 0.52), (0.8, 0.8)]);
    f.vanilla("erosion", cache(lerp(range, base, -1.0)));

    f.vanilla("ridges", cache(flat_noise("minecraft:ridge", 0.25 / c.valley_size)));
}

/// How high the ground is for a climate.
fn height(f: &mut Files, c: &Config) {
    let deep = |vanilla: f64, ours: f64| vanilla + (ours - vanilla) * c.ocean_depth;
    let h = c.mountain_height;
    let pv = |points: &[(f64, f64)]| line(PV, points);
    // For each erosion, the height from the valley's river to the ridge. Further inland all
    // of it is higher.
    let land = |k: f64, up: f64| {
        let m = |lo: f64, mid: f64, hi: f64| pv(&[(-1.0, lo * k * h), (-0.5, (lo * 0.6 + mid * 0.4) * k * h), (0.1, mid * k * h), (1.0, hi * k * h)]);
        spline(
            E,
            &[
                (-1.0, m(0.72, 1.28, 1.74)),
                (-0.75, m(0.42, 0.86, 1.36)),
                (-0.45, m(0.22, 0.46, 0.8)),
                (-0.36, pv(&[(-1.0, -0.16), (-0.8, -0.05), (-0.6, 0.42 * k), (0.4, 0.45 * k), (1.0, 0.52 * k)])),
                (-0.22, pv(&[(-1.0, -0.14), (-0.8, -0.05), (-0.45, 0.2 * k), (0.4, 0.36 * k), (1.0, 0.5 * k)])),
                (-0.05, pv(&[(-1.0, -0.13), (-0.8, -0.06), (-0.5, 0.05 + up), (0.1, 0.13 * k + up), (1.0, 0.36 * k)])),
                (0.2, pv(&[(-1.0, -0.12), (-0.8, -0.06), (-0.55, 0.025 + up), (0.1, 0.05 + up), (1.0, 0.16 * k + up)])),
                (0.42, pv(&[(-1.0, -0.12), (-0.8, -0.06), (-0.55, 0.02 + up), (0.1, 0.04 + up), (1.0, 0.12 * k + up)])),
                (0.46, pv(&[(-1.0, -0.12), (-0.8, -0.06), (-0.4, 0.05 + up), (0.0, 0.2 * k), (1.0, 0.24 * k)])),
                (0.54, pv(&[(-1.0, -0.12), (-0.8, -0.06), (-0.4, 0.05 + up), (0.0, 0.2 * k), (1.0, 0.24 * k)])),
                (0.6, pv(&[(-1.0, -0.1), (-0.8, -0.05), (-0.55, 0.0), (0.1, 0.02 + up), (1.0, 0.09 + up)])),
                (0.8, pv(&[(-1.0, -0.06), (-0.7, -0.03), (-0.4, -0.012), (0.2, 0.0), (1.0, 0.05)])),
            ],
        )
    };
    let by_climate = curves(
        C,
        &[
            // Mushroom islands, in the middle of the widest oceans.
            (-1.19, Value::from(0.24)),
            (-1.12, Value::from(0.09)),
            (-1.06, Value::from(0.01)),
            (-1.03, Value::from(-0.12)),
            (-0.96, Value::from(deep(-0.222, -0.6))),
            (-0.7, Value::from(deep(-0.222, -0.55))),
            (-0.46, Value::from(deep(-0.18, -0.34))),
            (-0.3, Value::from(deep(-0.12, -0.2))),
            (-0.18, Value::from(-0.09)),
            (-0.14, land(0.12, -0.03)),
            (-0.08, land(0.5, 0.0)),
            (0.1, land(0.78, 0.02)),
            (0.35, land(1.0, 0.05)),
            (1.0, land(1.0, 0.12)),
        ],
    );
    let mut sum = add(-0.50375, by_climate);

    // The open sea's floor has hills, and trenches where a noise is 0.
    if c.ocean_depth > 0.0 {
        let hills = f.noise("sea_hills", -8, &[1.0, 1.0, 0.8, 0.6]);
        let trench = f.noise("trenches", -10, &[1.0, 0.7, 0.5, 0.4]);
        let cut = curve(abs(flat_noise(&trench, 0.6)), &[(0.0, -0.16), (0.03, -0.12), (0.09, 0.0)]);
        let sea = curve(C, &[(-1.0, 0.0), (-0.94, 1.0), (-0.6, 1.0), (-0.42, 0.0)]);
        sum = add(sum, only_at(sea, |sea| mul(mul(sea, c.ocean_depth), add(mul(flat_noise(&hills, 1.0), 0.16), cut))));
    }
    if c.ocean_depth > 0.0 {
        // Vanilla's monuments stand at y 39, which is far above this floor.
        f.put("minecraft/worldgen/structure/monument.json".into(), json!({"flint:on_sea_floor": true}), true);
    }
    // High plains in steps.
    if c.plateaus {
        let n = f.noise("plateaus", -9, &[1.0, 0.7, 0.4, 0.3]);
        let steps = curve(flat_noise(&n, 0.8), &[(-0.05, 0.0), (0.0, 0.5), (0.26, 0.5), (0.31, 1.0)]);
        let e = curve(E, &[(-0.5, 0.0), (-0.4, 1.0), (-0.24, 1.0), (-0.14, 0.0)]);
        let v = curve(PV, &[(-0.8, 0.0), (-0.55, 1.0)]);
        let i = curve(C, &[(0.0, 0.0), (0.2, 1.0)]);
        sum = add(sum, only_at(mul(mul(e, v), i), |here| mul(here, mul(steps, 0.5))));
    }
    let off_river = curve(PV, &[(-0.75, 0.0), (-0.45, 1.0)]);
    let ashore = curve(C, &[(-0.12, 0.0), (0.0, 1.0)]);
    let place = f.own("off_water", cache(mul(off_river, ashore)));
    if c.dunes {
        let n = f.noise("dunes", -7, &[1.0, 0.35, 0.1]);
        let crest = curve(abs(flat_noise(&n, 1.1)), &[(0.0, 0.13), (0.12, 0.075), (0.5, 0.0)]);
        let hot = curve(T, &[(0.52, 0.0), (0.62, 1.0)]);
        let e = curve(E, &[(-0.2, 0.0), (-0.08, 1.0), (0.42, 1.0), (0.5, 0.0)]);
        sum = add(sum, only_at(mul(e.clone(), place.as_str()), |_| only_at(mul(mul(hot, e), place.as_str()), |here| mul(here, crest))));
    }
    if c.jungle_pillars {
        let n = f.noise("pillars", -5, &[1.0, 0.4]);
        let some = f.noise("pillar_places", -9, &[1.0, 0.5]);
        let stand = curve(flat_noise(&n, 1.0), &[(0.42, 0.0), (0.52, 0.75), (0.9, 1.0)]);
        let warm = curve(T, &[(0.2, 0.0), (0.26, 1.0), (0.5, 1.0), (0.55, 0.0)]);
        let wet = curve(V, &[(0.3, 0.0), (0.38, 1.0)]);
        let here = curve(flat_noise(&some, 1.0), &[(-0.05, 0.0), (0.1, 1.0)]);
        let e = curve(E, &[(-0.3, 0.0), (-0.2, 1.0), (0.42, 1.0), (0.5, 0.0)]);
        let jungle = only_at(mul(warm, wet), |jungle| mul(mul(jungle, mul(here, e.clone())), place.as_str()));
        sum = add(sum, only_at(mul(e, place.as_str()), |_| only_at(jungle, |here| mul(here, mul(stand, 0.6)))));
    }
    f.vanilla("offset", cache(lerp(json!({"type": "minecraft:blend_alpha"}), json!({"type": "minecraft:blend_offset"}), sum)));
}

/// How far the ground strays from that height: overhangs, crags, jagged peaks.
fn roughness(f: &mut Files, c: &Config) {
    let blend = |first: f64, second: Value| cache(lerp(json!({"type": "minecraft:blend_alpha"}), first, second));
    // The higher, the closer the ground keeps to its height.
    let shattered = |lo: f64| line(PV, &[(-0.7, lo), (-0.15, 1.4)]);
    let inland = spline(
        E,
        &[
            (-1.0, line(PV, &[(-0.6, 5.0), (0.4, 3.4)])),
            (-0.6, line(PV, &[(-0.6, 5.5), (0.4, 4.0)])),
            (-0.42, line(W, &[(-0.05, 6.0), (0.05, 3.2)])),
            (-0.33, line(W, &[(-0.2, 6.3), (0.2, 5.0)])),
            (-0.1, line(W, &[(-0.05, 3.2), (0.05, 6.0)])),
            (0.05, line(W, &[(-0.2, 6.0), (0.2, 4.8)])),
            (0.42, line(W, &[(-0.2, 6.0), (0.2, 4.8)])),
            (0.46, shattered(5.0)),
            (0.54, shattered(5.0)),
            (0.58, Value::from(5.0)),
        ],
    );
    let factor = curves(C, &[(-0.6, Value::from(3.2)), (-0.3, Value::from(4.4)), (-0.17, Value::from(5.8)), (-0.05, inland.clone())]);
    f.vanilla("factor", blend(10.0, factor));

    let peaks = |s: f64| line(PV, &[(0.15, 0.0), (0.5, 0.35 * s), (1.0, s)]);
    let jag = curves(C, &[(-0.11, Value::from(0.0)), (0.1, spline(E, &[(-1.0, peaks(0.42)), (-0.72, peaks(0.4)), (-0.5, peaks(0.2)), (-0.375, Value::from(0.0))]))]);
    f.vanilla("jaggedness", blend(0.0, mul(jag, c.mountain_height)));
}

/// What runs under the land, and the top of the world.
fn underground(f: &mut Files, c: &Config) {
    // Vanilla thins the land out from y 240 up, so that nothing reaches the top. Here that
    // starts higher.
    let top = json!({"from_coordinate": 294, "to_coordinate": 312});
    let mut last = json!({"left": {"left": {"input": {"input": {"left": {"input": {"second": {"alpha": top}}}}}}}});
    f.put(
        "minecraft/worldgen/density_function/overworld/preliminary_surface_level.json".into(),
        json!({"density": {"left": {"second": {"alpha": top}}}}),
        true,
    );

    let mut tunnels: Vec<Value> = Vec::new();
    let mut flooded = json!({"type": "minecraft:noise", "noise": "minecraft:aquifer_fluid_level_floodedness", "xz_scale": 1.0, "y_scale": 0.67});
    let mut dry = None;
    if c.underground_rivers {
        // Where the weirdness is 0 there is a river; where the mountains above are too high
        // for it, it runs in a tunnel at the same height.
        let width = f.noise("river_width", -8, &[1.0, 0.6]);
        let rough = f.noise("river_walls", -5, &[1.0, 1.0, 0.7]);
        let w = curve(flat_noise(&width, 1.0), &[(-0.6, 0.028), (0.0, 0.05), (0.6, 0.085)]);
        let side = cache(add(square(json!({"type": "minecraft:div", "left": W, "right": w})), curve(C, &[(-0.16, 9.0), (-0.1, 0.0)])));
        let up = square(add(by_height((-64, -126.0 / 15.0), (320, 258.0 / 15.0)), 0.0));
        // From one corner of a cell to the next `W / w` changes by less than `6 / valley_size`.
        let wide = (2.0 + 6.0 / c.valley_size).powi(2);
        // (Out at sea the curve above has it at 9 or more.)
        let side_near = |then| within(C, -0.2, 1e6, within(side.clone(), -1e6, wide, then, FAR), FAR);
        let inside = f.own("river_tunnel", within(up.clone(), -1e6, NEAR_UP, side_near(add(add(side.clone(), up), mul(noise(&rough, 1.0, 1.0), 0.45))), FAR));
        tunnels.push(mul(add(inside.as_str(), -1.0), 0.6));
        // Water up to the sea's level in it and around it, whatever else is there.
        flooded = max(flooded, curve(inside.as_str(), &[(3.0, 1.0), (5.0, -1.0)]));
        dry = Some(curve(inside.as_str(), &[(4.0, -1.0), (6.0, 1.0)]));
    }
    if c.lava_rivers {
        let n = f.noise("lava_rivers", -9, &[1.0, 0.8, 0.5, 0.3]);
        let rough = f.noise("lava_walls", -5, &[1.0, 1.0, 0.7]);
        let side = cache(square(mul(flat_noise(&n, 0.5), 28.0)));
        let up = square(by_height((-64, -12.0 / 9.0), (320, 372.0 / 9.0)));
        let sum = add(add(side.clone(), up.clone()), mul(noise(&rough, 1.0, 1.0), 0.45));
        let inside = f.own("lava_tunnel", within(up, -1e6, NEAR_UP, within(side, -1e6, 36.0, sum, FAR), FAR));
        tunnels.push(mul(add(inside.as_str(), -1.0), 0.6));
        flooded = min(flooded, curve(inside.as_str(), &[(3.0, -1.0), (5.0, 1.0)]));
    }
    if let Some(all) = tunnels.into_iter().reduce(min) {
        let all = f.own("tunnels", coarse(all));
        last["left"]["right"] = min("minecraft:overworld/caves/noodle", all);
        let mut aquifers = json!({"fluid_level_floodedness": flooded});
        if let Some(near) = dry {
            // Vanilla keeps the deep dark dry: not where a river runs through.
            // (Only whether this is above 0 counts, so what is quickest to work out goes first.)
            let deep = max(json!({"type": "minecraft:sub", "left": "minecraft:overworld/depth", "right": 0.9}), 0.0);
            aquifers["exclusion"] = within(E, -1e6, -0.225, min(near, deep), -1.0);
        }
        f.put("minecraft/worldgen/noise_settings/overworld.json".into(), json!({ "aquifers": aquifers }), true);
    }
    f.put("minecraft/worldgen/density_function/overworld/final_density.json".into(), last, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every function and noise of ours that a file names is there, whatever is turned off.
    #[test]
    fn names_lead_somewhere() {
        fn names(v: &Value, out: &mut HashSet<String>) {
            match v {
                Value::String(s) if s.starts_with("pangaea:") => {
                    out.insert(s.clone());
                }
                Value::Array(a) => a.iter().for_each(|v| names(v, out)),
                Value::Object(o) => o.values().for_each(|v| names(v, out)),
                _ => {}
            }
        }
        let plain = Config { islands: 0.0, ocean_depth: 0.0, underground_rivers: false, lava_rivers: false, plateaus: false, dunes: false, jungle_pillars: false, ..Config::default() };
        for c in [Config::default(), Config { underground_rivers: false, ..Config::default() }, plain] {
            let files = files(&c);
            let paths: HashSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
            assert_eq!(paths.len(), files.len(), "no path twice");
            let mut used = HashSet::new();
            files.iter().for_each(|f| names(&f.json, &mut used));
            for n in used {
                let n = &n["pangaea:".len()..];
                assert!(["density_function", "noise"].iter().any(|d| paths.contains(format!("pangaea/worldgen/{d}/{n}.json").as_str())), "{n}");
            }
        }
    }
}
