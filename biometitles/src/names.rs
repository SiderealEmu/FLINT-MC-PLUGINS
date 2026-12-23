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

/// The two lines on the screen: the biome's name, or the dimension's when the player came from
/// another one, with the biome below. `new`: they never were in this biome.
pub fn screen(biome: &str, dimension: Option<&str>, new: bool) -> (String, String) {
    match dimension {
        Some(d) if new => (d.into(), format!("§7New biome: {biome}")),
        Some(d) => (d.into(), biome.into()),
        None => (biome.into(), if new { "§7New biome".into() } else { String::new() }),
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
    fn each_visit_has_its_look() {
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(screen("§aPlains", None, true), is("§aPlains", "§7New biome"));
        assert_eq!(screen("§aPlains", None, false), is("§aPlains", ""));
        assert_eq!(screen("§aPlains", Some("§aThe Overworld"), false), is("§aThe Overworld", "§aPlains"));
    }
}
