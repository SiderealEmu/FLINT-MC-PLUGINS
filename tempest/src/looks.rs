//! What Tempest brings to the game: its fogs for both editions, particles, sounds, models and
//! blocks. Pictures, models and sounds are made by `tools/gen_tempest.py`.

use crate::storms::Haze;
use crate::{advancements, feats};
use flint_plugin::prelude::*;
use flint_plugin::{CustomParticle, CustomSound, SoundCategory};
use serde_json::{Value, json};

macro_rules! png {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png")) as &'static [u8]
    };
}
macro_rules! shape {
    ($name:literal) => {
        include_str!(concat!("../assets/", $name, ".json"))
    };
}
macro_rules! ogg {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".ogg")) as &'static [u8]
    };
}

pub const VANE: &str = "tempest:weather_vane";
pub const BAROMETER: &str = "tempest:barometer";
/// What the leaves on the trees look like, each a model `tuft_<name>`, and the colour of one that flies.
pub const LEAVES: [(&str, u32); 9] =
    [("green", 0x5c8e2c), ("deep", 0x426e3a), ("pale", 0x7a9e4e), ("lush", 0x3a9e24), ("dry", 0x96903c), ("gold", 0xd08e28), ("rust", 0xba5224), ("pink", 0xecaacc), ("olive", 0x585d2f)];

/// A clock goes this far for all of it.
pub const FULL: f64 = 1000.0;
/// How many steps Bedrock's fogs come in.
pub const STEPS: usize = 14;
/// How far one sees without any of it, as far as fog is concerned, and in the thickest.
const FAR: f64 = 320.0;
const NEAR: f64 = 14.0;

pub const HAZES: [Haze; 6] = [Haze::Grey, Haze::White, Haze::Sand, Haze::Heat, Haze::Murk, Haze::Ash];

impl Haze {
    pub fn id(self) -> &'static str {
        match self {
            Haze::Grey => "grey",
            Haze::White => "white",
            Haze::Sand => "sand",
            Haze::Heat => "heat",
            Haze::Murk => "murk",
            Haze::Ash => "ash",
        }
    }
    fn colour(self) -> &'static str {
        match self {
            Haze::Grey => "c4ccd4",
            Haze::White => "dbe3ea",
            Haze::Sand => "c9954f",
            Haze::Heat => "e8c88e",
            Haze::Murk => "8b9a80",
            Haze::Ash => "4a4542",
        }
    }
}

/// How far one sees in so much of it (0 to 1), in blocks.
pub fn sight(level: f64) -> f64 {
    FAR * (NEAR / FAR).powf(level.clamp(0.0, 1.0))
}

pub fn clock(name: &str) -> String {
    format!("tempest:{name}")
}

pub fn bedrock_fog(haze: Haze, step: usize) -> String {
    format!("tempest:{}_{step}", haze.id())
}

/// The clocks: how near the fog is, a colour each, and the night.
pub fn clocks() -> Vec<&'static str> {
    std::iter::once("near").chain(HAZES.iter().map(|h| h.id())).chain(["night"]).collect()
}

fn timeline(name: &str, tracks: Value) -> String {
    json!({ "clock": clock(name), "tracks": tracks }).to_string()
}

fn track(modifier: &str, frames: Vec<Value>) -> Value {
    json!({ "modifier": modifier, "keyframes": frames })
}

fn java_fog(mut c: Content) -> Content {
    let near: Vec<Value> = (0..=20)
        .map(|n| {
            let level = n as f64 / 20.0;
            // The game's own fog ends 1024 blocks away.
            let value = if n == 0 { 1.0 } else { sight(level) / 1024.0 };
            json!({ "ticks": (level * FULL) as u32, "value": (value * 1e5).round() / 1e5 })
        })
        .collect();
    let near = track("multiply", near);
    let mut all = vec![("near", json!({ "minecraft:visual/fog_end_distance": near, "minecraft:visual/sky_fog_end_distance": near, "minecraft:visual/cloud_fog_end_distance": near }))];
    for h in HAZES {
        let frames = |most: &str| vec![json!({ "ticks": 0, "value": format!("#00{}", h.colour()) }), json!({ "ticks": FULL as u32, "value": format!("#{most}{}", h.colour()) })];
        all.push((h.id(), json!({ "minecraft:visual/fog_color": track("alpha_blend", frames("ff")), "minecraft:visual/sky_color": track("alpha_blend", frames("f0")) })));
    }
    let dark = || track("multiply", vec![json!({ "ticks": 0, "value": "#ffffff" }), json!({ "ticks": FULL as u32, "value": "#0c0d14" })]);
    all.push(("night", json!({ "minecraft:visual/fog_color": dark(), "minecraft:visual/sky_color": dark() })));
    for (name, tracks) in &all {
        c = c.world_file(&format!("tempest/world_clock/{name}.json"), "{}").world_file(&format!("tempest/timeline/{name}.json"), timeline(name, tracks.clone()));
    }
    c.world_file("minecraft/tags/timeline/in_overworld.json", json!({ "values": all.iter().map(|(n, _)| clock(n)).collect::<Vec<_>>() }).to_string())
}

fn bedrock_fogs(mut c: Content) -> Content {
    for h in HAZES {
        for step in 1..=STEPS {
            let far = sight(step as f64 / STEPS as f64);
            let air = json!({ "fog_start": far * 0.05, "fog_end": far, "fog_color": format!("#{}", h.colour()), "render_distance_type": "fixed" });
            let file = json!({ "format_version": "1.21.90", "minecraft:fog_settings": { "description": { "identifier": bedrock_fog(h, step) }, "distance": { "air": air, "weather": air } } });
            c = c.bedrock_file(&format!("fogs/tempest_{}_{step}.json", h.id()), file.to_string());
        }
    }
    c
}

fn sound(name: &str, ogg: &'static [u8], subtitle: &str) -> CustomSound {
    CustomSound::new(name, ogg).subtitle(subtitle).category(SoundCategory::Weather)
}

pub fn content() -> Content {
    let mut c = feats::content(Content::new(), crate::ID, "minecraft:block/cut_copper", &advancements::feats());
    c = bedrock_fogs(java_fog(c));
    c = c
        .particle(CustomParticle::new("grain", png!("grain")).size(0.12).life(14, 26).drag(0.02).fades())
        .particle(CustomParticle::new("streak", png!("streak")).size(0.35).life(10, 18).drag(0.01).fades())
        .particle(CustomParticle::new("puff", png!("puff")).size(1.6).end_size(3.2).life(24, 44).drag(0.03).spin(1.5).fades())
        .particle(CustomParticle::new("clod", png!("clod")).size(1.0).end_size(0.2).life(16, 34).drag(0.03).spin(4.0))
        .particle(CustomParticle::new("flake", png!("flake")).size(0.16).life(16, 30).gravity(0.01).drag(0.01).spin(6.0))
        .particle(CustomParticle::new("stone", png!("stone")).size(0.13).life(20, 34).gravity(0.055))
        .particle(CustomParticle::new("leaf", png!("leaf")).size(0.16).life(40, 80).gravity(0.012).drag(0.03).spin(14.0))
        .particle(CustomParticle::new("bit", png!("bit")).size(0.3).life(30, 60).gravity(0.02).drag(0.01).spin(18.0))
        .sound(sound("wind", ogg!("wind"), "Wind blows"))
        .sound(sound("gale", ogg!("gale"), "Wind howls"))
        .sound(sound("sand", ogg!("sand"), "Sand hisses"))
        .sound(sound("roar", ogg!("roar"), "Tornado roars"))
        .sound(sound("hail", ogg!("hail"), "Hail patters"))
        .sound(sound("gust", ogg!("gust"), "Gust of wind"))
        .sound(sound("rustle", ogg!("rustle"), "Leaves rustle"))
        .model(CustomModel::new("ring", shape!("ring")).texture("swirl", png!("swirl")))
        .model(CustomModel::new("lid", shape!("lid")).texture("lid", png!("lid")));
    let leaves =
        [png!("leaves_green"), png!("leaves_deep"), png!("leaves_pale"), png!("leaves_lush"), png!("leaves_dry"), png!("leaves_gold"), png!("leaves_rust"), png!("leaves_pink"), png!("leaves_olive")];
    for ((name, _), picture) in LEAVES.iter().zip(leaves) {
        c = c.model(CustomModel::new(&format!("tuft_{name}"), shape!("tuft")).texture("leaves", picture));
    }
    let foot = CustomModel::new("vane_foot", shape!("vane_foot")).texture("copper", png!("copper")).texture("iron", png!("iron")).texture("red", png!("red"));
    c.model(foot)
        .model(CustomModel::new("vane_arrow", shape!("vane_arrow")).texture("copper", png!("copper")))
        .block(CustomBlock::new("weather_vane", "Weather Vane", png!("copper")).material(BlockMaterial::Metal).hardness(1.5).model("vane_foot").emits_redstone())
        .block(
            CustomBlock::new("barometer", "Barometer", png!("case")).front(png!("dial_change")).material(BlockMaterial::Wood).turns(BlockTurn::Horizontal).emits_redstone().property(
                "says",
                [
                    BlockValue::new("change"),
                    BlockValue::new("fair").front(png!("dial_fair")),
                    BlockValue::new("rain").front(png!("dial_rain")),
                    BlockValue::new("storm").front(png!("dial_storm")),
                ],
            ),
        )
        .recipe(CustomRecipe::shaped("weather_vane", &["C  ", "CCC", " I "]).key('C', "minecraft:copper_ingot").key('I', "minecraft:iron_ingot").makes("tempest:weather_vane", 1))
        .recipe(
            CustomRecipe::shaped("barometer", &["PGP", "PCP", "PRP"])
                .key('P', "#minecraft:planks")
                .key('G', "minecraft:glass_pane")
                .key('C', "minecraft:compass")
                .key('R', "minecraft:redstone")
                .makes("tempest:barometer", 1),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fog_comes_nearer_evenly() {
        assert!((sight(0.0) - FAR).abs() < 1e-6 && (sight(1.0) - NEAR).abs() < 1e-6);
        let steps: Vec<f64> = (1..=STEPS).map(|n| sight(n as f64 / STEPS as f64) / sight((n - 1) as f64 / STEPS as f64)).collect();
        assert!(steps.iter().all(|s| (s - steps[0]).abs() < 1e-9 && *s > 0.75));
    }
}
