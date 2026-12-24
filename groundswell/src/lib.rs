//! Groundswell for Flint: waves on the oceans.
//!
//! A wave is made of blocks and moves as blocks would: it is here, and then it is one block on.
//! It is a model (or a row of them) that stands on the sea, so the world's own water never
//! changes, and Java and Bedrock draw it alike.
//!
//! - [`coast`]: where the open sea is, and how high it runs there.
//! - [`shape`]: how high each model is where.
//! - [`roll`]: how a wave rises, runs and breaks.
//! - [`ride`]: what a boat does on it.
//! - [`content`]: the models.
//! - [`config`]: the owner's settings.
//! - [`plugin`]: putting it all on the sea round the players.

pub mod coast;
pub mod config;
pub mod content;
pub mod plugin;
pub mod ride;
pub mod rng;
pub mod roll;
pub mod shape;

flint_plugin::export!(plugin::Groundswell);
