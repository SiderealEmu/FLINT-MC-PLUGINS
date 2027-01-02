//! All ships at sea: when one turns up, whom she meets, how she sinks or is taken.

use crate::config::Config;
use crate::folk::{self, BUSY, Side};
use crate::hands::{self, Rules, Sailor};
use crate::rng::Rng;
use crate::sail::{self, Flat};
use crate::ships::{CLASSES, Class, Plan, Role};
use crate::vessel::{Foe, Frame, State, Target, Vessel};
use crate::{ID, advancements, loot, talk};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use peril::Peril;
use sight::Sight;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// So many ticks pass between two looks at all ships.
pub const STEP: u64 = 5;
/// A crew sees a player so far off, and a ship.
const SEES_PLAYER: f64 = 80.0;
const SEES_SHIP: f64 = 110.0;
/// And lets go so far off.
const LOSES: f64 = 135.0;
/// She is gone when nobody was nearer than this for a while.
const GONE: f64 = 190.0;
/// How long the good ones stay angry with somebody.
const ANGER: u64 = 12_000;
/// Water in this much of her sinks her.
const FULL: f64 = 0.55;

const BAR: &str = "admiral";

/// What other ships see of one.
struct Seen {
    id: i32,
    dimension: Dimension,
    at: Flat,
    target: Target,
    side: Side,
    sails: bool,
    crew: Vec<i32>,
}

pub struct Fleet {
    pub cfg: Config,
    pub rng: Rng,
    /// How dangerous the land is to be for whom (from Saga).
    pub peril: Peril,
    /// Own ticks: they stand still when the game does.
    pub now: u64,
    pub ships: Vec<Vessel>,
    /// Tidewright runs, and Powderkeg.
    pub tide: bool,
    pub powder: bool,
    plans: HashMap<&'static str, Rc<Plan>>,
    /// Whom the good ships are after, by UUID, and until when.
    pub angry: HashMap<String, u64>,
    /// Who was told off, how often, and when.
    warned: HashMap<String, (u32, u64)>,
    /// When the next ship may turn up near a player.
    next: HashMap<String, u64>,
    /// The ship each player is on, and since when that is known.
    rides: HashMap<i32, (Option<i32>, u64)>,
    /// Where the ships of players were, and how fast they are.
    hulls: HashMap<i32, (Flat, Flat, u64)>,
    walked: HashMap<i32, (Flat, Flat)>,
    sight: Sight,
    bars: HashSet<i32>,
    /// What the other plugins were told of them.
    told: bars::Told,
    /// Loot that will float up: when, and where.
    floats: Vec<(u64, Location, ItemStack)>,
}

/// Players that crews go for at all.
fn fair_game(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

fn flat(l: &Location) -> Flat {
    [l.x, l.z]
}

/// The end of a line that says where something is.
fn way(from: &Location, to: Flat) -> &'static str {
    sail::compass(sail::bearing(flat(from), to))
}

pub fn peaceful() -> bool {
    server::server_setting("difficulty").as_deref() == Some("peaceful")
}

fn hardness() -> f64 {
    match server::server_setting("difficulty").as_deref() {
        Some("easy") => 0.7,
        Some("hard") => 1.35,
        _ => 1.0,
    }
}

impl Fleet {
    pub fn new(cfg: Config, seed: u64) -> Fleet {
        Fleet {
            cfg,
            rng: Rng::new(seed),
            peril: Peril::default(),
            now: 0,
            ships: Vec::new(),
            tide: false,
            powder: false,
            plans: HashMap::new(),
            angry: HashMap::new(),
            warned: HashMap::new(),
            next: HashMap::new(),
            rides: HashMap::new(),
            hulls: HashMap::new(),
            walked: HashMap::new(),
            sight: Sight::new(80),
            bars: HashSet::new(),
            told: bars::Told::default(),
            floats: Vec::new(),
        }
    }

    /// Looks which of the plugins it needs run.
    pub fn ask_round(&mut self) {
        let all = server::plugins();
        let has = |id: &str| all.iter().any(|p| p.id == id);
        let powder = has("powderkeg");
        if powder != self.powder {
            self.plans.clear();
        }
        (self.tide, self.powder) = (has("tidewright"), powder);
    }

    fn plan(&mut self, class: &'static Class) -> Result<Rc<Plan>, String> {
        if let Some(p) = self.plans.get(class.id) {
            return Ok(p.clone());
        }
        let p = Rc::new(class.plan(self.powder)?);
        self.plans.insert(class.id, p.clone());
        Ok(p)
    }

    pub fn is_angry(&self, uuid: &str) -> bool {
        self.angry.get(uuid).is_some_and(|t| *t > self.now)
    }

    /// The ship a sailor belongs to, and which of the crew they are.
    pub fn whose(&self, sailor: i32) -> Option<(usize, usize)> {
        self.ships.iter().enumerate().find_map(|(i, v)| Some((i, v.crew.iter().position(|s| s.id == sailor)?)))
    }

    // ---------- how she comes and goes ----------

    /// Puts a ship to sea. `sea`: the block of the sea's top there.
    pub fn launch(&mut self, class: &'static Class, dimension: Dimension, at: Flat, sea: i32, heading: f64) -> Result<i32, String> {
        let plan = self.plan(class)?;
        let y = sea as f64 + 0.89 - plan.floats;
        let l = Location::in_dimension(dimension, at[0], y, at[1]);
        let id = server::spawn_structure(&plan.blocks, l)?;
        server::set_saved(id, false)?;
        server::move_structure(id, Vec3::new(at[0], y, at[1]), Turn::about(Direction::Up, -heading), 0)?;
        server::set_structure_solid(id, true)?;
        let used: HashSet<&str> = self.ships.iter().map(|v| v.name.as_str()).collect();
        let free: Vec<&&str> = class.names.iter().filter(|n| !used.contains(**n)).collect();
        let name = self.rng.pick(&free).map_or(class.names[0], |n| **n).to_string();
        server::publish("tidewright:launch", &format!("{id} {name}"));
        let frame = Frame { dimension, at: [at[0], y, at[1]], yaw: heading };
        let wares = talk::wares(&mut self.rng, class, self.powder);
        self.ships.push(Vessel::new(id, class, name, plan, frame, sea, self.now, wares));
        Ok(id)
    }

    /// The crew comes aboard.
    fn man(&mut self, i: usize) {
        let v = &mut self.ships[i];
        v.manned = true;
        let plan = v.plan.clone();
        for (role, cell) in &plan.spots {
            let kind = if *role == Role::Captain { v.class.captain } else { self.rng.pick(v.class.crew).copied().unwrap_or("tar1") };
            if let Some(s) = enlist(v, kind, *role, *cell, self.cfg.health, self.powder) {
                v.crew.push(s);
            }
        }
        if v.crew.is_empty() {
            warn!("nobody came aboard the {}", v.name);
            v.manned = false;
        }
    }

    /// Takes a ship and her crew out of the world.
    pub fn remove(&mut self, i: usize) {
        let v = self.ships.remove(i);
        for s in &v.crew {
            server::remove_entity(s.id);
        }
        server::publish("tidewright:scuttle", &v.id.to_string());
        server::remove_entity(v.id);
    }

    pub fn clear(&mut self) {
        while !self.ships.is_empty() {
            self.remove(0);
        }
        for p in self.bars.drain() {
            server::remove_boss_bar(p, BAR);
        }
    }

    /// The height of the sea at a place where a ship of any size has room, if it is one.
    pub fn sea_at(&self, dimension: Dimension, at: Flat) -> Option<i32> {
        let mut level = None;
        for i in 0..9 {
            let p = if i == 0 { at } else { sail::along(at, i as f64 * 45.0, 15.0) };
            let (x, z) = (p[0].floor() as i32, p[1].floor() as i32);
            let water = |y: i32| server::get_fluid(BlockPos::in_dimension(dimension, x, y, z)).is_some_and(|f| f.id.contains("water"));
            let top = server::highest_block(dimension, x, z)?;
            if !water(top) || !water(top - 3) || !water(top - 6) || *level.get_or_insert(top) != top {
                return None;
            }
        }
        // Not into somebody else's ship.
        let taken = server::structures().into_iter().filter_map(server::get_structure).any(|s| s.at.dimension == dimension && sail::distance([s.at.x, s.at.z], at) < 45.0);
        level.filter(|_| !taken)
    }

    /// Looks for a place near a player where a ship can turn up: far enough to come over the horizon.
    fn place(&mut self, p: &Player, lo: f64, hi: f64) -> Option<(Flat, i32)> {
        let look = p.location.yaw as f64 + 180.0;
        (0..14).find_map(|n| {
            // Behind them first.
            let turn = if n < 7 { 180.0 + (self.rng.unit() - 0.5) * 200.0 } else { self.rng.unit() * 360.0 };
            let at = sail::along(flat(&p.location), look + turn, lo + self.rng.unit() * (hi - lo));
            Some((at, self.sea_at(p.location.dimension, at)?))
        })
    }

    fn pick(&mut self, side: Side) -> &'static Class {
        let all: Vec<&'static Class> = CLASSES.iter().filter(|c| c.side == side).collect();
        let mut n = self.rng.below(all.iter().map(|c| c.often).sum());
        for c in &all {
            if n < c.often {
                return c;
            }
            n -= c.often;
        }
        all[0]
    }

    /// Now and then a ship turns up near somebody at sea.
    fn sightings(&mut self, players: &[Player]) {
        if self.cfg.minutes_between <= 0.0 || !self.tide || !(self.cfg.good_ships || self.cfg.bad_ships) {
            return;
        }
        let (every, night) = ((self.cfg.minutes_between * 1200.0) as u64, (13_000..23_000).contains(&server::time_of_day()));
        for p in players.iter().filter(|p| p.location.dimension == Dimension::Overworld && p.game_mode != GameMode::Spectator) {
            let first = self.now + every / 4 + self.rng.below(every as usize / 3 + 1) as u64;
            if *self.next.entry(p.uuid.clone()).or_insert(first) > self.now || self.ships.len() >= self.cfg.most_ships {
                continue;
            }
            // One at a time in one part of the sea.
            let near = self.ships.iter().any(|v| v.distance(&p.location) < 260.0);
            let view = server::get_server_info().view_distance as f64 * 16.0;
            let hi = (view - 22.0).min(125.0);
            let found = if near || peaceful() || hi < 60.0 { None } else { self.place(p, (hi - 35.0).max(55.0), hi) };
            let Some((at, sea)) = found else {
                self.next.insert(p.uuid.clone(), self.now + 500);
                continue;
            };
            self.next.insert(p.uuid.clone(), self.now + (every as f64 * (0.6 + self.rng.unit() * 0.8)) as u64);
            let bad = !self.cfg.good_ships || self.cfg.bad_ships && self.rng.chance((if night { 0.7 } else { 0.45 } * self.peril.of(&p.uuid)).min(0.85));
            let class = self.pick(if bad { Side::Bad } else { Side::Good });
            // Not straight at them, not straight away.
            let heading = sail::norm(sail::bearing(at, flat(&p.location)) + (self.rng.unit() - 0.5) * 110.0);
            if let Err(e) = self.launch(class, p.location.dimension, at, sea, heading) {
                warn!("{} could not put to sea: {e}", class.called);
                continue;
            }
            if self.cfg.good_ships && self.cfg.bad_ships && self.rng.chance(self.cfg.battles) {
                self.meet(at, p.location.dimension, if bad { Side::Good } else { Side::Bad }, heading);
            }
        }
    }

    /// Another ship turns up within sight of one at `at`.
    fn meet(&mut self, at: Flat, dimension: Dimension, side: Side, heading: f64) {
        for turn in [180.0, 120.0, -120.0, 90.0, -90.0] {
            let to = sail::along(at, heading + turn, 55.0);
            if let Some(sea) = self.sea_at(dimension, to) {
                let class = self.pick(side);
                // (The flagship does not run after a trader.)
                let class = if class.id == "dread" { &CLASSES[3] } else { class };
                if let Err(e) = self.launch(class, dimension, to, sea, heading) {
                    warn!("{} could not put to sea: {e}", class.called);
                }
                return;
            }
        }
    }

    /// Somebody lit a signal rocket: a navy cutter comes. False: there is no room for her.
    pub fn rescue(&mut self, p: &Player) -> bool {
        let Some((at, sea)) = self.place(p, 55.0, 85.0) else { return false };
        let heading = sail::bearing(at, flat(&p.location));
        let class = if self.rng.chance(0.3) { &CLASSES[2] } else { &CLASSES[0] };
        if self.launch(class, p.location.dimension, at, sea, heading).is_err() {
            return false;
        }
        if let Some(v) = self.ships.last_mut() {
            v.follows = Some((p.id, self.now + 6000));
        }
        true
    }

    // ---------- one moment ----------

    pub fn step(&mut self) {
        self.now += STEP;
        let now = self.now;
        // Rarely, while there is nothing at sea.
        if self.ships.is_empty() && self.floats.is_empty() && self.bars.is_empty() && now % 100 != 0 {
            return;
        }
        let players = server::online_players();
        if now % 100 == 0 {
            self.ask_round();
            self.sightings(&players);
            self.angry.retain(|_, t| *t > now);
            self.warned.retain(|_, w| w.1 + 600 > now);
        }
        self.float_up();
        if self.ships.is_empty() {
            // His ship is gone, and his bar with it.
            if !self.bars.is_empty() {
                self.admirals(&players);
            }
            return;
        }
        for p in &players {
            let at = flat(&p.location);
            let w = self.walked.entry(p.id).or_insert((at, [0.0; 2]));
            w.1 = [(at[0] - w.0[0]) / STEP as f64, (at[1] - w.0[1]) / STEP as f64];
            w.0 = at;
        }
        self.come_and_go(&players);
        let seen: Vec<Seen> = self.ships.iter().map(seen).collect();
        let rules = Rules { now, powder: self.powder, holes: self.cfg.hole_ships, damage: self.cfg.damage * hardness() };
        for i in 0..self.ships.len() {
            // Each ship thinks in a tick of her own.
            let turn = now / STEP + self.ships[i].id as u64;
            if turn % 4 == 0 {
                self.choose(i, &players, &seen);
            }
            if !self.ships[i].sails() || !self.ships[i].manned {
                continue;
            }
            let target = self.ships[i].foe.and_then(|f| self.target(f, &players, &seen));
            if turn % 2 == 0 {
                self.steer(i, target.as_ref(), &players, &seen);
            }
            let aboard = self.boarders(i, target.as_ref(), &players);
            let spare = self.friends(i, &players, &seen);
            let v = &mut self.ships[i];
            v.work(target.as_ref(), &aboard, &spare, &rules, &mut self.rng);
            if v.holes > 0 && now >= v.mends && v.crew.iter().any(|s| s.role == Role::Hand) {
                v.mends = now + 160;
                server::publish("tidewright:mend", &v.id.to_string());
            }
        }
        if turn_of(now, 4) {
            self.admirals(&players);
        }
    }

    /// Looks where all are; mans, frees, sinks and removes ships.
    fn come_and_go(&mut self, players: &[Player]) {
        let now = self.now;
        let quiet = turn_of(now, 20) && peaceful();
        let mut i = 0;
        while i < self.ships.len() {
            let v = &mut self.ships[i];
            if !v.look(STEP as f64) || quiet {
                self.remove(i);
                continue;
            }
            if !v.manned {
                // Two moments, so that she has settled.
                if now >= v.born + 2 * STEP {
                    self.man(i);
                }
                i += 1;
                continue;
            }
            if (now / STEP + v.id as u64) % 2 == 0 && v.muster() {
                v.promote();
            }
            if (now / STEP + v.id as u64) % 4 == 0 {
                if let Ok(Some(s)) = server::ask("tidewright", "ship", &v.id.to_string())
                    && let Ok(s) = serde_json::from_str::<serde_json::Value>(&s)
                {
                    v.water = s["water"].as_f64().unwrap_or(0.0);
                    v.holes = s["holes"].as_u64().unwrap_or(0) as u32;
                    v.pilot = s["pilot"].as_i64().map(|p| p as i32);
                }
                let nearest = players.iter().map(|p| v.distance(&p.location)).fold(f64::MAX, f64::min);
                let far = if v.sails() { GONE } else { 90.0 };
                // One that has been about for long sails off when nobody cares.
                let old = v.sails() && now > v.born + 12_000 && v.foe.is_none() && v.follows.is_none() && nearest > 85.0;
                if nearest < far && !old {
                    v.alone = now;
                }
                if now > v.alone + 400 {
                    self.remove(i);
                    continue;
                }
                self.greet(i, players);
                self.fate(i, players);
            }
            if i < self.ships.len() && self.ships[i].state != State::Sails && self.handed_over(i, players) {
                continue;
            }
            i += 1;
        }
    }

    /// Whoever comes near sees her for the first time.
    fn greet(&mut self, i: usize, players: &[Player]) {
        let v = &mut self.ships[i];
        if !v.sails() {
            return;
        }
        for p in players {
            let far = v.distance(&p.location);
            if far < 130.0 && v.seen_by.insert(p.id) {
                let s = if v.class.side == Side::Bad { "Black sails" } else { "Sails" };
                p.send_action_bar(&format!("§7{s} to the {}", way(&p.location, v.frame.flat())));
            }
            if far < 48.0 && v.seen_by.insert(-p.id - 1) {
                advancements::spotted(p, v.class.id);
                advancements::did(&p.uuid, "met");
                if !titles(p, &v.name, v.class.called) {
                    p.send_action_bar(&format!("§e{} §7{}", v.name, v.class.called));
                }
            }
        }
    }

    /// Whether she sinks, or has lost her crew.
    fn fate(&mut self, i: usize, players: &[Player]) {
        let now = self.now;
        let v = &mut self.ships[i];
        if !v.sails() {
            // The crew of a wreck does not go down with her for long.
            if let State::Sinks(since) = v.state
                && now > since + 300
            {
                for s in v.crew.drain(..) {
                    if let Some(e) = server::get_entity(s.id) {
                        let _ = server::spawn_particle("minecraft:bubble_pop", e.location.offset(0.0, 1.0, 0.0), 12, Vec3::new(0.3, 0.6, 0.3), 0.05, None);
                    }
                    server::remove_entity(s.id);
                }
            }
            return;
        }
        let (bad, id, name, at) = (v.class.side == Side::Bad, v.id, v.name.clone(), v.frame.at);
        let near = |far: f64| players.iter().filter(move |p| sail::distance(flat(&p.location), [at[0], at[2]]) < far);
        if v.water > FULL {
            v.state = State::Sinks(now);
            v.foe = None;
            let l = v.frame.location(at);
            server::play_sound("minecraft:entity.generic.splash", l, 3.0, 0.5, None);
            near(110.0).for_each(|p| p.send_message(&format!("§7The §e{name}§7 is going down.")));
            self.flotsam(i);
        } else if v.crew.is_empty() {
            v.state = State::Free(now);
            v.foe = None;
            let holes = v.holes;
            self.fill(i);
            for p in near(60.0) {
                p.send_message(&format!("§7The §e{name}§7 is unmanned. Take the helm to claim her."));
                if holes > 0 {
                    p.send_message(&format!("§7Hull damaged ({holes} breach{}): use planks on the hull to repair.", if holes == 1 { "" } else { "es" }));
                }
            }
        } else {
            return;
        }
        let sinks = matches!(self.ships[i].state, State::Sinks(_));
        let v = &self.ships[i];
        for p in players.iter().filter(|p| v.harmed_by.contains(&p.uuid)) {
            if bad {
                if sinks {
                    advancements::give(p, "sunk");
                }
                advancements::did(&p.uuid, if sinks { "sunk" } else { "beaten" });
            }
        }
        // Those who fought beside a ship that got away with it.
        if bad {
            let thanks: Vec<usize> = (0..self.ships.len()).filter(|k| self.ships[*k].foe == Some(Foe::Ship(id)) && self.ships[*k].class.side == Side::Good).collect();
            let helpers: Vec<Player> = players.iter().filter(|p| self.ships[i].harmed_by.contains(&p.uuid)).cloned().collect();
            for k in thanks {
                for p in &helpers {
                    self.ships[k].helped_by.insert(p.uuid.clone());
                    p.send_message(&format!("§e{}§7: Thanks for the help! Come aboard and speak with the captain.", self.ships[k].name));
                    advancements::give(p, "aid");
                    advancements::did(&p.uuid, "aided");
                }
            }
        }
    }

    /// Somebody has taken the wheel of a ship without a crew: she is theirs from now on. True: she is off the list.
    fn handed_over(&mut self, i: usize, players: &[Player]) -> bool {
        let v = &self.ships[i];
        let State::Free(_) = v.state else { return false };
        let Some(p) = v.pilot.and_then(|w| players.iter().find(|p| p.id == w)) else { return false };
        if let Err(e) = server::set_saved(v.id, true) {
            warn!("the {} will not be kept: {e}", v.name);
            return false;
        }
        p.send_message(&format!("§7You have claimed the §e{}§7.", v.name));
        advancements::give(p, "prize");
        advancements::did(&p.uuid, "taken");
        self.ships.remove(i);
        true
    }

    fn has(&self, plugin: &str) -> bool {
        match plugin {
            "powderkeg" => self.powder,
            "tidewright" => self.tide,
            _ => plugin == "minecraft",
        }
    }

    /// Her chests are filled when she is taken, not before.
    fn fill(&mut self, i: usize) {
        let v = &self.ships[i];
        let (id, side, riches, stores) = (v.id, v.class.side, v.class.riches, v.plan.stores.clone());
        for (n, [x, y, z]) in stores.into_iter().enumerate() {
            let mut rng = Rng::new(self.rng.next());
            let items = loot::chest(&mut rng, side, riches, n == 0, &|p| self.has(p));
            let mut slots: Vec<u32> = (0..27).collect();
            for item in items {
                let slot = slots.swap_remove(rng.below(slots.len()));
                // (A cannonball may have taken the chest.)
                if server::set_structure_slot(StructurePos::new(id, x, y, z), slot, Some(&item)).is_err() {
                    break;
                }
            }
        }
    }

    /// Some of what she carried floats up.
    fn flotsam(&mut self, i: usize) {
        let v = &self.ships[i];
        let (frame, side, riches, sea) = (v.frame, v.class.side, v.class.riches, v.sea);
        let mut rng = Rng::new(self.rng.next());
        let items = loot::chest(&mut rng, side, riches, true, &|p| self.has(p));
        for (n, item) in items.into_iter().enumerate() {
            let w = frame.place([rng.unit() * 8.0 - 4.0, 0.0, rng.unit() * 16.0 - 8.0]);
            self.floats.push((self.now + 60 + n as u64 * 25, Location::in_dimension(frame.dimension, w[0], sea as f64 + 1.0, w[2]), item));
        }
    }

    fn float_up(&mut self) {
        let now = self.now;
        let (due, later) = std::mem::take(&mut self.floats).into_iter().partition(|f| f.0 <= now);
        self.floats = later;
        let due: Vec<(u64, Location, ItemStack)> = due;
        for (_, at, item) in due {
            if let Err(e) = server::drop_item(&item, at) {
                warn!("{} does not float up: {e}", item.id);
            }
            server::play_sound("minecraft:entity.fishing_bobber.splash", at, 0.6, 0.8, None);
        }
    }

    // ---------- friend and foe ----------

    /// The ship a player is on: they stand on her or hold her wheel.
    fn ride(&mut self, p: &Player) -> Option<i32> {
        if let Some((on, since)) = self.rides.get(&p.id)
            && self.now < since + 40
        {
            return *on;
        }
        let near = server::structures().into_iter().filter(|s| server::get_structure(*s).is_some_and(|s| s.at.dimension == p.location.dimension && s.at.distance(&p.location) < 40.0));
        let on = near.into_iter().find(|s| {
            server::structure_standing(*s).contains(&p.id) || server::ask("tidewright", "ship", &s.to_string()).ok().flatten().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_some_and(|t| t["pilot"].as_i64() == Some(p.id as i64))
        });
        // (Somebody who jumps is not off at once.)
        self.rides.insert(p.id, (on, self.now));
        on
    }

    fn target(&mut self, foe: Foe, players: &[Player], seen: &[Seen]) -> Option<Target> {
        match foe {
            Foe::Ship(id) => seen.iter().find(|s| s.id == id && s.sails).map(|s| s.target.clone()),
            Foe::Player(id) => {
                let p = players.iter().find(|p| p.id == id)?;
                let l = p.location;
                let people = vec![(p.id, [l.x, l.y + 1.35, l.z])];
                if let Some(ship) = self.ride(p)
                    && let Some(f) = Frame::of(ship)
                {
                    let now = self.now;
                    let h = self.hulls.entry(ship).or_insert((f.flat(), [0.0; 2], now));
                    if now > h.2 {
                        let t = (now - h.2) as f64;
                        h.1 = if t > 60.0 { [0.0; 2] } else { [(f.at[0] - h.0[0]) / t, (f.at[2] - h.0[1]) / t] };
                        (h.0, h.2) = (f.flat(), now);
                    }
                    // Others aboard with them are in it too.
                    let on: Vec<i32> = server::structure_standing(ship);
                    let people = players.iter().filter(|q| q.id == id || on.contains(&q.id) && fair_game(q)).map(|q| (q.id, [q.location.x, q.location.y + 1.35, q.location.z])).collect();
                    return Some(Target { at: [f.at[0], f.at[1] + 1.4, f.at[2]], moves: h.1, ship: Some(ship), people });
                }
                let moves = self.walked.get(&id).map_or([0.0; 2], |w| w.1);
                Some(Target { at: [l.x, l.y + 0.8, l.z], moves, ship: None, people })
            }
        }
    }

    /// Whom she goes for.
    fn choose(&mut self, i: usize, players: &[Player], seen: &[Seen]) {
        let now = self.now;
        let v = &self.ships[i];
        if !v.sails() || !v.manned {
            return;
        }
        let (me, side, d) = (v.frame.flat(), v.class.side, v.frame.dimension);
        let hunted = |p: &Player| p.location.dimension == d && fair_game(p) && (side == Side::Bad || self.is_angry(&p.uuid));
        let far = |f: Foe| match f {
            Foe::Ship(id) => seen.iter().find(|s| s.id == id && s.sails && s.dimension == d).map(|s| sail::distance(me, s.at)),
            // (Whoever walks off inland is safe.)
            Foe::Player(id) => players.iter().find(|p| p.id == id && hunted(p)).map(|p| sail::distance(me, flat(&p.location))),
        };
        let weight = |f: Foe| Some((f, far(f)? * if v.foe == Some(f) { 0.6 } else { 1.0 }));
        let ships = seen.iter().filter(|s| s.side != side).map(|s| Foe::Ship(s.id)).filter_map(weight).filter(|f| f.1 < SEES_SHIP);
        let people = players.iter().map(|p| Foe::Player(p.id)).filter_map(weight).filter(|f| f.1 < SEES_PLAYER);
        let best = ships.chain(people).min_by(|a, b| a.1.total_cmp(&b.1)).map(|f| f.0);
        let kept = v.foe.filter(|f| far(*f).is_some_and(|d| d < LOSES));
        let foe = best.or(kept);
        if foe == v.foe {
            return;
        }
        let v = &mut self.ships[i];
        v.foe = foe;
        v.since = now;
        // The first shots take a moment, so that nobody is hit out of the blue.
        let grace = now + 80;
        v.guns.iter_mut().for_each(|g| *g = (*g).max(grace));
        v.crew.iter_mut().for_each(|s| s.free = s.free.max(grace));
        let l = v.frame.location(v.frame.at);
        if let Some(Foe::Player(id)) = foe
            && v.seen_by.insert(i32::MIN + id)
        {
            server::play_sound(if side == Side::Bad { "minecraft:event.raid.horn" } else { "minecraft:block.bell.use" }, l, 5.0, if side == Side::Bad { 0.7 } else { 0.9 }, None);
            if let Some(p) = players.iter().find(|p| p.id == id) {
                p.send_action_bar(&format!("§cThe {} has spotted you!", v.name));
            }
        }
    }

    fn steer(&mut self, i: usize, target: Option<&Target>, players: &[Player], seen: &[Seen]) {
        let now = self.now;
        let follows = self.ships[i].follows;
        let friend = follows.filter(|f| f.1 > now).and_then(|f| players.iter().find(|p| p.id == f.0)).cloned();
        if follows.is_some() && friend.is_none() {
            self.ships[i].follows = None;
        }
        let friend = friend.map(|p| (flat(&p.location), self.walked.get(&p.id).map_or([0.0; 2], |w| w.1)));
        let v = &mut self.ships[i];
        let nearest = players.iter().filter(|p| p.location.dimension == v.frame.dimension).map(|p| flat(&p.location)).min_by(|a, b| sail::distance(*a, v.frame.flat()).total_cmp(&sail::distance(*b, v.frame.flat())));
        // Out of the way of each other, but not of whom she wants to get at.
        let others: Vec<Flat> = seen.iter().filter(|s| s.id != v.id && s.dimension == v.frame.dimension).map(|s| s.at).collect();
        v.steer(now, target, friend, nearest, &others, &mut self.rng);
    }

    /// Enemies on her own deck.
    fn boarders(&self, i: usize, target: Option<&Target>, players: &[Player]) -> Vec<(i32, [f64; 3])> {
        let v = &self.ships[i];
        let bad = v.class.side == Side::Bad;
        let mut all: Vec<(i32, [f64; 3])> = target.iter().flat_map(|t| &t.people).filter(|p| v.holds(p.1)).copied().collect();
        for p in players {
            let at = [p.location.x, p.location.y + 1.35, p.location.z];
            if v.distance(&p.location) < 24.0 && fair_game(p) && (bad || self.is_angry(&p.uuid)) && v.holds(at) && !all.iter().any(|a| a.0 == p.id) {
                all.push((p.id, at));
            }
        }
        all
    }

    /// Whom her crew's shots go past: her own, ships of her side, and players she has nothing against.
    fn friends(&self, i: usize, players: &[Player], seen: &[Seen]) -> Vec<i32> {
        let v = &self.ships[i];
        let mut all: Vec<i32> = seen.iter().filter(|s| s.side == v.class.side && sail::distance(s.at, v.frame.flat()) < 120.0).flat_map(|s| s.crew.iter().copied()).collect();
        if v.class.side == Side::Good {
            all.extend(players.iter().filter(|p| !self.is_angry(&p.uuid)).map(|p| p.id));
        }
        all
    }

    /// The admiral's bar, and what he does when it is half empty.
    fn admirals(&mut self, players: &[Player]) {
        let now = self.now;
        let (mut shown, mut up) = (HashSet::new(), Vec::new());
        for i in 0..self.ships.len() {
            let Some(e) = self.ships[i].crew.iter().find(|s| s.kind.id == "admiral").and_then(|s| server::get_entity(s.id)) else { continue };
            let full = (e.health / e.max_health.max(1.0)).clamp(0.0, 1.0);
            for p in players.iter().filter(|p| p.location.dimension == e.location.dimension && p.location.distance(&e.location) < 60.0) {
                if self.sight.sees(p, e.id, &e.location, now) {
                    p.set_boss_bar(BAR, &BossBar::new("The Pale Admiral", full).color(BarColor::White));
                    shown.insert(p.id);
                    up.push((p.id, Some(e.id)));
                }
            }
            if full < 0.5 && !self.ships[i].rallied {
                self.ships[i].rallied = true;
                self.rally(i, &e, players);
            }
        }
        for p in self.bars.difference(&shown) {
            server::remove_boss_bar(*p, BAR);
        }
        self.bars = shown;
        if let Some(said) = self.told.news(now, up) {
            server::publish(bars::TOPIC, &said);
        }
    }

    /// The dead get up again.
    fn rally(&mut self, i: usize, admiral: &Entity, players: &[Player]) {
        let v = &mut self.ships[i];
        let plan = v.plan.clone();
        let empty: Vec<&(Role, [i32; 3])> = plan.spots.iter().filter(|s| s.0 != Role::Captain && !v.crew.iter().any(|c| c.post == hands::feet(s.1.map(|v| v as f64)))).take(5).collect();
        for (role, cell) in empty {
            let kind = if self.rng.chance(0.5) { "bones1" } else { "bones2" };
            if let Some(s) = enlist(v, kind, *role, *cell, self.cfg.health, self.powder) {
                let l = v.frame.location(s.at);
                let _ = server::spawn_particle("minecraft:soul", l.offset(0.0, 0.8, 0.0), 14, Vec3::new(0.3, 0.6, 0.3), 0.05, None);
                v.crew.push(s);
            }
        }
        server::play_sound("minecraft:entity.wither.ambient", admiral.location, 2.0, 0.7, None);
        for p in players.iter().filter(|p| p.location.dimension == admiral.location.dimension && p.location.distance(&admiral.location) < 60.0) {
            p.send_message("§f<The Pale Admiral>§7 Rise, all hands. Back to your stations.");
        }
    }

    // ---------- what is done to them ----------

    /// Somebody hurts one of a crew. True: they do not get hurt.
    pub fn struck(&mut self, sailor: &Entity, cause: &str, attacker: Option<i32>) -> bool {
        let Some((i, _)) = self.whose(sailor.id) else { return false };
        if ["drown", "fall", "in_wall", "cramming", "fly_into_wall"].iter().any(|c| cause.contains(c)) {
            return true;
        }
        let Some(by) = attacker else { return false };
        if let Some((k, _)) = self.whose(by) {
            return self.ships[k].class.side == self.ships[i].class.side;
        }
        if let Some(p) = server::get_player(by) {
            self.harmed(i, &p);
        }
        false
    }

    /// A player harms a ship or her crew.
    pub fn harmed(&mut self, i: usize, p: &Player) {
        let v = &mut self.ships[i];
        v.harmed_by.insert(p.uuid.clone());
        if v.class.side == Side::Bad || self.angry.contains_key(&p.uuid) {
            if v.class.side == Side::Good {
                self.angry.insert(p.uuid.clone(), self.now + ANGER);
            }
            return;
        }
        // In the thick of a fight a stray shot is forgiven a little longer.
        let most = if v.foe.is_some() { 4 } else { 2 };
        let w = self.warned.entry(p.uuid.clone()).or_insert((0, 0));
        // (All the bullets of one shot are one blow.)
        if self.now < w.1 + 10 && w.0 > 0 {
            return;
        }
        *w = (w.0 + 1, self.now);
        if w.0 < most {
            p.send_message(&format!("§e{}§7: Hold your fire! One more shot and we'll return fire!", v.name));
            return;
        }
        self.angry.insert(p.uuid.clone(), self.now + ANGER);
        p.send_message(&format!("§e{}§c: All hands to battle stations! Open fire!", v.name));
        advancements::give(p, "pirate");
    }

    /// Powderkeg: `<structure> <x> <y> <z> <power> <who>`.
    pub fn hull_hit(&mut self, payload: &str) {
        let mut words = payload.split(' ');
        let ship = words.next().and_then(|w| w.parse::<i32>().ok());
        let who = words.nth(4).unwrap_or("-");
        if let Some(i) = ship.and_then(|s| self.ships.iter().position(|v| v.id == s))
            && who != "-"
            && let Some(p) = server::online_players().into_iter().find(|p| p.uuid == who)
        {
            self.harmed(i, &p);
        }
    }

    pub fn died(&mut self, e: &Entity, killer: Option<i32>) {
        let Some((i, k)) = self.whose(e.id) else { return };
        let v = &mut self.ships[i];
        let s = v.crew.remove(k);
        v.promote();
        let bad = v.class.side == Side::Bad;
        let killer = killer.and_then(server::get_player);
        if s.kind.id == "admiral" {
            for p in server::online_players().into_iter().filter(|p| self.ships[i].harmed_by.contains(&p.uuid)) {
                advancements::give(&p, "lady");
                advancements::did(&p.uuid, "admiral");
            }
        }
        if let Some(p) = killer
            && bad
        {
            advancements::give(&p, "bones");
            // (Captains drop their flag.)
            if s.kind.is_captain() {
                advancements::give(&p, "ensign");
            }
            advancements::did(&p.uuid, "slain");
        }
    }

    /// What one of the crew says when spoken to.
    pub fn says(&mut self, i: usize) -> &'static str {
        let from = if self.ships[i].foe.is_some() { BUSY } else { folk::SAILOR };
        self.rng.pick(from).copied().unwrap_or("Aye.")
    }

    pub fn forget(&mut self, p: &Player) {
        self.rides.remove(&p.id);
        self.walked.remove(&p.id);
        self.bars.remove(&p.id);
    }
}

fn turn_of(now: u64, every: u64) -> bool {
    now / STEP % every == 0
}

/// Biome Titles draws the names of places; ships use the same place on the screen.
fn titles(p: &Player, name: &str, line: &str) -> bool {
    let runs = server::plugins().iter().any(|p| p.id == "biometitles");
    if runs {
        server::publish("biometitles:title", &format!("{}|{name}|{line}", p.id));
    }
    runs
}

fn seen(v: &Vessel) -> Seen {
    let people = v.crew.iter().map(|s| (s.id, [s.at[0], s.at[1] + 1.35, s.at[2]])).collect();
    Seen {
        id: v.id,
        dimension: v.frame.dimension,
        at: v.frame.flat(),
        target: Target { at: [v.frame.at[0], v.frame.at[1] + 1.4, v.frame.at[2]], moves: v.moves, ship: Some(v.id), people },
        side: v.class.side,
        sails: v.sails(),
        crew: v.crew.iter().map(|s| s.id).collect(),
    }
}

/// Puts one sailor on their place.
fn enlist(v: &Vessel, kind: &str, role: Role, cell: [i32; 3], health: f64, powder: bool) -> Option<Sailor> {
    let kind = folk::kind(kind)?;
    let w = v.frame.place(hands::feet(cell.map(|v| v as f64)));
    let l = v.frame.location([w[0], w[1] + 0.05, w[2]]);
    let data = (health != 1.0).then(|| format!("{{attributes:[{{id:\"minecraft:max_health\",base:{:.1}d}}],Health:{:.1}f}}", kind.health * health, kind.health * health));
    let id = server::spawn_entity(&format!("{ID}:{}", kind.id), l, data.as_deref()).map_err(|e| warn!("a sailor is missing: {e}")).ok()?;
    let _ = server::set_saved(id, false);
    if let Some(e) = server::get_entity(id) {
        // They fight whom they are told to, and nobody else.
        let blows = Fighter::default().blows(kind.blow).every(24).seeing(24.0).at_speed(1.1);
        if let Err(e) = e.set_fighter(Some(&blows)).and_then(|_| e.set_task(StayTask::near(l.point(), 0.7))) {
            warn!("a sailor does not listen: {e}");
        }
    }
    server::add_effect(id, &Effect { id: "minecraft:water_breathing".into(), amplifier: 0, duration: -1, particles: false });
    hands::equip(id, kind, role, powder);
    Some(Sailor::new(id, kind, role, cell, w))
}
