//! Pastimes: small things to do with the world that is there already. Sit on a chair, hold your
//! hands to the fire, knock before you go in.
//!
//! - `seats`: which blocks one can sit on, and which way one looks then
//! - `doors`: the other half of a double door, and what a knock sounds like
//! - `crops`: what is ripe, and what is planted again
//! - `animals`: who likes to be petted
//! - `shelf`: what is in the books on a shelf
//! - `clicks`: which clicks and blows the server tells of
//! - `config`, `advancements`: the owner's settings, the advancements
//! - `plugin`: events, and who sits where

pub mod advancements;
pub mod animals;
pub mod clicks;
pub mod config;
pub mod crops;
pub mod doors;
pub mod plugin;
pub mod seats;
pub mod shelf;

pub const ID: &str = "pastimes";

/// A block's id without its states: `minecraft:oak_stairs`.
pub fn id_of(block: &str) -> &str {
    block.split('[').next().unwrap_or(block)
}

flint_plugin::export!(plugin::Pastimes);
impact::stated!();
