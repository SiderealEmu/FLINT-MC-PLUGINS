//! Lastlight: a new End beyond the dragon, with lands, creatures, places and bosses of its
//! own. The land is world files (`data`, made by `tools/lastlight`); who lives in it, and what
//! can be found there, is played here. The dragon's island stays the game's own.
//!
//! - `files`, `list`: the world files and the places in them, both written by the generator
//! - `blocks`: the blocks and plants the land is made of
//! - `land`: the names of the lands
//! - `places`: how often which place is made, and words about directions
//! - `beasts`: the creatures and the stronger ones among them
//! - `foes`: the bosses and champions, and which attacks they know
//! - `fight`: what bosses and champions do
//! - `gear`: items, recipes and what chests hold of them
//! - `config`: `config.toml` in the plugin's folder
//! - `rng`: the dice
//! - `plugin`: events, discoveries, the gear's powers and commands

pub mod beasts;
pub mod blocks;
pub mod config;
pub mod fight;
pub mod files;
pub mod foes;
pub mod gear;
pub mod land;
pub mod list;
pub mod places;
pub mod plugin;
pub mod rng;

/// The plugin's id, which its items' and mobs' names start with.
pub const ID: &str = "lastlight";

flint_plugin::export!(plugin::Lastlight);
impact::stated!();
