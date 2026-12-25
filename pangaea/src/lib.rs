//! Pangaea: continents and deep oceans, mountain ranges that run for thousands of blocks,
//! and the rivers under them. See [`terrain`].

pub mod advancements;
pub mod config;
pub mod df;
pub mod terrain;

use config::Config;
use flint_plugin::prelude::*;

struct Pangaea;

fn load_config() -> Config {
    let (c, problems) = Config::parse(&flint_plugin::config_text(config::DEFAULT));
    for p in problems {
        flint_plugin::warn!("config.toml, {p}");
    }
    c
}

impl Plugin for Pangaea {
    fn content() -> Content {
        terrain::files(&load_config()).into_iter().fold(feats::content(Content::new(), "pangaea", "minecraft:block/stone", &advancements::all()), |c, f| {
            let text = f.json.to_string();
            if f.merge { c.merge_world_file(&f.path, text) } else { c.world_file(&f.path, text) }
        })
    }

    fn enable() -> Result<Self, String> {
        // Read again: what `content` has to say about the file is not heard yet.
        load_config();
        Ok(Pangaea)
    }
}

flint_plugin::export!(Pangaea);
impact::stated!();
