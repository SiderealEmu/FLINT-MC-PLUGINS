//! `config.toml` in the plugin's folder. Written with its comments on the first start; what is missing from it keeps
//! its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Seamless. A change takes a restart of the server, and players get the new looks when they join again.

# What joins up.
glass = true
panes = true
bookshelves = true
sandstone = true
# Iron, gold, diamond, netherite, lapis and quartz blocks.
minerals = true
# Smooth stone, and polished granite, diorite, andesite, deepslate, tuff, blackstone, sulfur and cinnabar.
polished = true

# Blocks that stay as the game has them, whatever is said above, such as ["gold_block"].
leave = []

# Other full blocks that should join up, one [[join]] for each, for instance:
# [[join]]
# block = "emerald_block"
# # How wide its rim is, in pixels of its picture (1 to 5).
# rim = 1
# # Its picture, if that is called otherwise, and the one on its top and bottom if that is another.
# side = "minecraft:block/emerald_block"
# end = "minecraft:block/emerald_block"
"#;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub glass: bool,
    pub panes: bool,
    pub bookshelves: bool,
    pub sandstone: bool,
    pub minerals: bool,
    pub polished: bool,
    pub leave: Vec<String>,
    pub join: Vec<Join>,
}

/// A full block with a rim round each of its faces.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub block: String,
    #[serde(default = "one")]
    pub rim: u8,
    pub side: Option<String>,
    pub end: Option<String>,
}

fn one() -> u8 {
    1
}

impl Default for Config {
    fn default() -> Self {
        Config { glass: true, panes: true, bookshelves: true, sandstone: true, minerals: true, polished: true, leave: Vec::new(), join: Vec::new() }
    }
}

/// A block's name without the game's own namespace.
pub fn short(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

/// What the owner wants, and why it cannot be had if it cannot.
pub fn read(text: &str) -> (Config, Option<String>) {
    let good = |name: &str| !name.is_empty() && name.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '/' | ':' | '.' | '-'));
    let config = match toml::from_str::<Config>(text) {
        Ok(config) => config,
        Err(e) => return (Config::default(), Some(format!("config.toml is not read, all is as by default: {}", e.message()))),
    };
    let wrong = |j: &Join| {
        let named = good(&j.block) && !short(&j.block).contains([':', '/']);
        !named || !(1..=5).contains(&j.rim) || [&j.side, &j.end].into_iter().flatten().any(|p| !good(p))
    };
    let (out, join): (Vec<Join>, Vec<Join>) = config.join.iter().cloned().partition(wrong);
    let names: Vec<&str> = out.iter().map(|j| j.block.as_str()).collect();
    let why = (!out.is_empty()).then(|| format!("config.toml: left out of [[join]], as only the game's own blocks with a rim of 1 to 5 can be there: {}", names.join(", ")));
    (Config { join, ..config }, why)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_the_defaults() {
        assert_eq!(read(DEFAULT), (Config::default(), None));
        assert_eq!(read(""), (Config::default(), None));
    }

    #[test]
    fn what_is_wrong_is_told_and_left_out() {
        let (config, why) = read("glass = false\n[[join]]\nblock = \"emerald_block\"\n[[join]]\nblock = \"other:thing\"\n[[join]]\nblock = \"coal_block\"\nrim = 9");
        assert!(!config.glass && config.join.len() == 1 && config.join[0].rim == 1);
        assert!(why.unwrap().ends_with("other:thing, coal_block"));
        assert!(read("glas = true").1.is_some());
    }
}
