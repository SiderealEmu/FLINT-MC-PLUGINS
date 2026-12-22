//! Compendium for Flint: a book in which players look up every item and recipe there is.
//!
//! - [`index`]: the items by category, and the search.
//! - [`machines`]: recipes other plugins tell of (what their machines make).
//! - [`screens`]: what each page of the book shows, and what its slots do.
//! - [`plugin`]: the item, the command and the clicks.

pub mod index;
pub mod machines;
pub mod plugin;
pub mod screens;

flint_plugin::export!(plugin::Compendium);
