//! A panel as a chest screen of six rows for Java players.
//!
//! The game draws the title of a chest screen over the chest's picture and under its items, and
//! a title is text: so the whole panel is letters. The pack adds them to the game's own font (a
//! menu's title can name no other) in a part of Unicode that nobody uses: the panel, the cards,
//! an alphabet for each height words stand at, and blanks that move the pen both ways.
//! `tools/gen_panels.py` draws them. A title has room for 256 letters, so nothing is wasted: a
//! card with its bar is one letter, and so is a move of the pen.
//!
//! A title starts 8 pixels from the left and 6 from the top of the screen, and a letter with an
//! ascent of `a` begins `7 - a` below that. The slot in column `c` and line `r` has its picture at
//! `8 + 18c`, `18 + 18r`.
//!
//! The same letters dress what is not a panel: a chest screen of any height ([`box_title`]), and
//! forms ([`form`]), which are dialogs here. A dialog's title, text and buttons are text too, each
//! line of it in the middle of its place, so every line first draws what is behind it.

use crate::{Body, CARDS, Card, FOOT, Panel, Press, TABS, Tone, below, pages, plain};
use flint_plugin::FormField;
use flint_plugin::prelude::*;

/// The letters: private use, the last plane but one.
const PANEL: u32 = 0xF0000;
/// A chest screen of 1 to 6 rows.
const CHESTS: u32 = 0xF0010;
/// What is behind the words of a dialog: its title, a button, and the halves of a line of text
/// (above the first line, behind a line, below the last).
const BANNER: u32 = 0xF0020;
const KEY: u32 = 0xF0021;
const SHEET: u32 = 0xF0022;
/// The letter that moves the pen by nothing; those around it move it by up to `FAR` pixels.
const PENS: u32 = 0xF0400;
const FAR: i32 = 400;
const BOXES: u32 = 0xF0800;
const WORDS: u32 = 0xF1000;
/// The most letters a title can have.
const MOST: usize = 256;

const BIG: &[u8; 224] = include_bytes!("../assets/java/big.bin");
const SMALL: &[u8; 224] = include_bytes!("../assets/java/small.bin");
const LETTERS: u32 = 224;
/// Common pairs of small letters, each a letter of its own, one after the other.
const PAIRS: &str = include_str!("../assets/java/pairs.txt");
const DOUBLE: u32 = 0xF4000;
/// How tall the cell of a letter is, and how far below its top capitals begin.
const CELL: i32 = 24;
const ACCENTS: i32 = 2;

/// Rows of a list on one page.
const PAGE: usize = 5;
/// How many of a panel's cells are on one page.
pub fn per_page(p: &Panel) -> usize {
    if matches!(p.body, Body::Wide(_)) { 2 * PAGE } else { PAGE }
}
/// How wide the name on a wide button can be.
const NAME: i32 = 50;
const LINES: usize = 6;
/// How wide the words on a row can be.
const ROOM: i32 = 121;
const PER_LINE: usize = 4;
/// Where the box of the first card is.
const LEFT: i32 = 7;
const TOP: i32 = 17;
const SLOT: i32 = 18;
/// How far the panel's picture goes over the screen's left and upper edge.
const OVER: (i32, i32) = (4, 9);

#[derive(Clone, Copy, PartialEq)]
enum Font {
    Big,
    Small,
}

/// The heights words stand at, each with an alphabet of its own: a font, and where its capitals
/// begin on the screen.
const TITLE: usize = 0;
const HEAD: usize = 1;
/// Three to a line of cards: a big first line, a small first line, a small second line.
const IN_LINE: usize = 2;
/// The small word on a button below.
const BUTTON: usize = IN_LINE + 3 * LINES;
/// Words in a dialog.
const PLAIN: usize = BUTTON + 1;
const PLAIN_SMALL: usize = PLAIN + 1;
/// The name on a wide button, for each line of them.
const NAMES: usize = PLAIN_SMALL + 1;
/// The lines under an animation.
const CAPTION: usize = NAMES + PAGE;
const CAPTIONS: usize = 3;
/// The slot in whose middle an animation has its own.
const STAGE: u32 = 13;

fn heights() -> Vec<(Font, i32)> {
    let mut all = vec![(Font::Big, -4), (Font::Small, 9)];
    for line in 0..LINES as i32 {
        let top = TOP + SLOT * line;
        all.extend([(Font::Big, top + 3), (Font::Small, top + 2), (Font::Small, top + 9)]);
    }
    all.push((Font::Small, TOP + SLOT * (LINES as i32 - 1) + 6));
    // Where the game's own letters would be.
    all.extend([(Font::Big, 6), (Font::Small, 6)]);
    all.extend((0..PAGE as i32).map(|line| (Font::Small, TOP + SLOT * line + 6)));
    all.extend((0..CAPTIONS as i32).map(|line| (Font::Small, 83 + 7 * line)));
    all
}

/// The font of one of the heights.
fn font_at(height: usize) -> Font {
    let first = (IN_LINE..BUTTON).contains(&height) && (height - IN_LINE).is_multiple_of(3);
    if first || height == TITLE || height == PLAIN { Font::Big } else { Font::Small }
}

/// How wide the pictures of a dialog are (half a line's for `SHEET`).
const BANNER_WIDE: i32 = 240;
const KEY_WIDE: i32 = 148;
const SHEET_WIDE: i32 = 145;
/// The words of a dialog's text begin so far from its edge.
const MARGIN: i32 = 7;
/// The most a dialog's text can hold.
const BODY: usize = 4096;

/// The boxes: their sheet's name, how wide they are, and how many of each tone there are (a card
/// without a bar and with one of 0 to 16 pixels).
const SHEETS: [(&str, i32, u32); 4] = [("card", 35, 18), ("row", 143, 1), ("tab", 17, 1), ("wide", 71, 1)];
const TONES: u32 = 6;
/// Letters set aside for the boxes of one line.
const PER_BOX_LINE: u32 = 256;

fn ascent(top: i32) -> i32 {
    13 - top
}

pub fn files(content: Content) -> Content {
    let letter = |n: u32| char::from_u32(n).unwrap_or(' ');
    let bitmap = |file: &str, height: i32, top: i32, chars: &[String]| {
        let rows: Vec<String> = chars.iter().map(|r| format!("\"{r}\"")).collect();
        format!("{{\"type\":\"bitmap\",\"file\":\"flint_panels:font/{file}.png\",\"height\":{height},\"ascent\":{},\"chars\":[{}]}}", ascent(top), rows.join(","))
    };
    let mut moves: Vec<(u32, i32)> = (-FAR..=FAR).map(|d| (pen_letter(d), d)).collect();
    let mut fonts = vec![bitmap("panel", 256, -OVER.1, &[letter(PANEL).to_string()])];
    fonts.extend((0..LINES as u32).map(|n| bitmap(&format!("chest{}", n + 1), 256, -OVER.1, &[letter(CHESTS + n).to_string()])));
    // `ascent` counts from the top of a chest screen, where a title is 6 lower.
    fonts.push(bitmap("banner", 20, 6 - 6, &[letter(BANNER).to_string()]));
    fonts.push(bitmap("key", 18, 6 - 5, &[letter(KEY).to_string()]));
    let halves: Vec<String> = (0..3).map(|r| (0..2).map(|c| letter(SHEET + 2 * r + c)).collect()).collect();
    fonts.push(bitmap("sheet", 9, 6, &halves));
    for line in 0..LINES {
        let top = TOP + SLOT * line as i32;
        for (s, (name, _, states)) in SHEETS.iter().enumerate() {
            let chars: Vec<String> = (0..TONES).map(|t| (0..*states).map(|state| letter(box_letter(line, s, t, state))).collect()).collect();
            fonts.push(bitmap(name, SLOT, top, &chars));
        }
    }
    for (h, (font, top)) in heights().into_iter().enumerate() {
        let (name, widths) = alphabet(font);
        let first = WORDS + LETTERS * h as u32;
        moves.push((first, space(font)));
        let rows: Vec<String> = (0..14).map(|r| (0..16).map(|c| 16 * r + c).map(|n| if widths[n as usize] > 0 { letter(first + n).to_string() } else { "\\u0000".into() }).collect()).collect();
        fonts.push(bitmap(name, CELL, top - ACCENTS, &rows));
        if font == Font::Small {
            let rows: Vec<String> = (0..14).map(|r| (0..16).map(|c| letter(DOUBLE + LETTERS * h as u32 + 16 * r + c)).collect()).collect();
            fonts.push(bitmap("pairs", CELL, top - ACCENTS, &rows));
        }
    }
    let moves: Vec<String> = moves.iter().map(|(c, by)| format!("\"{}\":{by}", letter(*c))).collect();
    let font = format!("{{\"providers\":[{{\"type\":\"space\",\"advances\":{{{}}}}},{}]}}", moves.join(","), fonts.join(","));
    let mut content = content
        .pictures() // Only then the server says who has the pack.
        .java_file("minecraft/font/include/default.json", font)
        .java_file("flint_panels/items/blank.json", r#"{"model":{"type":"minecraft:empty"}}"#);
    for (name, png) in [
        ("panel", include_bytes!("../assets/java/panel.png") as &[u8]),
        ("chest1", include_bytes!("../assets/java/chest1.png")),
        ("chest2", include_bytes!("../assets/java/chest2.png")),
        ("chest3", include_bytes!("../assets/java/chest3.png")),
        ("chest4", include_bytes!("../assets/java/chest4.png")),
        ("chest5", include_bytes!("../assets/java/chest5.png")),
        ("chest6", include_bytes!("../assets/java/chest6.png")),
        ("banner", include_bytes!("../assets/java/banner.png")),
        ("key", include_bytes!("../assets/java/key.png")),
        ("sheet", include_bytes!("../assets/java/sheet.png")),
        ("card", include_bytes!("../assets/java/card.png")),
        ("row", include_bytes!("../assets/java/row.png")),
        ("wide", include_bytes!("../assets/java/wide.png")),
        ("tab", include_bytes!("../assets/java/tab.png")),
        ("big", include_bytes!("../assets/java/big.png")),
        ("small", include_bytes!("../assets/java/small.png")),
        ("pairs", include_bytes!("../assets/java/pairs.png")),
    ] {
        content = content.java_file(&format!("flint_panels/textures/font/{name}.png"), png);
    }
    content
}

pub fn icon(content: Content, plugin: &str, name: &str, png: &[u8]) -> Content {
    content
        .java_file(&format!("{plugin}/items/panel/{name}.json"), format!(r#"{{"model":{{"type":"minecraft:model","model":"{plugin}:item/panel/{name}"}}}}"#))
        .java_file(&format!("{plugin}/models/item/panel/{name}.json"), format!(r#"{{"parent":"minecraft:item/generated","textures":{{"layer0":"{plugin}:item/panel/{name}"}}}}"#))
        .java_file(&format!("{plugin}/textures/item/panel/{name}.png"), png)
}

fn pen_letter(by: i32) -> u32 {
    PENS.saturating_add_signed(by)
}

fn box_letter(line: usize, sheet: usize, tone: u32, state: u32) -> u32 {
    let before: u32 = SHEETS[..sheet].iter().map(|s| s.2 * TONES).sum();
    BOXES + PER_BOX_LINE * line as u32 + before + tone * SHEETS[sheet].2 + state
}

fn alphabet(f: Font) -> (&'static str, &'static [u8; 224]) {
    match f {
        Font::Big => ("big", BIG),
        Font::Small => ("small", SMALL),
    }
}

/// The place of each pair in `PAIRS`, by its two letters; `LETTERS` for what is none.
static PAIR: [[u8; 128]; 128] = {
    let (mut all, pairs) = ([[LETTERS as u8; 128]; 128], PAIRS.as_bytes());
    let mut n = pairs.len() / 2;
    while n > 0 {
        n -= 1;
        all[pairs[2 * n] as usize][pairs[2 * n + 1] as usize] = n as u8;
    }
    all
};

/// Which pair of the small alphabet two letters are.
fn pair(a: char, b: char) -> Option<u32> {
    let n = *PAIR.get(a as usize)?.get(b as usize)?;
    (u32::from(n) < LETTERS).then_some(n.into())
}

fn space(f: Font) -> i32 {
    if f == Font::Big { 4 } else { 3 }
}

/// How far a letter moves the pen. What an alphabet does not have is a question mark.
fn letter(c: char, f: Font) -> (u32, i32) {
    let n = (c as u32).wrapping_sub(0x20);
    match alphabet(f).1.get(n as usize) {
        Some(0) | None if n != 0 => letter('?', f),
        Some(0) | None => (0, space(f)),
        Some(w) => (n, *w as i32 + 1),
    }
}

fn width(text: &str, f: Font) -> i32 {
    let (mut wide, mut chars) = (0, text.chars());
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            wide += letter(c, f).1;
        }
    }
    wide
}

/// The text, cut where it gets wider than there is room.
fn fit(text: &str, f: Font, room: i32) -> String {
    if width(text, f) <= room + 1 {
        return text.into();
    }
    let (mut out, mut left) = (String::new(), room + 1 - width("..", f));
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            out.push(c);
            out.extend(chars.next());
            continue;
        }
        left -= letter(c, f).1;
        if left < 0 {
            break;
        }
        out.push(c);
    }
    out.trim_end().to_string() + ".."
}

fn tone_row(t: Tone) -> u32 {
    match t {
        Tone::Grey => 0,
        Tone::Red => 1,
        Tone::Green => 2,
        Tone::Blue => 3,
        Tone::Gold => 4,
        Tone::Dark => 5,
    }
}

/// The title as it is written, where the pen is on the screen, and the colour it writes in.
struct Pen {
    out: String,
    at: i32,
    colour: char,
}

impl Pen {
    fn go(&mut self, x: i32) {
        if x != self.at {
            self.out.extend(char::from_u32(pen_letter((x - self.at).clamp(-FAR, FAR))));
            self.at = x;
        }
    }

    fn letter(&mut self, letter: u32, wide: i32, colour: char) {
        if self.colour != colour {
            self.out.extend(['§', colour]);
            self.colour = colour;
        }
        self.out.extend(char::from_u32(letter));
        self.at += wide;
    }

    fn put(&mut self, x: i32, line: usize, sheet: usize, tone: Tone, state: u32) {
        self.go(x);
        self.letter(box_letter(line, sheet, tone_row(tone), state), SHEETS[sheet].1 + 1, 'f');
    }

    fn write(&mut self, x: i32, height: usize, text: &str) {
        self.go(x);
        let font = font_at(height);
        let first = WORDS + LETTERS * height as u32;
        let mut colour = 'f';
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '§' {
                colour = chars.next().filter(char::is_ascii_hexdigit).unwrap_or('f');
                if colour == '8' {
                    colour = '7'; // Dark grey cannot be read on a dark box.
                }
                continue;
            }
            let double = chars.clone().next().filter(|_| font == Font::Small).and_then(|next| Some((pair(c, next)?, letter(next, font).1)));
            if let Some((n, more)) = double {
                chars.next();
                self.letter(DOUBLE + LETTERS * height as u32 + n, letter(c, font).1 + more, colour);
                continue;
            }
            match letter(c, font) {
                (0, wide) => self.go(self.at + wide),
                (n, wide) => self.letter(first + n, wide, colour),
            }
        }
    }

    /// Words whose last letter ends at `x`.
    fn write_to(&mut self, x: i32, height: usize, text: &str) {
        self.write(x + 1 - width(text, font_at(height)), height, text);
    }
}

/// A card of two slots: its box, and beside the picture what matters most of it.
fn draw_card(pen: &mut Pen, line: usize, column: usize, c: &Card) {
    let x = LEFT + 2 * SLOT * column as i32;
    pen.put(x, line, 0, c.tone, c.bar.map_or(0, |full| 1 + (full * 16.0) as u32));
    let at = |of: usize| IN_LINE + 3 * line + of;
    // The room right of the picture.
    let (from, room) = (x + 18, 16);
    let big = c.bar.is_some() && width(&c.value, Font::Big) <= room + 1;
    let (font, height) = if big { (Font::Big, at(0)) } else if line == LINES - 1 { (Font::Small, BUTTON) } else { (Font::Small, at(1)) };
    let value = fit(&c.value, font, room);
    pen.write(from + (room + 1 - width(&value, font)).max(0) / 2, height, &value);
}

/// A button of four slots, with its name beside the picture.
fn draw_wide(pen: &mut Pen, line: usize, column: usize, c: &Card) {
    let x = LEFT + 4 * SLOT * column as i32;
    pen.put(x, line, 3, c.tone, 0);
    pen.write(x + 19, NAMES + line, &fit(&c.name, Font::Small, NAME));
}

/// `letters`: how much of the second line there is room for in the title.
fn draw_row(pen: &mut Pen, line: usize, c: &Card, letters: usize) {
    pen.put(LEFT, line, 1, c.tone, 0);
    let (from, room) = (LEFT + 20, ROOM);
    pen.write(from, IN_LINE + 3 * line + 1, &fit(&c.name, Font::Small, room));
    let mut value = fit(&format!("§7{}", c.value), Font::Small, room);
    if value.chars().count() > letters {
        value = value.chars().take(letters.saturating_sub(2)).collect::<String>().trim_end_matches([' ', '§']).to_string() + "..";
    }
    pen.write(from, IN_LINE + 3 * line + 2, &value);
}

fn title(p: &Panel, page: usize, foot: &[Option<Card>; FOOT]) -> String {
    // The second lines of rows are cut until all of it fits; the mouse shows them whole.
    let tries = [usize::MAX, 40, 32, 26, 22, 18, 14, 10, 6];
    let mut all = tries.iter().map(|letters| write_title(p, page, foot, *letters));
    let first = all.next().unwrap_or_default();
    if fits(&first) {
        return first;
    }
    // Were it still too long, what is lowest on the screen goes, as no screen would open at all.
    all.find(|t| fits(t)).unwrap_or_else(|| write_title(p, page, foot, 0).chars().take(MOST).collect())
}

fn fits(title: &str) -> bool {
    title.chars().count() <= MOST
}

/// Whether nothing of the panel has to be cut.
pub fn whole(p: &Panel) -> bool {
    let shown = if let Body::Scene { words, .. } = &p.body { captions(words).len() <= CAPTIONS } else { true };
    shown && (0..pages(p, per_page(p))).all(|page| fits(&write_title(p, page, &below(p, page, per_page(p)), usize::MAX)))
}

/// The words under an animation, line by line.
fn captions(words: &str) -> Vec<String> {
    wrap(words, ROOM + 41, Font::Small)
}

fn write_title(p: &Panel, page: usize, foot: &[Option<Card>; FOOT], letters: usize) -> String {
    let mut pen = Pen { out: String::new(), at: 8, colour: ' ' };
    pen.go(-OVER.0);
    pen.letter(PANEL, 185, 'f');
    pen.write(5, TITLE, &p.title);
    pen.write_to(170, TITLE, &p.right);
    match &p.body {
        Body::Cards(_) | Body::Text(_) => {
            for (n, head) in p.heads.iter().enumerate().filter(|h| !h.1.is_empty()) {
                pen.write(LEFT + 1 + 2 * SLOT * n as i32, HEAD, head);
            }
        }
        Body::Rows(_) | Body::Wide(_) => pen.write(LEFT + 1, HEAD, &fit(&p.note, Font::Small, 160)),
        Body::Scene { words, .. } => {
            for (n, line) in captions(words).iter().take(CAPTIONS).enumerate() {
                pen.write(LEFT, CAPTION + n, line);
            }
        }
    }
    // Line by line, so that the pen has little way to go.
    for line in 0..LINES {
        if line == LINES - 1 && matches!(p.body, Body::Scene { .. }) {
            // Their names would cover the words above them, so they stand on the buttons.
            for (n, c) in foot.iter().enumerate().filter_map(|(n, c)| Some((n, c.as_ref()?))) {
                let word = c.name.split(' ').next().filter(|w| width(w, Font::Small) <= 17).unwrap_or("");
                draw_card(&mut pen, line, n, &c.clone().value(word));
            }
        } else if line == LINES - 1 {
            foot.iter().enumerate().for_each(|(n, c)| c.iter().for_each(|c| draw_card(&mut pen, line, n, c)));
        } else if let Body::Cards(_) = p.body {
            (0..PER_LINE).for_each(|n| p.cell(line * PER_LINE + n).into_iter().for_each(|c| draw_card(&mut pen, line, n, c)));
        } else if let Body::Wide(_) = p.body {
            (0..2).for_each(|n| p.cell(page * 2 * PAGE + 2 * line + n).into_iter().for_each(|c| draw_wide(&mut pen, line, n, c)));
        } else if let Some(row) = p.cell(page * PAGE + line) {
            draw_row(&mut pen, line, row, letters);
        }
        let tab = if line == LINES - 1 { Some(Tone::Dark) } else { p.tabs.get(line).map(|t| t.tone) };
        if let Some(t) = tab {
            pen.put(LEFT + 8 * SLOT, line, 2, t, 0);
        }
    }
    pen.out
}

/// The title of a chest screen with this many rows, drawn as ours. The slots and what is in them
/// stay the game's.
pub fn box_title(text: &str, rows: u8) -> String {
    let mut pen = Pen { out: String::new(), at: 8, colour: ' ' };
    pen.go(-OVER.0);
    pen.letter(CHESTS + rows.clamp(1, 6) as u32 - 1, 185, 'f');
    pen.write(5, TITLE, &fit(&format!("§6{}", plain(text)), Font::Big, 165));
    pen.out
}

/// Words in the middle of a picture (`wide`), which is behind them. The pen ends as far from its
/// start as `takes` says or the words are wide, so the game puts the middle of both where it
/// wants the words.
fn on_picture(picture: u32, wide: i32, takes: Option<i32>, text: &str) -> String {
    let text = text.lines().next().unwrap_or("");
    let height = if width(text, Font::Big) <= wide - 8 { PLAIN } else { PLAIN_SMALL };
    let font = font_at(height);
    let text = fit(text, font, wide - 8);
    let words = width(&text, font);
    let mut pen = Pen { out: String::new(), at: 0, colour: ' ' };
    let takes = takes.unwrap_or(words);
    pen.go((takes - wide) / 2);
    pen.letter(picture, wide + 1, 'f');
    pen.write((takes - words) / 2, height, &text);
    pen.go(takes);
    pen.out
}

/// Breaks a text into lines that fit, each with the colour it begins with.
fn wrap(text: &str, room: i32, font: Font) -> Vec<String> {
    let mut lines = Vec::new();
    let mut colour = 'f';
    for paragraph in text.lines() {
        let mut line = format!("§{colour}");
        // How wide the line is so far.
        let mut wide = 0;
        let mut empty = true;
        for word in paragraph.split(' ') {
            let more = width(word, font);
            if !empty && wide + space(font) + more > room {
                lines.push(std::mem::replace(&mut line, format!("§{colour}")));
                (wide, empty) = (0, true);
            }
            if !empty {
                line.push(' ');
                wide += space(font);
            }
            if more <= room + 1 {
                line += word;
                wide += more;
            } else {
                let cut = fit(word, font, room);
                line += &cut;
                wide += width(&cut, font);
            }
            empty = false;
            if let Some(c) = word.rfind('§').and_then(|at| word[at..].chars().nth(1)) {
                colour = if c.is_ascii_hexdigit() { c } else { 'f' };
            }
        }
        lines.push(line);
    }
    lines
}

/// A text on a sheet of ours. A heading in fat letters is gold here, for ours have one weight.
/// None: it does not fit, or has letters ours do not have.
pub fn on_sheet(text: &str) -> Option<String> {
    let text = text.replace("§l", "§6").replace(['‘', '’'], "'").replace(['“', '”'], "\"").replace('–', "-").replace('…', "...");
    if plain(&text).chars().any(|c| c != '\n' && c != ' ' && alphabet(Font::Big).1.get((c as usize).wrapping_sub(0x20)).is_none_or(|w| *w == 0)) {
        return None;
    }
    let line = |piece: u32, words: &str| {
        let mut pen = Pen { out: String::new(), at: 0, colour: ' ' };
        pen.letter(SHEET + 2 * piece, SHEET_WIDE + 1, 'f');
        pen.go(SHEET_WIDE);
        pen.letter(SHEET + 2 * piece + 1, SHEET_WIDE + 1, 'f');
        pen.write(MARGIN, PLAIN, words);
        pen.go(2 * SHEET_WIDE);
        pen.out
    };
    let mut lines = vec![line(0, "")];
    lines.extend(wrap(&text, 2 * (SHEET_WIDE - MARGIN), Font::Big).iter().map(|l| line(1, l)));
    lines.push(line(2, ""));
    let all = lines.join("\n");
    (all.chars().count() <= BODY).then_some(all)
}

/// A form with our pictures behind its title, its text and its buttons. What a player fills in
/// stays the game's.
pub fn form(f: &Form) -> Form {
    // Behind the title the game puts a button of its own, which must not be on the banner.
    let title = |t: &mut String| *t = on_picture(BANNER, BANNER_WIDE, Some(BANNER_WIDE + 4), &format!("§6{}", plain(t)));
    let key = |t: &mut String| *t = on_picture(KEY, KEY_WIDE, None, t);
    let sheet = |t: &mut String| {
        if let Some(dressed) = (!t.trim().is_empty()).then(|| on_sheet(t)).flatten() {
            *t = dressed;
        }
    };
    let mut f = f.clone();
    match &mut f {
        Form::Buttons(b) => {
            title(&mut b.title);
            sheet(&mut b.body);
            b.buttons.iter_mut().for_each(key);
        }
        Form::Confirm(c) => {
            title(&mut c.title);
            sheet(&mut c.body);
            key(&mut c.yes);
            key(&mut c.no);
        }
        Form::Input(i) => {
            title(&mut i.title);
            for field in &mut i.fields {
                if let FormField::Label(l) = field {
                    sheet(l);
                }
            }
            key(&mut i.submit);
        }
    }
    f
}

/// A page of text as a form, and what its buttons are.
pub fn text_page(p: &Panel, text: &str) -> (Form, Vec<Press>) {
    let (plain_form, presses) = buttons(p, text, Vec::new(), 0);
    (form(&plain_form), presses)
}

/// A panel in the game's own look: its words, and a button for each thing that can be clicked.
pub fn list_page(p: &Panel, page: usize) -> (Form, Vec<Press>) {
    let text = match &p.body {
        Body::Text(t) | Body::Scene { words: t, .. } => t,
        _ => &p.note,
    };
    let cells = (page * CARDS..(page + 1) * CARDS).filter_map(|n| Some((p.cell(n)?.clone(), Press::Card(n)))).collect();
    buttons(p, text, cells, page)
}

fn buttons(p: &Panel, text: &str, mut all: Vec<(Card, Press)>, page: usize) -> (Form, Vec<Press>) {
    all.extend(below(p, page, CARDS).into_iter().enumerate().filter_map(|(n, c)| Some((c?, Press::Foot(n)))));
    // The golden tab is where the player is.
    all.extend(p.tabs.iter().take(TABS).enumerate().filter(|t| t.1.tone != Tone::Gold).map(|(n, c)| (c.clone(), Press::Tab(n))));
    if all.is_empty() {
        all.push((Card::new("", "Close"), Press::Closed));
    }
    let name = |c: &Card| if c.value.is_empty() { c.name.clone() } else { format!("{}: {}", c.name, c.value) };
    let form = all.iter().fold(Form::menu(&p.title, text), |f, (c, _)| f.button(&name(c).chars().take(MOST).collect::<String>()));
    (form, all.into_iter().map(|b| b.1).collect())
}

/// An item that shows a picture, or nothing but words under the mouse.
fn item(icon: Option<&str>, c: &Card) -> ItemStack {
    if let Some(id) = c.item.as_ref().filter(|_| icon.is_some()) {
        let s = ItemStack::new(id, 1).named(&format!("§f{}", c.name));
        return c.about.iter().fold(s, |s, l| s.lore(l));
    }
    let model = match icon.and_then(|i| i.split_once(':')) {
        Some((plugin, name)) => format!("{plugin}:panel/{name}"),
        None => "flint_panels:blank".into(),
    };
    let s = ItemStack::new("minecraft:paper", 1).named(&format!("§f{}", c.name)).components(&format!("{{\"minecraft:item_model\":\"{model}\"}}"));
    c.about.iter().fold(s, |s, l| s.lore(l))
}

pub fn menu(p: &Panel, page: usize) -> ItemMenu {
    let foot = below(p, page, per_page(p));
    let mut m = ItemMenu::new(&title(p, page, &foot), LINES as u8);
    let mut stage = None;
    // The picture is in a card's first slot; the others only answer to the mouse.
    let mut put = |first: usize, wide: usize, c: &Card| {
        for n in 0..wide {
            m.items.push(MenuItem { slot: (first + n) as u32, item: item((n == 0).then_some(c.icon.as_str()), c) });
        }
    };
    match &p.body {
        Body::Text(_) => {}
        Body::Scene { name, .. } => {
            // One item, drawn as large as the animation. It has nothing to say under the mouse.
            let hidden = format!("{{\"minecraft:item_model\":\"flint_panels:scene/{name}\",\"minecraft:tooltip_display\":{{\"hide_tooltip\":true}}}}");
            stage = Some(MenuItem { slot: STAGE, item: ItemStack::new("minecraft:paper", 1).components(&hidden) });
        }
        Body::Cards(cards) => {
            for (n, c) in cards.iter().enumerate().take(crate::CARDS) {
                if let Some(c) = c {
                    put(n / PER_LINE * 9 + n % PER_LINE * 2, 2, c);
                }
            }
        }
        Body::Wide(cards) => {
            for (n, c) in cards.iter().skip(page * 2 * PAGE).take(2 * PAGE).enumerate() {
                put(n / 2 * 9 + n % 2 * 4, 4, c);
            }
        }
        Body::Rows(rows) => {
            for (n, c) in rows.iter().skip(page * PAGE).take(PAGE).enumerate() {
                let mut c = c.clone();
                if width(&c.value, Font::Small) > ROOM {
                    c.about.insert(0, format!("§7{}", c.value)); // It is cut on the row.
                }
                put(n * 9, 8, &c);
            }
        }
    }
    for (n, c) in foot.iter().enumerate() {
        if let Some(c) = c {
            put((LINES - 1) * 9 + 2 * n, 2, c);
        }
    }
    for (n, c) in p.tabs.iter().take(TABS).enumerate() {
        put(n * 9 + 8, 1, c);
    }
    put(LINES * 9 - 1, 1, &Card::new("flint_panels:close", "Close"));
    if stage.is_some() {
        for i in &mut m.items {
            let had = i.item.components.as_deref().and_then(|c| c.strip_prefix('{')).unwrap_or("}");
            let hide = r#""minecraft:tooltip_display":{"hide_tooltip":true}"#;
            i.item = i.item.clone().components(&format!("{{{hide}{}{had}", if had == "}" { "" } else { "," }));
        }
    }
    m.items.extend(stage);
    m
}

pub enum Click {
    Press(Press),
    /// Go to this page of the list.
    Page(usize),
}

pub fn press(p: &Panel, page: usize, slot: u32) -> Option<Click> {
    let (line, column) = (slot as usize / 9, slot as usize % 9);
    let press = match (line, column) {
        _ if line >= LINES => return None,
        (5, 8) => Press::Closed,
        (_, 8) => p.tabs.get(line).map(|_| Press::Tab(line))?,
        (5, _) => {
            let n = column / 2;
            let per = per_page(p);
            below(p, page, per)[n].as_ref()?;
            match n {
                2 if pages(p, per) > 1 => return Some(Click::Page(page - 1)),
                3 if pages(p, per) > 1 => return Some(Click::Page(page + 1)),
                _ => Press::Foot(n),
            }
        }
        _ => {
            let n = match p.body {
                Body::Rows(_) => page * PAGE + line,
                Body::Wide(_) => 2 * (page * PAGE + line) + column / 4,
                _ => line * PER_LINE + column / 2,
            };
            p.cell(n).map(|_| Press::Card(n))?
        }
    };
    Some(Click::Press(press))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pen_goes_where_it_is_told() {
        let mut pen = Pen { out: String::new(), at: 8, colour: ' ' };
        for x in [100, 3, 3, -4, 170] {
            pen.go(x);
        }
        let moved: i32 = pen.out.chars().map(|c| c as i32 - PENS as i32).sum();
        assert_eq!((8 + moved, pen.at), (170, 170));
    }

    #[test]
    fn long_words_are_cut() {
        assert_eq!(fit("Short", Font::Small, 100), "Short");
        let cut = fit("§aEnvironmentally Aware", Font::Small, 50);
        assert!(cut.starts_with("§aEnv") && cut.ends_with("..") && width(&cut, Font::Small) <= 51, "{cut}");
        assert_eq!(width("東", Font::Big), width("?", Font::Big));
    }

    #[test]
    fn a_full_panel_fits_in_a_title() {
        let mut p = Panel::new("§6SKILLS", Body::Cards(vec![Some(Card::new("a:b", "Mining").value("1000").tone(Tone::Red).bar(0.5)); 19]));
        p.right = "§7Power §f19000".into();
        p.heads = ["§cCOMBAT".into(), String::new(), "§aGATHER".into(), "§9OTHER".into()];
        p.tabs = vec![Card::new("a:b", "Tab"); 5];
        p.foot = vec![Some(Card::new("a:b", "Bars").value("§8Off")); 4];
        assert!(whole(&p));
        let row = Card::new("a:b", "Demolitions Expertise").value("§aa very long line about what it does for you");
        p.body = Body::Rows(vec![row; 5]);
        assert!(!whole(&p) && fits(&title(&p, 0, &below(&p, 0, PAGE))));
    }

    /// Where the pen is after a line, as the game counts it.
    fn end(line: &str) -> i32 {
        let hs = heights();
        plain(line)
            .chars()
            .map(|c| c as u32)
            .map(|c| match c {
                BANNER => BANNER_WIDE + 1,
                KEY => KEY_WIDE + 1,
                c if (SHEET..SHEET + 6).contains(&c) => SHEET_WIDE + 1,
                c if (PENS - 400..=PENS + 400).contains(&c) => c as i32 - PENS as i32,
                c if c >= DOUBLE => {
                    let (h, n) = ((c - DOUBLE) / LETTERS, ((c - DOUBLE) % LETTERS) as usize);
                    let two: String = PAIRS.chars().skip(2 * n).take(2).collect();
                    width(&two, hs[h as usize].0)
                }
                c => {
                    let (h, n) = ((c - WORDS) / LETTERS, (c - WORDS) % LETTERS);
                    letter(char::from_u32(n + 0x20).unwrap(), hs[h as usize].0).1
                }
            })
            .sum()
    }

    #[test]
    fn what_is_behind_words_leaves_the_pen_with_them() {
        for text in ["OK", "§aAccept", "Every word of this is much too long for a button of a dialog"] {
            let shown = on_picture(KEY, KEY_WIDE, None, text);
            assert!(end(&shown) <= KEY_WIDE, "{text}");
        }
        assert_eq!(end(&on_picture(KEY, KEY_WIDE, None, "Save")), width("Save", Font::Big));
        let sheet = on_sheet("§lWhat it adds§r\n- one line that is long enough that it has to be broken into two of them\n\nThe end").unwrap();
        assert!(sheet.lines().all(|l| end(l) == 2 * SHEET_WIDE), "every line is as wide as the sheet");
        assert_eq!(sheet.lines().count(), 2 + 5);
        assert!(on_sheet("東").is_none() && on_sheet(&"word ".repeat(1200)).is_none());
    }

    #[test]
    fn a_text_page_knows_its_buttons() {
        let mut p = Panel::new("T", Body::Text("Words".into()));
        p.foot = vec![None, Some(Card::new("a:b", "Back"))];
        p.tabs = vec![Card::new("a:b", "List")];
        let (form, presses) = text_page(&p, "Words");
        let Form::Buttons(b) = form else { panic!("not a menu") };
        assert_eq!((b.buttons.len(), presses), (2, vec![Press::Foot(1), Press::Tab(0)]));
    }

    #[test]
    fn pairs_are_all_there() {
        assert_eq!(PAIRS.len(), 2 * LETTERS as usize);
        for (n, p) in PAIRS.as_bytes().chunks(2).enumerate() {
            let first = PAIRS.as_bytes().chunks(2).position(|q| p == q).unwrap();
            assert_eq!((pair(p[0].into(), p[1].into()), first <= n), (Some(first as u32), true));
        }
        assert!(pair('~', '~').is_none() && pair('é', 'e').is_none());
        assert!(heights().iter().enumerate().all(|(n, h)| h.0 == font_at(n)));
        let mut pen = Pen { out: String::new(), at: 0, colour: 'f' };
        pen.write(0, HEAD, "the");
        assert_eq!((pen.out.chars().count(), pen.at), (2, width("the", Font::Small)));
    }

    #[test]
    fn letters_stay_below_what_a_font_can_lift() {
        for (_, top) in heights() {
            assert!(ascent(top - ACCENTS) <= CELL);
        }
        assert!(ascent(-OVER.1) <= 256);
    }

    #[test]
    fn slots_are_what_is_drawn_there() {
        let card = |n: usize| Card::new("a:b", &format!("Card {n}"));
        let mut p = Panel::new("T", Body::Rows((0..7).map(card).collect()));
        p.tabs = vec![card(0)];
        p.foot = vec![Some(card(0)), None, Some(card(2))];
        let at = |page, slot| match press(&p, page, slot) {
            Some(Click::Press(p)) => format!("{p:?}"),
            Some(Click::Page(n)) => format!("page {n}"),
            None => "-".into(),
        };
        assert_eq!([0, 7, 8, 17, 36, 45, 47, 49, 51, 53].map(|s| at(0, s)), ["Card(0)", "Card(0)", "Tab(0)", "-", "Card(4)", "Foot(0)", "-", "-", "page 1", "Closed"]);
        assert_eq!([0, 9, 18, 49, 51].map(|s| at(1, s)), ["Card(5)", "Card(6)", "-", "page 0", "-"]);
        p.body = Body::Wide((0..13).map(card).collect());
        let at = |page, slot| match press(&p, page, slot) {
            Some(Click::Press(p)) => format!("{p:?}"),
            Some(Click::Page(n)) => format!("page {n}"),
            None => "-".into(),
        };
        assert_eq!([at(0, 3), at(0, 4), at(0, 9), at(1, 9), at(1, 13), at(0, 51), at(0, 48)], ["Card(0)", "Card(1)", "Card(2)", "Card(12)", "-", "page 1", "-"]);
        assert_eq!(menu(&p, 1).items.iter().filter(|i| i.slot % 9 < 8 && i.slot < 45).count(), 12);
        p.body = Body::Cards(vec![Some(card(0)), None, None, None, Some(card(4))]);
        let at = |slot| matches!(press(&p, 0, slot), Some(Click::Press(Press::Card(4))));
        assert_eq!([1, 2, 9, 10, 11].map(at), [false, false, true, true, false]);
    }
}
