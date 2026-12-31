//! Seamless: blocks of one kind that stand side by side look like one piece. Glass is one clear pane, a
//! row of bookshelves is one long shelf, and sandstone has its rim only at the top.
//!
//! There are looks and nothing else: the world keeps its blocks, and nothing runs while the server does.

mod looks;

use flint_plugin::prelude::*;

struct Seamless;

impl Plugin for Seamless {
    fn content() -> Content {
        looks::files().into_iter().fold(Content::new(), |c, (path, text)| c.java_file(&path, text))
    }

    fn enable() -> Result<Self, String> {
        Ok(Seamless)
    }
}

flint_plugin::export!(Seamless);
impact::stated!();
