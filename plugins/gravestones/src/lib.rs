//! Gravestones: what you had when you died waits for you there.
//!
//! - `plugin`: events, commands, and what goes on once a second near a grave
//! - `store`: the graves and what is in them, in the plugin's database
//! - `place`: where a stone can stand
//! - `content`, `config`, `advancements`: its looks, `config.toml`, the advancements
//!
//! The things are in the database and not in the block, so a lost block loses nothing: the stone is put
//! up again when its owner comes near.

pub mod advancements;
pub mod config;
pub mod content;
pub mod place;
pub mod plugin;
pub mod store;

flint_plugin::export!(plugin::Gravestones);
impact::stated!();
