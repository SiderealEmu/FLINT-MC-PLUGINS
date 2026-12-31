//! What the nights look like. Pictures are drawn by `tools/gen_nightfall.py`.
//!
//! **Java** (26.1 and newer) has timelines, which change light, fog and sky by a clock, and each player can be told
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
pub const CLOCKS: [&str; 4] = ["nightfall:dark", "nightfall:bright", "nightfall:red", "nightfall:moon"];
const PHASES: [&str; MONTH as usize] = ["full_moon", "waning_gibbous", "third_quarter", "waning_crescent", "new_moon", "waxing_crescent", "first_quarter", "waxing_gibbous"];

/// What the four clocks show.
pub fn clocks(s: Shades, moon: Moon) -> [u32; 4] {
    let part = |v: f64| (v * FULL as f64).round() as u32;
    let moon = match moon {
        Moon::Day(n) => n as u32,
        Moon::None => 8,
        Moon::Red => 9,
    };
    // (In the middle of its step, so that nothing hangs on a tick.)
    [part(s.dark), part(s.bright), part(s.red), moon * FULL + FULL / 2]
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
    [("red", step(s.red)), ("dark", step(s.dark)), ("bright", step(s.bright))].into_iter().filter(|f| f.1 > 0).max_by_key(|f| f.1).map(|(name, n)| format!("nightfall:{name}_{n}"))
}

fn fade(modifier: &str, from: &str, to: &str) -> Value {
    json!({ "modifier": modifier, "keyframes": [{ "ticks": 0, "value": from }, { "ticks": FULL, "value": to }] })
}

fn grow(modifier: &str, to: f64) -> Value {
    json!({ "modifier": modifier, "keyframes": [{ "ticks": 0, "value": 1.0 }, { "ticks": FULL, "value": to }] })
}

fn java(mut c: Content) -> Content {
    let phases: Vec<Value> = (0..10).map(|n| json!({ "ticks": n * FULL, "value": PHASES[if n < 8 { n as usize } else { NEW as usize }] })).collect();
    let turned: Vec<Value> = [(0, 0.0), (8, 180.0), (9, 0.0)].iter().map(|(n, v)| json!({ "ticks": n * FULL, "value": v })).collect();
    let all = [
        json!({
            "minecraft:visual/sky_light_factor": grow("multiply", 0.2),
            "minecraft:visual/fog_color": fade("multiply", "#ffffff", "#303038"),
            "minecraft:visual/star_brightness": grow("multiply", 1.6),
        }),
        json!({
            "minecraft:visual/sky_light_factor": grow("multiply", 2.3),
            "minecraft:visual/sky_light_color": fade("alpha_blend", "#00e8ecff", "#e0e8ecff"),
            "minecraft:visual/fog_color": fade("alpha_blend", "#00263456", "#c0263456"),
            "minecraft:visual/sky_color": fade("alpha_blend", "#000c1634", "#ff0c1634"),
            "minecraft:visual/cloud_color": fade("alpha_blend", "#00566488", "#a0566488"),
            "minecraft:visual/star_brightness": grow("multiply", 0.6),
        }),
        json!({
            "minecraft:visual/sky_light_factor": grow("multiply", 1.7),
            "minecraft:visual/sky_light_color": fade("alpha_blend", "#00ff5a48", "#f0ff5a48"),
            "minecraft:visual/fog_color": fade("alpha_blend", "#00480c0a", "#f0480c0a"),
            "minecraft:visual/sky_color": fade("alpha_blend", "#00260406", "#ff260406"),
            "minecraft:visual/cloud_color": fade("alpha_blend", "#00661c18", "#d0661c18"),
            "minecraft:visual/star_brightness": grow("multiply", 0.5),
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

/// The air of a step: how far one sees, and its colour.
fn air(name: &str, part: f64) -> Value {
    let mix = |a: [f64; 3], b: [f64; 3]| {
        let [r, g, b] = [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * part).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    // (About what the game has at night.)
    let night = [10.0, 13.0, 24.0];
    let blocks = |far: f64, near: f64| far * (near / far).powf(part);
    match name {
        "dark" => json!({ "fog_start": blocks(120.0, 4.0), "fog_end": blocks(260.0, 58.0), "fog_color": mix(night, [1.0, 1.0, 3.0]), "render_distance_type": "fixed" }),
        "bright" => json!({ "fog_start": 0.92, "fog_end": 1.0, "fog_color": mix(night, [46.0, 62.0, 102.0]), "render_distance_type": "render" }),
        _ => json!({ "fog_start": blocks(120.0, 10.0), "fog_end": blocks(300.0, 150.0), "fog_color": mix(night, [112.0, 18.0, 14.0]), "render_distance_type": "fixed" }),
    }
}

fn bedrock(mut c: Content) -> Content {
    for name in ["dark", "bright", "red"] {
        for n in 1..=STEPS {
            let air = air(name, n as f64 / STEPS as f64);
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
        assert_eq!(clocks(Shades { dark: 0.5, ..Shades::default() }, Moon::Red), [500, 0, 0, 9500]);
    }

    #[test]
    fn one_fog_at_a_time() {
        let s = |dark, bright, red| fog(Shades { dark, bright, red });
        assert_eq!((s(0.0, 0.0, 0.0), s(0.52, 0.0, 0.0), s(0.3, 0.0, 1.0)), (None, Some("nightfall:dark_5".into()), Some("nightfall:red_10".into())));
    }
}
