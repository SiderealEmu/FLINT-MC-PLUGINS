//! Earshot: sounds that know the walls around them.
//!
//! - [`trace`]: how a sound gets from where it is made to an ear: through walls, round corners, and
//!   back from the walls of a cave.
//! - [`land`]: the blocks round the listeners, and [`blocks`]: what each kind of block does to sound.
//! - [`engine`]: which sounds are on their way to whom, and what they hear instead.
//! - [`stage`]: two rooms to compare in, in the `Tests` item of Test Bench.
//! - [`plugin`]: who has it on.

pub mod blocks;
pub mod engine;
pub mod land;
pub mod plugin;
pub mod stage;
pub mod trace;

flint_plugin::export!(plugin::Earshot);
impact::stated!();
