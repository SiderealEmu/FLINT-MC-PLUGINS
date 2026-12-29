//! Relish: what food does for you, where the game itself keeps quiet about it.
//!
//! - `meal`: hunger, saturation and health after a bite, in numbers
//! - `bars`: the pictures over the hunger bar and the hearts
//! - `lines`: the signs under the name of every food
//! - `pictures`: the food's new pictures
//! - `plugin`, `config`: events and the command, `config.toml`

pub mod bars;
pub mod config;
pub mod lines;
pub mod meal;
pub mod pictures;
pub mod plugin;

flint_plugin::export!(plugin::Relish);
impact::stated!();
