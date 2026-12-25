//! Fathoms: the sea as a place of its own. Nine biomes under water, the animals and monsters in
//! them, places down there with a champion and two bosses, and what one needs to go: diving gear,
//! a scooter, a sonar, air bells, harpoons.
//!
//! - `waters`: the biomes and how they get into the world
//! - `files`, `list`: the world files and the places in them, both written by tools/fathoms
//! - `places`: how often which place is made
//! - `creatures`: who lives in the sea; `life`: how they come and what they do
//! - `foes`: the bosses and the champion; `fight`: what they do
//! - `gear`: items, blocks, recipes, ore and what chests hold of them; `dive`: what the gear does
//! - `config`: `config.toml` in the plugin's folder
//! - `world`, `rng`: small helpers
//! - `plugin`: events, discoveries, maps, trade and commands

pub mod config;
pub mod creatures;
pub mod dive;
pub mod fight;
pub mod files;
pub mod foes;
pub mod gear;
pub mod life;
pub mod list;
pub mod places;
pub mod plugin;
pub mod rng;
pub mod waters;
pub mod world;

/// The plugin's id, which its items' and mobs' names start with.
pub const ID: &str = "fathoms";

flint_plugin::export!(plugin::Fathoms);
impact::stated!();
