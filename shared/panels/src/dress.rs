//! What is not a panel, in our colours for Java players: a chest screen of any height
//! ([`box_title`]), and forms with something to fill in ([`form`]), which are dialogs of the game's.
//!
//! The game draws the title of a chest screen over the chest's picture and under its items, and
//! a title is text: so the frame is a letter. The pack adds it to the game's own font (a menu's
//! title can name no other) in a part of Unicode that nobody uses, with an alphabet for each height
//! words stand at, and blanks that move the pen both ways. `tools/gen_panels.py` draws them.
//!
//! A title starts 8 pixels from the left and 6 from the top of the screen, and a letter with an
//! ascent of `a` begins `7 - a` below that. A dialog's title, text and buttons are text too, each
//! line of it in the middle of its place, so every line first draws what is behind it.

use crate::plain;
use flint_plugin::FormField;
use flint_plugin::prelude::*;

// The letters are for private use, in the last plane but one.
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
const WORDS: u32 = 0xF1000;
const BIG: &[u8; 224] = include_bytes!("../assets/java/big.bin");
const SMALL: &[u8; 224] = include_bytes!("../assets/java/small.bin");
const LETTERS: u32 = 224;
/// How tall the cell of a letter is, and how far below its top capitals begin.
const CELL: i32 = 24;
const ACCENTS: i32 = 2;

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
/// Words in a dialog, where the game's own letters would be.
const PLAIN: usize = 1;
const PLAIN_SMALL: usize = 2;
const HEIGHTS: [(Font, i32); 3] = [(Font::Big, -4), (Font::Big, 6), (Font::Small, 6)];
/// The rows of the largest chest screen.
const LINES: usize = 6;

/// The font of one of the heights.
fn font_at(height: usize) -> Font {
    HEIGHTS[height].0
}

/// How wide the pictures of a dialog are (half a line's for `SHEET`).
const BANNER_WIDE: i32 = 240;
const KEY_WIDE: i32 = 148;
const SHEET_WIDE: i32 = 145;
/// The words of a dialog's text begin so far from its edge.
const MARGIN: i32 = 7;
/// The most a dialog's text can hold.
const BODY: usize = 4096;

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
    let mut fonts: Vec<String> = (0..LINES as u32).map(|n| bitmap(&format!("chest{}", n + 1), 256, -OVER.1, &[letter(CHESTS + n).to_string()])).collect();
    // `ascent` counts from the top of a chest screen, where a title is 6 lower.
    fonts.push(bitmap("banner", 20, 6 - 6, &[letter(BANNER).to_string()]));
    fonts.push(bitmap("key", 18, 6 - 5, &[letter(KEY).to_string()]));
    let halves: Vec<String> = (0..3).map(|r| (0..2).map(|c| letter(SHEET + 2 * r + c)).collect()).collect();
    fonts.push(bitmap("sheet", 9, 6, &halves));
    for (h, (font, top)) in HEIGHTS.into_iter().enumerate() {
        let (name, widths) = alphabet(font);
        let first = WORDS + LETTERS * h as u32;
        moves.push((first, space(font)));
        let rows: Vec<String> = (0..14).map(|r| (0..16).map(|c| 16 * r + c).map(|n| if widths[n as usize] > 0 { letter(first + n).to_string() } else { "\\u0000".into() }).collect()).collect();
        fonts.push(bitmap(name, CELL, top - ACCENTS, &rows));
    }
    let moves: Vec<String> = moves.iter().map(|(c, by)| format!("\"{}\":{by}", letter(*c))).collect();
    let font = format!("{{\"providers\":[{{\"type\":\"space\",\"advances\":{{{}}}}},{}]}}", moves.join(","), fonts.join(","));
    let mut content = content
        .pictures() // Only then the server says who has the pack.
        .java_file("minecraft/font/include/default.json", font);
    for (name, png) in [
        ("chest1", include_bytes!("../assets/java/chest1.png") as &[u8]),
        ("chest2", include_bytes!("../assets/java/chest2.png")),
        ("chest3", include_bytes!("../assets/java/chest3.png")),
        ("chest4", include_bytes!("../assets/java/chest4.png")),
        ("chest5", include_bytes!("../assets/java/chest5.png")),
        ("chest6", include_bytes!("../assets/java/chest6.png")),
        ("banner", include_bytes!("../assets/java/banner.png")),
        ("key", include_bytes!("../assets/java/key.png")),
        ("sheet", include_bytes!("../assets/java/sheet.png")),
        ("big", include_bytes!("../assets/java/big.png")),
        ("small", include_bytes!("../assets/java/small.png")),
    ] {
        content = content.java_file(&format!("flint_panels/textures/font/{name}.png"), png);
    }
    content
}

fn pen_letter(by: i32) -> u32 {
    PENS.saturating_add_signed(by)
}

fn alphabet(f: Font) -> (&'static str, &'static [u8; 224]) {
    match f {
        Font::Big => ("big", BIG),
        Font::Small => ("small", SMALL),
    }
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
            match letter(c, font) {
                (0, wide) => self.go(self.at + wide),
                (n, wide) => self.letter(first + n, wide, colour),
            }
        }
    }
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
