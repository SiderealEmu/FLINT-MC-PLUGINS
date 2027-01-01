//! Bulwark: the armor one wears and the tools in one's hands on the screen, with how much they can still take.
//!
//! - `gear`: what there is to show of a player
//! - `sheet`: where each item stands, and the numbers below them
//! - `plugin`, `config`: events, the command and its menu, `config.toml`

pub mod config;
pub mod gear;
pub mod plugin;
pub mod sheet;

flint_plugin::export!(plugin::Bulwark);
impact::stated!();
