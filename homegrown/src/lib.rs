//! Homegrown: farming with more to it. New crops, seasons for all of them, soil that tires, and
//! greenhouses where the seasons do not matter.
//!
//! - [`crops`]: every crop, and whether it grows at a place
//! - [`climate`]: which biomes are hot, mild or cold
//! - [`sky`]: what the plugins for seasons and weather say
//! - [`soil`]: what the ground remembers of the last harvests
//! - [`house`]: whether a room is a greenhouse
//! - [`content`]: blocks, items, recipes, and what grows wild
//! - [`screens`]: the almanac
//! - [`config`], [`advancements`]: the owner's settings, the advancements
//! - [`plugin`]: the events

pub mod advancements;
pub mod climate;
pub mod config;
pub mod content;
pub mod crops;
pub mod house;
pub mod plugin;
pub mod screens;
pub mod sky;
pub mod soil;

pub const ID: &str = "homegrown";

/// A block's id without its states: `minecraft:wheat`.
pub fn id_of(block: &str) -> &str {
    block.find('[').map_or(block, |end| &block[..end])
}

flint_plugin::export!(plugin::Homegrown);
impact::stated!();
