//! Broadside: ships with crews of their own.
//!
//! The ships are Tidewright's: this plugin puts them to sea and gives orders at the wheel, and Tidewright sails them.
//! Their guns are Powderkeg's, which is told who fires what at whom. Without Powderkeg the crews shoot arrows.
//!
//! - `ships`: the six kinds of ship, and their drawings (made by `tools/broadside/ships.py`)
//! - `folk`: the kinds of sailor (made by `tools/broadside/crew.py`), and what they say
//! - `sail`: which way to steer, as plain numbers
//! - `vessel`: one ship at sea: where she is, whom she is after, and how she sails there
//! - `hands`: what each of her crew does: steer, load, aim, fire, fight off boarders
//! - `fleet`: all ships at sea: when one turns up, meets another, sinks or is taken
//! - `talk`: the captain's screen: news, trade, favours
//! - `loot`: what lies in the chests of a ship that was taken or sunk
//! - `config`, `advancements`, `content`, `rng`: the settings, the advancements, items and mobs, the dice
//! - `plugin`: events and commands

pub mod advancements;
pub mod config;
pub mod content;
pub mod fleet;
pub mod folk;
pub mod hands;
pub mod loot;
pub mod plugin;
pub mod rng;
pub mod sail;
pub mod ships;
pub mod talk;
pub mod vessel;

/// The plugin's id, which its items' and mobs' names start with.
pub const ID: &str = "broadside";

flint_plugin::export!(plugin::Broadside);
impact::stated!();
