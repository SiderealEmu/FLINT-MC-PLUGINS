//! Haversack: backpacks that are seen on their wearer's back, in four sizes, with upgrades.
//!
//! What is in a pack is not in the item. Each pack has a number of its own, and Flint keeps its things in
//! a stash under that number, which it saves together with the players. So nothing is written back and
//! forth, two people who look into one pack see the same things, and a copy of a pack (creative mode) is a
//! second way into the same things, not a second set of them.
//!
//! - `packs`: the tiers, the upgrades, and what an item says about the pack it is
//! - `things`: the items, models and recipes
//! - `inside`: what is in a pack, and what goes in and out by itself
//! - `plugin`: events, screens and commands
//! - `art`: the pictures (written by `tools/gen_haversack.py`)
//! - `config`, `advancements`

pub mod advancements;
pub mod art;
pub mod config;
pub mod inside;
#[path = "../../tidy/src/order.rs"]
pub mod order;
pub mod packs;
pub mod plugin;
pub mod things;

/// The plugin's id, which its items' names start with.
pub const ID: &str = "haversack";

flint_plugin::export!(plugin::Haversack);
impact::stated!();
