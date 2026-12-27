//! The fight against the Dread Weaver, the giant spider. What makes it a mini-boss (its name, bar,
//! traits, loot) is in `plugin` and `bosses`; here is what it does with its eight legs.
//!
//! - It climbs walls, belly to the stone.
//! - Webs: a handful of balls; who is hit is held for a moment.
//! - Pounce: it braces, a ring shows where it comes down, and it leaps there.
//! - Under a roof it goes up on a thread, runs along the ceiling and lets itself fall on somebody.
//!   Three hits by arrows or the like cut the thread: it crashes and lies there.
//! - It drags in who keeps away.
//! - At 60 and 25 percent of its health its young come.

use crate::creatures::{CREATURES, Creature, GIANT, Spit, YOUNG, named};
use crate::moves::{self, Aloft, Ball, Phase, Players, Step, facing, fights, flat, particles, play, ring, sound, think, up};
use crate::rng::Rng;
use crate::wild::climbs;
use flint_plugin::prelude::*;

/// Up to so far it knows of somebody.
const SENSES: f64 = 28.0;
/// Nobody this near: once in a while is enough for it.
const AWAKE: f64 = 48.0;
/// Ticks it lies on its back when its thread was cut.
const STUNNED: u64 = 60;
/// Hits by arrows that cut its thread.
const CUTS: u8 = 3;
const SLAM: f64 = 4.0;
/// How far under its healthiest its young come.
const BROODS: [f32; 2] = [0.6, 0.25];
/// It may do so in the first moments after it came.
const PATIENCE: u64 = 40;

#[derive(Debug)]
enum Act {
    Walks,
    /// Its belly comes round; the balls fly at `at`.
    Webs { at: u64 },
    /// Pulls somebody in on a thread at `at`.
    Drags { at: u64, whom: i32 },
    Braces { until: u64, to: Location },
    Leaps { since: u64, to: Location },
    Aloft(Aloft),
    Falls { since: u64, cut: bool },
    /// On its back or in a rage: no move until then.
    Stays { until: u64 },
}

pub struct Weaver {
    act: Act,
    at: Location,
    climbs: bool,
    /// When it last got on, up or down a wall.
    moved: u64,
    target: Option<i32>,
    /// When webs, the leap, the ceiling and the drag may come again, and when anything may.
    next: [u64; 4],
    rest: u64,
    broods: usize,
    cuts: u8,
    looked: u64,
    /// Whether anybody was within `AWAKE` blocks, and when that was found out.
    company: (u64, bool),
    /// For show: it goes after everybody, those in creative mode too, and hurts nobody.
    pub mock: bool,
}

const WEBS: usize = 0;
const LEAP: usize = 1;
const CEILING: usize = 2;
const DRAG: usize = 3;

/// What the rest of the plugin has to do for it.
pub enum Ask {
    /// Its young, at these places.
    Young(Vec<Location>),
}

fn creature() -> &'static Creature {
    &CREATURES[named(GIANT).expect("the giant is a creature")]
}

pub fn kind() -> String {
    creature().kind()
}

/// Whether there is room for it to stand here.
pub fn fits(at: &Location) -> bool {
    let b = at.block();
    let open = |x: i32, y: i32, z: i32| !moves::solid(&server::get_block(b.offset(x, y, z)));
    [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, 2), (2, -2), (-2, -2)].into_iter().all(|(x, z)| (1..=2).all(|y| open(x, y, z))) && open(0, 0, 0) && open(0, 3, 0)
}

impl Weaver {
    pub fn new(at: Location, health: f32, now: u64, mock: bool) -> Weaver {
        let broods = BROODS.iter().filter(|b| health < **b).count();
        Weaver { act: Act::Walks, at, climbs: false, moved: now, target: None, next: [now + PATIENCE, now + 100, now + 160, now + 120], rest: now + PATIENCE, broods, cuts: 0, looked: 0, company: (0, false), mock }
    }

    /// Whether it moves about by itself just now.
    pub fn walks(&self) -> bool {
        matches!(self.act, Act::Walks)
    }

    /// Whom it is after.
    pub fn target(&self) -> Option<i32> {
        self.target
    }

    /// Whether anybody is near enough for it to matter. All players are gone through only twice a second for that.
    pub fn awake(&mut self, at: &Location, players: &Players, now: u64) -> bool {
        let near = |p: &Player| p.location.dimension == at.dimension && p.location.distance(at) < AWAKE;
        if self.target.and_then(|t| players.one(t)).is_some_and(near) {
            return true;
        }
        if now >= self.company.0 + 10 {
            self.company = (now, players.all().iter().any(near));
        }
        self.company.1
    }

    /// What it is doing, for the list of the operators.
    pub fn doing(&self) -> String {
        let act = format!("{:?}", self.act);
        let act = act.split([' ', '(']).next().unwrap_or_default().to_string();
        if self.climbs && self.walks() { "Climbs".into() } else { act }
    }

    /// Everything as the game would have it, as the plugin stops.
    pub fn release(&mut self, id: i32) {
        if !self.walks() {
            moves::let_go(id);
            self.act = Act::Walks;
        }
    }

    fn body() -> (f64, f64) {
        creature().body()
    }

    fn free(&mut self, id: i32, now: u64, rest: u64) {
        moves::stop(id);
        think(id, true);
        if !self.mock {
            let _ = server::set_attack_target(id, self.target);
        }
        (self.act, self.rest) = (Act::Walks, now + rest);
    }

    /// For show it has nobody to fight, so it is sent about: to whoever looks, and up a wall between.
    fn stroll(&self, id: i32, to: Option<&Player>, now: u64) {
        let ahead = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
        let wall = || {
            let from = up(&self.at, 1.0);
            let hits = ahead.into_iter().filter_map(|(x, z)| server::raycast(from, Vec3::new(x, 0.0, z), 16.0, RayStops::BLOCKS, None));
            hits.min_by(|a, b| a.distance.total_cmp(&b.distance)).map(|h| Vec3::new(h.x, self.at.y + 7.0, h.z))
        };
        let goal = if now % 600 < 240 { wall() } else { None }.or_else(|| to.map(|p| p.location.point()));
        if let Some(goal) = goal {
            let _ = server::walk_to(id, goal, 1.0);
        }
    }

    /// Hurts and throws whoever is near where it came down.
    fn slam(&self, id: i32, players: &[Player], power: f32) {
        particles("minecraft:explosion", &up(&self.at, 0.4), 4, 1.6, 0.0);
        particles("minecraft:dust_plume", &up(&self.at, 0.3), 60, 2.4, 0.08);
        sound("minecraft:entity.ravager.step", self.at, 2.0, 0.5);
        sound("minecraft:entity.generic.explode", self.at, 0.7, 1.4);
        ring(&self.at, SLAM, "minecraft:crit");
        for p in players.iter().filter(|p| fights(p) && !self.mock && flat(&p.location, &self.at) < SLAM && (p.location.y - self.at.y).abs() < 1.6) {
            let far = flat(&p.location, &self.at).max(0.4);
            if server::damage(p.id, 6.0 * power, Some(id)) {
                server::add_velocity(p.id, Vec3::new((p.location.x - self.at.x) / far * 0.6, 0.45, (p.location.z - self.at.z) / far * 0.6));
            }
        }
    }

    /// Hit by something. `None`: as it would be.
    pub fn hurt(&mut self, id: i32, cause: &str, now: u64) -> Option<DamageOutcome> {
        if cause == "fall" || cause == "in_wall" {
            return Some(DamageOutcome::Cancel);
        }
        if matches!(self.act, Act::Aloft(_)) && matches!(cause, "arrow" | "trident" | "thrown" | "fireworks" | "fireball" | "in_fire" | "wind_charge" | "player_attack") {
            self.cuts += if cause == "player_attack" { CUTS } else { 1 };
            sound("minecraft:block.cobweb.break", self.at, 1.5, 0.7);
            if self.cuts >= CUTS {
                moves::let_go(id);
                sound("minecraft:entity.ravager.stunned", self.at, 2.0, 0.8);
                self.act = Act::Falls { since: now, cut: true };
            }
        }
        None
    }

    /// Two ticks of the fight. `power`: how hard it hits, against a Veteran's.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, id: i32, e: &Entity, players: &Players, power: f32, tier: u8, balls: &mut std::collections::HashMap<i32, Ball>, rng: &mut Rng, now: u64) -> Option<Ask> {
        let before = self.at;
        self.at = e.location;
        let mock = self.mock;
        let fair = |p: &&Player| (mock && p.game_mode != GameMode::Spectator && p.health > 0.0 || fights(p)) && p.location.dimension == e.location.dimension;
        if now >= self.looked + 10 {
            self.looked = now;
            let all = players.all();
            // Who is after it already, else the nearest it can see.
            let near = |p: &Player| p.location.distance(&e.location);
            let kept = self.target.and_then(|t| all.iter().find(|p| p.id == t)).filter(fair).filter(|p| near(p) < SENSES + 8.0);
            let mut close: Vec<&Player> = all.iter().filter(fair).filter(|p| near(p) < SENSES).collect();
            close.sort_by(|a, b| near(a).total_cmp(&near(b)));
            let found = close.into_iter().find(|p| sight::in_view(p, id, &e.location));
            let whom = match (kept, found) {
                (Some(k), Some(f)) if near(f) + 6.0 < near(k) => Some(f),
                (Some(k), _) => Some(k),
                (None, f) => f,
            };
            let whom = whom.map(|p| p.id);
            if self.walks() && !self.mock && (whom != self.target || server::attack_target(id).is_none()) && whom.is_some() {
                let _ = server::set_attack_target(id, whom);
            }
            self.target = whom;
            if self.mock && self.walks() && !self.climbs {
                self.stroll(id, whom.and_then(|w| all.iter().find(|p| p.id == w)), now);
            }
        }
        let prey = self.target.and_then(|t| players.one(t)).filter(fair);
        let (tall, half) = Weaver::body();
        match &mut self.act {
            Act::Walks => {
                self.climbs = climbs(id, self.climbs, &before, &self.at, half);
                if !self.climbs || (self.at.y - before.y).abs() > 0.02 {
                    self.moved = now;
                }
                if self.climbs {
                    // At the top with nowhere to go: it lets go.
                    if now > self.moved + 24 {
                        self.moved = now;
                        moves::stop(id);
                        self.climbs = false;
                        let _ = server::stop_walking(id);
                        let yaw = (self.at.yaw as f64).to_radians();
                        server::set_velocity(id, Vec3::new(yaw.sin() * 0.5, 0.1, -yaw.cos() * 0.5));
                    }
                    return None;
                }
                let full = e.health / e.max_health.max(1.0);
                if self.broods < BROODS.len() && full < BROODS[self.broods] && server::on_ground(id) {
                    self.broods += 1;
                    think(id, false);
                    play(id, "rear");
                    sound("minecraft:entity.ravager.roar", self.at, 2.5, 0.7);
                    self.act = Act::Stays { until: now + 32 };
                    let n = 2 + tier as usize;
                    let places = (0..n).map(|i| {
                        let a = i as f64 / n as f64 * std::f64::consts::TAU;
                        up(&self.at.offset(a.cos() * 1.6, 0.0, a.sin() * 1.6), 0.4)
                    });
                    return Some(Ask::Young(places.collect()));
                }
                let p = prey?;
                if mock && now % 600 < 240 {
                    return None;
                }
                if now < self.rest || !server::on_ground(id) {
                    return None;
                }
                let d = p.location.distance(&self.at);
                let above = (self.at.y - p.location.y).abs() < 4.0;
                if now >= self.next[CEILING] && d < 18.0 {
                    self.next[CEILING] = now + 60;
                    if let Some(y) = moves::ceiling(&self.at, tall, half, 2.5, 15.0) {
                        self.next[CEILING] = now + 420;
                        self.cuts = 0;
                        self.act = Act::Aloft(Aloft::rise(id, &self.at, y, (tall, half), 0.34));
                        return None;
                    }
                }
                if now >= self.next[LEAP] && (5.0..17.0).contains(&d) && above {
                    self.next[LEAP] = now + 190;
                    think(id, false);
                    server::teleport(id, facing(&self.at, &p.location));
                    play(id, "brace");
                    sound("minecraft:entity.spider.ambient", self.at, 2.0, 0.4);
                    self.act = Act::Braces { until: now + 20, to: p.location };
                    return None;
                }
                if now >= self.next[DRAG] && (9.0..22.0).contains(&d) && sight::in_view(p, id, &self.at) {
                    self.next[DRAG] = now + 260;
                    self.spits(id, p);
                    self.act = Act::Drags { at: now + 12, whom: p.id };
                    return None;
                }
                if now >= self.next[WEBS] && (4.0..20.0).contains(&d) && sight::in_view(p, id, &self.at) {
                    self.next[WEBS] = now + 130;
                    self.spits(id, p);
                    self.act = Act::Webs { at: now + 12 };
                }
            }
            Act::Webs { at } => {
                if now >= *at {
                    if let Some(p) = prey {
                        self.volley(id, p, 2 + tier, tall, balls, rng, now, power);
                    }
                    self.act = Act::Stays { until: now + 12 };
                }
            }
            Act::Drags { at, whom } => {
                if now >= *at {
                    if let Some(p) = prey.filter(|p| p.id == *whom && sight::in_view(p, id, &e.location)) {
                        // The thread, to be seen.
                        let (from, to) = (up(&self.at, tall * 0.7), up(&p.location, 1.0));
                        let n = (from.distance(&to) * 2.0) as i32;
                        for i in 0..n {
                            let f = i as f64 / n as f64;
                            let _ = server::spawn_particle("minecraft:end_rod", from.offset((to.x - from.x) * f, (to.y - from.y) * f, (to.z - from.z) * f), 1, Vec3::new(0.0, 0.0, 0.0), 0.0, None);
                        }
                        sound("minecraft:entity.fishing_bobber.retrieve", p.location, 1.5, 0.5);
                        if !self.mock {
                            let far = flat(&p.location, &self.at).max(1.0);
                            let k = (far * 0.12).min(1.7) / far;
                            server::add_velocity(p.id, Vec3::new((self.at.x - p.location.x) * k, 0.4, (self.at.z - p.location.z) * k));
                        }
                    }
                    self.act = Act::Stays { until: now + 12 };
                }
            }
            Act::Braces { until, to } => {
                ring(to, SLAM, "minecraft:flame");
                if now >= *until {
                    let to = *to;
                    think(id, true);
                    if !self.mock {
                        let _ = server::set_attack_target(id, None);
                    }
                    moves::stop(id);
                    // High enough to clear whoever stands in front.
                    let far = flat(&self.at, &to).max(0.1);
                    let v = (far * 0.092).min(1.5);
                    server::set_velocity(id, Vec3::new((to.x - self.at.x) / far * v, 0.85 + (to.y - self.at.y).max(0.0) * 0.09, (to.z - self.at.z) / far * v));
                    sound("minecraft:entity.ravager.roar", self.at, 1.5, 1.4);
                    self.act = Act::Leaps { since: now, to };
                }
            }
            Act::Leaps { since, to } => {
                let since = *since;
                if now % 4 < 2 {
                    ring(to, SLAM, "minecraft:flame");
                }
                if now > since + 4 && server::on_ground(id) || now > since + 80 {
                    play(id, "slam");
                    self.slam(id, players.all(), power);
                    think(id, false);
                    self.act = Act::Stays { until: now + 18 };
                }
            }
            Act::Aloft(a) => {
                let mut at = self.at;
                let was = a.phase;
                let what = a.step(id, &mut at, prey.map(|p| p.location), now);
                if let Phase::Warn { .. } = a.phase {
                    if let Some(y) = moves::ground(&at, 24.0) {
                        ring(&Location { y, ..at }, SLAM, "minecraft:flame");
                    }
                }
                let rains = matches!(was, Phase::Prowl { .. }) && now % 40 < 2;
                self.at = at;
                if let Step::Falls = what {
                    moves::let_go(id);
                    self.act = Act::Falls { since: now, cut: false };
                } else if let (true, Some(p)) = (rains, prey) {
                    self.volley(id, p, 1, 0.0, balls, rng, now, power);
                }
            }
            Act::Falls { since, cut } => {
                let (since, cut) = (*since, *cut);
                if server::on_ground(id) || now > since + 100 {
                    think(id, false);
                    if cut {
                        play(id, "stunned");
                        particles("minecraft:dust_plume", &up(&self.at, 0.3), 60, 2.0, 0.06);
                        sound("minecraft:entity.ravager.stunned", self.at, 2.0, 0.6);
                        self.act = Act::Stays { until: now + STUNNED };
                    } else {
                        play(id, "slam");
                        self.slam(id, players.all(), power * 1.2);
                        self.act = Act::Stays { until: now + 20 };
                    }
                }
            }
            Act::Stays { until } => {
                if now >= *until {
                    let angry = e.health < e.max_health * 0.35;
                    self.free(id, now, if angry { 10 } else { 30 });
                }
            }
        }
        None
    }

    fn spits(&self, id: i32, p: &Player) {
        think(id, false);
        server::teleport(id, facing(&self.at, &p.location));
        play(id, "spit");
        sound("minecraft:entity.llama.spit", self.at, 2.0, 0.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn volley(&self, id: i32, p: &Player, n: u8, high: f64, balls: &mut std::collections::HashMap<i32, Ball>, rng: &mut Rng, now: u64, power: f32) {
        for i in 0..n {
            if let Some(ball) = moves::spit(id, &up(&self.at, high), p, if i == 0 { 0.5 } else { 7.0 }, rng) {
                balls.insert(ball, Ball { by: id, damage: 2.0 * power, what: Spit::Web, mock: self.mock, until: now + 120 });
            }
        }
        sound("minecraft:entity.snowball.throw", self.at, 1.5, 0.5);
    }
}

/// Its young.
pub fn young() -> String {
    format!("{}:{YOUNG}", crate::looks::ID)
}
