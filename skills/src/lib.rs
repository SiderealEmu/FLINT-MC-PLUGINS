//! Skills for Flint: play the game, level up, unlock perks.
//!
//! The pure parts (`data`, `xp`, `config`, `items`, `treasure`) hold the rules and make no
//! Flint calls; `cargo test` tests them. The rest talks to the server.

pub mod config;
pub mod data;
pub mod items;
pub mod treasure;
pub mod xp;

pub mod advancements;
pub mod brewing;
pub mod combat;
pub mod commands;
pub mod content;
pub mod crafting;
pub mod fishing;
pub mod gather;
pub mod party;
pub mod placed;
pub mod plugin;
pub mod screens;
pub mod store;
pub mod ui;
pub mod util;

flint_plugin::export!(plugin::Skills);
impact::stated!();
