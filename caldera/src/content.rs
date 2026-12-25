//! What the plugin brings along: the volcanoes in new land, the smoke, the sounds.

use crate::ID;
use crate::advancements;
use crate::config::Land;
use crate::feats;
use crate::files::FILES;
use flint_plugin::prelude::*;

/// Bedrock's fog in falling ash. (Java's comes with the plugin Tempest.)
pub const FOG: &str = "caldera:ash";

const FOG_FILE: &str = r##"{"format_version":"1.16.100","minecraft:fog_settings":{"description":{"identifier":"caldera:ash"},"distance":{"air":{"fog_start":4.0,"fog_end":88.0,"fog_color":"#4a4542","render_distance_type":"fixed"},"weather":{"fog_start":4.0,"fog_end":72.0,"fog_color":"#403b38","render_distance_type":"fixed"}}}}"##;

/// The structure sets: how far volcanoes are from each other, in chunks, and what they keep away from.
///
/// `others`: the plugins of this server. A set that is named here has to be there.
pub fn sets(land: &Land, others: &[String]) -> Vec<(String, String)> {
    let there = |p: &str| others.iter().any(|o| o == p);
    let mut away = vec![("minecraft:villages", 13), ("minecraft:woodland_mansions", 10), ("minecraft:pillager_outposts", 8)];
    if there("landmarks") {
        away.extend([("landmarks:colossal", 14), ("landmarks:large", 12)]);
    }
    let mut out = Vec::new();
    for (name, much, spacing, salt, list) in [
        ("volcanoes", land.volcanoes, 42.0, 720_415_389u32, r#"{"structure":"caldera:volcano","weight":3},{"structure":"caldera:lesser_volcano","weight":2}"#),
        ("islands", land.islands, 64.0, 183_650_927, r#"{"structure":"caldera:volcano_island","weight":1}"#),
    ] {
        if much < 0.01 {
            continue;
        }
        // Twice as many need a grid finer by the root of two.
        let spacing = (spacing / much.sqrt()).round().clamp(20.0, 2000.0);
        let separation = (spacing * 0.5).round();
        // Volcanoes on land keep off those at sea, not the other way round: the server would ask in a circle.
        let own = if name == "volcanoes" && land.islands >= 0.01 { vec![("caldera:islands", 16)] } else { Vec::new() };
        let zones: Vec<String> = away.iter().chain(&own).map(|(set, chunks)| format!(r#"{{"other_set":"{set}","chunk_count":{chunks}}}"#)).collect();
        out.push((
            format!("caldera/worldgen/structure_set/{name}.json"),
            format!(
                r#"{{"structures":[{list}],"placement":{{"type":"minecraft:random_spread","spacing":{spacing},"separation":{separation},"salt":{salt},"exclusion_zone":{},"flint:exclusion_zones":[{}]}}}}"#,
                zones[0],
                zones[1..].join(",")
            ),
        ));
    }
    out
}

/// What `smoke` is made of. The second picture is on some of the blocks.
fn smoke() -> Vec<CustomModel> {
    let mut all = Vec::new();
    macro_rules! lumps {
        ($($side:literal $light:literal: $shape:literal $($k:literal)*;)*) => {
            $($(all.push(CustomModel::new(concat!("smoke_", $shape, "_", $k, "_", $side), include_str!(concat!("../assets/smoke/", $shape, "_", $k, ".json")))
                .texture("side", include_bytes!(concat!("../assets/smoke/", $side, ".png")))
                .texture("light", include_bytes!(concat!("../assets/smoke/", $light, ".png"))));)*)*
        };
    }
    lumps! {
        "soot" "dark": "lump" "a" "b" "c" "d";
        "dark" "ash": "lump" "a" "b" "c" "d";
        "ash" "pale": "lump" "a" "b" "c" "d";
        "pale" "white": "small" "a" "b" "c" "d";
        "dark" "ash": "crumbs" "a" "b";
        "ember" "spark": "embers" "a" "b" "c";
        "ember" "spark": "clot" "a" "b" "c";
        "rock" "soot": "great" "boulder";
        "ember" "spark": "great" "glow";
    }
    all
}

pub fn content(land: &Land, others: &[String]) -> Content {
    let sound = |name: &str, file: &[u8], says: &str| CustomSound::new(name, file).subtitle(says).range(256).category(SoundCategory::Weather);
    let mut c = Content::new()
        .particle(CustomParticle::new("ember", include_bytes!("../assets/ember.png")).size(0.9).end_size(0.3).life(30, 60).gravity(0.035).drag(0.015).glows())
        .particle(CustomParticle::new("flake", include_bytes!("../assets/flake.png")).size(0.22).life(80, 120).gravity(0.0016).drag(0.03).spin(2.0))
        .sound(sound("rumble", include_bytes!("../assets/rumble1.ogg"), "The ground rumbles").or(include_bytes!("../assets/rumble2.ogg")).long())
        .sound(sound("eruption", include_bytes!("../assets/eruption.ogg"), "A volcano erupts").long())
        .sound(sound("rock", include_bytes!("../assets/rock1.ogg"), "A rock crashes down").or(include_bytes!("../assets/rock2.ogg")))
        .bedrock_file("fogs/caldera_ash.json", FOG_FILE);
    for m in smoke() {
        c = c.model(m);
    }
    for (path, bytes) in FILES {
        c = c.world_file(path, *bytes);
    }
    for (path, text) in sets(land, others) {
        c = c.world_file(&path, text);
    }
    feats::content(c, ID, "minecraft:block/smooth_basalt", &advancements::feats())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_follow_the_config() {
        let all = sets(&Land::default(), &["landmarks".into()]);
        assert_eq!(all.len(), 2);
        for (_, text) in &all {
            let j: serde_json::Value = serde_json::from_str(text).unwrap();
            assert!(j["placement"]["separation"].as_f64() < j["placement"]["spacing"].as_f64());
        }
        assert!(all[0].1.contains("caldera:islands") && !all[1].1.contains("caldera:islands") && all[0].1.contains("landmarks:large"));
        assert!(!sets(&Land::default(), &[])[0].1.contains("landmarks"));
        assert!(sets(&Land { volcanoes: 0.0, islands: 0.0 }, &[]).is_empty());
        assert!(sets(&Land { volcanoes: 4.0, islands: 0.0 }, &[])[0].1.contains("\"spacing\":21"));
    }

    #[test]
    fn the_fog_is_json() {
        assert!(serde_json::from_str::<serde_json::Value>(FOG_FILE).is_ok());
    }
}
