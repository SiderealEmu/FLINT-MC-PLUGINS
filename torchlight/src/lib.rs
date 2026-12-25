//! Torchlight: light that moves with who or what carries it.
//!
//! - [`plugin`]: who carries light, and who is shown it.
//! - [`glow`]: how much light each item and mob gives.
//! - [`choose`]: which of the lights a player is told of.
//! - [`config`]: the owner's settings.
//!
//! The light is Flint's `show_lights`: each player's own game draws it, and the world stays as it is.

pub mod choose;
pub mod config;
pub mod glow;
pub mod plugin;

flint_plugin::export!(plugin::Torchlight);
