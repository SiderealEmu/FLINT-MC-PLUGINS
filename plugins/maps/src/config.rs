//! `plugins/maps/config.toml`.

use flint_plugin::prelude::*;
use serde::Deserialize;

pub const DEFAULT: &str = r#"# Maps: in-game minimap and browser world map.
#
# To enable the web map, bind a port in flint.toml:
#
#     [plugins.web]
#     maps = "0.0.0.0:8123"
#
# Reload changes with: /plugins reload

# Title displayed in the web map header and browser tab.
title = "World Map"
# Public URL shown by /map web (e.g. "https://map.example.org").
# If empty, players are shown the server's web port instead.
public_url = ""
# Waystones integration: show waystones on the map ("all", "global", or "none").
# Private waystones are never shown.
waystones = "all"

[render]
# Render time budget per tick (50 ms) in milliseconds. Higher values render faster; 0 pauses rendering.
budget_ms = 6
# Render budget while chunks near a player are missing from their minimap.
near_budget_ms = 15
# Delay in seconds before re-rendering changed chunks (batches nearby edits together).
delay_seconds = 4
# Dimensions to render.
worlds = ["overworld", "the_nether", "the_end"]
# Also render an Overworld caves layer.
caves = true
# Render nearby terrain in 3D for the web map (uses ~1-3 MB per 512x512 blocks).
three_d = true

[web]
# Show online players on the web map. Players can hide themselves with /map hide.
players = true
# Hide players who are sneaking, invisible, or in Spectator mode.
hide_sneaking = true
hide_invisible = true
hide_spectators = true
# Show player health bars on the web map.
health = false

[minimap]
enabled = true
# Show the minimap by default until a player toggles it off with /minimap.
on_at_first = true
# Default minimap size: small, medium, or large.
size = "medium"
# Default screen position: top-right, top-left, or top.
corner = "top-right"
# Turn the minimap with the player by default (false: north is always up).
# Each player can choose in /minimap settings.
rotate = true
# Update interval in ticks (20 ticks = 1 second). Only sent when changed.
every_ticks = 5
# The same while a player looks around and their minimap turns with them.
turning_ticks = 2
# Show other visible players on the minimap.
players = true
# Switch to cave view automatically when underground.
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
    pub rotate: bool,
    pub every_ticks: u32,
    pub turning_ticks: u32,
    pub players: bool,
    pub caves: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { title: "World Map".into(), public_url: String::new(), waystones: "all".into(), render: Default::default(), web: Default::default(), minimap: Default::default() }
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
        Minimap { enabled: true, on_at_first: true, size: "medium".into(), corner: "top-right".into(), rotate: true, every_ticks: 5, turning_ticks: 2, players: true, caves: true }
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
        return Err(format!("render.worlds: unknown world \"{w}\" (expected overworld, the_nether, or the_end)"));
    }
    if crate::minimap::Size::named(&c.minimap.size).is_none() {
        return Err(format!("minimap.size: invalid value \"{}\" (expected small, medium, or large)", c.minimap.size));
    }
    if crate::minimap::corner_named(&c.minimap.corner).is_none() {
        return Err(format!("minimap.corner: invalid value \"{}\" (expected top-right, top-left, or top)", c.minimap.corner));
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
