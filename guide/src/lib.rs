//! Guide for Flint: a menu with the server's plugins, what each adds, and the owner's
//! switches for them.
//!
//! - `pages`: what is told about each plugin, and where that comes from.
//! - `folder`: which plugins there are, and what switching one off stops.
//! - `hub`: the main menu, its item and Java's G key.
//! - `screens`: what each page of the menu says and what its buttons do.
//! - `plugin`: the command, the answers and the switching.

pub mod advancements;
pub mod folder;
pub mod hub;
pub mod pages;
pub mod screens;
pub mod tutorials;
mod plugin;
