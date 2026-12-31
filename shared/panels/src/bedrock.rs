//! A screen for Bedrock players: a form with a button for every place, which the pack's
//! `ui/server_form.json` draws. `tools/gen_panel_screen.py` writes that file and says what the
//! letters before a button's words mean. It gives other forms and chest screens our colours too.

use crate::java::Style;
use crate::layout::RINGS;
use crate::look::{Ink, Look};
use crate::sheet::{Hit, Sheet, Spot};
use crate::{Card, LINE, TONES, Tone, clip, plain};
use flint_plugin::prelude::*;
use std::collections::HashMap;

const ICON: usize = 24;
/// The most letters the path of a picture can have (`PATH` in `tools/gen_panel_screen.py`).
const PATH: usize = 64;
/// So many letters of the second line of a row fit into its box, in two lines.
const LISTED: usize = 96;

macro_rules! pictures {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../assets/bedrock/", $name, ".png")) as &[u8])),*]
    };
}

macro_rules! bars {
    ($colour:literal: $($n:literal)*) => {
        [$((concat!("bar_", $colour, $n, "_"), include_bytes!(concat!("../assets/bedrock/bar_", $colour, $n, "_.png")) as &[u8])),*]
    };
}

type Picture = (&'static str, &'static [u8]);

const BOXES: [Picture; 14] =
    pictures!["none" "box_grey____" "box_gold____" "white" "pointed" "close" "dialog" "box" "header" "cell" "sunk" "sunk_on" "switch_on" "switch_off"];
const SWITCHES: [Picture; 2] = pictures!["switch_on_hover" "switch_off_hover"];
/// The pictures that are stretched: how wide their edges are (left, top, right, below), which stay
/// as they are, and their size.
const STRETCHED: [(&str, [u8; 4], [u8; 2]); 9] = [
    ("box_grey____", [2; 4], [8, 8]),
    ("box_gold____", [2; 4], [8, 8]),
    ("pointed", [4; 4], [12, 12]),
    ("dialog", [9, 23, 9, 9], [24, 40]),
    ("box", [5; 4], [16, 16]),
    ("header", [3; 4], [12, 12]),
    ("cell", [2; 4], [18, 18]),
    ("sunk", [2; 4], [8, 8]),
    ("sunk_on", [2; 4], [8, 8]),
];
/// What the title of a chest screen starts with that the pack draws as ours: codes that show
/// nothing (`BOX_MARK` in `tools/gen_panel_screen.py`).
const BOX_MARK: &str = "§r§f§r";
/// A picture for each twentieth a bar can be filled.
const BARS: [[Picture; 21]; 4] = [
    bars!["r": "00" "01" "02" "03" "04" "05" "06" "07" "08" "09" "10" "11" "12" "13" "14" "15" "16" "17" "18" "19" "20"],
    bars!["g": "00" "01" "02" "03" "04" "05" "06" "07" "08" "09" "10" "11" "12" "13" "14" "15" "16" "17" "18" "19" "20"],
    bars!["b": "00" "01" "02" "03" "04" "05" "06" "07" "08" "09" "10" "11" "12" "13" "14" "15" "16" "17" "18" "19" "20"],
    bars!["y": "00" "01" "02" "03" "04" "05" "06" "07" "08" "09" "10" "11" "12" "13" "14" "15" "16" "17" "18" "19" "20"],
];

pub fn files(mut content: Content, look: &Look) -> Content {
    for (name, png) in BOXES.iter().chain(&SWITCHES).chain(BARS.iter().flatten()).copied() {
        content = content.bedrock_file(&format!("textures/flint_panels/{name}.png"), png);
        if let Some((_, edge, size)) = STRETCHED.iter().find(|s| s.0 == name) {
            content = content.bedrock_file(&format!("textures/flint_panels/{name}.json"), format!("{{\"nineslice_size\": {edge:?}, \"base_size\": {size:?}}}"));
        }
    }
    look.bedrock(content)
        .bedrock_file("ui/server_form.json", include_str!("../assets/server_form.json"))
        .bedrock_file("ui/ui_common.json", include_str!("../assets/ui_common.json"))
        .bedrock_file("ui/chest_screen.json", include_str!("../assets/chest_screen.json"))
        .bedrock_file("ui/pocket_containers.json", include_str!("../assets/pocket_containers.json"))
}

pub fn box_title(text: &str) -> String {
    format!("{BOX_MARK}§6{}", plain(text))
}

/// The pack gives every form our colours but a question with two answers, which is another screen
/// of the game's: it is asked as a list of two. A short menu is a screen of ours.
pub fn plain_form(f: &Form) -> Form {
    let f = match f {
        Form::Confirm(c) => Form::menu(&c.title, &c.body).button(&c.yes).button(&c.no),
        f => f.clone(),
    };
    let Form::Buttons(b) = &f else { return f };
    let short = b.pictures.is_empty() && b.buttons.len() <= ASKED && b.body.chars().count() <= 60 * (ROOM - 2 * b.buttons.len().div_ceil(2));
    let look = crate::worn();
    if !short {
        return f;
    }
    let form = Form::menu(&title("ask___", look, &b.title, ""), &look.coded(&b.body, Ink::Words));
    b.buttons.iter().fold(form, |form, t| form.button(&button(&Card::new("", t), look, None, &look.coded(t, Ink::OnBox))))
}

/// The most buttons of a short menu, and how many lines of words there would be without any.
const ASKED: usize = 8;
const ROOM: usize = 11;

fn title(kind: &str, look: &Look, title: &str, right: &str) -> String {
    let right = if plain(right).is_empty() { String::new() } else { format!("  {}", look.coded(right, look.beside_title())) };
    format!("flint:{kind}:{}{}{right}", look.folder(), look.coded(title, Ink::Title))
}

/// An icon's name in the pack: always as long.
fn icon_name(id: &str) -> String {
    format!("{:_<ICON$}", id.replace(':', "_"))
}

pub fn icon(content: Content, plugin: &str, name: &str, png: &[u8]) -> Content {
    content.bedrock_file(&format!("textures/flint_panels/icon/{}.png", icon_name(&format!("{plugin}:{name}"))), png)
}

fn tone(t: Tone) -> &'static str {
    TONES.iter().find(|x| x.0 == t).map_or("grey", |x| x.1)
}

fn bar(c: &Card) -> String {
    let colour = match c.tone {
        Tone::Red => 'r',
        Tone::Green => 'g',
        Tone::Blue => 'b',
        _ => 'y',
    };
    c.bar.map_or("none".into(), |full| format!("{colour}{:02}_", (full * 20.0) as u32))
}

thread_local! {
    /// Which pictures of the packs stand for items (`tools/gen_item_pictures.py`): the plugins that
    /// are known, and the items whose picture has another name than they have.
    static THINGS: (Vec<&'static str>, HashMap<&'static str, &'static str>) = {
        let (known, more) = include_str!("../assets/things.txt").split_once('\n').unwrap_or_default();
        (known.split(' ').collect(), more.lines().filter_map(|l| l.split_once(' ')).collect())
    };
}

/// The picture of an item. Nothing for one of a plugin that is not known.
fn thing(id: &str) -> Option<String> {
    let id = id.strip_prefix("minecraft:").unwrap_or(id);
    THINGS.with(|(known, more)| match (more.get(id), id.split_once(':')) {
        (Some(path), _) => Some(path.to_string()),
        (None, Some((plugin, name))) => known.contains(&plugin).then(|| format!("items/{plugin}/{name}")),
        (None, None) => Some(format!("items/{id}")),
    })
}

/// The path of a picture, filled up with capitals the pack takes out again.
fn path(c: &Card) -> String {
    let picture = if c.picture.is_empty() { c.item.as_deref().and_then(thing).unwrap_or_default() } else { c.picture.clone() };
    let own = if c.icon.is_empty() { "flint_panels/none".into() } else { format!("flint_panels/icon/{}", icon_name(&c.icon)) };
    let (path, strip) = match picture.strip_suffix('|') {
        _ if picture.is_empty() => (own.as_str(), ""),
        Some(path) => (path, "Z"),
        None => (picture.as_str(), ""),
    };
    let known = path.len() + strip.len() <= PATH && !path.contains(|c: char| !c.is_ascii() || c.is_ascii_uppercase());
    let (path, strip) = if known { (path, strip) } else { (own.as_str(), "") };
    let mut out = format!("{path}{strip}");
    let missing = PATH.saturating_sub(out.len());
    for (bit, letter) in ('A'..='G').enumerate().filter(|(bit, _)| missing >> bit & 1 == 1) {
        out.extend(std::iter::repeat_n(letter, 1 << bit));
    }
    out
}

/// A button that has a box or a picture: the picture's path, the bar, the look and the box, the words.
fn button(c: &Card, look: &Look, gem: Option<usize>, words: &str) -> String {
    let picture = match gem {
        Some(n) => path(&Card { picture: format!("flint_panels/{}/gem_{n}", look.folder()), ..Card::default() }),
        None => path(c),
    };
    let head = format!("{picture}{}{}/{:_<8}", bar(c), look.folder(), tone(c.tone));
    let words = clip(words, LINE - head.chars().count());
    head + &words
}

/// The words of a place, and whether a box or a picture is there too.
fn words(style: Style, s: &Spot, look: &Look) -> (String, bool) {
    let c = &s.card;
    let two = |ink: Ink| if c.value.is_empty() { look.coded(&c.name, ink) } else { format!("{}\n{}", look.coded(&c.name, ink), look.coded(&format!("§7{}", c.value), ink)) };
    match style {
        // (Java shows the line whole under the mouse. Here it would be there twice.)
        Style::Listed => {
            let line = match c.about.first() {
                Some(about) if c.value.is_empty() || plain(&c.value) == plain(about) => format!("§f{}\n§7{}", c.name, clip(about, LISTED)),
                Some(about) => format!("§f{} - §7{}\n§7{}", c.name, c.value, clip(about, LISTED)),
                None if c.value.is_empty() => format!("§f{}", c.name),
                None => format!("§f{}\n§7{}", c.name, clip(&c.value, LISTED)),
            };
            (look.coded(&line, Ink::OnBox), true)
        }
        Style::Foot if !c.value.is_empty() => (look.coded(&format!("{}: {}", c.name, c.value), Ink::OnBox), true),
        Style::Card | Style::Row | Style::Foot | Style::Chip | Style::Plate => (two(Ink::OnBox), true),
        Style::Entry => (two(Ink::Words), true),
        Style::Tab | Style::Icon | Style::Large => (String::new(), true),
        Style::Slot => (format!("§f{}", c.value), true),
        Style::Link => {
            let on = c.tone == Tone::Gold || (s.hit.is_some() && c.tone != Tone::Dark);
            (look.coded(&c.name, if on { Ink::Title } else { Ink::Quiet }), false)
        }
        Style::Line => (look.coded(&c.name, if c.tone == Tone::Gold { Ink::Title } else { Ink::Words }), false),
        Style::Field => (look.coded(&c.name, if c.value.is_empty() { Ink::Quiet } else { Ink::Words }), false),
        Style::Name | Style::Middle => (look.coded(&c.name, Ink::Words), false),
        Style::Small => (look.coded(&c.name, Ink::Quiet), false),
    }
}

/// Which of the places on the dial is nearest: eight directions, three rings.
fn on_dial([x, y]: [i32; 2]) -> usize {
    let far = f64::from(x * x + y * y).sqrt();
    let ring = (0..RINGS.len()).min_by_key(|r| (far - f64::from(RINGS[*r])).abs() as i32).unwrap_or(0);
    let turn = (f64::from(y).atan2(f64::from(x)) / std::f64::consts::FRAC_PI_4).round() as i32;
    turn.rem_euclid(8) as usize + 8 * ring
}

/// The form, and what each of its buttons does.
pub fn form(s: &Sheet) -> (Form, Vec<Option<Hit>>) {
    let look = s.look;
    let mut buttons = Vec::new();
    let mut hits = Vec::new();
    for (n, (spot, place)) in s.spots.iter().zip(s.kind.places).enumerate() {
        let text = spot.as_ref().map(|spot| {
            let (words, boxed) = words(place.style, spot, look);
            let gem = (place.style == Style::Plate).then_some(n % 6);
            if boxed { button(&spot.card, look, gem, &words) } else { clip(&words, LINE) }
        });
        buttons.push(text.unwrap_or_default());
        hits.push(spot.as_ref().and_then(|s| s.hit));
    }
    if s.kind.name == "dial__" {
        let mut dots = vec![String::new(); 8 * RINGS.len()];
        for (colour, at) in &s.dots {
            dots[on_dial(*at)] = format!("{}/dot_{colour}", look.folder());
        }
        buttons.extend(dots);
    }
    if let Some(scene) = &s.scene {
        buttons.push(scene.clone());
    }
    let words = if s.text.is_empty() { look.coded(&s.note, Ink::Quiet) } else { look.coded(&s.text, Ink::Words) };
    let form = Form::menu(&title(s.kind.name, look, &s.title, &s.right), &words);
    (buttons.iter().fold(form, |f, b| f.button(b)), hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_have_pictures() {
        assert_eq!(thing("minecraft:apple").as_deref(), Some("items/apple"));
        assert_eq!(thing("minecraft:compass").as_deref(), Some("items/compass_item"));
        assert_eq!(thing("armsmaster:iron_katana").as_deref(), Some("items/armsmaster/iron_katana"));
        assert_eq!(thing("create:shaft").map(|p| p.starts_with("blocks/create/")), Some(true));
        assert_eq!(thing("somebody:thing"), None);
    }
}
