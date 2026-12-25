//! Tidewright: boats and submarines made of blocks, for Flint.
//!
//! `blocks`, `hull`, `known` and `sea` are plain Rust with no Flint calls and are tested with
//! `cargo test`; the rest talks to the server.

pub mod blocks;
pub mod hull;
pub mod known;
pub mod sea;

pub mod advancements;
pub mod content;
pub mod plugin;
pub mod power;
pub mod ship;
pub mod store;

flint_plugin::export!(plugin::Tidewright);
impact::stated!();
