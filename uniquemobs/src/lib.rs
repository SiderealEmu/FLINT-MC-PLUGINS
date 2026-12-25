//! Unique Mobs: the undead get faces and clothes of their own, and now and then one of them
//! is a mini-boss with a name, its own gear, traits and loot.
//!
//! - `art`: pictures (recolouring, icons, baby shapes, custom heads)
//! - `looks`: the wardrobe, as items of the plugin's own, and who may wear what
//! - `bosses`: the mini-bosses, their tiers, traits and loot
//! - `config`: `config.toml` in the plugin's folder
//! - `rng`: the dice
//! - `plugin`: events, commands and the bosses' fights

pub mod advancements;
pub mod art;
pub mod bosses;
pub mod config;
pub mod looks;
pub mod plugin;
pub mod rng;

flint_plugin::export!(plugin::UniqueMobs);
impact::stated!();
