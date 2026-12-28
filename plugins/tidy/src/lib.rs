//! Tidy: sorts a player's inventory, and the chests they open.
//!
//! No game lets a server put a button on the inventory's own screen that both editions would have, so the
//! move is one that everybody can make there (quick.rs). The rest is on a screen of ours, `/sort menu`.

mod chest;
mod config;
mod order;
mod plugin;
mod quick;

flint_plugin::export!(plugin::Tidy);
impact::stated!();
