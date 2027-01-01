//! A screen for Java players, drawn with letters: a dialog of the game whose text is the picture
//! behind it, the boxes and the words, each a letter of a font of ours. A letter that shows
//! nothing moves the pen, so everything can stand anywhere; what can be clicked is a stretch of
//! such letters. Lines are 9 high, and what begins between two of them has a letter that hangs
//! lower. Items lie over it on a board (`ItemBoard`).
//!
//! What is where comes from [`crate::layout`].

use crate::layout::{self, HIGH, WIDE};
use crate::look::{CLOSE, Ink, Look};
use crate::sheet::{Hit, Sheet, Spot};
use crate::{Card, Tone, plain};
use flint_plugin::prelude::*;

/// How a place looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Card,
    Row,
    Tab,
    Foot,
    /// A row of the list that moves (Bedrock).
    Listed,
    /// Only a picture.
    Slot,
    Large,
    /// A line in a table of contents.
    Entry,
    /// A small button with a word on it.
    Chip,
    /// A word that can be clicked.
    Link,
    /// What was searched for.
    Field,
    /// A lesson on the blackboard.
    Line,
    /// A stone.
    Plate,
    Icon,
    Name,
    Small,
    Middle,
}

pub struct Place {
    pub style: Style,
    /// Left, top, width and height.
    pub at: [i32; 4],
    /// Its number on the board of items, or -1.
    pub item: i32,
}

/// A kind of screen.
pub struct Kind {
    /// Six letters: Bedrock knows it by them.
    pub name: &'static str,
    pub back: &'static str,
    pub title: [i32; 2],
    /// Whether the title has its middle there.
    pub middle: bool,
    pub right: Option<[i32; 2]>,
    pub note: Option<[i32; 2]>,
    /// Words to read: left, top, how wide, and how many lines.
    pub text: Option<[i32; 4]>,
    pub places: &'static [Place],
}

const KINDS: [&Kind; 8] = [&layout::CARDS, &layout::ROWS, &layout::TEXT, &layout::ASK, &layout::LESSON, &layout::SPREAD, &layout::PAGES, &layout::STONES];
const LINE: i32 = 9;
/// So much more is free on each side of a line: the pen may go a little past the end on its way,
/// and the game would break the line there.
const SPARE: i32 = 8;
/// How wide an icon is, with the empty column after it. (`tools/icon_edges.py` sees to it that all are.)
const ICON: i32 = 17;

impl Style {
    /// Its box in a look's files.
    fn sheet(self) -> Option<&'static str> {
        Some(match self {
            Style::Card => "card",
            Style::Row => "row",
            Style::Tab => "tab",
            Style::Foot => "foot",
            Style::Chip => "chip",
            Style::Line => "line",
            Style::Plate => "plate",
            _ => return None,
        })
    }

    /// Where its picture begins. (`item_at` in `tools/panel_layout.py`.)
    fn picture(self, [x, y, w, h]: [i32; 4]) -> Option<[i32; 2]> {
        match self {
            Style::Card | Style::Row | Style::Foot | Style::Entry => Some([x + 2, y + (h - 16) / 2]),
            Style::Tab | Style::Slot | Style::Icon | Style::Large => Some([x + (w - 15) / 2, y + (h - 16) / 2]),
            _ => None,
        }
    }
}

/// How far below the top of a line something begins, for every screen there is.
fn heights(of: impl Fn(&Place) -> Option<i32>) -> Vec<i32> {
    let mut all: Vec<i32> = KINDS.iter().flat_map(|k| k.places).filter_map(of).map(|y| y.rem_euclid(LINE)).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Letters that move the pen by 1, 2, 4 and so on, to the right and to the left.
fn pens() -> String {
    let moves: Vec<String> = (0..10).flat_map(|n| [(0xF000 + n, 1 << n), (0xF010 + n, -(1 << n))]).map(|(c, by): (u32, i32)| format!("\"{}\":{by}", char::from_u32(c).unwrap_or(' '))).collect();
    moves.join(",")
}

fn pen(by: i32) -> String {
    pen_then(by, "")
}

/// Moves the pen, and then these letters.
fn pen_then(by: i32, letters: &str) -> String {
    let first = if by > 0 { 0xF000 } else { 0xF010 };
    // (A letter that moves the pen takes three bytes.)
    let mut out = String::with_capacity(3 * by.unsigned_abs().count_ones() as usize + letters.len());
    out.extend((0..10).filter(|n| by.unsigned_abs() >> n & 1 == 1).filter_map(|n| char::from_u32(first + n)));
    out.push_str(letters);
    out
}

/// The files all plugins bring: the words at each height, and the boards of items.
pub fn files(content: Content, look: &Look) -> Content {
    let space = |wide: i32| format!(r#"{{"type":"space","advances":{{" ":{wide},{}}}}}"#, pens());
    let rows = |from: u32, to: u32, has: &dyn Fn(u32) -> bool| {
        let row = |r: u32| (0..16).map(|c| 16 * r + c).map(|n| if has(n) { escaped(n) } else { "\\u0000".into() }).collect::<String>();
        (from..to).map(|r| format!("\"{}\"", row(r))).collect::<Vec<_>>().join(",")
    };
    let mut content = content.java_file("flint_panels/textures/font/letters.png", include_bytes!("../assets/java/big.png") as &[u8]).java_file(
        "flint_panels/textures/font/small_letters.png",
        include_bytes!("../assets/java/small.png") as &[u8],
    );
    content = content.java_file("flint_panels/textures/font/clear.png", include_bytes!("../assets/java/clear.png") as &[u8]);
    // The game's own letters, and ours for those of other languages.
    let game = rows(0, 16, &|n| (0x21..0x7F).contains(&n));
    let more = rows(2, 16, &|n| n > 0xA0 && BIG[n as usize - 0x20] > 0);
    let small = rows(2, 16, &|n| n > 0x20 && SMALL[n as usize - 0x20] > 0);
    let clear = format!(r#"{{"type":"bitmap","file":"flint_panels:font/clear.png","height":{LINE},"ascent":7,"chars":["{CLEAR}"]}}"#);
    for below in 0..LINE {
        let big = format!(
            r#"{{"providers":[{},{clear},{{"type":"bitmap","file":"minecraft:font/ascii.png","height":8,"ascent":{},"chars":[{game}]}},{{"type":"bitmap","file":"flint_panels:font/letters.png","height":24,"ascent":{},"chars":[{more}]}}]}}"#,
            space(4),
            7 - below,
            9 - below
        );
        let small = format!(r#"{{"providers":[{},{{"type":"bitmap","file":"flint_panels:font/small_letters.png","height":24,"ascent":{},"chars":[{small}]}}]}}"#, space(3), 9 - below);
        content = content.java_file(&format!("flint_panels/font/t{below}.json"), big).java_file(&format!("flint_panels/font/s{below}.json"), small);
    }
    let content = self::look(content, look);
    let board = |name: &str, places: &[[i32; 3]]| places.iter().fold(ItemBoard::new(name, (WIDE + 2 * SPARE) as u32, HIGH as u32), |b, [x, y, size]| b.place(x + SPARE, *y, *size as f32));
    let content = content.item_board(board("panel_grid", &layout::GRID));
    if look.name != "book" {
        return content;
    }
    content.item_board(board("panel_spread", &layout::ON_SPREAD)).item_board(board("panel_pages", &layout::ON_PAGES))
}

/// The files of a look.
pub fn look(content: Content, look: &Look) -> Content {
    let of = |sheet: &str| match sheet {
        "gem" => heights(|p| (p.style == Style::Plate).then_some(p.at[1] + GEM[1])),
        "dot" => (0..LINE).collect(),
        _ => heights(|p| (p.style.sheet() == Some(sheet)).then_some(p.at[1])),
    };
    look.java(content, &format!(r#"{{"type":"space","advances":{{{}}}}}"#, pens()), of)
}

fn escaped(n: u32) -> String {
    match char::from_u32(n) {
        Some('"') => "\\\"".into(),
        Some('\\') => "\\\\".into(),
        c => c.unwrap_or(' ').to_string(),
    }
}

/// An icon is a letter for each height it is shown at.
pub fn icon(content: Content, plugin: &str, name: &str, png: &[u8]) -> Content {
    let at = heights(|p| Some(p.style.picture(p.at)?[1]));
    let letters: Vec<String> = at
        .iter()
        .map(|below| format!(r#"{{"type":"bitmap","file":"{plugin}:panel/{name}.png","height":16,"ascent":{},"chars":["{}"]}}"#, 7 - below, char::from_u32(0xE000 + *below as u32).unwrap_or(' ')))
        .collect();
    content
        .java_file(&format!("{plugin}/textures/panel/{name}.png"), png)
        .java_file(&format!("{plugin}/font/panel/{name}.json"), format!(r#"{{"providers":[{{"type":"space","advances":{{{}}}}},{}]}}"#, pens(), letters.join(",")))
}

const BIG: &[u8; 224] = include_bytes!("../assets/java/big.bin");
const SMALL: &[u8; 224] = include_bytes!("../assets/java/small.bin");
/// How wide the game's own letters are, from the space on.
const GAME: [u8; 95] = [
    3, 1, 3, 5, 5, 5, 5, 1, 3, 3, 3, 5, 1, 5, 1, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 1, 1, 4, 5, 4, 5, 6, 5, 5, 5, 5, 5, 5, 5, 5, 3, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 3, 5, 3, 5, 5, 2, 5, 5, 5,
    5, 5, 4, 5, 5, 1, 5, 4, 2, 5, 5, 5, 5, 5, 5, 5, 3, 5, 5, 5, 5, 5, 5, 3, 1, 3, 6,
];

/// The letter as it is written, and how far it moves the pen. What we do not have is a question
/// mark.
fn letter(c: char, small: bool) -> (char, i32) {
    let c = match c {
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        '–' | '—' => '-',
        '\u{a0}' => ' ',
        c => c,
    };
    let n = (c as usize).wrapping_sub(0x20);
    let wide = if small || n >= 0x80 { if small { SMALL } else { BIG }.get(n).copied().filter(|w| *w > 0) } else { GAME.get(n).copied() };
    match wide {
        _ if c == ' ' => (c, if small { 3 } else { 4 }),
        Some(w) => (c, i32::from(w) + 1),
        None => letter('?', small),
    }
}

fn width(text: &str, small: bool) -> i32 {
    let (mut wide, mut chars) = (-1, text.chars());
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            wide += letter(c, small).1;
        }
    }
    wide
}

/// The text, cut where it gets wider than there is room.
fn fit(text: &str, small: bool, room: i32) -> String {
    if width(text, small) <= room {
        return text.into();
    }
    let (mut out, mut left) = (String::new(), room - width("..", small));
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            out.push(c);
            out.extend(chars.next());
            continue;
        }
        left -= letter(c, small).1;
        if left < 0 {
            break;
        }
        out.push(c);
    }
    out.trim_end().to_string() + ".."
}

/// Breaks a text into lines that fit, each with the colour it begins with.
pub fn wrap(text: &str, room: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut colour = 'r';
    for paragraph in text.lines() {
        let (mut line, mut wide, mut empty) = (format!("§{colour}"), 0, true);
        for word in paragraph.split(' ') {
            let takes = width(word, false);
            let more = takes + 1;
            if !empty && wide + 4 + more > room {
                lines.push(std::mem::replace(&mut line, format!("§{colour}")));
                (wide, empty) = (0, true);
            }
            if !empty {
                line.push(' ');
                wide += 4;
            }
            if takes <= room {
                line += word;
            } else {
                line += &fit(word, false, room);
            }
            wide += more;
            empty = false;
            if let Some(c) = word.rfind('§').and_then(|at| word[at..].chars().nth(1)).filter(|c| c.is_ascii_hexdigit() || *c == 'r') {
                colour = c;
            }
        }
        lines.push(line);
    }
    lines
}

/// Where the coloured stone is on its plate.
const GEM: [i32; 2] = [5, 6];

struct Canvas<'a> {
    look: &'a Look,
    lines: Vec<Vec<DrawnPiece>>,
    /// Where the pen is on each line.
    at: Vec<i32>,
    /// What can be clicked or has something to say: its place, the button and the words.
    hits: Vec<([i32; 4], Option<u32>, String)>,
    items: Vec<String>,
    /// What `big` said of a kind of place with so much room.
    large: Vec<(Style, i32, bool)>,
}

fn hex(c: &str) -> String {
    ["#", c].concat()
}

/// A piece with the texts it is given. (`DrawnPiece::font` and its like copy theirs, and a screen has some
/// hundred pieces.)
fn piece(text: String, font: String, colour: Option<String>) -> DrawnPiece {
    DrawnPiece { text, font: Some(font), color: colour, button: None, hint: None }
}

/// The font of words that begin so far below the top of a line.
fn letters(small: bool, below: i32) -> String {
    let mut font = String::from(if small { "flint_panels:s" } else { "flint_panels:t" });
    font.push(char::from(b'0' + below as u8));
    font
}

/// A letter that nobody sees, a little wider than the screen. The game looks for what is under the
/// mouse only between the first and the last letter with a picture in a line, so each line has one.
pub const CLEAR: char = '\u{E0FF}';

impl Canvas<'_> {
    /// Writes letters that begin at `x` and move the pen by `wide`.
    fn put(&mut self, line: usize, x: i32, font: String, colour: &str, letters: &str, wide: i32) {
        let by = x - self.at[line];
        self.lines[line].push(piece(pen_then(by, letters), font, Some(hex(colour))));
        self.at[line] = x + wide;
    }

    fn line_of(&self, y: i32) -> (usize, i32) {
        let line = (y / LINE).clamp(0, self.lines.len() as i32 - 1);
        (line as usize, y - LINE * line)
    }

    fn back(&mut self, kind: &str) {
        for (c, wide) in self.look.whole(kind) {
            let font = self.look.font();
            let x = self.at[0];
            // (The halves are 168 wide, and the letter moves the pen one further than what is painted.)
            self.put(0, if x == 0 { 0 } else { WIDE / 2 }, font, "ffffff", &char::from_u32(c).unwrap_or(' ').to_string(), wide);
        }
    }

    /// `wide`: of the picture.
    fn sheet(&mut self, sheet: &str, tone: usize, [x, y]: [i32; 2], wide: i32) {
        let (line, below) = self.line_of(y);
        let Some(c) = self.look.letter(sheet, tone, below).and_then(char::from_u32) else { return };
        self.put(line, x, self.look.font(), "ffffff", &c.to_string(), wide + 1);
    }

    fn icon(&mut self, id: &str, [x, y]: [i32; 2]) {
        let Some((plugin, name)) = id.split_once(':') else { return };
        let (line, below) = self.line_of(y);
        let c = char::from_u32(0xE000 + below as u32).unwrap_or(' ').to_string();
        self.put(line, x, [plugin, ":panel/", name].concat(), "ffffff", &c, ICON);
    }

    fn write(&mut self, [x, y]: [i32; 2], text: &str, small: bool, ink: Ink) {
        let (line, below) = self.line_of(y);
        let font = letters(small, below);
        let mut x = x;
        for (words, colour) in self.look.pieces(text, ink) {
            let (mut out, mut wide) = (String::new(), 0);
            for (c, w) in words.chars().map(|c| letter(c, small)) {
                out.push(c);
                wide += w;
            }
            self.put(line, x, font.clone(), colour, &out, wide);
            x += wide;
        }
    }

    fn bar(&mut self, [x, y]: [i32; 2], room: i32, full: f32, tone: Tone) {
        // Thin letters beside each other: a line of the game's, below a word.
        let colour = match tone {
            Tone::Red => "ff8f7a",
            Tone::Green => "9ff07a",
            Tone::Blue => "8fd0ff",
            _ => "ffd75a",
        };
        let (line, below) = self.line_of(y);
        let font = letters(true, below);
        // (`_` of the small letters is 3 wide; the pen goes one back after each.)
        let (_, wide) = letter('-', true);
        let step = wide - 1;
        let all = room / step;
        let on = (all as f32 * full).round() as i32;
        for (from, to, c) in [(0, on, colour), (on, all, "3a3a3a")] {
            if to > from {
                self.put(line, x + from * step, font.clone(), c, &format!("-{}", pen(-1)).repeat((to - from) as usize), (to - from) * step);
            }
        }
    }
}

/// The number of a tone among six.
fn tone(t: Tone) -> usize {
    crate::TONES.iter().position(|x| x.0 == t).unwrap_or(0)
}

/// Words of a place: in the game's letters if all of its kind fit so, else in small ones.
fn big(sheet: &Sheet, style: Style, room: i32) -> bool {
    sheet.spots.iter().zip(sheet.kind.places).filter(|(_, p)| p.style == style).filter_map(|(s, _)| s.as_ref()).all(|s| width(&s.card.name, false) <= room)
}

/// What is said of it when it is pointed at.
fn hint(c: &Card, cut: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    if cut || !c.about.is_empty() {
        lines.push(format!("§f{}", c.name));
    }
    if cut {
        let value = plain(&c.value);
        if !value.is_empty() && !c.about.iter().any(|a| plain(a).contains(&value)) {
            lines.push(format!("§7{}", c.value));
        }
    }
    lines.extend(c.about.iter().cloned());
    crate::clip(&lines.join("\n"), crate::LINE)
}

impl Canvas<'_> {
    /// `big`, asked once for all places that are alike.
    fn large(&mut self, sheet: &Sheet, style: Style, room: i32) -> bool {
        if let Some(known) = self.large.iter().find(|l| (l.0, l.1) == (style, room)) {
            return known.2;
        }
        let large = big(sheet, style, room);
        self.large.push((style, room, large));
        large
    }

    fn place(&mut self, sheet: &Sheet, p: &Place, spot: &Spot, row: usize, button: Option<u32>) {
        let c = &spot.card;
        let [x, y, w, h] = p.at;
        if let Some(name) = p.style.sheet() {
            self.sheet(name, tone(c.tone), [x, y], w);
        }
        let mut cut = false;
        // The picture: an item on the board, or an icon.
        let mut pictured = false;
        if let Some(at) = p.style.picture(p.at) {
            if let (Some(id), true) = (&c.item, p.item >= 0) {
                self.items[p.item as usize] = id.clone();
                pictured = true;
            } else if !c.icon.is_empty() {
                self.icon(&c.icon, at);
                pictured = true;
            }
        }
        // Cuts words that are too wide, and remembers it.
        let mut fitted = |t: &str, small: bool, room: i32| {
            let out = fit(t, small, room);
            cut |= out != t;
            out
        };
        match p.style {
            Style::Card | Style::Row | Style::Foot | Style::Listed => {
                // (A long name gets closer to its picture.)
                let foot = p.style == Style::Foot && !c.value.is_empty();
                let near = pictured
                    && if foot {
                        width(&format!("{}: {}", c.name, c.value), true) > w - 22 && width(&c.name, true) + 3 + width(&c.value, true) <= w - 20
                    } else {
                        (c.value.is_empty() || c.bar.is_some()) && (w - 21..=w - 20).contains(&width(&c.name, true))
                    };
                let room = w - if near { 20 } else if pictured { 22 } else { 6 };
                let left = x + w - room - if near { 1 } else { 2 };
                let large = self.large(sheet, p.style, room);
                let name = fitted(&c.name, !large, room);
                if let Some(full) = c.bar {
                    let value = fitted(&c.value, true, room / 2 - 2);
                    let small = width(&c.name, true) + 4 + width(&value, true) > room;
                    self.write([left, y + 3], &fit(&c.name, true, room - if small { 0 } else { width(&value, true) + 4 }), true, Ink::OnBox);
                    self.write([x + w - 3 - width(&value, true), if small { y + 9 } else { y + 3 }], &value, true, Ink::QuietOnBox);
                    self.bar([left, y + 13], room - 1, full, c.tone);
                } else if c.value.is_empty() || p.style == Style::Foot {
                    let mut words = name;
                    if near && foot {
                        self.write([left, y + h / 2 - 3], &c.name, true, Ink::OnBox);
                        self.write([x + w - 1 - width(&c.value, true), y + h / 2 - 3], &c.value, true, Ink::OnBox);
                    } else if !c.value.is_empty() {
                        let all = format!("{}: {}", c.name, c.value);
                        words = fitted(&all, !(large && width(&all, false) <= room), room);
                        let small = !(large && width(&all, false) <= room);
                        self.write([left, y + h / 2 - if small { 3 } else { 4 }], &words, small, Ink::OnBox);
                    } else {
                        self.write([left, y + h / 2 - if large { 4 } else { 3 }], &words, !large, Ink::OnBox);
                    }
                } else {
                    self.write([left, y + if large { 2 } else { 4 }], &name, !large, Ink::OnBox);
                    let value = fitted(&c.value, true, room);
                    self.write([left, y + 11], &value, true, Ink::QuietOnBox);
                }
            }
            Style::Tab | Style::Slot | Style::Large | Style::Icon => cut = !c.name.is_empty(),
            Style::Entry => {
                let told = fitted(&c.value, true, w / 3);
                let value = width(&told, true);
                let room = w - 24 - value;
                let large = self.large(sheet, p.style, room);
                self.write([x + 20, y + if large { 5 } else { 6 }], &fitted(&c.name, !large, room), !large, Ink::Words);
                self.write([x + w - value, y + 7], &told, true, Ink::Quiet);
            }
            Style::Chip | Style::Middle | Style::Link => {
                let ink = match p.style {
                    Style::Chip => Ink::OnBox,
                    Style::Link if c.tone == Tone::Gold || (spot.hit.is_some() && c.tone != Tone::Dark) => Ink::Title,
                    Style::Link => Ink::Quiet,
                    _ => Ink::Words,
                };
                let small = width(&c.name, false) > w - 4;
                let words = fitted(&c.name, small, w - 2);
                self.write([x + (w - width(&words, small)) / 2, y + h / 2 - if small { 3 } else { 4 }], &words, small, ink);
            }
            Style::Field => self.write([x + 13, y + 3], &fitted(&c.name, false, w - 18), false, if c.value.is_empty() { Ink::Quiet } else { Ink::Words }),
            Style::Line => {
                let ink = if c.tone == Tone::Gold { Ink::Title } else { Ink::Words };
                let small = width(&c.name, false) > w - 8;
                self.write([x + 5, y + 5], &fitted(&c.name, small, w - 8), small, ink);
            }
            Style::Plate => {
                self.sheet("gem", row, [x + GEM[0], y + GEM[1]], 11);
                self.write([x + 21, y + 4], &fitted(&c.name, false, w - 44), false, Ink::OnBox);
                self.write([x + 21, y + 15], &fitted(&c.value, true, w - 44), true, Ink::QuietOnBox);
            }
            Style::Name => {
                let small = width(&c.name, false) > w;
                self.write([x, y], &fitted(&c.name, small, w), small, Ink::Words);
            }
            Style::Small => self.write([x, y], &fitted(&c.name, true, w), true, Ink::Quiet),
        }
        let told = hint(c, cut);
        if button.is_some() || !told.is_empty() {
            self.hits.push((p.at, button, told));
        }
    }

    /// The areas, behind all else on their lines.
    fn finish(mut self) -> (Vec<Vec<DrawnPiece>>, Vec<String>) {
        let font = "flint_panels:t0";
        let mut clear = vec![false; self.lines.len()];
        for ([x, y, w, h], button, told) in std::mem::take(&mut self.hits) {
            // The lines whose middle is in it.
            let last = self.lines.len() as i32 - 1;
            for line in ((y + LINE / 2) / LINE).clamp(0, last)..=((y + h - 1 - LINE / 2) / LINE).clamp(0, last) {
                let line = line as usize;
                if !std::mem::replace(&mut clear[line], true) {
                    self.put(line, 0, font.into(), "ffffff", &CLEAR.to_string(), 1);
                }
                let by = x - self.at[line];
                if by != 0 {
                    self.lines[line].push(piece(pen(by), font.into(), None));
                }
                let mut area = piece(pen(w), font.into(), None);
                area.button = button;
                area.hint = (!told.is_empty()).then(|| told.clone());
                self.lines[line].push(area);
                self.at[line] = x + w;
            }
        }
        for (line, at) in self.lines.iter_mut().zip(&self.at) {
            line.push(piece(pen(WIDE - at), font.into(), None));
        }
        (self.lines, self.items)
    }
}

/// The form with the screen drawn, and what its buttons do. `plugin` has the boards.
pub fn draw(sheet: &Sheet, plugin: &str) -> (Form, Vec<Hit>) {
    let look = sheet.look;
    let kind = sheet.kind;
    let count = (HIGH / LINE) as usize;
    let places = kind.places.iter().map(|p| p.item + 1).max().unwrap_or(0) as usize;
    let mut c = Canvas { look, lines: vec![Vec::new(); count], at: vec![0; count], hits: Vec::new(), items: vec![String::new(); places], large: Vec::new() };
    c.back(kind.back);
    let title = |c: &mut Canvas, room: i32| {
        let words = fit(&sheet.title, false, room);
        let [x, y] = kind.title;
        c.write([if kind.middle { x - width(&words, false) / 2 } else { x }, y], &words, false, Ink::Title);
    };
    match kind.right.filter(|_| !sheet.right.is_empty()) {
        Some([end, y]) => {
            let small = kind.back != "back";
            let room = end - kind.title[0];
            let right = fit(&sheet.right, small, room / 2);
            title(&mut c, room - width(&right, small) - 6);
            c.write([end - width(&right, small), y + if small { 1 } else { 0 }], &right, small, look.beside_title());
        }
        None => title(&mut c, kind.right.map_or(110, |r| r[0] - kind.title[0])),
    }
    if let Some(at) = kind.note {
        c.write(at, &fit(&sheet.note, true, if kind.back == "back" { 290 } else { 136 }), true, Ink::Quiet);
    }
    if let Some([x, y, ..]) = kind.text {
        for (n, line) in sheet.lines.iter().enumerate() {
            c.write([x, y + LINE * n as i32], line, false, Ink::Words);
        }
    }
    let (mut names, mut hits) = (Vec::new(), Vec::new());
    for (n, (spot, p)) in sheet.spots.iter().zip(kind.places).enumerate() {
        let Some(spot) = spot else { continue };
        let button = spot.hit.map(|hit| {
            let name = if spot.card.value.is_empty() { spot.card.name.clone() } else { format!("{}: {}", spot.card.name, spot.card.value) };
            names.push(crate::clip(&name, crate::LINE));
            hits.push(hit);
            hits.len() as u32 - 1
        });
        c.place(sheet, p, spot, n % 6, button);
    }
    for (colour, [x, y]) in &sheet.dots {
        c.sheet("dot", *colour, [layout::DIAL[0] + x - 4, layout::DIAL[1] + y - 4], 9);
    }
    let (lines, items) = c.finish();
    let mut drawn = DrawnText::new((WIDE + 2 * SPARE) as u32);
    let last = lines.len() - 1;
    for (n, line) in lines.into_iter().enumerate() {
        drawn.pieces.extend(line);
        if n < last {
            drawn = drawn.line();
        }
    }
    // (The server takes 65536 letters. Only words far longer than any here come near that.)
    let most = if drawn.pieces.iter().map(|p| p.text.len() + p.hint.as_ref().map_or(0, String::len)).sum::<usize>() > 60_000 { 60 } else { crate::LINE };
    for hint in drawn.pieces.iter_mut().filter_map(|p| p.hint.as_mut()) {
        *hint = crate::clip(hint, most);
    }
    drawn = drawn.close(84, close(look));
    if let Some(scene) = &sheet.scene {
        drawn = drawn.model(&format!("flint_panels:scene/{scene}"));
    } else if items.iter().any(|i| !i.is_empty()) {
        let board = match kind.name {
            "spread" => "panel_spread",
            "pages_" => "panel_pages",
            _ => "panel_grid",
        };
        drawn = drawn.items(&format!("{plugin}:{board}"), items);
    }
    let mut form = names.iter().fold(Form::menu(&plain(&sheet.title), &sheet.said()), |f, n| f.button(n));
    if hits.is_empty() {
        form = form.button("Close");
        hits.push(Hit::Press(crate::Press::Closed));
    }
    (form.drawn(drawn), hits)
}

/// The button below that leaves the screen: a word in the middle of its box.
fn close(look: &Look) -> Vec<DrawnPiece> {
    let (words, wide) = ("Close", 84);
    let takes = width(words, false) + 1;
    let from = -(wide - takes) / 2;
    let face = char::from_u32(CLOSE).unwrap_or(' ');
    vec![
        DrawnPiece::new(&format!("{}{face}{}", pen(from), pen(-(from + wide + 1)))).font(&look.font()),
        DrawnPiece::new(words).font("flint_panels:t0").color(&hex(look.inks[Ink::OnBox as usize])),
    ]
}

/// How far a letter moves the pen, for the tests.
#[cfg(test)]
pub fn letter_wide(c: char, small: bool) -> i32 {
    letter(c, small).1
}

/// The same for a picture of a look.
#[cfg(test)]
pub fn wide_of(look: &Look, c: char) -> i32 {
    look.wide(c as u32)
}
