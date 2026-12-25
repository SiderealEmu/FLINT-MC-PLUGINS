//! A panel as a Bedrock form with a button for every place, which the pack's
//! `ui/server_form.json` draws. `tools/gen_panel_screen.py` writes that file and says what the
//! letters before a button's words mean. It gives other forms and chest screens our colours too.

use crate::{Body, CARDS, Card, FOOT, LINE, Panel, Press, TABS, Tone, below, clip, plain};
use flint_plugin::prelude::*;

/// Where the tabs, the buttons below and the words over the columns begin.
const TAB: usize = CARDS;
const BELOW: usize = TAB + TABS;
const HEADS: usize = BELOW + FOOT;
const ALL: usize = HEADS + 3;
const ICON: usize = 24;
/// The most letters the path of a picture can have (`PATH` in `tools/gen_panel_screen.py`).
const PATH: usize = 64;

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

const BOXES: [Picture; 19] = pictures![
    "box_grey____" "box_red_____" "box_green___" "box_blue____" "box_gold____" "box_dark____" "frame" "white" "close"
    "dialog" "box" "header" "cell" "sunk" "sunk_on" "switch_on" "switch_off" "switch_on_hover" "switch_off_hover"
];
/// The pictures that are stretched: how wide their edges are (left, top, right, below), which stay
/// as they are, and their size.
const STRETCHED: [(&str, [u8; 4], [u8; 2]); 7] = [
    ("frame", [4; 4], [12, 12]),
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

pub fn files(mut content: Content) -> Content {
    for (name, png) in BOXES.iter().chain(BARS.iter().flatten()).copied() {
        content = content.bedrock_file(&format!("textures/flint_panels/{name}.png"), png);
        let boxes = name.starts_with("box_").then_some(([2; 4], [8, 8]));
        if let Some((edge, size)) = STRETCHED.iter().find(|s| s.0 == name).map(|s| (s.1, s.2)).or(boxes) {
            content = content.bedrock_file(&format!("textures/flint_panels/{name}.json"), format!("{{\"nineslice_size\": {edge:?}, \"base_size\": {size:?}}}"));
        }
    }
    content
        .bedrock_file("ui/server_form.json", include_str!("../assets/server_form.json"))
        .bedrock_file("ui/ui_common.json", include_str!("../assets/ui_common.json"))
        .bedrock_file("ui/chest_screen.json", include_str!("../assets/chest_screen.json"))
        .bedrock_file("ui/pocket_containers.json", include_str!("../assets/pocket_containers.json"))
}

pub fn box_title(text: &str) -> String {
    format!("{BOX_MARK}§6{}", plain(text))
}

/// The pack gives every form our colours but a question with two answers, which is another screen
/// of the game's: it is asked as a list of two.
pub fn plain_form(f: &Form) -> Form {
    match f {
        Form::Confirm(c) => Form::menu(&c.title, &c.body).button(&c.yes).button(&c.no),
        f => f.clone(),
    }
}

/// An icon's name in the pack and in a button's text: always as long.
fn icon_name(id: &str) -> String {
    format!("{:_<ICON$}", id.replace(':', "_"))
}

pub fn icon(content: Content, plugin: &str, name: &str, png: &[u8]) -> Content {
    content.bedrock_file(&format!("textures/flint_panels/icon/{}.png", icon_name(&format!("{plugin}:{name}"))), png)
}

fn tone(t: Tone) -> &'static str {
    match t {
        Tone::Grey => "grey____",
        Tone::Red => "red_____",
        Tone::Green => "green___",
        Tone::Blue => "blue____",
        Tone::Gold => "gold____",
        Tone::Dark => "dark____",
    }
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

/// A picture for the form that takes any: its path, filled up with capitals the pack takes out
/// again.
fn path(c: &Card) -> String {
    let own = format!("flint_panels/icon/{}", icon_name(&c.icon));
    let (path, strip) = match c.picture.strip_suffix('|') {
        _ if c.picture.is_empty() => (own.as_str(), ""),
        Some(path) => (path, "Z"),
        None => (c.picture.as_str(), ""),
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

/// `any`: the form takes any picture.
fn button(c: &Card, words: &str, any: bool) -> String {
    let picture = if any { path(c) } else { icon_name(&c.icon) };
    let head = format!("{picture}{}{}", bar(c), tone(c.tone));
    // Dark grey cannot be read on a dark box.
    let words = clip(&words.replace("§8", "§7"), LINE - head.chars().count());
    head + &words
}

pub fn form(p: &Panel, page: usize) -> Form {
    let rows = matches!(p.body, Body::Rows(_));
    let any = match &p.body {
        Body::Cards(c) => c.iter().flatten().any(|c| !c.picture.is_empty()),
        Body::Wide(c) => c.iter().any(|c| !c.picture.is_empty()),
        _ => false,
    };
    let foot = below(p, page, CARDS);
    let scene = if let Body::Scene { name, .. } = &p.body { Some(name) } else { None };
    let mut buttons = vec![String::new(); ALL];
    for (n, text) in buttons.iter_mut().enumerate() {
        *text = match n {
            0 if scene.is_some() => scene.cloned(),
            _ if n < TAB => p.cell(page * CARDS + n).map(|c| {
                let words = match (rows, c.about.first()) {
                    (false, _) if any && c.value.is_empty() => format!("§f{}", c.name),
                    (false, _) => format!("§f{}\n§7{}", c.name, c.value),
                    // (Java shows the line whole under the mouse. Here it would be there twice.)
                    (true, Some(about)) if c.value.is_empty() || plain(&c.value) == plain(about) => format!("§f{}\n§7{about}", c.name),
                    (true, Some(about)) => format!("§f{} - §7{}\n§7{about}", c.name, c.value),
                    (true, None) => format!("§f{}\n§7{}", c.name, c.value),
                };
                button(c, &words, any)
            }),
            _ if n < BELOW => p.tabs.get(n - TAB).map(|c| button(c, "", any)),
            _ if n < HEADS => foot[n - BELOW].as_ref().map(|c| button(c, &format!("§f{}\n§7{}", c.name, c.value), any)),
            _ => matches!(p.body, Body::Cards(_) | Body::Wide(_)).then(|| p.heads[n - HEADS + 1].clone()),
        }
        .unwrap_or_default();
    }
    let (mark, words) = match &p.body {
        Body::Rows(_) => ("flint:rows:", &p.note),
        Body::Cards(_) | Body::Wide(_) if any => ("flint:items:", &p.heads[0]),
        Body::Cards(_) | Body::Wide(_) => ("flint:cards:", &p.heads[0]),
        Body::Text(t) => ("flint:text:", t),
        Body::Scene { words, .. } => ("flint:scene:", words),
    };
    let title = if plain(&p.right).is_empty() { p.title.clone() } else { format!("{}  §r{}", p.title, p.right) };
    let form = Form::menu(&format!("{mark}{title}"), words);
    buttons.iter().fold(form, |f, b| f.button(b))
}

/// What the button of this number is. None: a place without one.
pub fn press(p: &Panel, page: usize, n: usize) -> Option<Press> {
    match n {
        _ if n < TAB => p.cell(page * CARDS + n).map(|_| Press::Card(page * CARDS + n)),
        _ if n < BELOW => p.tabs.get(n - TAB).map(|_| Press::Tab(n - TAB)),
        _ if n < HEADS => below(p, page, CARDS)[n - BELOW].as_ref().map(|_| Press::Foot(n - BELOW)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel() -> Panel {
        let mut p = Panel::new("§6SKILLS", Body::Cards(vec![Some(Card::new("skills:mining", "Mining").value("Level 7").tone(Tone::Green).bar(0.51)), None]));
        p.right = "§fPower 7".into();
        p.tabs = vec![Card::new("skills:star", "Skills")];
        p.foot = vec![None, Some(Card::new("skills:bell", "Notices").value("On"))];
        p
    }

    #[test]
    fn a_form_has_a_button_for_every_place() {
        let Form::Buttons(f) = form(&panel(), 0) else { panic!("not a menu") };
        assert_eq!(f.title, "flint:cards:§6SKILLS  §r§fPower 7");
        assert_eq!(f.buttons.len(), 32);
        assert_eq!(f.buttons[0], "skills_mining___________g10_green___§fMining\n§7Level 7");
        assert_eq!(f.buttons[20], "skills_star_____________nonegrey____");
        assert_eq!(f.buttons.iter().filter(|b| !b.is_empty()).count(), 3);
    }

    #[test]
    fn any_picture_can_be_on_a_card() {
        let card = |picture: &str| Some(Card::new("skills:mining", "X").picture(picture));
        let mut p = panel();
        p.body = Body::Cards(vec![card("items/apple"), card("blocks/magma|"), card(""), card("items/Apple")]);
        let Form::Buttons(f) = form(&p, 0) else { panic!("not a menu") };
        assert!(f.title.starts_with("flint:items:"));
        // As the pack reads it.
        let read = |n: usize| {
            let (head, rest) = f.buttons[n].split_at(PATH);
            let path = (0..7).fold(head.to_string(), |t, n| t.replacen(&char::from(b'A' + n).to_string().repeat(1 << n), "", 1));
            (path, rest.to_string())
        };
        let own = "flint_panels/icon/skills_mining___________";
        assert_eq!([0, 1, 2, 3].map(|n| read(n).0), ["items/apple", "blocks/magmaZ", own, own]);
        assert_eq!(read(0).1, "nonegrey____§fX");
        assert_eq!(read(20).1, "nonegrey____");
    }

    #[test]
    fn a_scene_is_named_by_the_first_button() {
        let p = Panel::new("T", Body::Scene { name: "create_press".into(), words: "Words".into() });
        let Form::Buttons(f) = form(&p, 0) else { panic!("not a menu") };
        assert_eq!((f.title.as_str(), f.body.as_str(), f.buttons[0].as_str()), ("flint:scene:T", "Words", "create_press"));
        assert_eq!(press(&p, 0, 0), None);
    }

    #[test]
    fn a_long_list_has_pages() {
        let p = Panel::new("T", Body::Rows((0..25).map(|n| Card::new("a:b", &format!("Row {n}"))).collect()));
        let texts = |page| {
            let Form::Buttons(f) = form(&p, page) else { panic!("not a menu") };
            f.buttons
        };
        assert!(texts(0)[BELOW + 3].contains("Next page") && texts(0)[BELOW + 2].is_empty());
        assert!(texts(1)[4].contains("Row 24") && texts(1)[5].is_empty() && texts(1)[BELOW + 2].contains("Previous page"));
        assert_eq!([press(&p, 1, 4), press(&p, 1, 5)], [Some(Press::Card(24)), None]);
    }

    #[test]
    fn a_long_row_is_cut_and_says_nothing_twice() {
        let line = "\"Take her from me.\" ".repeat(5);
        let row = |c: Card| {
            let Form::Buttons(f) = form(&Panel::new("T", Body::Rows(vec![c])), 0) else { panic!("not a menu") };
            f.buttons[0].clone()
        };
        let echo = row(Card::new("a:b", "Echo").value(&format!("§7{line}")).about(&line));
        assert_eq!(echo.matches(&line).count(), 1);
        let quest = row(Card::new("a:b", "Quest").value("§eTalk to Maren").about(&line.repeat(3)));
        assert!(quest.chars().count() <= LINE && quest.contains("Quest - §7§eTalk to Maren\n§7") && quest.ends_with("..."), "{quest}");
    }

    #[test]
    fn questions_are_lists_of_two() {
        let Form::Buttons(f) = plain_form(&Form::confirm("Leave?", "Sure?", "Leave", "Stay")) else { panic!("not a menu") };
        assert_eq!(f.buttons, ["Leave", "Stay"]);
    }

    #[test]
    fn only_what_is_there_can_be_pressed() {
        let p = panel();
        assert_eq!([0, 1, 20, 21, 25, 26, 31].map(|n| press(&p, 0, n)), [Some(Press::Card(0)), None, Some(Press::Tab(0)), None, None, Some(Press::Foot(1)), None]);
    }
}
