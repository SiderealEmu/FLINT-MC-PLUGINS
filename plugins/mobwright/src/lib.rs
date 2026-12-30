//! Mobwright: mobs and bosses of a server's own.
//!
//! A mob is a small file (`def`), and what it can do is a table (`acts`). `store` reads and writes the
//! files, `fight` does what is in the table, `live` looks after those in the world and `places` after
//! where they come back, and `screens` is the workshop in the game.

mod acts;
mod def;
mod fight;
mod live;
mod places;
mod plugin;
mod rng;
mod screens;
mod store;

flint_plugin::export!(plugin::Mobwright);
impact::stated!();
