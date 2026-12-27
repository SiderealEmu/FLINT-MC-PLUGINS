//! Seasons: a year that goes round.
//!
//! - [`calendar`]: which day it is, and what that makes of the season.
//! - [`biomes`]: which biomes have seasons.
//! - [`looks`]: what grass and leaves look like in each part of the year.
//! - [`snow`]: where snow and ice lie in a chunk, and where they melt.
//! - [`crops`]: which crops rest in winter.
//! - [`config`]: the owner's settings.
//! - [`plugin`]: all of it at work.
//!
//! The land stays what it is. Biomes put on looks (Flint's `set_biome_looks`), so both editions
//! draw other colours and it snows where it is cold, and only snow and ice are really laid.

pub mod biomes;
pub mod calendar;
pub mod config;
pub mod crops;
pub mod looks;
pub mod plugin;
pub mod snow;
// Crates that go by the plugin API the other plugins are built with: their code is taken instead.
#[allow(dead_code)]
#[path = "../../../shared/titles/src/lib.rs"]
mod titles;
#[path = "../../../shared/worlds/src/lib.rs"]
mod worlds;

flint_plugin::export!(plugin::Seasons);
impact::stated!();
