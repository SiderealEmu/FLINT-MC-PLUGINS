//! What happens on the server: villages found and named, people greeting whoever walks by,
//! their goods, the maps and the commands.

use panels::{Body, Card, Panel, Panels, Press, Tone};
use crate::config::Config;
use crate::list::STYLES;
use crate::rng::Rng;
use crate::shelter::Shelter;
use crate::talk::{self, Moment};
use crate::towns::{self, Size};
use crate::{files, folk, folk_list, goods, names};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use std::collections::{HashMap, HashSet};

/// Ticks between two beats: words over a head follow it that often.
const BEAT: u32 = 10;
/// Every so many beats the plugin looks who is near whom.
const LOOK: u64 = 4;
pub const ADMIN: &str = "townsfolk.admin";
/// How far around a player people get their names, and villages are noticed.
const NEAR: f64 = 48.0;
const FAR: f64 = 128.0;
/// The nearest of our people has to be this close, going by how far a player has walked since the
/// last look around, before it is worth asking whom that player is looking at.
const APART: f64 = 24.0;
/// How near somebody must be to be spoken to.
const TALK: f64 = 6.0;
/// At most so many people are looked at closely in one go: a city has more than a hundred.
const CLOSELY: usize = 12;
/// How long until somebody is looked at again, in ticks: they may have changed their trade.
const AGAIN: u64 = 600;
/// The same for the game's own villagers who will never be one of ours.
const SETTLED: u64 = 6_000;

/// A village somebody has found.
#[derive(Clone, Debug, PartialEq)]
struct Town {
    name: String,
    style: usize,
    size: Size,
    at: BlockPos,
}

/// Words over somebody's head.
struct Bubble {
    text: String,
    /// Whose they are.
    who: i32,
    until: u64,
    high: f64,
}

pub struct Townsfolk {
    config: Config,
    beat: u64,
    /// Ticks of the day, as of the last look around.
    time: u32,
    rng: Rng,
    towns: Vec<Town>,
    /// The village each player is in.
    inside: HashMap<i32, usize>,
    bubbles: Vec<Bubble>,
    /// Players who stand together, by their ids, whose surroundings are still to be looked at.
    turns: Vec<Vec<i32>>,
    /// Where a player was when none of our people were close, and how far they may go from there
    /// before they could be looking at one.
    alone: HashMap<i32, (Location, f64)>,
    /// What the tags of each marker say, read again every `AGAIN` ticks.
    hearts: HashMap<i32, Option<(usize, Size)>>,
    /// When each one may be looked at, and may speak again.
    looked: HashMap<i32, u64>,
    spoke: HashMap<i32, u64>,
    /// When somebody near this player may speak again.
    heard: HashMap<i32, u64>,
    /// Whom each player on Java has just been told the name of, and until when.
    told: HashMap<i32, (i32, u64)>,
    /// Whether Whatsit is there, which names whom one looks at by itself.
    whatsit: bool,
    /// People whose trade window has just opened.
    trading: Vec<i32>,
    shelter: Shelter,
    panels: Panels,
    /// Who asked for which place.
    asked: HashMap<u32, (i32, String, BlockPos)>,
}

impl Plugin for Townsfolk {
    fn content() -> Content {
        let mut c = panels::content(Content::new(), "townsfolk", &[], &panels::looks::LEDGER);
        for b in folk_list::BODIES {
            c = c.mob(b.mob());
        }
        let config = Config::load().unwrap_or_else(|e| {
            log(LogLevel::Warn, &format!("{e}; villages are made as if it said nothing"));
            Config::default()
        });
        for (path, bytes) in files::FILES {
            c = c.world_file(path, *bytes);
        }
        let running: Vec<String> = server::plugins().into_iter().map(|p| p.id).collect();
        for (path, text) in towns::sets(&config, &running) {
            c = c.world_file(&path, text);
        }
        c
    }

    fn enable() -> Result<Townsfolk, String> {
        worlds::storage(&["town/", "been/"]);
        let config = Config::load()?;
        permission::declare(ADMIN, "Locate villages and reload Townsfolk config", 2)?;
        Command::new("townsfolk").description("View discovered village types").usage("/townsfolk [locate <kind> [size] | reload]").register()?;
        server::schedule(BEAT, BEAT);
        server::publish(winds::ASK, "");
        server::publish("nightfall:ask", "");
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        let towns = storage::keys("town/").iter().filter_map(|k| Town::read(k, &storage::get(k)?)).collect();
        let plugin = Townsfolk {
            config,
            beat: 0,
            time: 0,
            rng,
            towns,
            inside: HashMap::new(),
            bubbles: Vec::new(),
            turns: Vec::new(),
            alone: HashMap::new(),
            hearts: HashMap::new(),
            looked: HashMap::new(),
            spoke: HashMap::new(),
            heard: HashMap::new(),
            told: HashMap::new(),
            whatsit: false,
            trading: Vec::new(),
            shelter: Shelter::default(),
            panels: Panels::default(),
            asked: HashMap::new(),
        };
        plugin.towns.iter().for_each(|t| plugin.mark(t));
        Ok(plugin)
    }

    fn disable(&mut self) {
        self.shelter.all_out();
        for b in self.bubbles.drain(..) {
            b.gone();
        }
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.panels.forget(player.id);
        self.inside.remove(&player.id);
        self.heard.remove(&player.id);
        self.told.remove(&player.id);
        self.alone.remove(&player.id);
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        match (topic.as_str(), from.as_str()) {
            ("maps:ready", _) => self.towns.iter().for_each(|t| self.mark(t)),
            (winds::STORMS, "tempest") => {
                if let Err(e) = self.shelter.storms.hear(&payload, server::current_tick()) {
                    log(LogLevel::Warn, &format!("{topic}: {e}"));
                }
            }
            ("nightfall:now", "nightfall") => self.shelter.hear_night(&payload),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_advancement(&mut self, player: Player, advancement: String, _title: Option<String>) -> Outcome {
        if let Some(style) = advancement.strip_prefix("townsfolk:found/").and_then(towns::named) {
            let mut found = found_by(&player);
            if found.insert(STYLES[style].id.to_string()) {
                let mut all: Vec<&str> = found.iter().map(String::as_str).collect();
                all.sort_unstable();
                let _ = storage::set(&format!("found/{}", player.uuid), all.join(","));
            }
            if found.len() >= 6 && let Err(e) = player.grant_advancement("townsfolk:some") {
                log(LogLevel::Warn, &format!("an advancement cannot be given: {e}"));
            }
        }
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        let Some(body) = folk::who(&entity.kind).filter(|_| hand == Hand::MainHand) else { return Outcome::Allow };
        let now = server::current_tick();
        if body.is_guard() {
            if self.config.people.talk && !self.bubbles.iter().any(|b| b.who == entity.id) {
                let words = talk::guard(is_night(), &mut self.rng);
                self.say(&entity, words, now);
                let _ = entity.look_at(player.eyes());
            }
            return Outcome::Allow;
        }
        let data = server::entity_data(entity.id).unwrap_or_default();
        if names::trade(trade_of(&data)).is_some() {
            // What they sell is only made up when the window opens.
            self.trading.push(entity.id);
        } else if self.config.people.talk && !self.bubbles.iter().any(|b| b.who == entity.id) && !data.contains("sleeping_pos") {
            let words = talk::no_trade(&mut self.rng);
            self.say(&entity, words, now);
            let _ = entity.look_at(player.eyes());
        }
        Outcome::Allow
    }

    fn on_entity_death(&mut self, entity: Entity, _killer: Option<i32>) -> Outcome {
        self.shelter.gone(entity.id);
        self.looked.remove(&entity.id);
        self.spoke.remove(&entity.id);
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        let now = server::current_tick();
        for id in std::mem::take(&mut self.trading) {
            self.stock(id);
        }
        self.bubbles.retain(|b| b.follow(now));
        if self.beat % 200 == 1 {
            self.whatsit = server::plugins().iter().any(|p| p.id == "whatsit");
        }
        let introduces = !self.whatsit && self.config.people.names;
        // Beside Whatsit most beats have nothing to ask of the players.
        if introduces || self.beat.is_multiple_of(LOOK) || !self.turns.is_empty() {
            let players = server::online_players();
            if introduces {
                players.iter().filter(|p| p.edition == Edition::Java).for_each(|p| self.introduce(p, now));
            }
            self.look_around(&players, now);
        }
        if self.beat % 10 == 5 {
            self.shelter.let_out(now, self.time);
        }
        if self.beat.is_multiple_of(AGAIN / BEAT as u64) {
            self.hearts.clear();
        }
        if self.beat.is_multiple_of(LOOK * 300) {
            // Ids of those who went out of play long ago.
            self.looked.retain(|_, t| *t + 6_000 > now);
            self.spoke.retain(|_, t| *t + 6_000 > now);
        }
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        // (There is nothing to press: the list stays.)
        if let Some(Press::Card(_)) = self.panels.answered(&player, form, &response) {
            self.journal(&player);
        }
        Outcome::Allow
    }

    // ---------- commands ----------

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if args.is_empty() {
            match sender.player() {
                Some(p) => self.journal(p),
                None => server::reply(&format!("{} villages discovered.", self.towns.len())),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou don't have permission for that. Use /townsfolk to view discovered villages.");
            return Outcome::Allow;
        }
        match args[..] {
            ["locate", kind, ref size @ ..] if size.len() < 2 => {
                let Some(style) = towns::named(kind) else {
                    server::reply("§cUnknown village type. Use tab-complete to see the list.");
                    return Outcome::Allow;
                };
                let s = &STYLES[style];
                let what = match size {
                    [] => format!("#townsfolk:{}", s.id),
                    ["outpost"] if s.outpost => format!("townsfolk:{}_outpost", s.id),
                    [z] => match towns::size_named(z).filter(|z| s.sizes.contains(z)) {
                        Some(z) => format!("townsfolk:{}_{}", s.id, z.id()),
                        None => {
                            server::reply(&format!("§c{} has no '{z}' size.", s.name));
                            return Outcome::Allow;
                        }
                    },
                    _ => return Outcome::Cancel,
                };
                let from = sender.player().map_or(BlockPos::new(0, 64, 0), |p| p.block_pos());
                match from.find_structure(&what) {
                    Ok(n) => {
                        self.asked.insert(n, (sender.player().map_or(-1, |p| p.id), s.name.into(), from));
                        server::reply("Searching for village... This may take a few seconds.");
                    }
                    Err(e) => server::reply(&format!("§cSearch failed: {e}")),
                }
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.config = c;
                    server::reply("Reloaded config.toml. Changes to [villages] and [kinds] apply on next restart.");
                }
                Err(e) => server::reply(&format!("§cFailed to reload config: {e}")),
            },
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_place_found(&mut self, request: u32, found: Option<FoundPlace>) -> Outcome {
        let Some((who, name, from)) = self.asked.remove(&request) else { return Outcome::Allow };
        let said = match found {
            Some(f) => {
                let far = ((f.pos.x - from.x) as f64).hypot((f.pos.z - from.z) as f64);
                format!("Found {name} ({}) at {} ~ {} ({far:.0} blocks away).", f.id.rsplit('_').next().unwrap_or(""), f.pos.x, f.pos.z)
            }
            None => format!("No {name} village found nearby."),
        };
        match server::get_player(who) {
            Some(p) => p.send_message(&said),
            None => log(LogLevel::Info, &said),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            return Some(Vec::new());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (all, last): (Vec<&str>, &str) = match args[..] {
            [last] => (vec!["locate", "reload"], last),
            ["locate", last] => (STYLES.iter().map(|s| s.id).collect(), last),
            ["locate", kind, last] => match towns::named(kind) {
                Some(s) => (STYLES[s].sizes.iter().map(|z| z.id()).chain(STYLES[s].outpost.then_some("outpost")).collect(), last),
                None => return Some(Vec::new()),
            },
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).map(str::to_string).collect())
    }
}

// ---------- small things that need no state ----------

/// Somebody of a village: one of ours, or the game's own villager.
type Person<'a> = (&'a Entity, Option<&'static folk::Body>);

fn person(e: &Entity) -> Option<Person<'_>> {
    let ours = folk::who(&e.kind);
    (ours.is_some() || e.kind == "minecraft:villager").then_some((e, ours))
}

/// Whether a player is where villages are, and there to be spoken to.
fn walks(p: &Player) -> bool {
    p.location.dimension == Dimension::Overworld && p.game_mode != GameMode::Spectator
}

/// Where to look for all that is within `FAR` of any of the players, and who is looked around
/// there. Every player is in one of them.
fn together<'a>(players: &[&'a Player]) -> Vec<(crowd::Ball, Vec<&'a Player>)> {
    let places: Vec<Location> = players.iter().map(|p| p.location).collect();
    let mut all: Vec<(crowd::Ball, Vec<&Player>)> = crowd::balls(&places, FAR).into_iter().map(|b| (b, Vec::new())).collect();
    for p in players {
        // The one whose middle is nearest for its size holds them, however the sums were rounded.
        let spare = |b: &crowd::Ball| b.radius - b.middle.distance(&p.location);
        if let Some((_, of)) = all.iter_mut().max_by(|a, b| spare(&a.0).total_cmp(&spare(&b.0))) {
            of.push(p);
        }
    }
    all
}

fn is_night() -> bool {
    (13_000..23_300).contains(&(server::time_of_day() % 24_000))
}

/// Which kinds of villages a player has found.
fn found_by(p: &Player) -> HashSet<String> {
    storage::get(&format!("found/{}", p.uuid)).unwrap_or_default().split(',').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// A villager's trade, from their data: `farmer`, or `none`.
fn trade_of(data: &str) -> &str {
    data.split_once("profession:").map_or("none", |(_, r)| r.trim_start().trim_start_matches(['"', '\'']).trim_start_matches("minecraft:").split(|c: char| !c.is_ascii_lowercase()).next().unwrap_or("none"))
}

/// A child's age is less than nothing.
fn is_child(data: &str) -> bool {
    ["{Age:-", ",Age:-", ", Age: -", "{Age: -"].iter().any(|k| data.contains(k))
}

/// Which kind of village a heart belongs to and how big it is, from its data.
fn heart(data: &str) -> Option<(usize, Size)> {
    let tag = |what: &str| data.split_once(&format!("townsfolk.{what}.")).and_then(|(_, r)| r.split(|c: char| !c.is_ascii_lowercase()).next());
    data.contains("townsfolk.heart").then_some(())?;
    Some((towns::named(tag("style")?)?, towns::size_named(tag("size")?)?))
}

impl Town {
    fn key(&self) -> String {
        format!("town/{} {}", self.at.x, self.at.z)
    }

    fn read(key: &str, kept: &str) -> Option<Town> {
        let mut at = key.strip_prefix("town/")?.split(' ').map(str::parse::<i32>);
        let (x, z) = (at.next()?.ok()?, at.next()?.ok()?);
        let mut w = kept.split('|');
        let (style, size, y, name) = (w.next()?, w.next()?, w.next()?.parse().ok()?, w.next()?);
        Some(Town { name: name.into(), style: towns::named(style)?, size: towns::size_named(size)?, at: BlockPos::new(x, y, z) })
    }

    fn kept(&self) -> String {
        format!("{}|{}|{}|{}", STYLES[self.style].id, self.size.id(), self.at.y, self.name)
    }

    fn away(&self, l: &Location) -> f64 {
        (l.x - self.at.x as f64).hypot(l.z - self.at.z as f64)
    }

    /// Whether somebody stands in it. One below the ground is not found from above.
    fn has(&self, l: &Location) -> bool {
        l.dimension == Dimension::Overworld && self.away(l) <= self.size.reach() && (l.y - self.at.y as f64).abs() < if STYLES[self.style].level == towns::Level::Below { 24.0 } else { 60.0 }
    }

    fn marker(&self) -> String {
        let icon = if self.size >= Size::Town { "tower" } else { "house" };
        serde_json::json!({"id": self.key(), "name": self.name, "world": "overworld", "x": self.at.x, "y": self.at.y, "z": self.at.z, "icon": icon, "color": "yellow"}).to_string()
    }
}

impl Bubble {
    /// Goes along with the head it belongs to. False when it is over.
    fn follow(&self, now: u64) -> bool {
        let speaker = server::get_entity(self.who);
        match (speaker, server::entity_by_uuid(&self.text)) {
            (Some(s), Some(t)) if now < self.until => {
                let to = s.location.offset(0.0, self.high, 0.0);
                if (to.x - t.location.x).abs() + (to.y - t.location.y).abs() + (to.z - t.location.z).abs() > 0.05 {
                    server::teleport(t.id, Location { yaw: 0.0, pitch: 0.0, ..to });
                }
                true
            }
            _ => {
                self.gone();
                false
            }
        }
    }

    fn gone(&self) {
        if let Some(e) = server::entity_by_uuid(&self.text) {
            server::remove_entity(e.id);
        }
    }
}

impl Townsfolk {
    fn mark(&self, t: &Town) {
        if self.config.players.maps {
            server::publish("maps:marker", &t.marker());
        }
    }

    /// Every player's surroundings are looked at once in `LOOK` beats: once for all who stand
    /// together, and one group after the other.
    fn look_around(&mut self, players: &[Player], now: u64) {
        let done = self.beat % LOOK;
        if done == 0 {
            self.time = server::time_of_day() % 24_000;
            let (here, away): (Vec<&Player>, Vec<&Player>) = players.iter().partition(|p| walks(p));
            for p in away {
                self.inside.remove(&p.id);
                // Nobody looks around for them, but they still read whom they look at.
                self.alone.remove(&p.id);
            }
            self.turns = together(&here).into_iter().map(|(_, of)| of.iter().map(|p| p.id).collect()).collect();
        }
        let share = self.turns.len().div_ceil((LOOK - done) as usize);
        for ids in self.turns.drain(..share).collect::<Vec<_>>() {
            // They may have parted since.
            let here: Vec<&Player> = players.iter().filter(|p| ids.contains(&p.id) && walks(p)).collect();
            for (ball, of) in together(&here) {
                let all = server::entities_near(ball.middle, ball.radius);
                let hearts: Vec<&Entity> = all.iter().filter(|e| e.kind == "minecraft:marker").collect();
                let people: Vec<Person> = all.iter().filter_map(person).collect();
                if self.config.people.shelter && let Some((who, words)) = self.shelter.look(&people, now, self.time, &mut self.rng)
                    && self.config.people.talk && self.spoke.get(&who.id).is_none_or(|t| *t <= now) && of.iter().any(|p| p.location.distance(&who.location) < 24.0)
                {
                    self.say(who, words, now);
                }
                for p in of {
                    self.around(p, &hearts, &people, now);
                }
            }
        }
    }

    /// Who and what is around a player: hearts of villages, people without a name, somebody
    /// who has something to say.
    fn around(&mut self, p: &Player, hearts: &[&Entity], people: &[Person], now: u64) {
        for e in hearts.iter().filter(|e| e.location.distance(&p.location) <= FAR) {
            let at = e.location.block();
            if self.towns.iter().any(|t| t.at.x == at.x && t.at.z == at.z) {
                continue;
            }
            let Some((style, size)) = *self.hearts.entry(e.id).or_insert_with(|| server::entity_data(e.id).as_deref().and_then(heart)) else { continue };
            // Its name is given when the first player walks in.
            let mut t = Town { name: String::new(), style, size, at };
            if t.has(&p.location) {
                let taken: Vec<String> = self.towns.iter().map(|t| t.name.clone()).collect();
                t.name = towns::call(style, &mut self.rng, &taken);
                if let Err(e) = storage::set(&t.key(), &t.kept()) {
                    log(LogLevel::Warn, &format!("{} cannot be kept: {e}", t.name));
                }
                self.mark(&t);
                self.towns.push(t);
            }
        }
        self.arrive(p);

        let mut closely = 0;
        let mut near: Vec<(f64, &Entity)> = Vec::new();
        let mut nearest = NEAR;
        for &(e, ours) in people {
            let far = (e.location.x - p.location.x).hypot(e.location.z - p.location.z).max((e.location.y - p.location.y).abs());
            if far > NEAR {
                continue;
            }
            if ours.is_some() {
                nearest = nearest.min(far);
                if far < TALK {
                    near.push((far, e));
                }
            }
            if closely < CLOSELY && self.looked.get(&e.id).is_none_or(|t| *t <= now) {
                closely += 1;
                self.shelter.forgotten(e);
                let settled = match ours {
                    Some(body) => {
                        self.call(e, body);
                        false
                    }
                    None => self.grown(e),
                };
                self.looked.insert(e.id, now + if settled { SETTLED } else { AGAIN } + self.rng.below(200) as u64);
            }
        }
        if nearest > APART {
            self.alone.insert(p.id, (p.location, nearest - APART));
        } else {
            self.alone.remove(&p.id);
        }
        if self.config.people.talk && self.heard.get(&p.id).is_none_or(|t| *t <= now) {
            near.retain(|(_, e)| self.spoke.get(&e.id).is_none_or(|t| *t <= now));
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, e)) = near.first() {
                self.greet(p, e, now);
            }
        }
    }

    /// Somebody walks into a village, or out of it.
    fn arrive(&mut self, p: &Player) {
        let here = self.towns.iter().position(|t| t.has(&p.location));
        let was = self.inside.get(&p.id).copied();
        let Some(i) = here else {
            // Only once they are well out, or the name comes up at every step along the edge.
            if was.is_some_and(|w| self.towns[w].away(&p.location) > self.towns[w].size.reach() + 16.0 || (p.location.y - self.towns[w].at.y as f64).abs() > 70.0) {
                self.inside.remove(&p.id);
            }
            return;
        };
        if was == Some(i) {
            return;
        }
        self.inside.insert(p.id, i);
        let t = &self.towns[i];
        let first = format!("been/{}/{} {}", p.uuid, t.at.x, t.at.z);
        let times: u32 = storage::get_as(&first).unwrap_or(0);
        let new = times == 0;
        if times < 2 {
            let _ = storage::set(&first, (times + 1).to_string());
        }
        if self.config.players.titles {
            let kind = format!("{} {}", STYLES[t.style].name, t.size.id());
            if new {
                // Names are too wide for the big line of some screens.
                if !titles::show(p, &format!("§e{}", t.name), &format!("§7{kind}")) {
                    p.send_title(&format!("§e{}", t.name), &format!("§7{kind}"));
                }
                server::play_sound("minecraft:block.bell.use", p.location, 0.5, 1.2, Some(p.id));
            } else {
                p.send_action_bar(&format!("§e{}", t.name));
            }
        }
    }

    /// Gives somebody a name, and says what they do.
    fn call(&mut self, e: &Entity, body: &folk::Body) {
        if !self.config.people.names {
            return;
        }
        let own = e.data("name");
        // Who has a name from a player's name tag keeps it.
        if own.is_none() && e.name.is_some() {
            return;
        }
        let name = own.clone().unwrap_or_else(|| {
            let n = if body.is_guard() { names::guard(body.look, &mut self.rng) } else { names::name(body.style, body.look, &mut self.rng) };
            let _ = e.set_data("name", n);
            n.to_string()
        });
        let work = if body.is_guard() { Some("guard") } else { names::trade(trade_of(&server::entity_data(e.id).unwrap_or_default())) };
        let whole = work.map_or(name.clone(), |w| format!("{name}, {w}"));
        let ours = e.name.as_deref().is_none_or(|n| n == name || n.starts_with(&format!("{name}, ")));
        if ours && e.name.as_deref() != Some(&whole) {
            server::set_entity_name(e.id, Some(&whole));
        }
    }

    /// Children are the game's own. One who grew up in a village of ours, and has not learned
    /// anything yet, becomes one of its people. True for who came here grown up: they stay as they are.
    fn grown(&mut self, e: &Entity) -> bool {
        let Some(t) = self.towns.iter().find(|t| t.has(&e.location)) else { return false };
        let data = server::entity_data(e.id).unwrap_or_default();
        if is_child(&data) {
            let _ = e.set_data("born", "here");
            return false;
        }
        if e.data("born").is_none() {
            // (Without any data nothing is known of them.)
            return !data.is_empty();
        }
        if trade_of(&data) != "none" || e.name.is_some() || data.contains("sleeping_pos") {
            return false;
        }
        let of: Vec<_> = folk::of(t.style).filter(|b| b.look != "elder").collect();
        let body = of[self.rng.below(of.len())];
        if server::spawn_entity(&format!("townsfolk:{}", body.id), e.location, Some("{PersistenceRequired:1b}")).is_ok() {
            server::remove_entity(e.id);
        }
        false
    }

    /// Bedrock shows a name over the head one looks at. Java does not for a mob with a shape of
    /// its own, so the name comes above the hotbar.
    fn introduce(&mut self, p: &Player, now: u64) {
        if self.alone.get(&p.id).is_some_and(|(at, room)| at.distance(&p.location) < *room) {
            return;
        }
        let eyes = p.eyes();
        let hit = server::raycast(eyes, eyes.direction(), 5.0, RayStops::BLOCKS | RayStops::ENTITIES, Some(p.id));
        let Some(RayTarget::Entity(e)) = hit.map(|h| h.target) else { return };
        if folk::who(&e.kind).is_none() || self.told.get(&p.id).is_some_and(|(who, until)| *who == e.id && *until > now) {
            return;
        }
        if let Some(name) = &e.name {
            self.told.insert(p.id, (e.id, now + 40));
            p.send_action_bar(&format!("§f{name}"));
        }
    }

    fn greet(&mut self, p: &Player, e: &Entity, now: u64) {
        let Some(body) = folk::who(&e.kind) else { return };
        // Not at every chance: a village where all of them talk is no village.
        self.heard.insert(p.id, now + 60);
        if self.rng.chance(0.55) {
            return;
        }
        let time = server::time_of_day() % 24_000;
        let words = if body.is_guard() {
            talk::guard(is_night(), &mut self.rng)
        } else {
            let data = server::entity_data(e.id).unwrap_or_default();
            if data.contains("sleeping_pos") {
                self.spoke.insert(e.id, now + 1_200);
                return;
            }
            let known = self.inside.get(&p.id).is_some_and(|i| {
                let t = &self.towns[*i];
                storage::get_as::<u32>(&format!("been/{}/{} {}", p.uuid, t.at.x, t.at.z)).unwrap_or(0) > 1
            });
            // (Where they stand: with Tempest it rains in some places only.)
            let rain = server::weather_at(e.location).rain > 0.1;
            talk::line(&Moment { style: body.style, job: trade_of(&data), time, rain, known }, &mut self.rng)
        };
        self.heard.insert(p.id, now + 260 + self.rng.below(300) as u64);
        self.say(e, words, now);
        let _ = e.look_at(p.eyes());
    }

    fn say(&mut self, e: &Entity, words: &str, now: u64) {
        self.spoke.insert(e.id, now + 1_800);
        let high = 2.45;
        let data = format!("{{text:{{text:{}}},billboard:\"center\",line_width:150,background:1610612736,teleport_duration:{BEAT}}}", serde_json::json!(words));
        let Ok(id) = server::spawn_entity("minecraft:text_display", Location { yaw: 0.0, pitch: 0.0, ..e.location.offset(0.0, high, 0.0) }, Some(&data)) else { return };
        let _ = server::set_saved(id, false);
        if let Some(t) = server::get_entity(id) {
            self.bubbles.push(Bubble { text: t.uuid, who: e.id, until: now + 50 + words.len() as u64 * 3 / 2, high });
        }
        server::play_sound("minecraft:entity.villager.ambient", e.location, 0.5, 0.9 + self.rng.unit() as f32 * 0.25, None);
    }

    /// Adds goods of their own village to what somebody sells, once for each trade they take up.
    fn stock(&mut self, id: i32) {
        if !self.config.people.goods {
            return;
        }
        let Some(e) = server::get_entity(id) else { return };
        let Some(style) = folk::who(&e.kind).and_then(|b| towns::named(b.style)) else { return };
        let data = server::entity_data(id).unwrap_or_default();
        let trade = trade_of(&data);
        if names::trade(trade).is_none() || e.data("goods").as_deref() == Some(trade) {
            return;
        }
        let Ok(mut offers) = e.trades() else { return };
        // The game has not made up what they sell yet: then it would never do so.
        if offers.is_empty() {
            return;
        }
        offers.extend(goods::offers(style, &mut self.rng));
        match e.set_trades(&offers) {
            Ok(()) => drop(e.set_data("goods", trade)),
            Err(why) => log(LogLevel::Warn, &format!("the goods of a {trade} from {}: {why}", STYLES[style].name)),
        }
    }

    fn journal(&mut self, p: &Player) {
        let found = found_by(p);
        let rows = STYLES.iter().map(|s| {
            let been = found.contains(s.id);
            let card = Card::new("flint_panels:home", s.name).item(s.icon).value(if been { "Discovered" } else { "Undiscovered" });
            card.tone(if been { Tone::Green } else { Tone::Grey }).about(&format!("§7{}", s.about))
        });
        let mut panel = Panel::new("Villages", Body::Rows(rows.collect()));
        panel.note = "Settlement styles across the world".into();
        panel.right = format!("{} of {}", found.len(), STYLES.len());
        if let Err(e) = self.panels.show(p, panel) {
            log(LogLevel::Warn, &format!("the list of villages cannot open: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_is_read() {
        let d = r#"{Age:-300,VillagerData:{level:1,profession:"minecraft:farmer",type:"minecraft:plains"}}"#;
        assert_eq!(trade_of(d), "farmer");
        assert!(is_child(d) && !is_child("{Age:0}") && !is_child("{ForcedAge:-1}"));
        assert_eq!(trade_of("{}"), "none");
        let h = heart(r#"{Tags:["townsfolk.heart","townsfolk.style.canopy","townsfolk.size.city"]}"#).unwrap();
        assert_eq!((STYLES[h.0].id, h.1), ("canopy", Size::City));
        assert!(heart(r#"{Tags:["landmarks.work"]}"#).is_none());
    }

    #[test]
    fn everybody_is_in_one_group_and_within_its_reach() {
        let player = |id: i32, x: f64| Player {
            id,
            uuid: String::new(),
            name: String::new(),
            edition: Edition::Java,
            location: Location::new(x, 64.0, 0.0),
            game_mode: GameMode::Survival,
            health: 20.0,
            max_health: 20.0,
            food: 20,
            level: 0,
            op_level: 0,
            held_item: None,
            sneaking: false,
        };
        let all: Vec<Player> = [0.0, 40.0, -45.0, 80.0, 500.0, 45.0].iter().enumerate().map(|(i, x)| player(i as i32, *x)).collect();
        let groups = together(&all.iter().collect::<Vec<_>>());
        let mut ids: Vec<i32> = groups.iter().flat_map(|(_, of)| of.iter().map(|p| p.id)).collect();
        ids.sort_unstable();
        // The one at 500 is by themselves, all others are looked around once.
        assert_eq!((groups.len(), ids), (2, (0..6).collect()));
        assert!(groups.iter().all(|(ball, of)| of.iter().all(|p| ball.middle.distance(&p.location) + FAR <= ball.radius + 1e-6)));
    }

    #[test]
    fn towns_are_kept() {
        let t = Town { name: "Long Bend".into(), style: 3, size: Size::Town, at: BlockPos::new(-40, 71, 900) };
        assert_eq!(Town::read(&t.key(), &t.kept()), Some(t.clone()));
        assert!(t.has(&Location::new(0.0, 70.0, 880.0)) && !t.has(&Location::new(100.0, 70.0, 880.0)));
        assert!(t.marker().contains("\"tower\""));
    }
}
