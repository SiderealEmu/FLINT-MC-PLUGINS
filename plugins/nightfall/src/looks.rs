//! What the nights look like. Pictures are drawn by `tools/gen_nightfall.py`.
//!
//! **Nobody has an advantage.** A server can't change Bedrock's light, only how far one sees, so that is all that makes
//! a night darker, and it is the same number of blocks for both (`air`). Java's light is left as bright as the game has
//! it; under a red moon it has another hue of the same brightness.
//!
//! **Java** (26.1 and newer) has timelines, which change fog and sky by a clock, and each player can be told
//! another time on a clock. So there is a clock for each shade and one for the moon. The game's phases are eight and
//! no more, so the red moon is the picture of the new moon, and at a real new moon the moon is turned to where the
//! sun is: below the ground.
//!
//! **Bedrock** has fogs for each player, in steps, and shows the moon of the day it is told.

use crate::night::{MONTH, Moon, NEW, Shades};
use flint_plugin::prelude::*;
use serde_json::{Value, json};

/// A clock goes this far for all of a shade, and this far for each kind of moon.
pub const FULL: u32 = 1000;
/// How many steps Bedrock's fogs come in.
pub const STEPS: u32 = 10;
pub const CLOCKS: [&str; 3] = ["nightfall:dark", "nightfall:red", "nightfall:moon"];
const PHASES: [&str; MONTH as usize] = ["full_moon", "waning_gibbous", "third_quarter", "waning_crescent", "new_moon", "waxing_crescent", "first_quarter", "waxing_gibbous"];

/// What the clocks show.
pub fn clocks(s: Shades, moon: Moon) -> [u32; 3] {
    let part = |v: f64| (v * FULL as f64).round() as u32;
    let moon = match moon {
        Moon::Day(n) => n as u32,
        Moon::None => 8,
        Moon::Red => 9,
    };
    // (In the middle of its step, so that nothing hangs on a tick.)
    [part(s.dark), part(s.red), moon * FULL + FULL / 2]
}

/// The day a Bedrock player is told instead of the world's, if another, for its moon.
pub fn told_day(day: u64, moon: Moon) -> Option<u64> {
    match moon {
        Moon::Day(_) => None,
        // The thinnest there is: the place of the new moon is the red one's.
        Moon::None => Some(day + 1),
        Moon::Red => Some(day - day % MONTH + NEW),
    }
}

/// The fog of a Bedrock player, if any: that of the strongest shade.
pub fn fog(s: Shades) -> Option<String> {
    let step = |v: f64| (v * STEPS as f64).round() as u32;
    [("red", step(s.red)), ("dark", step(s.dark))].into_iter().filter(|f| f.1 > 0).max_by_key(|f| f.1).map(|(name, n)| format!("nightfall:{name}_{n}"))
}

fn fade(modifier: &str, from: &str, to: &str) -> Value {
    json!({ "modifier": modifier, "keyframes": [{ "ticks": 0, "value": from }, { "ticks": FULL, "value": to }] })
}

/// How near the fog is, from none of it to all. The game's own starts at once and ends 1024 blocks away.
fn near(name: &str, end: bool) -> Value {
    let frames: Vec<Value> = (0..=STEPS)
        .map(|n| {
            let (from, to) = if n == 0 { (0.0, 1024.0) } else { air(name, n as f64 / STEPS as f64) };
            json!({ "ticks": n * FULL / STEPS, "value": ((if end { to } else { from }) * 100.0).round() / 100.0 })
        })
        .collect();
    json!({ "modifier": if end { "minimum" } else { "maximum" }, "keyframes": frames })
}

fn java(mut c: Content) -> Content {
    let phases: Vec<Value> = (0..10).map(|n| json!({ "ticks": n * FULL, "value": PHASES[if n < 8 { n as usize } else { NEW as usize }] })).collect();
    let turned: Vec<Value> = [(0, 0.0), (8, 180.0), (9, 0.0)].iter().map(|(n, v)| json!({ "ticks": n * FULL, "value": v })).collect();
    let all = [
        json!({
            "minecraft:visual/fog_start_distance": near("dark", false),
            "minecraft:visual/fog_end_distance": near("dark", true),
            "minecraft:visual/fog_color": fade("alpha_blend", "#00010103", "#ff010103"),
        }),
        json!({
            "minecraft:visual/fog_start_distance": near("red", false),
            "minecraft:visual/fog_end_distance": near("red", true),
            "minecraft:visual/sky_light_color": fade("alpha_blend", "#00ff5a48", "#f0ff5a48"),
            "minecraft:visual/fog_color": fade("alpha_blend", "#00320404", "#ff320404"),
            "minecraft:visual/sky_color": fade("alpha_blend", "#001c0203", "#ff1c0203"),
            "minecraft:visual/cloud_color": fade("alpha_blend", "#00500e0c", "#d0500e0c"),
        }),
        json!({
            "minecraft:visual/moon_phase": { "keyframes": phases },
            "minecraft:visual/moon_angle": { "modifier": "add", "ease": "constant", "keyframes": turned },
        }),
    ];
    for (clock, tracks) in CLOCKS.iter().zip(all) {
        let name = clock.trim_start_matches("nightfall:");
        c = c.world_file(&format!("nightfall/world_clock/{name}.json"), "{}").world_file(&format!("nightfall/timeline/{name}.json"), json!({ "clock": clock, "tracks": tracks }).to_string());
    }
    c.world_file("minecraft/tags/timeline/in_overworld.json", json!({ "values": CLOCKS }).to_string())
        .java_file("minecraft/textures/environment/celestial/moon/new_moon.png", &include_bytes!("../assets/red_moon.png")[..])
}

/// From where to where the fog thickens, in blocks, on both editions.
pub fn air(name: &str, part: f64) -> (f64, f64) {
    let blocks = |far: f64, near: f64| far * (near / far).powf(part);
    match name {
        "dark" => (blocks(120.0, 4.0), blocks(260.0, 58.0)),
        _ => (blocks(120.0, 10.0), blocks(300.0, 150.0)),
    }
}

/// Bedrock's fog of a step. At night the game shows only about a sixteenth of the colour, so the red one is as strong
/// as can be.
fn bedrock_air(name: &str, part: f64) -> Value {
    let usual = [171.0, 210.0, 255.0];
    let full = if name == "dark" { [16.0, 16.0, 32.0] } else { [255.0, 40.0, 24.0] };
    let [r, g, b] = [0, 1, 2].map(|i| (usual[i] + (full[i] - usual[i]) * part).round() as u8);
    let (from, to) = air(name, part);
    json!({ "fog_start": from, "fog_end": to, "fog_color": format!("#{r:02x}{g:02x}{b:02x}"), "render_distance_type": "fixed" })
}

fn bedrock(mut c: Content) -> Content {
    for name in ["dark", "red"] {
        for n in 1..=STEPS {
            let air = bedrock_air(name, n as f64 / STEPS as f64);
            let file = json!({ "format_version": "1.21.90", "minecraft:fog_settings": { "description": { "identifier": format!("nightfall:{name}_{n}") }, "distance": { "air": air, "weather": air } } });
            c = c.bedrock_file(&format!("fogs/nightfall_{name}_{n}.json"), file.to_string());
        }
    }
    c.bedrock_file("textures/environment/moon_phases.png", &include_bytes!("../assets/moons.png")[..])
}

pub fn content() -> Content {
    bedrock(java(Content::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_moon_has_its_day() {
        assert_eq!((told_day(8, Moon::Red), told_day(12, Moon::None), told_day(9, Moon::Day(1))), (Some(12), Some(13), None));
        assert_eq!(clocks(Shades { dark: 0.5, ..Shades::default() }, Moon::Red), [500, 0, 9500]);
    }

    #[test]
    fn one_fog_at_a_time() {
        let s = |dark, red| fog(Shades { dark, red });
        assert_eq!((s(0.0, 0.0), s(0.52, 0.0), s(0.3, 1.0)), (None, Some("nightfall:dark_5".into()), Some("nightfall:red_10".into())));
    }

    /// Java's fog is as near as Bedrock's at every step, and nothing else makes the land brighter or darker.
    #[test]
    fn both_editions_see_equally_far() {
        for name in ["dark", "red"] {
            for n in 1..=STEPS {
                let b = bedrock_air(name, n as f64 / STEPS as f64);
                for (end, key) in [(false, "fog_start"), (true, "fog_end")] {
                    let j = &near(name, end)["keyframes"][n as usize];
                    assert_eq!(j["ticks"], n * FULL / STEPS);
                    assert!((j["value"].as_f64().unwrap() - b[key].as_f64().unwrap()).abs() < 0.01, "{name} {n} {key}");
                }
            }
        }
        assert!(!format!("{:?}", content()).contains("sky_light_factor"));
    }
}
