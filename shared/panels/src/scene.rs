//! A looping animation on a panel, played by each game itself: the server only sends the screen.
//!
//! - Java: an item below the text whose model is flat and lies on the blackboard (`oversized_in_gui`). Its
//!   pictures are animated ones of the game's kind (`.mcmeta`). A still picture is behind, and
//!   only what changes is animated, for animated pictures stay in the graphics card's memory.
//! - Bedrock: a picture with all steps in it and the list of them beside it, as the drawing
//!   program Aseprite writes it. The game's own tips are animated like that (`game_tip_screen.json`).
//!
//! `tools/gen_tutorials.py` draws them.

use crate::layout::{self, FILM};
use flint_plugin::prelude::*;
use serde_json::{Value, json};

/// How large an animation is, in its own dots. It is shown two thirds as large.
const WIDE: f64 = 288.0;
const HIGH: f64 = 144.0;
/// How many dots of the animation are one of the model's sixteenths. (A model reaches from -16 to
/// 32 at most: that is the whole width.)
const DOTS: f64 = WIDE / 48.0;
/// How large Java draws the model: as wide as the film on the blackboard.
const SCALE: f64 = FILM[2] as f64 / 48.0;
/// Where the middle of the model would be on the screen, from its upper left corner: an item below
/// a text (as `item_boards.rs` in Flint has it).
const MIDDLE: [f64; 2] = [layout::WIDE as f64 / 2.0 + 6.5, layout::HIGH as f64 + 30.5];

pub struct Scene {
    /// Small letters, digits and `_`.
    pub name: &'static str,
    /// How many ticks each picture stays.
    pub ticks: u32,
    /// Which picture comes when.
    pub order: &'static [u32],
    /// The first picture, whole.
    pub still: &'static [u8],
    /// Bedrock: all pictures, and where each of them is.
    pub sheet: &'static [u8],
    pub steps: &'static str,
    /// Java: the parts that change, each with its place (left, top, width, height) and its
    /// pictures one below the other.
    pub parts: &'static [([u32; 4], &'static [u8])],
}

impl Scene {
    pub(crate) fn files(&self, content: Content) -> Content {
        let name = self.name;
        let picture = |n: Option<usize>| n.map_or(format!("flint_panels:item/scene/{name}"), |n| format!("flint_panels:item/scene/{name}_{n}"));
        let mut pictures = json!({ "still": picture(None), "particle": picture(None) });
        let mut boxes = vec![flat("#still", [0, 0, WIDE as u32, HIGH as u32], 7.0)];
        let mut content = content
            .bedrock_file(&format!("textures/flint_panels/scene/{name}.png"), self.sheet)
            .bedrock_file(&format!("textures/flint_panels/scene/{name}.json"), self.steps)
            .java_file(&format!("flint_panels/textures/item/scene/{name}.png"), self.still);
        for (n, (place, strip)) in self.parts.iter().enumerate() {
            pictures[format!("part{n}")] = picture(Some(n)).into();
            boxes.push(flat(&format!("#part{n}"), *place, 8.0));
            let moving = json!({ "animation": { "frametime": self.ticks, "width": place[2], "height": place[3], "frames": self.order } });
            let file = format!("flint_panels/textures/item/scene/{name}_{n}.png");
            content = content.java_file(&file, *strip).java_file(&format!("{file}.mcmeta"), moving.to_string());
        }
        let model = json!({ "gui_light": "front", "textures": pictures, "elements": boxes, "display": { "gui": { "scale": [SCALE, SCALE, SCALE] } } });
        let item = json!({ "oversized_in_gui": true, "model": {
            "type": "minecraft:model", "model": format!("flint_panels:item/scene/{name}"),
            "transformation": { "translation": moved(), "scale": [1, 1, 1], "left_rotation": [0, 0, 0, 1], "right_rotation": [0, 0, 0, 1] }
        } });
        content.java_file(&format!("flint_panels/models/item/scene/{name}.json"), model.to_string()).java_file(&format!("flint_panels/items/scene/{name}.json"), item.to_string())
    }
}

/// How far the model has to go to lie on the film: in blocks, before it is made larger.
fn moved() -> [f64; 3] {
    let film = [FILM[0] as f64 + FILM[2] as f64 / 2.0, FILM[1] as f64 + FILM[3] as f64 / 2.0];
    [(film[0] - MIDDLE[0]) / 16.0 / SCALE, (MIDDLE[1] - film[1]) / 16.0 / SCALE, 0.0]
}

/// A picture without depth at its place, `z` sixteenths towards the eye.
fn flat(texture: &str, [x, y, w, h]: [u32; 4], z: f64) -> Value {
    let across = |x: u32| (f64::from(x) - WIDE / 2.0) / DOTS + 8.0;
    let up = |y: u32| 8.0 - (f64::from(y) - HIGH / 2.0) / DOTS;
    json!({
        "from": [across(x), up(y + h), z], "to": [across(x + w), up(y), z], "shade": false,
        "faces": { "south": { "uv": [0, 0, 16, 16], "texture": texture } }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_is_as_large_as_one_may_be() {
        let whole = flat("#still", [0, 0, 288, 144], 7.0);
        assert_eq!((&whole["from"], &whole["to"]), (&json!([-16.0, -4.0, 7.0]), &json!([32.0, 20.0, 7.0])));
    }
}
