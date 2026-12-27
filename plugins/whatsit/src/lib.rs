//! Whatsit for Flint: a line at the top of the screen that says what a player looks at.
//!
//! - [`plugin`]: finding what each player looks at, and showing it.
//! - [`names`]: what blocks and mobs are called.
//! - [`facts`]: the tool a block needs, and how far a crop or a furnace is.
//! - [`config`]: the owner's settings and each player's own.

pub mod config;
pub mod facts;
pub mod names;
pub mod plugin;

flint_plugin::export!(plugin::Whatsit);
impact::stated!();
