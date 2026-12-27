//! `plugins/maps/config.toml`.

use flint_plugin::prelude::*;
use serde::Deserialize;

pub const DEFAULT: &str = r#"# Maps: a minimap in the game and a map of the world for browsers.
#
# The web map needs an address, which goes into the server's own flint.toml:
#
#     [plugins.web]
#     maps = "0.0.0.0:8123"
#
# Change something here, then: /plugins reload

# The name over the web map.
title = "World map"
# The address players open, as /map tells it to them: "https://map.example.org". Left
# empty, they are told the port of this server's address.
public_url = ""
# With the Waystones plugin beside this one: show its stones ("all", "global" or "none").
# Private stones are never shown.
waystones = "all"

[render]
# How many milliseconds of every tick (50 ms) may go into drawing. More draws a new world
# faster; 0 stops all drawing.
budget_ms = 6
# The same while land near a player is still missing on their minimap: this is what keeps up
# with players who fly.
near_budget_ms = 15
# How long after a change its part of the map is drawn again, in seconds. Changes in between
# are drawn together.
delay_seconds = 4
# The worlds that are drawn.
worlds = ["overworld", "the_nether", "the_end"]
# Also draw the caves of the overworld, as a map of their own.
caves = true
# Draw the near land in 3D for browsers. This is most of the disk space the maps take: some
# 1 to 3 MB for every 512 by 512 blocks.
three_d = true

[web]
# Show players on the web map. Each can hide with /map hide.
players = true
# Never show players who sneak, are invisible, or are in spectator mode.
hide_sneaking = true
hide_invisible = true
hide_spectators = true
# Show how much health players have.
health = false

[minimap]
enabled = true
# Whether players see it until they turn it off with /minimap.
on_at_first = true
# How it looks until a player changes it: small, medium or large.
size = "medium"
# top-right, top-left or top.
corner = "top-right"
# How often it is drawn, in ticks (20 a second). It is only sent when it changed.
every_ticks = 5
# Show the other players on it (those the web map would show).
players = true
# Under ground, show the cave around the player in place of the land above.
caves = true
"#;

#[derive(Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub title: String,
    pub public_url: String,
    pub waystones: String,
    pub render: Render,
    pub web: Web,
    pub minimap: Minimap,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Render {
    pub budget_ms: u32,
    pub near_budget_ms: u32,
    pub delay_seconds: u32,
    pub worlds: Vec<String>,
    pub caves: bool,
    pub three_d: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub players: bool,
    pub hide_sneaking: bool,
    pub hide_invisible: bool,
    pub hide_spectators: bool,
    pub health: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Minimap {
    pub enabled: bool,
    pub on_at_first: bool,
    pub size: String,
    pub corner: String,
    pub every_ticks: u32,
    pub players: bool,
    pub caves: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { title: "World map".into(), public_url: String::new(), waystones: "all".into(), render: Default::default(), web: Default::default(), minimap: Default::default() }
    }
}

impl Default for Render {
    fn default() -> Render {
        Render { budget_ms: 6, near_budget_ms: 15, delay_seconds: 4, worlds: DIMENSIONS.map(|d| d.1.to_string()).to_vec(), caves: true, three_d: true }
    }
}

impl Default for Web {
    fn default() -> Web {
        Web { players: true, hide_sneaking: true, hide_invisible: true, hide_spectators: true, health: false }
    }
}

impl Default for Minimap {
    fn default() -> Minimap {
        Minimap { enabled: true, on_at_first: true, size: "medium".into(), corner: "top-right".into(), every_ticks: 5, players: true, caves: true }
    }
}

/// The dimensions, with the names files and commands use and the ones people read.
pub const DIMENSIONS: [(Dimension, &str, &str); 3] =
    [(Dimension::Overworld, "overworld", "Overworld"), (Dimension::Nether, "the_nether", "The Nether"), (Dimension::TheEnd, "the_end", "The End")];

/// Its place in `DIMENSIONS`. Maps draws no dimensions of data packs.
pub fn dim_index(d: Dimension) -> Option<u8> {
    match d {
        Dimension::Overworld => Some(0),
        Dimension::Nether => Some(1),
        Dimension::TheEnd => Some(2),
        Dimension::Other(_) => None,
    }
}

pub fn dim_name(d: Dimension) -> &'static str {
    dim_index(d).map_or_else(|| dims::id(d), |i| DIMENSIONS[i as usize].1)
}

pub fn dim_named(name: &str) -> Option<Dimension> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    DIMENSIONS.iter().find(|d| d.1 == name || d.1.strip_prefix("the_") == Some(name)).map(|d| d.0)
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    if let Some(w) = c.render.worlds.iter().find(|w| dim_named(w).is_none()) {
        return Err(format!("render.worlds: there is no world \"{w}\" (overworld, the_nether, the_end)"));
    }
    if crate::minimap::Size::named(&c.minimap.size).is_none() {
        return Err(format!("minimap.size: \"{}\" is not small, medium or large", c.minimap.size));
    }
    if crate::minimap::corner_named(&c.minimap.corner).is_none() {
        return Err(format!("minimap.corner: \"{}\" is not top-right, top-left or top", c.minimap.corner));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        let (file, own) = (parse(DEFAULT).unwrap(), Config::default());
        assert_eq!(format!("{file:?}"), format!("{own:?}"));
        assert!(parse("[render]\nworlds = [\"mars\"]").is_err());
        assert!(parse("titel = \"x\"").is_err());
        assert_eq!(dim_named("minecraft:the_nether"), Some(Dimension::Nether));
        assert_eq!(dim_named("nether"), Some(Dimension::Nether));
        for (i, d) in DIMENSIONS.iter().enumerate() {
            assert_eq!(dim_index(d.0), Some(i as u8));
        }
    }
}
