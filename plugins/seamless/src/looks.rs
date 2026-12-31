//! The models. They have no pictures of their own: each shows parts of the game's own pictures (or of
//! those of a resource pack that a player has).
//!
//! What makes it work is `cullface`. A game leaves out a face when the block on the side it names covers
//! it, and that need not be the side the face looks to. So the edge of a face, say the right one, is a
//! face by itself that goes when there is a block to the right. Java's game does this for solid
//! blocks beside any solid block, and for glass also beside glass of the same kind. Flint has Bedrock's game do the
//! same. No server has to look at what is beside a block.

use serde_json::{Value, json};

/// A part of a picture, or of a face: from the left and the top to the right and the bottom, in pixels.
type Cut = [f32; 4];

const WHOLE: Cut = [0.0, 0.0, 16.0, 16.0];

/// Each face with the sides that lie to the left, to the right, above and below its picture.
const FACES: [(&str, [&str; 4]); 6] = [
    ("north", ["east", "west", "up", "down"]),
    ("south", ["west", "east", "up", "down"]),
    ("west", ["north", "south", "up", "down"]),
    ("east", ["south", "north", "up", "down"]),
    ("up", ["west", "east", "north", "south"]),
    ("down", ["west", "east", "south", "north"]),
];
const UPRIGHT: usize = 4;

/// How far an edge stands off what it lies on, in pixels, so that the two never flicker.
const OFF: f32 = 0.05;

const COLOURS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red",
    "black",
];

/// One part of a face: where it is, what it shows, and which side has to be free for it to be seen.
fn part(face: &str, at: Cut, shows: Cut, picture: &str, free: &str, off: f32) -> Value {
    let [l, t, r, b] = at;
    let (near, far) = (-off, 16.0 + off);
    let (from, to) = match face {
        "north" => ([16.0 - r, 16.0 - b, near], [16.0 - l, 16.0 - t, near]),
        "south" => ([l, 16.0 - b, far], [r, 16.0 - t, far]),
        "west" => ([near, 16.0 - b, l], [near, 16.0 - t, r]),
        "east" => ([far, 16.0 - b, 16.0 - r], [far, 16.0 - t, 16.0 - l]),
        "up" => ([l, far, t], [r, far, b]),
        _ => ([l, near, 16.0 - b], [r, near, 16.0 - t]),
    };
    json!({ "from": from, "to": to, "faces": { face: { "uv": shows, "texture": picture, "cullface": free } } })
}

/// The frame round a whole pane: a line along each side of each face. Two neighbours matter to a line, the
/// one before its face and the one beside it, and Java's game can look at one only. So these go into
/// `flint:edges`, which Flint reads for Bedrock and the companion mod for Java; without the mod, Java's
/// game reads over them. `shows` says what of the picture a line shows, by where it is.
fn frame(shows: impl Fn(Cut) -> Cut, off: f32) -> Vec<Value> {
    const LINES: [Cut; 4] = [[0.0, 0.0, 1.0, 16.0], [15.0, 0.0, 16.0, 16.0], [0.0, 0.0, 16.0, 1.0], [0.0, 15.0, 16.0, 16.0]];
    let line = |face, at, side| {
        let mut e = part(face, at, shows(at), "#all", face, off);
        e["beside"] = json!(side);
        e
    };
    FACES.iter().flat_map(|(face, sides)| std::array::from_fn::<_, 4, _>(|i| line(face, LINES[i], sides[i]))).collect()
}

/// Clear glass: its glints.
fn clear_glass() -> Vec<Value> {
    // (What is left out round it is clear, and too near to the frame in a picture drawn small.)
    const GLINTS: Cut = [2.0, 2.0, 14.0, 14.0];
    FACES.iter().map(|(face, _)| part(face, GLINTS, GLINTS, "#all", face, 0.0)).collect()
}

/// Glass with a colour: what is inside its frame goes on where that was.
fn dyed_glass() -> Vec<Value> {
    // Where on a face, and what of the picture. No two lie over each other: the colour would be twice as strong.
    const PARTS: [(Cut, Cut); 5] = [
        ([2.0, 2.0, 14.0, 14.0], [2.0, 2.0, 14.0, 14.0]),
        ([0.0, 2.0, 2.0, 14.0], [6.0, 2.0, 8.0, 14.0]),
        ([14.0, 2.0, 16.0, 14.0], [8.0, 2.0, 10.0, 14.0]),
        ([0.0, 0.0, 16.0, 2.0], [2.0, 6.0, 14.0, 8.0]),
        ([0.0, 14.0, 16.0, 16.0], [2.0, 8.0, 14.0, 10.0]),
    ];
    FACES.iter().flat_map(|(face, _)| PARTS.map(|(at, shows)| part(face, at, shows, "#all", face, 0.0))).collect()
}

fn ends(top: &str, bottom: &str) -> Vec<Value> {
    vec![part("up", WHOLE, WHOLE, top, "up", 0.0), part("down", WHOLE, WHOLE, bottom, "down", 0.0)]
}

/// Shelves that go on into the next: books stand where the boards between two were.
fn bookshelf() -> Vec<Value> {
    let mut out = ends("#end", "#end");
    let column = |x: f32| [x, 0.0, x + 1.0, 16.0];
    for (face, [left, right, ..]) in &FACES[..UPRIGHT] {
        out.push(part(face, [1.0, 0.0, 15.0, 16.0], [1.0, 0.0, 15.0, 16.0], "#side", face, 0.0));
        for (x, books, side) in [(0.0, 9.0, left), (15.0, 4.0, right)] {
            out.push(part(face, column(x), column(books), "#side", face, 0.0));
            out.push(part(face, column(x), column(x), "#side", side, OFF));
        }
    }
    out
}

/// Sandstone with its rim only where nothing stands on it.
fn sandstone() -> Vec<Value> {
    const RIM: Cut = [0.0, 0.0, 16.0, 3.0];
    let mut out = ends("#top", "#bottom");
    for (face, _) in &FACES[..UPRIGHT] {
        out.push(part(face, [0.0, 3.0, 16.0, 16.0], [0.0, 3.0, 16.0, 16.0], "#side", face, 0.0));
        out.push(part(face, RIM, [0.0, 6.0, 16.0, 9.0], "#side", face, 0.0));
        out.push(part(face, RIM, RIM, "#side", "up", OFF));
    }
    out
}

/// The frame of a block, if it is glass. A colour lies over the pane's own a second time, which is as strong
/// as the game's own frame; what is clear or dark shows that frame itself.
fn frame_of(name: &str) -> Vec<Value> {
    let inside = |[l, t, r, b]: Cut| if r - l < b - t { [7.0, 2.0, 8.0, 14.0] } else { [2.0, 7.0, 14.0, 8.0] };
    match name {
        "glass" => frame(|at| at, 0.0),
        "tinted_glass" => frame(|at| at, OFF),
        _ if name.ends_with("_stained_glass") => frame(inside, OFF),
        _ => Vec::new(),
    }
}

/// Every block that is changed: its name, its model's pictures, and what it is made of.
fn blocks() -> Vec<(String, Value, Vec<Value>)> {
    let own = |name: &str| format!("minecraft:block/{name}");
    // (As the game's own models have it: drawn as what lets light through, though the picture has only holes.)
    let glass = |name: &str| json!({ "all": { "force_translucent": true, "sprite": own(name) }, "particle": own(name) });
    let mut out = vec![("glass".to_string(), glass("glass"), clear_glass())];
    out.extend(COLOURS.map(|c| format!("{c}_stained_glass")).map(|name| (name.clone(), glass(&name), dyed_glass())));
    out.push(("tinted_glass".into(), json!({ "all": own("tinted_glass"), "particle": own("tinted_glass") }), dyed_glass()));
    out.push(("bookshelf".into(), json!({ "side": own("bookshelf"), "end": own("oak_planks"), "particle": own("bookshelf") }), bookshelf()));
    for name in ["sandstone", "red_sandstone"] {
        let (top, bottom) = (own(&format!("{name}_top")), own(&format!("{name}_bottom")));
        out.push((name.into(), json!({ "side": own(name), "top": top, "bottom": bottom, "particle": own(name) }), sandstone()));
    }
    out
}

/// The files, by their paths in a resource pack for Java. (Items keep the game's own models.)
pub fn files() -> Vec<(String, String)> {
    let file = |(name, pictures, parts): (String, Value, Vec<Value>)| {
        let mut model = json!({ "parent": "minecraft:block/block", "textures": pictures, "elements": parts });
        let frame = frame_of(&name);
        if !frame.is_empty() {
            model["flint:edges"] = json!(frame);
        }
        let state = json!({ "variants": { "": { "model": format!("seamless:block/{name}") } } });
        [(format!("seamless/models/block/{name}.json"), model.to_string()), (format!("minecraft/blockstates/{name}.json"), state.to_string())]
    };
    blocks().into_iter().flat_map(file).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(e: &Value) -> f64 {
        let size: Vec<f64> = (0..3).map(|i| e["to"][i].as_f64().unwrap() - e["from"][i].as_f64().unwrap()).collect();
        assert!(size.iter().filter(|s| **s == 0.0).count() == 1 && size.iter().all(|s| *s >= 0.0), "a flat part: {e}");
        size.iter().filter(|s| **s > 0.0).product()
    }

    /// With blocks all round, what is left of a face covers all of it once, without holes.
    #[test]
    fn a_face_without_its_edges_is_whole() {
        for (name, _, parts) in blocks().into_iter().filter(|b| b.0 != "glass") {
            for (face, _) in FACES {
                let left = parts.iter().filter(|e| e["faces"][face]["cullface"] == face);
                assert_eq!(left.map(area).sum::<f64>(), 256.0, "{name} {face}");
            }
        }
    }

    /// An edge goes with the neighbour it lies against, not with another.
    #[test]
    fn an_edge_lies_on_the_side_that_hides_it() {
        for (name, _, parts) in blocks() {
            for e in &parts {
                let (face, says) = e["faces"].as_object().unwrap().iter().next().unwrap();
                let side = says["cullface"].as_str().unwrap();
                if side == face {
                    continue;
                }
                let (axis, end) = match side {
                    "west" => (0, 0.0),
                    "east" => (0, 16.0),
                    "down" => (1, 0.0),
                    "up" => (1, 16.0),
                    "north" => (2, 0.0),
                    _ => (2, 16.0),
                };
                let at = if end == 0.0 { &e["from"][axis] } else { &e["to"][axis] };
                assert_eq!(at.as_f64(), Some(end), "{name}: {e}");
            }
        }
    }

    /// Only glass has a frame, and each of its lines lies on the side it goes with.
    #[test]
    fn a_frame_lies_round_each_face() {
        for (name, ..) in blocks() {
            let frame = frame_of(&name);
            assert_eq!(frame.len(), if name.ends_with("glass") { 24 } else { 0 }, "{name}");
            for e in &frame {
                let (axis, end) = match e["beside"].as_str().unwrap() {
                    "west" => (0, 0.0),
                    "east" => (0, 16.0),
                    "down" => (1, 0.0),
                    "up" => (1, 16.0),
                    "north" => (2, 0.0),
                    _ => (2, 16.0),
                };
                assert_eq!(area(e), 16.0);
                assert_eq!(e[if end == 0.0 { "from" } else { "to" }][axis].as_f64(), Some(end), "{name}: {e}");
            }
        }
    }

    #[test]
    fn every_block_has_its_two_files() {
        let files = files();
        assert_eq!(files.len(), 2 * 21);
        assert!(files.iter().any(|f| f.0 == "minecraft/blockstates/red_stained_glass.json" && f.1.contains("seamless:block/red_stained_glass")));
    }
}
