//! Showing the clouds: every player has a set of their own, as neither game shows an entity that is far away.
//! A cloud's entity therefore stands near the player, and only what it draws is where the cloud is.

use crate::config::{self, Config};
use crate::shape::{self, KINDS};
use crate::sky::{self, CUBE};
use crate::storms::{LOWER, Told};
use flint_plugin::prelude::*;
use flint_plugin::{config_text, warn};
use std::collections::{HashMap, HashSet};

/// Ticks between two looks at who needs which clouds.
const LOOK: u32 = 10;
/// Ticks after which a cloud is sent on, and for how long it could go on by itself. (Bedrock's game shows
/// one that comes into view on the way already where it is going, so there the ways are short.)
fn drifts(e: Edition) -> (u64, u64) {
    if e == Edition::Bedrock { (100, 140) } else { (600, 660) }
}
/// Blocks a player can go from where they were given a cloud's entity until it gets a new one. (It has to stay
/// within the least a player sees of the world.)
const LEASH: f64 = 40.0;
/// How far from the player a cloud's entity stands, on the way to the cloud. (Bedrock draws nothing of an
/// entity whose own place is off the screen, so it has to be where the cloud is seen.)
const NEAR: f64 = 64.0;
/// Blocks a storm's clouds are shown further away than fair weather's: they are larger, and dark.
const FURTHER: f64 = 256.0;
/// How large a model is drawn: one of its sixteenths is a cube.
const SIZE: f64 = CUBE * 16.0;
/// About how tall a cloud is, in blocks.
const TALL: f64 = 30.0;
/// Ticks an old entity stays beside the one that takes its place, until that is on the screen.
const BOTH: u64 = 30;
/// Blocks between the ground and the least place a cloud's entity stands at.
const CLEAR: f64 = 8.0;

/// The colours of a cloud's foot and top: fair, grey, dark.
const TONES: [([u8; 3], [u8; 3]); 3] = [([232, 238, 248], [255, 255, 255]), ([150, 156, 168], [214, 218, 226]), ([58, 62, 74], [128, 132, 144])];
/// For the trial of how far clouds can be seen: the same cloud at each of these distances, each in a colour.
const MARKS: [(&str, [u8; 3], f64); 6] = [
    ("red", [220, 50, 47], 100.0),
    ("orange", [240, 140, 30], 160.0),
    ("yellow", [245, 220, 50], 240.0),
    ("green", [60, 180, 75], 350.0),
    ("blue", [50, 100, 220], 500.0),
    ("purple", [150, 60, 190], 700.0),
];
const MARK_KIND: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Key {
    Place(i32, i32),
    Mark(usize),
    Storm,
    /// One of a storm's (`storms::Cloud`).
    Of(u64, i32, i32, bool),
}

/// A cloud somebody is shown.
struct Shown {
    entity: i32,
    model: String,
    /// Where its entity stands.
    anchor: Location,
    /// Where the player was then.
    from: [f64; 2],
    /// When it is sent on.
    due: u64,
    /// It has been put where it is a second time (see `show`).
    again: bool,
    /// The `Wanted::step` it was last sent on with.
    step: u32,
}

/// A cloud as it should be now.
struct Wanted {
    key: Key,
    model: String,
    turns: u8,
    /// The middle of its underside.
    at: [f64; 3],
    /// The way it goes, in blocks a second, if it does.
    way: Option<[f64; 2]>,
    /// Another number than before: it goes at another speed since.
    step: u32,
}

impl Wanted {
    /// Where it will be so many ticks from now.
    fn then(&self, ticks: u64) -> [f64; 3] {
        let [x, z] = self.way.unwrap_or_default().map(|v| v * ticks as f64 / 20.0);
        [self.at[0] + x, self.at[1], self.at[2] + z]
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Trial {
    /// Where the row of coloured clouds or the storm began.
    marks: Option<[f64; 2]>,
    storm: Option<[f64; 2]>,
}

pub struct Cumulus {
    cfg: Config,
    /// How far the field has drifted, and when that was.
    drift: [f64; 2],
    then: u64,
    shown: HashMap<i32, HashMap<Key, Shown>>,
    /// Entities that others have taken the place of, and when they go.
    old: Vec<(u64, i32)>,
    off: HashSet<i32>,
    trial: HashMap<i32, Trial>,
    told: Told,
    /// Which places near somebody have a cloud. That stays as it is while the place is in sight, however the
    /// weather changes: none comes or goes in the middle of the sky.
    fair: HashMap<(i32, i32), bool>,
}

/// The entity data that draws a cloud at a place, `ticks` from now.
fn data(anchor: &Location, w: &Wanted, at: [f64; 3], ticks: u64) -> String {
    let size = SIZE;
    let [x, y, z] = [at[0] - anchor.x, at[1] - anchor.y + size / 2.0, at[2] - anchor.z];
    let (sin, cos) = (-(w.turns as f64) * std::f64::consts::FRAC_PI_4).sin_cos();
    format!(
        "{{view_range:64f,brightness:{{sky:15,block:0}},interpolation_duration:{ticks},start_interpolation:0,transformation:{{\
         translation:[{x:.3}f,{y:.3}f,{z:.3}f],left_rotation:[0f,{sin:.5}f,0f,{cos:.5}f],scale:[{size}f,{size}f,{size}f],right_rotation:[0f,1f,0f,0f]}}}}"
    )
}

impl Cumulus {
    fn drift_on(&mut self, now: u64) {
        let secs = (now - self.then) as f64 / 20.0;
        let wind = self.wind();
        self.drift = [0, 1].map(|i| self.drift[i] + wind[i] * secs);
        self.told.pass(secs);
        self.then = now;
    }

    /// Which way fair weather's clouds go, in blocks a second.
    fn wind(&self) -> [f64; 2] {
        self.told.wind().map_or(self.cfg.wind, |w| w.0)
    }

    /// The clouds a player is to see.
    fn wanted(&self, p: &Player) -> Vec<Wanted> {
        let trial = self.trial.get(&p.id).copied().unwrap_or_default();
        if let Some([x, z]) = trial.marks {
            let mark = |(n, m): (usize, &(&str, [u8; 3], f64))| {
                // (Fanned out, so that none hides another.)
                let turn = (n as f64 - 2.5) * 0.32;
                let at = [x + m.2 * turn.cos(), self.cfg.base, z + m.2 * turn.sin()];
                Wanted { key: Key::Mark(n), model: format!("cumulus:{}", m.0), turns: 1, at, way: None, step: 0 }
            };
            return MARKS.iter().enumerate().map(mark).collect();
        }
        let l = &p.location;
        let wind = self.wind();
        let storms = self.told.storms();
        let mut all: Vec<Wanted> = sky::places(l.x - self.drift[0], l.z - self.drift[1], self.cfg.reach)
            .filter_map(|place| {
                let c = self.fair.get(&place)?.then(|| sky::cloud(place, 1.0))??;
                let at = [c.x + self.drift[0], self.cfg.base + c.up, c.z + self.drift[1]];
                // (What a storm covers is not seen from below, and is not white.)
                let open = storms.iter().all(|s| !s.hides(at[0], at[2]));
                open.then(|| Wanted { key: Key::Place(place.0, place.1), model: sky::model(c.kind, 0), turns: c.turns, at, way: Some(wind), step: 0 })
            })
            .collect();
        let shown = self.shown.get(&p.id);
        let is_shown = |k: (u64, i32, i32, bool)| shown.is_some_and(|m| m.contains_key(&Key::Of(k.0, k.1, k.2, k.3)));
        all.extend(storms.iter().flat_map(|s| s.clouds(l.x, l.z, self.cfg.reach + FURTHER, is_shown)).map(|c| Wanted {
            key: Key::Of(c.key.0, c.key.1, c.key.2, c.key.3),
            model: sky::model(c.kind, c.tone),
            turns: c.turns,
            at: [c.at[0], self.cfg.base - LOWER + c.at[1], c.at[2]],
            way: Some(c.way),
            step: c.step,
        }));
        if let Some([x, z]) = trial.storm {
            all.push(Wanted { key: Key::Storm, model: sky::model(shape::SHEETS - 1, 2), turns: 0, at: [x, self.cfg.base - 8.0, z], way: None, step: 0 });
        }
        all
    }

    /// Which places round the players have fair weather's clouds.
    fn judge(&mut self) {
        // (Tempest's usual sky, 0.35, is the owner's.)
        let cover = self.cfg.cover * self.told.wind().map_or(1.0, |w| (0.5 + w.1 / 0.7).min(1.4));
        let mut fair = HashMap::with_capacity(self.fair.len());
        for e in &self.told.eyes {
            for place in sky::places(e[0] - self.drift[0], e[1] - self.drift[1], self.cfg.reach) {
                fair.entry(place).or_insert_with(|| self.fair.get(&place).copied().unwrap_or_else(|| sky::cloud(place, cover).is_some()));
            }
        }
        self.fair = fair;
    }

    fn put(&self, p: &Player, w: &Wanted, now: u64) -> Result<Shown, String> {
        let l = &p.location;
        let way = [w.at[0] - l.x, w.at[1] + TALL / 2.0 - l.y, w.at[2] - l.z];
        // (Upwards too: a storm's cover is overhead, and Bedrock leaves out an entity that is as far up as that.)
        let part = NEAR / way.iter().map(|v| v * v).sum::<f64>().sqrt().max(NEAR);
        let mut anchor = Location { x: l.x + way[0] * part, y: l.y + way[1] * part, z: l.z + way[2] * part, yaw: 0.0, pitch: 0.0, ..l.clone() };
        // (Bedrock draws it as light as it is there, so never inside a hill.)
        if let Some(ground) = server::highest_block(anchor.dimension.clone(), anchor.x.floor() as i32, anchor.z.floor() as i32) {
            anchor.y = anchor.y.max(ground as f64 + CLEAR);
        }
        // Bedrock's own entity stands half a model below the display.
        anchor.y += SIZE / 2.0;
        let entity = server::spawn_model(&w.model, anchor.clone(), ModelPose::new(0.0, w.turns as f32 * 90.0))?;
        server::set_seen_by(entity, Some(&[p.uuid.clone()]))?;
        server::set_saved(entity, false)?;
        server::merge_entity_data(entity, &data(&anchor, w, w.then(LOOK as u64), 0))?;
        // (It sets off once it has been drawn where it is now.)
        Ok(Shown { entity, model: w.model.clone(), anchor, from: [l.x, l.z], due: if w.way.is_some() { now + LOOK as u64 } else { u64::MAX }, again: false, step: w.step })
    }

    fn show(&mut self, p: &Player, now: u64) {
        let wanted = if self.off.contains(&p.id) || p.location.dimension != Dimension::Overworld { Vec::new() } else { self.wanted(p) };
        let mut had = self.shown.remove(&p.id).unwrap_or_default();
        let mut has = HashMap::with_capacity(wanted.len());
        for w in &wanted {
            let far = |s: &Shown| (s.from[0] - p.location.x).hypot(s.from[1] - p.location.z) > LEASH;
            let s = match had.remove(&w.key) {
                Some(mut s) if !far(&s) && s.model == w.model => {
                    if s.due <= now || s.step != w.step {
                        // Bedrock's game takes the second place it hears of for the first way of something
                        // that stood at its entity until then. One it had not drawn yet would set out from
                        // there and rise from the ground, so the second is where the cloud is about now, at once.
                        let (next, ticks) = if s.again { drifts(p.edition) } else { (LOOK as u64, 0) };
                        (s.again, s.step) = (true, w.step);
                        let to = w.then(ticks.max(LOOK as u64));
                        if let Err(e) = server::merge_entity_data(s.entity, &data(&s.anchor, w, to, ticks)) {
                            warn!("a cloud does not drift: {e}");
                        }
                        s.due = now + next;
                    }
                    s
                }
                before => {
                    if let Some(s) = before {
                        self.old.push((now + BOTH, s.entity));
                    }
                    match self.put(p, w, now) {
                        Ok(s) => s,
                        Err(e) => {
                            warn!("no cloud for {}: {e}", p.name);
                            continue;
                        }
                    }
                }
            };
            has.insert(w.key, s);
        }
        self.old.extend(had.into_values().map(|s| (now, s.entity)));
        self.shown.insert(p.id, has);
    }

    fn forget(&mut self, player: i32) {
        for s in self.shown.remove(&player).into_iter().flat_map(HashMap::into_values) {
            server::remove_entity(s.entity);
        }
        self.trial.remove(&player);
        self.off.remove(&player);
    }

    fn say_where(&self) {
        server::publish("cumulus:here", &format!("{{\"base\":{},\"storm\":{}}}", self.cfg.base, self.cfg.base - LOWER));
    }
}

impl Plugin for Cumulus {
    fn content() -> Content {
        let mut c = Content::new();
        for (tone, (foot, top)) in TONES.iter().enumerate() {
            let png = shape::picture(*foot, *top);
            for (kind, k) in KINDS.iter().enumerate() {
                let name = sky::model(kind, tone);
                c = c.model(CustomModel::new(name.trim_start_matches("cumulus:"), &shape::model(k)).texture("cloud", &png));
            }
        }
        for (name, colour, _) in MARKS {
            let foot = colour.map(|v| (v as f32 * 0.7) as u8);
            c = c.model(CustomModel::new(name, &shape::model(&KINDS[MARK_KIND])).texture("cloud", &shape::picture(foot, colour)));
        }
        let none = shape::no_clouds();
        c.java_file("minecraft/textures/environment/clouds.png", &none[..]).bedrock_file("textures/environment/clouds.png", &none[..])
    }

    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&config::renewed(config_text(config::DEFAULT))).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("clouds").description("Toggle 3D block clouds").usage("/clouds [on | off | far | storm | fair]").permission("cumulus.use").register()?;
        server::schedule(LOOK, LOOK);
        let told = Told::new(cfg.reach + FURTHER, cfg.wind);
        let c = Cumulus { cfg, drift: [0.0; 2], then: server::current_tick(), shown: HashMap::new(), old: Vec::new(), off: HashSet::new(), trial: HashMap::new(), told, fair: HashMap::new() };
        c.say_where();
        // (Tempest tells of the weather then.)
        server::publish("tempest:ask", "");
        for t in TESTS {
            server::publish("testbench:test", t);
        }
        Ok(c)
    }

    fn disable(&mut self) {
        for id in self.shown.values().flat_map(|m| m.values().map(|s| s.entity)).chain(self.old.iter().map(|o| o.1)) {
            server::remove_entity(id);
        }
        server::publish("cumulus:here", "{\"gone\":true}");
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let now = server::current_tick();
        let players = server::online_players();
        self.told.eyes = players.iter().filter(|p| p.location.dimension == Dimension::Overworld).map(|p| [p.location.x, p.location.z]).collect();
        self.drift_on(now);
        // Where Tempest is, it rains in its storms alone, whatever the game's own weather.
        if !self.told.tempest() {
            let weather = match server::get_weather() {
                Weather::Clear => None,
                w => Some(w == Weather::Thunder),
            };
            self.told.hear_game(weather, self.drift);
        }
        self.judge();
        self.old.retain(|(due, id)| {
            let stays = *due > now;
            if !stays {
                server::remove_entity(*id);
            }
            stays
        });
        for p in &players {
            self.show(p, now);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.forget(player.id);
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        match topic.as_str() {
            "cumulus:ask" | "tempest:ask" => self.say_where(),
            "tempest:storms" | "tempest:wind" => {
                let heard = if topic == "tempest:storms" { self.told.hear_storms(&payload) } else { self.told.hear_wind(&payload) };
                if let Err(e) = heard {
                    warn!("{topic} is not as agreed: {e}");
                }
            }
            "testbench:tests?" => TESTS.iter().for_each(|t| _ = server::publish("testbench:test", t)),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            server::reply("Only players can use /clouds.");
            return Outcome::Allow;
        };
        let here = [p.location.x, p.location.z];
        let trial = self.trial.entry(p.id).or_default();
        match args.first().map(String::as_str) {
            Some("on") => _ = self.off.remove(&p.id),
            Some("off") => _ = self.off.insert(p.id),
            Some("far") => *trial = Trial { marks: Some(here), storm: None },
            // (To the east, near enough to stand out against the haze.)
            Some("storm") => *trial = Trial { marks: None, storm: Some([here[0] + 170.0, here[1]]) },
            Some("fair") => *trial = Trial::default(),
            _ => server::reply("§7Usage: /clouds <on|off|far|storm|fair>"),
        }
        Outcome::Allow
    }
}

/// Looks for the Test Bench.
const TESTS: &[&str] = &[include_str!("../data/look.toml"), include_str!("../data/far.toml"), include_str!("../data/storm.toml")];
