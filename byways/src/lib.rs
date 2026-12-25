//! Byways: things that happen to whoever is on the road. Somebody calls out, a light falls from
//! the sky, a horse without its rider gallops past.
//!
//! - `stage`: what an encounter is played with. Each is an `async fn` that reads like a script:
//!   it says a line, waits, asks, and goes on from the answer. The plugin polls it every beat.
//! - `scenes`: the encounters
//! - `land`: the ground they stand on
//! - `past`: what each player has met, and what they did
//! - `director`: when something happens to whom, and where
//! - `content`, `advancements`, `config`, `rng`: skins and mobs, the advancements, `config.toml`, the dice
//! - `plugin`: events, the journal and commands

pub mod advancements;
pub mod config;
pub mod content;
pub mod director;
pub mod land;
pub mod past;
pub mod plugin;
pub mod rng;
pub mod scenes;
pub mod stage;

pub const ID: &str = "byways";

flint_plugin::export!(plugin::Byways);
impact::stated!();
