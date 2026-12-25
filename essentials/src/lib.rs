//! Essentials for Flint: the commands a server needs every day. Homes, warps, teleport
//! requests, kits, an economy, chat, mail, moderation, jails, admin tools and signs, for
//! Java and Bedrock players alike.
//!
//! It covers the ground EssentialsX covers on Bukkit servers, and shares its command names
//! where there is no better one, but it is its own work: EssentialsX is GPL-3.0, and none
//! of its code or text is in here.

mod chat;
mod commands;
mod config;
mod items;
mod plugin;
mod protect;
mod signs;
mod snbt;
mod store;
mod teleport;
mod text;
mod world;

pub use plugin::Essentials;

flint_plugin::export!(Essentials);
impact::stated!();
