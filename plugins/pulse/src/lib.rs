//! Pulse: the server's real tick rate, live on the screen, and what else there is to measure.
//!
//! - `pace`: counts ticks against the clock
//! - `show`: the panel at the side and the page, as words
//! - `plugin`: events, commands, settings

pub mod pace;
pub mod plugin;
pub mod show;

flint_plugin::export!(plugin::Pulse);
impact::stated!();
