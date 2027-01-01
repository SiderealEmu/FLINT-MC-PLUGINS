//! Tempest: weather that is somewhere. Storms form, drift with the wind and pass, and what is in
//! their way feels them.
//!
//! - [`storms`]: the storms and the wind, apart from any world.
//! - [`plugin`]: the beat of it all, commands and what other plugins are told.
//! - [`feel`]: what one player sees, hears and feels.
//! - [`ground`]: lightning, crops and snow.
//! - [`funnel`]: tornadoes, what they pull along and what they tear up.
//! - [`trees`]: leaves that fly off in the wind.
//! - [`tools`]: the weather vane and the barometer.
//! - [`looks`]: pictures, sounds, fogs, blocks.
//! - [`config`]: the owner's settings.

pub mod advancements;
pub mod chart;
pub mod config;
// The crates of these names go by the plugin API the others are built with, so their code is taken instead.
#[path = "../../../shared/crowd/src/lib.rs"]
#[allow(dead_code)]
pub mod crowd;
#[path = "../../../shared/feats/src/lib.rs"]
#[allow(dead_code)]
pub mod feats;
pub mod feel;
pub mod funnel;
pub mod ground;
pub mod looks;
pub mod plugin;
pub mod storms;
pub mod tools;
pub mod trees;
#[path = "../../../shared/worlds/src/lib.rs"]
#[allow(dead_code)]
pub mod worlds;

pub const ID: &str = "tempest";

/// The part of a block state before its properties.
pub fn id_of(block: &str) -> &str {
    block.split_once('[').map_or(block, |(id, _)| id)
}

flint_plugin::export!(plugin::Tempest);
impact::stated!();
