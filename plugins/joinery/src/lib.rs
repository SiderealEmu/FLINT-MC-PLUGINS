//! Joinery: furniture to craft, in every wood and every colour.
//!
//! - [`pieces`]: which pieces there are, and how those side by side join
//! - [`content`]: blocks, models and recipes
//! - [`shown`]: what lies on tables and shelves, and where
//! - [`config`], [`advancements`]: the owner's settings, the advancements
//! - [`plugin`]: the events

pub mod advancements;
pub mod config;
pub mod content;
#[path = "../../handiwork/src/item.rs"]
mod item;
pub mod pieces;
pub mod plugin;
#[path = "../../heft/src/shape.rs"]
#[allow(dead_code)]
mod shape;
pub mod shown;

pub const ID: &str = "joinery";

/// A block's id without its states: `joinery:oak_table`.
pub fn id_of(block: &str) -> &str {
    block.find('[').map_or(block, |end| &block[..end])
}

flint_plugin::export!(plugin::Joinery);
impact::stated!();
