//! Panes of glass. The game puts one together from a post and an arm to each side that it goes on to, and so do
//! these. Lines along the top and the bottom and where a pane ends at a wall are its frame (`flint:edges`).
//! Where it ends free, its narrow side is the rim, as the game's own picture of it has it.

use crate::looks::{COLOURS, Cut, FACES, OFF, UPRIGHT, clear_parts, dyed_parts, frame_shows, part};
use serde_json::{Value, json};

/// The narrow part of a picture that lies on a pane's edge, in the middle of it.
const NARROW: Cut = [7.0, 0.0, 9.0, 16.0];
/// How far in the faces of a pane lie.
const IN: f32 = -7.0;
const SIDES: [&str; 4] = ["north", "east", "south", "west"];

/// The sides a face has at its left and right.
fn beside(face: &str) -> [&'static str; 2] {
    let (_, [left, right, ..]) = FACES.iter().find(|f| f.0 == face).expect("one of the six");
    [left, right]
}

/// What of a part lies between two columns of its face.
fn between([from, to]: [f32; 2], (at, shows): (Cut, Cut)) -> Option<(Cut, Cut)> {
    let (l, r) = (at[0].max(from), at[2].min(to));
    let x = |v: f32| shows[0] + (v - at[0]) * (shows[2] - shows[0]) / (at[2] - at[0]);
    (l < r).then(|| ([l, at[1], r, at[3]], [x(l), shows[1], x(r), shows[3]]))
}

/// What is on a face of a pane between two columns, and the lines of the frame above and below it.
fn sheet(face: &str, columns: [f32; 2], dyed: bool, seen: &mut Vec<Value>, frame: &mut Vec<Value>) {
    let parts = if dyed { dyed_parts().to_vec() } else { clear_parts().to_vec() };
    seen.extend(parts.into_iter().filter_map(|p| between(columns, p)).map(|(at, shows)| part(face, at, shows, "#pane", "", IN)));
    for (rows, side) in [([0.0, 1.0], "up"), ([15.0, 16.0], "down")] {
        frame.push(line(face, [columns[0], rows[0], columns[1], rows[1]], dyed, side));
    }
}

fn line(face: &str, at: Cut, dyed: bool, side: &str) -> Value {
    let (shows, off) = if dyed { (frame_shows(at), OFF) } else { (at, 0.0) };
    let mut e = part(face, at, shows, "#pane", "", IN + off);
    e["beside"] = json!(side);
    e
}

/// The top and the bottom of a part of a pane, which go where another stands on it.
fn caps(from: [f32; 2], to: [f32; 2], across: bool) -> Vec<Value> {
    let cap = |face: &str| {
        let (near, far) = if face == "up" { (from[1], to[1]) } else { (16.0 - to[1], 16.0 - from[1]) };
        let mut e = part(face, [from[0], near, to[0], far], [7.0, 0.0, 9.0, 7.0], "#edge", face, 0.0);
        if across {
            e["faces"][face]["rotation"] = json!(90);
        }
        e
    };
    vec![cap("up"), cap("down")]
}

fn model(seen: Vec<Value>, frame: Vec<Value>) -> Value {
    let mut out = json!({ "ambientocclusion": false, "textures": { "particle": "#pane" }, "elements": seen });
    if !frame.is_empty() {
        out["flint:edges"] = json!(frame);
    }
    out
}

/// The parts that all panes share, by their names.
fn shapes(dyed: bool) -> Vec<(String, Value)> {
    let mut out = vec![("post".to_string(), model(caps([7.0, 7.0], [9.0, 9.0], false), Vec::new()))];
    for side in SIDES {
        let across = matches!(side, "east" | "west");
        // The arm to this side: its two faces, its end, top and bottom.
        let (mut seen, mut frame) = (Vec::new(), Vec::new());
        for (face, _) in FACES[..UPRIGHT].iter().filter(|(face, _)| beside(face).contains(&side)) {
            let (columns, end) = if beside(face)[0] == side { ([0.0, 7.0], [0.0, 1.0]) } else { ([9.0, 16.0], [15.0, 16.0]) };
            sheet(face, columns, dyed, &mut seen, &mut frame);
            frame.push(line(face, [end[0], 0.0, end[1], 16.0], dyed, side));
        }
        seen.push(part(side, NARROW, NARROW, "#edge", side, 0.0));
        let (from, to) = match side {
            "north" => ([7.0, 0.0], [9.0, 7.0]),
            "south" => ([7.0, 9.0], [9.0, 16.0]),
            "west" => ([0.0, 7.0], [7.0, 9.0]),
            _ => ([9.0, 7.0], [16.0, 9.0]),
        };
        seen.extend(caps(from, to, across));
        out.push((format!("arm_{side}"), model(seen, frame)));
        // The side of the post where there is no arm: a part of the pane's face, or its free end.
        let (mut seen, mut frame) = (Vec::new(), Vec::new());
        sheet(side, [7.0, 9.0], dyed, &mut seen, &mut frame);
        out.push((format!("face_{side}"), model(seen, frame)));
        out.push((format!("end_{side}"), model(vec![part(side, NARROW, NARROW, "#edge", "", IN)], Vec::new())));
        // The line down the pane's two faces there, if the pane goes on to the other side.
        let down = |face: &str| {
            let (at, edge) = if beside(face)[0] == side { ([7.0, 0.0, 8.0, 16.0], [0.0, 0.0, 1.0, 16.0]) } else { ([8.0, 0.0, 9.0, 16.0], [15.0, 0.0, 16.0, 16.0]) };
            part(face, at, if dyed { frame_shows(at) } else { edge }, "#pane", "", IN + OFF)
        };
        out.push((format!("rim_{side}"), model(beside(side).map(down).to_vec(), Vec::new())));
    }
    out
}

/// When each part is there.
fn when(name: &str) -> Option<Value> {
    let (kind, side) = name.split_once('_')?;
    Some(match kind {
        "arm" => json!({ side: "true" }),
        _ => {
            let [a, b] = beside(side);
            match kind {
                "end" => json!({ side: "false", a: "false", b: "false" }),
                "rim" => json!({ side: "false", a: "false", b: "false", beside(a).into_iter().find(|s| *s != side).expect("the other side"): "true" }),
                _ => json!({ "OR": [{ side: "false", a: "true" }, { side: "false", b: "true" }] }),
            }
        }
    })
}

/// The files of all panes that `wanted` says, by their paths in a resource pack for Java.
pub fn files(wanted: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let kinds = [("glass_pane".to_string(), "glass".to_string())].into_iter().chain(COLOURS.map(|c| (format!("{c}_stained_glass_pane"), format!("{c}_stained_glass"))));
    let kinds: Vec<_> = kinds.filter(|(pane, _)| wanted(pane)).collect();
    for dyed in [false, true] {
        let shapes = shapes(dyed);
        let look = if dyed { "dyed" } else { "clear" };
        let mut kinds = kinds.iter().filter(|(pane, _)| (pane != "glass_pane") == dyed).peekable();
        if kinds.peek().is_some() {
            out.extend(shapes.iter().map(|(name, model)| (format!("seamless/models/block/pane/{look}_{name}.json"), model.to_string())));
        }
        for (pane, glass) in kinds {
            let picture = |name: &str| json!({ "force_translucent": true, "sprite": format!("minecraft:block/{name}") });
            let textures = json!({ "pane": picture(glass), "edge": picture(&format!("{pane}_top")) });
            let mut parts = Vec::new();
            for (name, _) in &shapes {
                let model = json!({ "parent": format!("seamless:block/pane/{look}_{name}"), "textures": textures });
                out.push((format!("seamless/models/block/{pane}/{name}.json"), model.to_string()));
                let mut part = json!({ "apply": { "model": format!("seamless:block/{pane}/{name}") } });
                if let Some(when) = when(name) {
                    part["when"] = when;
                }
                parts.push(part);
            }
            out.push((format!("minecraft/blockstates/{pane}.json"), json!({ "multipart": parts }).to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of a pane that goes on to these sides.
    fn there(to: &[&str]) -> Vec<String> {
        let holds = |when: &Value| when.as_object().unwrap().iter().all(|(side, v)| (v == "true") == to.contains(&side.as_str()));
        let all = shapes(true).into_iter().map(|s| s.0);
        all.filter(|name| when(name).is_none_or(|w| w.get("OR").map_or_else(|| holds(&w), |or| or.as_array().unwrap().iter().any(holds)))).collect()
    }

    #[test]
    fn each_side_of_the_post_is_an_arm_a_face_or_an_end() {
        for bits in 0..16 {
            let to: Vec<&str> = (0..4).filter(|i| bits >> i & 1 == 1).map(|i| SIDES[i]).collect();
            let mut there = there(&to);
            assert_eq!(there.iter().any(|name| name.starts_with("rim")), to.len() == 1);
            there.retain(|name| !name.starts_with("rim"));
            assert_eq!(there.len(), 5, "{to:?}: {there:?}");
            assert!(SIDES.iter().all(|side| there.iter().filter(|name| name.ends_with(side)).count() == 1));
        }
        assert_eq!(there(&["east", "west"]), ["post", "face_north", "arm_east", "face_south", "arm_west"]);
        assert_eq!(there(&["west"]), ["post", "face_north", "end_east", "rim_east", "face_south", "arm_west"]);
    }

    /// A pane from wall to wall is covered by its parts once.
    #[test]
    fn a_face_is_whole() {
        let area = |e: &Value| (0..3).map(|i| e["to"][i].as_f64().unwrap() - e["from"][i].as_f64().unwrap()).filter(|s| *s > 0.0).product::<f64>();
        let shapes = shapes(true);
        for (face, to) in [("north", ["east", "west"]), ("west", ["north", "south"])] {
            let parts = there(&to);
            let elements = shapes.iter().filter(|s| parts.contains(&s.0)).flat_map(|s| s.1["elements"].as_array().unwrap());
            assert!((elements.filter(|e| e["faces"].get(face).is_some()).map(area).sum::<f64>() - 256.0).abs() < 1e-3);
        }
    }

    #[test]
    fn nothing_reaches_out_of_the_pane() {
        for (name, model) in [false, true].into_iter().flat_map(shapes) {
            let empty = Vec::new();
            for e in model["elements"].as_array().unwrap().iter().chain(model["flint:edges"].as_array().unwrap_or(&empty)) {
                let at = |end: &str, i: usize| e[end][i].as_f64().unwrap();
                assert!((0..3).all(|i| at("from", i) >= 0.0 && at("to", i) <= 16.0 && at("from", i) <= at("to", i)), "{name}: {e}");
                assert!(at("from", 0) >= 6.9 && at("to", 0) <= 9.1 || at("from", 2) >= 6.9 && at("to", 2) <= 9.1, "{name}: {e}");
            }
        }
    }
}
