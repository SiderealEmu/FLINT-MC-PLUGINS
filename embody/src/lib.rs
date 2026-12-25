//! Embody: players see their own body when they look down.
//!
//! Flint draws it on both editions (`Content::own_body`): on Bedrock with the server's resource
//! pack, on Java with the companion mod. This plugin asks for it, and remembers who does not
//! want it.

use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};

struct Embody;

fn off_key(uuid: &str) -> String {
    format!("off/{uuid}")
}

fn is_off(p: &Player) -> bool {
    storage::get(&off_key(&p.uuid)).is_some()
}

/// What `/body` and what stands behind it does for somebody who has the body off or on.
fn wanted(args: &[&str], off: bool) -> Result<bool, &'static str> {
    match args {
        [] | ["toggle"] => Ok(off),
        ["on"] => Ok(true),
        ["off"] => Ok(false),
        _ => Err("Use /body, /body on or /body off."),
    }
}

fn answer(shown: bool, edition: Edition) -> &'static str {
    match (shown, edition) {
        (false, _) => "§7You no longer see your own body when you look down. §f/body§7 brings it back.",
        (true, Edition::Bedrock) => "§aLook down: there are your own legs. §f/body§a turns it off again.",
        (true, Edition::Java) => "§aLook down: there are your own legs, if your game has the Flint companion mod. §f/body§a turns it off again.",
    }
}

impl Plugin for Embody {
    fn content() -> Content {
        Content::new().own_body()
    }

    fn enable() -> Result<Self, String> {
        Command::new("body").description("See your own body when you look down, or not").usage("/body [on | off]").register()?;
        // (After a reload there are players already.)
        for p in server::online_players() {
            p.show_own_body(!is_off(&p));
        }
        Ok(Embody)
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        if is_off(&player) {
            player.show_own_body(false);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            server::reply("Only a player has a body to look at.");
            return Outcome::Allow;
        };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let shown = match wanted(&args, is_off(&p)) {
            Ok(shown) => shown,
            Err(why) => {
                server::reply(why);
                return Outcome::Allow;
            }
        };
        let key = off_key(&p.uuid);
        if shown {
            storage::delete(&key);
        } else if let Err(e) = storage::set(&key, "1") {
            warn!("cannot save whether {} sees their body: {e}", p.name);
        }
        p.show_own_body(shown);
        server::reply(answer(shown, p.edition));
        Outcome::Allow
    }
}

flint_plugin::export!(Embody);
impact::stated!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_turns_it_over_or_says_which() {
        assert_eq!((wanted(&[], true), wanted(&[], false)), (Ok(true), Ok(false)));
        assert_eq!((wanted(&["on"], false), wanted(&["off"], true)), (Ok(true), Ok(false)));
        assert!(wanted(&["sideways"], false).is_err());
    }
}
