//! Fights that come in waves (`[[stand]]` in the story), what the stronger of the story's
//! monsters can do, and the Hushed that walk at night.

use crate::config::Fights as Rules;
use crate::land::{beside, flat, footing};
use crate::rng::Rng;
use crate::story::Stand;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log};
use sight::Sight;
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// How near one has to come for it to begin, and how far one may go before it is over.
pub const NEAR: f64 = 24.0;
const FAR: f64 = 64.0;
/// Ticks from somebody coming to the first wave, and from one wave to the next.
const FIRST: u64 = 200;
const NEXT: u64 = 100;

pub fn can_fight(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

pub fn particles(id: &str, at: Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, at, count, Vec3::new(spread, spread * 0.6, spread), speed, None);
}

pub fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(id, at, volume, pitch, None);
}

/// A blow that shows on the ground before it falls.
struct Burst {
    due: u64,
    at: Location,
    radius: f64,
    damage: f32,
    by: i32,
}

/// One of the stronger ones: what it can do, and when it does it next.
struct Power {
    id: i32,
    kind: Kind,
    next: u64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Herald,
    Shade,
    Scholar,
    Quiet,
}

fn kind_of(id: &str) -> Option<Kind> {
    Some(match id {
        "saga:herald" => Kind::Herald,
        "saga:shade" => Kind::Shade,
        "saga:scholar" => Kind::Scholar,
        "saga:quiet" => Kind::Quiet,
        _ => return None,
    })
}

struct Fight {
    stand: Stand,
    at: Location,
    /// The wave that comes next.
    wave: usize,
    /// When it comes; none while one is being fought.
    due: Option<u64>,
    mobs: Vec<i32>,
    whole: f32,
    fighters: HashSet<String>,
    seen: u64,
    /// Only one strong foe is left, so its bar is only for those who see it.
    lone: Option<i32>,
}

/// What came of a fight, for the players who were in it.
pub struct Held {
    pub stand: String,
    pub fighters: Vec<String>,
}

pub struct Fights {
    pub rules: Rules,
    pub rng: Rng,
    live: HashMap<String, Fight>,
    bursts: Vec<Burst>,
    powers: Vec<Power>,
    bars: HashSet<(i32, String)>,
    /// What the other plugins were told of them.
    told: bars::Told,
    sight: Sight,
}

/// `saga:hushed*4` or `starred:butcher:2`.
#[derive(Debug, PartialEq)]
pub enum Comes {
    Mob(String, u32),
    Starred(String, u8),
}

pub fn wave(line: &str) -> Option<Vec<Comes>> {
    line.split_whitespace()
        .map(|w| match w.strip_prefix("starred:") {
            Some(s) => {
                let (kind, tier) = s.split_once(':')?;
                Some(Comes::Starred(kind.into(), tier.parse().ok()?))
            }
            None => {
                let (id, n) = w.split_once('*').unwrap_or((w, "1"));
                Some(Comes::Mob(id.contains(':').then(|| id.to_string())?, n.parse().ok()?))
            }
        })
        .collect()
}

impl Fights {
    pub fn new(rules: Rules, rng: Rng) -> Fights {
        Fights { rules, rng, live: HashMap::new(), bursts: Vec::new(), powers: Vec::new(), bars: HashSet::new(), told: bars::Told::new("stand"), sight: Sight::new(200) }
    }

    /// Whether nothing goes on: then a beat between two seconds does nothing.
    pub fn is_quiet(&self) -> bool {
        self.live.is_empty() && self.bursts.is_empty() && self.powers.is_empty()
    }

    /// Which fight a monster belongs to.
    pub fn stand_of(&self, mob: i32) -> Option<&str> {
        self.live.values().find(|f| f.mobs.contains(&mob)).map(|f| f.stand.id.as_str())
    }

    pub fn is_ours(&self, mob: i32) -> bool {
        self.stand_of(mob).is_some()
    }

    /// Somebody who has to win this one is there.
    pub fn come(&mut self, stand: &Stand, at: Location, p: &Player, now: u64) {
        if !can_fight(p) || p.location.dimension != at.dimension || flat(&p.location, &at) > NEAR || (p.location.y - at.y).abs() > 24.0 {
            return;
        }
        if let Some(f) = self.live.get_mut(&stand.id) {
            f.fighters.insert(p.uuid.clone());
            return;
        }
        // One fight at a time in one place.
        if self.live.values().any(|f| f.at.dimension == at.dimension && flat(&f.at, &at) < 60.0) {
            return;
        }
        server::play_sound("minecraft:event.raid.horn", at, 60.0, 0.7, None);
        self.live.insert(
            stand.id.clone(),
            Fight { stand: stand.clone(), at, wave: 0, due: Some(now + FIRST), mobs: Vec::new(), whole: 1.0, fighters: HashSet::from([p.uuid.clone()]), seen: now, lone: None },
        );
    }

    /// Puts one of the story's monsters into the world with the strength the owner wants.
    pub fn spawn(&mut self, id: &str, at: Location, name: Option<&str>, players: usize) -> Option<i32> {
        let mob = match server::spawn_entity(id, at, Some("{PersistenceRequired:1b}")) {
            Ok(mob) => mob,
            Err(e) => {
                log(LogLevel::Warn, &format!("{id} cannot come: {e}"));
                return None;
            }
        };
        let _ = server::set_saved(mob, false);
        if let Some(name) = name {
            server::set_entity_name(mob, Some(name));
        }
        if id.starts_with("saga:") {
            let strong = kind_of(id).is_some();
            let more = if strong { 1.0 + self.rules.more_per_player * players.saturating_sub(1) as f64 } else { 1.0 };
            if let Some(h) = server::attribute(mob, "minecraft:max_health") {
                let h = (h * self.rules.strength * more).min(1024.0);
                let _ = server::set_attribute(mob, "minecraft:max_health", h);
                server::set_health(mob, h as f32);
            }
            if let Some(d) = server::attribute(mob, "minecraft:attack_damage") {
                let _ = server::set_attribute(mob, "minecraft:attack_damage", d * self.rules.strength);
            }
        } else if matches!(id, "minecraft:zombie" | "minecraft:skeleton" | "minecraft:stray" | "minecraft:drowned") {
            // The sun does not win the fight.
            let _ = server::set_equipment(mob, EquipmentSlot::Head, Some(&ItemStack::new("minecraft:leather_helmet", 1)), Some(0.0));
        }
        if let Some(kind) = kind_of(id) {
            self.powers.push(Power { id: mob, kind, next: server::current_tick() + 60 });
        }
        Some(mob)
    }

    fn around(&mut self, at: &Location) -> Location {
        for _ in 0..12 {
            let a = self.rng.unit() * TAU;
            let r = 11.0 + self.rng.unit() * 6.0;
            if let Some(l) = footing(&at.offset(a.cos() * r, 0.0, a.sin() * r), 7) {
                return l;
            }
        }
        beside(at, 5.0).unwrap_or(*at)
    }

    fn send(&mut self, id: &str, now: u64, players: &[Player]) {
        let Some(f) = self.live.get(id) else { return };
        let (at, n, stand) = (f.at, f.wave, f.stand.clone());
        let near: Vec<&Player> = players.iter().filter(|p| f.fighters.contains(&p.uuid) && can_fight(p) && p.location.dimension == at.dimension).collect();
        let many = near.len().max(1);
        let mut mobs = Vec::new();
        let list = stand.waves.get(n).and_then(|w| wave(w)).unwrap_or_default();
        let single = list.iter().map(|c| if let Comes::Mob(_, n) = c { *n } else { 1 }).sum::<u32>() == 1;
        for c in list {
            match c {
                Comes::Mob(kind, n) => {
                    let shade = kind == "saga:shade";
                    let n = if shade { 1 } else { (n as f64 * (1.0 + self.rules.more_per_player * (many - 1) as f64)).round() as u32 };
                    for _ in 0..n {
                        let l = if shade { footing(&at, 6).unwrap_or(at) } else { self.around(&at) };
                        let name = shade.then(|| format!("§5{}", stand.name));
                        particles("minecraft:large_smoke", l.offset(0.0, 1.0, 0.0), 12, 0.4, 0.02);
                        mobs.extend(self.spawn(&kind, l, name.as_deref(), many));
                    }
                }
                Comes::Starred(kind, tier) => {
                    let l = self.around(&at);
                    let words = format!("{kind} {tier} {} {:.1} {:.1} {:.1}", l.dimension.id(), l.x, l.y, l.z);
                    let crowned = server::ask("uniquemobs", "crown", &words).ok().flatten().and_then(|uuid| server::entity_by_uuid(&uuid)).map(|e| e.id);
                    let name = format!("§6{} §e{}", crate::screens::title_of(&kind), "★".repeat(tier as usize));
                    mobs.extend(crowned.or_else(|| self.spawn("saga:herald", l, Some(&name), many)));
                }
            }
        }
        for (i, m) in mobs.iter().enumerate() {
            if let Some(p) = near.get(i % many) {
                let _ = server::set_attack_target(*m, Some(p.id));
            }
        }
        if let Some(call) = stand.calls.get(n) {
            for p in &near {
                p.send_message(&format!("§6{}", call));
            }
        }
        server::play_sound("minecraft:entity.warden.nearby_closer", at, 4.0, 0.6, None);
        let Some(f) = self.live.get_mut(id) else { return };
        f.whole = mobs.iter().filter_map(|m| server::get_entity(*m)).map(|e| e.max_health).sum::<f32>().max(1.0);
        f.lone = if single { mobs.first().copied() } else { None };
        f.mobs = mobs;
        f.wave += 1;
        f.due = None;
        f.seen = now;
    }

    /// Every two ticks.
    pub fn beat(&mut self, beat: u64, now: u64, players: &[Player]) -> Vec<Held> {
        self.burst(now, players);
        if beat.is_multiple_of(5) {
            self.act(now, players);
        }
        if !beat.is_multiple_of(10) {
            return Vec::new();
        }
        let mut held = Vec::new();
        for id in self.live.keys().cloned().collect::<Vec<_>>() {
            let Some(f) = self.live.get_mut(&id) else { continue };
            let there = players.iter().any(|p| f.fighters.contains(&p.uuid) && can_fight(p) && p.location.dimension == f.at.dimension && flat(&p.location, &f.at) < FAR);
            if there {
                f.seen = now;
            } else if now > f.seen + 300 {
                // Nobody is left to fight: it begins anew when they come back.
                self.end(&id, true);
                continue;
            } else {
                continue;
            }
            match f.due {
                Some(due) if due <= now => self.send(&id, now, players),
                Some(_) => {}
                None => {
                    // Lost ones are put back to where the fight is.
                    let at = f.at;
                    let mobs: Vec<Entity> = f.mobs.iter().filter_map(|m| server::get_entity(*m)).filter(|e| e.health > 0.0).collect();
                    f.mobs = mobs.iter().map(|e| e.id).collect();
                    if mobs.is_empty() {
                        if f.wave >= f.stand.waves.len() {
                            held.push(Held { stand: id.clone(), fighters: f.fighters.iter().cloned().collect() });
                            self.end(&id, false);
                            continue;
                        }
                        f.due = Some(now + NEXT);
                    }
                    let lost: Vec<i32> = mobs.iter().filter(|e| flat(&e.location, &at) > 44.0 || e.location.y < at.y - 20.0).map(|e| e.id).collect();
                    for m in lost {
                        let l = self.around(&at);
                        server::teleport(m, l);
                    }
                    if beat.is_multiple_of(100) {
                        for e in &mobs {
                            let next = players.iter().filter(|p| can_fight(p) && p.location.dimension == at.dimension).min_by(|a, b| a.location.distance(&e.location).total_cmp(&b.location.distance(&e.location)));
                            if let Some(p) = next.filter(|_| server::attack_target(e.id).is_none()) {
                                let _ = server::set_attack_target(e.id, Some(p.id));
                            }
                        }
                    }
                }
            }
        }
        self.show(now, players);
        held
    }

    fn show(&mut self, now: u64, players: &[Player]) {
        let mut shown = HashSet::new();
        for (id, f) in &self.live {
            let all: Vec<Entity> = f.mobs.iter().filter_map(|m| server::get_entity(*m)).collect();
            let health: f32 = all.iter().map(|e| e.health).sum();
            let (title, full) = match f.due {
                Some(due) => (format!("§6{} §7- {} in §e{}s", f.stand.name, if f.wave == 0 { "Starting" } else { "Next wave" }, due.saturating_sub(now).div_ceil(20)), 1.0 - due.saturating_sub(now) as f32 / if f.wave == 0 { FIRST } else { NEXT } as f32),
                None if f.stand.waves.len() == 1 || f.lone.is_some() => (format!("§5{}", f.stand.name), health / f.whole),
                None => (format!("§6{} §7- Wave {}/{}", f.stand.name, f.wave, f.stand.waves.len()), health / f.whole),
            };
            let mut bar = BossBar::new(&title, full.clamp(0.0, 1.0));
            bar.color = if f.lone.is_some() { BarColor::Purple } else { BarColor::Yellow };
            for p in players.iter().filter(|p| p.location.dimension == f.at.dimension && flat(&p.location, &f.at) < FAR) {
                if let (Some(m), None) = (f.lone, f.due) {
                    let sees = all.iter().find(|e| e.id == m).is_some_and(|e| self.sight.sees(p, m, &e.location, now));
                    if !sees {
                        continue;
                    }
                }
                p.set_boss_bar(&format!("stand-{id}"), &bar);
                shown.insert((p.id, format!("stand-{id}")));
            }
        }
        for (p, id) in self.bars.difference(&shown) {
            server::remove_boss_bar(*p, id);
        }
        self.bars = shown;
        if let Some(said) = self.told.news(now, self.bars.iter().map(|b| (b.0, None))) {
            server::publish(bars::TOPIC, &said);
        }
    }

    fn end(&mut self, id: &str, clear: bool) {
        let Some(f) = self.live.remove(id) else { return };
        if clear {
            for m in f.mobs {
                server::remove_entity(m);
            }
        } else {
            sound("minecraft:ui.toast.challenge_complete", f.at, 3.0, 1.0);
        }
    }

    pub fn clear(&mut self) {
        for id in self.live.keys().cloned().collect::<Vec<_>>() {
            self.end(&id, true);
        }
        for (p, id) in self.bars.drain() {
            server::remove_boss_bar(p, &id);
        }
    }

    pub fn quit(&mut self, player: i32) {
        self.bars.retain(|b| b.0 != player);
    }

    /// Something hurt one of ours: whoever did it is in the fight.
    pub fn hurt(&mut self, mob: i32, by: i32) {
        if let Some(f) = self.live.values_mut().find(|f| f.mobs.contains(&mob))
            && let Some(p) = server::get_player(by)
        {
            f.fighters.insert(p.uuid);
        }
    }

    // ---------- what the strong ones do ----------

    fn act(&mut self, now: u64, players: &[Player]) {
        let due: Vec<(i32, Kind)> = self.powers.iter().filter(|p| p.next <= now).map(|p| (p.id, p.kind)).collect();
        for (id, kind) in due {
            let Some(e) = server::get_entity(id).filter(|e| e.health > 0.0) else {
                self.powers.retain(|p| p.id != id);
                continue;
            };
            let near = players.iter().filter(|p| can_fight(p) && p.location.dimension == e.location.dimension && p.location.distance(&e.location) < 36.0);
            let target = near.min_by(|a, b| a.location.distance(&e.location).total_cmp(&b.location.distance(&e.location)));
            let hurt = e.health / e.max_health.max(1.0) < 0.5;
            let wait = match (kind, target) {
                (_, None) => 20,
                (Kind::Herald, Some(p)) => {
                    self.herald(&e, p, now);
                    140
                }
                (Kind::Shade, Some(p)) => {
                    self.shade(&e, p, now, hurt);
                    if hurt { 70 } else { 110 }
                }
                (Kind::Scholar, Some(p)) => {
                    self.scholar(&e, p, now);
                    if hurt { 60 } else { 90 }
                }
                (Kind::Quiet, Some(p)) => {
                    self.quiet(&e, p, now, hurt, players);
                    if hurt { 60 } else { 85 }
                }
            };
            if let Some(p) = self.powers.iter_mut().find(|p| p.id == id) {
                p.next = now + wait;
            }
        }
    }

    fn strike(&mut self, at: Location, radius: f64, damage: f32, by: i32, due: u64) {
        let at = footing(&at, 4).unwrap_or(at);
        self.bursts.push(Burst { due, at, radius, damage: damage * self.rules.strength as f32, by });
    }

    /// It points, and the sound goes out of the air there.
    fn herald(&mut self, e: &Entity, p: &Player, now: u64) {
        let _ = e.swing_arm(Hand::MainHand);
        sound("minecraft:entity.warden.sonic_charge", e.location, 1.5, 1.4);
        self.strike(p.location, 2.6, 6.0, e.id, now + 30);
    }

    fn shade(&mut self, e: &Entity, p: &Player, now: u64, hurt: bool) {
        if self.rng.unit() < 0.5 || flat(&e.location, &p.location) > 12.0 {
            // Behind them, all at once.
            let way = p.location.yaw.to_radians() as f64;
            let behind = p.location.offset(way.sin() * 2.5, 0.0, -way.cos() * 2.5);
            if let Some(l) = footing(&behind, 3) {
                particles("minecraft:reverse_portal", e.location.offset(0.0, 1.2, 0.0), 40, 0.5, 0.05);
                e.teleport(l);
                sound("minecraft:entity.enderman.teleport", l, 1.2, 0.6);
                self.strike(l, 3.4, 9.0, e.id, now + 24);
            }
        } else {
            // Rings that run outward.
            sound("minecraft:item.mace.smash_ground_heavy", e.location, 1.5, 0.7);
            let n = if hurt { 10 } else { 6 };
            for ring in 1..=2 {
                for k in 0..n {
                    let a = TAU * k as f64 / n as f64 + ring as f64 * 0.4;
                    let r = 3.0 * ring as f64 + 1.0;
                    self.strike(e.location.offset(a.cos() * r, 0.0, a.sin() * r), 1.7, 8.0, e.id, now + 14 + ring * 12);
                }
            }
        }
    }

    /// He throws lines of his book, and is never where one looks.
    fn scholar(&mut self, e: &Entity, p: &Player, now: u64) {
        let (dx, dz) = (p.location.x - e.location.x, p.location.z - e.location.z);
        let d = dx.hypot(dz).max(0.1);
        sound("minecraft:item.book.page_turn", e.location, 2.0, 0.6);
        for k in 1..=7 {
            let r = k as f64 * 2.2;
            self.strike(e.location.offset(dx / d * r, 0.0, dz / d * r), 1.6, 8.0, e.id, now + 12 + k * 3);
        }
        if self.rng.unit() < 0.4
            && let Some(l) = beside(&p.location, 7.0)
        {
            particles("minecraft:enchant", e.location.offset(0.0, 1.2, 0.0), 60, 0.5, 0.4);
            e.teleport(l);
        }
    }

    fn quiet(&mut self, e: &Entity, p: &Player, now: u64, hurt: bool, players: &[Player]) {
        match (self.rng.unit() * 4.0) as u32 {
            0 => self.shade(e, p, now, hurt),
            1 => {
                // Under everybody at once: keep walking.
                sound("minecraft:entity.warden.sonic_charge", e.location, 3.0, 0.5);
                for q in players.iter().filter(|q| can_fight(q) && q.location.dimension == e.location.dimension && q.location.distance(&e.location) < 48.0) {
                    for k in 0..if hurt { 4 } else { 3 } {
                        let ahead = k as f64 * 1.6;
                        let way = q.location.yaw.to_radians() as f64;
                        self.strike(q.location.offset(-way.sin() * ahead, 0.0, way.cos() * ahead), 2.2, 10.0, e.id, now + 24 + k * 14);
                    }
                }
            }
            2 => {
                // The world goes silent and dark.
                sound("minecraft:entity.warden.roar", e.location, 3.0, 0.5);
                for q in players.iter().filter(|q| can_fight(q) && q.location.dimension == e.location.dimension && q.location.distance(&e.location) < 48.0) {
                    q.add_effect("minecraft:darkness", 5, 0);
                    q.add_effect("minecraft:slowness", 3, 0);
                }
            }
            _ => {
                let start = self.rng.unit() * TAU;
                for arm in 0..if hurt { 5 } else { 3 } {
                    let a = start + arm as f64 * TAU / if hurt { 5.0 } else { 3.0 };
                    for k in 1..=6 {
                        let r = k as f64 * 2.6;
                        self.strike(e.location.offset(a.cos() * r, 0.0, a.sin() * r), 1.8, 10.0, e.id, now + 16 + k * 4);
                    }
                }
            }
        }
    }

    fn burst(&mut self, now: u64, players: &[Player]) {
        for b in &self.bursts {
            let n = (b.radius * 4.0) as u32 + 4;
            for k in 0..n {
                let a = TAU * k as f64 / n as f64;
                if (k as u64 + now / 2).is_multiple_of(3) {
                    particles("minecraft:soul_fire_flame", b.at.offset(a.cos() * b.radius, 0.12, a.sin() * b.radius), 1, 0.0, 0.0);
                }
            }
        }
        for b in self.bursts.extract_if(.., |b| b.due <= now).collect::<Vec<_>>() {
            particles("minecraft:sculk_soul", b.at.offset(0.0, 0.4, 0.0), 14, b.radius * 0.4, 0.05);
            particles("minecraft:large_smoke", b.at.offset(0.0, 0.3, 0.0), 10, b.radius * 0.4, 0.02);
            sound("minecraft:entity.warden.attack_impact", b.at, 0.9, 0.8);
            for p in players.iter().filter(|p| can_fight(p) && p.location.dimension == b.at.dimension) {
                if flat(&p.location, &b.at) <= b.radius && (p.location.y - b.at.y).abs() < 2.5 {
                    server::damage(p.id, b.damage, Some(b.by));
                }
            }
        }
    }

    /// The Hushed find somebody who is out at night: the further their story, the more often and the more of them.
    pub fn night(&mut self, p: &Player, peril: f64) {
        if self.rng.unit() > 0.09 * self.rules.hushed_at_night * peril {
            return;
        }
        let there = server::entities_near(p.location, 56.0).iter().filter(|e| e.kind.starts_with("saga:hush")).count();
        if there as f64 >= 5.0 * peril.max(1.0) {
            return;
        }
        let a = self.rng.unit() * TAU;
        let r = 18.0 + self.rng.unit() * 9.0;
        let middle = p.location.offset(a.cos() * r, 0.0, a.sin() * r);
        let Some(middle) = footing(&middle, 12) else { return };
        for k in 0..2 + (self.rng.unit() * 3.0 * peril.max(1.0)) as i32 {
            let kind = if k % 3 == 2 { "saga:hushed_archer" } else { "saga:hushed" };
            if let Some(l) = footing(&middle.offset(k as f64 * 1.5 - 2.0, 0.0, (k % 2) as f64 * 2.0), 4)
                && let Some(m) = self.spawn(kind, l, None, 1)
            {
                let _ = server::set_attack_target(m, Some(p.id));
            }
        }
        server::play_sound("minecraft:ambient.soul_sand_valley.mood", middle, 1.5, 0.8, Some(p.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wave_of_the_story_can_be_read() {
        assert_eq!(wave("saga:hushed*4 starred:butcher:2"), Some(vec![Comes::Mob("saga:hushed".into(), 4), Comes::Starred("butcher".into(), 2)]));
        for s in crate::story::Story::load().unwrap().stands {
            assert!(!s.waves.is_empty() && s.waves.iter().all(|w| wave(w).is_some()), "{}", s.id);
        }
    }
}
