//! The server owner's settings: `plugins/wildlands/config.toml`.

use crate::made::BIOMES;
use std::collections::HashSet;

/// What the owner chose.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// Biomes that are turned off, without `wildlands:`.
    pub off: HashSet<String>,
    /// Whether the sea biomes of the plugin Fathoms are in the world where it is installed.
    pub fathoms: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self { off: HashSet::new(), fathoms: true }
    }
}

impl Choice {
    /// The vanilla biome in the place of one that is off.
    pub fn stand_in(&self, id: &str) -> Option<&'static str> {
        BIOMES.iter().find(|b| b.id == id && self.off.contains(id)).map(|b| b.like)
    }
}

pub const DEFAULT: &str = r#"# Wildlands settings. Loaded on server startup; affects newly generated chunks only.
# Existing chunks remain unchanged.

# Comma-separated list of biomes to disable, e.g. off = "volcanic_peaks, spider_den"
# Use /wildlands list to see all biome IDs. Disabled biomes fall back to their closest vanilla equivalent.
off = ""

# Enable the 10 custom cave biomes. Set to false for vanilla caves only.
caves = true

# Enable Fathoms ocean biomes when the Fathoms plugin is also installed.
fathoms = true
"#;

/// Reads the settings; a line that is wrong is left out and reported.
pub fn parse(text: &str) -> (Choice, Vec<String>) {
    let mut choice = Choice::default();
    let mut problems = Vec::new();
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
            ("caves", "false") => choice.off.extend(BIOMES.iter().filter(|b| b.cave).map(|b| b.id.to_string())),
            ("caves", v) => problem(format!("\"{v}\" is neither true nor false")),
            ("fathoms", v @ ("true" | "false")) => choice.fathoms = v == "true",
            ("fathoms", v) => problem(format!("\"{v}\" is neither true nor false")),
            ("off", v) => {
                for name in v.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                    // "Volcanic Peaks" and "wildlands:volcanic_peaks" are fine too.
                    let id = name.to_lowercase().replace(' ', "_");
                    let id = id.trim_start_matches("wildlands:");
                    if BIOMES.iter().any(|b| b.id == id) {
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
        let (c, problems) = parse("off = \"steppe, wildlands:Glacier, nowhere\" # mine\ncaves = false\nfathoms = false\nsize = 3");
        assert!(c.off.contains("steppe") && c.off.contains("glacier") && c.off.contains("spider_den"));
        assert_eq!(c.off.len(), 12);
        assert!(!c.fathoms);
        assert_eq!(problems, ["line 1: there is no biome \"nowhere\"", "line 4: there is no setting \"size\""]);
    }
}
