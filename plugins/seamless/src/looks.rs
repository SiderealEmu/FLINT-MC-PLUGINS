//! The models. They have no pictures of their own: each shows parts of the game's own pictures (or of
//! those of a resource pack that a player has).
//!
//! What makes it work is `cullface`. A game leaves out a face when the block on the side it names covers
//! it, and that need not be the side the face looks to. So the edge of a face, say the right one, is a
//! face by itself that goes when there is a block to the right. Java's game does this for solid
//! blocks beside any solid block, and for glass also beside glass of the same kind. Flint has Bedrock's game do the
//! same. No server has to look at what is beside a block.

use crate::config::{Config, Join, short};
use crate::panes;
use serde_json::{Value, json};

/// A part of a picture, or of a face: from the left and the top to the right and the bottom, in pixels.
pub type Cut = [f32; 4];

const WHOLE: Cut = [0.0, 0.0, 16.0, 16.0];

/// Each face with the sides that lie to the left, to the right, above and below its picture.
pub const FACES: [(&str, [&str; 4]); 6] = [
    ("north", ["east", "west", "up", "down"]),
    ("south", ["west", "east", "up", "down"]),
    ("west", ["north", "south", "up", "down"]),
    ("east", ["south", "north", "up", "down"]),
    ("up", ["west", "east", "north", "south"]),
    ("down", ["west", "east", "south", "north"]),
];
pub const UPRIGHT: usize = 4;

/// How far an edge stands off what it lies on, in pixels, so that the two never flicker.
pub const OFF: f32 = 0.05;

pub const COLOURS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red",
    "black",
];

/// One part of a face: where it is, what it shows, and which side has to be free for it to be seen (empty: none).
pub fn part(face: &str, at: Cut, shows: Cut, picture: &str, free: &str, off: f32) -> Value {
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
    let mut out = json!({ "from": from, "to": to, "faces": { face: { "uv": shows, "texture": picture } } });
    if !free.is_empty() {
        out["faces"][face]["cullface"] = json!(free);
    }
    out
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

/// What is where on a face of clear glass: its glints. (What is left out round them is clear, and too near to
/// the frame in a picture drawn small.)
pub fn clear_parts() -> [(Cut, Cut); 1] {
    [([2.0, 2.0, 14.0, 14.0], [2.0, 2.0, 14.0, 14.0])]
}

/// The same for glass with a colour: what is inside its frame goes on where that was. No two lie over each other, as
/// the colour would be twice as strong.
pub fn dyed_parts() -> [(Cut, Cut); 5] {
    [
        ([2.0, 2.0, 14.0, 14.0], [2.0, 2.0, 14.0, 14.0]),
        ([0.0, 2.0, 2.0, 14.0], [6.0, 2.0, 8.0, 14.0]),
        ([14.0, 2.0, 16.0, 14.0], [8.0, 2.0, 10.0, 14.0]),
        ([0.0, 0.0, 16.0, 2.0], [2.0, 6.0, 14.0, 8.0]),
        ([0.0, 14.0, 16.0, 16.0], [2.0, 8.0, 14.0, 10.0]),
    ]
}

/// What of its picture a line of the frame shows on glass with a colour: what is inside.
pub fn frame_shows([l, t, r, b]: Cut) -> Cut {
    if r - l < b - t { [7.0, 2.0, 8.0, 14.0] } else { [2.0, 7.0, 14.0, 8.0] }
}

fn glass(parts: &[(Cut, Cut)]) -> Vec<Value> {
    FACES.iter().flat_map(|(face, _)| parts.iter().map(|(at, shows)| part(face, *at, *shows, "#all", face, 0.0))).collect()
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
    match name {
        "glass" => frame(|at| at, 0.0),
        "tinted_glass" => frame(|at| at, OFF),
        _ if name.ends_with("_stained_glass") => frame(frame_shows, OFF),
        _ => Vec::new(),
    }
}

/// A full block with a rim round each face: the rim is there only where nothing stands beside it, and what is inside it
/// goes on where it was. `left` and `right` say from which columns (and rows) on it is taken.
fn rimmed(rim: f32, left: f32, right: f32) -> Vec<Value> {
    let w = 16.0 - rim;
    // Where, and what: the part before, in between and after.
    let along = [([0.0, rim], [left, left + rim]), ([rim, w], [rim, w]), ([w, 16.0], [right, right + rim])];
    let mut out = Vec::new();
    for (face, sides) in &FACES {
        let end = matches!(*face, "up" | "down");
        let picture = if end { "#end" } else { "#side" };
        for (down, shows_down) in along {
            for (over, shows) in along {
                let at = [over[0], down[0], over[1], down[1]];
                out.push(part(face, at, [shows[0], shows_down[0], shows[1], shows_down[1]], picture, face, 0.0));
            }
        }
        // (A line shows its middle only: at its ends it would show a bit of the next one, also where that is gone.)
        let lines = [([0.0, 0.0, rim, 16.0], [0.0, rim, rim, w]), ([w, 0.0, 16.0, 16.0], [w, rim, 16.0, w]), ([0.0, 0.0, 16.0, rim], [rim, 0.0, w, rim]), ([0.0, w, 16.0, 16.0], [rim, w, w, 16.0])];
        out.extend(lines.iter().zip(sides).map(|((at, shows), side)| part(face, *at, *shows, picture, side, OFF)));
    }
    out
}

/// A full block that joins up: its name, how wide its rim is, and from where on its inside is taken for the left (and upper)
/// and the right (and lower) of it.
type Rimmed = (&'static str, f32, f32, f32);

const MINERALS: [Rimmed; 6] =
    [("iron_block", 1.0, 9.0, 4.0), ("gold_block", 2.0, 6.0, 8.0), ("diamond_block", 2.0, 6.0, 8.0), ("netherite_block", 3.0, 5.0, 8.0), ("lapis_block", 1.0, 9.0, 4.0), ("quartz_block", 1.0, 9.0, 4.0)];

const POLISHED: [Rimmed; 9] = [
    ("smooth_stone", 1.0, 9.0, 6.0),
    ("polished_granite", 1.0, 9.0, 4.0),
    ("polished_diorite", 1.0, 9.0, 4.0),
    ("polished_andesite", 1.0, 9.0, 4.0),
    ("polished_deepslate", 1.0, 9.0, 4.0),
    ("polished_tuff", 2.0, 6.0, 8.0),
    ("polished_blackstone", 1.0, 9.0, 4.0),
    ("polished_sulfur", 1.0, 9.0, 4.0),
    ("polished_cinnabar", 1.0, 9.0, 4.0),
];

/// Every full block that is changed: its name, its model's pictures, and what it is made of.
fn blocks(config: &Config) -> Vec<(String, Value, Vec<Value>)> {
    let own = |name: &str| format!("minecraft:block/{name}");
    // (As the game's own models have it: drawn as what lets light through, though the picture has only holes.)
    let pictures = |name: &str| json!({ "all": { "force_translucent": true, "sprite": own(name) }, "particle": own(name) });
    let mut out = Vec::new();
    if config.glass {
        out.push(("glass".to_string(), pictures("glass"), glass(&clear_parts())));
        out.extend(COLOURS.map(|c| format!("{c}_stained_glass")).map(|name| (name.clone(), pictures(&name), glass(&dyed_parts()))));
        out.push(("tinted_glass".into(), json!({ "all": own("tinted_glass"), "particle": own("tinted_glass") }), glass(&dyed_parts())));
    }
    if config.bookshelves {
        out.push(("bookshelf".into(), json!({ "side": own("bookshelf"), "end": own("oak_planks"), "particle": own("bookshelf") }), bookshelf()));
    }
    if config.sandstone {
        for name in ["sandstone", "red_sandstone"] {
            let (top, bottom) = (own(&format!("{name}_top")), own(&format!("{name}_bottom")));
            out.push((name.into(), json!({ "side": own(name), "top": top, "bottom": bottom, "particle": own(name) }), sandstone()));
        }
    }
    let groups = [(config.minerals, &MINERALS[..]), (config.polished, &POLISHED[..])];
    for (name, rim, left, right) in groups.into_iter().filter(|g| g.0).flat_map(|g| g.1) {
        let (side, end) = if *name == "quartz_block" { (own("quartz_block_side"), own("quartz_block_top")) } else { (own(name), own(name)) };
        out.push((name.to_string(), json!({ "side": side, "end": end, "particle": side }), rimmed(*rim, *left, *right)));
    }
    out.retain(|(name, ..)| !config.leave.iter().any(|l| short(l) == name));
    for Join { block, rim, side, end } in &config.join {
        let (name, rim) = (short(block), *rim as f32);
        let side = side.clone().unwrap_or_else(|| own(name));
        let end = end.as_ref().unwrap_or(&side);
        out.retain(|b| b.0 != name);
        out.push((name.into(), json!({ "side": side, "end": end, "particle": side }), rimmed(rim, 8.0 - rim, 8.0)));
    }
    out
}

/// The files, by their paths in a resource pack for Java. (Items keep the game's own models.)
pub fn files(config: &Config) -> Vec<(String, String)> {
    let file = |(name, pictures, parts): (String, Value, Vec<Value>)| {
        let mut model = json!({ "parent": "minecraft:block/block", "textures": pictures, "elements": parts });
        let frame = frame_of(&name);
        if !frame.is_empty() {
            model["flint:edges"] = json!(frame);
        }
        let state = json!({ "variants": { "": { "model": format!("seamless:block/{name}") } } });
        [(format!("seamless/models/block/{name}.json"), model.to_string()), (format!("minecraft/blockstates/{name}.json"), state.to_string())]
    };
    let panes = panes::files(|pane| config.panes && !config.leave.iter().any(|l| short(l) == pane));
    blocks(config).into_iter().flat_map(file).chain(panes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<(String, Value, Vec<Value>)> {
        blocks(&Config::default())
    }

    fn area(e: &Value) -> f64 {
        let size: Vec<f64> = (0..3).map(|i| e["to"][i].as_f64().unwrap() - e["from"][i].as_f64().unwrap()).collect();
        assert!(size.iter().filter(|s| **s == 0.0).count() == 1 && size.iter().all(|s| *s >= 0.0), "a flat part: {e}");
        size.iter().filter(|s| **s > 0.0).product()
    }

    /// With blocks all round, what is left of a face covers all of it once, without holes.
    #[test]
    fn a_face_without_its_edges_is_whole() {
        for (name, _, parts) in all().into_iter().filter(|b| b.0 != "glass") {
            for (face, _) in FACES {
                let left = parts.iter().filter(|e| e["faces"][face]["cullface"] == face);
                assert_eq!(left.map(area).sum::<f64>(), 256.0, "{name} {face}");
            }
        }
    }

    /// An edge goes with the neighbour it lies against, not with another.
    #[test]
    fn an_edge_lies_on_the_side_that_hides_it() {
        for (name, _, parts) in all() {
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
        for (name, ..) in all() {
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
        let files = files(&Config { panes: false, ..Config::default() });
        assert_eq!(files.len(), 2 * 36);
        assert!(files.iter().any(|f| f.0 == "minecraft/blockstates/red_stained_glass.json" && f.1.contains("seamless:block/red_stained_glass")));
    }

    #[test]
    fn owners_choose() {
        let (config, _) = crate::config::read("glass = false\npolished = false\nleave = [\"minecraft:gold_block\", \"red_stained_glass_pane\"]\n[[join]]\nblock = \"emerald_block\"\nrim = 2\nend = \"block/stone\"");
        let files = files(&config);
        let has = |name: &str| files.iter().any(|f| f.0 == format!("minecraft/blockstates/{name}.json"));
        assert!(has("emerald_block") && has("iron_block") && has("glass_pane") && has("sandstone"));
        assert!(!has("glass") && !has("smooth_stone") && !has("gold_block") && !has("red_stained_glass_pane"));
    }
}
