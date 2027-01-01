//! Saga: The Long Quiet, a story to play through in any world. `story` has what is written in
//! `story/*.toml`, `goal` what quests can ask for, `progress` the rules of getting on in them;
//! none of these know the server. The rest does: `land` finds and builds, `shape` makes the village's land fit for it, `taken` knows
//! what may be a player's, `village` is the Hearth, `places` where in the world things are, `homes` the houses of the players' own, `people` who stands where, `screens` what
//! they say and the journal, `fights` the waves, `sky` the weather and the seasons of other plugins, `finale` the end, and `plugin` holds it together.

mod advancements;
mod calm;
mod config;
mod content;
mod doors;
mod echoes;
mod fights;
mod finale;
mod goal;
mod guard;
mod homes;
mod land;
mod people;
mod places;
mod plugin;
mod progress;
mod rng;
mod screens;
mod shape;
mod shop;
mod shows;
mod sky;
mod smoke;
mod story;
mod taken;
mod village;
mod works;

flint_plugin::export!(plugin::Saga);
impact::stated!();
