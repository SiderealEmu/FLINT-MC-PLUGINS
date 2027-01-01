//! Blows, special moves, rolls and arrows.

use crate::advancements;
use crate::arms::{Arm, Bow, Perk, Special, arm};
use crate::config::Config;
use crate::reach::{Sweep, meets, seen_from};
use crate::rest::Signs;
use crate::rng::Rng;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// What is known of somebody who fights.
#[derive(Default)]
pub struct Fighter {
    /// When their last blow was.
    struck: u64,
    /// The kind of weapon their row of blows is with, how many it has so far, and the tick
    /// after which it begins again.
    row: Option<(usize, u8, u64)>,
    /// Until when their body plays something.
    busy: u64,
    /// The stance they are shown in.
    stance: Option<&'static str>,
    /// When they last pressed to sneak; 0 after a second quick press.
    sneaked: u64,
    /// Nobody can hurt them until then, and they cannot roll again until then.
    safe: u64,
    rested: u64,
    /// The staff turns until then.
    twirls: u64,
}

/// Something that happens a little later.
struct Due {
    at: u64,
    by: i32,
    what: What,
}

enum What {
    /// Everybody around, this far.
    Ring { arm: Arm, far: f64, times: f32, push: f64, lift: f64, heal: f32 },
    /// Everybody in front.
    Front { arm: Arm, sweep: Sweep, times: f32, push: f64 },
    /// Everybody passed on the way, once each, until this tick.
    Path { arm: Arm, until: u64, met: Vec<i32> },
    /// The second blow of an echo.
    Again { arm: Arm, whom: i32, damage: f32 },
    /// Everybody near is pushed away.
    Off { far: f64 },
    /// A part of the trail: which move, and how much of it is drawn.
    Trail { arm: Arm, step: u8, part: u8 },
    /// One more shot of a repeater.
    Shot { bow: Bow, item: ItemStack, hand: Hand, power: f32 },
}

pub struct Fight {
    pub rules: Config,
    pub rng: Rng,
    pub now: u64,
    all: HashMap<i32, Fighter>,
    due: Vec<Due>,
    rests: Signs,
    /// Blows of our own are not looked at again.
    striking: bool,
}

pub fn particles(id: &str, at: Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, at, count, Vec3::new(spread, spread * 0.6, spread), speed, None);
}

pub fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    let _ = server::play_sound(id, at, volume, pitch, None);
}

fn effect(whom: i32, id: &str, ticks: i32, amplifier: u8) {
    let _ = server::add_effect(whom, &Effect { id: format!("minecraft:{id}"), amplifier, duration: ticks, particles: true });
}

/// Mobs a sweeping blow is meant for. Animals, villagers and pets have nothing to fear.
pub fn hostile(e: &Entity) -> bool {
    const FRIENDS: &[&str] = &[
        "player", "villager", "wandering_trader", "iron_golem", "copper_golem", "snow_golem", "armor_stand", "mannequin", "wolf", "cat", "ocelot", "parrot", "horse", "donkey", "mule", "camel",
        "llama", "trader_llama", "allay", "happy_ghast", "strider", "skeleton_horse", "zombie_horse", "mooshroom", "axolotl", "fox", "nautilus", "zombie_nautilus", "bee", "cow", "sheep", "pig",
        "chicken", "goat", "rabbit", "turtle", "panda", "polar_bear", "armadillo", "sniffer", "dolphin", "frog", "tadpole", "squid", "glow_squid", "bat", "cod", "salmon", "pufferfish",
        "tropical_fish",
    ];
    // Townsfolk has people and guards of its own.
    e.health > 0.0 && !e.kind.starts_with("townsfolk:") && !FRIENDS.contains(&e.kind.strip_prefix("minecraft:").unwrap_or(&e.kind))
}

/// How much more an enchanted blade does.
fn sharpness(item: Option<&ItemStack>) -> f32 {
    level(item, "sharpness").map_or(0.0, |l| 0.5 * l as f32 + 0.5)
}

fn level(item: Option<&ItemStack>, id: &str) -> Option<u32> {
    item?.enchantments.iter().find(|e| e.id.strip_prefix("minecraft:").unwrap_or(&e.id) == id).map(|e| e.level as u32)
}

/// A direction along the ground: where somebody looks, turned to the right by some degrees.
fn along(l: &Location, right: f64) -> (f64, f64) {
    let yaw = (l.yaw as f64 + right).to_radians();
    (-yaw.sin(), yaw.cos())
}

fn middle(e: &Entity) -> Location {
    e.location.offset(0.0, 0.9, 0.0)
}

/// No wall between two places.
fn open(from: Location, to: &Location, by: i32) -> bool {
    let (x, y, z) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let away = (x * x + y * y + z * z).sqrt();
    away < 0.6 || server::raycast(from, Vec3::new(x / away, y / away, z / away), away, RayStops::BLOCKS, Some(by)).is_none()
}

fn solid(l: Location) -> bool {
    server::get_block_info(&server::block(l.block())).is_some_and(|i| i.solid)
}

/// The colour of a weapon's trail.
fn colour(arm: &Arm) -> Option<[f32; 3]> {
    Some(match arm.famous.map(|f| f.perk) {
        Some(Perk::Fire) => [1.0, 0.5, 0.1],
        Some(Perk::Frost) => [0.6, 0.9, 1.0],
        Some(Perk::Venom) => [0.5, 0.85, 0.2],
        Some(Perk::Storm) => [0.5, 0.65, 1.0],
        Some(Perk::Void | Perk::Backstab(_)) => [0.55, 0.3, 0.85],
        Some(Perk::Wrath | Perk::Leech(_) | Perk::Execute) => [0.85, 0.12, 0.2],
        Some(Perk::Radiance | Perk::Fortune | Perk::Guard) => [1.0, 0.85, 0.35],
        Some(Perk::Root) => [0.45, 0.65, 0.2],
        Some(Perk::Tremor | Perk::Stun) => [0.75, 0.65, 0.5],
        Some(_) => [0.6, 0.95, 0.9],
        None => return None,
    })
}

/// Whether somebody who begins or ends to sneak has pressed the button just now, and the ticks in
/// which a second press makes a roll. A key is held down, so its end is no press. On a controller
/// or a touch screen one press begins to sneak and the next one ends it; a touch screen wants two
/// taps for each.
fn quick(controls: Controls, sneaking: bool) -> Option<u64> {
    match controls {
        Controls::Keyboard => sneaking.then_some(8),
        Controls::Controller => Some(12),
        Controls::Touch => Some(16),
    }
}

impl Fight {
    pub fn new(rules: Config, rng: Rng) -> Fight {
        Fight { rules, rng, now: server::current_tick(), all: HashMap::new(), due: Vec::new(), rests: Signs::default(), striking: false }
    }

    pub fn gone(&mut self, id: i32) {
        self.all.remove(&id);
        self.due.retain(|d| d.by != id);
        self.rests.end(id);
    }

    fn play(&mut self, id: i32, name: &str) {
        if !self.rules.looks.animations {
            return;
        }
        let ticks = crate::moves::TICKS.iter().find(|t| t.0 == name).map_or(10, |t| t.1);
        let f = self.all.entry(id).or_default();
        // (The next one takes over from its last moments.)
        f.busy = self.now + ticks.saturating_sub(2);
        f.stance = None;
        if let Err(e) = server::play_animation(id, name) {
            log(LogLevel::Debug, &format!("{name} is not played: {e}"));
        }
    }

    fn later(&mut self, by: i32, ticks: u64, what: What) {
        self.due.push(Due { at: self.now + ticks, by, what });
    }

    // ---------- blows ----------

    /// Which blow of a row the next one is: 0, 1 or 2.
    fn step(&self, id: i32, kind: usize) -> u8 {
        match self.all.get(&id).and_then(|f| f.row) {
            Some((k, n, until)) if k == kind && self.now <= until => n % 3,
            _ => 0,
        }
    }

    /// How many times stronger than usual a blow is.
    fn times(&self, p: &Player, arm: &Arm, target: &Entity, step: u8) -> f32 {
        let mut times = if step == 2 && self.rules.blows.combos { 1.35 } else { 1.0 };
        let behind = seen_from(&target.location, &p.location).1.abs() > 115.0;
        match arm.famous.map(|f| f.perk) {
            Some(Perk::Backstab(more)) if behind => times *= more,
            _ if behind && arm.kind.id == "dagger" => times *= 1.6,
            _ => {}
        }
        match arm.famous.map(|f| f.perk) {
            Some(Perk::Wrath) => times *= 1.0 + 0.7 * (1.0 - (p.health / p.max_health.max(1.0)).clamp(0.0, 1.0)),
            Some(Perk::Execute) if target.health < target.max_health * 0.35 => times *= 1.6,
            _ => {}
        }
        times
    }

    /// The game's own hit with one of our weapons is about to count.
    pub fn hits(&mut self, target: &Entity, amount: f32, cause: &str, attacker: Option<i32>) -> DamageOutcome {
        if self.striking {
            return DamageOutcome::Allow;
        }
        let shot = cause == "minecraft:arrow";
        if !shot && cause != "minecraft:player_attack" {
            return DamageOutcome::Allow;
        }
        let Some(p) = attacker.and_then(server::get_player) else { return DamageOutcome::Allow };
        let Some(held) = p.held_item.as_ref().map(|i| i.id.as_str()) else { return DamageOutcome::Allow };
        let times = if shot {
            let last = crate::arms::bow(held).and_then(|b| b.famous).is_some_and(|f| f.perk == Perk::Execute) && target.health < target.max_health * 0.35;
            if last { 1.6 } else { 1.0 }
        } else {
            let Some(a) = arm(held) else { return DamageOutcome::Allow };
            let step = self.step(p.id, a.number);
            self.times(&p, &a, target, step)
        };
        if times == 1.0 { DamageOutcome::Allow } else { DamageOutcome::Change(amount * times) }
    }

    /// Somebody swung one of our weapons.
    pub fn swing(&mut self, p: &Player, a: Arm, swing: &Blow) {
        let step = self.step(p.id, a.number);
        let ready = swing.charge > 0.75;
        let pause = (20.0 / a.kind.speed) as u64;
        self.all.entry(p.id).or_default().struck = self.now;
        // A blow in haste does not count towards the row.
        let next = if ready { step + 1 } else { step };
        self.all.entry(p.id).or_default().row = Some((a.number, next, self.now + pause + 16));
        self.play(p.id, &format!("{}_{}", a.kind.id, step + 1));
        if self.rules.looks.trails && ready {
            for part in 0..3 {
                self.later(p.id, 1 + part as u64, What::Trail { arm: a, step, part });
            }
        }
        let low = 1.25 - a.damage * 0.045;
        sound(if a.kind.sweep.arc > 80.0 { "minecraft:entity.player.attack.sweep" } else { "minecraft:entity.player.attack.strong" }, p.location, 0.5, low + step as f32 * 0.06);
        let eyes = p.eyes();
        let direct = swing.target.as_ref();
        let mut others: Vec<Entity> = Vec::new();
        if self.rules.blows.sweeping {
            others = self.around(p, a.kind.sweep.reach + 1.0).into_iter().filter(|e| direct.is_none_or(|d| d.id != e.id) && meets(&eyes, &e.location, a.kind.sweep) && open(eyes, &middle(e), p.id)).collect();
            others.sort_by(|x, y| seen_from(&eyes, &x.location).0.total_cmp(&seen_from(&eyes, &y.location).0));
        }
        let strength = (0.2 + swing.charge * swing.charge * 0.8) * self.rules.blows.strength * (a.damage + sharpness(p.held_item.as_ref()));
        let mut met = Vec::new();
        for (i, e) in others.iter().enumerate() {
            // Whoever is just out of the hand's reach gets the whole blow.
            let share = if direct.is_none() && i == 0 { 1.0 } else { a.kind.share };
            let damage = strength * share * self.times(p, &a, e, step);
            if self.strike(p, e, damage) {
                self.push(p, e, a.kind.push * swing.charge as f64, 0.12);
                met.push((e.clone(), damage));
            }
        }
        if let Some(d) = direct.filter(|d| d.kind != "minecraft:player" || self.rules.blows.players) {
            met.insert(0, (d.clone(), strength));
        }
        if met.is_empty() || !ready {
            return;
        }
        if direct.is_none() {
            let _ = server::wear_item(p.id, Hand::MainHand, 1);
        }
        self.after(p, &a, step, &met);
    }

    /// Somebody struck the ground or some grass with a weapon. With a monster in front of them
    /// that is a blow at it all the same.
    pub fn grazes(&mut self, p: &Player, a: Arm) {
        let eyes = p.eyes();
        let since = self.now - self.all.get(&p.id).map_or(0, |f| f.struck);
        if !self.rules.blows.sweeping || since < 3 || !self.around(p, a.kind.sweep.reach + 1.0).iter().any(|e| hostile(e) && meets(&eyes, &e.location, a.kind.sweep)) {
            return;
        }
        let charge = (since as f32 * a.kind.speed as f32 / 20.0).min(1.0);
        self.swing(p, a, &Blow { target: None, charge });
    }

    /// Whom somebody could strike this far around.
    fn around(&self, p: &Player, far: f64) -> Vec<Entity> {
        server::entities_near(p.location.offset(0.0, 0.9, 0.0), far + 0.5)
            .into_iter()
            .filter(|e| e.id != p.id)
            .filter(|e| hostile(e) || (self.rules.blows.players && e.is_player() && e.health > 0.0 && server::get_player(e.id).is_some_and(|o| matches!(o.game_mode, GameMode::Survival | GameMode::Adventure))))
            .collect()
    }

    fn strike(&mut self, p: &Player, e: &Entity, damage: f32) -> bool {
        self.striking = true;
        let hurt = damage > 0.0 && server::damage(e.id, damage, Some(p.id), None).unwrap_or(false);
        self.striking = false;
        hurt
    }

    fn push(&self, p: &Player, e: &Entity, hard: f64, up: f64) {
        let (x, z) = (e.location.x - p.location.x, e.location.z - p.location.z);
        let away = x.hypot(z).max(0.1);
        // Who stands firm, as bosses do, stays.
        let firm = server::attribute(e.id, "minecraft:knockback_resistance").unwrap_or(0.0).clamp(0.0, 1.0);
        let hard = hard * (1.0 - firm);
        if hard.abs() > 0.01 {
            let _ = server::add_velocity(e.id, Vec3::new(x / away * hard, up * (1.0 - firm), z / away * hard));
        }
    }

    /// What the weapon does to whom it met besides hurting them.
    fn after(&mut self, p: &Player, a: &Arm, step: u8, met: &[(Entity, f32)]) {
        let third = step == 2 && self.rules.blows.combos;
        if third {
            advancements::give(p, "combo");
        }
        if met.len() >= 5 {
            advancements::give(p, "crowd");
        }
        let perk = a.famous.map(|f| f.perk);
        let first = &met[0].0;
        for (e, damage) in met {
            match perk {
                Some(Perk::Fire) => drop(server::set_on_fire(e.id, 100)),
                Some(Perk::Frost) => {
                    effect(e.id, "slowness", 60, 1);
                    particles("minecraft:snowflake", middle(e), 6, 0.3, 0.02);
                }
                Some(Perk::Venom) => effect(e.id, "poison", 100, 1),
                Some(Perk::Leech(share)) => heal(p, damage * share),
                Some(Perk::Launch) if third => self.push(p, e, 0.1, 0.85),
                Some(Perk::Root) if third => {
                    effect(e.id, "slowness", 50, 6);
                    particles("minecraft:composter", middle(e), 12, 0.4, 0.0);
                }
                Some(Perk::Stun) if third => stun(e, 50),
                _ => {}
            }
            if third && a.kind.id == "flail" && perk != Some(Perk::Stun) {
                stun(e, 24);
            }
        }
        match perk {
            Some(Perk::Swift) => effect(p.id, "speed", 50, 1),
            Some(Perk::Guard) if third => effect(p.id, "resistance", 80, 1),
            Some(Perk::Storm) if third => self.leap(p, first, met),
            Some(Perk::Echo) if self.rng.chance(0.3) => self.later(p.id, 11, What::Again { arm: *a, whom: first.id, damage: met[0].1 * 0.7 }),
            Some(Perk::Void) if third => {
                let to = first.location;
                for e in self.around(p, 7.0) {
                    pull(&e, &to, 0.35);
                }
                particles("minecraft:reverse_portal", middle(first), 40, 0.6, 0.15);
                sound("minecraft:block.respawn_anchor.charge", to, 0.7, 0.6);
            }
            _ => {}
        }
        if third && (a.kind.id == "greathammer" || perk == Some(Perk::Tremor)) {
            let far = if perk == Some(Perk::Tremor) { 5.5 } else { 3.5 };
            self.shock(first.location, far);
            self.ring(p, a, first.location, far, 0.45, 0.35, 0.35, 0.0, &met.iter().map(|m| m.0.id).collect::<Vec<_>>());
        }
    }

    /// Lightning from one to the next.
    fn leap(&mut self, p: &Player, from: &Entity, met: &[(Entity, f32)]) {
        let mut at = middle(from);
        let mut left: Vec<Entity> = server::entities_near(at, 6.0).into_iter().filter(|e| hostile(e) && met.iter().all(|m| m.0.id != e.id)).collect();
        sound("minecraft:entity.lightning_bolt.impact", at, 0.4, 1.6);
        particles("minecraft:electric_spark", at, 12, 0.4, 0.2);
        for _ in 0..4 {
            left.sort_by(|a, b| distance(&b.location, &at).total_cmp(&distance(&a.location, &at)));
            let Some(e) = left.pop() else { break };
            let to = middle(&e);
            let n = (distance(&at, &to) * 2.5) as i32 + 1;
            for i in 0..=n {
                let k = i as f64 / n as f64;
                particles("minecraft:electric_spark", at.offset((to.x - at.x) * k, (to.y - at.y) * k, (to.z - at.z) * k), 1, 0.05, 0.0);
            }
            self.strike(p, &e, 5.0 * self.rules.blows.strength);
            at = to;
        }
    }

    fn shock(&self, at: Location, far: f64) {
        sound("minecraft:item.mace.smash_ground_heavy", at, 0.8, 0.9);
        let ground = server::block(at.offset(0.0, -0.5, 0.0).block());
        let dust = if ground.contains("air") { "minecraft:poof".to_string() } else { format!("minecraft:dust_pillar{{block_state:\"{}\"}}", ground.split('[').next().unwrap_or(&ground)) };
        let n = (far * 5.0) as i32;
        for i in 0..n {
            let a = i as f64 / n as f64 * TAU;
            particles(&dust, at.offset(a.cos() * far * 0.8, 0.1, a.sin() * far * 0.8), 2, 0.2, 0.1);
        }
        particles("minecraft:explosion", at.offset(0.0, 0.3, 0.0), 1, 0.1, 0.0);
    }

    /// Strike everybody around a place, but those named.
    #[allow(clippy::too_many_arguments)]
    fn ring(&mut self, p: &Player, a: &Arm, at: Location, far: f64, times: f32, push: f64, lift: f64, back: f32, but: &[i32]) -> usize {
        let strength = (a.damage + sharpness(p.held_item.as_ref())) * times * self.rules.blows.strength;
        let near = self.around(p, distance(&p.location, &at) + far);
        let mut met = Vec::new();
        for e in near.into_iter().filter(|e| !but.contains(&e.id) && distance(&e.location, &at) <= far + 0.5 && (e.location.y - at.y).abs() < 3.0) {
            if !open(at.offset(0.0, 1.0, 0.0), &middle(&e), p.id) {
                continue;
            }
            if self.strike(p, &e, strength) {
                if push < 0.0 {
                    pull(&e, &p.location, -push);
                } else {
                    self.push(p, &e, push, lift);
                }
                met.push((e, strength));
            }
        }
        let n = met.len();
        if back > 0.0 && n > 0 {
            heal(p, back * n as f32);
        }
        if but.is_empty() && n > 0 {
            // Special moves carry what the weapon does with every blow, but not its third one's.
            self.after(p, a, 0, &met);
        }
        n
    }

    // ---------- special moves ----------

    /// Gives the ticks it rests.
    pub fn special(&mut self, p: &Player, a: Arm) -> u32 {
        let (ahead_x, ahead_z) = along(&p.location, 0.0);
        let id = p.id;
        match a.kind.special {
            Special::Dash => {
                let _ = server::add_velocity(id, Vec3::new(ahead_x * 1.15, 0.18, ahead_z * 1.15));
                let f = self.all.entry(id).or_default();
                f.safe = f.safe.max(self.now + 6);
                self.later(id, 1, What::Path { arm: a, until: self.now + 8, met: Vec::new() });
                sound("minecraft:item.trident.riptide_1", p.location, 0.5, 1.6);
            }
            Special::Whirl(rounds) => {
                for i in 0..rounds as u64 {
                    self.later(id, 4 + i * 10, What::Ring { arm: a, far: a.kind.sweep.reach.max(3.2), times: 0.95, push: 0.35, lift: 0.15, heal: 0.0 });
                }
            }
            Special::Flurry => {
                let sweep = Sweep { reach: a.kind.sweep.reach + 0.5, arc: 50.0 };
                for i in 0..2 {
                    self.later(id, 2 + i * 11, What::Front { arm: a, sweep, times: 1.5, push: if i == 1 { 0.6 } else { 0.0 } });
                }
                let _ = server::add_velocity(id, Vec3::new(ahead_x * 0.35, 0.0, ahead_z * 0.35));
            }
            Special::Slam => {
                let _ = server::add_velocity(id, Vec3::new(ahead_x * 0.35, 0.55, ahead_z * 0.35));
                self.later(id, 13, What::Ring { arm: a, far: 5.0, times: 1.4, push: 0.5, lift: 0.6, heal: 0.0 });
            }
            Special::Thrust => {
                let sweep = Sweep { reach: a.kind.sweep.reach + 2.5, arc: 24.0 };
                let _ = server::add_velocity(id, Vec3::new(ahead_x * 0.6, 0.05, ahead_z * 0.6));
                self.later(id, 5, What::Front { arm: a, sweep, times: 1.7, push: 1.2 });
            }
            Special::Twirl => {
                self.all.entry(id).or_default().twirls = self.now + 22;
                for i in 0..3 {
                    self.later(id, 2 + i * 7, What::Off { far: 4.0 });
                }
            }
            Special::Reap => {
                self.later(id, 6, What::Ring { arm: a, far: 5.5, times: 0.8, push: -0.45, lift: 0.1, heal: 1.0 });
                self.later(id, 17, What::Ring { arm: a, far: 3.5, times: 0.9, push: 0.3, lift: 0.2, heal: 1.0 });
            }
            Special::Yank => {
                let eyes = p.eyes();
                let thin = Sweep { reach: 9.0, arc: 16.0 };
                let whom = self.around(p, 9.0).into_iter().filter(|e| meets(&eyes, &e.location, thin) && open(eyes, &middle(e), id)).min_by(|x, y| seen_from(&eyes, &x.location).0.total_cmp(&seen_from(&eyes, &y.location).0));
                let Some(e) = whom else {
                    p.send_action_bar("§7No target in range.");
                    return 5;
                };
                let strength = (a.damage + sharpness(p.held_item.as_ref())) * self.rules.blows.strength;
                if self.strike(p, &e, strength) {
                    self.after(p, &a, 0, &[(e.clone(), strength)]);
                }
                pull(&e, &p.location, 0.32);
                effect(e.id, "slowness", 30, 2);
                let to = middle(&e);
                for i in 0..12 {
                    let k = i as f64 / 12.0;
                    self.dot(&a, eyes.offset((to.x - eyes.x) * k, (to.y - eyes.y) * k - 0.3 + (k * 9.0).sin() * 0.15, (to.z - eyes.z) * k));
                }
                sound("minecraft:entity.fishing_bobber.retrieve", p.location, 1.0, 0.6);
            }
        }
        self.play(id, &format!("{}_x", a.kind.id));
        sound("minecraft:entity.player.attack.sweep", p.location, 0.8, 0.7);
        if let Some(f) = self.all.get_mut(&id) {
            f.row = None;
        }
        advancements::special(p, a.kind.name);
        a.kind.rest
    }

    // ---------- the roll ----------

    /// Somebody began or ended to sneak. The second press in a moment they roll, where their keys say.
    pub fn sneaks(&mut self, p: &Player, sneaking: bool) {
        let controls = if p.edition == Edition::Bedrock { p.client().map_or(Controls::Keyboard, |c| c.controls) } else { Controls::Keyboard };
        let Some(quick) = quick(controls, sneaking) else { return };
        let now = self.now;
        let f = self.all.entry(p.id).or_default();
        let twice = f.sneaked != 0 && now <= f.sneaked + quick;
        f.sneaked = if twice { 0 } else { now };
        if !twice || !self.rules.roll.enabled || now < f.rested {
            return;
        }
        let Some(keys) = server::held_keys(p.id) else { return };
        let to = |a: bool, b: bool| a as i32 as f64 - b as i32 as f64;
        let (ahead, right) = (to(keys.forward, keys.backward), to(keys.right, keys.left));
        if ahead == 0.0 && right == 0.0 || server::vehicle(p.id).is_some() || p.flight().flying || !matches!(p.game_mode, GameMode::Survival | GameMode::Adventure | GameMode::Creative) {
            return;
        }
        let feet = p.location;
        if !server::on_ground(p.id) || server::block(feet.block()).starts_with("minecraft:water") {
            return;
        }
        let side = right.atan2(ahead).to_degrees();
        let (x, z) = along(&feet, side);
        let hard = self.rules.roll.distance / 5.6;
        let _ = server::add_velocity(p.id, Vec3::new(x * hard, 0.16, z * hard));
        let f = self.all.entry(p.id).or_default();
        f.safe = now + self.rules.roll.safe;
        f.rested = now + 10 + (self.rules.roll.rest * 20.0) as u64;
        if self.rules.looks.roll_bar {
            self.rests.begin(p, now, f.rested);
        }
        let name = if side.abs() < 60.0 { "roll" } else if side.abs() > 120.0 { "roll_back" } else if side > 0.0 { "roll_right" } else { "roll_left" };
        self.play(p.id, name);
        particles("minecraft:poof", feet.offset(0.0, 0.1, 0.0), 6, 0.25, 0.02);
        sound("minecraft:entity.breeze.slide", feet, 0.35, 1.5);
        sound("minecraft:item.armor.equip_leather", feet, 0.7, 0.8);
        advancements::give(p, "roll");
    }

    /// Somebody is about to be hurt.
    pub fn hurt(&mut self, p: &Player, amount: f32, cause: &str, attacker: Option<i32>) -> DamageOutcome {
        let Some(f) = self.all.get(&p.id) else { return DamageOutcome::Allow };
        let from_somebody = attacker.is_some() || ["arrow", "trident", "mob_projectile", "fireball", "unattributed_fireball", "explosion", "thrown"].iter().any(|c| cause == format!("minecraft:{c}"));
        if !from_somebody {
            return DamageOutcome::Allow;
        }
        if self.now < f.safe {
            particles("minecraft:cloud", p.location.offset(0.0, 0.8, 0.0), 4, 0.3, 0.02);
            sound("minecraft:entity.player.attack.nodamage", p.location, 0.6, 1.5);
            advancements::give(p, "dodge");
            return DamageOutcome::Cancel;
        }
        if self.now < f.twirls {
            sound("minecraft:item.shield.block", p.location, 0.6, 1.4);
            return DamageOutcome::Change(amount * 0.2);
        }
        DamageOutcome::Allow
    }

    /// A mob fell.
    pub fn fallen(&mut self, e: &Entity, p: &Player) {
        let Some(perk) = p.held_item.as_ref().and_then(|i| arm(&i.id)).and_then(|a| a.famous).map(|f| f.perk) else { return };
        match perk {
            Perk::Radiance if hostile(e) => {
                for o in server::online_players().iter().filter(|o| distance(&o.location, &e.location) < 9.0) {
                    heal(o, 4.0);
                    particles("minecraft:heart", o.location.offset(0.0, 1.6, 0.0), 3, 0.4, 0.0);
                }
            }
            Perk::Fortune if hostile(e) && self.rng.chance(0.4) => {
                let _ = server::drop_item(&ItemStack::new("minecraft:emerald", self.rng.between(1, 2)), e.location.offset(0.0, 0.3, 0.0));
            }
            _ => {}
        }
    }

    // ---------- arrows ----------

    pub fn loose(&mut self, p: &Player, b: Bow, item: &ItemStack, hand: Hand, ticks: u32) {
        let power = (ticks as f32 / b.kind.draw as f32).min(1.0);
        let perk = b.famous.map(|f| f.perk);
        // A repeater must be pulled all the way.
        if power < if b.kind.shots.0 > 1 { 1.0 } else { 0.2 } {
            return;
        }
        let (shots, pause) = match perk {
            Some(Perk::Rapid(n)) => (n, 6),
            Some(Perk::Burst) => (2, 12),
            _ => b.kind.shots,
        };
        for i in 0..shots {
            if i == 0 {
                self.shot(p, b, item, hand, power);
            } else {
                self.later(p.id, i as u64 * pause, What::Shot { bow: b, item: item.clone(), hand, power });
            }
        }
    }

    fn shot(&mut self, p: &Player, b: Bow, item: &ItemStack, hand: Hand, power: f32) {
        let endless = p.game_mode == GameMode::Creative || level(Some(item), "infinity").is_some();
        if !endless && ["arrow", "spectral_arrow", "tipped_arrow"].iter().all(|a| server::take_item(p.id, &format!("minecraft:{a}"), 1) == 0) {
            return;
        }
        let perk = b.famous.map(|f| f.perk);
        let more = level(Some(item), "power").map_or(1.0, |l| 1.0 + 0.25 * (l + 1) as f32) * if b.famous.is_some() { 1.15 } else { 1.0 };
        let side = if let Some(Perk::Fan(n)) = perk { n as i32 } else { 1 };
        let eyes = p.eyes();
        for i in 0..side {
            let off = (i - side / 2) as f32 * 5.0;
            let mut s = Shot::new("minecraft:arrow", b.kind.speed * power).damage(b.kind.damage * power * more * if side > 1 { 0.7 } else { 1.0 }).spread(if side > 1 { 1.0 } else { 0.5 });
            if side > 1 {
                s = s.towards(Location { yaw: eyes.yaw + off, ..eyes }.direction());
            }
            if endless || i != side / 2 || b.kind.shots.0 > 1 {
                s = s.no_pickup();
            }
            if power >= 1.0 && b.kind.id == "longbow" {
                s = s.critical();
            }
            match p.shoot(&s) {
                Ok(arrow) => {
                    if let Some(f) = b.famous {
                        let _ = server::set_data(DataHolder::Entity(arrow), "arm", Some(f.id));
                    }
                    if level(Some(item), "flame").is_some() {
                        let _ = server::set_on_fire(arrow, 200);
                    }
                }
                Err(e) => log(LogLevel::Warn, &format!("{} does not shoot: {e}", item.id)),
            }
        }
        let _ = server::wear_item(p.id, hand, 1);
        let (id, pitch) = match b.kind.id {
            "longbow" => ("minecraft:entity.arrow.shoot", 0.7),
            "shortbow" => ("minecraft:entity.arrow.shoot", 1.4),
            _ => ("minecraft:item.crossbow.shoot", 1.2),
        };
        sound(id, p.location, 0.9, pitch);
    }

    /// An arrow of a famous bow came down.
    pub fn landed(&mut self, arrow: &Entity, name: &str, shooter: Option<i32>, hit: Option<&Entity>) {
        let Some(f) = crate::arms::famous(name) else { return };
        let by = shooter.and_then(server::get_player);
        match f.perk {
            Perk::Frost | Perk::Rapid(_) => {
                if let Some(e) = hit {
                    effect(e.id, "slowness", 80, 2);
                }
                particles("minecraft:snowflake", arrow.location, 12, 0.4, 0.05);
            }
            Perk::Swift => {
                if let (Some(p), Some(_)) = (by, hit) {
                    effect(p.id, "speed", 80, 1);
                }
            }
            Perk::Burst => {
                let at = arrow.location;
                particles("minecraft:explosion", at, 2, 0.4, 0.0);
                sound("minecraft:entity.generic.explode", at, 0.7, 1.4);
                if let Some(p) = by {
                    for e in server::entities_near(at, 3.2).iter().filter(|e| hostile(e) && hit.is_none_or(|h| h.id != e.id)) {
                        self.strike(&p, e, 7.0 * self.rules.blows.strength);
                        self.push(&p, e, 0.4, 0.3);
                    }
                }
                arrow.remove();
            }
            _ => {}
        }
    }

    // ---------- every tick ----------

    pub fn tick(&mut self) {
        self.now = server::current_tick();
        let now = self.now;
        // Whoever is done with a move goes back to how they carry their weapon at once.
        let done: Vec<Player> = self.all.iter().filter(|(_, f)| f.busy == now).filter_map(|(id, _)| server::get_player(*id)).collect();
        self.carry(&done);
        self.rests.tick(now);
        if self.due.is_empty() {
            return;
        }
        let (ripe, wait): (Vec<Due>, Vec<Due>) = std::mem::take(&mut self.due).into_iter().partition(|d| d.at <= now);
        self.due = wait;
        for d in ripe {
            let Some(p) = server::get_player(d.by).filter(|p| p.health > 0.0) else { continue };
            self.happens(&p, d.what);
        }
    }

    fn happens(&mut self, p: &Player, what: What) {
        match what {
            What::Ring { arm, far, times, push, lift, heal } => {
                let slam = arm.kind.special == Special::Slam;
                if slam {
                    self.shock(p.location, far);
                } else {
                    self.circle(p, &arm, far);
                    sound("minecraft:entity.player.attack.sweep", p.location, 0.8, 0.8);
                }
                self.ring(p, &arm, p.location, far, times, push, lift, heal, &[]);
            }
            What::Front { arm, sweep, times, push } => {
                let eyes = p.eyes();
                let strength = (arm.damage + sharpness(p.held_item.as_ref())) * times * self.rules.blows.strength;
                let mut met = Vec::new();
                for e in self.around(p, sweep.reach + 1.0) {
                    if meets(&eyes, &e.location, sweep) && open(eyes, &middle(&e), p.id) && self.strike(p, &e, strength) {
                        self.push(p, &e, push, 0.2);
                        met.push((e, strength));
                    }
                }
                self.line(p, &arm, sweep.reach);
                sound("minecraft:entity.player.attack.strong", p.location, 0.8, 1.1);
                if !met.is_empty() {
                    self.after(p, &arm, 0, &met);
                }
            }
            What::Path { arm, until, mut met } => {
                let strength = (arm.damage + sharpness(p.held_item.as_ref())) * 1.6 * self.rules.blows.strength;
                let mut now_met = Vec::new();
                for e in self.around(p, 2.0) {
                    // Whoever stood behind them at the start is not on the way.
                    if seen_from(&p.location, &e.location).1.abs() < 110.0 && !met.contains(&e.id) && self.strike(p, &e, strength) {
                        met.push(e.id);
                        now_met.push((e, strength));
                    }
                }
                self.dot(&arm, p.location.offset(0.0, 0.9, 0.0));
                particles("minecraft:cloud", p.location.offset(0.0, 0.2, 0.0), 2, 0.2, 0.0);
                if !now_met.is_empty() {
                    particles("minecraft:sweep_attack", p.location.offset(0.0, 1.0, 0.0), 1, 0.3, 0.0);
                    self.after(p, &arm, 0, &now_met);
                }
                if self.now < until {
                    self.later(p.id, 1, What::Path { arm, until, met });
                }
            }
            What::Again { arm, whom, damage } => {
                let Some(e) = server::get_entity(whom).filter(|e| e.health > 0.0 && distance(&e.location, &p.location) < 7.0) else { return };
                self.play(p.id, &format!("{}_1", arm.kind.id));
                particles("minecraft:crit", middle(&e), 10, 0.3, 0.3);
                self.strike(p, &e, damage);
            }
            What::Off { far } => {
                for e in self.around(p, far) {
                    self.push(p, &e, 0.55, 0.15);
                }
                particles("minecraft:gust", p.location.offset(0.0, 1.0, 0.0), 1, 0.2, 0.0);
                sound("minecraft:entity.player.attack.sweep", p.location, 0.7, 1.3);
            }
            What::Trail { arm, step, part } => self.trail(p, &arm, step, part),
            What::Shot { bow, item, hand, power } => {
                // Only while they still hold it.
                if p.held_item.as_ref().is_some_and(|i| i.id == item.id) || hand == Hand::OffHand {
                    self.shot(p, bow, &item, hand, power);
                }
            }
        }
    }

    // ---------- looks ----------

    fn dot(&self, arm: &Arm, at: Location) {
        if self.rules.looks.trails {
            match colour(arm) {
                Some([r, g, b]) => particles(&format!("minecraft:dust{{color:[{r:.2},{g:.2},{b:.2}],scale:0.6}}"), at, 1, 0.02, 0.0),
                None => particles("minecraft:crit", at, 1, 0.02, 0.0),
            }
        }
    }

    /// The way of a blade through the air: from one side to the other, from above, or straight.
    fn trail(&self, p: &Player, arm: &Arm, step: u8, part: u8) {
        let eyes = p.eyes();
        let far = arm.kind.sweep.reach * 0.8;
        if arm.kind.sweep.arc < 40.0 {
            if part == 1 {
                self.line(p, arm, arm.kind.sweep.reach);
            }
            return;
        }
        if part == 1 {
            let (x, z) = along(&eyes, 0.0);
            particles("minecraft:sweep_attack", eyes.offset(x * far * 0.7, -0.5, z * far * 0.7), 1, 0.0, 0.0);
        }
        // Common metal leaves nothing else behind.
        if colour(arm).is_none() {
            return;
        }
        for i in 0..9 {
            let k = (part as f64 + i as f64 / 9.0) / 3.0;
            // Third blows of the kinds that strike from above come down in front.
            let down = step == 2 && !matches!(arm.kind.id, "glaive" | "scythe");
            let (side, high) = if down {
                (0.0, 1.1 - 2.0 * k)
            } else {
                let to = if step == 1 { k - 0.5 } else { 0.5 - k };
                (to * arm.kind.sweep.arc, -0.45 + to * if step == 1 { 0.5 } else { 0.4 })
            };
            let (x, z) = along(&eyes, side);
            let reach = if down { far * (1.0 - (high * 0.5f64).powi(2)).max(0.3) } else { far };
            self.dot(arm, eyes.offset(x * reach, high, z * reach));
        }
    }

    fn line(&self, p: &Player, arm: &Arm, far: f64) {
        let eyes = p.eyes();
        let d = eyes.direction();
        for i in 4..(far * 3.0) as i32 {
            let k = i as f64 / 3.0;
            self.dot(arm, eyes.offset(d.x * k, d.y * k - 0.35 * (1.0 - k / far), d.z * k));
        }
    }

    fn circle(&self, p: &Player, arm: &Arm, far: f64) {
        let n = (far * 9.0) as i32;
        for i in 0..n {
            let a = i as f64 / n as f64 * TAU;
            self.dot(arm, p.location.offset(a.cos() * far * 0.85, 1.0, a.sin() * far * 0.85));
        }
        particles("minecraft:sweep_attack", p.location.offset(0.0, 1.0, 0.0), 3, 1.0, 0.0);
    }

    /// How large weapons are carried while nothing else is going on.
    pub fn carry(&mut self, players: &[Player]) {
        if !(self.rules.looks.animations && self.rules.looks.stances) {
            return;
        }
        for p in players {
            let wants = p.held_item.as_ref().and_then(|i| arm(&i.id)).and_then(|a| a.kind.stance);
            let f = self.all.entry(p.id).or_default();
            if self.now < f.busy || (wants.is_none() && f.stance.is_none()) {
                continue;
            }
            // Arms that have something else to do are left alone.
            let l = p.location;
            let other = p.health <= 0.0
                || server::item_in_use(p.id).is_some()
                || server::vehicle(p.id).is_some()
                || p.flight().flying
                || server::block(l.offset(0.0, 0.9, 0.0).block()).starts_with("minecraft:water")
                || !(server::on_ground(p.id) || (1..=3).any(|d| solid(l.offset(0.0, 0.4 - d as f64, 0.0))));
            let wants = wants.filter(|_| !other);
            if wants == f.stance {
                continue;
            }
            let done = match wants {
                Some(s) => server::play_animation(p.id, s),
                None => server::stop_animation(p.id),
            };
            if done.is_ok() {
                f.stance = wants;
            }
        }
    }
}

fn distance(a: &Location, b: &Location) -> f64 {
    (a.x - b.x).hypot(a.z - b.z).hypot(a.y - b.y)
}

fn heal(p: &Player, by: f32) {
    // (As it is now, not as it was when the blow began.)
    if let Some(p) = server::get_player(p.id).filter(|p| p.health > 0.0 && p.health < p.max_health) {
        let _ = server::set_health(p.id, (p.health + by).min(p.max_health));
    }
}

fn stun(e: &Entity, ticks: i32) {
    effect(e.id, "slowness", ticks, 5);
    effect(e.id, "weakness", ticks, 3);
    particles("minecraft:crit", e.location.offset(0.0, 2.0, 0.0), 10, 0.3, 0.1);
    sound("minecraft:block.bell.use", e.location, 0.4, 1.6);
}

/// Towards a place, harder from farther away.
fn pull(e: &Entity, to: &Location, hard: f64) {
    let (x, z) = (to.x - e.location.x, to.z - e.location.z);
    let away = x.hypot(z);
    let firm = server::attribute(e.id, "minecraft:knockback_resistance").unwrap_or(0.0).clamp(0.0, 1.0);
    if away > 1.2 && firm < 1.0 {
        let hard = (away - 1.0) * hard * (1.0 - firm) / away;
        let _ = server::add_velocity(e.id, Vec3::new(x * hard, 0.22 * (1.0 - firm), z * hard));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_is_pressed_to_end_sneaking_and_a_key_is_not() {
        assert!(quick(Controls::Keyboard, true).is_some() && quick(Controls::Keyboard, false).is_none());
        for c in [Controls::Controller, Controls::Touch] {
            assert!(quick(c, true).is_some() && quick(c, false).is_some());
        }
    }
}
