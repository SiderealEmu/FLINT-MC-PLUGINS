//! A title high on the screen, in small letters, for Java players.
//!
//! The game draws a title in the middle and four times as big as other text, the line below it
//! twice. Only a font can change that: the pack holds two more alphabets, whose letters stand far
//! above where the line would be (`tools/gen_title_font.py` makes them). Both lines on the screen
//! are that one line of text, with the pen moved back in between.
//!
//! The alphabets are characters nobody uses (U+E000 to U+E1D3; Flint's icons begin at U+E300)
//! in the game's own font, which takes them from every pack that has the file. A font of its own
//! would have to be named in the text, which only commands can, and they tell all operators.
//!
//! From the middle of the screen the name starts 62 pixels up and the line below it 40. The
//! game's window is at least 240 pixels tall (at the size it picks for itself), so there is
//! room above for two boss bars and the map.

use flint_plugin::prelude::*;

/// How wide each letter from U+0020 to U+00FF is, 0 for those the alphabets do not have.
const WIDTHS: &[u8; 224] = include_bytes!("../assets/widths.bin");
/// The first character of the alphabet of the name, of that of the line, and of those that move
/// the pen: by 1, 2, 4 and so on to 512 pixels, then the same backwards.
const NAME: u32 = 0xE000;
const LINE: u32 = 0xE0E0;
const PENS: u32 = 0xE1C0;
const STEPS: u32 = 10;

pub fn files(content: Content) -> Content {
    let sheet = |name: &str, first: u32, height: u32, ascent: u32| {
        let row = |row: u32| {
            let letters = (row * 16..row * 16 + 16).map(|i| if WIDTHS[i as usize] > 0 { format!("\\u{:04x}", first + i) } else { "\\u0000".into() });
            format!("\"{}\"", letters.collect::<String>())
        };
        let rows: Vec<String> = (0..14).map(row).collect();
        format!("{{\"type\":\"bitmap\",\"file\":\"biometitles:font/{name}.png\",\"height\":{height},\"ascent\":{ascent},\"chars\":[{}]}}", rows.join(","))
    };
    let mut moves = vec![(NAME, 4), (LINE, 2)];
    moves.extend((0..STEPS).flat_map(|n| [(PENS + n, 1 << n), (PENS + STEPS + n, -(1 << n))]));
    let moves: Vec<String> = moves.iter().map(|(c, by)| format!("\"\\u{c:04x}\":{by}")).collect();
    let font = format!(
        "{{\"providers\":[{{\"type\":\"space\",\"advances\":{{{}}}}},{},{}]}}",
        moves.join(","),
        sheet("name", NAME, 52, 43),
        sheet("line", LINE, 40, 32)
    );
    content
        .pictures() // Only then the server says who has the pack.
        .java_file("minecraft/font/include/space.json", font)
        .java_file("biometitles/textures/font/name.png", include_bytes!("../assets/name.png"))
        .java_file("biometitles/textures/font/line.png", include_bytes!("../assets/line.png"))
}

fn pen(by: i32) -> String {
    let first = if by < 0 { PENS + STEPS } else { PENS };
    (0..STEPS).filter(|n| by.unsigned_abs() >> n & 1 == 1).filter_map(|n| char::from_u32(first + n)).collect()
}

/// A text in one of the alphabets, and how far that moves the pen. None when a letter is missing.
fn write(text: &str, alphabet: u32) -> Option<(String, i32)> {
    let (mut out, mut wide) = (String::new(), 0);
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            out.push(c);
            out.extend(chars.next());
            continue;
        }
        let n = (c as u32).checked_sub(32)?;
        let w = *WIDTHS.get(n as usize)? as i32;
        out.extend(char::from_u32(alphabet + n));
        // The line is half as big, but the game still puts a whole pixel behind each letter.
        // That is one too many behind those with an odd width.
        wide += match (alphabet, w) {
            (NAME, 0) if n == 0 => 4,
            (_, 0) if n == 0 => 2,
            (_, 0) => return None,
            (NAME, _) => w + 1,
            (_, w) if w % 2 == 1 => {
                out += &pen(-1);
                w / 2 + 1
            }
            (_, w) => w / 2 + 1,
        };
    }
    Some((out, wide))
}

/// From the end of the name to the start of the line below, and from its end back to the end of
/// the name: the game takes what is between start and end for the width, and puts its middle on
/// the screen's.
fn moves(name: i32, line: i32) -> (i32, i32) {
    let to = -(name + line) / 2;
    (to, -to - line)
}

/// The text that shows a name and a line below it, each in the middle.
pub fn text(name: &str, line: &str) -> Option<String> {
    let (name, a) = write(name, NAME)?;
    let (line, b) = write(line, LINE)?;
    let (to, back) = moves(a, b);
    Some(format!("{name}{}{line}{}", pen(to), pen(back)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far a string of pens moves.
    fn moved(s: &str) -> i32 {
        s.chars().map(|c| c as u32 - PENS).map(|n| if n < STEPS { 1 << n } else { -(1 << (n - STEPS)) }).sum()
    }

    #[test]
    fn the_pen_goes_as_far_as_told() {
        for d in [0, 1, -1, 255, 256, -257, 1000, -1000] {
            assert_eq!(moved(&pen(d)), d);
        }
    }

    #[test]
    fn widths_leave_out_colours() {
        assert_eq!(write("§aHi", NAME).unwrap().1, write("Hi", NAME).unwrap().1);
        assert!(write("Éa ü", NAME).is_some());
        assert!(write("東", NAME).is_none());
    }

    #[test]
    fn the_line_ends_where_the_name_did() {
        for (a, b) in [(40, 30), (41, 30), (30, 95), (31, 0)] {
            let (to, back) = moves(a, b);
            assert_eq!(a + to + b + back, a);
            assert!((2 * (a + to) + b - a).abs() <= 1, "the middles are at one place");
        }
    }
}
