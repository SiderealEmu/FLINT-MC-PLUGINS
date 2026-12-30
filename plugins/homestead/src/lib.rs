//! Homestead: land that belongs to somebody.
//!
//! `land.rs` has the claims and who may do what in them, `guard.rs` what a click or a blow would do, `plugin.rs`
//! what players do and what is stopped, `screens.rs` the pages of `/claim`. What has to be stopped so that nobody
//! gets round it is as in the example `claims` of Flint's plugin kit.

mod advancements;
mod config;
mod guard;
mod land;
mod plugin;
mod screens;

flint_plugin::export!(plugin::Homestead);
impact::stated!();
