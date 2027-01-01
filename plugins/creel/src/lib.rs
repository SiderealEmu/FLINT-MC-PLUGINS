//! Creel: fishing with more to it. Many kinds of fish, each with its waters, hours and weather, a
//! fight to bring the strong ones in, bait and tackle, and a log of all that was caught.
//!
//! - [`water`]: what kind of water a hook lies in, and what the sky is like over it
//! - [`fish`]: every kind of fish, and which one bites
//! - [`fight`]: the fight with a hooked fish, as plain numbers
//! - [`gear`]: bait, lines, reels and hooks
//! - [`log`]: what one angler has caught, and the records of the server
//! - [`content`]: items, recipes, tags
//! - [`screens`]: the log
//! - [`config`], [`advancements`]: the owner's settings, the advancements
//! - [`plugin`]: the events

pub mod advancements;
pub mod art;
pub mod config;
pub mod content;
pub mod fight;
pub mod fish;
pub mod gear;
pub mod log;
pub mod plugin;
pub mod rng;
pub mod screens;
pub mod water;

pub const ID: &str = "creel";

flint_plugin::export!(plugin::Creel);
impact::stated!();
