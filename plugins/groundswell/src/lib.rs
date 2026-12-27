//! Groundswell for Flint: waves on the oceans.
//!
//! Each player is shown the sea round them with its water standing higher or lower, block by block,
//! as the waves go by. It is the game's own water, so it looks like the rest of the sea whatever
//! draws it, on Java and Bedrock alike. The world itself never changes.
//!
//! - [`coast`]: where the open sea is, and how high it runs there.
//! - [`swell`]: how high the sea is where and when.
//! - [`ride`]: what a boat does on it.
//! - [`water`]: which blocks a height is made of.
//! - [`foam`]: the white tops of high ones.
//! - [`wind`]: how high the weather lets them run.
//! - [`config`]: the owner's settings.
//! - [`plugin`]: putting it all on the sea round the players.

pub mod coast;
pub mod config;
/// (The crate itself is built for another version of Flint's API.)
#[path = "../../../shared/crowd/src/lib.rs"]
pub mod crowd;
pub mod foam;
pub mod plugin;
pub mod ride;
pub mod swell;
pub mod water;
pub mod wind;

flint_plugin::export!(plugin::Groundswell);
impact::stated!();
