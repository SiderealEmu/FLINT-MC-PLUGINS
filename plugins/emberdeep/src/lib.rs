//! Emberdeep: a new Nether. Its land, biomes and buildings are world files (`data`, made by
//! `tools/emberdeep`); the monsters, bosses and gear in it are played here.
//!
//! - `files`: the list of world files
//! - `gear`: items, recipes and what chests hold of them
//! - `elites`: the stronger monsters of each biome
//! - `bosses`: the three bosses and what they do
//! - `places`: names of biomes and buildings
//! - `config`: `config.toml` in the plugin's folder
//! - `rng`: the dice
//! - `plugin`: events, fights, the gear's powers and commands

pub mod bosses;
pub mod config;
pub mod elites;
pub mod files;
pub mod gear;
pub mod places;
pub mod plugin;
pub mod rng;

/// The plugin's id, which its items' names start with.
pub const ID: &str = "emberdeep";

flint_plugin::export!(plugin::Emberdeep);
impact::stated!();
