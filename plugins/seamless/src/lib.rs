//! Seamless: blocks of one kind that stand side by side look like one piece. Glass is one clear pane, a
//! row of bookshelves is one long shelf, and sandstone has its rim only at the top.
//!
//! There are looks and nothing else: the world keeps its blocks, and nothing runs while the server does.

mod config;
mod looks;
mod panes;

use flint_plugin::{config_text, prelude::*, warn};

struct Seamless;

impl Plugin for Seamless {
    fn content() -> Content {
        // (The file is not there yet at the first start: then all is as by default.)
        let (config, _) = config::read(&std::fs::read_to_string(config::FILE).unwrap_or_default());
        looks::files(&config).into_iter().fold(Content::new(), |c, (path, text)| c.java_file(&path, text))
    }

    fn enable() -> Result<Self, String> {
        if let (_, Some(why)) = config::read(&config_text(config::DEFAULT)) {
            warn!("{why}");
        }
        Ok(Seamless)
    }
}

flint_plugin::export!(Seamless);
impact::stated!();
