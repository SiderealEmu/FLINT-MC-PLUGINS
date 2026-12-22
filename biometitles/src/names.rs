//! What a biome or dimension is called, its colour, and how the words go on the screen.

/// Words in a biome's name and the colour they give it. The first that fits wins.
const COLOURS: &[(&str, char)] = &[
    ("cherry", 'd'),
    ("crimson", 'c'),
    ("warped", '3'),
    ("soul", 'b'),
    ("basalt", '7'),
    ("nether", 'c'),
    ("volcan", 'c'),
    ("magma", 'c'),
    ("lava", 'c'),
    ("ash", '7'),
    ("crystal", 'd'),
    ("amethyst", 'd'),
    ("lavender", 'd'),
    ("blossom", 'd'),
    ("deep_dark", '3'),
    ("dripstone", '6'),
    ("lush", 'a'),
    ("ice", 'b'),
    ("frozen", 'b'),
    ("frost", 'b'),
    ("snow", 'f'),
    ("glaci", 'b'),
    ("winter", 'f'),
    ("warm_ocean", 'b'),
    ("ocean", '9'),
    ("river", '9'),
    ("lake", '9'),
    ("beach", 'e'),
    ("shore", 'e'),
    ("desert", 'e'),
    ("dune", 'e'),
    ("salt", 'f'),
    ("badlands", '6'),
    ("mesa", '6'),
    ("canyon", '6'),
    ("savanna", '6'),
    ("maple", '6'),
    ("autumn", '6'),
    ("mushroom", 'd'),
    ("pale", 'f'),
    ("swamp", '2'),
    ("marsh", '2'),
    ("bog", '2'),
    ("dark_forest", '2'),
    ("taiga", '2'),
    ("pine", '2'),
    ("jungle", '2'),
    ("bamboo", '2'),
    ("flower", 'd'),
    ("sunflower", 'e'),
    ("end", 'd'),
    ("void", '7'),
    ("cave", '7'),
    ("stony", '7'),
    ("peak", 'f'),
    ("windswept", 'f'),
];

/// The id without `minecraft:`, as people write it in the settings and the plugin saves it.
pub fn short(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// The id with its namespace again.
pub fn full(id: &str) -> String {
    if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") }
}

/// `minecraft:old_growth_birch_forest` is `Old Growth Birch Forest`, as in the game's own list.
pub fn name(id: &str) -> String {
    let path = id.rsplit([':', '/']).next().unwrap_or(id);
    let mut out = String::new();
    for word in path.split('_').filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
            if ["of", "the", "and", "in"].contains(&word) {
                out.push_str(word);
                continue;
            }
        }
        let mut letters = word.chars();
        out.extend(letters.next().into_iter().flat_map(char::to_uppercase));
        out.push_str(letters.as_str());
    }
    out
}

pub fn colour(id: &str) -> char {
    let path = id.rsplit(':').next().unwrap_or(id);
    // A short word must be a whole one: "ice" is not in "spice", nor "end" in "legend".
    let has = |w: &str| if w.len() <= 3 { path.split('_').any(|p| p == w) } else { path.contains(w) };
    COLOURS.iter().find(|(w, _)| has(w)).map_or('a', |c| c.1)
}

pub fn dimension(id: &str) -> (String, char) {
    match id {
        "minecraft:overworld" => ("The Overworld".into(), 'a'),
        "minecraft:the_nether" => ("The Nether".into(), 'c'),
        "minecraft:the_end" => ("The End".into(), 'd'),
        _ => (name(id), 'b'),
    }
}

/// How wide the game writes a text, in its own pixels. Colour codes take no room.
pub fn width(text: &str) -> u32 {
    let mut w = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        w += match c {
            '§' => {
                chars.next();
                0
            }
            '!' | '\'' | ',' | '.' | ':' | ';' | 'i' | '|' => 2,
            'l' | '`' => 3,
            ' ' | '"' | '(' | ')' | '*' | 'I' | '[' | ']' | 't' | '{' | '}' => 4,
            '<' | '>' | 'f' | 'k' => 5,
            c if c.is_ascii() => 6,
            _ => 9,
        };
    }
    w
}

/// Java draws a title four times and the line below it twice as big as other text and cuts
/// off what does not fit. Its window is at least this wide unless it was made very small.
const WINDOW: u32 = 420;

pub fn fits_big(text: &str) -> bool {
    width(text) * 4 <= WINDOW
}

pub fn fits_small(text: &str) -> bool {
    width(text) * 2 <= WINDOW
}

/// Which visits get the big letters.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Big {
    New,
    Always,
    Never,
}

/// The title and the line below it. `dimension` is there when the player came from another
/// one, `new` when they never were in this biome. Both texts already have their colour.
/// An empty one is a space: else Java keeps the line of the title before.
pub fn screen(biome: &str, dimension: Option<&str>, new: bool, big: Big) -> (String, String) {
    let line = || {
        let long = format!("§7New biome: {biome}");
        if new && fits_small(&long) { long } else { biome.to_string() }
    };
    let large = big == Big::Always || (big == Big::New && new);
    match dimension {
        Some(d) => (d.to_string(), line()),
        None if large && fits_big(biome) => (biome.to_string(), if new { "§7New biome".into() } else { " ".into() }),
        None => (" ".into(), line()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_like_the_games_own() {
        assert_eq!(name("minecraft:old_growth_birch_forest"), "Old Growth Birch Forest");
        assert_eq!(name("mypack:cold/sea_of_ash"), "Sea of Ash");
        assert_eq!(name("minecraft:the_void"), "The Void");
        assert_eq!(dimension("mypack:moon").0, "Moon");
    }

    #[test]
    fn colours_go_by_whole_short_words() {
        assert_eq!(colour("minecraft:ice_spikes"), 'b');
        assert_eq!(colour("mypack:spice_fields"), 'a');
        assert_eq!(colour("minecraft:small_end_islands"), 'd');
        assert_eq!(colour("minecraft:cherry_grove"), 'd');
        assert_eq!(colour("minecraft:plains"), 'a');
    }

    #[test]
    fn long_names_never_get_the_big_letters() {
        assert!(fits_big("§aCherry Grove"));
        assert!(!fits_big("Windswept Gravelly Hills"));
        assert!(fits_small("New biome: Windswept Gravelly Hills"));
        let (title, line) = screen("§7Windswept Gravelly Hills", None, true, Big::Always);
        assert_eq!((title.as_str(), line.as_str()), (" ", "§7New biome: §7Windswept Gravelly Hills"));
    }

    #[test]
    fn each_visit_has_its_look() {
        let s = |d, new, big| screen("§aPlains", d, new, big);
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(s(None, true, Big::New), is("§aPlains", "§7New biome"));
        assert_eq!(s(None, false, Big::New), is(" ", "§aPlains"));
        assert_eq!(s(None, false, Big::Always), is("§aPlains", " "));
        assert_eq!(s(None, true, Big::Never), is(" ", "§7New biome: §aPlains"));
        assert_eq!(s(Some("§aThe Overworld"), false, Big::Never), is("§aThe Overworld", "§aPlains"));
    }
}
