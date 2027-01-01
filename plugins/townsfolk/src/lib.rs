//! Townsfolk: villages of eighteen kinds in four sizes, on land, afloat and below the ground,
//! and the people in them. The villages are world files (`data`, made by `tools/townsfolk`).
//!
//! - `files`, `list`: the world files and the kinds of villages, both written by the generator
//! - `folk`, `folk_list`: the people and the guards as mobs; the list is written by the generator
//! - `towns`: how often which village is made, and what villages are called
//! - `names`, `talk`, `goods`: what people are called, what they say, and what they sell besides
//! - `config`: `config.toml` in the plugin's folder
//! - `rng`: the dice
//! - `plugin`: events, discoveries, maps and commands

pub mod config;
pub mod files;
pub mod folk;
pub mod folk_list;
pub mod goods;
pub mod list;
pub mod names;
pub mod plugin;
pub mod rng;
pub mod shelter;
pub mod talk;
pub mod towns;

/// The plugin's id, which its mobs' names start with.
pub const ID: &str = "townsfolk";

flint_plugin::export!(plugin::Townsfolk);
impact::stated!();
