//! The looks: models in which a block of grass is fuller and several flowers share one block, for the game's own
//! plants. Grass, shoots and roots have pictures of ours (`tools/gen_undergrowth.py`); flowers, mushrooms, ferns and corals
//! are the game's, named and not copied. Flint makes the same of it for Bedrock players.

use crate::config::{Grass, Looks};
use serde_json::{Map, Value, json};

type Files = Vec<(String, Vec<u8>)>;

macro_rules! moving {
    ($($name:literal)*) => { [$(($name, include_bytes!(concat!("../assets/moving/", $name, ".png")) as &[u8])),*] };
}
macro_rules! still {
    ($($name:literal)*) => { [$(($name, include_bytes!(concat!("../assets/", $name, ".png")) as &[u8])),*] };
}

const MOVING: [(&str, &[u8]); 10] = moving!["grass_0" "grass_1" "grass_2" "tall_grass_0" "tall_grass_1" "tall_grass_2" "dry_grass_0" "dry_grass_1" "tall_dry_grass_0" "tall_dry_grass_1"];
const STILL: [(&str, &[u8]); 4] = still!["moss" "crimson_roots" "warped_roots" "nether_sprouts"];
/// For each of `MOVING`: its name, which picture stands upright, and the order they are shown in.
const STEPS: &str = include_str!("../assets/moving/steps.txt");

const FLOWERS: [&str; 12] =
    ["dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "red_tulip", "orange_tulip", "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower", "lily_of_the_valley"];
const MUSHROOMS: [&str; 4] = ["brown_mushroom", "red_mushroom", "crimson_fungus", "warped_fungus"];
const CORALS: [&str; 5] = ["tube", "brain", "bubble", "fire", "horn"];

/// Where each of so many plants stands on a block (x and z), how large it is, in 16ths of a block, and how it is turned. No two
/// blocks' rows line up with them.
const PLACES: [&[(f32, f32, f32, f32)]; 5] = [
    &[],
    &[],
    &[(4.6, 5.2, 13.0, 45.0), (11.4, 10.8, 12.0, 22.5)],
    &[(4.3, 4.6, 11.0, 45.0), (12.0, 6.4, 12.0, 22.5), (6.6, 12.1, 11.0, -22.5)],
    &[(4.0, 4.3, 10.0, 45.0), (12.1, 3.7, 11.0, 22.5), (3.9, 12.0, 12.0, -22.5), (11.8, 12.2, 10.0, 45.0)],
];

/// A sheet that is seen from both sides, along x (`along_x`) or z, round the middle `at`.
fn sheet(at: [f32; 2], half: f32, high: f32, along_x: bool, turned: f32, uv: [f32; 4], tinted: bool) -> Value {
    let [x, z] = at;
    let (from, to, sides) = match along_x {
        true => ([x - half, 0.0, z], [x + half, high, z], ["north", "south"]),
        false => ([x, 0.0, z - half], [x, high, z + half], ["east", "west"]),
    };
    let [u1, v1, u2, v2] = uv;
    let mut faces = Map::new();
    // (The same way round on both sides, or it would bend two ways at once.)
    for (side, uv) in sides.into_iter().zip([[u2, v1, u1, v2], [u1, v1, u2, v2]]) {
        let mut face = json!({ "texture": "#plant", "uv": uv });
        if tinted {
            face["tintindex"] = 0.into();
        }
        faces.insert(side.into(), face);
    }
    let mut out = json!({ "from": from, "to": to, "shade": false, "faces": faces });
    if turned != 0.0 {
        out["rotation"] = json!({ "origin": [x, 8, z], "axis": "y", "angle": turned });
    }
    out
}

fn model(picture: &str, sheets: Vec<Value>) -> Value {
    json!({ "ambientocclusion": false, "textures": { "plant": picture, "particle": picture }, "elements": sheets })
}

const WHOLE: [f32; 4] = [0.0, 0.0, 16.0, 16.0];

/// Two sheets crossed from corner to corner, as the game's plants are.
fn crossed(half: f32, high: f32, uv: [f32; 4], tinted: bool) -> Vec<Value> {
    [true, false].map(|x| sheet([8.0, 8.0], half, high, x, 45.0, uv, tinted)).into()
}

/// Four sheets in a grid, a little over the edge.
fn grid(half: f32, high: f32, uv: [f32; 4], tinted: bool) -> Vec<Value> {
    [(true, 3.3, 7.6), (true, 11.8, 8.4), (false, 4.2, 8.3), (false, 12.6, 7.7)]
        .map(|(x, off, mid)| sheet(if x { [mid, off] } else { [off, mid] }, half, high, x, 0.0, uv, tinted))
        .into()
}

/// So many small plants of one kind.
fn several(picture: &str, n: u8, tinted: bool) -> Value {
    let all = PLACES[n.min(4) as usize].iter();
    model(picture, all.flat_map(|&(x, z, wide, turn)| [true, false].map(|a| sheet([x, z], wide / 2.0, wide, a, turn, WHOLE, tinted))).collect())
}

/// The models, by turns to all four sides: no two blocks side by side are the same. Bedrock's players see one of them.
fn any_of(models: &[String]) -> Value {
    let way = |m: &String, y: i32| if y == 0 { json!({ "model": m }) } else { json!({ "model": m, "y": y }) };
    Value::Array(models.iter().flat_map(|m| [0, 90, 180, 270].map(|y| way(m, y))).collect())
}

struct Pack(Files);

impl Pack {
    fn model(&mut self, name: &str, model: Value) -> String {
        self.0.push((format!("undergrowth/models/block/{name}.json"), model.to_string().into_bytes()));
        format!("undergrowth:block/{name}")
    }

    fn state(&mut self, block: &str, variants: Value) {
        self.0.push((format!("minecraft/blockstates/{block}.json"), json!({ "variants": variants }).to_string().into_bytes()));
    }

    /// A block that looks the same in all its states.
    fn looks(&mut self, block: &str, models: &[String]) {
        self.state(block, json!({ "": any_of(models) }));
    }

    /// `n` models of a kind of grass, one for each of its pictures.
    fn grass(&mut self, kind: &str, n: usize, sheets: impl Fn() -> Vec<Value>) -> Vec<String> {
        (0..n).map(|v| self.model(&format!("{kind}_{v}"), model(&format!("undergrowth:block/{kind}_{v}"), sheets()))).collect()
    }
}

pub fn files(c: &Looks) -> Files {
    let mut p = Pack(Vec::new());
    if c.grass != Grass::Off {
        let models = p.grass("grass", 3, || match c.grass {
            Grass::Thick => grid(8.0, 16.0, WHOLE, true),
            Grass::VeryThick => [grid(9.0, 16.0, WHOLE, true), crossed(9.0, 16.0, WHOLE, true)].concat(),
            _ => crossed(8.0, 16.0, WHOLE, true),
        });
        p.looks("short_grass", &models);
    }
    if c.tall_grass {
        // All of it hangs on the lower half; the upper one is there to be clicked and is not drawn. (Its picture is 32 pixels
        // wide and high, and the grass is in the left half of it, 24 pixels up from the ground.)
        let models = p.grass("tall_grass", 3, || grid(8.8, 24.0, [0.0, 4.0, 8.0, 16.0], true));
        let nothing = p.model("nothing", json!({ "textures": { "particle": "undergrowth:block/tall_grass_0" }, "elements": [] }));
        p.state("tall_grass", json!({ "half=lower": any_of(&models), "half=upper": { "model": nothing } }));
    }
    if c.dry_grass {
        for kind in ["dry_grass", "tall_dry_grass"] {
            let models = p.grass(kind, 2, || crossed(8.0, 16.0, WHOLE, false));
            p.looks(if kind == "dry_grass" { "short_dry_grass" } else { kind }, &models);
        }
    }
    let mut more = |blocks: &[&str], n: u8, tinted: bool| {
        for block in blocks.iter().filter(|_| n > 1) {
            let m = p.model(block, several(&format!("minecraft:block/{block}"), n, tinted));
            p.looks(block, &[m]);
        }
    };
    more(&FLOWERS, c.flowers, false);
    more(&MUSHROOMS, c.mushrooms, false);
    more(&["fern"], c.ferns, true);
    let corals: Vec<String> = CORALS.iter().flat_map(|k| [format!("{k}_coral"), format!("dead_{k}_coral")]).collect();
    more(&corals.iter().map(String::as_str).collect::<Vec<_>>(), c.coral, false);
    if c.nether {
        for root in ["crimson_roots", "warped_roots", "nether_sprouts"] {
            let m = p.model(root, model(&format!("undergrowth:block/{root}"), crossed(8.0, 16.0, WHOLE, false)));
            p.looks(root, &[m]);
        }
    }
    if c.moss {
        let m = p.model("moss_shoots", json!({
            "ambientocclusion": false,
            "textures": { "plant": "undergrowth:block/moss", "carpet": "minecraft:block/moss_block", "particle": "minecraft:block/moss_block" },
            "elements": ([carpet()].into_iter().chain(crossed(8.0, 16.0, WHOLE, false)).collect::<Vec<_>>()),
        }));
        p.looks("moss_carpet", &[m]);
    }
    let used: Vec<String> = p.0.iter().map(|(_, text)| String::from_utf8_lossy(text).into_owned()).collect();
    let used = |name: &str| used.iter().any(|t| t.contains(&format!("\"undergrowth:block/{name}\"")) && t.contains("\"elements\""));
    let at = |name: &str| format!("undergrowth/textures/block/{name}.png");
    for (name, png) in MOVING.iter().filter(|(name, _)| used(name)) {
        p.0.push((at(name), png.to_vec()));
        p.0.push((format!("{}.mcmeta", at(name)), steps(name, c.wind).to_string().into_bytes()));
    }
    p.0.extend(STILL.iter().filter(|(name, _)| used(name)).map(|(name, png)| (at(name), png.to_vec())));
    p.0
}

/// The flat part of a carpet.
fn carpet() -> Value {
    let mut faces = Map::new();
    for side in ["north", "south", "east", "west"] {
        faces.insert(side.into(), json!({ "texture": "#carpet", "uv": [0, 15, 16, 16], "cullface": side }));
    }
    faces.insert("up".into(), json!({ "texture": "#carpet", "uv": [0, 0, 16, 16] }));
    faces.insert("down".into(), json!({ "texture": "#carpet", "uv": [0, 0, 16, 16], "cullface": "down" }));
    json!({ "from": [0, 0, 0], "to": [16, 1, 16], "faces": faces })
}

/// How a picture moves: through all its leans, or not at all.
fn steps(name: &str, wind: bool) -> Value {
    let line = STEPS.lines().find(|l| l.split(' ').next() == Some(name)).expect("every picture has its line");
    let mut parts = line.split(' ').skip(1);
    let upright: u32 = parts.next().and_then(|n| n.parse().ok()).expect("a number");
    let order: Vec<u32> = parts.next().expect("the order").split(',').map(|n| n.parse().expect("a number")).collect();
    json!({ "animation": { "frametime": 4, "frames": if wind { order } else { vec![upright] } } })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn made(c: &Looks) -> BTreeMap<String, Vec<u8>> {
        let all = files(c);
        let n = all.len();
        let map: BTreeMap<_, _> = all.into_iter().collect();
        assert_eq!(map.len(), n, "no file twice");
        map
    }

    fn read(files: &BTreeMap<String, Vec<u8>>, path: &str) -> Value {
        serde_json::from_slice(files.get(path).unwrap_or_else(|| panic!("{path}"))).unwrap()
    }

    #[test]
    fn whatever_is_named_is_there() {
        let all = made(&Looks::default());
        for (path, bytes) in all.iter().filter(|(p, _)| p.ends_with(".json")) {
            let v: Value = serde_json::from_slice(bytes).unwrap();
            for t in v["textures"].as_object().into_iter().flatten().filter_map(|(_, t)| t.as_str()?.strip_prefix("undergrowth:")) {
                assert!(all.contains_key(&format!("undergrowth/textures/{t}.png")), "{path} {t}");
            }
            for way in v["variants"].as_object().into_iter().flatten().flat_map(|(_, v)| v.as_array().cloned().unwrap_or(vec![v.clone()])) {
                let m = way["model"].as_str().unwrap().strip_prefix("undergrowth:").unwrap();
                assert!(all.contains_key(&format!("undergrowth/models/{m}.json")), "{path} {m}");
            }
        }
        assert_eq!(all.keys().filter(|p| p.ends_with(".png")).count(), MOVING.len() + STILL.len());
    }

    #[test]
    fn bedrock_has_room_for_them() {
        // 30 pixels each way at most, and the turned ones reach over their ends.
        for (path, bytes) in made(&Looks { grass: Grass::VeryThick, flowers: 4, ferns: 4, ..Looks::default() }) {
            let v: Value = serde_json::from_slice(&bytes).unwrap_or_default();
            for e in v["elements"].as_array().into_iter().flatten() {
                for (i, most) in [(0, 30.0), (1, 30.0), (2, 30.0)] {
                    let at = |k: &str| e[k][i].as_f64().unwrap();
                    assert!(at("from") >= -7.0 && at("to") <= 24.0 && at("to") - at("from") <= most, "{path}");
                }
            }
        }
    }

    #[test]
    fn fuller_grass_costs_no_more_than_the_games() {
        let sheets = |grass| read(&made(&Looks { grass, ..Looks::default() }), "undergrowth/models/block/grass_0.json")["elements"].as_array().unwrap().len();
        assert_eq!([sheets(Grass::Fuller), sheets(Grass::Thick), sheets(Grass::VeryThick)], [2, 4, 6]);
    }

    #[test]
    fn all_of_it_can_be_off() {
        let off = Looks { grass: Grass::Off, tall_grass: false, dry_grass: false, flowers: 1, mushrooms: 1, ferns: 1, coral: 1, moss: false, nether: false, wind: false };
        assert!(files(&off).is_empty());
        let still = made(&Looks { wind: false, ..Looks::default() });
        assert_eq!(read(&still, "undergrowth/textures/block/grass_0.png.mcmeta")["animation"]["frames"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn every_picture_has_its_steps() {
        for (name, png) in MOVING {
            let wide = u32::from_be_bytes(png[16..20].try_into().unwrap());
            let high = u32::from_be_bytes(png[20..24].try_into().unwrap());
            let all = steps(name, true);
            assert!(high % wide == 0 && high <= 4096, "{name}");
            assert!(all["animation"]["frames"].as_array().unwrap().iter().all(|f| f.as_u64().unwrap() < (high / wide) as u64), "{name}");
        }
    }
}
