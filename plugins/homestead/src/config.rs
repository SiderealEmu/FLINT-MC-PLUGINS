//! The server owner's settings (`plugins/homestead/config.toml`).

use serde::Deserialize;

pub const DEFAULT: &str = r#"# Homestead: land of one's own.
#
# Change something here, then: /plugins reload homestead

# How many blocks of land a player may have: at first, for every hour they play, and at most that way.
# (An area of 30 by 30 is 900. Height does not count: a claim goes from the bottom of the world to the top.)
start = 1000
per_hour = 200
most = 50000
# How many separate claims a player may have.
most_claims = 20
# The shortest side of a claim.
shortest_side = 5
# Who has no land yet and puts down a chest gets the land around it, so many blocks each way. 0: no.
first_chest = 4
# The tool that marks corners.
tool = "minecraft:golden_shovel"
# Dimensions without claims, such as ["minecraft:the_end"].
not_in = []
# Show the claims on the maps of the plugin Maps.
on_map = true
# Blocks of other plugins that everybody may click on, on anybody's land too: they know themselves who may use them.
open_to_all = ["waystones:*", "gravestones:*", "create:*_table_cloth", "create:stock_ticker"]
# Animals of other plugins that are guarded like cows and sheep.
animals = ["wilderkin:*"]
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub start: u32,
    pub per_hour: u32,
    pub most: u32,
    pub most_claims: usize,
    pub shortest_side: i32,
    pub first_chest: i32,
    pub tool: String,
    pub not_in: Vec<String>,
    pub on_map: bool,
    pub open_to_all: Vec<String>,
    pub animals: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        let all = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Config {
            start: 1000,
            per_hour: 200,
            most: 50000,
            most_claims: 20,
            shortest_side: 5,
            first_chest: 4,
            tool: "minecraft:golden_shovel".into(),
            not_in: Vec::new(),
            on_map: true,
            open_to_all: all(&["waystones:*", "gravestones:*", "create:*_table_cloth", "create:stock_ticker"]),
            animals: all(&["wilderkin:*"]),
        }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

/// Whether an id is one of these, where one `*` stands for anything.
pub fn listed(list: &[String], id: &str) -> bool {
    list.iter().any(|l| match l.split_once('*') {
        Some((a, b)) => id.len() >= a.len() + b.len() && id.starts_with(a) && id.ends_with(b),
        None => l == id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_that_comes_along_is_the_default() {
        assert_eq!(parse(DEFAULT), Ok(Config::default()));
        assert_eq!(parse(""), Ok(Config::default()));
        assert!(parse("strat = 5").is_err());
    }

    #[test]
    fn a_star_is_anything() {
        let c = Config::default();
        for (id, is) in [("waystones:waystone", true), ("create:red_table_cloth", true), ("create:shaft", false), ("create:stock_ticker", true), ("minecraft:chest", false)] {
            assert_eq!(listed(&c.open_to_all, id), is, "{id}");
        }
    }
}
