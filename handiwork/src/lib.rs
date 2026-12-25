//! Handiwork for Flint: workbenches have depth, and show what lies in them and on them.
//!
//! - [`bench`]: the kinds of benches, and where on each of them its items lie.
//! - [`item`]: writing an item down as a display's data wants it.
//! - [`shape`]: how large each item is, and how it lies (Heft's).
//! - [`content`]: the parts that stand out of the blocks, as models.
//! - [`plugin`]: the benches in the world, and what players see of them.
//! - [`config`]: the owner's settings.

pub mod bench;
pub mod config;
pub mod content;
pub mod item;
pub mod plugin;
// (Heft is built with another version of Flint's API, so the file is shared, not the crate.)
#[path = "../../heft/src/shape.rs"]
pub mod shape;

flint_plugin::export!(plugin::Handiwork);
impact::stated!();
