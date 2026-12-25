//! Earshot: sounds that know the walls around them.
//!
//! - [`trace`]: how a sound gets from where it is made to an ear: through walls, round corners, and
//!   back from the walls of a cave.
//! - [`blocks`]: what each kind of block does to sound.
//! - [`plugin`]: for now two rooms to listen in, in the `Tests` item of Test Bench.

pub mod blocks;
pub mod plugin;
pub mod trace;

flint_plugin::export!(plugin::Earshot);
