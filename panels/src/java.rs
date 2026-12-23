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

use crate::{Body, Card, FOOT, Panel, Press, TABS, Tone};
use flint_plugin::prelude::*;

/// The letters: private use, the last plane but one.
const PANEL: u32 = 0xF0000;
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

fn heights() -> Vec<(Font, i32)> {
    let mut all = vec![(Font::Big, -4), (Font::Small, 9)];
    for line in 0..LINES as i32 {
        let top = TOP + SLOT * line;
        all.extend([(Font::Big, top + 3), (Font::Small, top + 2), (Font::Small, top + 9)]);
    }
    all.push((Font::Small, TOP + SLOT * (LINES as i32 - 1) + 6));
    all
}

/// The boxes: their sheet's name, how wide they are, and how many of each tone there are (a card
/// without a bar and with one of 0 to 16 pixels).
const SHEETS: [(&str, i32, u32); 3] = [("card", 35, 18), ("row", 143, 1), ("tab", 17, 1)];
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
        ("card", include_bytes!("../assets/java/card.png")),
        ("row", include_bytes!("../assets/java/row.png")),
        ("tab", include_bytes!("../assets/java/tab.png")),
        ("big", include_bytes!("../assets/java/big.png")),
        ("small", include_bytes!("../assets/java/small.png")),
        ("pairs", include_bytes!("../assets/java/pairs.png")),
    ] {
        content = content.java_file(&format!("flint_panels/textures/font/{name}.png"), png);
    }
    icon(content, "flint_panels", "close", include_bytes!("../assets/bedrock/close.png"))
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

/// Which pair of the small alphabet two letters are.
fn pair(a: char, b: char) -> Option<u32> {
    PAIRS.as_bytes().chunks(2).position(|p| p[0] as char == a && p[1] as char == b).map(|n| n as u32)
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
    crate::plain(text).chars().map(|c| letter(c, f).1).sum()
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
        let font = heights()[height].0;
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
        self.write(x + 1 - width(text, heights()[height].0), height, text);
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

fn pages(p: &Panel) -> usize {
    match &p.body {
        Body::Cards(_) => 1,
        Body::Rows(r) => r.len().div_ceil(PAGE).max(1),
    }
}

/// The buttons below, with those that turn the pages of a long list.
fn below(p: &Panel, page: usize) -> [Option<Card>; FOOT] {
    let mut foot: [Option<Card>; FOOT] = std::array::from_fn(|n| p.foot.get(n).cloned().flatten());
    let of = pages(p);
    if of > 1 {
        for (n, sign, name, there) in [(2, "§f<", "Previous page", page > 0), (3, "§f>", "Next page", page + 1 < of)] {
            foot[n] = there.then(|| Card::new("", name).value(sign).about(&format!("§7Page {} of {of}", page + 1)));
        }
    }
    foot
}

fn title(p: &Panel, page: usize, foot: &[Option<Card>; FOOT]) -> String {
    // The second lines of rows are cut until all of it fits; the mouse shows them whole.
    let tries = [usize::MAX, 40, 32, 26, 22, 18, 14, 10, 6];
    let mut all = tries.iter().map(|letters| write_title(p, page, foot, *letters));
    let first = all.next().unwrap_or_default();
    if fits(&first) { first } else { all.find(|t| fits(t)).unwrap_or(first) }
}

fn fits(title: &str) -> bool {
    title.chars().count() <= MOST
}

/// Whether nothing of the panel has to be cut.
pub fn whole(p: &Panel) -> bool {
    (0..pages(p)).all(|page| fits(&write_title(p, page, &below(p, page), usize::MAX)))
}

fn write_title(p: &Panel, page: usize, foot: &[Option<Card>; FOOT], letters: usize) -> String {
    let mut pen = Pen { out: String::new(), at: 8, colour: ' ' };
    pen.go(-OVER.0);
    pen.letter(PANEL, 185, 'f');
    pen.write(5, TITLE, &p.title);
    pen.write_to(170, TITLE, &p.right);
    match &p.body {
        Body::Cards(_) => {
            for (n, head) in p.heads.iter().enumerate().filter(|h| !h.1.is_empty()) {
                pen.write(LEFT + 1 + 2 * SLOT * n as i32, HEAD, head);
            }
        }
        Body::Rows(_) => pen.write(LEFT + 1, HEAD, &fit(&p.note, Font::Small, 160)),
    }
    // Line by line, so that the pen has little way to go.
    for line in 0..LINES {
        if line == LINES - 1 {
            foot.iter().enumerate().for_each(|(n, c)| c.iter().for_each(|c| draw_card(&mut pen, line, n, c)));
        } else if let Body::Cards(_) = p.body {
            (0..PER_LINE).for_each(|n| p.cell(line * PER_LINE + n).into_iter().for_each(|c| draw_card(&mut pen, line, n, c)));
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

/// An item that shows a picture, or nothing but words under the mouse.
fn item(icon: Option<&str>, c: &Card) -> ItemStack {
    let model = match icon.and_then(|i| i.split_once(':')) {
        Some((plugin, name)) => format!("{plugin}:panel/{name}"),
        None => "flint_panels:blank".into(),
    };
    let s = ItemStack::new("minecraft:paper", 1).named(&format!("§f{}", c.name)).components(&format!("{{\"minecraft:item_model\":\"{model}\"}}"));
    c.about.iter().fold(s, |s, l| s.lore(l))
}

pub fn menu(p: &Panel, page: usize) -> ItemMenu {
    let foot = below(p, page);
    let mut m = ItemMenu::new(&title(p, page, &foot), LINES as u8);
    // The picture is in a card's first slot; the others only answer to the mouse.
    let mut put = |first: usize, wide: usize, c: &Card| {
        for n in 0..wide {
            m.items.push(MenuItem { slot: (first + n) as u32, item: item((n == 0).then_some(c.icon.as_str()), c) });
        }
    };
    match &p.body {
        Body::Cards(cards) => {
            for (n, c) in cards.iter().enumerate().take(crate::CARDS) {
                if let Some(c) = c {
                    put(n / PER_LINE * 9 + n % PER_LINE * 2, 2, c);
                }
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
            below(p, page)[n].as_ref()?;
            match n {
                2 if pages(p) > 1 => return Some(Click::Page(page - 1)),
                3 if pages(p) > 1 => return Some(Click::Page(page + 1)),
                _ => Press::Foot(n),
            }
        }
        _ => {
            let n = if matches!(p.body, Body::Rows(_)) { page * PAGE + line } else { line * PER_LINE + column / 2 };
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
        assert!(!whole(&p) && fits(&title(&p, 0, &below(&p, 0))));
    }

    #[test]
    fn pairs_are_all_there() {
        assert_eq!(PAIRS.len(), 2 * LETTERS as usize);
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
        p.body = Body::Cards(vec![Some(card(0)), None, None, None, Some(card(4))]);
        let at = |slot| matches!(press(&p, 0, slot), Some(Click::Press(Press::Card(4))));
        assert_eq!([1, 2, 9, 10, 11].map(at), [false, false, true, true, false]);
    }
}
