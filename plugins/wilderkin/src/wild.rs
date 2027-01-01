//! Brings animals to the land around players, and what they do there: graze, doze, call, run from
//! those who hurry, warn those who come too close. What takes longer is in [`crate::life`].
//!
//! What comes this way goes again when nobody is near (`set_saved`), so the land never fills up.
//! Those that somebody befriended or named stay.

use crate::bonds::Bond;
use crate::config::Config;
use crate::habits::{self, Beast};
use crate::homes::Homes;
use crate::land;
use crate::life::{Jobs, Life};
use crate::sky::{Season, Sky};
use crate::species::*;
use crate::species::Rarity;
use crate::world::*;
use crowd::Ball;
use flint_plugin::prelude::*;
use peril::Peril;
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// Ticks between two looks around.
pub const BEAT: u64 = 20;
/// How far from a player something comes, and how far away it is forgotten.
const NEAR: f64 = 26.0;
const FAR: f64 = 58.0;
const GONE: f64 = 104.0;
/// How far around a player animals are minded.
const MINDS: f64 = 36.0;
/// How many wild ones there may be this near a player.
const COUNTS: f64 = 64.0;
const ANIMALS: f64 = 12.0;

/// What is in the head of one animal that players are near to.
pub struct Wits {
    pub sp: &'static Species,
    pub bond: Option<Bond>,
    /// Who feeds it, and how often they have.
    pub trust: Option<(String, u32)>,
    /// Until when it does something for which it stands still.
    pub act: Option<u64>,
    /// Whether it was told to run from players.
    shies: bool,
    /// Whether it was told to go after players.
    fierce: bool,
    /// Whom it warned, and when.
    warned: Option<(i32, u64)>,
    /// Until when it goes at somebody.
    pub angry: u64,
    /// Until when it is left alone: after a warning, a theft, a chase.
    pub busy: u64,
    seen: u64,
}

impl Wits {
    fn meet(e: &Entity, sp: &'static Species, now: u64) -> Wits {
        // One that was asleep when the server went down.
        if e.mob().is_some_and(|m| !m.thinks) {
            let _ = e.set_thinks(true);
        }
        let bond = Bond::read(e);
        if let Some(b) = &bond {
            let _ = e.set_fighter(Some(&guard(sp, &b.owner)));
        } else {
            // Most of what they are made like has foes and moods of its own.
            let fights = matches!(sp.nature, Nature::Bold | Nature::Proud(_) | Nature::Hunter(..)) && sp.damage > 0.0;
            if fights || !matches!(sp.like, "minecraft:cow" | "minecraft:pig" | "minecraft:horse" | "minecraft:chicken" | "minecraft:parrot") {
                let _ = e.set_fighter(Some(&fighter(sp, fights)));
            }
            let _ = e.set_touch_button(Some("Feed"));
        }
        Wits { sp, bond, trust: None, act: None, shies: false, fierce: false, warned: None, angry: 0, busy: 0, seen: now }
    }

    /// It stops what it stood still for.
    pub fn wake(&mut self, e: &Entity) {
        if self.act.take().is_some() {
            let _ = e.set_thinks(true);
            let _ = e.stop_playing();
        }
    }

    /// It does something it stands still for.
    pub fn show(&mut self, e: &Entity, what: &str, ticks: u64, now: u64) {
        if !self.sp.can(what) {
            return;
        }
        let _ = e.set_thinks(false);
        let _ = e.play(what);
        self.act = Some(now + ticks);
    }
}

fn fighter(sp: &Species, strikes_back: bool) -> Fighter {
    let f = Fighter::default().blows(sp.damage).every(24).at_speed(1.35);
    if strikes_back { f.striking_back() } else { f }
}

/// A friend's: it guards whom it belongs to.
pub fn guard(sp: &Species, uuid: &str) -> Fighter {
    let f = fighter(sp, sp.guards());
    if sp.guards() { f.guarding(uuid) } else { f }
}

/// Where we looked for all near some of the players, and which of ours are there.
struct Crowd {
    ball: Ball,
    ours: Vec<(Location, &'static Species)>,
}

pub struct Wild {
    pub cfg: Config,
    pub rng: Rng,
    /// How dangerous the land is to be for whom (from Saga).
    pub peril: Peril,
    pub wits: HashMap<i32, Wits>,
    /// Those that came by themselves and may go again.
    pub guests: HashSet<i32>,
    /// Whether the rules of the world were read once.
    looked: bool,
    calm: bool,
    pub night: bool,
    /// What they are at, what they remember, and the timer that takes them on.
    pub jobs: Jobs,
    pub life: HashMap<i32, Life>,
    pub timer: Option<u32>,
    pub homes: Homes,
    /// Who is being bitten to death at this moment.
    pub bites: Option<i32>,
    /// Plants that were eaten off: when they come back, where, and what was there and is left.
    pub eaten: Vec<(u64, BlockPos, String, &'static str)>,
}

impl Wild {
    pub fn new(cfg: Config, seed: u64, homes: Homes) -> Wild {
        Wild { cfg, rng: Rng::new(seed), peril: Peril::default(), wits: HashMap::new(), guests: HashSet::new(), looked: false, calm: false, night: false, jobs: Jobs::new(), life: HashMap::new(), timer: None, homes, bites: None, eaten: Vec::new() }
    }

    /// The wits of an animal, new ones if it was not met before.
    pub fn of(&mut self, e: &Entity) -> Option<&mut Wits> {
        let sp = of(&e.kind)?;
        let now = server::current_tick();
        Some(self.wits.entry(e.id).or_insert_with(|| Wits::meet(e, sp, now)))
    }

    /// Once a second.
    pub fn beat(&mut self, now: u64, players: &[Player], sky: &Sky) {
        if now % 600 < BEAT || !std::mem::replace(&mut self.looked, true) {
            self.calm = peaceful();
            self.sweep(players, now);
            self.homes_sweep();
            self.life_sweep(now);
        }
        self.night = is_night();
        let here: Vec<&Player> = players.iter().filter(|p| p.game_mode != GameMode::Spectator && p.health > 0.0).collect();
        let places: Vec<Location> = here.iter().map(|p| p.location).collect();
        let comes = self.cfg.animals > 0.0 && now % (2 * BEAT) < BEAT && !here.is_empty() && server::game_rule("spawn_mobs").as_deref() != Some("false");
        // One look does for both: those to be minded, and how many there are already.
        let mut crowds = Vec::new();
        let mut seen = HashSet::new();
        for ball in crowd::balls(&places, if comes { COUNTS } else { MINDS }) {
            let mut all: Vec<(Entity, Beast)> = server::entities_near(ball.middle, ball.radius).into_iter().filter_map(|e| habits::of(&e.kind).map(|s| (e, s))).collect();
            if comes {
                crowds.push(Crowd { ball, ours: all.iter().filter_map(|(e, b)| if let Beast::Ours(s) = b { Some((e.location, *s)) } else { None }).collect() });
            }
            all.retain(|(e, _)| e.health > 0.0 && seen.insert(e.id));
            if all.is_empty() {
                continue;
            }
            let near: Vec<&Player> = here.iter().filter(|p| p.location.distance(&ball.middle) <= ball.radius + MINDS).copied().collect();
            for (e, b) in &all {
                let closest = near.iter().map(|p| (p.location.distance(&e.location), *p)).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((far, p)) = closest.filter(|c| c.0 <= MINDS) {
                    match b {
                        Beast::Ours(sp) => self.mind(e, sp, p, far, now, &all),
                        Beast::Native(_) => self.mind_native(e, *b, far, p.sneaking, now, &all),
                    }
                }
            }
        }
        if now % (2 * BEAT) >= BEAT {
            self.homes_beat(now, &here, sky);
        }
        if now % 200 < BEAT {
            self.grow(now, false);
        }
        if comes {
            for p in &here {
                let peril = if p.location.dimension == Dimension::Overworld { self.peril.at(here.iter().filter(|o| o.location.dimension == p.location.dimension).map(|o| (o.uuid.as_str(), o.location.distance(&p.location)))) } else { peril::USUAL };
                self.bring(p, &mut crowds, sky, peril);
            }
        }
    }

    // ---- who comes

    /// Something comes to the land around a player, or not.
    fn bring(&mut self, p: &Player, crowds: &mut [Crowd], sky: &Sky, peril: f64) {
        let Some(crowd) = crowds.iter().find(|c| c.ball.holds(&Ball { middle: p.location, radius: COUNTS })) else { return };
        let near: Vec<&Species> = crowd.ours.iter().filter(|(l, _)| l.distance(&p.location) <= COUNTS).map(|(_, s)| *s).collect();
        if near.len() as f64 >= ANIMALS * self.cfg.animals {
            return;
        }
        let (a, r) = (self.rng.unit() * TAU, NEAR + self.rng.unit() * (FAR - NEAR));
        let spot = p.location.offset(a.cos() * r, 0.0, a.sin() * r);
        let b = spot.block();
        if !server::is_loaded(b) {
            return;
        }
        let dimension = p.location.dimension;
        let (at, lands, biome, wet) = match dimension {
            Dimension::Overworld => {
                let biome = server::biome(BlockPos { y: b.y.max(63), ..b });
                // On the water, some of the time.
                let wet = self.rng.chance(0.5);
                let Some(at) = surface(dimension, b.x, b.z, wet).or_else(|| surface(dimension, b.x, b.z, !wet)) else { return };
                // Not to those who are in a cave, or high above.
                if (at.y - p.location.y).abs() > 40.0 {
                    return;
                }
                let on_water = is_water(at.block()) || is_water(at.block().offset(0, -1, 0));
                let around = spot.offset(a.cos() * 24.0, 0.0, a.sin() * 24.0).block();
                (at, land::at(&biome, &server::biome(BlockPos { y: b.y.max(63), ..around })), biome, on_water)
            }
            Dimension::Nether => match cave_floor(spot) {
                Some(at) => (at, land::NETHER, String::new(), false),
                None => return,
            },
            Dimension::TheEnd => match surface(dimension, b.x, b.z, false) {
                Some(at) => (at, land::END, String::new(), false),
                None => return,
            },
            _ => return,
        };
        let winter = sky.season_in(&biome) == Some(Season::Winter);
        let storm = dimension == Dimension::Overworld && (server::get_weather() == Weather::Thunder || sky.thunders(at.x, at.z));
        let bank = !wet && by_water(&at);
        let one_myth = near.iter().any(|s| s.rarity == Rarity::Myth);
        let often = |s: &Species| match () {
            _ if s.lands & lands == 0 || self.cfg.without.iter().any(|w| w == s.id) => 0,
            _ if s.rarity == Rarity::Myth && (one_myth || !self.cfg.myths) => 0,
            _ if s.id == "thunderb" => 12 * storm as u32,
            _ if winter && s.is(NO_WINTER) => 0,
            _ if s.when == When::Day && self.night || s.when == When::Night && !self.night && dimension == Dimension::Overworld => 0,
            _ if wet && !s.is(SWIMS) => 0,
            _ if s.is(BANK) && !wet && !bank => 0,
            // Whoever needs the water comes first where there is some.
            _ if s.is(BANK) => s.rarity.weight() * 2,
            // And what the hunters here live on, so that the land does not run out of it.
            _ if near.iter().any(|h| Beast::Ours(h).prey().contains(&s.id)) => s.rarity.weight() * 2,
            _ => s.rarity.weight(),
        };
        let share = |s: &Species| (often(s) as f64 * 100.0 * s.nature.share(peril)) as u32;
        let all: u32 = SPECIES.iter().map(share).sum();
        let mut n = self.rng.below(all as usize) as u32;
        let Some(s) = SPECIES.iter().find(|s| {
            let share = share(s);
            let hit = n < share;
            n = n.saturating_sub(share);
            hit
        }) else {
            return;
        };
        if !fits(&at, s.width()) {
            return;
        }
        let young = if sky.season_in(&biome) == Some(Season::Spring) { 0.4 } else { 0.12 };
        for k in 0..self.rng.between(s.group.0, s.group.1) {
            let mut place = at;
            if k > 0 {
                let (dx, dz) = (self.rng.unit() * 9.0 - 4.5, self.rng.unit() * 9.0 - 4.5);
                let b = at.offset(dx, 0.0, dz);
                let found = if dimension == Dimension::Nether { cave_floor(b) } else { surface(dimension, b.block().x, b.block().z, wet) };
                let Some(there) = found.filter(|l| (l.y - at.y).abs() < 6.0) else { continue };
                if !fits(&there, s.width()) {
                    continue;
                }
                place = there;
            }
            place.yaw = (self.rng.unit() * 360.0) as f32;
            let baby = k > 1 && self.rng.chance(young);
            if let Some(id) = self.spawn(s, place, baby) {
                self.guests.insert(id);
                let _ = server::set_saved(id, false);
                for c in crowds.iter_mut() {
                    c.ours.push((place, s));
                }
            }
        }
    }

    pub fn spawn(&mut self, s: &Species, at: Location, baby: bool) -> Option<i32> {
        let id = match server::spawn_entity(&s.kind(), at, None) {
            Ok(id) => id,
            Err(e) => {
                flint_plugin::warn!("no {} could come: {e}", s.name);
                return None;
            }
        };
        if baby {
            let _ = server::set_baby(id, Some(24_000));
        }
        Some(id)
    }

    /// Forget those that are far from everyone.
    fn sweep(&mut self, players: &[Player], now: u64) {
        let wits = &mut self.wits;
        self.guests.retain(|id| {
            let Some(e) = server::get_entity(*id) else { return false };
            let mob = e.mob();
            // (A wolf that somebody tamed.)
            if e.name.is_some() || mob.as_ref().is_some_and(|m| m.tame) {
                let _ = server::set_saved(*id, e.data("brought").is_none());
                let _ = e.end_task();
                return false;
            }
            let near = players.iter().any(|p| p.location.distance(&e.location) < GONE);
            // (One on a lead goes where it is led.)
            if !near && mob.is_none_or(|m| m.lead.is_none()) {
                server::remove_entity(*id);
                return false;
            }
            true
        });
        wits.retain(|id, w| now < w.seen + 200 || server::get_entity(*id).is_some_and(|e| {
            // Nobody is near any more, and it would sleep for ever.
            if w.act.is_some_and(|t| now > t) {
                w.wake(&e);
            }
            true
        }));
    }

    /// It stays, whoever is near or not.
    pub fn keep(&mut self, id: i32) {
        self.guests.remove(&id);
        self.jobs.remove(&id);
        self.homes.leaves(id, false);
        let of_test = server::get_entity(id).and_then(|e| e.data("brought")).is_some_and(|b| b == crate::plugin::TEST);
        let _ = server::set_saved(id, !of_test);
        let _ = server::set_stays(id, true);
    }

    // ---- what they do

    fn mind(&mut self, e: &Entity, sp: &'static Species, p: &Player, far: f64, now: u64, all: &[(Entity, Beast)]) {
        let b = Beast::Ours(sp);
        let w = self.wits.entry(e.id).or_insert_with(|| Wits::meet(e, sp, now));
        w.seen = now;
        if w.act.is_some_and(|t| now >= t) {
            w.wake(e);
        }
        if w.bond.is_some() {
            if w.act.is_none() && self.rng.chance(0.03) {
                self.act(e, sp, now);
            }
            return;
        }
        let item = held(p);
        let liked = !item.is_empty() && sp.diet.likes(item);
        let prey = fights(p) && !self.calm;
        // Sleeping or grazing, it still keeps an ear open.
        let startled = match sp.nature {
            Nature::Shy(d) => far < d as f64 && !p.sneaking && !liked,
            Nature::Proud(d) => prey && far < d,
            _ => false,
        };
        if startled {
            if Wild::small_and_shy(b) && self.bolt(e, b, now) {
                return;
            }
            if self.jobs.contains_key(&e.id) && !self.absorbed(e.id) {
                self.stop(e);
            }
        }
        if self.absorbed(e.id) {
            return;
        }
        let Some(w) = self.wits.get_mut(&e.id) else { return };
        if startled {
            w.wake(e);
        }
        match sp.nature {
            Nature::Shy(d) => {
                let runs = far < 20.0 && !p.sneaking && !liked;
                if runs != w.shies {
                    w.shies = runs;
                    let _ = if runs { e.set_task(AvoidTask::from(["minecraft:player"], d).at_speed(1.5)) } else { e.end_task() };
                    if let Some(l) = self.homes.home_of(e.id).filter(|_| !runs) {
                        let _ = e.set_task(StayTask::near(l.home.door(), 13.0));
                    }
                }
                if startled && sp.is(FLIES) && server::on_ground(e.id) {
                    // Up and away.
                    let away = e.location.offset((e.location.x - p.location.x) * 2.0, 0.0, (e.location.z - p.location.z) * 2.0);
                    server::set_velocity(e.id, Vec3::new((away.x - e.location.x).clamp(-0.5, 0.5), 0.55, (away.z - e.location.z).clamp(-0.5, 0.5)));
                    let _ = e.walk_to(away.offset(0.0, 7.0, 0.0), 1.8);
                    sound("minecraft:entity.parrot.fly", e.location, 0.8, 1.0);
                }
            }
            Nature::Proud(d) if self.cfg.territorial || sp.id == "skunk" => {
                let d = if p.sneaking || liked { d * 0.4 } else { d };
                if now < w.angry {
                    if !prey || far > d + 14.0 {
                        w.angry = 0;
                        let _ = e.set_attack_target(None);
                    }
                } else if w.angry != 0 {
                    // It has made its point.
                    w.angry = 0;
                    w.busy = now + 160;
                    let _ = e.set_attack_target(None);
                } else if prey && far < d && now >= w.busy {
                    match w.warned {
                        Some((who, at)) if who == p.id && now >= at + if sp.id == "boar" { 30 } else { 50 } => {
                            w.warned = None;
                            w.wake(e);
                            charge(e, w, p, now);
                        }
                        Some((who, at)) if who == p.id && now < at + 200 => {}
                        _ => {
                            w.warned = Some((p.id, now));
                            warn(e, w, p, now);
                        }
                    }
                }
            }
            Nature::Hunter(d, when) => {
                let time = when == When::Always || (when == When::Night) == self.night;
                let wants = self.cfg.hunters && time && prey && !liked && far < d as f64 + 4.0 && !afraid(p);
                if wants != w.fierce {
                    w.fierce = wants;
                    w.wake(e);
                    let f = if wants { Fighter { foes: vec!["minecraft:player".into()], ..fighter(sp, true).seeing(d) } } else { fighter(sp, true) };
                    let _ = e.set_fighter(Some(&f));
                    if wants {
                        sound(sp.call.0, e.location, 1.6, sp.call.1);
                    } else {
                        let _ = e.set_attack_target(None);
                    }
                }
                if !wants && prey && far < d as f64 && is_fire(held(p)) && time {
                    // It gives way to the fire.
                    let to = e.location.offset((e.location.x - p.location.x).signum() * 9.0, 0.0, (e.location.z - p.location.z).signum() * 9.0);
                    let _ = e.walk_to(to, 1.1);
                    return;
                }
            }
            _ => {}
        }
        if w.fierce || w.angry != 0 {
            self.jobs.remove(&e.id);
            return;
        }
        if now < w.busy {
            return;
        }
        // Something good is held out: curiosity wins, a few steps at a time.
        if liked && far > 2.6 && far < 11.0 {
            w.wake(e);
            self.jobs.remove(&e.id);
            let _ = e.walk_to(p.location, 0.9);
            return;
        }
        if sp.is(THIEF) && self.cfg.thieves && fights(p) && far < 4.0 && !p.sneaking && w.act.is_none() && self.rng.chance(0.12) && steal(e, sp, p) {
            w.busy = now + 300;
            return;
        }
        if w.act.is_some() || self.jobs.contains_key(&e.id) {
            return;
        }
        if self.rng.chance(0.07) && self.live(e, b, far, now, all) {
            return;
        }
        if self.rng.chance(0.05) {
            self.act(e, sp, now);
        }
    }

    /// Something to stand still for: grazing mostly.
    fn act(&mut self, e: &Entity, sp: &'static Species, now: u64) {
        if !server::on_ground(e.id) || is_water(e.location.block()) || !server::passengers(e.id).is_empty() || server::attack_target(e.id).is_some() {
            return;
        }
        let r = self.rng.unit();
        let (what, ticks) = match () {
            _ if r < 0.50 => ("graze", 80),
            _ if r < 0.68 => ("rest", 160 + self.rng.below(200) as u64),
            _ if r < 0.80 => ("call", 30),
            _ if r < 0.88 => ("dig", 36),
            _ => (sp.trick, if matches!(sp.trick, "curl" | "hide" | "hang" | "bask" | "one_leg") { 160 } else { 60 }),
        };
        // A skunk does not do that for nothing.
        if what == "spray" {
            return;
        }
        let Some(w) = self.wits.get_mut(&e.id) else { return };
        w.show(e, what, ticks, now);
        if matches!(what, "call" | "trumpet" | "drum") {
            sound(sp.call.0, e.location, 1.2, sp.call.1);
        }
    }

    // ---- when somebody is hurt

    /// A player hit one, or tried to: how much of it gets through.
    pub fn hurt(&mut self, e: &Entity, by: Option<&Player>, amount: f32, now: u64) -> DamageOutcome {
        let Some(w) = self.of(e) else { return DamageOutcome::Allow };
        let sp = w.sp;
        let curled = w.act.is_some() && matches!(sp.trick, "hide" | "curl");
        w.wake(e);
        if by.is_some() {
            self.stop(e);
        }
        let Some(w) = self.wits.get_mut(&e.id) else { return DamageOutcome::Allow };
        let Some(p) = by else { return DamageOutcome::Allow };
        if w.bond.as_ref().is_some_and(|b| b.owner == p.uuid) && !p.sneaking {
            // Nobody means to hit their own in the heat of a fight.
            p.send_action_bar("§7That's your companion (sneak to hit anyway).");
            return DamageOutcome::Cancel;
        }
        let bold = matches!(sp.nature, Nature::Bold | Nature::Proud(_)) && w.bond.is_none();
        let near = held(p).is_empty() || !matches!(held(p), "minecraft:bow" | "minecraft:crossbow");
        match sp.id {
            "hedgehog" | "porcupine" if near && p.location.distance(&e.location) < 4.0 => {
                server::damage(p.id, 2.0, Some(e.id));
            }
            "tortoise" | "cindertort" => {
                if let Some(w) = self.wits.get_mut(&e.id) {
                    w.show(e, "hide", 120, now);
                }
                return DamageOutcome::Change(if curled { amount * 0.1 } else { amount * 0.6 });
            }
            "kitsune" if self.rng.chance(0.5) => {
                let a = self.rng.unit() * TAU;
                let to = e.location.offset(a.cos() * 5.0, 0.0, a.sin() * 5.0);
                if let Some(to) = surface(to.dimension, to.block().x, to.block().z, false).filter(|l| (l.y - e.location.y).abs() < 5.0) {
                    particles("minecraft:soul_fire_flame", e.location.offset(0.0, 0.5, 0.0), 24, 0.4, 0.05);
                    sound("minecraft:entity.fox.teleport", e.location, 1.0, 1.2);
                    e.teleport(to);
                    return DamageOutcome::Cancel;
                }
            }
            "skunk" => spray(e, Some(p)),
            "thunderb" if self.rng.chance(0.25) => server::strike_lightning(p.location, false),
            _ => {}
        }
        if bold && fights(p) {
            // The herd stands together.
            for f in server::entities_near(e.location, 12.0).iter().filter(|f| f.kind == e.kind && f.id != e.id).take(3) {
                if let Some(w) = self.of(f).filter(|w| w.bond.is_none()) {
                    w.wake(f);
                    w.angry = now + 240;
                    let _ = f.set_attack_target(Some(p.id));
                }
            }
        }
        DamageOutcome::Allow
    }
}

/// Whether a big one has room here, on a slope or between trees.
fn fits(at: &Location, width: f64) -> bool {
    let reach = if width < 1.1 { return true } else { (width / 2.0).ceil() as i32 };
    let b = at.block();
    [(reach, 0), (-reach, 0), (0, reach), (0, -reach)].iter().all(|(x, z)| [1, 2].iter().all(|y| is_open(&server::get_block(b.offset(*x, *y, *z)))))
}

/// Whether fire keeps it from a player: in the hand, or where they stand.
fn afraid(p: &Player) -> bool {
    is_fire(held(p)) || server::light(p.location.block()).is_some_and(|l| l.block >= 11)
}

/// It says: not one step closer.
fn warn(e: &Entity, w: &mut Wits, p: &Player, now: u64) {
    w.wake(e);
    e.stop_walking();
    let _ = e.look_at(p.eyes());
    let what = ["paw", "yawn", "drum", "stand", "bristle", "coil", "show", "call"].into_iter().find(|a| w.sp.can(a)).unwrap_or("call");
    w.show(e, what, if w.sp.id == "boar" { 24 } else { 40 }, now);
    sound(w.sp.call.0, e.location, 1.5, w.sp.call.1);
    let words = match w.sp.id {
        "skunk" => "§eThe skunk raises its tail — back away!".to_string(),
        "rattlesnk" => "§eA rattlesnake rattles at your feet — step back!".to_string(),
        "goose" => "§eThe goose hisses at you.".to_string(),
        _ => format!("§eThe {} warns you to back away.", w.sp.name.to_lowercase()),
    };
    p.send_action_bar(&words);
}

/// It means it.
fn charge(e: &Entity, w: &mut Wits, p: &Player, now: u64) {
    if w.sp.id == "skunk" {
        spray(e, Some(p));
        w.busy = now + 300;
        return;
    }
    w.angry = now + 160;
    sound(w.sp.sounds[1], e.location, 1.4, 0.7);
    let _ = e.set_attack_target(Some(p.id));
    if w.sp.can("charge") {
        let _ = e.play("charge");
    }
}

/// What the skunk does.
pub fn spray(e: &Entity, only: Option<&Player>) {
    let _ = e.play("spray");
    particles("minecraft:sneeze", e.location.offset(0.0, 0.6, 0.0), 60, 1.2, 0.05);
    particles("minecraft:item_slime", e.location.offset(0.0, 0.6, 0.0), 20, 0.9, 0.05);
    sound("minecraft:entity.panda.sneeze", e.location, 1.4, 0.6);
    if let Some(p) = only.filter(|p| fights(p)) {
        effect(p, "nausea", 9, 0);
        effect(p, "blindness", 3, 0);
        p.send_action_bar("§aYou got sprayed by a skunk!");
        feats::give(p, "wilderkin:skunked");
    }
}

/// Takes what a player holds, if it can be eaten.
fn steal(e: &Entity, sp: &Species, p: &Player) -> bool {
    let item = held(p).to_string();
    if !(sp.diet.likes(&item) || item == "minecraft:cookie" || item == "minecraft:bread") || server::take_item(p.id, &item, 1) == 0 {
        return false;
    }
    let _ = e.play("attack");
    sound("minecraft:entity.item.pickup", e.location, 0.8, 0.8);
    let dx = (e.location.x - p.location.x).signum() * 12.0;
    let dz = (e.location.z - p.location.z).signum() * 12.0;
    let _ = e.walk_to(e.location.offset(dx, if sp.is(FLIES) { 6.0 } else { 0.0 }, dz), 1.7);
    p.send_action_bar(&format!("§eThe {} took your food!", sp.name.to_lowercase()));
    feats::give(p, "wilderkin:robbed");
    true
}

/// What a bite of some of them does besides hurting.
pub fn bitten(p: &Player, e: &Entity) {
    let Some(sp) = of(&e.kind) else { return };
    match sp.id {
        "rattlesnk" => effect(p, "poison", 6, 1),
        "monitor" => effect(p, "poison", 12, 0),
        "yeti" => {
            effect(p, "slowness", 4, 2);
            particles("minecraft:snowflake", p.location.offset(0.0, 1.0, 0.0), 30, 0.4, 0.05);
        }
        "elephant" | "rhino" | "mossback" | "bighorn" | "boar" => {
            let (dx, dz) = (p.location.x - e.location.x, p.location.z - e.location.z);
            let k = 0.9 / dx.hypot(dz).max(0.3);
            server::set_velocity(p.id, Vec3::new(dx * k, if sp.id == "boar" { 0.35 } else { 0.6 }, dz * k));
        }
        _ => {}
    }
}
