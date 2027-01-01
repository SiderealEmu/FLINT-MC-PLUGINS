//! Events, commands, and what each player chose.
//!
//! Every tick only the clock and the world's count of ticks are read. All else is asked for once a second or less, and only
//! while somebody looks. Nothing here needs the world in one piece, so it goes on ticking on several cores.

use crate::pace::Pace;
use crate::show::{self, Counts};
use flint_plugin::prelude::*;
use flint_plugin::{settings, storage, warn};
use panels::{Panels, Press};
use std::collections::HashMap;
use std::time::Instant;

const LOOK_TEST: &str = include_str!("../testbench/pulse.toml");
const BOARD_UI: &str = include_str!("../../../shared/sidebar/scoreboards.json");
/// Seconds between two counts of what is in the worlds.
const COUNT_EVERY: f64 = 5.0;

struct Here {
    edition: Edition,
    /// The live panel is on their screen, and with these lines.
    live: bool,
    shown: Vec<String>,
}

pub struct Pulse {
    began: Instant,
    pace: Pace,
    players: HashMap<i32, Here>,
    panels: Panels,
    /// Whose page shows how it is measured.
    reading: Vec<i32>,
    counts: Counts,
    counted: Option<f64>,
    /// The second of the clock that was drawn last.
    drawn: u64,
}

fn key(p: &Player) -> String {
    format!("live/{}", p.uuid)
}

impl Pulse {
    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn meet(&mut self, p: &Player) {
        let live = storage::get(&key(p)).map_or_else(|| settings::toggle("everyone"), |t| t == "on");
        self.players.insert(p.id, Here { edition: p.edition, live, shown: Vec::new() });
    }

    /// Brings the counts up to date. The entities take the longest, so they are not counted anew each time.
    fn count(&mut self) {
        let now = self.now();
        self.counts.stopped = self.pace.stopped(now);
        // (That one is the clock since the server began, 50 ms each: no count of ticks, but right for this.)
        self.counts.uptime = server::current_tick() / 20;
        self.counts.bedrock = self.players.values().filter(|h| h.edition == Edition::Bedrock).count();
        self.counts.java = self.players.len() - self.counts.bedrock;
        if self.counted.is_none_or(|at| now - at >= COUNT_EVERY) {
            self.counted = Some(now);
            // (With a distance a selector looks at one world only.)
            let of = |d: DimensionInfo| (show::world(&d.id), server::count_entities("@e[type=!player,distance=0..]", d.dimension.at(0.0, 0.0, 0.0), None).unwrap_or(0));
            self.counts.entities = server::dimensions().into_iter().map(of).collect();
        }
    }

    /// The live panel, for all who have it.
    fn draw(&mut self) {
        if !self.players.values().any(|h| h.live) {
            return;
        }
        self.count();
        let side = show::side(&self.pace, &self.counts);
        for (id, h) in self.players.iter_mut().filter(|(_, h)| h.live) {
            let lines = show::with_ping(side.clone(), server::ping(*id));
            if lines != h.shown && server::set_sidebar(*id, show::TITLE, &lines).is_ok() {
                h.shown = lines;
            }
        }
    }

    fn live(&mut self, p: &Player, on: bool) {
        let Some(h) = self.players.get_mut(&p.id) else { return };
        h.live = on;
        h.shown.clear();
        if !on {
            p.clear_sidebar();
        }
        if let Err(e) = storage::set(&key(p), if on { "on" } else { "off" }) {
            warn!("cannot save what {} chose: {e}", p.name);
        }
        self.draw();
    }

    fn page(&mut self, p: &Player) {
        self.count();
        self.reading.retain(|id| *id != p.id);
        let live = self.players.get(&p.id).is_some_and(|h| h.live);
        let panel = show::page(&self.pace, &self.counts, server::ping(p.id), live);
        if let Err(e) = self.panels.show(p, panel) {
            warn!("cannot show {} the screen: {e}", p.name);
        }
    }
}

impl Plugin for Pulse {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Pulse").settings([Setting::toggle("everyone", false, "Show the live panel to every player who hasn't turned it on or off.")])
    }

    fn content() -> Content {
        panels::content(Content::new().bedrock_file("ui/scoreboards.json", BOARD_UI), "pulse", &[], &panels::looks::MACHINE)
    }

    fn enable() -> Result<Self, String> {
        Command::new("tps").description("Show the server's tick rate live on the screen").usage("/tps [on | off]").register()?;
        Command::new("pulse").description("Show the server's tick rate, players, and entities").usage("/pulse").register()?;
        server::schedule(1, 1);
        let _ = server::publish("testbench:test", LOOK_TEST);
        let counts = Counts { version: server::get_server_info().version, ..Counts::default() };
        let mut pulse = Pulse { began: Instant::now(), pace: Pace::default(), players: HashMap::new(), panels: Panels::default(), reading: Vec::new(), counts, counted: None, drawn: 0 };
        server::online_players().iter().for_each(|p| pulse.meet(p));
        Ok(pulse)
    }

    fn on_timer(&mut self, _task: u32) {
        let now = self.now();
        self.pace.tick(now, server::game_time());
        if now as u64 != self.drawn {
            self.drawn = now as u64;
            self.draw();
        }
    }

    fn on_join(&mut self, p: Player) {
        if self.players.is_empty() {
            // An empty server may sleep, and that is not slowness.
            self.pace.forget();
        }
        self.meet(&p);
    }

    fn on_quit(&mut self, p: Player) {
        self.players.remove(&p.id);
        self.reading.retain(|id| *id != p.id);
        self.panels.forget(p.id);
    }

    fn on_settings_change(&mut self, _settings: Vec<String>) {
        for p in server::online_players() {
            let was = self.players.get(&p.id).is_some_and(|h| h.live);
            self.meet(&p);
            if was && !self.players[&p.id].live {
                p.clear_sidebar();
            }
        }
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) {
        if topic == "testbench:tests?" {
            let _ = server::publish("testbench:test", LOOK_TEST);
        }
    }

    fn on_command(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            self.count();
            server::reply(&show::plain(&self.pace, &self.counts).join("\n"));
            return Outcome::Allow;
        };
        let word = args.first().map(String::as_str);
        match (command.as_str(), word) {
            ("pulse", None) => self.page(&p),
            ("tps", None | Some("on" | "off")) => {
                let on = word.map_or_else(|| !self.players.get(&p.id).is_some_and(|h| h.live), |w| w == "on");
                self.live(&p, on);
                server::reply(if on { "Live server stats enabled. Run /tps again to hide them, or /pulse for more." } else { "Live server stats disabled." });
            }
            ("tps", _) => server::refuse("Usage: /tps [on | off]"),
            _ => server::refuse("Usage: /pulse"),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, command: String, args: Vec<String>) -> Option<Vec<String>> {
        let typed = args.last().map_or("", String::as_str);
        (command == "tps" && args.len() <= 1).then(|| ["on", "off"].into_iter().filter(|o| o.starts_with(typed)).map(String::from).collect())
    }

    fn on_form_response(&mut self, p: Player, form: u32, response: FormResponse) {
        let Some(press) = self.panels.answered(&p, form, &response) else { return };
        let reading = self.reading.contains(&p.id);
        match press {
            Press::Foot(0) if !reading => {
                let on = !self.players.get(&p.id).is_some_and(|h| h.live);
                self.live(&p, on);
                self.page(&p);
            }
            Press::Foot(2) if !reading => {
                self.reading.push(p.id);
                if let Err(e) = self.panels.show(&p, show::how()) {
                    warn!("cannot show {} the screen: {e}", p.name);
                }
            }
            Press::Closed => self.reading.retain(|id| *id != p.id),
            _ => self.page(&p),
        }
    }
}
