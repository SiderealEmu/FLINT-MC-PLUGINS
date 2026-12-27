//! Tells the Guide when a Bedrock player does an emote; the Guide opens its main menu.
//!
//! This is a plugin of its own only because it needs a newer Flint than the others. Once they
//! are all built for plugin API 0.86 or newer, the Guide can hear of emotes itself.

use flint_plugin::prelude::*;

struct Emotes;

impl Plugin for Emotes {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Menu Emote")
    }

    fn enable() -> Result<Self, String> {
        Ok(Emotes)
    }

    /// The emote itself goes on: other players see it.
    fn on_emote(&mut self, player: Player, _emote: String) -> Outcome {
        server::publish("guide:emote", &player.uuid);
        Outcome::Allow
    }
}

flint_plugin::export!(Emotes);
impact::stated!();
