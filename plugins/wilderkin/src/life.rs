//! What animals do with their day: eat, drink, fish, hunt, fight for the herd, play, feed their young and go
//! home to sleep.
//!
//! A thing one of them is at is a [`Job`]. `mind` (see [`crate::wild`]) lets one begin now and then, near
//! players only, and a timer that runs while there are any takes them on, step by step.

use crate::habits::{self, Beast, Food, Kind};
use crate::homes::{Stuff, stuff};
use crate::species::{Nature, SMALL};
use crate::wild::Wild;
use crate::world::*;
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// Ticks between two steps.
const STEP: u32 = 5;
/// How near a player has to be for a hunt to begin.
const SEEN: f64 = 48.0;
/// Plants that are eaten off, by words in their names, so those of other plugins count too. What is left of each.
const GREENS: &[(&str, &str)] = &[("tall_grass", "minecraft:short_grass"), ("large_fern", "minecraft:fern"), ("short_grass", "minecraft:air"), ("fern", "minecraft:air"), ("dry_grass", "minecraft:air"), ("clover", "minecraft:air"), ("tuft", "minecraft:air"), ("sungrass", "minecraft:air"), ("duskgrass", "minecraft:air"), ("silvergrass", "minecraft:air"), ("endgrass", "minecraft:air")];
/// How long a plant takes to grow back, in ticks.
const GROWS: (u32, u32) = (3_600, 7_200);
/// So many eaten plants are remembered at most.
const EATEN: usize = 400;

/// What an animal remembers of itself.
#[derive(Default)]
pub struct Life {
    /// Until when it has had enough meat.
    pub full: u64,
    /// Until when it does not look for plants, or for water, as there were none.
    bare: u64,
    dry: u64,
    /// When it may fight again.
    calm: u64,
    seen: u64,
}

#[derive(Clone, Debug)]
pub enum What {
    Eat { food: Food, at: BlockPos, bites: u8 },
    /// At the water: to drink, or to catch a fish.
    Drink { at: BlockPos, fish: bool, bites: u8 },
    Hunt { prey: i32, chase: Option<u64>, wins: bool, speed: f64 },
    /// It is hunted.
    Flee { by: i32 },
    /// With what it caught, or what others left. `after`: it waits for that one to go.
    Feast { at: Location, meat: Vec<i32>, after: Option<i32>, bites: u8 },
    /// Who begins it says what both do.
    Duel { with: i32, first: bool, rounds: u8 },
    Play { with: i32, first: bool },
    /// At home, or on the way there.
    Rest { at: Location, there: bool },
    /// Into the hole.
    Hide { at: Location },
    /// It looks for food for its young: and then home with it.
    Feed { nest: Location, found: bool },
}

pub struct Job {
    pub beast: Beast,
    pub what: What,
    /// Since when it is at this part of it.
    since: u64,
    /// Then it gives up.
    until: u64,
}

impl Job {
    pub fn new(beast: Beast, what: What, now: u64, ticks: u64) -> Job {
        Job { beast, what, since: now, until: now + ticks }
    }
}

/// Everything about somebody that a step asks for.
fn there(id: i32) -> Option<Entity> {
    server::get_entity(id).filter(|e| e.health > 0.0)
}

fn mouth(e: &Entity, b: Beast) -> Location {
    let yaw = f64::from(e.location.yaw).to_radians();
    let far = b.width() * 0.5 + 0.35;
    e.location.offset(-yaw.sin() * far, 0.25, yaw.cos() * far)
}

fn crumbs(block: &str, at: Location, n: u32) {
    particles(&format!("minecraft:block{{block_state:\"{}\"}}", id_of(block)), at, n, 0.15, 0.05);
}

fn scraps(item: &str, at: Location) {
    particles(&format!("minecraft:item{{item:\"{item}\"}}"), at, 7, 0.12, 0.06);
}

/// Away from somebody, so far.
fn away(e: &Location, from: &Location, far: f64, turn: f64) -> Location {
    let a = (e.z - from.z).atan2(e.x - from.x) + turn;
    e.offset(a.cos() * far, 0.0, a.sin() * far)
}

/// Turned to a place, standing where it is.
fn face(e: &Entity, to: &Location) {
    let yaw = (to.x - e.location.x).atan2(to.z - e.location.z).to_degrees() as f32 * -1.0;
    e.teleport(Location { yaw, pitch: 0.0, ..e.location });
}

impl Wild {
    /// The timer runs as long as somebody is at something.
    pub fn clock(&mut self) {
        if !self.jobs.is_empty() {
            self.timer.get_or_insert_with(|| server::schedule(STEP, STEP));
        }
    }

    pub fn begin(&mut self, e: &Entity, beast: Beast, what: What, now: u64, ticks: u64) {
        if let Some(w) = self.wits.get_mut(&e.id) {
            w.wake(e);
        }
        self.jobs.insert(e.id, Job::new(beast, what, now, ticks));
        self.clock();
    }

    /// It drops what it was at.
    pub fn stop(&mut self, e: &Entity) {
        if let Some(j) = self.jobs.remove(&e.id) {
            if let Some(w) = self.wits.get_mut(&e.id) {
                w.wake(e);
            }
            e.stop_walking();
            if let What::Hunt { prey, .. } = j.what {
                self.jobs.remove(&prey);
            }
        }
    }

    /// A movement, for those who have some; the others look where they bite.
    fn move_as(&mut self, e: &Entity, what: &str, ticks: u64, at: Location, now: u64) {
        match self.wits.get_mut(&e.id) {
            Some(w) => {
                if w.act.is_none() {
                    face(e, &at);
                }
                w.show(e, what, ticks, now);
            }
            None => {
                e.stop_walking();
                let _ = e.look_at(at);
            }
        }
    }

    // ---- what it begins with

    /// It finds something to do. `all`: who is near.
    pub fn live(&mut self, e: &Entity, b: Beast, far: f64, now: u64, all: &[(Entity, Beast)]) -> bool {
        if self.jobs.contains_key(&e.id) || server::attack_target(e.id).is_some() || !server::passengers(e.id).is_empty() {
            return false;
        }
        let Some(m) = e.mob() else { return false };
        if m.tame || m.lead.is_some() || m.in_love > 0 || m.saddle.is_some() || m.sitting {
            return false;
        }
        let l = self.life.entry(e.id).or_default();
        l.seen = now;
        let (full, bare, dry, calm) = (l.full, l.bare, l.dry, l.calm);
        let home = self.homes.home_of(e.id).map(|l| l.home.clone());
        // It is late.
        if let Some(h) = &home {
            let to = if h.kind == Kind::Reeds { h.heart().offset(0.0, 0.1, 0.0) } else { h.heart() };
            let small = matches!(h.kind, Kind::Burrow | Kind::Lodge);
            if !self.awake(b) && self.rng.chance(0.4) || h.kind == Kind::Nest && self.rng.chance(0.15) {
                let what = if small { What::Hide { at: to } } else { What::Rest { at: to, there: false } };
                let ticks = if self.awake(b) { 500 } else { 4_000 };
                self.begin(e, b, what, now, ticks);
                return true;
            }
            if matches!(h.kind, Kind::Nest | Kind::Reeds) && !m.baby && self.rng.chance(0.35) && server::get_block(h.heart).contains("young=chicks") {
                self.begin(e, b, What::Feed { nest: to, found: false }, now, 700);
                return true;
            }
        }
        if m.baby {
            let mate = all.iter().find(|(o, k)| o.id != e.id && k.id() == b.id() && o.location.distance(&e.location) < 12.0 && !self.jobs.contains_key(&o.id) && o.mob().is_some_and(|m| m.baby || m.owner.is_none()));
            if let Some((o, k)) = mate.filter(|_| self.rng.chance(0.5)) {
                let (o, k) = (o.clone(), *k);
                self.begin(e, b, What::Play { with: o.id, first: true }, now, 240);
                if o.mob().is_some_and(|m| m.baby) {
                    self.begin(&o, k, What::Play { with: e.id, first: false }, now, 240);
                }
                return true;
            }
            return false;
        }
        if self.cfg.hunts && now >= full && far < SEEN && self.hunt(e, b, now, all, None) {
            return true;
        }
        if now >= calm && b.duels().is_some() && self.rng.chance(0.25) {
            let rival = all.iter().find(|(o, k)| o.id != e.id && k.id() == b.id() && o.location.distance(&e.location) < 14.0 && (o.location.y - e.location.y).abs() < 2.0 && !self.jobs.contains_key(&o.id) && self.free(o));
            if let Some((o, _)) = rival {
                let o = o.clone();
                self.duel(e, &o, b, now);
                return true;
            }
        }
        if now >= dry && !b.flies() && self.rng.chance(0.3) || b.fishes() && now >= dry && self.rng.chance(0.5) {
            if let Some(at) = self.water(&e.location) {
                let fish = b.fishes() && self.rng.chance(0.75);
                self.begin(e, b, What::Drink { at, fish, bites: 0 }, now, 600);
                return true;
            }
            self.life.entry(e.id).or_default().dry = now + 2_400;
        }
        if now >= bare && let Some(food) = self.rng.pick(b.foods()).copied() {
            if let Some(at) = self.food(&e.location, b, food) {
                self.begin(e, b, What::Eat { food, at, bites: 0 }, now, 400);
                return true;
            }
            self.life.entry(e.id).or_default().bare = now + 200;
        }
        false
    }

    /// Whether nobody has a claim on it.
    fn free(&self, o: &Entity) -> bool {
        o.health > 0.0 && o.name.is_none() && self.wits.get(&o.id).is_none_or(|w| w.bond.is_none() && w.trust.is_none()) && server::passengers(o.id).is_empty() && o.mob().is_some_and(|m| !m.tame && !m.baby && m.lead.is_none() && m.in_love == 0 && m.saddle.is_none())
    }

    /// A plant, a trunk or good ground nearby: where it puts its nose.
    pub fn food(&mut self, l: &Location, b: Beast, food: Food) -> Option<BlockPos> {
        let at = l.block();
        let (r, up) = match food {
            Food::Browse => (5, 6),
            _ => (5, 3),
        };
        let patch = self.homes.read(at.offset(-r, -2, -r), (2 * r + 1, 2 + up, 2 * r + 1))?;
        let near = |p: &BlockPos| (p.x - at.x).pow(2) + (p.z - at.z).pow(2) + 2 * (p.y - at.y).pow(2);
        let reach = if b.width() > 0.75 { 4 } else { 2 };
        let found: Vec<BlockPos> = match food {
            Food::Graze => patch.all(|b, _| green(b).is_some()).collect(),
            Food::Browse => patch.all(|_, s| s == Stuff::Leaves).filter(|p| p.y - at.y <= reach && p.y > at.y).collect(),
            Food::Berries => patch.all(|b, _| b.contains("berry_bush") && (b.contains("age=2") || b.contains("age=3"))).collect(),
            Food::Bark => patch.all(|_, s| s == Stuff::Log).filter(|p| p.y == at.y + 1 && patch.stuff(p.offset(0, -1, 0)) == Stuff::Log).collect(),
            Food::Dig | Food::Peck => patch.all(|b, s| s == Stuff::Ground && ["grass_block", "dirt", "podzol", "moss", "mud", "sand", "snow_block"].iter().any(|w| b.contains(w))).filter(|p| patch.stuff(p.offset(0, 1, 0)) == Stuff::Air).collect(),
        };
        // One of the nearer ones: not all go to the same.
        let mut found: Vec<BlockPos> = found.into_iter().filter(|p| near(p) > 1).collect();
        found.sort_by_key(near);
        found.truncate(6);
        self.rng.pick(&found).copied()
    }

    /// Water that one can stand beside, nearby.
    pub fn water(&mut self, l: &Location) -> Option<BlockPos> {
        let at = l.block();
        let patch = self.homes.read(at.offset(-10, -3, -10), (21, 6, 21))?;
        let open = |p: BlockPos| matches!(patch.stuff(p), Stuff::Air | Stuff::Plant);
        let bank = |p: BlockPos| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(x, z)| {
            let g = p.offset(*x, 0, *z);
            patch.stuff(g) == Stuff::Ground && open(g.offset(0, 1, 0))
        });
        patch.all(|_, s| s == Stuff::Water).filter(|p| open(p.offset(0, 1, 0)) && bank(*p)).min_by_key(|p| (p.x - at.x).pow(2) + (p.z - at.z).pow(2))
    }

    /// After whom it goes, if there is one. `wins`: how it is to end (for a look test).
    pub fn hunt(&mut self, e: &Entity, b: Beast, now: u64, all: &[(Entity, Beast)], wins: Option<bool>) -> bool {
        let test = wins.is_some();
        if b.prey().is_empty() || !test && self.jobs.values().any(|j| matches!(j.what, What::Hunt { .. })) {
            return false;
        }
        // (A lion has an eye on players by night: that comes first.)
        if self.wits.get(&e.id).is_some_and(|w| w.angry != 0) {
            return false;
        }
        let Some((prey, kind)) = all.iter().filter(|(o, k)| b.prey().contains(&k.id()) && (4.0..26.0).contains(&o.location.distance(&e.location)) && (b.flies() || (o.location.y - e.location.y).abs() < 6.0)).min_by(|a, b| a.0.location.distance(&e.location).total_cmp(&b.0.location.distance(&e.location))) else { return false };
        let theirs = o_brought(prey);
        if !self.free(prey) || !test && theirs || !self.wilds(&prey.location) {
            return false;
        }
        // What the world keeps is not hunted to the last one.
        let kept = !self.guests.contains(&prey.id);
        if !test && kept && (all.iter().filter(|(_, k)| k.id() == kind.id()).count() < 3 || !self.unbuilt(&prey.location)) {
            return false;
        }
        let wins = wins.unwrap_or_else(|| self.rng.chance(0.45));
        let run = |id: i32| server::attribute(id, "minecraft:movement_speed").unwrap_or(0.25).max(0.05);
        let speed = (run(prey.id) * 1.55 * if wins { 1.3 } else { 0.95 } / run(e.id)).clamp(1.2, 3.2);
        let (prey, kind) = (prey.clone(), *kind);
        self.begin(e, b, What::Hunt { prey: prey.id, chase: None, wins, speed }, now, 700);
        // One that looks straight at it runs at once; most have not seen it yet.
        let _ = kind;
        true
    }

    /// Whether nobody owns this land.
    fn wilds(&self, l: &Location) -> bool {
        let b = l.block();
        claims::machine(BlockPos { x: i32::MAX, z: i32::MAX, ..b }, b)
    }

    /// Whether nobody has built around here: a farm is no hunting ground.
    fn unbuilt(&mut self, l: &Location) -> bool {
        let b = l.block();
        let Some(patch) = self.homes.read(b.offset(-8, -2, -8), (17, 5, 17)) else { return false };
        patch.all(|b, s| s == Stuff::Other && ["fence", "wall", "torch", "lantern", "door", "gate", "farmland", "hay", "path", "planks", "chest", "bed"].iter().any(|w| b.contains(w))).next().is_none()
    }

    pub fn duel(&mut self, e: &Entity, o: &Entity, b: Beast, now: u64) {
        for x in [e, o] {
            self.life.entry(x.id).or_default().calm = now + 3_600;
        }
        self.begin(e, b, What::Duel { with: o.id, first: true, rounds: 0 }, now, 600);
        self.begin(o, b, What::Duel { with: e.id, first: false, rounds: 0 }, now, 600);
    }

    // ---- and how it goes on

    /// One step of all that are at something.
    pub fn step(&mut self, now: u64) {
        let all: Vec<i32> = self.jobs.keys().copied().collect();
        for id in all {
            if self.goes_on_by_itself(id, now) {
                continue;
            }
            // (Another one's step may have ended it, or begun something new with it.)
            let Some(mut job) = self.jobs.remove(&id) else { continue };
            let Some(e) = there(id) else { continue };
            let goes = now < job.until && self.on(&e, &mut job, now);
            if goes {
                self.jobs.entry(id).or_insert(job);
            } else if !self.jobs.contains_key(&id) {
                if let Some(w) = self.wits.get_mut(&id).filter(|_| !matches!(job.what, What::Flee { .. })) {
                    w.wake(&e);
                }
                if matches!(job.what, What::Hunt { .. }) {
                    self.life.entry(id).or_default().full = now + 1_200;
                }
            }
        }
        if self.jobs.is_empty()
            && let Some(t) = self.timer.take()
        {
            server::cancel_task(t);
        }
    }

    /// Whether it only eats, drinks or sleeps on as it does, so that this step has nothing to do with it.
    fn goes_on_by_itself(&self, id: i32, now: u64) -> bool {
        // (Who only looks at what it eats is turned to it in every step; the others play a movement.)
        let Some(j) = self.jobs.get(&id).filter(|j| now < j.until) else { return false };
        let Some(w) = self.wits.get(&id) else { return false };
        match j.what {
            What::Eat { bites, .. } => bites > 0 && now < j.since + 20,
            What::Drink { fish, bites, .. } => bites > 0 && now < j.since + if fish { 30 } else { 25 },
            // (It is looked for now and then all the same: it may be gone.)
            What::Rest { there, .. } => there && w.act.is_some() && !(now / u64::from(STEP)).is_multiple_of(4),
            _ => false,
        }
    }

    /// Takes it to a place. Some(true): it is there. None: it can't get there.
    fn goes(&mut self, e: &Entity, job: &mut Job, to: Location, near: f64, speed: f64, now: u64) -> Option<bool> {
        let flat = (to.x - e.location.x).hypot(to.z - e.location.z);
        if flat <= near && (to.y - e.location.y).abs() < 2.6 {
            return Some(true);
        }
        if let Some(w) = self.wits.get_mut(&e.id).filter(|w| w.act.is_some()) {
            w.wake(e);
        }
        if !e.is_walking() {
            if now > job.since + 260 {
                return None;
            }
            e.walk_to(to, speed).ok()?;
        }
        Some(false)
    }

    fn on(&mut self, e: &Entity, job: &mut Job, now: u64) -> bool {
        let b = job.beast;
        let wide = b.width() * 0.5;
        match &mut job.what {
            What::Eat { food, at, bites } => {
                let (food, at, n) = (*food, *at, *bites);
                let to = at.center().offset(0.0, if matches!(food, Food::Dig | Food::Peck) { 0.5 } else { -0.5 }, 0.0);
                if n == 0 {
                    let to = if food == Food::Browse { Location { y: e.location.y, ..to } } else { to };
                    match self.goes(e, job, to, wide + 1.1, 1.0, now) {
                        Some(true) => {}
                        Some(false) => return true,
                        None => return false,
                    }
                } else if now < job.since + 20 {
                    if self.wits.get(&e.id).is_none() {
                        let _ = e.look_at(to);
                    }
                    return true;
                }
                job.since = now;
                if let What::Eat { bites, .. } = &mut job.what {
                    *bites += 1;
                }
                let block = server::get_block(at);
                let (how, sounds) = match food {
                    Food::Bark if b.id().ends_with("bear") => ("stand", "minecraft:block.wood.hit"),
                    Food::Bark => ("graze", "minecraft:block.wood.hit"),
                    Food::Dig => ("dig", "minecraft:block.rooted_dirt.break"),
                    Food::Peck => ("graze", ""),
                    Food::Browse => ("graze", "minecraft:block.azalea_leaves.hit"),
                    _ => ("graze", "minecraft:entity.generic.eat"),
                };
                if n == 0 {
                    let how = if matches!(b, Beast::Ours(s) if s.can(how)) { how } else { "graze" };
                    self.move_as(e, how, 110, to, now);
                } else {
                    // (Bread crumbs off the block itself: leaves, bark, earth.)
                    let from = if food == Food::Browse || food == Food::Bark { at.center() } else { to.offset(0.0, 0.2, 0.0) };
                    crumbs(&block, from, if b.width() > 0.8 { 9 } else { 5 });
                    sound(sounds, e.location, 0.45, 0.9 + self.rng.unit() as f32 * 0.3);
                }
                if n < 4 {
                    return true;
                }
                self.eaten(at, &block, food, now);
                false
            }
            What::Drink { at, fish, bites } => {
                let (at, fish, n) = (*at, *fish, *bites);
                let to = at.center().offset(0.0, 0.4, 0.0);
                if n == 0 {
                    match self.goes(e, job, to, wide + 1.3, 0.9, now) {
                        Some(true) => {}
                        Some(false) => return true,
                        None => {
                            self.life.entry(e.id).or_default().dry = now + 2_400;
                            return false;
                        }
                    }
                } else if now < job.since + if fish { 30 } else { 25 } {
                    if self.wits.get(&e.id).is_none() {
                        let _ = e.look_at(to);
                    }
                    return true;
                }
                job.since = now;
                if let What::Drink { bites, .. } = &mut job.what {
                    *bites += 1;
                }
                if !fish {
                    if n == 0 {
                        self.move_as(e, "graze", 130, to, now);
                    } else {
                        particles("minecraft:splash", to, 6, 0.15, 0.0);
                        sound("minecraft:entity.generic.drink", e.location, 0.4, 0.9 + self.rng.unit() as f32 * 0.2);
                    }
                    if n >= 4 {
                        self.life.entry(e.id).or_default().dry = now + 4_000;
                    }
                    return n < 4;
                }
                match n {
                    // It stands and stares into the water.
                    0 => {
                        let still = if matches!(b, Beast::Ours(s) if s.id == "flamingo" || s.id == "heron") { "idle" } else { "call" };
                        self.move_as(e, still, 200, to, now);
                        true
                    }
                    1 | 2 => {
                        particles("minecraft:fishing", to.offset(0.3, 0.0, -0.2), 4, 0.2, 0.0);
                        true
                    }
                    3 => {
                        if let Some(w) = self.wits.get_mut(&e.id) {
                            w.show(e, "attack", 60, now);
                        }
                        particles("minecraft:splash", to, 40, 0.4, 0.2);
                        sound("minecraft:entity.fishing_bobber.splash", to, 0.5, 1.0);
                        if self.rng.chance(0.7) {
                            let m = mouth(e, b);
                            let data = "{Item:{id:\"minecraft:salmon\",count:1},PickupDelay:32767s,Age:5900s}";
                            if let Ok(id) = server::spawn_entity("minecraft:item", m.offset(0.0, 0.5, 0.0), Some(data)) {
                                let _ = server::set_saved(id, false);
                                server::set_velocity(id, Vec3::new(0.0, 0.2, 0.0));
                                job.what = What::Feast { at: m, meat: vec![id], after: None, bites: 0 };
                            }
                            return true;
                        }
                        // Nothing. It tries again, or not.
                        if self.rng.chance(0.5) {
                            job.what = What::Drink { at, fish: true, bites: 0 };
                            return true;
                        }
                        false
                    }
                    _ => false,
                }
            }
            What::Hunt { prey, chase, wins, speed } => {
                let (prey, wins, speed) = (*prey, *wins, *speed);
                let Some(o) = there(prey).filter(|o| o.location.dimension == e.location.dimension) else { return false };
                let Some(k) = habits::of(&o.kind) else { return false };
                // (Wolves and foxes have a mind of their own about rabbits.)
                if self.wits.get(&e.id).is_none() && e.attack_target().is_some() {
                    let _ = e.set_attack_target(None);
                }
                let far = e.location.distance(&o.location);
                if far > 40.0 {
                    return false;
                }
                let Some(since) = *chase else {
                    // Slowly, from behind. It is seen sooner or later.
                    if far < 7.0 || now > job.since + 160 {
                        *chase = Some(now);
                        if let Some(w) = self.wits.get_mut(&e.id) {
                            sound(w.sp.sounds[0], e.location, 0.9, 1.0);
                        }
                        self.begin(&o, k, What::Flee { by: e.id }, now, 500);
                        self.scatter(&o, k, &e.location, now);
                        for p in server::online_players().iter().filter(|p| p.location.distance(&e.location) < 40.0) {
                            feats::give(p, "wilderkin:hunt");
                        }
                    } else {
                        let _ = e.walk_to(o.location, 0.8);
                    }
                    return true;
                };
                let touch = wide + k.width() * 0.5 + 0.75;
                let flat = (e.location.x - o.location.x).hypot(e.location.z - o.location.z);
                if flat < touch && (e.location.y - o.location.y).abs() < 1.6 && now > since + 15 {
                    if let Some(w) = self.wits.get_mut(&e.id) {
                        w.show(e, "attack", 12, now);
                    }
                    if !wins {
                        // A miss: it was quicker.
                        particles("minecraft:cloud", o.location.offset(0.0, 0.3, 0.0), 5, 0.2, 0.02);
                        job.until = job.until.min(now + 40);
                        return true;
                    }
                    return self.kill(e, job, &o, now);
                }
                if !wins && now > since + 130 || now > since + 320 {
                    // Out of breath.
                    e.stop_walking();
                    self.jobs.remove(&prey);
                    self.life.entry(e.id).or_default().full = now + 1_800;
                    self.begin(e, b, What::Rest { at: e.location, there: true }, now, 140);
                    return false;
                }
                let _ = e.walk_to(o.location, speed * if now > since + 200 { 1.25 } else { 1.0 });
                if (now / u64::from(STEP)) % 3 == 0 {
                    dust(&e.location);
                }
                true
            }
            What::Flee { by } => {
                let Some(h) = there(*by) else { return false };
                let hunted = self.jobs.get(&h.id).is_none_or(|j| matches!(j.what, What::Hunt { .. }));
                let far = h.location.distance(&e.location);
                if !hunted || far > 30.0 {
                    return false;
                }
                if let Some(w) = self.wits.get_mut(&e.id) {
                    w.wake(e);
                    w.busy = now + 60;
                }
                if !e.is_walking() || now >= job.since + 15 {
                    job.since = now;
                    // In hooks, not straight on.
                    let mut turn = (self.rng.unit() - 0.5) * 1.5;
                    for _ in 0..4 {
                        let to = away(&e.location, &h.location, 9.0, turn);
                        let to = surface(to.dimension, to.block().x, to.block().z, false).filter(|l| (l.y - e.location.y).abs() < 5.0);
                        if let Some(to) = to
                            && e.walk_to(to, 1.55).unwrap_or(false)
                        {
                            break;
                        }
                        turn += 1.2;
                    }
                    dust(&e.location);
                }
                true
            }
            What::Feast { at, meat, after, bites } => {
                let (at, n) = (*at, *bites);
                if let Some(boss) = *after {
                    // Everyone in turn.
                    if there(boss).is_some() && self.jobs.get(&boss).is_some_and(|j| matches!(j.what, What::Feast { .. })) {
                        if e.location.distance(&at) > 7.0 && !e.is_walking() {
                            let _ = e.walk_to(away(&at, &e.location, -5.0, 0.4), 0.9);
                        } else {
                            let _ = e.look_at(at);
                        }
                        return true;
                    }
                    *after = None;
                }
                if meat.is_empty() && n == 0 {
                    // (What it dropped is there a moment later.)
                    if now < job.since + 4 {
                        return true;
                    }
                    *meat = items(&at).into_iter().filter(|i| fresh(*i)).collect();
                }
                meat.retain(|id| server::get_entity(*id).is_some_and(|i| i.item.is_some()));
                let first = meat.first().and_then(|id| server::get_entity(*id));
                let Some(item) = first else { return false };
                if n == 0 {
                    let to = item.location;
                    match self.goes(e, job, to, wide + 0.9, 1.0, now) {
                        Some(true) => {}
                        Some(false) => return true,
                        None => return false,
                    }
                } else if now < job.since + 20 {
                    return true;
                }
                job.since = now;
                job.until = job.until.max(now + 100);
                if n == 0 {
                    self.move_as(e, "graze", 160, item.location, now);
                } else {
                    if self.wits.get(&e.id).is_none() {
                        let _ = e.look_at(item.location);
                    }
                    let id = item.item.as_ref().map_or("minecraft:beef", |i| i.id.as_str());
                    scraps(if id.starts_with("minecraft:") { id } else { "minecraft:beef" }, item.location.offset(0.0, 0.2, 0.0));
                    sound("minecraft:entity.generic.eat", e.location, 0.5, 0.8);
                }
                let What::Feast { meat, bites, .. } = &mut job.what else { return false };
                *bites += 1;
                if *bites % 3 == 0 {
                    server::remove_entity(meat.remove(0));
                }
                // Somebody waits for what is left.
                let id = e.id;
                let waits = self.jobs.values().any(|j| matches!(j.what, What::Feast { after: Some(a), .. } if a == id));
                let What::Feast { meat, .. } = &job.what else { return false };
                let done = meat.is_empty() || waits && meat.len() <= 1;
                if done {
                    let next = now + 6_000 + self.rng.below(6_000) as u64;
                    self.life.entry(e.id).or_default().full = next;
                    if waits {
                        let _ = e.walk_to(away(&e.location, &at, 9.0, 0.7), 1.0);
                    }
                }
                !done
            }
            What::Duel { with, first, rounds } => {
                let (with, first, n) = (*with, *first, *rounds);
                let Some(o) = there(with) else { return false };
                if !self.jobs.get(&with).is_none_or(|j| matches!(j.what, What::Duel { .. })) {
                    return false;
                }
                if !first {
                    return true;
                }
                // (They are longer than they are wide.)
                let apart = b.width() * 2.2 + 1.1;
                let far = e.location.distance(&o.location);
                if n == 0 {
                    if far > apart + 1.4 {
                        for (x, y) in [(e, &o), (&o, e)] {
                            if let Some(w) = self.wits.get_mut(&x.id).filter(|w| w.act.is_some()) {
                                w.wake(x);
                            }
                            if !x.is_walking() {
                                // Each to its own side of the middle.
                                let middle = Location { x: (x.location.x + y.location.x) / 2.0, z: (x.location.z + y.location.z) / 2.0, ..x.location };
                                let _ = x.walk_to(away(&middle, &y.location, apart / 2.0, 0.0), 1.0);
                            }
                        }
                        return true;
                    }
                } else if now < job.since + 30 {
                    return true;
                }
                job.since = now;
                let Some(how) = b.duels() else { return false };
                let Beast::Ours(sp) = b else { return false };
                if n >= 4 {
                    // One has had enough.
                    self.jobs.remove(&with);
                    for x in [e, &o] {
                        if let Some(w) = self.wits.get_mut(&x.id) {
                            w.wake(x);
                            w.busy = now + 120;
                        }
                    }
                    let _ = o.walk_to(away(&o.location, &e.location, 12.0, 0.3), 1.5);
                    if let Some(w) = self.wits.get_mut(&e.id) {
                        w.show(e, "call", 40, now);
                        w.busy = now + 60;
                    }
                    sound(sp.call.0, e.location, 1.3, sp.call.1);
                    return false;
                }
                for (x, y) in [(e, &o), (&o, e)] {
                    x.stop_walking();
                    face(x, &y.location);
                    let what = if n == 0 { ["paw", "call"].into_iter().find(|a| sp.can(a)).unwrap_or("call") } else { how };
                    if let Some(w) = self.wits.get_mut(&x.id) {
                        w.show(x, what, 32, now);
                    }
                }
                let middle = Location { x: (e.location.x + o.location.x) / 2.0, y: e.location.y + 0.9, z: (e.location.z + o.location.z) / 2.0, ..e.location };
                if n == 0 {
                    sound(sp.call.0, e.location, 1.2, sp.call.1);
                } else {
                    particles("minecraft:crit", middle, 8, 0.2, 0.15);
                    sound(if how == "box" { "minecraft:entity.player.attack.knockback" } else { "minecraft:entity.goat.ram_impact" }, middle, 0.7, 0.9 + self.rng.unit() as f32 * 0.2);
                    dust(&e.location);
                }
                if let What::Duel { rounds, .. } = &mut job.what {
                    *rounds += 1;
                }
                true
            }
            What::Play { with, first } => {
                let Some(o) = there(*with) else { return false };
                let chases = *first == ((now / 80) % 2 == 0);
                if e.location.distance(&o.location) > 14.0 {
                    return false;
                }
                if let Some(w) = self.wits.get_mut(&e.id).filter(|w| w.act.is_some()) {
                    w.wake(e);
                }
                if chases {
                    let _ = e.walk_to(o.location, 1.3);
                } else if !e.is_walking() || e.location.distance(&o.location) < 2.0 {
                    let turn = (self.rng.unit() - 0.5) * 2.4;
                    let _ = e.walk_to(away(&e.location, &o.location, 5.0, turn), 1.5);
                }
                if server::on_ground(e.id) && self.rng.chance(0.15) {
                    server::add_velocity(e.id, Vec3::new(0.0, 0.32, 0.0));
                }
                true
            }
            What::Rest { at, there } => {
                let at = *at;
                if !*there {
                    let near = if b.flies() { 0.7 } else { 1.3 };
                    match self.goes(e, job, at, near, 1.0, now) {
                        Some(true) => {
                            e.stop_walking();
                            if let What::Rest { there, .. } = &mut job.what {
                                *there = true;
                            }
                            if b.flies() {
                                e.teleport(Location { yaw: e.location.yaw, pitch: 0.0, ..at });
                            }
                        }
                        Some(false) => return true,
                        None => return false,
                    }
                }
                // It sleeps on as long as it is not its time.
                if let Some(w) = self.wits.get_mut(&e.id) {
                    if w.act.is_none() {
                        w.show(e, "rest", 400, now);
                    }
                } else {
                    e.stop_walking();
                }
                true
            }
            What::Hide { at } => {
                let at = *at;
                match self.goes(e, job, at, 1.1, 1.6, now) {
                    Some(true) => {}
                    Some(false) => return true,
                    None => return false,
                }
                let baby = e.mob().is_some_and(|m| m.baby);
                if !self.guests.contains(&e.id) || !self.free(e) && !baby {
                    return false;
                }
                let hush = now + 200 + self.rng.below(200) as u64;
                if let Some(l) = self.homes.home_of(e.id) {
                    l.folk.retain(|f| f.0 != e.id);
                    l.inside.push(baby);
                    l.hush = hush;
                    particles("minecraft:block{block_state:\"minecraft:dirt\"}", at.offset(0.0, 0.3, 0.0), 10, 0.2, 0.05);
                    sound("minecraft:block.rooted_dirt.step", at, 0.8, 1.2);
                    self.homes.of.remove(&e.id);
                    self.guests.remove(&e.id);
                    self.wits.remove(&e.id);
                    e.remove();
                }
                false
            }
            What::Feed { nest, found } => {
                let (nest, found) = (*nest, *found);
                if !found {
                    if now < job.since + 20 {
                        return true;
                    }
                    if !server::on_ground(e.id) || e.location.distance(&nest) < 3.0 {
                        if !e.is_walking() {
                            let (a, r) = (self.rng.unit() * std::f64::consts::TAU, 5.0 + self.rng.unit() * 5.0);
                            let to = nest.offset(a.cos() * r, 0.0, a.sin() * r).block();
                            if let Some(to) = surface(to.dimension, to.x, to.z, false) {
                                let _ = e.walk_to(to, 1.2);
                            }
                        }
                        return now < job.since + 300;
                    }
                    self.move_as(e, "graze", 50, mouth(e, b), now);
                    if let What::Feed { found, .. } = &mut job.what {
                        *found = true;
                    }
                    job.since = now + 50;
                    return true;
                }
                if now < job.since {
                    return true;
                }
                match self.goes(e, job, nest, 1.1, 1.3, now) {
                    Some(true) => {}
                    Some(false) => return true,
                    None => return false,
                }
                // They all shout at once.
                for k in 0..3 {
                    sound("minecraft:entity.parrot.ambient", nest, 0.5, 1.7 + k as f32 * 0.12);
                }
                scraps("minecraft:wheat_seeds", nest.offset(0.0, 0.5, 0.0));
                self.move_as(e, "graze", 50, nest, now);
                job.until = now + 50;
                job.what = What::Rest { at: nest, there: true };
                true
            }
        }
    }

    /// Whether a blow of one animal at another one is not to be: while we have it hunt, the chase decides and not
    /// what the game would have it do.
    pub fn spares(&mut self, prey: i32, by: i32) -> bool {
        self.bites != Some(prey) && self.jobs.get(&by).is_some_and(|j| matches!(j.what, What::Hunt { .. }))
    }

    /// One of the game's own hunters caught something without us: it eats it too.
    pub fn caught(&mut self, prey: &Entity, by: i32, now: u64) {
        if self.bites.take() == Some(prey.id) || self.jobs.contains_key(&by) || habits::of(&prey.kind).is_none() {
            return;
        }
        let Some(e) = there(by) else { return };
        if let Some(b) = habits::of(&e.kind).filter(|b| b.prey().iter().any(|p| *p == prey.kind) && e.mob().is_some_and(|m| !m.tame)) {
            self.begin(&e, b, What::Feast { at: prey.location, meat: Vec::new(), after: None, bites: 0 }, now, 400);
        }
    }

    /// The herd runs when one of them is hunted.
    fn scatter(&mut self, prey: &Entity, k: Beast, from: &Location, now: u64) {
        for o in server::entities_near(prey.location, 14.0).iter().filter(|o| o.kind == prey.kind && o.id != prey.id).take(6) {
            if !self.free(o) && !o.mob().is_some_and(|m| m.baby && m.lead.is_none()) {
                continue;
            }
            self.jobs.remove(&o.id);
            if let Some(w) = self.wits.get_mut(&o.id) {
                w.wake(o);
                w.busy = now + 140;
            }
            let home = self.homes.home_of(o.id).filter(|l| l.home.kind == Kind::Burrow).map(|l| l.home.heart());
            match home {
                Some(at) => self.begin(o, k, What::Hide { at }, now, 300),
                None => {
                    let turn = (self.rng.unit() - 0.5) * 2.0;
                    let _ = o.walk_to(away(&o.location, from, 13.0, turn), 1.6);
                }
            }
        }
    }

    /// It has it.
    fn kill(&mut self, e: &Entity, job: &mut Job, o: &Entity, now: u64) -> bool {
        // (Somebody may have tamed it in the meantime, or taken it home.)
        if !self.free(o) || !self.wilds(&o.location) {
            return false;
        }
        let lying: Vec<i32> = items(&o.location);
        self.jobs.remove(&o.id);
        self.bites = Some(o.id);
        if !server::damage(o.id, o.max_health * 4.0 + 20.0, Some(e.id)) || there(o.id).is_some() {
            return false;
        }
        sound("minecraft:entity.fox.bite", o.location, 1.0, 0.8);
        let mut meat: Vec<i32> = items(&o.location).into_iter().filter(|i| !lying.contains(i)).collect();
        if meat.is_empty() {
            // A mouse leaves nothing behind: it is gone in three bites.
            let data = "{Item:{id:\"minecraft:rabbit\",count:1},PickupDelay:32767s,Age:5600s}";
            if let Ok(id) = server::spawn_entity("minecraft:item", o.location.offset(0.0, 0.2, 0.0), Some(data)) {
                let _ = server::set_saved(id, false);
                meat.push(id);
            }
        }
        job.since = now;
        job.until = now + 500;
        // Others have seen it too.
        for s in server::entities_near(o.location, 26.0) {
            let Some(k) = habits::of(&s.kind).filter(|k| k.scavenges() && s.id != e.id) else { continue };
            if meat.len() > 1 && !self.jobs.contains_key(&s.id) && self.free(&s) {
                self.begin(&s, k, What::Feast { at: o.location, meat: meat.clone(), after: Some(e.id), bites: 0 }, now, 900);
            }
        }
        job.what = What::Feast { at: o.location, meat, after: None, bites: 0 };
        true
    }

    // ---- what is left of the plants

    fn eaten(&mut self, at: BlockPos, block: &str, food: Food, now: u64) {
        if !self.cfg.eat_plants || server::get_block(at) != block || !self.wilds(&at.center()) || server::game_rule("mob_griefing").as_deref() == Some("false") {
            return;
        }
        match food {
            Food::Graze => {
                let Some(left) = green(block) else { return };
                if self.eaten.len() >= EATEN {
                    return;
                }
                // (The upper half of a tall one goes first, and both come back.)
                let low = if block.contains("half=upper") { at.offset(0, -1, 0) } else { at };
                let tall = block.contains("half=");
                let was = server::get_block(low);
                if tall {
                    let _ = server::set_block(low.offset(0, 1, 0), "minecraft:air");
                }
                let _ = server::set_block(low, left);
                let when = now + u64::from(self.rng.between(GROWS.0, GROWS.1));
                self.eaten.push((when, low, was, left));
            }
            Food::Berries => {
                let _ = server::set_block_property(at, "age", "1");
            }
            _ => {}
        }
    }

    /// Grass grows back. `all`: the server goes down.
    pub fn grow(&mut self, now: u64, all: bool) {
        let ready = self.eaten.extract_if(.., |e| all || e.0 <= now).collect::<Vec<_>>();
        for (when, at, was, left) in ready {
            if !server::is_loaded(at) {
                // Somebody will come by again.
                if !all && now < when + 72_000 {
                    self.eaten.push((when.max(now) + 400, at, was, left));
                }
                continue;
            }
            let soil = server::get_block(at.offset(0, -1, 0));
            if id_of(&server::get_block(at)) != left || !server::has_tag(TagKind::Block, id_of(&soil), "minecraft:dirt") && !soil.contains("sand") {
                continue;
            }
            let tall = was.contains("half=lower");
            if tall && !is_air(&server::get_block(at.offset(0, 1, 0))) {
                continue;
            }
            let _ = server::set_block(at, &was);
            if tall {
                let _ = server::set_block(at.offset(0, 1, 0), &was.replace("half=lower", "half=upper"));
            }
        }
    }

    /// Small ones with a hole run into it when somebody comes. True: it does.
    pub fn bolt(&mut self, e: &Entity, b: Beast, now: u64) -> bool {
        let Some(at) = self.homes.home_of(e.id).filter(|l| matches!(l.home.kind, Kind::Burrow | Kind::Lodge)).map(|l| l.home.heart()) else { return false };
        if !matches!(self.jobs.get(&e.id), Some(Job { what: What::Hide { .. }, .. })) {
            self.begin(e, b, What::Hide { at }, now, 300);
        }
        true
    }

    /// Whether it is at something that it does not stop for a player.
    pub fn absorbed(&self, id: i32) -> bool {
        self.jobs.get(&id).is_some_and(|j| matches!(j.what, What::Flee { .. } | What::Hide { .. }))
    }

    pub fn life_sweep(&mut self, now: u64) {
        self.life.retain(|id, l| now < l.seen + 1_200 || server::get_entity(*id).is_some());
    }

    /// Something of the game's, near a player.
    pub fn mind_native(&mut self, e: &Entity, b: Beast, far: f64, sneaks: bool, now: u64, all: &[(Entity, Beast)]) {
        let busy = self.jobs.get(&e.id).map(|j| matches!(j.what, What::Feast { .. } | What::Rest { .. }));
        if far < 4.5 && !sneaks && busy.is_some() && !self.absorbed(e.id) {
            self.stop(e);
            return;
        }
        if b.width() < 0.5 && far < 6.0 && !sneaks && self.bolt(e, b, now) {
            return;
        }
        if busy.is_none() && self.rng.chance(0.05) {
            self.live(e, b, far, now, all);
        }
    }

    /// Whether a shy one of ours has a hole to run to.
    pub fn small_and_shy(b: Beast) -> bool {
        matches!(b, Beast::Ours(s) if s.is(SMALL) && matches!(s.nature, Nature::Shy(_) | Nature::Calm) && !b.flies())
    }
}

/// What is left of a plant that is eaten off. None: it is not for eating.
fn green(block: &str) -> Option<&'static str> {
    if block.contains("seagrass") {
        return None;
    }
    let name = id_of(block).split_once(':')?.1;
    GREENS.iter().find(|g| name.contains(g.0)).map(|g| g.1)
}

/// Dropped things here.
fn items(at: &Location) -> Vec<i32> {
    server::entities_near(*at, 2.5).into_iter().filter(|e| e.kind == "minecraft:item").map(|e| e.id).collect()
}

/// Whether a dropped thing has just come into the world.
fn fresh(id: i32) -> bool {
    let data = server::entity_data(id).unwrap_or_default();
    let age = data.split("Age:").nth(1).map(|a| a.chars().take_while(|c| c.is_ascii_digit()).collect::<String>());
    age.and_then(|a| a.parse::<u32>().ok()).is_some_and(|a| a < 20)
}

fn dust(at: &Location) {
    let under = server::get_block(at.block().offset(0, -1, 0));
    if !is_air(&under) && stuff(&under, false) != Stuff::Water {
        crumbs(&under, at.offset(0.0, 0.1, 0.0), 4);
    }
}

fn o_brought(e: &Entity) -> bool {
    e.data("brought").is_some()
}

/// Everybody's jobs, by who they are.
pub type Jobs = HashMap<i32, Job>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_is_eaten_off_and_nothing_else() {
        assert_eq!(green("minecraft:short_grass"), Some("minecraft:air"));
        assert_eq!(green("minecraft:tall_grass[half=lower]"), Some("minecraft:short_grass"));
        assert_eq!(green("minecraft:large_fern[half=upper]"), Some("minecraft:fern"));
        assert_eq!(green("minecraft:tall_seagrass[half=upper]"), None);
        assert_eq!(green("minecraft:grass_block[snowy=false]"), None);
        assert_eq!(green("minecraft:poppy"), None);
    }

    #[test]
    fn it_runs_away_and_not_towards() {
        let (e, h) = (Location::new(5.0, 64.0, 0.0), Location::new(0.0, 64.0, 0.0));
        for turn in [-0.7, 0.0, 0.7] {
            assert!(away(&e, &h, 9.0, turn).distance(&h) > 11.0);
        }
    }
}
