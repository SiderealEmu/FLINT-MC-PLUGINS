//! What happens once powder burns: bullets and whom they meet, what flies and where it lands, blasts, kegs, powder trails.

use crate::advancements;
use crate::arms::{Gun, Perk};
use crate::ordnance::piece;
use crate::plugin::Powderkeg;
use crate::smoke::Way;
use crate::{own, plugin::Due};
use flint_plugin::prelude::*;

/// Who is to blame.
#[derive(Clone, Debug)]
pub struct Who {
    pub id: i32,
    pub uuid: String,
}

impl Who {
    pub fn of(p: &Player) -> Who {
        Who { id: p.id, uuid: p.uuid.clone() }
    }

    fn here(&self) -> Option<Player> {
        server::get_player(self.id).filter(|p| p.uuid == self.uuid)
    }
}

/// What must not stop a shot: the one who fires and what they sit on, and the ship they are aboard.
#[derive(Clone, Debug, Default)]
pub struct Spare {
    pub entities: Vec<i32>,
    pub hull: Option<i32>,
    /// Fired by the crew of another plugin's ship: how strong, against a player's shot. Such shots break ships, but
    /// nothing of the world.
    pub crew: Option<f32>,
}

impl Spare {
    fn might(&self) -> f32 {
        self.crew.unwrap_or(1.0)
    }
}

/// What stops a shot.
pub enum Stop {
    Nothing,
    Block(RayBlock),
    Hull(StructureHit),
}

pub struct Path {
    /// Whom it met, where, and how far from its start.
    pub met: Vec<(Entity, Location, f64)>,
    pub end: Location,
    pub stop: Stop,
}

pub fn plus(a: Location, d: Vec3, by: f64) -> Location {
    a.offset(d.x * by, d.y * by, d.z * by)
}

fn length(v: Vec3) -> f64 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

fn times(v: Vec3, by: f64) -> Vec3 {
    Vec3::new(v.x * by, v.y * by, v.z * by)
}

/// Whether bullets hurt it. (Dropped items, displays and the like have no health.)
fn alive(e: &Entity) -> bool {
    e.max_health > 0.0 && e.health > 0.0 && e.kind != "minecraft:armor_stand"
}

/// Follows a straight way until something stops it or it has met `through` of the living.
pub fn follow(from: Location, dir: Vec3, range: f64, spare: &Spare, through: usize) -> Path {
    let mut met: Vec<(Entity, Location, f64)> = Vec::new();
    let mut range = range.min(128.0);
    let mut stop = Stop::Nothing;
    if !server::structures().is_empty()
        && let Some(h) = server::raycast_structures(from, dir, range).filter(|h| Some(h.pos.structure) != spare.hull)
    {
        range = h.distance;
        stop = Stop::Hull(h);
    }
    let mut gone = 0.0;
    // (Each entity that does not count is passed in small steps.)
    for _ in 0..48 {
        let Some(hit) = server::raycast(plus(from, dir, gone), dir, range - gone, RayStops::BLOCKS | RayStops::ENTITIES, spare.entities.first().copied()) else { break };
        let far = gone + hit.distance;
        match hit.target {
            RayTarget::Block(b) => {
                return Path { met, end: Location { x: hit.x, y: hit.y, z: hit.z, ..from }, stop: Stop::Block(b) };
            }
            RayTarget::Entity(e) => {
                if alive(&e) && !spare.entities.contains(&e.id) && met.iter().all(|m| m.0.id != e.id) {
                    let at = Location { x: hit.x, y: hit.y, z: hit.z, ..from };
                    met.push((e, at, far));
                    if met.len() >= through {
                        return Path { met, end: at, stop: Stop::Nothing };
                    }
                }
                gone = far + 0.35;
                if gone >= range {
                    break;
                }
            }
        }
    }
    Path { met, end: plus(from, dir, range), stop }
}

/// Bullets that leave together.
pub struct Volley {
    pub bullets: u32,
    pub damage: f32,
    /// How far each strays, in degrees, and how far apart the barrels point.
    pub strays: f64,
    pub fan: f64,
    pub range: f64,
    pub push: f64,
    pub through: usize,
    pub fire: bool,
}

/// What has left a hand or a barrel and is in the air.
pub struct Flyer {
    /// Which of our things it is.
    pub what: &'static str,
    pub at: Location,
    pub v: Vec3,
    pub by: Option<Who>,
    pub spare: Spare,
    pub look: Option<i32>,
    pub age: u32,
    /// Goes off at this age.
    pub fuse: u32,
    /// Goes off where it hits.
    pub bursts: bool,
    pub lies: bool,
    /// Whom it has hit.
    pub hit: Vec<i32>,
    /// How many walls it went through.
    pub walls: u32,
}

impl Flyer {
    pub fn new(what: &'static str, at: Location, v: Vec3, by: Option<Who>, spare: Spare) -> Flyer {
        let (fuse, bursts) = match what {
            "round_shot" => (300, false),
            "shell" | "fire_shot" => (300, true),
            "rocket" => (70, true),
            "fire_pot" => (200, true),
            _ => (crate::arms::HAND_FUSE, false),
        };
        Flyer { what, at, v, by, spare, look: None, age: 0, fuse, bursts, lies: false, hit: Vec::new(), walls: 0 }
    }

    fn model(&self) -> (&'static str, f64) {
        match self.what {
            "round_shot" => ("powderkeg:ball", 1.0),
            "fire_shot" => ("powderkeg:hot_ball", 1.0),
            "shell" => ("powderkeg:bomb", 1.25),
            "rocket" => ("powderkeg:flying_rocket", 0.9),
            "smoke_bomb" => ("powderkeg:smoke_ball", 0.7),
            "fire_pot" => ("powderkeg:pot", 0.7),
            _ => ("powderkeg:bomb", 0.7),
        }
    }

    fn pose(&self) -> ModelPose {
        if self.what != "rocket" {
            return ModelPose::UPRIGHT;
        }
        let l = Location::new(0.0, 0.0, 0.0).facing(self.v);
        ModelPose::new(-l.pitch, l.yaw)
    }
}

fn normal(face: Direction) -> Vec3 {
    let (x, y, z) = face.step();
    Vec3::new(x as f64, y as f64, z as f64)
}

/// Thrown back by a face, with so much of its speed into it and along it.
fn bounced(v: Vec3, face: Direction) -> Vec3 {
    let n = normal(face);
    let into = v.x * n.x + v.y * n.y + v.z * n.z;
    let along = Vec3::new(v.x - n.x * into, v.y - n.y * into, v.z - n.z * into);
    Vec3::new(along.x * 0.62 - n.x * into * 0.36, along.y * 0.62 - n.y * into * 0.36, along.z * 0.62 - n.z * into * 0.36)
}

fn fragile(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    id.starts_with("minecraft:") && (id.contains("glass") || id == "minecraft:decorated_pot" || id == "minecraft:ice")
}

impl Powderkeg {
    /// Bullets hurt somebody. Whether they could.
    fn wounds(&self, e: &Entity, amount: f32, by: Option<&Who>) -> bool {
        // (Rules for fights between players say nothing about mobs that shoot.)
        if e.kind == "minecraft:player" && by.is_some_and(|w| w.id != e.id && w.here().is_some()) && (!self.cfg.players || server::game_rule("pvp").as_deref() == Some("false")) {
            return false;
        }
        let amount = amount * self.cfg.damage;
        if amount <= 0.0 {
            return false;
        }
        let line = format!("damage {} {amount:.2} powderkeg:shot", e.uuid);
        // (Whoever fired may be gone by now.)
        by.is_some_and(|w| server::run_quietly(&format!("{line} by {}", w.uuid)).is_ok()) || server::run_quietly(&line).is_ok()
    }

    /// Lets bullets go. How many were hit, and whether one was hit in the head, and how far off the farthest was.
    pub fn volley(&mut self, from: Location, dir: Vec3, v: &Volley, by: Option<&Who>, spare: &Spare, gun: Option<&Gun>) -> (usize, bool, f64) {
        struct Wound {
            e: Entity,
            amount: f32,
            dir: Vec3,
        }
        let mut all: Vec<Wound> = Vec::new();
        let (mut head, mut farthest) = (false, 0.0_f64);
        let look = Location::new(0.0, 0.0, 0.0).facing(dir);
        let shooter = by.and_then(Who::here);
        for i in 0..v.bullets {
            let apart = (i as f64 - (v.bullets - 1) as f64 / 2.0) * v.fan;
            // (Most go near the middle.)
            let (off, turn) = (v.strays * self.rng.unit().powf(0.7), self.rng.unit() * std::f64::consts::TAU);
            let d = Location { yaw: look.yaw + (apart + off * turn.cos()) as f32, pitch: (look.pitch + (off * turn.sin()) as f32).clamp(-90.0, 90.0), ..look }.direction();
            let path = follow(from, d, v.range, spare, v.through);
            for (e, at, far) in &path.met {
                let mut amount = v.damage * gun.map_or_else(|| (1.2 - far / v.range).clamp(0.3, 1.0) as f32, |g| g.left(*far));
                let eyes = server::eye_location(e.id).map_or(f64::MAX, |l| l.y);
                if at.y > eyes - 0.28 {
                    amount *= 1.4;
                    head = true;
                }
                farthest = farthest.max(*far);
                match all.iter_mut().find(|w| w.e.id == e.id) {
                    Some(w) => w.amount += amount,
                    None => all.push(Wound { e: e.clone(), amount, dir: d }),
                }
            }
            self.trace(from, d, &path, if v.bullets > 1 { 3 } else { 9 });
            match &path.stop {
                Stop::Block(b) => {
                    if spare.crew.is_some() {
                        // (A stray bullet of theirs sets off no keg on land.)
                    } else if fragile(&b.block) && self.cfg.break_blocks {
                        if let Some(p) = &shooter {
                            let _ = server::break_block_as(p.id, b.pos);
                        }
                    } else {
                        self.light(b.pos, by.cloned(), 1, 1);
                    }
                }
                Stop::Hull(_) | Stop::Nothing => {}
            }
        }
        for w in &all {
            if self.wounds(&w.e, w.amount, by) {
                server::add_velocity(w.e.id, Vec3::new(w.dir.x * v.push, 0.12 * v.push, w.dir.z * v.push));
                if v.fire && self.cfg.fire {
                    server::set_on_fire(w.e.id, 100);
                }
            }
        }
        if let Some(p) = shooter.filter(|_| !all.is_empty()) {
            server::play_sound("minecraft:entity.arrow.hit_player", p.location, 0.35, if head { 1.5 } else { 0.9 }, Some(p.id));
        }
        (all.len(), head, farthest)
    }

    /// What one sees and hears of a bullet on its way.
    fn trace(&self, from: Location, d: Vec3, path: &Path, marks: u32) {
        let far = from.distance(&path.end);
        for i in 0..marks {
            let at = 2.0 + i as f64 * 2.6;
            if at < far {
                let _ = server::spawn_particle("powderkeg:wisp", plus(from, d, at).offset(0.0, -0.12, 0.0), 1, Vec3::new(0.0, 0.0, 0.0), 0.0, None);
            }
        }
        if !matches!(path.stop, Stop::Nothing) || !path.met.is_empty() {
            let _ = server::spawn_particle("powderkeg:wisp", path.end, 5, Vec3::new(0.12, 0.12, 0.12), 0.02, None);
            server::play_sound("powderkeg:hit", path.end, 0.8, 1.0, None);
        }
        // Those it goes past hear it.
        if marks > 3 {
            for p in server::online_players() {
                let l = p.location.offset(0.0, 1.5, 0.0);
                if l.dimension != from.dimension {
                    continue;
                }
                let t = (l.x - from.x) * d.x + (l.y - from.y) * d.y + (l.z - from.z) * d.z;
                let near = plus(from, d, t);
                if t > 6.0 && t < far && near.distance(&l) < 3.0 {
                    server::play_sound("powderkeg:whizz", near, 1.0, 1.0, Some(p.id));
                }
            }
        }
    }

    /// Flash, sparks and smoke at a muzzle.
    pub fn muzzle(&mut self, at: Location, dir: Vec3, smoke: u32, big: bool) {
        let n = (smoke as f64 * self.cfg.smoke).round() as u32;
        let (size, far) = if big { (0.95, 5.0) } else { (0.34, 1.9) };
        self.smoke.shot(self.now, at, dir, n, size, far, &mut self.rng);
        let much = if big { 3 } else { 1 };
        let _ = server::spawn_particle("powderkeg:flash", plus(at, dir, 0.15), much, Vec3::new(0.05, 0.05, 0.05), 0.0, None);
        let _ = server::spawn_particle("powderkeg:spark", plus(at, dir, 0.3), 8 * much, Vec3::new(0.12, 0.12, 0.12), 0.16, None);
        self.wake();
    }

    /// The view of those near shakes.
    pub fn shakes(&self, at: &Location, reach: f64, strength: f32) {
        if !self.cfg.shake {
            return;
        }
        for p in server::online_players() {
            let far = p.location.distance(at);
            if far < reach {
                p.shake_camera(strength * (1.0 - far / reach) as f32, 7);
            }
        }
    }

    /// Something bursts.
    pub fn blast(&mut self, at: Location, power: f32, fire: bool, breaks: bool, by: Option<&Who>, row: u32) {
        // Whoever dies of it is theirs who fired: the game remembers who hurt somebody last.
        if let Some(w) = by {
            for e in server::entities_near(at, power as f64 * 1.7) {
                if alive(&e) && e.id != w.id {
                    self.wounds(&e, 1.0, by);
                }
            }
        }
        let may = claims::blast(at, power, by.map(|w| w.uuid.as_str()));
        server::explode(at, power, fire && may && self.cfg.fire, breaks && may && self.cfg.break_blocks);
        let n = ((3.0 + power * 3.0) as f64 * self.cfg.smoke) as u32;
        self.smoke.burst(self.now, at, n, 0.5 + power as f64 * 0.17, power as f64 * 0.8, &mut self.rng);
        self.shakes(&at, power as f64 * 6.0, 0.25 * power);
        self.chain(at, power, by.cloned(), row);
        self.wake();
    }

    /// Kegs beside a blast go off too, one after the other.
    pub fn chain(&mut self, at: Location, power: f32, by: Option<Who>, row: u32) {
        let r = (power * 1.15).ceil().min(9.0) as i32;
        let (from, to) = (at.block().offset(-r, -r, -r), at.block().offset(r, r, r));
        let Ok(area) = server::read_blocks(from, to) else { return };
        if !area.count().iter().any(|(b, _)| own(b).is_some_and(|n| n.starts_with("powder_"))) {
            return;
        }
        for i in 0..area.len() {
            let [x, y, z] = area.position(i);
            if own(area.get(x, y, z)).is_some_and(|n| n.starts_with("powder_")) {
                let pos = from.offset(x as i32, y as i32, z as i32);
                let far = pos.center().distance(&at);
                if far <= power as f64 * 1.15 {
                    self.light(pos, by.clone(), 2 + (far * 1.5) as u64, row + 1);
                }
            }
        }
    }

    /// Sets a light to what is at a place: a keg, a powder trail, TNT, a gun. It goes off after so many ticks.
    pub fn light(&mut self, pos: BlockPos, by: Option<Who>, after: u64, row: u32) -> bool {
        if !server::is_loaded(pos) {
            return false;
        }
        let block = server::get_block(pos);
        let due = match own(&block) {
            Some("powder_keg") => Due::Keg { pos, by, row },
            Some("powder_trail") => Due::Trail { pos, by, row },
            Some(_) if piece(&block).is_some() => Due::Fires { pos, by },
            _ if block.starts_with("minecraft:tnt[") || block == "minecraft:tnt" => Due::Tnt { pos },
            _ => return false,
        };
        if !self.lit.insert(pos) {
            return true;
        }
        if matches!(due, Due::Keg { .. }) && after > 6 {
            server::play_sound("powderkeg:fuse", pos.center(), 1.0, 1.2, None);
        }
        let _ = server::spawn_particle("powderkeg:spark", pos.center().offset(0.0, 0.3, 0.0), 6, Vec3::new(0.15, 0.1, 0.15), 0.05, None);
        self.due.push((self.now + after, due));
        self.wake();
        true
    }

    pub fn keg_goes(&mut self, pos: BlockPos, by: Option<Who>, row: u32) {
        self.lit.remove(&pos);
        if own(&server::get_block(pos)) != Some("powder_keg") || server::set_block(pos, "minecraft:air").is_err() {
            return;
        }
        if row >= 5
            && let Some(p) = by.as_ref().and_then(Who::here)
        {
            advancements::give(&p, "chain");
        }
        self.blast(pos.center(), 5.2, true, true, by.as_ref(), row);
    }

    pub fn trail_burns(&mut self, pos: BlockPos, by: Option<Who>, row: u32) {
        self.lit.remove(&pos);
        if own(&server::get_block(pos)) != Some("powder_trail") || server::set_block(pos, "minecraft:air").is_err() {
            return;
        }
        let at = pos.center().offset(0.0, -0.35, 0.0);
        let _ = server::spawn_particle("powderkeg:spark", at, 5, Vec3::new(0.2, 0.05, 0.2), 0.06, None);
        let _ = server::spawn_particle("minecraft:flame", at, 2, Vec3::new(0.15, 0.02, 0.15), 0.01, None);
        if self.rng.chance(0.3) {
            self.smoke.lump(self.now, at, Way { to: Vec3::new(0.0, 0.8, 0.0), size: 0.25, hangs: 10, dark: true }, &mut self.rng);
        }
        if (pos.x + pos.z).rem_euclid(5) == 0 {
            server::play_sound("powderkeg:fuse", at, 0.8, 1.1, None);
        }
        for (x, y, z) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0), (1, 1, 0), (-1, 1, 0), (0, 1, 1), (0, 1, -1), (1, -1, 0), (-1, -1, 0), (0, -1, 1), (0, -1, -1)] {
            self.light(pos.offset(x, y, z), by.clone(), 3, row);
        }
    }

    // ---------- what flies ----------

    pub fn fling(&mut self, mut f: Flyer) {
        let (model, size) = f.model();
        let at = Location { yaw: 0.0, pitch: 0.0, ..f.at };
        match server::spawn_model(model, at, f.pose()) {
            Ok(id) => {
                let _ = server::set_saved(id, false);
                let _ = server::merge_entity_data(id, &format!("{{teleport_duration:2,view_range:4f,transformation:{{scale:[{size}f,{size}f,{size}f]}}}}"));
                f.look = Some(id);
            }
            Err(e) => flint_plugin::warn!("{model} is not to be seen: {e}"),
        }
        self.flying.push(f);
        self.wake();
    }

    pub fn fly(&mut self) {
        for mut f in std::mem::take(&mut self.flying) {
            if self.flies_on(&mut f) {
                self.flying.push(f);
            } else if let Some(id) = f.look {
                server::remove_entity(id);
            }
        }
    }

    /// One tick of it. False: it is over.
    fn flies_on(&mut self, f: &mut Flyer) -> bool {
        f.age += 1;
        if f.age >= f.fuse {
            self.lands(f, None);
            return false;
        }
        if !server::is_loaded(f.at.block()) {
            return false;
        }
        if f.fuse <= crate::arms::HAND_FUSE && f.what != "rocket" && f.age.is_multiple_of(3) {
            let _ = server::spawn_particle("powderkeg:spark", f.at.offset(0.0, 0.25, 0.0), 1, Vec3::new(0.03, 0.03, 0.03), 0.02, None);
        }
        if f.lies {
            return true;
        }
        match f.what {
            "rocket" => {
                // It gets faster for as long as it burns, and never flies quite straight.
                let burns = f.age < 24;
                let speed = length(f.v);
                let faster = if burns && speed < 2.0 { 1.0 + 0.16 / speed.max(0.2) } else { 1.0 };
                let mut off = || (self.rng.unit() - 0.5) * 0.09;
                f.v = Vec3::new(f.v.x * faster + off(), f.v.y * faster + off() - if burns { 0.004 } else { 0.03 }, f.v.z * faster + off());
                if f.age.is_multiple_of(2) {
                    let back = f.at;
                    self.smoke.lump(self.now, back, Way { to: Vec3::new(0.0, 0.25, 0.0), size: 0.36, hangs: 12, dark: f.age % 4 == 0 }, &mut self.rng);
                    let _ = server::spawn_particle("powderkeg:spark", back, 3, Vec3::new(0.05, 0.05, 0.05), 0.04, None);
                }
            }
            "fire_shot" | "fire_pot" => {
                let _ = server::spawn_particle("minecraft:flame", f.at, 2, Vec3::new(0.08, 0.08, 0.08), 0.01, None);
            }
            _ => {}
        }
        let speed = length(f.v);
        if speed < 1e-3 {
            f.v.y = -0.05;
            return true;
        }
        let dir = times(f.v, 1.0 / speed);
        let ball = f.what == "round_shot";
        let path = follow(f.at, dir, speed, &f.spare, if ball { usize::MAX } else { 1 });
        if let Some(over) = self.meets(f, &path, speed, dir) {
            return !over;
        }
        // It flies on.
        f.at = path.end;
        let wet = server::get_fluid(f.at.block()).is_some_and(|w| w.id.contains("water"));
        if wet {
            if f.age > 1 && speed > 1.0 {
                let _ = server::spawn_particle("minecraft:splash", f.at.offset(0.0, 0.4, 0.0), 30, Vec3::new(0.3, 0.1, 0.3), 0.3, None);
                server::play_sound("minecraft:entity.generic.splash", f.at, 1.0, 0.8, None);
            }
            f.v = times(f.v, 0.6);
            if (ball || f.what == "fire_shot") && speed < 0.5 {
                return false;
            }
        }
        if f.what != "rocket" {
            f.v = Vec3::new(f.v.x * 0.995, (f.v.y - 0.045) * 0.995, f.v.z * 0.995);
        }
        self.show(f);
        true
    }

    fn show(&self, f: &Flyer) {
        if let Some(id) = f.look {
            server::teleport(id, Location { yaw: 0.0, pitch: 0.0, ..f.at });
            if f.what == "rocket" && f.age.is_multiple_of(3) {
                let _ = server::pose_model(id, f.pose());
            }
        }
    }

    /// What comes of whom and what it met this tick. None: nothing that stops it. Some(true): it is over.
    fn meets(&mut self, f: &mut Flyer, path: &Path, speed: f64, dir: Vec3) -> Option<bool> {
        if f.what == "round_shot" {
            for (e, ..) in &path.met {
                if !f.hit.contains(&e.id) {
                    f.hit.push(e.id);
                    self.wounds(e, (8.0 * speed) as f32 * f.spare.might(), f.by.as_ref());
                    server::add_velocity(e.id, Vec3::new(dir.x * 0.9, 0.35, dir.z * 0.9));
                    server::play_sound("powderkeg:hit", e.location, 1.0, 0.7, None);
                    f.v = times(f.v, 0.88);
                }
            }
            if f.hit.len() >= 3
                && let Some(p) = f.by.as_ref().and_then(Who::here)
            {
                advancements::give(&p, "row");
            }
            return match &path.stop {
                Stop::Nothing => None,
                Stop::Hull(h) => {
                    self.holes(h, 1.0, f.by.as_ref());
                    self.lands(f, Some(path.end));
                    Some(true)
                }
                Stop::Block(b) => {
                    f.at = path.end;
                    self.lands(f, Some(plus(path.end, dir, 0.25)));
                    f.walls += 1;
                    // What was in its way may be gone. Then it goes on, slower.
                    let open = server::get_block(b.pos);
                    let through = open == "minecraft:air" || open == "minecraft:cave_air";
                    f.v = times(f.v, 0.55);
                    f.at = plus(path.end, dir, -0.05);
                    self.show(f);
                    Some(!(through && f.walls < 4 && speed > 1.2))
                }
            };
        }
        if let Some((e, at, _)) = path.met.first() {
            if f.bursts {
                if f.what != "fire_pot" {
                    self.wounds(e, 7.0 * f.spare.might(), f.by.as_ref());
                }
                self.lands(f, Some(plus(*at, dir, -0.1)));
                return Some(true);
            }
            f.at = plus(*at, dir, -0.2);
            f.v = Vec3::new(-f.v.x * 0.15, 0.05, -f.v.z * 0.15);
            self.show(f);
            return Some(false);
        }
        let face = match &path.stop {
            Stop::Nothing => return None,
            Stop::Block(b) => b.face,
            Stop::Hull(h) => h.face,
        };
        if f.bursts {
            if let (Stop::Hull(h), true) = (&path.stop, f.what != "fire_pot") {
                self.holes(h, if f.what == "shell" { 2.0 } else { 1.4 }, f.by.as_ref());
            }
            self.lands(f, Some(plus(path.end, dir, -0.12)));
            return Some(true);
        }
        let n = normal(face);
        f.v = bounced(f.v, face);
        f.at = plus(path.end, n, 0.14);
        if length(f.v) < 0.12 && face == Direction::Up {
            f.lies = true;
        } else if speed > 0.25 {
            server::play_sound("minecraft:block.metal.hit", f.at, 0.7, 0.7, None);
        }
        self.show(f);
        Some(false)
    }

    /// Tells whoever built a moving hull (Tidewright) that something strong hit it. How many blocks it breaks is theirs
    /// to say: `<structure> <x> <y> <z> <power> <who, by UUID, or ->`, with a round shot's power 1.
    fn holes(&self, h: &StructureHit, power: f64, by: Option<&Who>) {
        if self.cfg.break_blocks {
            let p = h.pos;
            server::publish("powderkeg:hull", &format!("{} {} {} {} {power} {}", p.structure, p.x, p.y, p.z, by.map_or("-", |w| &w.uuid)));
        }
    }

    /// It has got to where it goes off.
    fn lands(&mut self, f: &Flyer, at: Option<Location>) {
        let at = at.unwrap_or(f.at);
        let (by, might, breaks) = (f.by.as_ref(), f.spare.might(), f.spare.crew.is_none());
        match f.what {
            "round_shot" => {
                if f.age < f.fuse {
                    self.blast(at, (0.9 + length(f.v) * 0.45).min(2.4) as f32 * might, false, breaks, by, 1);
                    server::play_sound("powderkeg:crash", at, 1.0, 0.9 + self.rng.unit() as f32 * 0.2, None);
                }
            }
            "shell" => self.blast(at, 3.7 * might, false, breaks, by, 1),
            "fire_shot" => {
                self.blast(at, 2.0 * might, breaks, breaks, by, 1);
                self.burns(at, 3.0);
            }
            "rocket" => self.blast(at, 2.6 * might, false, breaks, by, 1),
            "smoke_bomb" => {
                server::play_sound("minecraft:block.fire.extinguish", at, 1.0, 0.6, None);
                self.clouds.push((at, self.now + 260));
            }
            "fire_pot" => {
                server::play_sound("minecraft:block.glass.break", at, 1.0, 0.7, None);
                self.blast(at, 1.3, true, false, by, 1);
                self.burns(at, 3.5);
            }
            _ => self.blast(at, 2.7 * might, false, breaks, by, 1),
        }
    }

    /// Sets alight who is near.
    fn burns(&self, at: Location, reach: f64) {
        if self.cfg.fire {
            server::entities_near(at, reach).iter().filter(|e| alive(e)).for_each(|e| _ = server::set_on_fire(e.id, 120));
        }
    }

    /// Smoke bombs that have gone off: whoever is in the smoke is lost sight of.
    pub fn drift(&mut self) {
        let now = self.now;
        self.clouds.retain(|c| c.1 > now);
        if !now.is_multiple_of(6) {
            return;
        }
        for (at, until) in self.clouds.clone() {
            // (There is smoke even where it is turned off for guns: it is what this is for.)
            for _ in 0..if until > now + 200 { 5 } else { 2 } {
                let turn = self.rng.unit() * std::f64::consts::TAU;
                let out = 3.6 * self.rng.unit().sqrt();
                let to = Vec3::new(turn.cos() * out, 0.4 + 2.2 * self.rng.unit(), turn.sin() * out);
                let dark = self.rng.chance(0.25);
                self.smoke.lump(now, at, Way { to, size: 1.7, hangs: 46, dark }, &mut self.rng);
            }
            let near = server::entities_near(at, 14.0);
            let hidden: Vec<i32> = near.iter().filter(|e| e.location.distance(&at) < 5.0).map(|e| e.id).collect();
            for e in near.iter().filter(|e| alive(e) && e.kind != "minecraft:player") {
                if server::attack_target(e.id).is_some_and(|t| hidden.contains(&t) || hidden.contains(&e.id)) {
                    let _ = server::set_attack_target(e.id, None);
                }
            }
        }
    }

    /// A loaded hand gun goes off.
    pub fn fires(&mut self, p: &Player, g: &'static Gun, item: &ItemStack, ticks: u32) {
        let eyes = p.eyes();
        let dir = eyes.direction();
        let by = Who::of(p);
        let spare = Spare { entities: [Some(p.id), server::vehicle(p.id)].into_iter().flatten().collect(), hull: None, crew: None };
        // The muzzle is a little to the right of the eyes and below them.
        let side = Location { yaw: eyes.yaw + 90.0, pitch: 0.0, ..eyes }.direction();
        let out = 0.7 + 0.35 * g.size as f64;
        let muzzle = plus(plus(eyes, dir, out), side, 0.24).offset(0.0, -0.16, 0.0);
        server::play_sound(&format!("powderkeg:{}", g.sound), muzzle, 1.0, 0.94 + self.rng.unit() as f32 * 0.12, None);
        self.muzzle(muzzle, dir, g.smoke, false);
        if g.takes == "grenade" {
            let stray = g.strays(ticks);
            let d = Location { yaw: eyes.yaw + ((self.rng.unit() - 0.5) * 2.0 * stray) as f32, pitch: eyes.pitch - 3.0, ..eyes }.direction();
            let mut f = Flyer::new("grenade", plus(eyes, dir, 0.4), times(d, 1.75), Some(by), spare);
            f.bursts = g.perk == Perk::Burst;
            self.fling(f);
        } else {
            let more = 1.0 + 0.12 * item.enchantment("minecraft:power") as f32;
            let v = Volley {
                bullets: g.bullets,
                damage: g.damage * more,
                strays: g.strays(ticks),
                fan: g.fan,
                range: g.range,
                push: g.push + 0.35 * item.enchantment("minecraft:punch") as f64,
                through: if g.perk == Perk::Row { 6 } else { 1 },
                fire: g.perk == Perk::Fire || item.enchantment("minecraft:flame") > 0,
            };
            let (_, head, far) = self.volley(eyes, dir, &v, Some(&by), &spare, Some(g));
            if g.perk == Perk::Fire {
                let _ = server::spawn_particle("minecraft:flame", plus(muzzle, dir, 1.6), 40, Vec3::new(0.5, 0.35, 0.5), 0.05, None);
            }
            if head {
                advancements::give(p, "head");
            }
            if far >= 80.0 {
                advancements::give(p, "far");
            }
        }
        server::add_velocity(p.id, Vec3::new(-dir.x * g.kick, 0.0, -dir.z * g.kick));
        advancements::give(p, "first");
        if g.famous() {
            advancements::famous(p, g.name);
        }
    }

    /// Something lit leaves a hand.
    pub fn throws(&mut self, p: &Player, what: &'static str, held: u32) {
        let eyes = p.eyes();
        let d = Location { pitch: eyes.pitch - 8.0, ..eyes }.direction();
        let spare = Spare { entities: [Some(p.id), server::vehicle(p.id)].into_iter().flatten().collect(), hull: None, crew: None };
        let mut f = Flyer::new(what, plus(eyes, d, 0.5), times(d, 0.95), Some(Who::of(p)), spare);
        if !f.bursts {
            f.fuse = f.fuse.saturating_sub(held).max(4);
        }
        server::play_sound("minecraft:entity.snowball.throw", eyes, 0.8, 0.6, None);
        self.fling(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_bounces_gets_slower() {
        let v = Vec3::new(0.5, -0.8, 0.0);
        let b = bounced(v, Direction::Up);
        assert!(b.y > 0.2 && b.x > 0.0 && length(b) < length(v));
        let b = bounced(Vec3::new(1.0, 0.0, 0.2), Direction::West);
        assert!(b.x < 0.0 && b.z > 0.0);
    }

    #[test]
    fn bullets_break_glass_and_no_stone() {
        assert!(fragile("minecraft:glass_pane[north=true]") && fragile("minecraft:red_stained_glass"));
        assert!(!fragile("minecraft:stone") && !fragile("create:glass_casing"));
    }
}
