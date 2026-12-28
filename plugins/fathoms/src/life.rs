//! Brings the animals and monsters to the water around players, and gives them what the game's
//! own mobs do not have: sharks that smell blood, eels that shock, a whale that sings.
//!
//! What comes this way goes again when its chunk does (`set_saved`), so the sea never fills up.
//! Those that somebody tamed or named stay.

use crate::config;
use crate::creatures::{self, CREATURES, Creature, Depth, Way};
use crate::rng::Rng;
use crate::world::*;
use crowd::Ball;
use flint_plugin::prelude::*;
use peril::Peril;
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// How far from a player something comes, and how far away it is forgotten.
const NEAR: f64 = 24.0;
const FAR: f64 = 46.0;
const GONE: f64 = 112.0;
/// How far around a swimmer they mind.
const MINDS: f64 = 26.0;
/// How many animals and monsters of ours there may be this near a player.
const COUNTS: f64 = 64.0;
const ANIMALS: f64 = 16.0;
const MONSTERS: f64 = 4.0;
/// How far an eel's shock reaches.
const SHOCK: f64 = 5.0;
/// Ticks between two gifts of the same whale.
const WHALE_RESTS: u64 = 12_000;

pub struct Life {
    pub rules: config::Life,
    rng: Rng,
    /// How dangerous the land is to be for whom (from Saga).
    pub peril: Peril,
    /// Those that came by themselves and may go again.
    guests: HashSet<i32>,
    /// Who was hurt by a player, and until when it remembers.
    angry: HashMap<i32, u64>,
    /// When each may shock again.
    charged: HashMap<i32, u64>,
    /// Shocks on their way: when, and whose.
    shocks: Vec<(u64, i32)>,
    /// When each was last given air. They are made like dolphins, who come up for it.
    aired: HashMap<i32, u64>,
    stung: HashMap<i32, u64>,
    /// Who is on its way to a player, and when each may bite again.
    chasing: HashSet<i32>,
    bitten: HashMap<i32, u64>,
    calm: bool,
    spawns: bool,
}

/// Where to look for all near some of the players, and which of ours are there: looked up when first
/// asked for.
struct Crowd {
    ball: Ball,
    ours: Option<Vec<(Location, &'static Creature)>>,
}

impl Crowd {
    fn ours(&mut self) -> &[(Location, &'static Creature)] {
        let Ball { middle, radius } = self.ball;
        self.ours.get_or_insert_with(|| server::entities_near(middle, radius).iter().filter_map(|e| Some((e.location, creatures::of(&e.kind)?))).collect())
    }
}

impl Life {
    pub fn new(rules: config::Life, rng: Rng) -> Life {
        Life { rules, rng, peril: Peril::default(), guests: HashSet::new(), angry: HashMap::new(), charged: HashMap::new(), shocks: Vec::new(), aired: HashMap::new(), stung: HashMap::new(), chasing: HashSet::new(), bitten: HashMap::new(), calm: false, spawns: true }
    }

    /// Every ten ticks. `under` says of each player whether they are under water.
    pub fn beat(&mut self, now: u64, players: &[Player], under: &[bool]) {
        for (_, id) in self.shocks.extract_if(.., |s| s.0 <= now).collect::<Vec<_>>() {
            self.shock(id, players);
        }
        let (mut swimmers, mut dry) = (Vec::new(), Vec::new());
        for (p, under) in players.iter().zip(under).filter(|(p, _)| p.location.dimension == Dimension::Overworld) {
            if *under || is_water(p.location.block()) { swimmers.push(p) } else { dry.push(p) }
        }
        if now % 600 < 10 {
            self.calm = peaceful();
            self.spawns = server::game_rule("spawn_mobs").as_deref() != Some("false");
            self.sweep(players);
        }
        let places: Vec<Location> = swimmers.iter().map(|p| p.location).collect();
        let near: Vec<(Entity, &Creature)> = around(&places, MINDS, |e| (e.health > 0.0).then(|| creatures::of(&e.kind))?);
        for p in &swimmers {
            self.mind(p, &near, now);
        }
        let up = !self.calm;
        for p in dry.into_iter().filter(|p| up && fights(p)) {
            self.patrol(p, now);
        }
        if self.spawns && now % 40 < 10 {
            let here: Vec<&Player> = players.iter().filter(|p| p.location.dimension == Dimension::Overworld && p.game_mode != GameMode::Spectator).collect();
            let places: Vec<Location> = here.iter().map(|p| p.location).collect();
            let mut crowds: Vec<Crowd> = crowd::balls(&places, COUNTS).into_iter().map(|ball| Crowd { ball, ours: None }).collect();
            for p in &here {
                let peril = self.peril.at(here.iter().map(|o| (o.uuid.as_str(), o.location.distance(&p.location))));
                self.bring(p, &mut crowds, peril);
            }
        }
    }

    /// Something comes into the water around a player, or not.
    fn bring(&mut self, p: &Player, crowds: &mut [Crowd], peril: f64) {
        let (a, r) = (self.rng.unit() * TAU, NEAR + self.rng.unit() * (FAR - NEAR));
        let lift = -20.0 + self.rng.unit() * 34.0;
        let mut at = Location { yaw: (a.to_degrees() % 360.0) as f32, pitch: 0.0, ..p.location.offset(a.cos() * r, lift, a.sin() * r) };
        if at.y > 61.0 {
            // Seen from a boat, the sea is just as full.
            at.y = 61.0 - self.rng.unit() * 14.0;
        }
        let b = at.block();
        if !server::is_loaded(b) || !is_water(b) || !is_water(b.offset(0, 1, 0)) {
            return;
        }
        let biome = server::biome(b);
        if !seas::BIOMES.contains(&biome.as_str()) && !server::has_tag(TagKind::Biome, &biome, "minecraft:is_ocean") {
            return;
        }
        let on_floor = self.rng.chance(0.35);
        if on_floor {
            let Some(f) = floor(&at, 30) else { return };
            at = f;
        }
        let Some(crowd) = crowds.iter_mut().find(|c| c.ball.holds(&Ball { middle: p.location, radius: COUNTS })) else { return };
        let near: Vec<&Creature> = crowd.ours().iter().filter(|(l, _)| l.distance(&p.location) <= COUNTS).map(|(_, c)| *c).collect();
        let count = |monsters: bool| near.iter().filter(|c| c.is_monster() == monsters).count() as f64;
        let (animals, monsters) = (count(false) < ANIMALS * self.rules.animals, !self.calm && count(true) < MONSTERS * self.rules.monsters * peril);
        // One whale is enough of a wonder.
        let whale = near.iter().any(|c| c.id == "bluewhale");
        let y = at.y as i32;
        let share = |c: &Creature| match () {
            _ if !(if c.is_monster() { monsters } else { animals }) => 0,
            _ if c.id == "bluewhale" && (whale || on_floor || !room(&at, 4)) => 0,
            _ if on_floor != (c.depth == Depth::Floor) => 0,
            _ => c.share(&biome, y, on_floor),
        };
        let all: u32 = CREATURES.iter().map(share).sum();
        let mut n = self.rng.below(all as usize) as u32;
        let Some(c) = CREATURES.iter().find(|c| {
            let s = share(c);
            let hit = n < s;
            n = n.saturating_sub(s);
            hit
        }) else {
            return;
        };
        for k in 0..self.rng.between(c.group.0, c.group.1) {
            let mut spot = at;
            if k > 0 {
                spot = at.offset(self.rng.unit() * 6.0 - 3.0, if on_floor { 1.0 } else { self.rng.unit() * 3.0 - 1.5 }, self.rng.unit() * 6.0 - 3.0);
                if on_floor {
                    spot = floor(&spot, 4).unwrap_or(at);
                }
                if !is_water(spot.block()) {
                    continue;
                }
            }
            if let Ok(id) = server::spawn_entity(&c.kind(), spot, None) {
                let _ = server::set_saved(id, false);
                self.guests.insert(id);
                for ours in crowds.iter_mut().filter_map(|c| c.ours.as_mut()) {
                    ours.push((spot, c));
                }
            }
        }
    }

    /// Forget those that are far from everyone.
    fn sweep(&mut self, players: &[Player]) {
        self.guests.retain(|id| {
            let Some(e) = server::get_entity(*id) else { return false };
            if e.name.is_some() {
                let _ = server::set_saved(*id, true);
                return false;
            }
            let near = players.iter().any(|p| p.location.dimension == e.location.dimension && p.location.distance(&e.location) < GONE);
            if !near {
                server::remove_entity(*id);
            }
            near
        });
        let there = |id: &i32| server::get_entity(*id).is_some();
        self.angry.retain(|id, _| there(id));
        self.charged.retain(|id, _| there(id));
        self.aired.retain(|id, _| there(id));
        self.chasing.retain(there);
        self.bitten.retain(|id, _| there(id));
        self.stung.retain(|id, _| players.iter().any(|p| p.id == *id));
    }

    /// Somebody tamed it: it stays.
    pub fn keep(&mut self, id: i32) {
        if self.guests.remove(&id) {
            let _ = server::set_saved(id, true);
        }
    }

    /// What those around a swimmer do about them.
    fn mind(&mut self, p: &Player, near: &[(Entity, &Creature)], now: u64) {
        let prey = fights(p) && !self.calm;
        for (e, c) in near {
            let far = e.location.distance(&p.location);
            if far > MINDS {
                continue;
            }
            if c.like == "minecraft:dolphin" && self.aired.get(&e.id).is_none_or(|t| now > t + 2400) {
                self.aired.insert(e.id, now);
                let _ = server::merge_entity_data(e.id, "{Air:4800s,Moistness:2400}");
            }
            if c.id == "bluewhale" && self.rng.chance(1.0 / 60.0) {
                sing(e);
            }
            if c.way == Way::Stings {
                // Its bell hangs about a block above its feet.
                if prey && far < 1.7 * c.scale && self.stung.get(&p.id).is_none_or(|t| now > t + 30) {
                    self.stung.insert(p.id, now);
                    server::damage(p.id, c.damage as f32, Some(e.id));
                    p.add_effect("minecraft:poison", 3, 0);
                    sound("minecraft:entity.puffer_fish.sting", p.location, 0.8, 1.2);
                }
                continue;
            }
            if c.like != "minecraft:dolphin" || !matches!(c.way, Way::Stalks | Way::Proud | Way::Hunts | Way::Shocks) {
                continue;
            }
            let angry = self.angry.get(&e.id).is_some_and(|t| now < *t);
            let wants = prey
                && far < 22.0
                && match c.way {
                    Way::Hunts | Way::Shocks => far < 13.0 || angry,
                    // The Kraken's sharks are not here to circle.
                    Way::Stalks => p.health < p.max_health * 0.55 || angry || e.data("helps").is_some(),
                    _ => angry,
                };
            if !wants {
                if self.chasing.remove(&e.id) {
                    e.stop_walking();
                }
                continue;
            }
            // Left to itself, a dolphin of the game would rather play than go at anybody.
            self.chase(e, p, 1.1 + 0.6 * c.scale, c.damage as f32, now);
            if c.way == Way::Shocks && far < SHOCK - 0.5 && self.charged.get(&e.id).is_none_or(|t| now > *t) {
                self.charged.insert(e.id, now + 110);
                self.shocks.push((now + 20, e.id));
                let _ = e.play("shock");
                particles("minecraft:electric_spark", &up(&e.location, 0.5), 40, 0.9, 0.2);
                sound("minecraft:block.beacon.activate", e.location, 0.7, 2.0);
            }
        }
    }

    /// Go at a player: there, and then bite. Whoever has a target of the game's kind cannot be
    /// sent, so it has none.
    fn chase(&mut self, e: &Entity, p: &Player, reach: f64, damage: f32, now: u64) {
        if server::attack_target(e.id).is_some() {
            let _ = server::set_attack_target(e.id, None);
        }
        self.chasing.insert(e.id);
        if e.location.distance(&p.location) >= reach {
            let _ = e.walk_to(p.location, 1.5);
        } else if self.bitten.get(&e.id).is_none_or(|t| now > *t) {
            self.bitten.insert(e.id, now + 40);
            let _ = e.play("attack");
            server::damage(p.id, damage, Some(e.id));
        }
    }

    /// Drowned leave whoever is dry alone by day. Ours, on the dry floors of the places down
    /// here, do not know what day is.
    fn patrol(&mut self, p: &Player, now: u64) {
        for e in server::entities_near(p.location, 14.0) {
            if !matches!(e.kind.as_str(), "fathoms:deepdiver" | "fathoms:foreman") || e.health <= 0.0 || server::attack_target(e.id).is_some() {
                continue;
            }
            let (eyes, to) = (up(&e.location, 1.6), p.eyes());
            let (way, far) = way(&eyes, &to);
            if server::raycast(eyes, way, far, RayStops::BLOCKS, Some(e.id)).is_none() {
                let damage = server::attribute(e.id, "attack_damage").unwrap_or(5.0);
                self.chase(&e, p, 2.2, damage as f32, now);
            }
        }
    }

    fn shock(&mut self, id: i32, players: &[Player]) {
        let Some(e) = server::get_entity(id).filter(|e| e.health > 0.0) else { return };
        particles("minecraft:electric_spark", &up(&e.location, 0.5), 120, SHOCK * 0.45, 0.4);
        sound("minecraft:entity.lightning_bolt.impact", e.location, 0.5, 1.7);
        for p in players.iter().filter(|p| fights(p) && wet(p) && p.location.dimension == e.location.dimension && p.location.distance(&e.location) < SHOCK) {
            server::damage(p.id, 6.0, Some(id));
            p.add_effect("minecraft:slowness", 2, 2);
        }
    }

    /// A player hurt one: it remembers, and so does its family.
    pub fn hurt(&mut self, e: &Entity, now: u64) {
        let Some(c) = creatures::of(&e.kind) else { return };
        if c.like != "minecraft:dolphin" || c.way == Way::Gentle {
            return;
        }
        for f in server::entities_near(e.location, 18.0).iter().filter(|f| f.kind == e.kind) {
            self.angry.insert(f.id, now + 600);
        }
    }

    /// A player holds something out to an animal. True when that was a gift it took.
    pub fn feed(&mut self, p: &Player, e: &Entity, item: &str) -> bool {
        if e.kind != "fathoms:bluewhale" || item != "fathoms:jelly" {
            return false;
        }
        let time = server::game_time();
        if e.data("fed").and_then(|t| t.parse::<u64>().ok()).is_some_and(|t| time < t + WHALE_RESTS) {
            p.send_action_bar("§7It is full. It hums a little.");
            return true;
        }
        let creative = p.game_mode == GameMode::Creative;
        if !creative && server::take_item(p.id, "fathoms:jelly", 1) == 0 {
            return true;
        }
        let _ = e.set_data("fed", &time.to_string());
        sing(e);
        particles("minecraft:heart", &up(&e.location, 3.0), 12, 1.5, 0.0);
        p.add_effect("minecraft:regeneration", 10, 1);
        p.add_effect("minecraft:conduit_power", 90, 0);
        let gift = crate::gear::stack("ambergris", 1);
        if p.give_stack(&gift).is_err() {
            let _ = server::drop_item(&gift, p.location);
        }
        p.send_action_bar("§bThe whale sings for you.");
        did(&p.uuid, "fed/bluewhale");
        true
    }
}

/// Whether there is water for something big: `r` blocks to every side.
fn room(l: &Location, r: i32) -> bool {
    let b = l.block();
    [(0, r, 0), (0, -r / 2, 0), (r, 0, 0), (-r, 0, 0), (0, 0, r), (0, 0, -r), (r, 0, r), (-r, 0, -r), (r, 0, -r), (-r, 0, r)].iter().all(|(x, y, z)| is_water(b.offset(*x, *y, *z)))
}

fn sing(whale: &Entity) {
    let _ = whale.play("song");
    sound("minecraft:ambient.underwater.loop.additions.rare", whale.location, 3.0, 0.7);
    sound("minecraft:entity.elder_guardian.ambient", whale.location, 1.6, 0.5);
    particles("minecraft:note", &up(&whale.location, 3.0), 6, 1.5, 1.0);
}
