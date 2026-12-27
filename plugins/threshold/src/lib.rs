//! Threshold: portals you see through and walk through.
//!
//! - `gate`: an opening in the world, and how places before it lie to places behind the one it leads to
//! - `view`: what a player sees through a gate, as blocks to show in place of the real ones
//! - `land`: the blocks of both sides, kept while somebody looks
//! - `ghosts`: the mobs and players of the other side
//! - `plugin`: events, the key, walking through; `store`, `content`, `config`: what their names say
//!
//! Games draw one world only. So the other side is shown *behind* the opening with blocks that only this player sees,
//! no farther out than the frame hides, and it follows their eyes.

pub mod behind;
pub mod config;
pub mod content;
pub mod gate;
pub mod ghosts;
pub mod land;
pub mod plugin;
pub mod store;
pub mod view;

flint_plugin::export!(plugin::Threshold);
impact::stated!();
