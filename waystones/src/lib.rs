//! Waystones for Flint: stones that players find, build and travel between.
//!
//! - [`content`]: the blocks, items, recipes, loot and models.
//! - [`plugin`]: the events, and what a click on a stone or with an item does.
//! - [`travel`]: getting a player (and who follows them) from one place to another.
//! - [`plates`]: warp plates, portals and the other things that run on a clock.
//! - [`screens`]: the lists and settings players see, on both editions.
//! - [`store`]: every stone and what each player knows, kept in the plugin's database.
//! - [`worldgen`]: stones in the wild and in villages.
//! - [`config`], [`cost`], [`data`], [`names`]: the settings, prices, item data, names.

mod advancements;
mod assets;
pub mod config;
pub mod content;
pub mod cost;
pub mod data;
pub mod names;
pub mod plates;
pub mod plugin;
pub mod screens;
pub mod store;
pub mod travel;
pub mod worldgen;

flint_plugin::export!(plugin::Waystones);
impact::stated!();
