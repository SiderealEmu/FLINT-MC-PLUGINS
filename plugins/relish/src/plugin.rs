//! Events and the command.

use crate::bars::{Hearts, Hunger};
use crate::config::Config;
use crate::lines::{self, Signs};
use crate::meal::{self, Belly, Food};
use crate::pictures;
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::collections::HashMap;

const LOOK_TEST: &str = include_str!("../testbench/relish.toml");
/// Ticks between two looks at everybody.
const EVERY: u32 = 4;
/// So many looks later it is tried again for whom could not be shown a picture: their resource pack may be on its way.
const TRY_AGAIN: u32 = 10;
const HUNGER: &str = "hunger";
const HEARTS: &str = "hearts";

/// What a player has on the screen.
#[derive(Default)]
struct Shown {
    hunger: Option<Hunger>,
    hearts: Option<Hearts>,
    /// Looks to leave out.
    wait: u32,
}

pub struct Relish {
    cfg: Config,
    foods: HashMap<String, Food>,
    shown: HashMap<i32, Shown>,
    /// Whether the game lets a full belly heal. Asked now and then.
    heals: bool,
    looks: u32,
}

fn off_key(p: &Player) -> String {
    format!("off:{}", p.uuid)
}

fn belly(p: &Player) -> Option<Belly> {
    server::get_hunger(p.id).map(|h| Belly { food: h.food, saturation: h.saturation, exhaustion: h.exhaustion })
}

/// Whether they ride something whose hearts Java shows in place of the hunger bar.
fn rides_a_mount(p: &Player) -> bool {
    server::vehicle(p.id).and_then(server::get_entity).is_some_and(|v| v.max_health > 0.0)
}

impl Relish {
    fn look(&mut self, p: &Player) {
        let shown = self.shown.entry(p.id).or_insert_with(|| Shown { wait: if storage::get(&off_key(p)).is_some() { u32::MAX } else { 0 }, ..Shown::default() });
        if shown.wait > 0 {
            if shown.wait != u32::MAX {
                shown.wait -= 1;
            }
            return;
        }
        let has_bars = matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0;
        let (mut hunger, mut hearts) = (None, None);
        if let Some(b) = has_bars.then(|| belly(p)).flatten() {
            let held = p.held_item.as_ref().and_then(|i| self.foods.get(&i.id)).copied();
            hunger = Hunger::of(b, held).filter(|_| !rides_a_mount(p));
            hearts = Hearts::of(p.health, p.max_health, b, held, self.heals);
        }
        if shown.hunger != hunger {
            match put(p, HUNGER, hunger.map(|h| h.picture())) {
                true => shown.hunger = hunger,
                false => shown.wait = TRY_AGAIN,
            }
        }
        if shown.hearts != hearts {
            match put(p, HEARTS, hearts.map(|h| h.picture())) {
                true => shown.hearts = hearts,
                false => shown.wait = TRY_AGAIN,
            }
        }
    }

    fn switch(&mut self, p: &Player, on: bool) -> Result<(), String> {
        if on {
            storage::delete(&off_key(p));
            self.shown.remove(&p.id);
        } else {
            storage::set(&off_key(p), 1)?;
            put(p, HUNGER, None);
            put(p, HEARTS, None);
            self.shown.insert(p.id, Shown { wait: u32::MAX, ..Shown::default() });
        }
        Ok(())
    }
}

/// Shows a picture or takes it away. False if they can't see any (yet).
fn put(p: &Player, id: &str, picture: Option<ScreenPicture>) -> bool {
    match picture {
        Some(picture) => server::show_picture(p.id, id, &picture).is_ok(),
        None => {
            server::hide_picture(p.id, id);
            true
        }
    }
}

/// Points as the drumsticks and hearts one counts on the screen.
fn signs(points: f32) -> String {
    let n = (points * 5.0).round() / 10.0;
    if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.1}") }
}

impl Plugin for Relish {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Relish".into(), ..info }
    }

    fn content() -> Content {
        // (`enable` says what is wrong with the file.)
        let cfg = Config::load().unwrap_or_default();
        let content = lines::icons().fold(Content::new().pictures(), Content::icon);
        if cfg.pictures { pictures::changes().fold(content, Content::picture_change) } else { content }
    }

    fn enable() -> Result<Relish, String> {
        let cfg = Config::load()?;
        let foods: HashMap<String, Food> = server::items()
            .into_iter()
            .filter_map(|i| i.food.map(|f| (Food { nutrition: f.nutrition, saturation: f.saturation, always: f.always_edible, heals: meal::effects_heal(&i.id) }, i.id)))
            .map(|(food, id)| (id, food))
            .collect();
        if cfg.lines {
            let signs = Signs::load();
            for (id, f) in &foods {
                if let Err(e) = server::set_item_lines(id, &signs.lines(f.nutrition, f.saturation)) {
                    warn!("no lines for {id}: {e}");
                }
            }
        }
        Command::new("relish").description("How well fed you are, and the signs on your hunger bar").usage("/relish [on | off]").register()?;
        if cfg.bars {
            server::schedule(EVERY, EVERY);
        }
        server::publish("testbench:test", LOOK_TEST);
        Ok(Relish { cfg, foods, shown: HashMap::new(), heals: true, looks: 0 })
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        if self.looks % 25 == 0 {
            let rule = server::game_rule("natural_health_regeneration");
            self.heals = rule.as_deref() != Some("false");
        }
        self.looks = self.looks.wrapping_add(1);
        for p in server::online_players() {
            self.look(&p);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.shown.remove(&player.id);
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            server::publish("testbench:test", LOOK_TEST);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let CommandSender::Player(p) = sender else {
            server::reply("Only players eat");
            return Outcome::Allow;
        };
        match args.first().map(String::as_str) {
            None => {
                if let Some(b) = belly(&p) {
                    server::reply(&format!("§7Hunger §f{}§7 of 10, saturation §f{}§7, health §f{}§7 of {}", signs(b.food as f32), signs(b.saturation), signs(p.health), signs(p.max_health)));
                }
            }
            Some("on" | "off") if !self.cfg.bars => server::refuse("The signs on the hunger bar are switched off on this server"),
            Some(word @ ("on" | "off")) => match self.switch(&p, word == "on") {
                Ok(()) => server::reply(if word == "on" { "Your hunger bar shows saturation and what food gives" } else { "Your hunger bar looks as the game made it" }),
                Err(e) => server::refuse(&e),
            },
            Some(_) => server::refuse("/relish [on | off]"),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let typed = args.last().map_or("", String::as_str);
        (args.len() <= 1).then(|| ["on", "off"].into_iter().filter(|o| o.starts_with(typed)).map(String::from).collect())
    }
}
