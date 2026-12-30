//! Regalia: armour, talismans and magic gear that players learn one after the other.
//!
//! - `things`: everything there is to learn, and the items and recipes that go with it
//! - `art`: the pictures (written by `tools/gen_regalia.py`)
//! - `wearer`: what one player knows and wears, and how it is written down
//! - `magic`: what sets, talismans and spells do
//! - `screens`: the codex and the pouch
//! - `config`: `config.toml` in the plugin's folder
//! - `advancements`, `rng`: the advancements, the dice
//! - `plugin`: events and commands

pub mod advancements;
pub mod art;
pub mod config;
pub mod magic;
pub mod plugin;
pub mod rng;
pub mod screens;
pub mod things;
pub mod wearer;

/// The plugin's id, which its items' names start with.
pub const ID: &str = "regalia";

flint_plugin::export!(plugin::Regalia);
impact::stated!();
