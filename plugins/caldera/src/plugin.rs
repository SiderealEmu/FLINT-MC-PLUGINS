//! Events, chance and commands.

use crate::config::{self, Config, Spare};
use crate::eruption::{BEAT, Eruption, Phase, flows};
use crate::mountains::{self, Kind, Mountain};
use crate::raise::{self, Raise};
use crate::rng::Rng;
use crate::show::Scene;
use crate::smoke::Plume;
use crate::{content, feats, worlds};
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

/// So near to a volcano one is there.
const THERE: f64 = 256.0;
/// So long the ground trembles before, in ticks: by itself, and after a command.
const WARNS: (f64, f64) = (1800.0, 3000.0);
const WARNS_SOON: u64 = 300;
/// How far round its fire Saga's village is spared.
const HEARTH: i32 = 90;
const HOUR: f64 = 72_000.0;

pub struct Caldera {
    cfg: Config,
    rng: Rng,
    known: Vec<Mountain>,
    now: Option<Eruption>,
    raises: Vec<Raise>,
    /// Places that other plugins want to stay whole, by plugin.
    others: BTreeMap<String, Vec<Spare>>,
    /// What the plugin Tempest last said of the wind.
    wind: Option<Value>,
    tempest: bool,
    /// Bedrock players who have our fog.
    fogged: HashSet<i32>,
    /// The last word on the ash, and when it went out.
    said: (String, u64),
    beat: u64,
    /// The steam of those that sleep, by volcano.
    steam: HashMap<u32, Plume>,
}

/// Tempest's wind at a place, in blocks a second.
fn blows(wind: &Value, x: f64, z: f64) -> (f64, f64) {
    let n = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
    // (Its strongest is a storm of some 25 blocks a second.)
    let (mut vx, mut vz) = (n(wind, "x") * n(wind, "strength") * 25.0, n(wind, "z") * n(wind, "strength") * 25.0);
    for p in wind["patches"].as_array().into_iter().flatten() {
        let far = (n(p, "x") - x).hypot(n(p, "z") - z);
        let t = ((n(p, "radius") - far) / n(p, "edge").max(1.0)).clamp(0.0, 1.0);
        let share = t * t * (3.0 - 2.0 * t);
        vx += (n(p, "vx") - vx) * share;
        vz += (n(p, "vz") - vz) * share;
    }
    (vx, vz)
}

fn way(from: &Location, m: &Mountain) -> &'static str {
    const WAYS: [&str; 8] = ["east", "southeast", "south", "southwest", "west", "northwest", "north", "northeast"];
    let a = (m.z as f64 - from.z).atan2(m.x as f64 - from.x);
    WAYS[(a / std::f64::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize]
}

impl Caldera {
    /// All that is to stay whole.
    fn spared(&self) -> Vec<Spare> {
        let mut all: Vec<Spare> = self.cfg.spare.iter().filter_map(|s| config::spared(s)).chain(mountains::spared()).collect();
        all.extend(self.others.values().flatten().cloned());
        // Saga's village says where it is when asked.
        if let Ok(Some(at)) = server::ask("saga", "hearth", "") {
            let w: Vec<&str> = at.split(' ').collect();
            if let [d, x, _, z] = w[..] {
                all.extend(config::spared(&format!("{d} {x} {z} {HEARTH}")));
            }
        }
        if self.cfg.spare_spawn > 0 {
            let s = server::spawn_location().block();
            all.push(Spare { dimension: s.dimension.id(), x: s.x, z: s.z, radius: self.cfg.spare_spawn });
        }
        all
    }

    fn spared_in(&self, dimension: &str) -> Vec<Spare> {
        self.spared().into_iter().filter(|s| s.dimension == dimension).collect()
    }

    fn erupt(&mut self, m: Mountain, giant: bool, warns: u64) -> Result<(), String> {
        if let Some(e) = &self.now {
            return Err(format!("{} is already erupting (only one eruption can run at a time). Use /volcano calm to stop it.", e.m.name()));
        }
        let spared = self.spared_in(&m.dimension);
        let e = Eruption::new(m, giant, warns, server::game_time(), &self.cfg, spared, &mut self.rng).ok_or("That volcano's dimension is not loaded.")?;
        self.now = Some(e);
        self.mark();
        Ok(())
    }

    /// Puts it on the maps while it erupts.
    fn mark(&self) {
        let Some(e) = &self.now else { return };
        let world = e.m.dimension.trim_start_matches("minecraft:");
        let body = json!({"id": "eruption", "name": format!("{} (Erupting)", e.m.name()), "world": world, "x": e.m.x, "y": e.m.y, "z": e.m.z, "icon": "flag", "color": "red"});
        server::publish("maps:marker", &body.to_string());
    }

    /// It is over.
    fn over(&mut self) {
        let Some(e) = self.now.take() else { return };
        let (id, rests) = (e.m.id, server::game_time() + (self.cfg.rest_hours * HOUR) as u64);
        e.end();
        if let Some(m) = self.known.iter_mut().find(|m| m.id == id) {
            m.rests = rests;
            m.save();
        }
        server::publish("maps:marker", r#"{"id":"eruption","remove":true}"#);
    }

    /// How far the wind carries smoke in a tick, over a place.
    fn drift(&self, m: &Mountain) -> (f64, f64) {
        let Some(w) = self.wind.as_ref().filter(|w| w["dimension"] == m.dimension.as_str()) else {
            // Without weather there is always a light wind.
            return (0.055, 0.03);
        };
        let (x, z) = blows(w, m.x as f64, m.z as f64);
        let far = x.hypot(z).max(0.001);
        // (High up it blows harder than on the ground, but the column is to stay one.)
        let much = (far / 20.0 * 0.5).min(0.28) / far;
        (x * much, z * much)
    }

    fn eruption(&mut self, players: &[Player]) {
        let now = server::game_time();
        let Some(m) = self.now.as_ref().map(|e| e.m.clone()) else { return };
        let wind = self.drift(&m);
        let Some(e) = &mut self.now else { return };
        let was = e.phase;
        let goes_on = e.beat(now, &self.cfg, players, wind, &mut self.rng);
        if was == Phase::Stirs && self.beat % 40 == 0 {
            for p in players.iter().filter(|p| m.away(&p.location) < THERE) {
                p.send_action_bar(&format!("§7The ground trembles... {} is waking up!", m.name()));
            }
        }
        if was == Phase::Stirs && e.phase == Phase::Erupts {
            for p in players.iter().filter(|p| m.away(&p.location) < 500.0) {
                server::send_title(p.id, "", &format!("§6{} is erupting!", m.name()), 5, 60, 20);
            }
        }
        if !goes_on {
            self.over();
        }
    }

    /// Tells other plugins where ash falls, and lays Bedrock's fog if none of them does.
    fn ash(&mut self, players: &[Player], anyway: bool) {
        let now = server::game_time();
        let ash = self.now.as_ref().and_then(|e| e.ash(now).map(|(radius, strength)| (e.m.clone(), radius, strength)));
        let said = match &ash {
            Some((m, radius, strength)) => json!([{"id": m.id, "dimension": m.dimension, "x": m.x, "z": m.z, "radius": radius, "strength": (strength * 20.0).round() / 20.0, "color": "#4a4542"}]).to_string(),
            None => "[]".into(),
        };
        if anyway || said != self.said.0 || now >= self.said.1 + 1200 {
            server::publish("caldera:ash", &said);
            self.said = (said, now);
        }
        for p in players.iter().filter(|p| p.edition == Edition::Bedrock) {
            let under = !self.tempest && ash.as_ref().is_some_and(|(m, radius, strength)| *strength > 0.25 && p.location.dimension.id() == m.dimension && m.away(&p.location) < radius * 0.8);
            if under != self.fogged.contains(&p.id) {
                let fogs: &[&str] = if under { &[content::FOG] } else { &[] };
                if let Err(e) = p.set_fogs(fogs) {
                    warn!("no fog: {e}");
                }
                if under { self.fogged.insert(p.id) } else { self.fogged.remove(&p.id) };
            }
        }
    }

    /// Every five seconds, with somebody online: finds volcanoes, and sees who is at one.
    fn look_round(&mut self, players: &[Player]) {
        // (One look finds all there are in a dimension's land that is in play.)
        let mut looked: Vec<Dimension> = Vec::new();
        for p in players {
            if !looked.contains(&p.location.dimension) {
                looked.push(p.location.dimension);
                mountains::look(&mut self.known, p.location);
            }
        }
        for m in &self.known {
            let mut near = players.iter().filter(|p| m.away(&p.location) < THERE && p.location.dimension.id() == m.dimension).peekable();
            if near.peek().is_none() {
                continue;
            }
            for p in near {
                let (away, up) = (m.away(&p.location), p.location.y - m.y as f64);
                if away < m.kind.crater() + 9.0 && up > m.kind.pool() - 6.0 && up < m.kind.pool() + 12.0 {
                    feats::give(p, "caldera:rim");
                }
                if away < 22.0 && (-75.0..-14.0).contains(&up) {
                    feats::give(p, "caldera:inside");
                }
            }
        }
    }

    /// Once a minute: whether a volcano wakes up.
    fn chance(&mut self, players: &[Player]) {
        if !self.cfg.erupts || self.now.is_some() {
            return;
        }
        let now = server::game_time();
        let near = |m: &&Mountain| players.iter().any(|p| m.away(&p.location) < THERE && p.location.dimension.id() == m.dimension && p.game_mode != GameMode::Spectator);
        let awake: Vec<Mountain> = self.known.iter().filter(|m| m.rests <= now).filter(near).cloned().collect();
        for m in awake {
            if self.rng.chance(1.0 / (self.cfg.hours * 60.0)) {
                let giant = self.rng.chance(self.cfg.giant);
                let warns = self.rng.within(WARNS.0, WARNS.1) as u64;
                if let Err(e) = self.erupt(m, giant, warns) {
                    warn!("{e}");
                }
                return;
            }
        }
    }

    fn raise(&mut self, p: &Player, kind: Kind, far: f64, then: Option<bool>) -> Result<String, String> {
        let yaw = (p.location.yaw as f64).to_radians();
        let at = p.location.offset(-yaw.sin() * far, 0.0, yaw.cos() * far).block();
        let (cx, cz) = (at.x >> 4, at.z >> 4);
        let r = if kind == Kind::Great { 9 } else { 6 };
        let chunks: Vec<ChunkPos> = (-r..=r).flat_map(|x| (-r..=r).map(move |z| ChunkPos { dimension: at.dimension, x: cx + x, z: cz + z })).collect();
        server::hold_chunks(&chunks)?;
        self.raises.push(Raise::new(kind, at, chunks, then, &mut self.rng));
        Ok(format!("Raising a volcano at {}, {} (about {far:.0} blocks away).", at.x, at.z))
    }

    /// A volcano stands, or could not be built.
    fn risen(&mut self, r: Raise, done: Result<(), String>) {
        let middle = Location::in_dimension(r.at.dimension, r.at.x as f64, r.at.y as f64, r.at.z as f64);
        mountains::look(&mut self.known, middle);
        let new = self.known.iter().filter(|m| m.away(&middle) < 60.0 && m.dimension == r.at.dimension.id()).max_by_key(|m| m.id).cloned();
        match (done, new) {
            (Ok(()), Some(m)) => {
                if let Some(giant) = r.then {
                    if let Err(e) = self.erupt(m, giant, WARNS_SOON) {
                        warn!("{e}");
                    }
                }
            }
            (Ok(()), None) => warn!("the new volcano has no crater"),
            (Err(e), _) => warn!("no volcano can be raised there: {e}"),
        }
        server::release_chunks(&r.chunks);
    }

    // ---------- commands ----------

    fn list(&self, player: Option<&Player>) -> String {
        let mut lines = Vec::new();
        if let Some(e) = &self.now {
            let what = match e.phase {
                Phase::Stirs => "is rumbling",
                Phase::Erupts if e.giant => "is undergoing a giant eruption",
                Phase::Erupts => "is erupting",
                Phase::Wanes => "is calming down",
                Phase::Cools => "is quiet again; its lava is cooling",
            };
            lines.push(format!("§6{} {what}.", e.m.name()));
        }
        let mut all: Vec<&Mountain> = self.known.iter().collect();
        if let Some(p) = player {
            all.retain(|m| m.dimension == p.location.dimension.id());
            all.sort_by_key(|m| m.away(&p.location) as i64);
        }
        if all.is_empty() {
            lines.push("No volcanoes discovered yet. Explore newly generated hot or mountainous terrain to find them.".into());
        }
        for m in all.iter().take(8) {
            lines.push(match player {
                Some(p) => format!("{}: {:.0} blocks {} §7({}, {})", m.name(), m.away(&p.location), way(&p.location, m), m.x, m.z),
                None => format!("{}: {} {} {} ({})", m.name(), m.x, m.y, m.z, m.kind.id()),
            });
        }
        lines.join("\n")
    }

    /// The volcano that is meant: the nearest, or on the console the one that was found last.
    fn meant(&self, player: Option<&Player>) -> Option<Mountain> {
        match player {
            Some(p) => self.known.iter().filter(|m| m.dimension == p.location.dimension.id()).min_by_key(|m| m.away(&p.location) as i64).cloned(),
            None => self.known.last().cloned(),
        }
    }

    fn command(&mut self, sender: &CommandSender, args: &[String]) -> Result<String, String> {
        let player = match sender {
            CommandSender::Player(p) => Some(p.clone()),
            _ => None,
        };
        let word = args.first().map_or("", String::as_str);
        let second = args.get(1).map(String::as_str);
        if matches!(word, "" | "list") {
            return Ok(self.list(player.as_ref()));
        }
        if player.as_ref().is_some_and(|p| !p.has_permission("caldera.admin")) {
            return Err("You don't have permission for that. Use /volcano to list discovered volcanoes.".into());
        }
        let stands = || player.as_ref().ok_or("Only players can use this command because it uses your location.");
        match word {
            "erupt" => {
                let giant = match second {
                    Some("giant") => true,
                    Some("small") => false,
                    None => self.rng.chance(self.cfg.giant),
                    _ => return Err("Usage: /volcano erupt [small|giant]".into()),
                };
                let m = self.meant(player.as_ref()).ok_or("No volcanoes discovered in this dimension yet. Find one first, or use /volcano raise to create one.")?;
                let name = m.name();
                self.erupt(m, giant, WARNS_SOON)?;
                Ok(format!("{name} begins to rumble. Eruption in 15 seconds."))
            }
            "calm" => {
                let now = server::game_time();
                let e = self.now.as_mut().ok_or("No volcano is currently erupting.")?;
                e.calm(now, &mut self.rng);
                Ok(format!("{} is calming down. Its lava will cool into stone over the next few minutes.", e.m.name()))
            }
            "raise" => {
                let kind = second.map_or(Some(Kind::Great), Kind::named).ok_or("Usage: /volcano raise [great|lesser]")?;
                let p = stands()?;
                self.raise(p, kind, if kind == Kind::Great { 175.0 } else { 125.0 }, None)
            }
            // For Test Bench.
            "test" => {
                if self.now.is_some() {
                    return Err("A volcano is already erupting.".into());
                }
                let p = stands()?;
                self.raise(p, Kind::Great, 190.0, Some(true))
            }
            "protect" => {
                let radius: i32 = second.and_then(|r| r.parse().ok()).filter(|r| (1..=2000).contains(r)).ok_or("Usage: /volcano protect <radius> (1-2000 blocks around you)")?;
                let b = stands()?.location.block();
                mountains::spare(&Spare { dimension: b.dimension.id(), x: b.x, z: b.z, radius })?;
                Ok(format!("Protected a {radius}-block radius around here from future eruptions."))
            }
            "unprotect" => {
                let b = stands()?.location.block();
                match mountains::unspare(&b.dimension.id(), b.x, b.z) {
                    0 => Err("No protected zones found at your location.".into()),
                    n => Ok(format!("Removed {n} protected zone(s).")),
                }
            }
            "status" => Ok(match &self.now {
                Some(e) => json!({"id": e.m.id, "phase": format!("{:?}", e.phase), "giant": e.giant, "lava": e.lava(), "burst": e.burst(), "rock": e.rock, "next_rock": e.next_rock(server::game_time()), "x": e.m.x, "y": e.m.y, "z": e.m.z, "force": e.force(server::game_time())}).to_string(),
                None => json!({"phase": null, "known": self.known.len()}).to_string(),
            }),
            "reload" => {
                self.cfg = Config::load()?;
                Ok("Reloaded config.toml.".into())
            }
            _ => Err("Usage: /volcano [list|erupt|calm|raise|protect|unprotect|reload]".into()),
        }
    }
}

fn offer_tests() {
    server::publish("testbench:test", include_str!("../testbench/giant.toml"));
}

impl Plugin for Caldera {
    fn enable() -> Result<Self, String> {
        worlds::storage(&["mountain/", "flow/", "spare/"]);
        let cfg = Config::load()?;
        permission::declare("caldera.admin", "Trigger, calm, and raise volcanoes, and manage protected zones", 2)?;
        Command::new("volcano").description("List discovered volcanoes or manage eruptions").usage("/volcano [list|erupt|calm|raise|protect|unprotect|reload]").register()?;
        server::schedule(BEAT as u32, BEAT as u32);
        offer_tests();
        let seed = server::game_time() ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let mut c = Caldera {
            cfg,
            rng: Rng::new(seed),
            known: mountains::load(),
            now: None,
            raises: Vec::new(),
            others: BTreeMap::new(),
            wind: None,
            tempest: false,
            fogged: HashSet::new(),
            said: ("[]".into(), 0),
            beat: 0,
            steam: HashMap::new(),
        };
        for topic in ["tempest:ask", "caldera:spare?"] {
            server::publish(topic, "");
        }
        if let Some(m) = c.known.iter().find(|m| !storage::keys(&flows(m.id)).is_empty()).cloned() {
            let spared = c.spared_in(&m.dimension);
            c.now = Eruption::left_over(m, server::game_time(), &c.cfg, spared, &mut c.rng);
        }
        Ok(c)
    }

    fn disable(&mut self) {
        self.steam.values_mut().for_each(Plume::clear);
        if let Some(e) = &mut self.now {
            e.stop();
            server::publish("caldera:ash", "[]");
            server::publish("maps:marker", r#"{"id":"eruption","remove":true}"#);
        }
    }

    fn content() -> Content {
        let land = Config::load().unwrap_or_default().land;
        let others: Vec<String> = server::plugins().into_iter().map(|p| p.id.to_lowercase()).collect();
        content::content(&land, &others)
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        // A little at a time.
        let builds = self.raises.iter().position(Raise::builds);
        if let Some(n) = builds
            && self.raises[n].go_on()
        {
            let r = self.raises.remove(n);
            self.risen(r, Ok(()));
        }
        // (What is only half built is not looked for.)
        let look = self.beat % 25 == 0 && builds.is_none();
        // A volcano that sleeps smokes a little.
        let smokes = self.beat % 3 == 0 && !self.known.is_empty();
        if self.now.is_none() && !look && !smokes {
            return Outcome::Allow;
        }
        let players = server::online_players();
        if self.now.is_some() {
            self.eruption(&players);
        }
        if self.beat % 10 == 0 && (self.now.is_some() || self.said.0 != "[]") {
            self.ash(&players, false);
        }
        if players.is_empty() {
            return Outcome::Allow;
        }
        if look {
            self.look_round(&players);
        }
        if smokes {
            let now = server::game_time();
            for m in &self.known {
                let sleeps = self.now.as_ref().is_none_or(|e| e.m.id != m.id) && players.iter().any(|p| m.away(&p.location) < 220.0 && p.location.dimension.id() == m.dimension);
                if sleeps {
                    let s = Scene { m, giant: false, cfg: &self.cfg, players: &players, wind: self.drift(m) };
                    let plume = self.steam.entry(m.id).or_default();
                    s.steam(plume, now, 0.6, &mut self.rng);
                    s.drift(plume, now);
                } else if let Some(mut plume) = self.steam.remove(&m.id) {
                    plume.clear();
                }
            }
        }
        if self.beat % 300 == 0 {
            self.chance(&players);
        }
        Outcome::Allow
    }

    fn on_chunks_ready(&mut self, chunks: Vec<ChunkPos>) -> Outcome {
        if let Some(n) = self.raises.iter().position(|r| r.chunks == chunks)
            && let Err(e) = self.raises[n].begin()
        {
            let r = self.raises.remove(n);
            self.risen(r, Err(e));
        }
        Outcome::Allow
    }

    fn run_job(name: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        if name == raise::JOB { raise::job(&input) } else { Err(format!("no job {name}")) }
    }

    fn on_job_progress(&mut self, job: u32, _name: String, data: Vec<u8>) -> Outcome {
        if let Some(r) = self.raises.iter_mut().find(|r| r.is(job)) {
            r.more(data);
        }
        Outcome::Allow
    }

    fn on_job_done(&mut self, job: u32, _name: String, end: Result<Vec<u8>, String>) -> Outcome {
        if let Some(n) = self.raises.iter().position(|r| r.is(job)) {
            match end {
                Ok(_) => self.raises[n].whole(),
                Err(e) => {
                    let r = self.raises.remove(n);
                    self.risen(r, Err(e));
                }
            }
        }
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        match topic.as_str() {
            "caldera:ask" => self.ash(&[], true),
            // Lines as in the config: "dimension x z radius". Each message takes the place of that plugin's last.
            "caldera:spare" => {
                self.others.insert(from, payload.lines().filter_map(config::spared).collect());
            }
            "tempest:here" => self.tempest = true,
            "tempest:wind" => {
                if let Ok(w) = serde_json::from_str::<Value>(&payload) {
                    self.tempest = w["gone"] != true;
                    if !self.tempest {
                        self.wind = None;
                    } else if self.wind.is_none() || w["dimension"] == "minecraft:overworld" {
                        self.wind = Some(w);
                    }
                }
            }
            "maps:ready" => self.mark(),
            "testbench:tests?" => offer_tests(),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_plugin_stop(&mut self, id: String, _why: PluginEnd) -> Outcome {
        if id == "tempest" {
            (self.tempest, self.wind) = (false, None);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.fogged.remove(&player.id);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        match self.command(&sender, &args) {
            Ok(text) => server::reply(&text),
            Err(text) => server::reply(&format!("§c{text}")),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let owner = match &sender {
            CommandSender::Player(p) => p.has_permission("caldera.admin"),
            _ => true,
        };
        let words: &[&str] = match (args.len(), args.first().map(String::as_str)) {
            (0 | 1, _) if owner => &["list", "erupt", "calm", "raise", "protect", "unprotect", "reload"],
            (0 | 1, _) => &["list"],
            (2, Some("erupt")) if owner => &["small", "giant"],
            (2, Some("raise")) if owner => &["great", "lesser"],
            _ => return None,
        };
        let last = args.last().map_or("", String::as_str).to_lowercase();
        Some(words.iter().filter(|w| w.starts_with(&last)).map(|w| w.to_string()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wind_is_read() {
        let w = json!({"x": 1.0, "z": 0.0, "strength": 0.4, "patches": [{"x": 100.0, "z": 0.0, "radius": 50.0, "edge": 10.0, "vx": 0.0, "vz": -8.0}]});
        assert_eq!(blows(&w, -500.0, 0.0), (10.0, 0.0));
        assert_eq!(blows(&w, 100.0, 0.0), (0.0, -8.0));
    }

    #[test]
    fn ways_are_named() {
        let m = Mountain { id: 1, kind: Kind::Great, dimension: "minecraft:overworld".into(), x: 0, y: 0, z: -100, rests: 0 };
        assert_eq!(way(&Location::new(0.0, 0.0, 0.0), &m), "north");
    }
}
