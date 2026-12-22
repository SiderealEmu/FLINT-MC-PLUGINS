//! The look as a Vibrant Visuals pack: Mojang's formats, filled from the same settings the
//! shaders for Java take.
//!
//! The game brings settings of its own for each biome, and they win over a pack's general ones.
//! So the pack defines the game's own names anew (`minecraft:default_atmospherics`), which
//! every biome that is not special goes by.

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

/// Every file of the pack but the pictures.
pub fn files(look: &Look) -> Vec<(&'static str, Value)> {
    let n = |name| look.number(name);
    let c = |name| look.color(name);
    let usual = Look::read("").0;
    // How much of the usual there is of something.
    let part = |name| if usual.number(name) == 0.0 { 1.0 } else { n(name) / usual.number(name) };
    let sun = part("sun.strength");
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
                                    "0.0": 100_000.0 * sun, "0.17": 64_000.0 * sun, "0.23": 16_000.0 * sun, "0.25": 5_000.0 * sun, "0.28": 200.0 * sun,
                                    "0.3": 1.0, "0.7": 1.0, "0.72": 200.0 * sun, "0.75": 5_000.0 * sun, "0.77": 16_000.0 * sun, "0.83": 64_000.0 * sun, "1.0": 100_000.0 * sun,
                                },
                                "color": day(hex(c("sun.high")), hex(c("sun.low")), hex(c("sun.low"))),
                            },
                            "moon": { "illuminance": 0.4 * part("moon.strength"), "color": hex(c("moon.color")) },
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
                    "horizon_blend_stops": {
                        "min": 0.0,
                        "start": day(0.28, 0.34, 0.25),
                        "mie_start": day(0.5, 0.75, 0.3),
                        "max": day(0.25, 0.32, 0.22),
                    },
                    "rayleigh_strength": day(0.9, 0.35, 0.45),
                    "sun_mie_strength": day(1.0 * n("glare"), 3.2 * n("glare"), 0.8 * n("glare")),
                    "moon_mie_strength": day(0.0, 0.1, 0.9),
                    "sun_glare_shape": day(15.0, 12.0, 5.0),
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
                            "contrast": vec![1.09 * n("contrast"); 3],
                            "gain": c("tint").map(|x| x * n("exposure")),
                            "gamma": [2.2, 2.2, 2.2],
                            "offset": [0.0, 0.0, 0.0],
                            "saturation": vec![n("saturation"); 3],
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

/// How a block's picture takes light: which pictures go with it.
pub fn texture_set(name: &str) -> Value {
    json!({
        "format_version": "1.21.30",
        "minecraft:texture_set": {
            "color": name,
            "metalness_emissive_roughness_subsurface": format!("{name}_mers"),
            "heightmap": format!("{name}_height"),
        }
    })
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
}
