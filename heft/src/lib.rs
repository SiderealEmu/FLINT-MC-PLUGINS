//! Heft for Flint: dropped items tumble, land and lie on the ground, and have a weight.
//!
//! - [`plugin`]: the items in the world, and the pictures of them that players see.
//! - [`shape`]: how large each item is, and how it lies.
//! - [`weight`]: how heavy each item is, and what it sounds like when it lands.
//! - [`snbt`]: reading an item's saved data.
//! - [`config`]: the owner's settings.

pub mod config;
pub mod plugin;
pub mod shape;
pub mod snbt;
pub mod weight;

flint_plugin::export!(plugin::Heft);
impact::stated!();
