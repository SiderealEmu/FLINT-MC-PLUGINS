//! Events, the journal and commands.

use crate::config::Config;
use crate::director::{self, TOGETHER, Way};
use crate::land::flat;
use crate::past::Past;
use crate::rng::Rng;
use crate::scenes::{Place, SCENES, Scene, named};
use crate::stage::{BEAT, clock, Event, Leaver, Play, Stage, Who};
use crate::{advancements, content};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use panels::{Body, Card, Panel, Panels, Press, Tone};
use peril::Peril;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

thread_local! {
    /// The other plugins of this server, and the settings, for whoever asks from within an encounter.
    static OTHERS: RefCell<HashSet<String>> = RefCell::default();
    static SETTINGS: RefCell<Config> = RefCell::default();
    /// The season, and the biomes that have one, as Seasons told it last.
    static SEASON: RefCell<Season> = RefCell::default();
    /// The wind over the overworld, as Tempest told it last: read only by those who ask.
    static WIND: RefCell<String> = RefCell::default();
}

/// Whether another plugin runs on this server.
pub fn runs(plugin: &str) -> bool {
    OTHERS.with_borrow(|o| o.contains(plugin))
}

/// The settings, as they are now.
pub fn settings() -> Config {
    SETTINGS.with_borrow(Config::clone)
}

#[derive(Default, serde::Deserialize)]
struct Season {
    season: String,
    #[serde(default)]
    biomes: HashSet<String>,
}

/// The season at a place. None: there are none on this server, or not in this biome.
pub fn season(at: &Location) -> Option<String> {
    SEASON.with_borrow(|s| (at.dimension == Dimension::Overworld && !s.season.is_empty() && s.biomes.contains(&server::biome(at.block()))).then(|| s.season.clone()))
}

/// Where the wind blows to (x and z, 1 long together), and how strong it is, 0 to 1.
pub fn wind() -> (f64, f64, f64) {
    WIND.with_borrow(|w| read_wind(w)).unwrap_or((0.8, 0.6, 0.3))
}

fn read_wind(told: &str) -> Option<(f64, f64, f64)> {
    let w: serde_json::Value = serde_json::from_str(told).ok()?;
    let of = |k: &str| w.get(k)?.as_f64();
    let (x, z, strength) = (of("x")?, of("z")?, of("strength")?);
    let far = x.hypot(z);
    (far > 0.01).then(|| (x / far, z / far, strength.clamp(0.0, 1.0)))
}

/// A player is at a place with an encounter of its own.
struct Visit {
    site: &'static str,
    /// When the game last said so.
    seen: u64,
    /// When somebody shows up there, if at all.
    due: Option<u64>,
}

/// So long after a visit the same kind of place counts as a new one.
const VISIT: u64 = 12_000;

/// One encounter that takes place now.
struct Running {
    scene: &'static Scene,
    stage: Stage,
    play: Play,
    /// Beats for which its player has been too far away.
    left: u32,
}

/// A player who is online.
struct Traveller {
    past: Rc<RefCell<Past>>,
    way: Way,
    visit: Option<Visit>,
    /// Until when a kind of place is not new to them.
    been: HashMap<&'static str, u64>,
    /// They came by waystone, and somebody follows them at this time.
    followed: Option<u64>,
}

pub struct Byways {
    cfg: Config,
    rng: Rng,
    /// How dangerous the land is to be for whom (from Saga).
    peril: Peril,
    running: Vec<Running>,
    folk: HashMap<i32, Traveller>,
    leavers: Vec<Leaver>,
    /// The questions on players' screens: the form, and whose it is.
    asked: HashMap<i32, u32>,
    panels: Panels,
    /// The advancements that said where somebody is.
    told: Vec<(i32, String)>,
    beat: u64,
    /// Which of the `SOMETIMES` it hears of now.
    hears: [bool; SOMETIMES.len()],
}

/// The events that matter only while an encounter wants them. Blows on blocks come last: few want those.
const SOMETIMES: [&str; 4] = ["on_interact_entity", "on_blow", "on_launch", "on_block_hit"];

/// `minecraft:windswept_hills` as one says it: Windswept Hills.
pub fn nice(id: &str) -> String {
    let words = id.split(':').next_back().unwrap_or(id).split('/').next_back().unwrap_or(id);
    let up = |w: &str| w.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &w[c.len_utf8()..]);
    words.split('_').filter(|w| !w.is_empty()).map(up).collect::<Vec<_>>().join(" ")
}

fn debt(uuid: &str) -> String {
    format!("owed/{uuid}")
}

/// Writes down what the pickpocket has of a player's, so that it comes back whatever happens.
pub fn owe(uuid: &str, item: Option<&ItemStack>) {
    match item {
        Some(i) => {
            if let Err(e) = storage::set(&debt(uuid), format!("{} {}", i.count, i.id)) {
                log(LogLevel::Warn, &format!("what was taken cannot be written down: {e}"));
            }
        }
        None => storage::delete(&debt(uuid)),
    }
}

/// Gives back what is still owed.
fn repay(p: &Player) {
    let Some(text) = storage::get(&debt(&p.uuid)) else { return };
    storage::delete(&debt(&p.uuid));
    let Some((n, id)) = text.split_once(' ') else { return };
    let item = ItemStack::new(id, n.parse().unwrap_or(1));
    if server::give_item(p.id, &item).is_err() {
        let _ = server::drop_item(&item, p.location);
    }
    p.send_message("§7Somebody has put what was yours back into your pocket.");
}

impl Byways {
    fn traveller(&mut self, p: &Player) -> &mut Traveller {
        self.folk.entry(p.id).or_insert_with(|| Traveller { past: Rc::new(RefCell::new(Past::load(&p.uuid))), way: Way::default(), visit: None, been: HashMap::new(), followed: None })
    }

    /// Seconds on the road until the next one.
    fn pause(&mut self) -> f64 {
        let (lo, hi) = (self.cfg.least_minutes * 60.0, self.cfg.most_minutes * 60.0);
        lo + self.rng.unit() * (hi - lo)
    }

    /// Has the server tell only what the encounters that run now need. To be called whenever one
    /// begins or ends, or may have changed its mind.
    fn listen(&mut self) {
        let (any, digs) = (!self.running.is_empty(), self.running.iter().any(|r| r.stage.hears_digs()));
        for ((event, wanted), hears) in SOMETIMES.into_iter().zip([any, any, any, digs]).zip(&mut self.hears) {
            if wanted != *hears {
                match server::hear(event, wanted) {
                    Ok(()) => *hears = wanted,
                    Err(e) => log(LogLevel::Warn, &format!("{event} cannot be switched: {e}")),
                }
            }
        }
    }

    fn of(&self, player: i32) -> Option<&Running> {
        self.running.iter().find(|r| r.stage.player() == player)
    }

    fn start(&mut self, scene: &'static Scene, p: &Player, at: Location) {
        let past = self.traveller(p).past.clone();
        let stage = Stage::new(scene.id, p.clone(), at, self.cfg.fights.then_some(self.cfg.strength * self.peril.of(&p.uuid).clamp(0.6, 1.6)), past, self.rng.next());
        let play = (scene.play)(stage.clone());
        self.running.push(Running { scene, stage, play, left: 0 });
        self.listen();
        // Whoever travels along has it with them.
        let pause = self.pause();
        for other in server::online_players() {
            if other.id == p.id || flat(&other.location, &p.location) < TOGETHER {
                self.traveller(&other).past.borrow_mut().road = Some(pause);
            }
        }
    }

    /// Takes an encounter off the world. `took_place`: whether it is one more in the journal.
    fn end(&mut self, r: Running, took_place: bool) {
        let p = r.stage.p();
        r.stage.clear();
        self.leavers.extend(r.stage.take_leavers());
        if self.asked.remove(&p.id).is_some() {
            p.close_form();
        }
        let id = r.scene.id;
        let short = self.pause() * 0.3;
        let Some(t) = self.folk.get(&p.id) else { return };
        let mut past = t.past.borrow_mut();
        if took_place {
            past.note(id);
            if let Some(deed) = r.scene.after {
                past.deeds.remove(deed);
            }
            if past.fate.as_deref() == Some(id) {
                past.fate = None;
            }
        } else {
            past.pass(id);
            past.road = Some(short);
        }
        past.save(&p.uuid);
        let online = server::get_player(p.id);
        let (Some(p), true) = (online, took_place) else { return };
        feats::give(&p, "byways:first");
        if r.scene.with.is_empty() {
            feats::step(&p, "byways:all", id);
        }
        for (n, feat) in [(10, "byways:ten"), (25, "byways:twenty_five")] {
            if past.met.len() >= n {
                feats::give(&p, feat);
            }
        }
        if !matches!(r.scene.place, Place::Road | Place::Shore | Place::Sea | Place::Deep | Place::Nether) {
            feats::give(&p, "byways:elsewhere");
        }
        if r.scene.after.is_some() {
            feats::give(&p, "byways:again");
        }
        for feat in past.deeds.keys().filter_map(|d| advancements::of_deed(d)) {
            feats::give(&p, feat);
        }
    }

    /// Ends whatever goes on with a player, since they are gone from there.
    fn drop_of(&mut self, player: i32) {
        while let Some(n) = self.running.iter().position(|r| r.stage.player() == player) {
            let r = self.running.remove(n);
            self.end(r, false);
        }
        self.listen();
    }

    fn play(&mut self) {
        let now = clock();
        let mut over = Vec::new();
        let mut asks = Vec::new();
        for (n, r) in self.running.iter_mut().enumerate() {
            let Some(p) = server::get_player(r.stage.player()) else {
                over.push((n, false));
                continue;
            };
            r.left = if p.location.dimension != r.stage.at().dimension || { r.stage.tick(now, p); r.stage.is_left() } { r.left + 1 } else { 0 };
            if r.left > 100 {
                over.push((n, false));
                continue;
            }
            if let Poll::Ready(took_place) = r.play.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                over.push((n, took_place));
            }
            asks.extend(r.stage.take_ask());
            self.leavers.extend(r.stage.take_leavers());
        }
        for a in asks {
            let Some(p) = server::get_player(a.player) else { continue };
            let form = a.picks.iter().fold(Form::menu(&a.title, &a.text), |f, pick| f.button(pick));
            match panels::show_form(&p, &form) {
                Ok(number) => {
                    self.asked.insert(p.id, number);
                }
                Err(e) => log(LogLevel::Warn, &format!("a question cannot be shown: {e}")),
            }
        }
        for (n, took_place) in over.into_iter().rev() {
            let r = self.running.remove(n);
            let player = r.stage.player();
            self.end(r, took_place);
            if let Some(p) = server::get_player(player) {
                repay(&p);
            }
        }
        self.listen();
    }

    /// Those who are done here go once nobody is near, or after a while.
    fn see_off(&mut self) {
        if self.leavers.is_empty() {
            return;
        }
        let now = clock();
        let players = server::online_players();
        self.leavers.retain(|l| {
            let Some(e) = server::get_entity(l.who) else { return false };
            let far = players.iter().all(|p| flat(&p.location, &e.location) > 32.0);
            if far || now >= l.until {
                if !far {
                    let _ = server::spawn_particle("minecraft:poof", e.location.offset(0.0, 0.9, 0.0), 12, Vec3::new(0.3, 0.4, 0.3), 0.02, None);
                }
                server::remove_entity(l.who);
                return false;
            }
            true
        });
    }

    /// Once a second: who is on the road, and whether it is time.
    fn watch(&mut self) {
        let now = clock();
        let save = self.beat.is_multiple_of(60 * 20 / BEAT as u64);
        for p in server::online_players() {
            let on_road = self.traveller(&p).way.step(&p, now);
            self.at_site(&p, now);
            if self.of(p.id).is_some() || matches!(p.game_mode, GameMode::Creative | GameMode::Spectator) || p.health <= 0.0 {
                continue;
            }
            if self.traveller(&p).past.borrow().quiet {
                continue;
            }
            let from_home = self.cfg.from_home;
            let home = || p.respawn_point().is_some_and(|h| flat(&h, &p.location) < from_home);
            let deep = p.location.y < 50.0;
            if !on_road && !(deep && self.folk[&p.id].way.speed() > 0.2) || home() || p.flight().flying {
                continue;
            }
            let pause = self.pause();
            let left = {
                let mut past = self.folk[&p.id].past.borrow_mut();
                let left = past.road.unwrap_or(pause * 0.5) - 1.0;
                past.road = Some(left);
                if save {
                    past.save(&p.uuid);
                }
                left
            };
            if left <= 0.0 && self.folk[&p.id].way.is_calm(now) {
                self.find_one(&p, now);
            }
        }
    }

    /// The game says that a player is at one of the places.
    fn arrived(&mut self, p: &Player, site: &str) {
        let Some((site, _)) = crate::content::SITES.iter().find(|s| s.0 == site) else { return };
        let now = clock();
        let (at, unit) = (self.cfg.at_places, [self.rng.unit(), self.rng.unit()]);
        let t = self.traveller(p);
        if let Some(v) = t.visit.as_mut().filter(|v| v.site == *site) {
            v.seen = now;
            return;
        }
        let new = t.been.get(site).is_none_or(|until| now >= *until);
        let past = t.past.borrow();
        let met = SCENES.iter().filter(|s| s.place == Place::Site(site)).all(|s| past.times(s.id) > 0);
        drop(past);
        let due = (new && unit[0] < if met { at * 0.3 } else { at }).then(|| now + 200 + (unit[1] * 300.0) as u64);
        t.visit = Some(Visit { site, seen: now, due });
        t.been.insert(site, now + VISIT);
    }

    /// Whoever is to show up at the place where a player is does so.
    fn at_site(&mut self, p: &Player, now: u64) {
        let t = self.traveller(p);
        if t.visit.as_ref().is_some_and(|v| now > v.seen + 200) {
            t.visit = None;
        }
        let place = match (&t.visit, t.followed) {
            (_, Some(at)) if now >= at => Place::Arrival,
            (Some(Visit { site, due: Some(due), .. }), _) if now >= *due => Place::Site(site),
            _ => return,
        };
        let began = self.leisure(p) && self.find_there(p, place, now);
        let t = self.traveller(p);
        // There may be no room for a moment, but one does not wait for that for ever.
        if began || place == Place::Arrival {
            t.followed = None;
        }
        if let Some(v) = t.visit.as_mut().filter(|v| began || v.due.is_some_and(|due| now > due + 1_200)) {
            v.due = None;
        }
    }

    /// Whether a player can be called out to at all right now.
    fn leisure(&self, p: &Player) -> bool {
        let home = || p.respawn_point().is_some_and(|h| flat(&h, &p.location) < self.cfg.from_home);
        self.of(p.id).is_none() && !matches!(p.game_mode, GameMode::Creative | GameMode::Spectator) && p.health > 0.0 && !p.flight().flying && self.folk.get(&p.id).is_some_and(|t| !t.past.borrow().quiet) && !home()
    }

    fn find_there(&mut self, p: &Player, place: Place, now: u64) -> bool {
        if self.running.iter().any(|r| flat(&r.stage.at(), &p.location) < 60.0) || !self.folk[&p.id].way.is_calm(now) {
            return false;
        }
        let of = director::by_peril(director::choices(place, season(&p.location).as_deref(), &self.folk[&p.id].past.borrow(), &self.cfg, now), self.peril.of(&p.uuid));
        let Some(scene) = director::pick(&of, &mut self.rng) else { return false };
        let Some(at) = director::spot(scene, p, p.location.yaw as f64, 0.0, &mut self.rng) else { return false };
        self.start(scene, p, at);
        true
    }

    /// Tries to begin something for a player. There may be no room for it here; then it is tried
    /// again a second later, somewhere further on.
    fn find_one(&mut self, p: &Player, now: u64) {
        if self.running.iter().any(|r| flat(&r.stage.at(), &p.location) < 110.0) {
            return;
        }
        let Some(place) = director::place_of(p) else { return };
        let t = &self.folk[&p.id];
        let (heading, speed) = (t.way.heading(p), t.way.speed());
        let of = director::by_peril(director::choices(place, season(&p.location).as_deref(), &t.past.borrow(), &self.cfg, now), self.peril.of(&p.uuid));
        // What was foretold comes first.
        let fate = t.past.borrow().fate.as_deref().and_then(|f| of.iter().find(|(s, _)| s.id == f)).map(|f| f.0);
        let Some(scene) = fate.or_else(|| director::pick(&of, &mut self.rng)) else { return };
        let Some(at) = director::spot(scene, p, heading, speed, &mut self.rng) else { return };
        // Not on somebody else's doorstep either.
        let players = server::online_players();
        let near_home = players.iter().filter_map(|o| o.respawn_point()).any(|h| flat(&h, &at) < self.cfg.from_home);
        if near_home || players.iter().any(|o| o.id != p.id && flat(&o.location, &at) < 14.0) {
            return;
        }
        self.start(scene, p, at);
    }

    // ---------- the journal ----------

    fn journal(&mut self, p: &Player) {
        let past = self.traveller(p).past.clone();
        let past = past.borrow();
        let mut rows: Vec<Card> = Vec::new();
        for s in SCENES.iter().filter(|s| director::is_here(s) || past.times(s.id) > 0) {
            let n = past.times(s.id);
            rows.push(if n > 0 {
                let times = if n > 1 { format!(" §8({n} times)") } else { String::new() };
                Card::new("flint_panels:book", s.title).item(s.icon).value(&format!("§7{}{times}", s.about)).tone(Tone::Gold)
            } else {
                Card::new("flint_panels:lock", "§8???").item("minecraft:gray_dye").value("§8Not yet").tone(Tone::Dark)
            });
        }
        // What one has met stands before what one has not.
        let (mut met, unmet): (Vec<Card>, Vec<Card>) = rows.into_iter().partition(|c| c.tone == Tone::Gold);
        let (count, all) = (met.len(), met.len() + unmet.len());
        met.extend(unmet);
        let mut panel = Panel::new("Byways", Body::Rows(met));
        panel.right = format!("{count} of {all}");
        panel.note = "What happened to you on the road".into();
        let quiet = if past.quiet { Card::new("flint_panels:power", "Off").tone(Tone::Red).about("§7Nobody calls out to you. Click to change that.") } else { Card::new("flint_panels:power", "On").tone(Tone::Green).about("§7Things happen to you on the road. Click to be left alone.") };
        panel.foot = vec![Some(quiet), Some(Card::new("flint_panels:close", "Close"))];
        drop(past);
        if let Err(e) = self.panels.show(p, panel) {
            p.send_message(&format!("§cThe journal cannot be shown: {e}"));
        }
    }

    fn pressed(&mut self, p: &Player, press: Press) {
        match press {
            Press::Foot(0) => {
                self.quiet(p);
                self.journal(p);
            }
            Press::Foot(1) => self.panels.close(p),
            Press::Card(_) if p.edition == Edition::Bedrock => self.journal(p),
            _ => {}
        }
    }

    fn quiet(&mut self, p: &Player) -> bool {
        let past = self.traveller(p).past.clone();
        let mut past = past.borrow_mut();
        past.quiet = !past.quiet;
        past.save(&p.uuid);
        past.quiet
    }

    // ---------- commands ----------

    /// Begins one right here, for owners who want to see it.
    fn begin(&mut self, id: &str, who: &str) -> Result<String, String> {
        let p = server::online_players().into_iter().find(|p| p.name.eq_ignore_ascii_case(who)).ok_or_else(|| format!("{who} is not here"))?;
        let scene = named(id).ok_or_else(|| format!("There is no encounter {id} (/byways list)"))?;
        self.drop_of(p.id);
        let heading = p.location.yaw as f64;
        let at = director::spot(scene, &p, heading, 0.0, &mut self.rng).ok_or("There is no room for it ahead of them. It needs open, even land (or water, or a cave) in the direction they look.")?;
        self.start(scene, &p, at);
        Ok(format!("{}, {:.0} blocks ahead of {}.", scene.title, flat(&at, &p.location), p.name))
    }

    fn command(&mut self, sender: &CommandSender, args: &[String]) -> Result<String, String> {
        let player = match sender {
            CommandSender::Player(p) => Some(p.clone()),
            _ => None,
        };
        let owner = player.as_ref().is_none_or(|p| p.has_permission("byways.admin"));
        let word = args.first().map_or("", String::as_str);
        if word.is_empty() {
            let p = player.ok_or("Say /byways list, start, stop, status or reload.")?;
            self.journal(&p);
            return Ok(String::new());
        }
        if word == "quiet" {
            let p = player.ok_or("Only players can be left alone.")?;
            return Ok(if self.quiet(&p) { "Nobody will call out to you any more. /byways quiet again changes that.".into() } else { "Things may happen to you on the road again.".into() });
        }
        if !owner {
            return Err("Say /byways for your journal, or /byways quiet to be left alone.".into());
        }
        match word {
            "start" => {
                let id = args.get(1).ok_or("Which one? /byways list names them.")?;
                let who = args.get(2).cloned().or(player.map(|p| p.name)).ok_or("For whom? /byways start <name> <player>")?;
                self.begin(id, &who)
            }
            "stop" => {
                let who = args.get(1).map(|w| w.to_lowercase());
                let all: Vec<i32> = self.running.iter().map(|r| r.stage.p()).filter(|p| who.as_ref().is_none_or(|w| p.name.to_lowercase() == *w)).map(|p| p.id).collect();
                let n = all.len();
                all.into_iter().for_each(|id| self.drop_of(id));
                Ok(format!("{n} ended."))
            }
            "list" => Ok(SCENES.iter().map(|s| s.id).collect::<Vec<_>>().join(", ")),
            "status" => {
                if args.get(1).is_some_and(|a| a == "all") {
                    let of: Vec<_> = self.running.iter().map(|r| r.stage.report()).collect();
                    return Ok(serde_json::json!({"running": of, "leaving": self.leavers.len()}).to_string());
                }
                let mut lines = vec![format!("{} encounters take place, {} people are on their way off.", self.running.len(), self.leavers.len())];
                for p in server::online_players() {
                    let road = self.traveller(&p).past.borrow().road;
                    let what = match (self.of(p.id), road) {
                        (Some(r), _) => format!("in \"{}\"", r.scene.title),
                        (None, Some(s)) => format!("something after {:.0} more seconds on the road", s.max(0.0)),
                        (None, None) => "not on the road yet".into(),
                    };
                    lines.push(format!("{}: {what}", p.name));
                }
                Ok(lines.join("\n"))
            }
            // The next one comes as soon as they walk: for trying things out.
            "soon" => {
                let who = args.get(1).cloned().or(player.map(|p| p.name)).ok_or("For whom? /byways soon <player>")?;
                let p = server::online_players().into_iter().find(|p| p.name.eq_ignore_ascii_case(&who)).ok_or_else(|| format!("{who} is not here"))?;
                self.traveller(&p).past.borrow_mut().road = Some(1.0);
                Ok(format!("Something will happen to {} as soon as they are on the road.", p.name))
            }
            "reload" => {
                self.cfg = Config::load()?;
                SETTINGS.set(self.cfg.clone());
                Ok("Read config.toml again.".into())
            }
            _ => Err("Say /byways start <name> [player], stop [player], soon [player], list, status, reload or quiet.".into()),
        }
    }

    fn tell(&self, entity: i32, e: impl Fn(Who) -> Event) {
        for r in self.running.iter().filter(|r| r.stage.has(entity)) {
            r.stage.tell(e(Who(entity)));
        }
    }
}

/// What only somebody in the real game can judge, for the list of Test Bench.
fn offer_tests() {
    for test in [
        include_str!("../data/test_giant.toml"),
        include_str!("../data/test_cart.toml"),
        include_str!("../data/test_star.toml"),
        include_str!("../data/test_cannonball.toml"),
        include_str!("../data/test_kite.toml"),
        include_str!("../data/test_lights.toml"),
    ] {
        server::publish("testbench:test", test);
    }
}

impl Plugin for Byways {
    fn enable() -> Result<Self, String> {
        let cfg = Config::load()?;
        SETTINGS.set(cfg.clone());
        permission::declare("byways.admin", "Start and stop encounters, and reload the settings", 2)?;
        Command::new("byways").description("What happened to you on the road").usage("/byways [quiet]").register()?;
        server::schedule(BEAT, BEAT);
        offer_tests();
        server::publish("seasons:ask", "");
        server::publish("tempest:ask", "");
        server::publish(peril::ASK, "");
        let mut byways = Byways {
            cfg,
            peril: Peril::default(),
            rng: Rng::new(server::game_time() ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)),
            running: Vec::new(),
            folk: HashMap::new(),
            leavers: Vec::new(),
            asked: HashMap::new(),
            panels: Panels::default(),
            told: Vec::new(),
            beat: 0,
            // (A plugin that starts hears of everything.)
            hears: [true; SOMETIMES.len()],
        };
        byways.listen();
        Ok(byways)
    }

    fn disable(&mut self) {
        for r in std::mem::take(&mut self.running) {
            r.stage.clear();
            self.leavers.extend(r.stage.take_leavers());
            repay(&r.stage.p());
        }
        for l in &self.leavers {
            server::remove_entity(l.who);
        }
        for p in server::online_players() {
            self.panels.close(&p);
            if let Some(t) = self.folk.get(&p.id) {
                t.past.borrow().save(&p.uuid);
            }
        }
    }

    fn content() -> Content {
        let content = panels::content(content::content(Content::new()), crate::ID, &[]);
        feats::content(content, crate::ID, "minecraft:block/dirt_path_top", &advancements::feats())
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        if !self.running.is_empty() {
            self.play();
        }
        if self.beat.is_multiple_of(5) {
            self.see_off();
        }
        if self.beat % (30 * 20 / BEAT as u64) == 1 {
            OTHERS.set(server::plugins().into_iter().map(|p| p.id.to_lowercase()).collect());
        }
        if self.beat.is_multiple_of(60 / BEAT as u64) {
            // Taken back, so that the game says it again for as long as they are there.
            for (player, id) in std::mem::take(&mut self.told) {
                if let Some(p) = server::get_player(player) {
                    let _ = p.revoke_advancement(&id);
                }
            }
        }
        if self.beat.is_multiple_of(20 / BEAT as u64) {
            self.watch();
        }
        Outcome::Allow
    }

    fn on_advancement(&mut self, player: Player, advancement: String, _title: Option<String>) -> Outcome {
        if let Some(site) = advancement.strip_prefix("byways:at/") {
            self.arrived(&player, site);
            self.told.push((player.id, advancement));
        }
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            offer_tests();
        }
        match topic.as_str() {
            "seasons:now" => match serde_json::from_str(&payload) {
                Ok(s) => SEASON.set(s),
                Err(e) => log(LogLevel::Warn, &format!("the season cannot be read: {e}")),
            },
            "tempest:wind" if payload.contains("overworld") => WIND.set(payload.clone()),
            peril::TOPIC => self.peril.hear(&payload),
            _ => {}
        }
        let mut words = payload.split(' ');
        if topic == "saga:did"
            && let (Some(uuid), Some("waystones:travelled")) = (words.next(), words.next())
            && let Some(p) = server::online_players().into_iter().find(|p| p.uuid == uuid)
        {
            let unit = self.rng.unit();
            let met = self.traveller(&p).past.borrow().times("queue") > 0;
            if unit < self.cfg.at_places * if met { 0.05 } else { 0.35 } {
                self.traveller(&p).followed = Some(server::game_time() + 50);
            }
        }
        Outcome::Allow
    }

    fn on_place_found(&mut self, request: u32, found: Option<FoundPlace>) -> Outcome {
        if let Some(r) = self.running.iter().find(|r| r.stage.waits_for(request)) {
            r.stage.tell(Event::Found(found.map(|f| (f.id, f.pos))));
        }
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        for (site, _) in content::SITES {
            let _ = player.revoke_advancement(&format!("byways:at/{site}"));
        }
        repay(&player);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.drop_of(player.id);
        self.panels.forget(player.id);
        self.asked.remove(&player.id);
        if let Some(t) = self.folk.remove(&player.id) {
            t.past.borrow().save(&player.uuid);
        }
        Outcome::Allow
    }

    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        self.drop_of(player.id);
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        repay(&player);
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        if hand == Hand::MainHand {
            self.tell(entity.id, |on| Event::Click { by: player.id, on });
        }
        Outcome::Allow
    }

    fn on_blow(&mut self, player: Player, swing: Blow) -> Outcome {
        if let Some(t) = swing.target {
            self.tell(t.id, |on| Event::Blow { by: player.id, on });
        }
        Outcome::Allow
    }

    fn on_launch(&mut self, projectile: Entity, shooter: Entity) -> Outcome {
        for r in self.running.iter().filter(|r| shooter.is_player() && flat(&r.stage.at(), &shooter.location) < 60.0) {
            r.stage.tell(Event::Launch { by: shooter.id, shot: projectile.id });
        }
        Outcome::Allow
    }

    fn on_block_hit(&mut self, player: Player, pos: BlockPos, _block: String, _face: Direction) -> Outcome {
        for r in self.running.iter().filter(|r| r.stage.player() == player.id) {
            r.stage.tell(Event::Dig { by: player.id, at: pos });
        }
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if self.asked.get(&player.id) == Some(&form) {
            self.asked.remove(&player.id);
            let pick = match response {
                FormResponse::Button(n) => Some(n as usize),
                _ => None,
            };
            if let Some(r) = self.of(player.id) {
                r.stage.tell(Event::Press { by: player.id, pick });
            }
        } else if let Some(press) = self.panels.answered(&player, form, &response) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        if let Some(press) = self.panels.clicked(&player, menu, slot) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        let _ = self.panels.closed(&player, menu);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        match self.command(&sender, &args) {
            Ok(text) if text.is_empty() => {}
            Ok(text) => server::reply(&text),
            Err(text) => server::reply(&format!("§c{text}")),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let owner = match &sender {
            CommandSender::Player(p) => p.has_permission("byways.admin"),
            _ => true,
        };
        let words: Vec<String> = match args.len() {
            0 | 1 if owner => ["quiet", "start", "stop", "soon", "list", "status", "reload"].map(String::from).to_vec(),
            0 | 1 => vec!["quiet".into()],
            2 if owner && args[0] == "start" => SCENES.iter().map(|s| s.id.to_string()).collect(),
            2 | 3 if owner => server::online_players().into_iter().map(|p| p.name).collect(),
            _ => return None,
        };
        let last = args.last().map_or("", String::as_str).to_lowercase();
        Some(words.into_iter().filter(|w| w.to_lowercase().starts_with(&last)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wind_is_read() {
        assert_eq!(read_wind(r#"{"dimension":"minecraft:overworld","x":0.0,"z":-2.0,"strength":0.4,"patches":[]}"#), Some((0.0, -1.0, 0.4)));
        assert_eq!(read_wind(r#"{"dimension":"minecraft:overworld","gone":true}"#), None);
    }

    #[test]
    fn places_have_names() {
        assert_eq!(nice("minecraft:windswept_hills"), "Windswept Hills");
        assert_eq!(nice("wildlands:lavender/deep_fields"), "Deep Fields");
    }
}
