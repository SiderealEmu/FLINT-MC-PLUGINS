//! The server owner's settings: `plugins/wildlands/config.toml`.

use crate::list;
use crate::pack::Choice;

pub const DEFAULT: &str = r#"# Wildlands settings. They are read when the server starts, and shape land made from then on.
# Land that is there already stays as it is.

# Biomes you don't want, separated by commas: off = "volcanic_peaks, spider_den"
# /wildlands list shows every name. Where one would lie, the vanilla biome most like it does.
off = ""

# The ten cave biomes. false: only vanilla's caves.
caves = true
"#;

/// Reads the settings; a line that is wrong is left out and reported.
pub fn parse(text: &str) -> (Choice, Vec<String>) {
    let mut choice = Choice::default();
    let mut problems = Vec::new();
    let known: Vec<&str> = list::all().iter().map(|b| b.id).collect();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut problem = |what: String| problems.push(format!("line {}: {what}", n + 1));
        let Some((key, value)) = line.split_once('=') else {
            problem("not `name = value`".into());
            continue;
        };
        let value = value.trim().trim_matches('"').trim();
        match (key.trim(), value) {
            ("caves", "true") => {}
            ("caves", "false") => choice.off.extend(list::caves().iter().map(|b| b.id.to_string())),
            ("caves", v) => problem(format!("\"{v}\" is neither true nor false")),
            ("off", v) => {
                for name in v.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                    // "Volcanic Peaks" and "wildlands:volcanic_peaks" are fine too.
                    let id = name.to_lowercase().replace(' ', "_");
                    let id = id.trim_start_matches("wildlands:");
                    if known.contains(&id) {
                        choice.off.insert(id.to_string());
                    } else {
                        problem(format!("there is no biome \"{name}\""));
                    }
                }
            }
            (k, _) => problem(format!("there is no setting \"{k}\"")),
        }
    }
    (choice, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_turns_nothing_off() {
        assert_eq!(parse(DEFAULT), (Choice::default(), vec![]));
    }

    #[test]
    fn biomes_and_caves_can_be_off() {
        let (c, problems) = parse("off = \"steppe, wildlands:Glacier, nowhere\" # mine\ncaves = false\nsize = 3");
        assert!(c.off.contains("steppe") && c.off.contains("glacier") && c.off.contains("spider_den"));
        assert_eq!(c.off.len(), 12);
        assert_eq!(problems, ["line 1: there is no biome \"nowhere\"", "line 3: there is no setting \"size\""]);
    }
}
