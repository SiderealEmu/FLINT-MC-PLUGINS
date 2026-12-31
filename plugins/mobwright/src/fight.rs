//! What mobs do in a fight: each act of the table in `acts`, the rings and lines on the ground that
//! warn of the large ones, and whom they hit.

use crate::acts::Step;
use crate::def::{Mob, full};
use crate::rng::Rng;
use flint_plugin::prelude::*;
use std::rc::Rc;

/// Ticks between two drawings of a ring.
const DRAWN: u64 = 5;
/// Ticks a mob that charges runs on.
const RUNS: u64 = 14;

/// Whom a mob is after.
#[derive(Clone, Debug)]
pub struct Target {
    pub id: i32,
    pub at: Location,
    pub kind: String,
}

impl Target {
    pub fn of(e: &Entity) -> Target {
        Target { id: e.id, at: e.location, kind: e.kind.clone() }
    }
    pub fn player(p: &Player) -> Target {
        Target { id: p.id, at: p.location, kind: "minecraft:player".into() }
    }
}

/// Who acts: a mob, or one that just died (`id` is none then).
#[derive(Clone)]
pub struct Actor {
    pub id: Option<i32>,
    pub at: Location,
    pub mob: Rc<Mob>,
    /// How hard it hits in its phase.
    pub force: f64,
}

/// What a warning shows.
enum Omen {
    Ring { middle: Location, radius: f64 },
    Line { from: Location, to: Location },
}

/// Something that happens later.
enum Soon {
    Act(Step),
    /// What was warned of. The next tick it is drawn.
    Omen(Omen, Step, u64),
    /// It runs that way and hits each once.
    Run { way: Vec3, until: u64, hit: Vec<i32>, step: Step },
}

struct Due {
    at: u64,
    actor: Actor,
    /// Whom it was after when it began.
    target: Option<Target>,
    what: Soon,
}

/// What the plugin has to do for an act, as it knows more of the mob.
pub enum Wish {
    /// Call so many of a kind, to have so many at most.
    Summon { by: i32, mob: String, count: u32, most: usize },
    Shield { of: i32, until: u64, keeps: f64 },
}

#[derive(Default)]
pub struct Fights {
    due: Vec<Due>,
    pub wishes: Vec<Wish>,
}

pub fn up(l: &Location, h: f64) -> Location {
    l.offset(0.0, h, 0.0)
}

pub fn fair(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

pub fn particles(id: &str, at: Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, at, count, Vec3::new(spread, spread * 0.6, spread), speed, None);
}

fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(&full(id), at, volume, pitch, None);
}

fn far(a: &Location, b: &Location) -> f64 {
    if a.dimension == b.dimension { a.distance(b) } else { f64::MAX }
}

/// From one place to another along the ground, one block long.
fn flat(from: &Location, to: &Location) -> Vec3 {
    let (x, z) = (to.x - from.x, to.z - from.z);
    let long = x.hypot(z);
    if long < 0.01 { Vec3::new(0.0, 0.0, 1.0) } else { Vec3::new(x / long, 0.0, z / long) }
}

/// How far a point is from a line between two others.
fn beside(p: &Location, a: &Location, b: &Location) -> f64 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let long = (dx * dx + dy * dy + dz * dz).max(1e-9);
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy + (p.z - a.z) * dz) / long).clamp(0.0, 1.0);
    far(p, &a.offset(dx * t, dy * t, dz * t))
}

/// Whether a mob fits into a block.
fn open(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    id.ends_with("air") || (!id.ends_with("water") && !id.ends_with("lava") && server::get_block_info(block).is_some_and(|i| !i.solid))
}

/// The nearest place to stand in a column, a few blocks up or down.
pub fn footing(l: &Location) -> Option<Location> {
    [0, 1, -1, 2, -2, 3, -3].into_iter().find_map(|dy| {
        let feet = l.block().offset(0, dy, 0);
        let ground = server::get_block_info(&server::get_block(feet.offset(0, -1, 0))).is_some_and(|i| i.solid);
        (ground && open(&server::get_block(feet)) && open(&server::get_block(feet.offset(0, 1, 0)))).then(|| Location { y: feet.y as f64, ..*l })
    })
}

/// Whom an act of this mob may hit within so many blocks. One that is after monsters spares players.
fn near(actor: &Actor, middle: &Location, radius: f64, target: Option<&Target>, players: &[Player]) -> Vec<Target> {
    if actor.mob.foe_of_players() {
        let mut all: Vec<Target> = players.iter().filter(|p| fair(p) && far(&p.location, middle) <= radius).map(Target::player).collect();
        if let Some(t) = target.filter(|t| t.kind != "minecraft:player") {
            all.extend(server::get_entity(t.id).filter(|e| e.health > 0.0 && far(&e.location, middle) <= radius).map(|e| Target::of(&e)));
        }
        return all;
    }
    let Some(t) = target else { return Vec::new() };
    server::entities_near(*middle, radius).iter().filter(|e| e.health > 0.0 && e.kind == t.kind && Some(e.id) != actor.id).map(Target::of).collect()
}

fn hurt(actor: &Actor, who: &Target, amount: f64) {
    if amount > 0.0 {
        server::damage(who.id, (amount * actor.force) as f32, actor.id);
    }
}

fn give(who: i32, effect: &str, seconds: f64, level: f64) {
    server::add_effect(who, &Effect::new(&full(effect), seconds as u32, (level as u8).saturating_sub(1)));
}

fn shoot(actor: &Actor, kind: &str, speed: f32, way: Vec3, damage: Option<f32>) {
    let mut shot = Shot::new(&full(kind), speed).towards(way).no_pickup();
    if let Some(d) = damage {
        shot = shot.damage(d * actor.force as f32);
    }
    if let Some(Err(e)) = actor.id.map(|id| server::shoot(id, &shot)) {
        flint_plugin::warn!("{} cannot shoot {kind}: {e}", actor.mob.id);
    }
}

/// A way turned to the side by so many degrees.
fn turned(way: Vec3, degrees: f64) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec3::new(way.x * c - way.z * s, way.y, way.x * s + way.z * c)
}

impl Omen {
    fn draw(&self, colour: &str) {
        let dust = format!("minecraft:dust{{color:{colour},scale:1.4}}");
        let dot = |at: Location| particles(&dust, at, 1, 0.0, 0.0);
        match self {
            Omen::Ring { middle, radius } => {
                let n = (radius * 5.0).clamp(12.0, 48.0) as u32;
                for i in 0..n {
                    let (s, c) = (i as f64 / n as f64 * std::f64::consts::TAU).sin_cos();
                    dot(middle.offset(c * radius, 0.2, s * radius));
                }
            }
            Omen::Line { from, to } => {
                let n = (far(from, to) * 1.5).clamp(2.0, 48.0) as u32;
                for i in 0..=n {
                    let t = i as f64 / n as f64;
                    dot(from.offset((to.x - from.x) * t, (to.y - from.y) * t, (to.z - from.z) * t));
                }
            }
        }
    }
}

fn colour(act: &str) -> &'static str {
    match act {
        "frost" => "[0.5,0.85,1.0]",
        "lightning" => "[1.0,0.95,0.4]",
        "beam" => "[0.9,0.3,1.0]",
        "flames" | "meteors" => "[1.0,0.5,0.1]",
        _ => "[1.0,0.15,0.1]",
    }
}

impl Fights {
    /// Something is about to happen, so time matters.
    pub fn busy(&self) -> bool {
        !self.due.is_empty()
    }

    /// One that is no more does nothing more, but for what it did in dying.
    pub fn forget(&mut self, id: i32) {
        self.due.retain(|d| d.actor.id != Some(id));
    }

    /// All acts of an ability, one after the other. The first comes in the next tick.
    pub fn begin(&mut self, actor: &Actor, steps: &[Step], target: Option<Target>, now: u64) {
        let mut at = now;
        for s in steps {
            at += (s.after * 20.0) as u64;
            self.due.push(Due { at, actor: actor.clone(), target: target.clone(), what: Soon::Act(s.clone()) });
        }
    }

    /// Does what it is time for.
    pub fn step(&mut self, now: u64, players: &[Player], rng: &mut Rng) {
        for mut d in self.due.extract_if(.., |d| d.at <= now).collect::<Vec<_>>() {
            if let Some(id) = d.actor.id {
                let Some(e) = server::get_entity(id).filter(|e| e.health > 0.0) else { continue };
                d.actor.at = e.location;
            }
            match d.what {
                Soon::Act(step) => {
                    // Where the target is by now.
                    let target = d.target.and_then(|t| server::get_entity(t.id)).filter(|e| e.health > 0.0).map(|e| Target::of(&e));
                    self.act(d.actor, step, target, now, players, rng);
                }
                Soon::Omen(omen, step, until) if now < until => {
                    omen.draw(colour(step.act.id));
                    self.due.push(Due { at: (now + DRAWN).min(until), actor: d.actor, target: d.target, what: Soon::Omen(omen, step, until) });
                }
                Soon::Omen(Omen::Line { from, to }, step, _) if step.act.id == "charge" => {
                    let what = Soon::Run { way: flat(&from, &to), until: now + RUNS, hit: Vec::new(), step };
                    self.due.push(Due { at: now, actor: d.actor, target: d.target, what });
                }
                Soon::Omen(omen, step, _) => strike(&d.actor, &omen, &step, d.target.as_ref(), players),
                Soon::Run { way, until, mut hit, step } => {
                    let Some(id) = d.actor.id else { continue };
                    for t in near(&d.actor, &d.actor.at, 1.6 + d.actor.mob.size * 0.5, d.target.as_ref(), players) {
                        if !hit.contains(&t.id) {
                            hit.push(t.id);
                            hurt(&d.actor, &t, step.num("amount"));
                            server::add_velocity(t.id, Vec3::new(way.x * 0.9, 0.45, way.z * 0.9));
                            sound("entity.player.attack.knockback", t.at, 1.0, 0.7);
                        }
                    }
                    if now < until {
                        let fall = server::velocity(id).map_or(-0.1, |v| v.y.min(0.0));
                        server::set_velocity(id, Vec3::new(way.x * 0.85, fall, way.z * 0.85));
                        particles("minecraft:cloud", up(&d.actor.at, 0.2), 3, 0.3, 0.02);
                        self.due.push(Due { at: now + 2, actor: d.actor, target: d.target, what: Soon::Run { way, until, hit, step } });
                    }
                }
            }
        }
    }

    fn warn(&mut self, actor: Actor, omen: Omen, step: Step, target: Option<Target>, now: u64) {
        let until = now + step.ticks("warn");
        self.due.push(Due { at: now, actor, target, what: Soon::Omen(omen, step, until) });
    }

    fn act(&mut self, a: Actor, s: Step, target: Option<Target>, now: u64, players: &[Player], rng: &mut Rng) {
        let at = a.at;
        let eyes = a.id.and_then(server::eye_location).unwrap_or(up(&at, 1.6));
        let aim = target.as_ref().map(|t| {
            let to = up(&t.at, 1.0);
            let long = far(&eyes, &to).max(0.01);
            Vec3::new((to.x - eyes.x) / long, (to.y - eyes.y) / long, (to.z - eyes.z) / long)
        });
        match s.act.id {
            "leap" => {
                let (Some(id), Some(t)) = (a.id, target) else { return };
                let way = flat(&at, &t.at);
                let power = s.num("power") * (far(&at, &t.at) / 8.0).clamp(0.4, 1.0);
                server::set_velocity(id, Vec3::new(way.x * power, 0.45, way.z * power));
                sound("entity.goat.long_jump", at, 1.0, 0.7);
            }
            "charge" => {
                let Some(t) = target else { return };
                let way = flat(&at, &t.at);
                sound("entity.ravager.step", at, 1.5, 0.6);
                self.warn(a, Omen::Line { from: up(&at, 0.2), to: at.offset(way.x * 10.0, 0.2, way.z * 10.0) }, s, Some(t), now);
            }
            "slam" | "frost" | "flames" => {
                let radius = s.num("radius");
                sound(match s.act.id { "slam" => "entity.warden.sonic_charge", "frost" => "block.powder_snow.step", _ => "item.firecharge.use" }, at, 1.2, 0.7);
                self.warn(a, Omen::Ring { middle: at, radius }, s, target, now);
            }
            "beam" => {
                let Some(way) = aim else { return };
                let long = s.num("length");
                // It ends at the first wall.
                let long = server::raycast(eyes, way, long, RayStops::BLOCKS, None).map_or(long, |h| h.distance);
                sound("block.beacon.power_select", at, 1.2, 1.4);
                self.warn(a, Omen::Line { from: up(&eyes, -0.2), to: eyes.offset(way.x * long, way.y * long, way.z * long) }, s, target, now);
            }
            "lightning" => {
                let mut all = near(&a, &at, 32.0, target.as_ref(), players);
                for _ in 0..s.num("count") as usize {
                    if all.is_empty() {
                        break;
                    }
                    let t = all.swap_remove(rng.below(all.len()));
                    self.warn(a.clone(), Omen::Ring { middle: t.at, radius: 2.0 }, s.clone(), Some(t), now);
                }
            }
            "meteors" => {
                let radius = s.num("radius");
                for n in 0..s.num("count") as usize {
                    // The first is meant for the target, the others come down anywhere.
                    let spot = match target.as_ref().filter(|_| n == 0) {
                        Some(t) => t.at,
                        None => {
                            let (turn, out) = (rng.unit() * std::f64::consts::TAU, rng.unit().sqrt() * radius);
                            at.offset(turn.cos() * out, 0.0, turn.sin() * out)
                        }
                    };
                    let middle = footing(&spot).unwrap_or(spot);
                    self.due.push(Due { at: now + n as u64 * 4, actor: a.clone(), target: target.clone(), what: Soon::Omen(Omen::Ring { middle, radius: 2.5 }, s.clone(), now + n as u64 * 4 + s.ticks("warn")) });
                }
                sound("entity.blaze.shoot", at, 1.5, 0.5);
            }
            "fireball" => {
                let Some(way) = aim else { return };
                let n = s.num("count");
                for i in 0..n as u32 {
                    shoot(&a, s.word("what"), s.num("speed") as f32, turned(way, (i as f64 - (n - 1.0) / 2.0) * 12.0), None);
                }
                sound("entity.blaze.shoot", at, 1.0, 0.9);
            }
            "arrows" => {
                let Some(way) = aim else { return };
                let n = s.num("count");
                let way = Vec3::new(way.x, way.y + 0.04, way.z);
                for i in 0..n as u32 {
                    shoot(&a, "arrow", 1.9, turned(way, (i as f64 - (n - 1.0) / 2.0) * 8.0), Some(s.num("amount") as f32));
                }
                sound("entity.skeleton.shoot", at, 1.2, 0.8);
            }
            "cloud" => {
                let spot = target.as_ref().map_or(at, |t| t.at);
                // Not a thing of the mob's: a cloud hurts its own kind too, but never itself.
                let data = format!(
                    "{{Radius:{:.1}f,Duration:{},WaitTime:20,potion_contents:{{custom_effects:[{{id:\"{}\",amplifier:{}b,duration:60}}]}}}}",
                    s.num("radius"),
                    s.ticks("seconds"),
                    full(s.word("effect")),
                    s.num("level") as i32 - 1
                );
                if let Err(e) = server::spawn_entity("minecraft:area_effect_cloud", spot, Some(&data)) {
                    flint_plugin::warn!("{}: no cloud: {e}", a.mob.id);
                }
                sound("entity.witch.throw", at, 1.0, 0.7);
            }
            "pull" | "push" => {
                let power = s.num("power") * if s.act.id == "pull" { 1.0 } else { -1.0 };
                for t in near(&a, &at, s.num("radius"), target.as_ref(), players) {
                    let way = flat(&t.at, &at);
                    server::add_velocity(t.id, Vec3::new(way.x * power, 0.35, way.z * power));
                    particles("minecraft:gust", up(&t.at, 0.5), 1, 0.0, 0.0);
                }
                sound("entity.breeze.wind_burst", at, 1.2, 0.8);
            }
            "blink" => {
                let (Some(id), Some(t)) = (a.id, target) else { return };
                let way = flat(&at, &t.at);
                let behind = t.at.offset(way.x * 2.0, 0.0, way.z * 2.0);
                let Some(to) = footing(&behind).or_else(|| footing(&t.at)) else { return };
                particles("minecraft:portal", up(&at, 1.0), 40, 0.4, 0.5);
                server::teleport(id, to.facing(t.at.point()));
                particles("minecraft:portal", up(&to, 1.0), 40, 0.4, 0.5);
                sound("entity.enderman.teleport", to, 1.0, 0.8);
            }
            "summon" => {
                let Some(by) = a.id else { return };
                self.wishes.push(Wish::Summon { by, mob: s.word("mob").into(), count: s.num("count") as u32, most: s.num("most") as usize });
                sound("entity.evoker.prepare_summon", at, 1.0, 0.9);
            }
            "heal" => {
                let Some(e) = a.id.and_then(server::get_entity) else { return };
                server::set_health(e.id, (e.health + e.max_health * s.num("percent") as f32 / 100.0).min(e.max_health));
                particles("minecraft:heart", up(&at, 1.6 * a.mob.size), 8, 0.6, 0.0);
                sound("block.beacon.activate", at, 1.0, 1.3);
            }
            "shield" => {
                let Some(of) = a.id else { return };
                self.wishes.push(Wish::Shield { of, until: now + s.ticks("seconds"), keeps: s.num("percent") / 100.0 });
                particles("minecraft:enchant", up(&at, 1.2), 60, 0.7, 0.8);
                sound("item.armor.equip_netherite", at, 1.5, 0.7);
            }
            "rage" => {
                let Some(id) = a.id else { return };
                give(id, "speed", s.num("seconds"), s.num("level"));
                give(id, "strength", s.num("seconds"), s.num("level"));
                particles("minecraft:angry_villager", up(&at, 1.6 * a.mob.size), 10, 0.6, 0.0);
                sound("entity.ravager.roar", at, 1.2, 0.8);
            }
            "effect" => {
                let whom: Vec<i32> = match s.word("who") {
                    "self" => a.id.into_iter().collect(),
                    "near" => near(&a, &at, s.num("radius"), target.as_ref(), players).iter().map(|t| t.id).collect(),
                    _ => target.iter().map(|t| t.id).collect(),
                };
                whom.into_iter().for_each(|id| give(id, s.word("effect"), s.num("seconds"), s.num("level")));
            }
            "say" | "title" => {
                let words = s.word("text").replace("{mob}", &a.mob.name);
                for p in players.iter().filter(|p| far(&p.location, &at) <= s.num("radius")) {
                    match s.act.id {
                        "say" => p.send_message(&format!("{}§r§7: §f{words}", a.mob.name)),
                        _ => server::send_title(p.id, &words, "", 5, 40, 10),
                    }
                }
            }
            "sound" => sound(s.word("sound"), at, s.num("volume") as f32, s.num("pitch") as f32),
            "particles" => particles(&full(s.word("particle")), up(&at, 1.0), s.num("count") as u32, 0.7, 0.05),
            "animation" => {
                if let Some(Err(e)) = a.id.map(|id| server::play_animation(id, s.word("movement"))) {
                    flint_plugin::warn!("{} has no movement: {e}", a.mob.id);
                }
            }
            "command" => {
                let player = target.as_ref().and_then(|t| server::get_player(t.id)).map(|p| p.name).unwrap_or_default();
                let here = format!("{:.2} {:.2} {:.2}", at.x, at.y, at.z);
                let line = s.word("line").replace("{player}", &player).replace("{at}", &here);
                let line = format!("execute in {} positioned {here} run {}", at.dimension.id(), line.trim_start_matches('/'));
                if let Err(e) = server::run_quietly(&line) {
                    flint_plugin::warn!("the command of {} did not work: {e}", a.mob.id);
                }
            }
            other => flint_plugin::warn!("{other} is in the table and nowhere else"),
        }
    }
}

/// What was warned of happens.
fn strike(a: &Actor, omen: &Omen, s: &Step, target: Option<&Target>, players: &[Player]) {
    let amount = s.num("amount");
    match omen {
        Omen::Ring { middle, radius } => {
            let hit = near(a, middle, radius + 0.4, target, players);
            match s.act.id {
                "slam" => {
                    particles("minecraft:explosion", up(middle, 0.3), (radius * 3.0) as u32, radius * 0.4, 0.0);
                    sound("item.mace.smash_ground_heavy", *middle, 1.5, 0.7);
                }
                "frost" => {
                    particles("minecraft:snowflake", up(middle, 0.8), 150, radius * 0.5, 0.15);
                    sound("block.glass.break", *middle, 1.2, 0.6);
                }
                "flames" => {
                    particles("minecraft:flame", up(middle, 0.5), 120, radius * 0.5, 0.05);
                    sound("item.firecharge.use", *middle, 1.4, 0.6);
                }
                "lightning" => server::strike_lightning(*middle, true),
                _ => {
                    particles("minecraft:explosion", up(middle, 0.5), 6, 0.8, 0.0);
                    particles("minecraft:lava", up(middle, 0.5), 12, 0.6, 0.0);
                    sound("entity.generic.explode", *middle, 0.9, 1.1);
                }
            }
            for t in hit {
                hurt(a, &t, amount);
                match s.act.id {
                    "slam" => server::add_velocity(t.id, Vec3::new(0.0, s.num("lift"), 0.0)),
                    "frost" => give(t.id, "slowness", s.num("seconds"), 3.0),
                    "flames" => drop(server::set_on_fire(t.id, s.ticks("seconds") as u32)),
                    _ => {}
                }
            }
        }
        Omen::Line { from, to } => {
            let long = far(from, to);
            let n = (long * 2.0).clamp(2.0, 64.0) as u32;
            for i in 0..=n {
                let t = i as f64 / n as f64;
                particles("minecraft:end_rod", from.offset((to.x - from.x) * t, (to.y - from.y) * t, (to.z - from.z) * t), 1, 0.05, 0.01);
            }
            sound("entity.warden.sonic_boom", *from, 1.2, 1.2);
            let middle = from.offset((to.x - from.x) / 2.0, (to.y - from.y) / 2.0, (to.z - from.z) / 2.0);
            for t in near(a, &middle, long / 2.0 + 3.0, target, players) {
                if beside(&up(&t.at, 1.0), from, to) <= 1.1 {
                    hurt(a, &t, amount);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acts::ACTS;

    #[test]
    fn a_line_hits_who_stands_beside_it() {
        let (a, b) = (Location::new(0.0, 64.0, 0.0), Location::new(10.0, 64.0, 0.0));
        assert!((beside(&Location::new(5.0, 64.0, 1.0), &a, &b) - 1.0).abs() < 1e-9);
        assert!((beside(&Location::new(13.0, 64.0, 4.0), &a, &b) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_fan_opens_to_both_sides() {
        let w = turned(Vec3::new(0.0, 0.2, 1.0), 90.0);
        assert!((w.x + 1.0).abs() < 1e-9 && w.z.abs() < 1e-9 && w.y == 0.2);
    }

    #[test]
    fn every_act_of_the_table_does_something() {
        let me = include_str!("fight.rs");
        for a in ACTS {
            assert!(me.contains(&format!("\"{}\"", a.id)), "{}", a.id);
        }
    }
}
