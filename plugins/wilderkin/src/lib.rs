//! Wilderkin: animals in the lands they belong to, a few of them out of legends, and more to do
//! with them than to milk them.
//!
//! - [`species`]: every animal: where it lives, its temper, what it eats and gives
//! - [`land`]: what kind of land a biome is
//! - [`content`]: the animals, the items, the recipes
//! - [`wild`]: brings animals to the land around players, and what they do by themselves
//! - [`habits`]: what each eats, whom it hunts, when it sleeps
//! - [`life`]: how they eat, drink, hunt, fight and play
//! - [`homes`]: caves, burrows and nests, and who lives in them
//! - [`scenes`]: any of that right away, for look tests
//! - [`bonds`]: feeding, befriending, riding, brushing, tricks and gifts
//! - [`sky`]: what the plugins for seasons and weather say
//! - [`notes`]: the field notes, and who has seen what
//! - [`config`], [`advancements`]: the owner's settings, the advancements
//! - [`world`]: small questions about the world
//! - [`plugin`]: the events

pub mod advancements;
pub mod bonds;
pub mod config;
pub mod content;
pub mod habits;
pub mod homes;
pub mod land;
pub mod life;
pub mod notes;
pub mod plugin;
pub mod scenes;
pub mod sky;
pub mod species;
pub mod wild;
pub mod world;

pub const ID: &str = "wilderkin";

flint_plugin::export!(plugin::Wilderkin);
impact::stated!();
