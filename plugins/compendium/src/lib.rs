//! Compendium for Flint: a book in which players look up every item and recipe there is.
//!
//! - [`index`]: the items by category, and the search.
//! - [`groups`]: what the big categories are divided into.
//! - [`machines`]: recipes other plugins tell of (what their machines make).
//! - [`screens`]: what each page of the book shows, and what a press on it does.
//! - [`plugin`]: the item, the command and the clicks.

pub mod groups;
pub mod index;
pub mod machines;
pub mod plugin;
pub mod screens;

flint_plugin::export!(plugin::Compendium);
impact::stated!();
