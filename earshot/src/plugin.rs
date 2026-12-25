//! Who hears what: everybody whose game is on this server, unless they switch it off for themselves.

use crate::engine::Engine;
use crate::stage::{self, Scene, Stage};
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};

const TESTS: [&str; 2] = [include_str!("../data/wall.toml"), include_str!("../data/cave.toml")];

#[derive(Default)]
pub struct Earshot {
    engine: Engine,
    stage: Option<Stage>,
    /// The timer runs.
    ticking: bool,
}

/// Where it is kept that somebody wants the game's own sounds.
fn off(player: &Player) -> String {
    format!("off.{}", player.uuid)
}

impl Earshot {
    fn welcome(&self, player: &Player) {
        if storage::get(&off(player)).is_none()
            && let Err(e) = player.shape_sounds(true)
        {
            warn!("the sounds of {} stay as they are: {e}", player.name);
        }
    }

    fn end(&mut self) {
        if let Some(s) = self.stage.take() {
            s.end();
        }
    }

    /// Has the timer come in the next tick, if there is something for it to do.
    fn wind(&mut self) {
        if !self.ticking && (self.engine.waits() || self.stage.is_some()) {
            server::schedule(1, 0);
            self.ticking = true;
        }
    }

    fn switch(&self, player: &Player) -> Result<bool, String> {
        let on = storage::get(&off(player)).is_some();
        match on {
            true => storage::delete(&off(player)),
            false => storage::set(&off(player), "1")?,
        }
        player.shape_sounds(on)?;
        Ok(on)
    }
}

impl Plugin for Earshot {
    fn content() -> Content {
        macro_rules! recordings {
            ($($name:literal)*) => {
                [$(($name, include_bytes!(concat!("../assets/", $name, ".ogg")).as_slice()),)*]
            };
        }
        let all = recordings!("hum_left" "hum_right" "rumble_left" "rumble_right");
        all.iter().fold(Content::new(), |c, (name, ogg)| c.sound(CustomSound::new(name, ogg).category(SoundCategory::Ambient)))
    }

    fn enable() -> Result<Self, String> {
        Command::new("earshot").description("Realistic sounds for you, on or off").usage("/earshot").register()?;
        stage::tidy();
        for t in TESTS {
            server::publish("testbench:test", t);
        }
        let earshot = Earshot::default();
        server::online_players().iter().for_each(|p| earshot.welcome(p));
        Ok(earshot)
    }

    fn disable(&mut self) {
        self.end();
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        self.welcome(&player);
        Outcome::Allow
    }

    fn on_sounds(&mut self, sounds: Vec<HeardSound>, hearers: Vec<Hearer>) -> SoundsOutcome {
        let change = self.engine.sounds(&sounds, &hearers);
        self.wind();
        if change.is_empty() { SoundsOutcome::Allow } else { SoundsOutcome::Change(change) }
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.ticking = false;
        self.engine.go_on();
        if let Some(stage) = &self.stage {
            stage.tick(&mut self.engine);
        }
        self.wind();
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.engine.forget(player.id);
        if self.stage.as_mut().is_some_and(|s| s.has(player.id) && s.leaves(player.id)) {
            self.end();
        }
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            for t in TESTS {
                server::publish("testbench:test", t);
            }
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let word = args.first().map_or("", String::as_str);
        let Some(player) = sender.player() else {
            match word {
                "stop" => self.end(),
                _ => server::reply("Only a player can listen."),
            }
            return Outcome::Allow;
        };
        // (Rooms to listen in are for whoever may build.)
        match Scene::named(word).filter(|_| player.is_op(2)) {
            Some(scene) => {
                self.end();
                match Stage::build(player, scene) {
                    Ok(stage) => {
                        self.stage = Some(stage);
                        self.wind();
                        server::reply("§aListen: first as the game plays it, then with the walls.");
                    }
                    Err(why) => server::reply(&format!("§c{why}")),
                }
            }
            None if word == "stop" && player.is_op(2) => self.end(),
            None => match self.switch(player) {
                Ok(true) => server::reply("§aRealistic sounds are on for you."),
                Ok(false) => server::reply("§eRealistic sounds are off for you. §7/earshot switches them on again."),
                Err(why) => server::reply(&format!("§c{why}")),
            },
        }
        Outcome::Allow
    }
}
