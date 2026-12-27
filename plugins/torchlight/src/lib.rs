//! Torchlight: light that moves with who or what carries it.
//!
//! - [`plugin`]: who carries light, and who is shown it.
//! - [`glow`]: how much light each item and mob gives.
//! - [`choose`]: which of the lights a player is told of.
//! - [`crowd`]: players who stand together are looked round once.
//! - [`quick`]: maps for what is looked up often.
//! - [`config`]: the owner's settings.
//!
//! The light is Flint's `show_lights`: each player's own game draws it, and the world stays as it is.

pub mod choose;
pub mod config;
// The crate of that name goes by the plugin API the others are built with, so its code is taken instead.
#[path = "../../../shared/crowd/src/lib.rs"]
pub mod crowd;
pub mod glow;
pub mod plugin;
pub mod quick;

flint_plugin::export!(plugin::Torchlight);
impact::stated!();
