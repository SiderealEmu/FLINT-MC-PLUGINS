//! Test Bench for Flint: an item that opens a list of tests. An operator starts one with a button,
//! looks at what it does, and answers with buttons; the answers go into a file on the server.
//!
//! - `tests`: what a test is, and where they come from.
//! - `screens`: what each page says and what its buttons do.
//! - `plugin`: the command, the item, and running a test.

mod plugin;
pub mod screens;
pub mod tests;
