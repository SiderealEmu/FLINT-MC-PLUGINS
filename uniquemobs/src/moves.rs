//! What the spiders share: finding a ceiling, going up and down on a thread, webs that hold.

use crate::rng::Rng;
use flint_plugin::prelude::*;
use std::cell::OnceCell;

/// The longest thread there is a movement for (`hang1` to `hang16`).
const THREADS: f64 = 16.0;
/// How far from its place on the ceiling one may be to let itself fall.
const ABOVE: f64 = 1.1;
/// Ticks one hangs still, for everybody to see, before it falls.
const WARNING: u64 = 16;
/// How long it goes after somebody along the ceiling, in ticks.
const PROWL: u64 = 160;

/// Up to so many players are asked for one by one; for more, all of them come at once.
const FEW: usize = 8;

/// The players, as one look at the mobs needs them. All of them are a lot to ask for many times a
/// second, and most of the time only those somebody is after matter.
pub struct Players {
    /// Who was asked for one by one, and those of them that are here.
    asked: Vec<i32>,
    some: Vec<Player>,
    all: OnceCell<Vec<Player>>,
}

impl Players {
    /// For a look that is about these, most likely.
    pub fn with(ids: impl IntoIterator<Item = i32>) -> Players {
        let mut asked = Vec::new();
        for id in ids {
            if !asked.contains(&id) {
                asked.push(id);
            }
            if asked.len() > FEW {
                asked.clear();
                break;
            }
        }
        let some = asked.iter().filter_map(|id| server::get_player(*id)).collect();
        Players { asked, some, all: OnceCell::new() }
    }

    pub fn all(&self) -> &[Player] {
        self.all.get_or_init(server::online_players)
    }

    pub fn one(&self, id: i32) -> Option<&Player> {
        let among = if self.asked.contains(&id) { &self.some } else { self.all() };
        among.iter().find(|p| p.id == id)
    }
}

pub fn up(l: &Location, h: f64) -> Location {
    l.offset(0.0, h, 0.0)
}

pub fn fights(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

pub fn particles(id: &str, at: &Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, *at, count, Vec3::new(spread, spread * 0.6, spread), speed, None);
}

pub fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(id, at, volume, pitch, None);
}

/// How far apart two places are along the ground.
pub fn flat(a: &Location, b: &Location) -> f64 {
    if a.dimension == b.dimension { (a.x - b.x).hypot(a.z - b.z) } else { f64::MAX }
}

/// A place turned to look at another, along the ground.
pub fn facing(at: &Location, to: &Location) -> Location {
    let yaw = (-(to.x - at.x)).atan2(to.z - at.z).to_degrees() as f32;
    Location { yaw, pitch: 0.0, ..*at }
}

pub fn play(id: i32, movement: &str) {
    let _ = server::play_animation(id, movement);
}

pub fn stop(id: i32) {
    let _ = server::stop_animation(id);
}

/// Whether a mob moves by itself.
pub fn think(id: i32, thinks: bool) {
    let _ = server::merge_entity_data(id, if thinks { "{NoAI:0b,FallDistance:0.0d}" } else { "{NoAI:1b}" });
}

pub fn solid(block: &str) -> bool {
    !crate::plugin::open(block) && server::get_block_info(block).is_some_and(|i| i.solid)
}

/// How high the ceiling above a mob is that is `tall` and `half` as wide (its underside), if there
/// is room for it all the way and the ceiling is `least` to `most` blocks above its head.
pub fn ceiling(at: &Location, tall: f64, half: f64, least: f64, most: f64) -> Option<f64> {
    let head = up(at, tall);
    let hit = server::raycast(head, Vec3::new(0.0, 1.0, 0.0), most, RayStops::BLOCKS, None)?;
    if hit.distance < least {
        return None;
    }
    let y = hit.y.round();
    if !solid(&server::get_block(Location { y: y + 0.5, ..*at }.block())) {
        return None;
    }
    let side = half * 0.8;
    let free = [(side, 0.0), (-side, 0.0), (0.0, side), (0.0, -side)].into_iter().all(|(x, z)| !solid(&server::get_block(Location { y: y - 0.5, ..at.offset(x, 0.0, z) }.block())));
    free.then_some(y)
}

/// Where the ground is under a place, at most `far` down.
pub fn ground(at: &Location, far: f64) -> Option<f64> {
    server::raycast(*at, Vec3::new(0.0, -1.0, 0.0), far, RayStops::BLOCKS, None).map(|h| h.y)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Up on its thread.
    Rise,
    /// Along the ceiling.
    Prowl { until: u64 },
    /// Hangs above somebody.
    Warn { until: u64 },
}

/// A spider that has left the ground.
#[derive(Clone, Debug)]
pub struct Aloft {
    pub phase: Phase,
    ceil: f64,
    tall: f64,
    half: f64,
    /// Blocks a tick along the ceiling.
    pace: f64,
    thread: u8,
}

pub enum Step {
    Goes,
    /// It let go.
    Falls,
}

impl Aloft {
    /// Off the ground on a thread.
    pub fn rise(id: i32, at: &Location, ceil: f64, (tall, half): (f64, f64), pace: f64) -> Aloft {
        think(id, false);
        sound("minecraft:entity.spider.step", *at, 1.0, 0.6);
        Aloft { phase: Phase::Rise, ceil, tall, half, pace, thread: 0 }
    }

    /// Under the ceiling already, and somebody is below.
    pub fn wake(at: &Location, (tall, half): (f64, f64), pace: f64, now: u64) -> Aloft {
        Aloft { phase: Phase::Prowl { until: now + PROWL }, ceil: at.y + tall, tall, half, pace, thread: 0 }
    }

    /// Two ticks on its way. `goal` is whom it is after.
    pub fn step(&mut self, id: i32, at: &mut Location, goal: Option<Location>, now: u64) -> Step {
        let under = self.ceil - self.tall;
        match self.phase {
            Phase::Rise => {
                at.y = (at.y + 0.7).min(under);
                server::teleport(id, *at);
                if at.y >= under {
                    play(id, "cling");
                    self.phase = Phase::Prowl { until: now + PROWL };
                } else {
                    self.hang(id, at);
                }
                Step::Goes
            }
            Phase::Prowl { until } => {
                let Some(goal) = goal.filter(|g| g.y < self.ceil) else { return Step::Falls };
                let far = flat(at, &goal);
                if far < ABOVE || now >= until {
                    return self.warn(id, at, now);
                }
                let step = (self.pace * 2.0).min(far);
                let next = facing(&at.offset((goal.x - at.x) / far * step, 0.0, (goal.z - at.z) / far * step), &goal);
                // Over the edges of a rough ceiling, a block up or down.
                let ceil = [0.0, 1.0, -1.0].into_iter().map(|d| self.ceil + d).find(|c| {
                    let block = |y: f64| server::get_block(Location { y, ..next }.block());
                    solid(&block(c + 0.5)) && !solid(&block(c - 0.5)) && !solid(&block(c - self.tall))
                });
                let Some(ceil) = ceil else { return self.warn(id, at, now) };
                self.ceil = ceil;
                *at = Location { y: ceil - self.tall, ..next };
                server::teleport(id, *at);
                Step::Goes
            }
            Phase::Warn { until } => {
                // Down a little, for all to see.
                at.y = (at.y - 0.22).max(self.ceil - self.tall - 1.6);
                server::teleport(id, *at);
                self.hang(id, at);
                if now >= until { Step::Falls } else { Step::Goes }
            }
        }
    }

    fn warn(&mut self, id: i32, at: &Location, now: u64) -> Step {
        self.phase = Phase::Warn { until: now + WARNING };
        sound("minecraft:entity.spider.ambient", *at, 1.6, 0.5);
        self.hang(id, at);
        Step::Goes
    }

    /// As much thread as it is away from the ceiling.
    fn hang(&mut self, id: i32, at: &Location) {
        let n = (self.ceil - self.tall - at.y).ceil().clamp(1.0, THREADS) as u8;
        if n != self.thread {
            self.thread = n;
            play(id, &format!("hang{n}"));
        }
    }

    /// Half as wide as the mob.
    pub fn half(&self) -> f64 {
        self.half
    }
}

/// Lets a spider fall from where it hangs.
pub fn let_go(id: i32) {
    stop(id);
    think(id, true);
    server::set_velocity(id, Vec3::new(0.0, -0.6, 0.0));
}

/// Where it will hurt: a ring on the ground.
pub fn ring(at: &Location, reach: f64, id: &str) {
    let n = (reach * 5.0) as u32;
    for i in 0..n {
        let a = i as f64 / n as f64 * std::f64::consts::TAU;
        let _ = server::spawn_particle(id, at.offset(a.cos() * reach, 0.15, a.sin() * reach), 1, Vec3::new(0.0, 0.0, 0.0), 0.0, None);
    }
}

/// Something spat.
#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub by: i32,
    pub damage: f32,
    pub what: crate::creatures::Spit,
    /// Only for show: it hurts nobody.
    pub mock: bool,
    pub until: u64,
}

/// Spits at somebody, a little ahead of them, from its front.
pub fn spit(id: i32, from: &Location, to: &Player, spread: f32, rng: &mut Rng) -> Option<i32> {
    let aim = up(&to.location, 0.9 + rng.unit() * 0.4);
    let (dx, dz) = (aim.x - from.x, aim.z - from.z);
    let far = dx.hypot(dz).max(0.1);
    // It falls 0.03 of a block more with each tick.
    let speed = 1.25;
    let ticks = far / speed;
    let dy = aim.y - from.y + 0.015 * ticks * ticks;
    server::shoot(id, &Shot::new("minecraft:snowball", speed as f32).spread(spread).towards(Vec3::new(dx, dy, dz))).ok()
}

/// A web round somebody's feet: something to see, for as long as it holds.
pub struct Web {
    pub shown: i32,
    pub until: u64,
}

pub fn web(p: &Player, secs: u32) -> Option<Web> {
    p.add_effect("minecraft:slowness", secs, 4);
    sound("minecraft:block.cobweb.place", p.location, 1.2, 0.8);
    let data = "{block_state:{id:\"minecraft:cobweb\"},transformation:{translation:[-0.7f,0f,-0.7f],left_rotation:[0f,0f,0f,1f],scale:[1.4f,1.2f,1.4f],right_rotation:[0f,0f,0f,1f]}}";
    let shown = server::spawn_entity("minecraft:block_display", Location { yaw: 0.0, pitch: 0.0, ..p.location }, Some(data)).ok()?;
    let _ = server::set_saved(shown, false);
    Some(Web { shown, until: server::current_tick() + secs as u64 * 20 })
}
