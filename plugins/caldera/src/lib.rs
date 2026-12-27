//! Caldera: volcanoes that erupt.
//!
//! - `files`: the volcanoes, drawn by `tools/caldera/gen.py`; `content`: how many there are, and smoke and sounds
//! - `flow`: which way lava goes
//! - `smoke`, `flung`: the smoke, and what flies out of the crater
//! - `land`: what the ground is made of, and changing it
//! - `eruption`: one eruption from the first tremor until the lava is cold
//! - `show`: what of it is seen, heard and felt
//! - `mountains`: the volcanoes the plugin knows
//! - `raise`: a volcano that a command raises
//! - `config`, `advancements`, `rng`: `config.toml`, the advancements, the dice
//! - `plugin`: events, chance and commands

pub mod advancements;
pub mod config;
pub mod content;
pub mod eruption;
pub mod files;
pub mod flow;
pub mod flung;
pub mod land;
pub mod mountains;
pub mod plugin;
pub mod raise;
pub mod rng;
pub mod show;
pub mod smoke;

/// (These crates are built for another version of Flint's API.)
#[path = "../../../shared/feats/src/lib.rs"]
#[allow(dead_code)]
pub mod feats;
#[path = "../../../shared/worlds/src/lib.rs"]
#[allow(dead_code)]
mod worlds;

pub const ID: &str = "caldera";

flint_plugin::export!(plugin::Caldera);
impact::stated!();
