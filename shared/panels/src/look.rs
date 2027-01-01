//! A look: the picture behind a plugin's screens, its boxes and its colours. `tools/gen_looks.py`
//! draws them, and [`crate::looks`] names them.

use flint_plugin::prelude::*;

pub struct Look {
    pub name: &'static str,
    /// The pictures of the whole screen, 336 by 162: their names, and how far each half moves the pen.
    pub(crate) backs: &'static [(&'static str, &'static [u8])],
    pub(crate) halves: &'static [[i32; 2]],
    /// The boxes: six under each other, one for each tone.
    pub(crate) sheets: &'static [(&'static str, &'static [u8])],
    /// Some of them one by one, for Bedrock.
    pub(crate) stones: &'static [(&'static str, &'static [u8])],
    pub(crate) close: &'static [u8],
    /// For Bedrock, which stretches them.
    pub(crate) boxes: [&'static [u8]; 6],
    /// The title, words, quiet words, words on a box and quiet ones there, as `rrggbb`.
    pub(crate) inks: [&'static str; 5],
    /// Bedrock's codes for the first four.
    pub(crate) codes: &'static str,
    /// Whether the title, the words and those on a box are dark ones.
    pub(crate) dark: [bool; 3],
}

macro_rules! look {
    ($name:literal, [$($back:literal),*], $halves:expr, [$($sheet:literal)*], [$($one:literal)*], $inks:expr, $codes:literal, $dark:expr) => {
        Look {
            name: $name,
            backs: &[$(($back, include_bytes!(concat!("../assets/looks/", $name, "/", $back, ".png")))),*],
            halves: &$halves,
            sheets: &[$(($sheet, include_bytes!(concat!("../assets/looks/", $name, "/", $sheet, ".png")))),*],
            stones: &[$(($one, include_bytes!(concat!("../assets/looks/", $name, "/", $one, ".png")))),*],
            close: include_bytes!(concat!("../assets/looks/", $name, "/close.png")),
            boxes: [
                include_bytes!(concat!("../assets/looks/", $name, "/box_grey.png")),
                include_bytes!(concat!("../assets/looks/", $name, "/box_red.png")),
                include_bytes!(concat!("../assets/looks/", $name, "/box_green.png")),
                include_bytes!(concat!("../assets/looks/", $name, "/box_blue.png")),
                include_bytes!(concat!("../assets/looks/", $name, "/box_gold.png")),
                include_bytes!(concat!("../assets/looks/", $name, "/box_dark.png")),
            ],
            inks: $inks,
            codes: $codes,
            dark: $dark,
        }
    };
}
pub(crate) use look;

impl std::fmt::Debug for Look {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        self.name == other.name
    }
}

impl Look {
    /// Another picture of the whole screen: none has `kind`, the plain one.
    fn back(&self, kind: &str) -> usize {
        self.backs.iter().position(|b| b.0 == kind).unwrap_or(0)
    }
}

/// Which words: what is behind them says how they can be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Title,
    Words,
    Quiet,
    OnBox,
    QuietOnBox,
}

/// The code of a bright colour, as a dark one that can be read on paper.
fn darker(code: char) -> char {
    match code {
        'a' => '2',
        'b' | '9' => '1',
        'c' => '4',
        'd' => '5',
        'e' | '6' => '6',
        c => c,
    }
}

/// The other way round: a dark colour as one that can be read on something dark.
fn brighter(code: char) -> char {
    match code {
        '0' => 'f',
        '1' => '9',
        '2' => 'a',
        '3' => 'b',
        '4' => 'c',
        '5' => 'd',
        c => c,
    }
}

const COLOURS: [&str; 16] =
    ["000000", "0000aa", "00aa00", "00aaaa", "aa0000", "aa00aa", "ffaa00", "aaaaaa", "555555", "5555ff", "55ff55", "55ffff", "ff5555", "ff55ff", "ffff55", "ffffff"];

impl Look {
    /// For words in the title's line: a sign can have another ground than the rest of the screen.
    pub(crate) fn beside_title(&self) -> Ink {
        if self.is_dark(Ink::Title) && !self.is_dark(Ink::Quiet) { Ink::Title } else { Ink::Quiet }
    }

    fn is_dark(&self, ink: Ink) -> bool {
        self.dark[match ink {
            Ink::Title => 0,
            Ink::Words | Ink::Quiet => 1,
            Ink::OnBox | Ink::QuietOnBox => 2,
        }]
    }

    /// The words in pieces of one colour each. White is the colour of the words here, and grey
    /// that of the quiet ones.
    pub(crate) fn pieces(&self, text: &str, ink: Ink) -> Vec<(String, &'static str)> {
        let quiet = if matches!(ink, Ink::OnBox | Ink::QuietOnBox) { Ink::QuietOnBox } else { Ink::Quiet };
        let own = self.inks[ink as usize];
        let mut out: Vec<(String, &'static str)> = vec![(String::new(), own)];
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c != '§' {
                out.last_mut().unwrap().0.push(c);
                continue;
            }
            let colour = match chars.next() {
                Some('f' | 'r') | None => own,
                Some('7' | '8') => self.inks[quiet as usize],
                // (The title has its own gold.)
                Some('6' | 'e') if ink == Ink::Title => own,
                Some(c) => match c.to_digit(16) {
                    // A brown in place of the gold, which is too bright for paper.
                    Some(6 | 14) if self.is_dark(ink) => "8a5a00",
                    Some(_) if !self.is_dark(ink) => COLOURS[brighter(c).to_digit(16).unwrap_or(15) as usize],
                    Some(_) => COLOURS[darker(c).to_digit(16).unwrap_or(0) as usize],
                    None => continue, // (Fat, slanted: ours have one weight.)
                },
            };
            out.push((String::new(), colour));
        }
        out.retain(|p| !p.0.is_empty());
        out
    }

    /// The same for Bedrock: the words with other codes.
    pub(crate) fn coded(&self, text: &str, ink: Ink) -> String {
        let code = |n: usize| self.codes.as_bytes().get(n).map_or('f', |c| char::from(*c));
        let own = code(match ink {
            Ink::Title => 0,
            Ink::Words => 1,
            Ink::Quiet => 2,
            Ink::OnBox | Ink::QuietOnBox => 3,
        });
        let quiet = match ink {
            Ink::OnBox | Ink::QuietOnBox if self.is_dark(ink) => '8',
            Ink::OnBox | Ink::QuietOnBox => '7',
            _ => code(2),
        };
        if text.is_empty() {
            return String::new();
        }
        let mut out = format!("§{own}");
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c != '§' {
                out.push(c);
                continue;
            }
            let next = match chars.next() {
                Some('f' | 'r') | None => own,
                Some('7' | '8') => quiet,
                Some('6' | 'e') if ink == Ink::Title => own,
                Some(c) if self.is_dark(ink) => darker(c),
                Some(c) => brighter(c),
            };
            // (Two codes in a row: the last one counts.)
            if out.chars().rev().nth(1) == Some('§') {
                out.truncate(out.len() - "§".len() - 1);
            }
            out.extend(['§', next]);
        }
        out
    }

    /// Its font for Java.
    pub(crate) fn font(&self) -> String {
        ["flint_panels:look/", self.name].concat()
    }

    /// The letters of a picture of the whole screen, with how far each moves the pen.
    pub(crate) fn whole(&self, kind: &str) -> [(u32, i32); 2] {
        let n = self.back(kind);
        std::array::from_fn(|half| (BACKS + 2 * n as u32 + half as u32, self.halves[n][half]))
    }

    /// The letter of a box, `below` the top of a line.
    pub(crate) fn letter(&self, sheet: &str, tone: usize, below: i32) -> Option<u32> {
        let n = self.sheets.iter().position(|s| s.0 == sheet)?;
        Some(SHEETS + 64 * n as u32 + 6 * below as u32 + tone as u32)
    }

    /// Its files for Java: a font with pictures for letters. `heights`: how far below the top of
    /// a line boxes of that name begin on any screen.
    pub(crate) fn java(&self, mut content: Content, pens: &str, heights: impl Fn(&str) -> Vec<i32>) -> Content {
        let name = self.name;
        let letter = |n: u32| char::from_u32(n).unwrap_or(' ');
        let mut font = vec![pens.to_string()];
        for (n, (back, png)) in self.backs.iter().enumerate() {
            let [a, b] = [0, 1].map(|half| letter(BACKS + 2 * n as u32 + half));
            font.push(format!(r#"{{"type":"bitmap","file":"flint_panels:look/{name}/{back}.png","height":162,"ascent":7,"chars":["{a}{b}"]}}"#));
            content = content.java_file(&format!("flint_panels/textures/look/{name}/{back}.png"), *png);
        }
        for (n, (sheet, png)) in self.sheets.iter().enumerate() {
            // (Six pictures in the file.)
            let high = u32::from_be_bytes(png[20..24].try_into().unwrap_or_default()) / 6;
            for below in heights(sheet) {
                let chars: Vec<String> = (0..6).map(|t| format!("\"{}\"", letter(SHEETS + 64 * n as u32 + 6 * below as u32 + t))).collect();
                font.push(format!(r#"{{"type":"bitmap","file":"flint_panels:look/{name}/{sheet}.png","height":{high},"ascent":{},"chars":[{}]}}"#, 7 - below, chars.join(",")));
            }
            content = content.java_file(&format!("flint_panels/textures/look/{name}/{sheet}.png"), *png);
        }
        font.push(format!(r#"{{"type":"bitmap","file":"flint_panels:look/{name}/close.png","height":20,"ascent":13,"chars":["{}"]}}"#, letter(CLOSE)));
        content
            .java_file(&format!("flint_panels/textures/look/{name}/close.png"), self.close)
            .java_file(&format!("flint_panels/font/look/{name}.json"), format!(r#"{{"providers":[{}]}}"#, font.join(",")))
    }

    /// Its name in the pack for Bedrock and before a button's words: always as long.
    pub(crate) fn folder(&self) -> String {
        format!("{:_<8}", self.name)
    }

    pub(crate) fn bedrock(&self, mut content: Content) -> Content {
        let folder = self.folder();
        for (back, png) in self.backs.iter().chain(self.stones) {
            content = content.bedrock_file(&format!("textures/flint_panels/{folder}/{back}.png"), *png);
        }
        for (tone, png) in crate::TONES.iter().zip(self.boxes) {
            content = content
                .bedrock_file(&format!("textures/flint_panels/{folder}/{:_<8}.png", tone.1), png)
                .bedrock_file(&format!("textures/flint_panels/{folder}/{:_<8}.json", tone.1), r#"{"nineslice_size": [2, 2, 2, 2], "base_size": [8, 8]}"#);
        }
        content
    }
}

#[cfg(test)]
impl Look {
    pub(crate) fn wide(&self, c: u32) -> i32 {
        if let Some(n) = c.checked_sub(SHEETS) {
            let png = self.sheets[n as usize / 64].1;
            return u32::from_be_bytes(png[16..20].try_into().unwrap()) as i32 + 1;
        }
        self.halves[(c - BACKS) as usize / 2][(c - BACKS) as usize % 2]
    }
}

const BACKS: u32 = 0xE000;
pub(crate) const CLOSE: u32 = 0xE010;
const SHEETS: u32 = 0xE100;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks;

    #[test]
    fn words_can_be_read_on_paper() {
        let on = |l: &Look, t: &str| l.pieces(t, Ink::Words).into_iter().map(|p| p.1).collect::<Vec<_>>();
        assert_eq!(on(&looks::BOOK, "a§fb§7c§ad§ee"), ["3f2d1b", "3f2d1b", "8b7146", "00aa00", "8a5a00"]);
        assert_eq!(on(&looks::STARS, "§ad§ee§lf"), ["55ff55", "ffff55"]);
        assert_eq!(looks::BOOK.coded("a§fb§7c§ad", Ink::Words), "§0a§0b§0c§2d");
        assert_eq!(looks::STARS.coded("§6§fTitle§7 x", Ink::Title), "§eTitle§7 x");
        assert_eq!(looks::STARS.coded("", Ink::Title), "");
    }
}
