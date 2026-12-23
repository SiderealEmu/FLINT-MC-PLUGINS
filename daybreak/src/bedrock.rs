//! The look as a Vibrant Visuals pack: Mojang's formats, filled from the same settings the
//! shaders for Java take.
//!
//! The game brings settings of its own for each biome, and they win over a pack's general ones.
//! So the pack defines the game's own names anew (`minecraft:default_atmospherics`), which
//! every biome that is not special goes by.
//!
//! Light has to stay on the scale of the game's own files, where the sun at noon is 100.
//! Microsoft's documentation shows real lux instead (100,000), which this pack had at first: a
//! thousand times what the game's special biomes next door have. On an Xbox the picture then got
//! brighter and brighter until it was white.

use crate::look::Look;
use serde_json::{Value, json};

/// Light as a screen shows it.
fn hex(c: [f64; 3]) -> String {
    // (Settings may be brighter than a screen: the colour stays, the brightness does not.)
    let top = c.iter().fold(1.0_f64, |a, &b| a.max(b));
    let [r, g, b] = c.map(|x| ((x.max(0.0) / top).powf(1.0 / 2.2) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] * (1.0 - t) + b[i] * t)
}

/// Bedrock's day goes from 0 at noon over sunset (0.25), midnight (0.5) and sunrise (0.75).
fn day<T: Into<Value>>(noon: T, low: T, night: T) -> Value
where
    T: Clone,
{
    json!({
        "0.0": noon.clone().into(), "0.17": noon.clone().into(), "0.25": low.clone().into(), "0.31": night.clone().into(),
        "0.69": night.into(), "0.75": low.into(), "0.83": noon.clone().into(), "1.0": noon.into(),
    })
}

/// The sun at noon in the game's own files, and the most it is in any of them.
const NOON: f64 = 100.0;

/// Every file of the pack but the pictures.
pub fn files(look: &Look) -> Vec<(&'static str, Value)> {
    let n = |name| look.number(name);
    let c = |name| look.color(name);
    let usual = Look::read("").0;
    // How much of the usual there is of something.
    let part = |name| if usual.number(name) == 0.0 { 1.0 } else { n(name) / usual.number(name) };
    let noon = (NOON * part("sun.strength")).clamp(0.0, NOON);
    let moon = (0.4 * part("moon.strength")).clamp(0.0, 1.0);
    let glare = (0.75 * n("glare")).clamp(0.0, 1.0);
    let mist = part("mist").clamp(0.0, 20.0);
    vec![
        (
            "lighting/global.json",
            json!({
                "format_version": "1.26.0",
                "minecraft:lighting_settings": {
                    "description": { "identifier": "minecraft:default_lighting" },
                    "directional_lights": {
                        "orbital": {
                            "sun": {
                                "illuminance": {
                                    "0.0": noon, "0.05": noon, "0.282": 0.01 * noon, "0.2915": 0.0001 * noon, "0.292": 0.0,
                                    "0.709": 0.0, "0.719": 0.01 * noon, "0.95": noon, "1.0": noon,
                                },
                                "color": day(hex(c("sun.high")), hex(c("sun.low")), hex(c("sun.low"))),
                            },
                            "moon": {
                                "illuminance": { "0.0": 0.0, "0.2": 0.0, "0.225": moon, "0.735": moon, "0.75": 0.0, "1.0": 0.0 },
                                "color": hex(c("moon.color")),
                            },
                            "orbital_offset_degrees": -n("sun.tilt"),
                        }
                    },
                    "emissive": { "desaturation": 0.05 },
                    "ambient": { "illuminance": 0.03, "color": hex(mix(c("dark"), [1.0; 3], 0.3)) },
                    "sky": { "intensity": n("ambient").clamp(0.1, 1.0) },
                }
            }),
        ),
        (
            "atmospherics/atmospherics.json",
            json!({
                "format_version": "1.21.40",
                "minecraft:atmosphere_settings": {
                    "description": { "identifier": "minecraft:default_atmospherics" },
                    // (These are the game's own; the colours are the look's.)
                    "horizon_blend_stops": {
                        "min": 0.0,
                        "start": { "0.0": 0.8, "0.25": 0.5, "0.301": 0.25, "0.75": 0.25, "0.827": 0.5, "1.0": 0.8 },
                        "mie_start": { "0.0": 0.5, "0.1": 0.5, "0.2": 1.0, "0.8": 1.0, "0.9": 0.5, "1.0": 0.5 },
                        "max": 0.25,
                    },
                    "rayleigh_strength": { "0.0": 10.0, "0.139": 10.0, "0.25": 5.0, "0.717": 5.0, "0.929": 10.0, "1.0": 10.0 },
                    "sun_mie_strength": { "0.0": 0.0, "0.2": 0.0, "0.25": glare, "0.4": 0.0, "0.6": 0.0, "0.75": glare, "0.8": 0.0, "1.0": 0.0 },
                    "moon_mie_strength": 0.0,
                    "sun_glare_shape": { "0.0": 0.0, "0.2": 0.0, "0.25": 0.07, "0.4": 0.0, "0.6": 0.0, "0.75": 0.05, "0.8": 0.0, "1.0": 0.0 },
                    "sky_zenith_color": day(hex(c("day.zenith")), hex(c("dusk.zenith")), hex(c("night.zenith"))),
                    "sky_horizon_color": day(hex(c("day.horizon")), hex(c("dusk.horizon")), hex(c("night.horizon"))),
                }
            }),
        ),
        (
            "color_grading/color_grading.json",
            json!({
                "format_version": "1.21.90",
                "minecraft:color_grading_settings": {
                    "description": { "identifier": "minecraft:default_color_grading" },
                    "color_grading": {
                        "midtones": {
                            "contrast": vec![(1.09 * n("contrast")).clamp(0.8, 1.4); 3],
                            "gain": c("tint").map(|x| (x * n("exposure")).clamp(0.25, 1.5)),
                            "gamma": [2.2, 2.2, 2.2],
                            "offset": [0.0, 0.0, 0.0],
                            "saturation": vec![n("saturation").clamp(0.0, 2.0); 3],
                        },
                    },
                    "tone_mapping": { "operator": "generic" },
                }
            }),
        ),
        (
            "water/water.json",
            json!({
                "format_version": "1.26.0",
                "minecraft:water_settings": {
                    "description": { "identifier": "minecraft:default_water" },
                    "particle_concentrations": { "chlorophyll": 0.35, "suspended_sediment": 0.3, "cdom": 0.25 },
                    "waves": {
                        "enabled": true, "depth": (0.7 * part("wave.height")).clamp(0.0, 3.0), "direction_increment": 80.0, "frequency": 0.9,
                        "frequency_scaling": 1.2, "mix": 0.2, "octaves": 24, "pull": 0.3, "sampleWidth": 0.02, "shape": 1.6,
                        "speed": (1.6 * part("wave.speed")).clamp(0.01, 10.0), "speed_scaling": 1.03,
                    },
                    "caustics": { "enabled": true, "frame_length": 0.05, "power": 2, "scale": 0.6 },
                    "biome_water_color_contribution": 0.25,
                }
            }),
        ),
        (
            "fogs/daybreak_default.json",
            json!({
                "format_version": "1.21.90",
                "minecraft:fog_settings": {
                    "description": { "identifier": "minecraft:fog_default" },
                    "distance": {
                        "air": { "fog_start": 0.92, "fog_end": 1.0, "fog_color": "#abd2ff", "render_distance_type": "render" },
                        "water": { "fog_start": 0.0, "fog_end": 60.0, "fog_color": "#44aff5", "render_distance_type": "fixed" },
                        "weather": { "fog_start": 0.23, "fog_end": 0.7, "fog_color": "#666666", "render_distance_type": "render" },
                        "lava": { "fog_start": 0.0, "fog_end": 0.64, "fog_color": "#991a00", "render_distance_type": "fixed" },
                        "lava_resistance": { "fog_start": 2.0, "fog_end": 4.0, "fog_color": "#991a00", "render_distance_type": "fixed" },
                    },
                    "volumetric": {
                        "density": {
                            "air": { "max_density": (0.012 * mist).min(1.0), "zero_density_height": n("mist.top") + 60.0, "max_density_height": n("mist.top") - 20.0 },
                            "weather": { "max_density": (0.03 * mist).min(1.0), "zero_density_height": 200.0, "max_density_height": 70.0 },
                            "water": { "max_density": 0.2, "uniform": true },
                        },
                        "media_coefficients": {
                            "air": { "scattering": [0.02, 0.02, 0.022], "absorption": [0.0, 0.0, 0.0] },
                            "water": { "scattering": [0.012, 0.022, 0.028], "absorption": [0.18, 0.075, 0.065] },
                        },
                        "henyey_greenstein_g": { "air": { "henyey_greenstein_g": 0.75 }, "water": { "henyey_greenstein_g": 0.6 } },
                    },
                }
            }),
        ),
        ("shadows/global.json", json!({ "format_version": "1.21.80", "minecraft:shadow_settings": { "shadow_style": "soft_shadows", "texel_size": 32 } })),
        (
            "local_lighting/local_lighting.json",
            json!({
                "format_version": "1.21.120",
                "minecraft:local_light_settings": {
                    "minecraft:torch": { "light_color": "#ffc078", "light_type": "point_light" },
                    "minecraft:lantern": { "light_color": "#ffb868", "light_type": "point_light" },
                    "minecraft:campfire": { "light_color": "#ff9a48", "light_type": "point_light" },
                    "minecraft:soul_torch": { "light_color": "#58d8e8", "light_type": "point_light" },
                    "minecraft:soul_lantern": { "light_color": "#58d8e8", "light_type": "point_light" },
                    "minecraft:glowstone": { "light_color": "#ffd890", "light_type": "static_light" },
                }
            }),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_a_screen_s() {
        assert_eq!((hex([1.0, 0.0, 1.0]), hex([2.0, 1.0, 0.0])), ("#ff00ff".into(), "#ffba00".into()));
    }

    #[test]
    fn what_can_be_set_stays_in_mojang_s_ranges() {
        let (wild, _) = Look::read("wave.height = 90\nwave.speed = 0\nmist = 50\nambient = 7\nsun.high = 9 9 9");
        for (path, v) in files(&wild) {
            assert!(!v.to_string().contains("null"), "{path}: a number got lost");
        }
        let of = |path: &str| files(&wild).into_iter().find(|f| f.0 == path).unwrap().1;
        let waves = &of("water/water.json")["minecraft:water_settings"]["waves"];
        assert_eq!((waves["depth"].as_f64(), waves["speed"].as_f64()), (Some(3.0), Some(0.01)));
        assert_eq!(of("lighting/global.json")["minecraft:lighting_settings"]["sky"]["intensity"], 1.0);
    }

    /// The most there is of something anywhere in `v`, whatever the time of day.
    fn most(v: &Value) -> f64 {
        match v {
            Value::Object(o) => o.values().map(most).fold(0.0, f64::max),
            Value::Array(a) => a.iter().map(most).fold(0.0, f64::max),
            v => v.as_f64().expect("a number"),
        }
    }

    #[test]
    fn light_stays_on_the_game_s_own_scale() {
        // The most in Mojang's own files (bedrock-samples 1.26.70), as the settings are and with wild ones.
        for owner in ["", "sun.strength = 5000\nmoon.strength = 900\nglare = 80\nexposure = 50\ntint = 9 9 9\ncontrast = 30"] {
            let look = Look::read(owner).0;
            let of = |path: &str| files(&look).into_iter().find(|f| f.0 == path).unwrap().1;
            let light = &of("lighting/global.json")["minecraft:lighting_settings"];
            let lamps = &light["directional_lights"]["orbital"];
            assert!(most(&lamps["sun"]["illuminance"]) <= 100.0);
            assert!(most(&lamps["moon"]["illuminance"]) <= 1.0);
            assert!(most(&light["ambient"]["illuminance"]) <= 0.5);
            let sky = &of("atmospherics/atmospherics.json")["minecraft:atmosphere_settings"];
            assert!(most(&sky["rayleigh_strength"]) <= 10.0);
            assert!(most(&sky["sun_mie_strength"]) <= 1.0);
            assert!(most(&sky["moon_mie_strength"]) <= 1.0);
            assert!(most(&sky["sun_glare_shape"]) <= 0.08);
            let picture = &of("color_grading/color_grading.json")["minecraft:color_grading_settings"]["color_grading"]["midtones"];
            assert!(most(&picture["gain"]) <= 1.5);
            assert!(most(&picture["contrast"]) <= 1.4);
        }
    }
}
