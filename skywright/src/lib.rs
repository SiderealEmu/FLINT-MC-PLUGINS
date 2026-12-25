//! Skywright: ships made of blocks that fly or drive on wheels, for Flint.
//!
//! `air`, `blocks`, `hull` and `flight` are plain Rust with no Flint calls and are tested with
//! `cargo test`; the rest talks to the server.

mod air;
pub mod blocks;
pub mod deck;
pub mod flight;
pub mod hull;
mod orders;

pub mod advancements;
pub mod content;
mod course;
mod near;
pub mod plugin;
pub mod store;
pub mod world;

flint_plugin::export!(plugin::Skywright);
impact::stated!();
