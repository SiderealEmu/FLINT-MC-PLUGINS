//! Powderkeg: weapons that work with gunpowder.
//!
//! - `arms`: the hand guns, what is thrown and what is loaded, with their items, words and recipes
//! - `ordnance`: the guns that stand on the ground: cannon, mortar, swivel gun, rocket rack
//! - `battery`: all that happens after the trigger: bullets, what flies, blasts, kegs and burning powder
//! - `crew`: loading, aiming and firing what stands on the ground or on a ship
//! - `smoke`: smoke as lumps of blocks
//! - `content`, `art`: what players are shown and hear (drawn by the scripts in `tools/powderkeg`)
//! - `loot`: where guns are found
//! - `config`, `advancements`, `rng`: `config.toml`, the advancements, the dice
//! - `plugin`: events and commands

pub mod advancements;
pub mod arms;
pub mod art;
pub mod battery;
pub mod config;
pub mod content;
pub mod crew;
pub mod loot;
pub mod ordnance;
pub mod plugin;
pub mod rng;
pub mod smoke;

#[path = "../../../shared/feats/src/lib.rs"]
#[allow(dead_code)]
pub mod feats;

/// The plugin's id, which its items' names start with.
pub const ID: &str = "powderkeg";

/// The name of one of our own, from an id that may have a state behind it.
pub fn own(id: &str) -> Option<&str> {
    id.split('[').next()?.strip_prefix(ID)?.strip_prefix(':')
}

flint_plugin::export!(plugin::Powderkeg);
impact::stated!();
