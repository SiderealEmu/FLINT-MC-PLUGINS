//! Undergrowth: more and fuller small plants. The grass, flowers, moss, coral and roots there are stand thicker on
//! their blocks, in land that is long explored too, and new land has more of them, a few biomes very many.
//!
//! The looks are a resource pack and the plants are part of the land as it is made: nothing runs while the server does.

mod config;
mod land;
mod looks;

use flint_plugin::{config_text, prelude::*, warn};

struct Undergrowth;

impl Plugin for Undergrowth {
    fn content() -> Content {
        // (The file is not there yet at the first start: then all is as by default.)
        let (config, _) = config::read(&std::fs::read_to_string(config::FILE).unwrap_or_default());
        let c = looks::files(&config.looks).into_iter().fold(Content::new(), |c, (path, bytes)| c.java_file(&path, bytes));
        land::add(c, &config.land)
    }

    fn enable() -> Result<Self, String> {
        if let (_, Some(why)) = config::read(&config_text(config::DEFAULT)) {
            warn!("{why}");
        }
        Ok(Undergrowth)
    }
}

flint_plugin::export!(Undergrowth);
impact::stated!();
