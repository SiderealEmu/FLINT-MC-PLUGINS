//! Wildlands for Flint: about ninety new overworld biomes, made of vanilla blocks only.
//!
//! - [`list`]: every biome, in the words of [`biome`].
//! - [`climate`]: where each lies.
//! - [`trees`], [`shapes`]: the trees and rock formations.
//! - [`pack`]: all of it as the files a data pack would hold.
//! - [`tags`]: what the game's biome tags say of the biomes ours are like.
//! - [`config`], [`plugin`]: the owner's settings, and what the server calls.
//! - [`made`]: those files, made when the plugin is built.
//! - [`json`]: small helpers that write those files' parts.

pub mod advancements;
pub mod biome;
pub mod climate;
pub mod config;
pub mod json;
pub mod list;
pub mod made;
pub mod pack;
pub mod plugin;
pub mod shapes;
pub mod tags;
pub mod trees;

flint_plugin::export!(plugin::Wildlands);
impact::stated!();
