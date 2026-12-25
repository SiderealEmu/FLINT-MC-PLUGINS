//! Landmarks: things to find, from a camp by the road to a monolith as high as a mountain, on
//! land, at sea, in the sky and below the ground. They are world files (`data`, made by
//! `tools/landmarks`); who lives in them, and what they leave, is played here.
//!
//! - `files`, `list`: the world files and the places in them, both written by the generator
//! - `places`: how often which place is made, and words about places
//! - `foes`: the nine bosses and the eight champions, and which attacks they know
//! - `gear`: items, recipes and what chests hold of them
//! - `config`: `config.toml` in the plugin's folder
//! - `rng`: the dice
//! - `plugin`: events, discoveries, the gear's powers and commands
//! - `fight`: what bosses and champions do
//! - `works`: what moves in some places, with Create and Skywright (`engines`: the list of it)

pub mod config;
pub mod engines;
pub mod fight;
pub mod files;
pub mod foes;
pub mod gear;
pub mod list;
pub mod mend;
pub mod places;
pub mod plugin;
pub mod rng;
pub mod works;

/// The plugin's id, which its items' and mobs' names start with.
pub const ID: &str = "landmarks";

flint_plugin::export!(plugin::Landmarks);
impact::stated!();
