//! Create for Flint: a port of the Create mod to Flint's plugin API.
//!
//! The pure parts (`kinetics`, `recipes`, `blocks`) have no Flint calls and are tested
//! with `cargo test`. The rest talks to the server.

pub mod assembly;
pub mod cargo;
pub mod compendium;
pub mod sandpaper;
pub mod trainmap;
pub mod visuals;
pub mod adv_data;
pub mod advancements;
pub mod coupling;
pub mod blueprint;
pub mod blocks;
pub mod cardboard;
pub mod creative;
pub mod worldgen;
pub mod crafter;
pub mod bearing;
pub mod contraption;
pub mod gantry;
pub mod nixie;
pub mod piston;
pub mod pulley;
pub mod redstone;
pub mod whistle;
pub mod seat;
pub mod elevator;
pub mod cart;
pub mod display;
pub mod train;
pub mod cannon;
pub mod symmetry;
pub mod diving;
pub mod controller;
pub mod filter;
pub mod extendo;
pub mod clipboard;
pub mod toolbox;
pub mod schematic;
pub mod palette;
pub mod wheels;
pub mod gadgets;
mod shine;
pub mod packages;
pub mod logistics;
pub mod chainconv;
pub mod interfaces;
pub mod attrfilter;
pub mod diodes;
pub mod shops;
pub mod copper;
pub mod data;
pub mod kinetics;
pub mod recipes;

pub mod content;
pub mod machines;
pub mod plugin;
mod processing;
mod deployer;
mod inv;
mod belt;
mod chute;
mod funnel;
mod vault;
mod arm;
mod tunnel;
mod ejector;
mod fluids;
mod steam;
mod sequencer;
mod turntable;
pub mod state;
pub mod world;

flint_plugin::export!(plugin::Create);
