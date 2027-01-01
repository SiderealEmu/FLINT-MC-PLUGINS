//! The beat of it all: when storms form, who is told, and the commands.

use crate::config::{self, Config, Spare};
use crate::feel::{self, Air, Ash, Person, Season};
use crate::funnel::{self, Twister};
use crate::ground::{self, Bolts, Snow};
use crate::storms::{Climate, Dice, Kind, Sky, climate};
use crate::tools::{self, Tools};
use crate::trees;
use crate::{crowd, looks, worlds};
use flint_plugin::prelude::*;
use flint_plugin::{FollowedBlock, warn};
use serde_json::{Value, json};
use std::collections::HashMap;

/// The land is seen to in a step of its own each second, not in one in which everybody's air is as well.
const SECOND: u64 = 10;
/// The weather there is, which belongs to the world.
const SKY: &str = "sky";
/// Players this near each other share their weather when it comes to making it.
const TOGETHER: f64 = 500.0;
/// So many storms near a group of players are enough.
const ENOUGH: usize = 3;
/// What `/tempest show` shows, and for how many seconds.
const SHOWN: [(Kind, f64); 6] = [(Kind::Windstorm, 35.0), (Kind::Fog, 35.0), (Kind::Sandstorm, 35.0), (Kind::Blizzard, 35.0), (Kind::Hail, 25.0), (Kind::Tornado, 180.0)];
/// How long after a word of it another plugin's ash counts, in ticks.
const ASH_LASTS: u64 = 3600;
/// A cloud's underside, unless a plugin that draws clouds says otherwise.
const CLOUDS: f64 = 192.0;
/// How far round its fire Saga's village stays whole, as Caldera has it.
const HEARTH: i32 = 90;

pub struct Tempest {
    cfg: Config,
    sky: Sky,
    dice: Dice,
    season: Season,
    /// Another plugin sees to crops.
    crops: bool,
    ash: HashMap<String, (u64, Vec<Ash>)>,
    /// Places other plugins want to stay whole.
    spare: HashMap<String, Vec<Spare>>,
    people: HashMap<i32, Person>,
    /// Where those in the overworld were when all were last asked for.
    out: Vec<Location>,
    bolts: Bolts,
    snow: Snow,
    twisters: HashMap<u64, Twister>,
    tools: Tools,
    /// Clicks are told of.
    clicks: bool,
    base: f64,
    spawn: Location,
    griefing: bool,
    /// What others were told last, and when.
    told: (String, String, u64),
    chart: crate::chart::Chart,
    rained: Vec<WeatherArea>,
    devil: Option<(Location, u64)>,
    /// When the world's weather was last changed by a command, so that it isn't taken for the game's own.
    ordered: u64,
    /// The game's steps since the start. The server's own count goes on by the clock when `/tick rate` slows the game.
    steps: u64,
    /// Where all kinds are shown one by one, which is next, and when.
    show: Option<(Location, usize, u64)>,
}

fn number(v: &Value, name: &str) -> f64 {
    v[name].as_f64().unwrap_or(0.0)
}

fn round(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

/// How dark the night is at a time of day.
fn night(time: u32) -> f64 {
    let t = (time % 24000) as f64;
    match t {
        t if t < 11800.0 => 0.0,
        t if t < 13800.0 => (t - 11800.0) / 2000.0,
        t if t < 22200.0 => 1.0,
        t => (1.0 - (t - 22200.0) / 1600.0).max(0.0),
    }
}

impl Tempest {
    fn save(&mut self) {
        match serde_json::to_string(&self.sky) {
            Ok(text) => {
                if let Err(e) = server::storage_set(SKY, &text) {
                    warn!("the weather is not kept: {e}");
                }
            }
            Err(e) => warn!("the weather is not kept: {e}"),
        }
        self.snow.save();
    }

    fn winter(&self, biome: &str) -> bool {
        self.season.of(biome) == Some("winter")
    }

    /// New weather, now and then, for each group of players.
    fn form(&mut self, groups: &[(Location, f64)]) {
        for (at, _) in groups {
            if self.dice.part() > 1.0 / (self.cfg.minutes_between * 60.0) {
                continue;
            }
            let near = self.sky.storms.iter().filter(|s| (s.x - at.x).hypot(s.z - at.z) < 1500.0).count();
            if near >= ENOUGH {
                continue;
            }
            let biome = server::biome(at.block());
            let season = self.season.of(&biome).map(str::to_string);
            if let Some(kind) = self.sky.choose(climate(&biome), season.as_deref(), &self.cfg.never, &mut self.dice) {
                self.sky.send(kind, at.x, at.z, &mut self.dice);
            }
        }
    }

    /// Flint is told where it rains.
    fn rain(&mut self) {
        let areas: Vec<WeatherArea> = self
            .sky
            .storms
            .iter()
            .filter_map(|s| {
                let (t, much) = (s.kind.traits(), s.falling() as f32);
                // A tornado's sky stays light enough for it to be seen from afar: its lightning is only what the plugin throws.
                let thunder = if s.kind == Kind::Tornado { 0.0 } else { t.thunder };
                (t.rain * much > 0.01).then(|| WeatherArea { x: s.x.round(), z: s.z.round(), radius: s.radius.round(), edge: s.edge().round(), rain: (t.rain * much * 50.0).round() / 50.0, thunder: (thunder * much * 50.0).round() / 50.0 })
            })
            .collect();
        let same = areas.len() == self.rained.len() && areas.iter().zip(&self.rained).all(|(a, b)| (a.x, a.z, a.rain, a.thunder) == (b.x, b.z, b.rain, b.thunder));
        if !same {
            match server::set_weather_areas(Dimension::Overworld, Some(&areas)) {
                Ok(()) => self.rained = areas,
                Err(e) => warn!("it does not rain: {e}"),
            }
        }
    }

    fn storms_json(&self) -> String {
        let all: Vec<Value> = self
            .sky
            .storms
            .iter()
            // (From its first seconds on: its clouds are on their way before it rains.)
            .filter(|s| s.strength() > 0.002)
            .map(|s| {
                let t = s.kind.traits();
                json!({ "id": s.id, "kind": s.kind.id(), "dimension": "minecraft:overworld", "x": s.x.round(), "z": s.z.round(), "radius": s.radius.round(), "edge": s.edge().round(),
                    "strength": round(s.strength()), "cover": t.cover, "dark": t.dark, "vx": round(s.vx), "vz": round(s.vz) })
            })
            .collect();
        Value::from(all).to_string()
    }

    fn wind_json(&self) -> String {
        let fair = self.sky.fair_wind();
        let (x, z) = fair.way();
        let patches: Vec<Value> = self
            .sky
            .storms
            .iter()
            .filter(|s| s.strength() > 0.02)
            .map(|s| {
                let own = self.sky.wind_of(s, fair);
                let (tx, tz) = own.way();
                json!({ "id": s.id, "x": s.x.round(), "z": s.z.round(), "radius": s.radius.round(), "edge": s.edge().round(), "to_x": round(tx), "to_z": round(tz),
                    "strength": round(own.strength()), "vx": round(s.vx), "vz": round(s.vz) })
            })
            .collect();
        json!({ "dimension": "minecraft:overworld", "x": round(x), "z": round(z), "strength": round(fair.strength()), "cover": round(self.sky.fair_cover()), "patches": patches }).to_string()
    }

    /// Other plugins hear of it when it changed, and once a minute anyway.
    fn publish(&mut self, now: u64, anyway: bool) {
        let (storms, wind) = (self.storms_json(), self.wind_json());
        let anyway = anyway || now >= self.told.2 + 1200;
        if anyway {
            self.told.2 = now;
        }
        if anyway || storms != self.told.0 {
            server::publish("tempest:storms", &storms);
            self.told.0 = storms;
        }
        if self.cfg.maps {
            self.chart.draw(&self.sky.storms, now);
        }
        if anyway || wind != self.told.1 {
            server::publish("tempest:wind", &wind);
            self.told.1 = wind;
        }
    }

    /// Every second, while anybody is there to have weather.
    fn second(&mut self, now: u64) {
        self.sky.pass(1.0);
        let groups = crowd::groups(&self.out, TOGETHER);
        self.go_on_showing(now);
        if self.show.is_none() {
            self.form(&groups);
        }
        self.rain();
        if now / 20 % 2 == 0 {
            self.publish(now, false);
        }
        let close = crowd::groups(&self.out, 48.0);
        for (at, r) in &close {
            let biome = server::biome(at.block());
            let (land, winter) = (climate(&biome), self.winter(&biome));
            let a = ground::around(&self.sky, at, land, winter);
            let feel = &self.cfg.feel;
            if a.thunder > 0.3 && feel.lightning_seeks {
                self.bolts.choose(at, a.thunder, now, &mut self.dice);
            }
            if a.rain > 0.3 && feel.rain_grows && !self.crops {
                ground::water_crops(at, a.rain, &mut self.dice);
            }
            if a.blizzard > 0.3 && feel.snow_piles && (land == Climate::Cold || winter) {
                self.snow.pile(at, a.blizzard, &mut self.dice);
            }
            if feel.wind_pushes {
                ground::carry(at, 24.0 + r, self.sky.wind_at(at.x, at.z));
            }
            if self.devil.is_none() && land == Climate::Dry && a.rain == 0.0 && night(server::time_of_day()) == 0.0 && self.dice.part() < 0.02 {
                self.devil = ground::devil(at, &mut self.dice).map(|d| (d, now + 160));
            }
        }
        if now / 20 % 4 == 0 {
            let (sky, season) = (&self.sky, &self.season);
            self.snow.melt(&mut self.dice, |at| {
                let biome = server::biome(at);
                // Where there are seasons, their plugin sees to all snow.
                season.of(&biome).is_some() || sky.felt(at.x as f64, at.z as f64, climate(&biome), false).kind == Some(Kind::Blizzard)
            });
        }
        self.tools.beat(&self.sky, &self.season, now);
        self.griefing = server::game_rule("mob_griefing").is_none_or(|v| v != "false");
        self.ash.retain(|_, (since, _)| now < *since + ASH_LASTS);
        if now / 20 % 10 == 1 {
            // Saga's village says where it is when asked.
            let at = server::ask("saga", "hearth", "").ok().flatten();
            let fire = at.as_deref().and_then(|at| match at.split(' ').collect::<Vec<_>>()[..] {
                [d, x, _, z] => Spare::read(&format!("{d} {x} {z} {HEARTH}")),
                _ => None,
            });
            self.spare.insert("saga hearth".into(), fire.into_iter().collect());
        }
        if now / 20 % 60 == 0 {
            self.save();
        }
    }

    fn spin(&mut self, now: u64, folk: &[Player]) {
        let near = |x: f64, z: f64| folk.iter().any(|p| p.location.dimension == Dimension::Overworld && (p.location.x - x).hypot(p.location.z - z) < funnel::SEEN);
        let feet: Vec<_> = self.sky.storms.iter().filter_map(|s| s.funnel()).filter(|f| near(f.x, f.z)).collect();
        self.twisters.retain(|id, t| {
            let there = feet.iter().any(|f| f.storm == *id);
            if !there {
                t.gone();
            }
            there
        });
        let spare: Vec<Spare> = self.spare.values().flatten().copied().collect();
        for f in feet {
            let t = self.twisters.entry(f.storm).or_insert_with(|| Twister::new(Dimension::Overworld, self.base));
            t.beat(&f, &self.cfg, (&self.spawn, &spare), self.griefing, now, &mut self.dice);
        }
    }

    fn feel(&mut self, now: u64, folk: &[Player]) {
        let feet: Vec<(Location, f64)> = self.twisters.values().map(|t| (t.at, t.grown)).collect();
        let ash: Vec<Ash> = self.ash.values().flat_map(|(_, a)| a.iter().cloned()).collect();
        let air = Air { cfg: &self.cfg, sky: &self.sky, ash: &ash, season: &self.season, now, night: night(server::time_of_day()), feet: &feet };
        for p in folk {
            let person = self.people.entry(p.id).or_insert_with(Person::new);
            if p.location.dimension == Dimension::Overworld {
                person.beat(p, &air, &mut self.dice);
            } else {
                person.clear(p);
            }
        }
    }

    // ----- commands -----

    /// `/weather` by somebody who may: the sky above everybody does as they say.
    fn order(&mut self, line: &str) {
        let mut words = line.trim_start_matches('/').split_whitespace();
        if !matches!(words.next(), Some("weather" | "minecraft:weather")) {
            return;
        }
        let kind = match words.next() {
            Some("clear") => None,
            Some("rain") => Some(Kind::Rain),
            Some("thunder") => Some(Kind::Thunderstorm),
            _ => return,
        };
        self.ordered = self.steps;
        // It is told seconds, or ticks with a `t`, or days with a `d`.
        let lasts = words.next().and_then(|w| {
            let (n, unit) = w.split_at(w.find(|c: char| c.is_alphabetic()).unwrap_or(w.len()));
            let n: f64 = n.parse().ok()?;
            Some(match unit {
                "s" => n,
                "d" => n * 1200.0,
                _ => n / 20.0,
            })
        });
        self.sky.storms.iter_mut().for_each(|s| s.end(20.0));
        let Some(kind) = kind else { return };
        let out: Vec<Location> = server::online_players().iter().filter(|p| p.location.dimension == Dimension::Overworld).map(|p| p.location).collect();
        for (at, _) in crowd::groups(&out, 200.0) {
            self.overhead(kind, &at, lasts.unwrap_or(600.0), None);
        }
    }

    /// Weather right here and now.
    fn overhead(&mut self, kind: Kind, at: &Location, lasts: f64, radius: Option<f64>) {
        let s = self.sky.begin(kind, at.x, at.z, &mut self.dice);
        s.life = lasts.clamp(40.0, 86400.0);
        s.build = 12.0;
        s.fade = (s.life * 0.3).min(60.0);
        s.power = 1.0;
        if let Some(r) = radius {
            s.radius = r.clamp(30.0, 4000.0);
        }
        // It stays where it was asked for.
        (s.vx, s.vz) = (s.vx * 0.15, s.vz * 0.15);
    }

    /// One kind after the other for whoever wants to see them all.
    fn go_on_showing(&mut self, now: u64) {
        let Some((at, n, due)) = self.show else { return };
        if now < due {
            return;
        }
        self.sky.storms.iter_mut().for_each(|s| s.end(8.0));
        self.show = SHOWN.get(n).map(|(kind, seconds)| {
            self.overhead(*kind, &at, *seconds + 8.0, Some(300.0));
            let s = self.sky.storms.last_mut().expect("just made");
            (s.asked, s.build, s.fade) = (true, 8.0, 8.0);
            (at, n + 1, now + *seconds as u64 * 20)
        });
    }

    fn list(&self, at: Option<&Location>) -> String {
        let fair = self.sky.fair_wind();
        let mut lines = vec![format!("§fClear-weather wind: {}{}", tools::words(fair.strength()).to_lowercase(), if fair.strength() < 0.05 { String::new() } else { format!(" from the {}", tools::from(fair)) })];
        for s in &self.sky.storms {
            let far = at.map_or(String::new(), |a| format!(", {:.0} blocks away", (s.x - a.x).hypot(s.z - a.z)));
            lines.push(format!("§e{}§f at {:.0}, {:.0}{far} — {:.0} blocks wide, {:.0}% intensity, {:.0}m left", s.kind.id(), s.x, s.z, s.radius * 2.0, s.strength() * 100.0, (s.life - s.age) / 60.0));
        }
        if self.sky.storms.is_empty() {
            lines.push("§7No active storms".into());
        }
        lines.join("\n")
    }
}

impl Plugin for Tempest {
    fn content() -> Content {
        looks::content()
    }

    fn enable() -> Result<Self, String> {
        worlds::storage(&[SKY, "snow"]);
        let cfg = config::parse(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        let seed = server::get_server_info().seed as u64 ^ server::game_time();
        let sky: Sky = server::storage_get(SKY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| Sky { clock: (seed % 50_000) as f64, ..Sky::default() });
        Command::new("tempest")
            .description("View, spawn, or clear localized weather and wind")
            .usage("/tempest [make <type> [minutes] [radius] | send <type> | show | end | wind <0-100|auto>]")
            .op_level(2)
            .register()?;
        // Each clock stands still, so that only those who are given a time of it see any of it.
        for name in looks::clocks() {
            let clock = looks::clock(name);
            for line in [format!("time of {clock} set 0"), format!("time of {clock} pause")] {
                if let Err(e) = server::run_quietly(&line)
                    && !e.contains("already")
                {
                    warn!("fog on Java may be wrong: /{line}: {e}");
                }
            }
        }
        Tools::follow()?;
        server::hear("on_interact", false)?;
        server::schedule(1, 1);
        let mut t = Tempest {
            cfg,
            sky,
            dice: Dice::new(seed),
            season: Season::default(),
            crops: false,
            ash: HashMap::new(),
            spare: HashMap::new(),
            people: HashMap::new(),
            out: Vec::new(),
            bolts: Bolts::new(),
            snow: Snow::load(),
            twisters: HashMap::new(),
            tools: Tools::default(),
            clicks: false,
            base: CLOUDS,
            spawn: server::spawn_location(),
            griefing: true,
            told: (String::new(), String::new(), 0),
            chart: Default::default(),
            rained: Vec::new(),
            devil: None,
            ordered: 0,
            steps: 0,
            show: None,
        };
        server::set_weather_areas(Dimension::Overworld, Some(&[]))?;
        t.rain();
        server::publish("tempest:here", "");
        for ask in ["tempest:ask", "seasons:ask", "caldera:ask", "cumulus:ask", "caldera:spare?"] {
            server::publish(ask, "");
        }
        t.publish(0, true);
        server::publish("testbench:test", include_str!("../data/test_weather.toml"));
        Ok(t)
    }

    fn disable(&mut self) {
        self.save();
        self.twisters.values_mut().for_each(Twister::gone);
        self.tools.clear();
        for p in server::online_players() {
            if let Some(person) = self.people.get_mut(&p.id) {
                person.clear(&p);
            }
        }
        server::publish("tempest:storms", "[]");
        self.chart.clear();
        server::publish("tempest:wind", "{\"gone\":true}");
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.steps += 1;
        let now = self.steps;
        let (second, feels) = (now % 20 == SECOND, now % feel::BEAT == 0);
        let spins = now % funnel::BEAT == 0 && (!self.twisters.is_empty() || self.sky.storms.iter().any(|s| s.kind == Kind::Tornado));
        let folk = if second || feels || spins { server::online_players() } else { Vec::new() };
        if second || feels || spins {
            self.out = folk.iter().filter(|p| p.location.dimension == Dimension::Overworld).map(|p| p.location).collect();
            if folk.is_empty() {
                return Outcome::Allow;
            }
        }
        if second {
            self.second(now);
        }
        if spins {
            self.spin(now, &folk);
        }
        if feels {
            self.feel(now, &folk);
            let spare: Vec<Spare> = self.spare.values().flatten().copied().collect();
            let (cfg, spawn) = (&self.cfg, &self.spawn);
            self.bolts.beat(now, |at| ground::spared(cfg, spawn, &spare, at.x, at.z));
            if let Some((at, until)) = self.devil {
                ground::whirl(&at, now);
                self.devil = (now < until).then_some((at.offset(0.12, 0.0, 0.05), until));
            }
        }
        // Halfway between two looks at the players, so that not all falls into one step.
        if self.cfg.leaves && now % trees::BEAT == trees::BEAT / 2 && !self.out.is_empty() {
            trees::beat(&crowd::groups(&self.out, 16.0), &self.season, &self.sky, &mut self.dice);
        }
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        let now = self.steps;
        match topic.as_str() {
            "tempest:ask" if from != crate::ID => {
                server::publish("tempest:here", "");
                self.publish(now, true);
            }
            "homegrown:here" => self.crops = true,
            // The maps keep none of it over their own start.
            "maps:ready" => self.chart = Default::default(),
            "seasons:now" => {
                let v: Value = serde_json::from_str(&payload).unwrap_or_default();
                let colour = |c: &Value| u32::from_str_radix(c.as_str()?.trim_start_matches('#'), 16).ok();
                let season = Season {
                    name: v["season"].as_str().unwrap_or_default().to_string(),
                    biomes: v["biomes"].as_array().into_iter().flatten().filter_map(|b| Some(b.as_str()?.to_string())).collect(),
                    foliage: v["foliage"].as_object().into_iter().flatten().filter_map(|(b, c)| Some((b.clone(), colour(c)?))).collect(),
                };
                self.season = season;
            }
            "caldera:ash" => {
                let v: Value = serde_json::from_str(&payload).unwrap_or_default();
                let all = v.as_array().into_iter().flatten().filter(|a| a["dimension"].as_str().is_none_or(|d| d == "minecraft:overworld"));
                self.ash.insert(from, (now, all.map(|a| Ash { x: number(a, "x"), z: number(a, "z"), radius: number(a, "radius"), strength: number(a, "strength").clamp(0.0, 1.0) }).collect()));
            }
            // Said for the volcanoes, and as good for tornadoes. Each message takes the place of that plugin's last.
            "caldera:spare" => _ = self.spare.insert(from, payload.lines().filter_map(Spare::read).collect()),
            "cumulus:here" => {
                let v: Value = serde_json::from_str(&payload).unwrap_or_default();
                self.base = v["storm"].as_f64().or(v["base"].as_f64()).unwrap_or(CLOUDS);
            }
            "testbench:tests?" => server::publish("testbench:test", include_str!("../data/test_weather.toml")),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_plugin_stop(&mut self, id: String, _why: PluginEnd) -> Outcome {
        match id.as_str() {
            "homegrown" => self.crops = false,
            "seasons" => self.season = Season::default(),
            _ => {
                self.ash.remove(&id);
                self.spare.remove(&id);
            }
        }
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        blocks.iter().for_each(|b| self.tools.news(b));
        // Clicks matter only while there is a vane or a barometer anywhere.
        let any = self.tools.any();
        if any != self.clicks {
            match server::hear("on_interact", any) {
                Ok(()) => self.clicks = any,
                Err(e) => warn!("vanes and barometers may not answer: {e}"),
            }
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, _item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(pos) = block.filter(|_| hand == Hand::MainHand && !player.sneaking) else { return Outcome::Allow };
        if self.tools.asked(&player, pos, &self.sky, &self.season) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_player_command(&mut self, player: Player, line: String) -> Outcome {
        if player.is_op(2) {
            self.order(&line);
        }
        Outcome::Allow
    }

    fn on_console_command(&mut self, line: String, _remote: bool) -> Outcome {
        self.order(&line);
        Outcome::Allow
    }

    /// The game's own weather brings a front of ours, so that it rains as often as it used to.
    fn on_weather_change(&mut self, weather: Weather) -> Outcome {
        let kind = match weather {
            Weather::Clear => return Outcome::Allow,
            Weather::Rain => Kind::Rain,
            Weather::Thunder => Kind::Thunderstorm,
        };
        if self.steps > self.ordered + 5 {
            let out: Vec<Location> = server::online_players().iter().filter(|p| p.location.dimension == Dimension::Overworld).map(|p| p.location).collect();
            for (at, _) in crowd::groups(&out, TOGETHER) {
                let kind = kind.over(climate(&server::biome(at.block())), false);
                if self.sky.storms.len() < 40 && !self.cfg.never.contains(&kind) {
                    self.sky.send(kind, at.x, at.z, &mut self.dice);
                }
            }
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.people.remove(&player.id);
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        server::set_frozen_ticks(player.id, 0);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let at = server::command_place().filter(|l| l.dimension == Dimension::Overworld).or_else(|| sender.player().map(|p| p.location)).unwrap_or(self.spawn);
        match args.as_slice() {
            [] | ["list"] => server::reply(&self.list(Some(&at))),
            ["make" | "send", kind, rest @ ..] => {
                let Some(kind) = Kind::named(kind) else {
                    server::reply(&format!("§cUnknown weather type. Options: {}", Kind::ALL.map(Kind::id).join(", ")));
                    return Outcome::Allow;
                };
                if args[0] == "send" {
                    self.sky.send(kind, at.x, at.z, &mut self.dice);
                    server::reply(&format!("{} is heading this way.", kind.title()));
                } else {
                    let n = |i: usize| rest.get(i).and_then(|t| t.parse::<f64>().ok());
                    self.overhead(kind, &at, n(0).unwrap_or(8.0) * 60.0, n(1));
                    self.sky.storms.last_mut().expect("just made").asked = true;
                    server::reply(&format!("Started {} here.", kind.title().to_lowercase()));
                }
            }
            ["show"] => {
                self.show = Some((at, 0, 0));
                server::reply("Cycling through all weather types (~6 minutes).");
            }
            ["end"] => {
                self.show = None;
                self.sky.storms.iter_mut().for_each(|s| s.end(20.0));
                server::reply("Clearing all storms over the next 20 seconds.");
            }
            ["wind", "auto"] => {
                self.sky.wind = None;
                server::reply("Wind reset to automatic.");
            }
            ["wind", n] if n.parse::<f64>().is_ok_and(|n| (0.0..=100.0).contains(&n)) => {
                self.sky.wind = n.parse::<f64>().ok().map(|n| n / 100.0);
                server::reply(&format!("Clear-weather wind set to: {}", tools::words(self.sky.fair_wind().strength()).to_lowercase()));
            }
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let all = |w: &[&str]| Some(w.iter().map(|w| w.to_string()).collect());
        match (args.len(), args.first().map(String::as_str)) {
            (0 | 1, _) => all(&["list", "make", "send", "show", "end", "wind"]),
            (2, Some("make" | "send")) => all(&Kind::ALL.map(Kind::id)),
            (2, Some("wind")) => all(&["auto", "0", "30", "60", "100"]),
            _ => Some(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nights_come_and_go() {
        assert_eq!((night(6000), night(18000), night(12800), night(23900)), (0.0, 1.0, 0.5, 0.0));
    }
}
