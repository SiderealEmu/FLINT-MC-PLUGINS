//! Farsight: look closer, through a spyglass with several strengths or without one.
//!
//! Flint does the zooming (`Player::set_zoom`, `Player::set_spyglass`), except for Bedrock's spyglass, which
//! gets another angle of view from `/camera`. This plugin says how near, by the one button that everybody has
//! free while they look through something: sneak.

mod config;
mod steps;

use config::{Config, Who};
use flint_plugin::prelude::*;
use flint_plugin::{config_text, storage, warn};
use std::collections::HashMap;
use steps::Sneak;

const SPYGLASS: &str = "minecraft:spyglass";
/// What the game's own spyglass does.
const FULL: f32 = 10.0;
/// The most Bedrock's game shows without one.
const BEDROCK: f32 = 2.0;
/// Ticks the view takes to come nearer.
const GLIDE: u32 = 6;

struct Farsight {
    cfg: Config,
    /// How strong each player's spyglass is, if not as the game's.
    spyglass: HashMap<i32, f32>,
    /// Who sees things nearer without one.
    zoomed: HashMap<i32, f32>,
    sneaks: HashMap<i32, Sneak>,
    /// Bedrock players: when they last began to sneak.
    began: HashMap<i32, u64>,
    /// Bedrock players whose spyglass has another strength than the game's, while they look through it, by name.
    looking: HashMap<i32, String>,
    /// Looks whether they still do.
    watch: Option<u32>,
}

fn key(p: &Player) -> String {
    format!("spyglass/{}", p.uuid)
}

fn looks_through(id: i32) -> bool {
    server::item_in_use(id).is_some_and(|u| u.item.id == SPYGLASS)
}

/// Bedrock's own `/camera`, for one player. (It takes no UUID, and an Xbox name may have a space in it.)
fn camera(name: &str, what: &str) {
    if let Err(e) = server::run_quietly(&format!("camera @a[name=\"{name}\"] {what}")) {
        warn!("/camera {what}: {e}");
    }
}

impl Farsight {
    fn may_zoom(&self, mode: GameMode) -> bool {
        match self.cfg.zoom {
            Who::Everyone => true,
            Who::Nobody => false,
            Who::Creative => matches!(mode, GameMode::Creative | GameMode::Spectator),
        }
    }

    fn strengths(&self, p: &Player) -> &[f32] {
        if p.edition == Edition::Bedrock { &self.cfg.bedrock_spyglass } else { &self.cfg.spyglass }
    }

    /// Sets how strong a spyglass is that they look through. Flint does it for Java's game; Bedrock's makes the
    /// angle of view it has narrower while somebody looks through one, so it is given another meanwhile.
    fn set_strength(&mut self, p: &Player, times: f32) {
        if p.edition == Edition::Java {
            return p.set_spyglass((times < FULL).then_some(times));
        }
        match steps::angle(times) {
            Some(degrees) => {
                camera(&p.name, &format!("fov_set {degrees} 0.2 linear"));
                self.looking.insert(p.id, p.name.clone());
                if self.watch.is_none() {
                    self.watch = Some(server::schedule(2, 2));
                }
            }
            None => {
                if self.looking.remove(&p.id).is_some() {
                    camera(&p.name, "fov_clear");
                }
            }
        }
    }

    /// Who has put the spyglass away, or something else in their hand, sees as ever again.
    fn look_after(&mut self) {
        self.looking.retain(|&id, name| {
            let looks = looks_through(id);
            if !looks {
                camera(name, "fov_clear");
            }
            looks
        });
        if self.looking.is_empty() {
            self.watch.take().into_iter().for_each(server::cancel_task);
        }
    }

    /// Their spyglass is as strong as they had it last.
    fn remember(&mut self, p: &Player) {
        let saved = storage::get(&key(p)).and_then(|t| t.parse::<f32>().ok());
        if let Some(times) = saved.filter(|t| self.strengths(p).contains(t) && *t != FULL) {
            self.spyglass.insert(p.id, times);
            if p.edition == Edition::Java {
                self.set_strength(p, times);
            }
        }
    }

    fn turn_spyglass(&mut self, p: &Player) {
        let now = self.spyglass.get(&p.id).copied().unwrap_or(FULL);
        let times = steps::next(self.strengths(p), now);
        if times == FULL {
            self.spyglass.remove(&p.id);
        } else {
            self.spyglass.insert(p.id, times);
        }
        self.set_strength(p, times);
        if let Err(e) = storage::set(&key(p), &times.to_string()) {
            warn!("cannot save how strong the spyglass of {} is: {e}", p.name);
        }
        p.play_sound("minecraft:item.spyglass.use");
        p.send_action_bar(&format!("§f{}", steps::said(times)));
    }

    /// See everything `times` as near, or as ever.
    fn zoom(&mut self, p: &Player, times: Option<f32>) {
        let most = if p.edition == Edition::Bedrock { BEDROCK } else { FULL };
        let times = times.map(|t| t.min(most)).filter(|t| *t > 1.0);
        match times {
            Some(t) => {
                self.zoomed.insert(p.id, t);
                p.set_zoom(t, GLIDE);
                p.send_action_bar(&format!("§f{}§7  Sneak to change", steps::said(t)));
            }
            None => {
                if self.zoomed.remove(&p.id).is_some() {
                    p.set_zoom(1.0, GLIDE);
                    p.send_action_bar("");
                }
            }
        }
    }

    fn turn_zoom(&mut self, p: &Player, now: f32) {
        // (All that is stronger than Bedrock's game shows is the same there.)
        let next = if p.edition == Edition::Bedrock && now >= BEDROCK { None } else { steps::next_or_off(&self.cfg.steps, now) };
        self.zoom(p, next);
    }
}

impl Plugin for Farsight {
    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&config_text(config::DEFAULT)).unwrap_or_else(|e| {
            warn!("config.toml: {e}. Going on with the usual settings.");
            Config::default()
        });
        Command::new("zoom").description("See things nearer, or as ever again").usage("/zoom [1.5 to 10 | off]").register()?;
        // Clicks count only with a spyglass.
        server::hear_with("on_interact", &[SPYGLASS])?;
        let mut this = Farsight {
            cfg,
            spyglass: HashMap::new(),
            zoomed: HashMap::new(),
            sneaks: HashMap::new(),
            began: HashMap::new(),
            looking: HashMap::new(),
            watch: None,
        };
        // (After a reload there are players already.)
        for p in server::online_players() {
            this.remember(&p);
        }
        Ok(this)
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        self.remember(&player);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.spyglass.remove(&player.id);
        self.zoomed.remove(&player.id);
        self.sneaks.remove(&player.id);
        self.began.remove(&player.id);
        self.looking.remove(&player.id);
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, _hand: Hand, item: Option<ItemStack>, _block: Option<BlockPos>) -> Outcome {
        if item.is_some_and(|i| i.id == SPYGLASS) {
            // One thing brings the view nearer at a time.
            self.zoom(&player, None);
            let times = self.spyglass.get(&player.id).copied().unwrap_or(FULL);
            if player.edition == Edition::Bedrock && !self.looking.contains_key(&player.id) {
                self.set_strength(&player, times);
            }
            player.send_action_bar(&format!("§f{}§7  Sneak to change", steps::said(times)));
        }
        Outcome::Allow
    }

    fn on_toggle_sneak(&mut self, player: Player, sneaking: bool) -> Outcome {
        let (tick, bedrock) = (server::current_tick(), player.edition == Edition::Bedrock);
        let began = if bedrock && sneaking { self.began.insert(player.id, tick) } else { self.began.remove(&player.id) };
        if !steps::pressed(bedrock, sneaking, began, tick) {
            return Outcome::Allow;
        }
        if looks_through(player.id) {
            self.turn_spyglass(&player);
            return Outcome::Allow;
        }
        if let Some(&now) = self.zoomed.get(&player.id) {
            self.turn_zoom(&player, now);
            return Outcome::Allow;
        }
        if !sneaking || !self.may_zoom(player.game_mode) {
            return Outcome::Allow;
        }
        let now = Sneak { at: tick, place: [player.location.x, player.location.z] };
        if steps::twice(self.sneaks.insert(player.id, now), now, bedrock) {
            self.sneaks.remove(&player.id);
            let first = self.cfg.steps.first().copied();
            self.zoom(&player, first);
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.look_after();
        Outcome::Allow
    }

    fn disable(&mut self) {
        // (Flint ends what it does itself.)
        self.looking.values().for_each(|name| camera(name, "fov_clear"));
    }

    fn on_game_mode_change(&mut self, player: Player, mode: GameMode) -> Outcome {
        if !self.may_zoom(mode) {
            self.zoom(&player, None);
        }
        Outcome::Allow
    }

    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        self.zoom(&player, None);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            server::reply("Only a player has eyes to zoom with.");
            return Outcome::Allow;
        };
        if !self.may_zoom(p.game_mode) {
            server::reply(match self.cfg.zoom {
                Who::Nobody => "The zoom is off on this server. A spyglass works.",
                _ => "The zoom is for creative mode. In survival, look through a spyglass.",
            });
            return Outcome::Allow;
        }
        let zoomed = self.zoomed.contains_key(&p.id);
        match args.first().map(String::as_str) {
            None if zoomed => self.zoom(&p, None),
            None => {
                let first = self.cfg.steps.first().copied();
                self.zoom(&p, first);
            }
            Some("off") => self.zoom(&p, None),
            Some(n) => match n.trim_end_matches('x').parse::<f32>() {
                Ok(t) if (1.0..=FULL).contains(&t) => self.zoom(&p, Some(t)),
                _ => server::reply("Use /zoom, /zoom 4 (up to 10) or /zoom off."),
            },
        }
        Outcome::Allow
    }
}

flint_plugin::export!(Farsight);
impact::stated!();
