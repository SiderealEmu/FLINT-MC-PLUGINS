//! Groundswell for Flint: waves on the oceans.
//!
//! The open sea round players is covered by blocks of water that rise and sink with the waves. They
//! are models that lie on the sea, so the world's own water never changes, and Java and Bedrock
//! draw it alike.
//!
//! - [`coast`]: where the open sea is, and how high it runs there.
//! - [`swell`]: how high the sea is where and when.
//! - [`ride`]: what a boat does on it.
//! - [`content`]: the models.
//! - [`config`]: the owner's settings.
//! - [`plugin`]: putting it all on the sea round the players.

pub mod coast;
pub mod config;
pub mod content;
pub mod plugin;
pub mod ride;
pub mod swell;

flint_plugin::export!(plugin::Groundswell);
