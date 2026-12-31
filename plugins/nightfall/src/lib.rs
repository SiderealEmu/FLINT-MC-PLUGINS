//! Nightfall: no night is like the one before.
//!
//! - [`night`]: which night it is, by the moon and by chance, and how far it has come.
//! - [`looks`]: what both editions need for it: clocks and timelines for Java, fogs for Bedrock, a red moon for both.
//! - [`plugin`]: who sees what, and what a red moon does to monsters.
//! - [`config`]: the owner's settings.

pub mod config;
pub mod looks;
pub mod night;
pub mod plugin;

flint_plugin::export!(plugin::Nightfall);
impact::stated!();
