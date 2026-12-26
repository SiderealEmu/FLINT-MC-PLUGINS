//! Cumulus for Flint: clouds made of blocks in place of the game's flat ones.
//!
//! The server's packs leave the picture of the game's own clouds empty, on both editions. In their
//! place stand plugin models, each a whole cloud, enlarged until one of its boxes is blocks wide. The
//! game glides them along by itself, so a drifting cloud costs the server a message every half minute.
//!
//! - [`shape`]: what a cloud looks like.
//! - [`sky`]: where clouds are, and which.
//! - [`plugin`]: showing them to each player.
//! - [`config`]: the owner's settings.

pub mod config;
pub mod plugin;
pub mod shape;
pub mod sky;
pub mod storms;

flint_plugin::export!(plugin::Cumulus);
impact::stated!();
