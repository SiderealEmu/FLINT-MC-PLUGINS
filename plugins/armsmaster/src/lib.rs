//! Armsmaster: fighting with more to it. Eighteen kinds of weapons, each with its own reach, its
//! own three blows in a row and a special move; a roll out of harm's way; and famous arms that lie
//! in the places other plugins make and with the bosses they keep.
//!
//! - `arms`: the kinds, the famous ones, their items and recipes
//! - `art`: the pictures (written by `tools/armsmaster/gen_art.py`)
//! - `reach`: whom a blow meets
//! - `loot`: where arms are found
//! - `moves`: how long each animation takes (written by `tools/armsmaster/gen_moves.py`)
//! - `config`: `config.toml` in the plugin's folder
//! - `rng`: the dice
//! - `fight`: blows, special moves, rolls and arrows
//! - `rest`: the line on the screen that says when one can roll again
//! - `plugin`: events and commands

pub mod advancements;
pub mod arms;
pub mod art;
pub mod config;
pub mod fight;
pub mod loot;
pub mod moves;
pub mod plugin;
pub mod reach;
pub mod rest;
pub mod rng;

/// The plugin's id, which its items' names start with.
pub const ID: &str = "armsmaster";

flint_plugin::export!(plugin::Armsmaster);
impact::stated!();
