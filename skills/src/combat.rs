//! The fighting skills, Taming and Acrobatics.
//!
//! Plugins cannot change how much damage a hit does (API 0.17), only stop it, so `settle`
//! gets there another way: a hit that should do more goes through, and the rest follows a
//! tick later, which the game counts as the same blow; a hit that should do less is stopped
//! and a smaller one done instead.

use crate::data::{Ability, Perk, Skill, bonus_damage, chance};
use crate::items::{Tool, base, durability, title, tool};
use crate::plugin::Skills;
use crate::util::{number_in, sound, uuid_in, uuid_snbt};
use crate::xp;
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// The rest of a hit that went through: all of it again, of which the game counts what is
/// more than it did.
struct Rest {
    target: i32,
    total: f32,
    attacker: i32,
    due: u64,
}

struct Bleed {
    target: i32,
    attacker: i32,
    each: f32,
    pulses: u32,
    next: u64,
}

#[derive(Default)]
pub struct State {
    rest: Vec<Rest>,
    bleeds: Vec<Bleed>,
    /// What last flew into an entity, for the damage it does right after.
    shot: Option<(i32, Tool, u64)>,
    /// Arrows that hit a mob and may be found on it.
    stuck: HashMap<i32, u32>,
    /// Bolts that bounced: how often each may still.
    bouncing: HashMap<i32, u32>,
    /// Animals a player offered something, checked for a new owner right after:
    /// (animal, player, until).
    courted: Vec<(i32, i32, u64)>,
    /// Arrows in the air: whether a crossbow shot them, and how fast they fly. The game
    /// does not tell more about an arrow at the moment it hits.
    flying: HashMap<i32, Flight>,
    /// When each wolf last ran back to its owner.
    wolves_moved: HashMap<i32, u64>,
    /// The last player to hit each player, and when.
    blows: HashMap<i32, (i32, u64)>,
}

#[derive(Default)]
struct Flight {
    /// None until it was looked at.
    bolt: Option<bool>,
    speed: Option<Vec3>,
}

/// Ticks between two drops of blood.
const BLEED_EVERY: u64 = 10;

fn boss(kind: &str) -> bool {
    matches!(base(kind), "wither" | "ender_dragon" | "warden" | "elder_guardian")
}

fn skill_of(t: Tool) -> Option<Skill> {
    Some(match t {
        Tool::Sword => Skill::Swords,
        Tool::Axe => Skill::Axes,
        Tool::Fist => Skill::Unarmed,
        Tool::Mace => Skill::Maces,
        Tool::Spear => Skill::Spears,
        Tool::Trident => Skill::Tridents,
        Tool::Bow => Skill::Archery,
        Tool::Crossbow => Skill::Crossbows,
        _ => return None,
    })
}

/// A target of a hit, player or mob.
struct Target {
    id: i32,
    kind: String,
    at: Location,
    health: f32,
    player: bool,
}

impl Skills {
    /// Makes a hit of `amount` do `new` instead.
    fn settle(&mut self, target: i32, amount: f32, new: f32, attacker: Option<i32>) -> Outcome {
        if new <= 0.0 {
            return Outcome::Cancel;
        }
        if new > amount + 0.05 {
            if let Some(attacker) = attacker {
                self.combat.rest.push(Rest { target, total: new, attacker, due: self.now + 1 });
            }
            return Outcome::Allow;
        }
        if new < amount - 0.05 {
            server::damage(target, new, attacker);
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn weapon(&mut self, target: i32, p: &Player, cause: &str) -> Tool {
        match base(cause) {
            "arrow" => match self.combat.shot {
                Some((t, kind, until)) if t == target && until >= self.now => kind,
                _ => match tool(p.held_item.as_ref().map(|i| i.id.as_str())) {
                    Tool::Crossbow => Tool::Crossbow,
                    _ => Tool::Bow,
                },
            },
            "trident" => Tool::Trident,
            "player_attack" | "mace_smash" | "spear" => tool(p.held_item.as_ref().map(|i| i.id.as_str())),
            _ => Tool::Other,
        }
    }

    /// A player hits something: the damage it should do.
    fn strike(&mut self, p: &Player, t: &Target, amount: f32, cause: &str) -> f32 {
        let weapon = self.weapon(t.id, p, cause);
        let Some(skill) = skill_of(weapon) else { return amount };
        if !self.may(p.id, skill) {
            return amount;
        }
        let level = self.level(p.id, skill);
        // Things that are not alive take what they take.
        let alive = t.player || xp::mob(&t.kind) > 0.0;
        if !alive {
            return amount;
        }
        let mut dmg = amount;
        // A weak swing (Java's attack cooldown) gets a weak bonus.
        let vigor = if matches!(weapon, Tool::Bow | Tool::Crossbow) { 1.0 } else { (amount / 3.0).clamp(0.2, 1.0) };
        let bonus = |perk: Perk| bonus_damage(perk, level, amount) * vigor;
        match weapon {
            Tool::Sword => {
                dmg += bonus(Perk::Stab);
                if self.roll(p.id, Perk::Rupture) {
                    self.bleed(p.id, t, Perk::Rupture.rank(level));
                }
                if self.trigger(p, Ability::SerratedStrikes) {
                    self.cleave(p, t, amount * 0.25, true);
                }
            }
            Tool::Axe => {
                dmg += bonus(Perk::AxeMastery);
                if self.trigger(p, Ability::SkullSplitter) {
                    self.cleave(p, t, amount * 0.5, false);
                }
                if t.player {
                    self.dent_armor(t.id, level);
                }
                if !wears_armor(t) && self.roll(p.id, Perk::GreaterImpact) {
                    dmg += 2.0 * vigor;
                    self.shove(p, t, 1.2);
                }
                if self.roll(p.id, Perk::CriticalStrikes) {
                    dmg *= if t.player { 1.5 } else { 2.0 };
                    self.note(p, "§cCritical strike!");
                    let _ = server::spawn_particle("minecraft:crit", t.at.offset(0.0, 1.0, 0.0), 12, Vec3::new(0.3, 0.4, 0.3), 0.2, None);
                }
            }
            Tool::Fist => {
                dmg += bonus(Perk::SteelArms);
                if self.trigger(p, Ability::Berserk) {
                    dmg *= 1.5;
                }
                if t.player {
                    self.disarm(p, t);
                }
            }
            Tool::Mace => {
                dmg += bonus(Perk::Crush);
                if self.roll(p.id, Perk::Cripple) {
                    let r = Perk::Cripple.rank(level) as u8;
                    server::add_effect(t.id, &Effect::new("minecraft:slowness", if t.player { 1 } else { 2 } + r as u32 / 2, r.div_ceil(2)));
                    self.note(p, "§7You cripple your target.");
                }
            }
            Tool::Spear => {
                dmg += bonus(Perk::SpearMastery);
                if self.roll(p.id, Perk::Momentum) {
                    p.add_effect("minecraft:speed", 2 + Perk::Momentum.rank(level) as u32 / 3, 1);
                }
            }
            Tool::Trident => dmg += bonus(Perk::Impale),
            Tool::Bow => {
                dmg += bonus(Perk::SkillShot);
                if t.player && self.roll(p.id, Perk::Daze) {
                    self.daze(p, t);
                    dmg += 2.0;
                }
                if !t.player && self.roll(p.id, Perk::ArrowRetrieval) {
                    *self.combat.stuck.entry(t.id).or_default() += 1;
                }
            }
            Tool::Crossbow => dmg += bonus(Perk::PoweredShot),
            _ => {}
        }
        if t.player || boss(&t.kind) || self.cfg.limit_break_pve {
            dmg += bonus(Perk::LimitBreak(skill));
        }
        self.combat_xp(p, skill, t, dmg);
        if self.cfg.mob_health && p.edition == Edition::Java && !t.player {
            let left = (t.health - dmg).max(0.0);
            if let Some(m) = server::get_entity(t.id) {
                p.send_action_bar(&health_text(&m.name.clone().unwrap_or_else(|| title(&t.kind)), left, m.max_health));
            }
        }
        dmg
    }

    /// Experience for the harm that is really done: no more than the target has left.
    fn combat_xp(&mut self, p: &Player, skill: Skill, t: &Target, dmg: f32) {
        let mut each = xp::mob(&t.kind);
        if t.player {
            each *= self.cfg.pvp_xp;
        }
        self.earn(p, skill, each * dmg.min(t.health).max(0.0) as f64);
    }

    fn note(&self, p: &Player, text: &str) {
        if self.players.get(&p.id).is_some_and(|o| o.prof.notices) {
            p.send_action_bar(text);
        }
    }

    // ----- what hits do -----

    /// The target loses blood for a while. A deeper cut takes the place of a lighter one.
    fn bleed(&mut self, attacker: i32, t: &Target, rank: usize) {
        if !t.player && matches!(base(&t.kind), "skeleton" | "stray" | "bogged" | "parched" | "wither_skeleton" | "iron_golem" | "blaze" | "slime" | "magma_cube" | "breeze" | "vex" | "shulker") {
            return;
        }
        let each = [0.5, 0.75, 1.0, 1.5][rank.clamp(1, 4) - 1] * if t.player { 0.5 } else { 1.0 };
        let next = self.now + BLEED_EVERY;
        if let Some(b) = self.combat.bleeds.iter_mut().find(|b| b.target == t.id) {
            if each >= b.each {
                (b.each, b.attacker) = (each, attacker);
            }
            b.pulses = 10;
            return;
        }
        self.combat.bleeds.push(Bleed { target: t.id, attacker, each, pulses: 10, next });
        if t.player {
            server::send_action_bar(t.id, "§4You are bleeding!");
        }
    }

    /// An ability hits what stands around the target too.
    fn cleave(&mut self, p: &Player, t: &Target, amount: f32, cut: bool) {
        let mut left = 5;
        for e in server::entities_near(t.at, 3.5) {
            if left == 0 {
                break;
            }
            if e.id == t.id || e.id == p.id || e.health <= 0.0 {
                continue;
            }
            if e.is_player() {
                if !self.may_hurt(p, e.id) {
                    continue;
                }
            } else if xp::mob(&e.kind) == 0.0 || self.owner_of(&e).is_some() || e.name.is_some() || matches!(base(&e.kind), "villager" | "wandering_trader") {
                // Pets, named mobs and villagers are never caught in it.
                continue;
            }
            left -= 1;
            let other = Target { id: e.id, kind: e.kind.clone(), at: e.location, health: e.health, player: e.is_player() };
            let skill = if cut { Skill::Swords } else { Skill::Axes };
            server::damage(e.id, amount.max(1.0), Some(p.id));
            self.combat_xp(p, skill, &other, amount);
            if cut {
                let r = self.rank(p.id, Perk::Rupture);
                self.bleed(p.id, &other, r);
            }
            let _ = server::spawn_particle("minecraft:sweep_attack", e.location.offset(0.0, 1.0, 0.0), 1, Vec3::new(0.0, 0.0, 0.0), 0.0, None);
        }
    }

    /// Whether a player may hurt another: the server allows it, and they are not friends.
    pub fn may_hurt(&self, p: &Player, other: i32) -> bool {
        server::game_rule("pvp").as_deref() != Some("false")
            && server::get_player(other).is_some_and(|o| matches!(o.game_mode, GameMode::Survival | GameMode::Adventure) && (self.cfg.friendly_fire || !self.parties.together(&p.uuid, &o.uuid)))
    }

    fn shove(&self, p: &Player, t: &Target, speed: f64) {
        let (dx, dz) = (t.at.x - p.location.x, t.at.z - p.location.z);
        let d = (dx * dx + dz * dz).sqrt().max(0.01);
        server::set_velocity(t.id, Vec3::new(dx / d * speed, 0.45, dz / d * speed));
    }

    fn dent_armor(&mut self, target: i32, level: f32) {
        let r = Perk::ArmorImpact.rank(level) as u32;
        let c = chance(Perk::ArmorImpact, level);
        for (i, s) in server::inventory(target).into_iter().enumerate().skip(36).take(4) {
            let Some(mut s) = s else { continue };
            let Some(max) = durability(&s.id) else { continue };
            if self.rng.hits(c) {
                // Armor is worn down by this, never broken.
                s.damage = (s.damage + 2 + r).min(max - 1);
                let _ = server::set_slot(target, i as u8, Some(&s));
            }
        }
    }

    fn disarm(&mut self, p: &Player, t: &Target) {
        if !self.roll(p.id, Perk::Disarm) {
            return;
        }
        let Some(v) = server::get_player(t.id) else { return };
        let Some(item) = v.held_item.clone() else { return };
        if self.roll(t.id, Perk::IronGrip) {
            v.send_message("§aYou hold on to what you have.");
            p.send_message(&format!("§c{} has a grip of iron.", v.name));
            return;
        }
        let Some(slot) = crate::util::hand_slot(&v, &item) else { return };
        if server::set_slot(v.id, slot, None).is_ok() {
            let Ok(dropped) = server::drop_item(&item, v.location.offset(0.0, 0.5, 0.0)) else {
                let _ = server::set_slot(v.id, slot, Some(&item));
                return;
            };
            // Out of their feet's reach: it would be back in their hand in half a second.
            let _ = server::merge_entity_data(dropped, "{PickupDelay:40s}");
            let (dx, dz) = (t.at.x - p.location.x, t.at.z - p.location.z);
            let d = (dx * dx + dz * dz).sqrt().max(0.01);
            server::set_velocity(dropped, Vec3::new(dx / d * 0.25, 0.3, dz / d * 0.25));
            v.send_message("§cYou have been disarmed!");
            self.note(p, "§aYou disarm your foe.");
        }
    }

    fn daze(&mut self, p: &Player, t: &Target) {
        if let Some(v) = server::get_player(t.id) {
            let mut l = v.location;
            l.pitch = if self.rng.hits(0.5) { -90.0 } else { 90.0 };
            v.teleport(l);
            v.add_effect("minecraft:nausea", 5, 0);
            v.send_action_bar("§5You are dazed!");
            self.note(p, "§5Target dazed.");
        }
    }

    // ----- hits on mobs -----

    /// Whose pet an animal is.
    pub fn owner_of(&self, e: &Entity) -> Option<String> {
        if !matches!(base(&e.kind), "wolf" | "cat" | "parrot" | "horse" | "donkey" | "mule" | "llama" | "trader_llama" | "nautilus" | "zombie_nautilus") {
            return None;
        }
        uuid_in(&server::entity_data(e.id)?, "Owner")
    }

    fn online(&self, uuid: &str) -> Option<i32> {
        self.players.iter().find(|(_, o)| o.uuid == uuid).map(|(id, _)| *id)
    }

    pub fn mob_hurt(&mut self, e: &Entity, amount: f32, cause: &str, attacker: Option<i32>) -> Outcome {
        if amount <= 0.0 || !self.on_here(e.location.dimension) {
            return Outcome::Allow;
        }
        if base(&e.kind) == "wolf" {
            if let Some(owner) = self.owner_of(e) {
                if let Some(id) = self.online(&owner) {
                    if let Some(o) = self.wolf_hurt(e, id, amount, cause, attacker) {
                        return o;
                    }
                }
            }
        }
        let t = Target { id: e.id, kind: e.kind.clone(), at: e.location, health: e.health, player: false };
        let new = self.hit_by(&t, amount, cause, attacker);
        self.settle(e.id, amount, new, attacker)
    }

    /// The damage a hit on a mob or player should do, whoever it is from.
    fn hit_by(&mut self, t: &Target, amount: f32, cause: &str, attacker: Option<i32>) -> f32 {
        let Some(by) = attacker else { return amount };
        if let Some(p) = server::get_player(by) {
            return if self.plays(&p) && p.id != t.id { self.strike(&p, t, amount, cause) } else { amount };
        }
        let Some(a) = server::get_entity(by).filter(|a| base(&a.kind) == "wolf") else { return amount };
        let Some(p) = self.owner_of(&a).and_then(|u| self.online(&u)).and_then(server::get_player) else { return amount };
        if !self.plays(&p) || !self.may(p.id, Skill::Taming) || !t.player && xp::mob(&t.kind) == 0.0 {
            return amount;
        }
        let level = self.level(p.id, Skill::Taming);
        let mut dmg = amount + bonus_damage(Perk::SharpenedClaws, level, amount);
        if t.player || boss(&t.kind) || self.cfg.limit_break_pve {
            dmg += bonus_damage(Perk::LimitBreak(Skill::Taming), level, amount);
        }
        if self.roll(p.id, Perk::Gore) {
            self.bleed(p.id, t, 2);
        }
        if self.roll(p.id, Perk::FastFood) {
            server::set_health(a.id, (a.health + dmg).min(a.max_health));
        }
        if self.roll(p.id, Perk::Pummel) {
            let (dx, dz) = (t.at.x - a.location.x, t.at.z - a.location.z);
            let d = (dx * dx + dz * dz).sqrt().max(0.01);
            server::set_velocity(t.id, Vec3::new(dx / d, 0.4, dz / d));
        }
        self.combat_xp(&p, Skill::Taming, t, dmg * 1.5);
        dmg
    }

    /// A tame wolf is hurt. Some when Taming decides what happens.
    fn wolf_hurt(&mut self, e: &Entity, owner: i32, amount: f32, cause: &str, attacker: Option<i32>) -> Option<Outcome> {
        let has = |s: &Self, perk| s.rank(owner, perk) > 0;
        match base(cause) {
            "fall" if has(self, Perk::EnvironmentallyAware) => return Some(Outcome::Cancel),
            "lava" | "cactus" | "in_fire" | "hot_floor" | "campfire" if has(self, Perk::EnvironmentallyAware) => {
                let before = self.combat.wolves_moved.insert(e.id, self.now);
                if before.is_none_or(|t| self.now > t + 100) {
                    if let Some(p) = server::get_player(owner).filter(|p| p.location.dimension == e.location.dimension) {
                        e.teleport(p.location);
                        p.send_message("§eYour wolf runs back to you.");
                        return Some(Outcome::Cancel);
                    }
                }
            }
            "magic" | "indirect_magic" | "wither" if has(self, Perk::HolyHound) => {
                server::set_health(e.id, (e.health + amount).min(e.max_health));
                let _ = server::spawn_particle("minecraft:heart", e.location.offset(0.0, 1.0, 0.0), 3, Vec3::new(0.3, 0.3, 0.3), 0.0, None);
                return Some(Outcome::Cancel);
            }
            "explosion" | "player_explosion" if has(self, Perk::ShockProof) => return Some(self.settle(e.id, amount, amount / 6.0, attacker)),
            _ => {}
        }
        if has(self, Perk::ThickFur) {
            return Some(self.settle(e.id, amount, amount / 2.0, attacker));
        }
        None
    }

    pub fn mob_died(&mut self, e: &Entity) {
        self.combat.bleeds.retain(|b| b.target != e.id);
        self.combat.rest.retain(|r| r.target != e.id);
        if let Some(n) = self.combat.stuck.remove(&e.id) {
            let _ = server::drop_item(&ItemStack::new("minecraft:arrow", n.min(64) as u8), e.location);
        }
    }

    // ----- hits on players -----

    pub fn player_hurt(&mut self, p: &Player, amount: f32, cause: &str, attacker: Option<i32>) -> Outcome {
        if amount <= 0.0 || !self.on_here(p.location.dimension) {
            return Outcome::Allow;
        }
        if self.players.get(&p.id).is_some_and(|o| o.prof.god) {
            return Outcome::Cancel;
        }
        if let Some(by) = attacker.filter(|a| *a != p.id) {
            if server::get_player(by).is_some_and(|b| !self.cfg.friendly_fire && self.parties.together(&b.uuid, &p.uuid)) {
                return Outcome::Cancel;
            }
            if self.players.contains_key(&by) {
                self.combat.blows.insert(p.id, (by, self.now));
            }
        }
        let c = base(cause);
        let plays = self.plays(p);
        let mut new = amount;
        if plays && c == "fall" {
            return self.landed(p, amount);
        }
        if plays && c.contains("explosion") && self.gather.blasts.iter().any(|b| b.0 == p.id) {
            // Demolitions Expertise: a quarter less for each rank.
            new *= 1.0 - 0.25 * self.rank(p.id, Perk::DemolitionsExpertise) as f32;
        }
        if plays && c == "arrow" && p.held_item.is_none() && self.roll(p.id, Perk::ArrowDeflect) {
            self.note(p, "§aYou bat the arrow away.");
            server::play_sound("minecraft:item.shield.block", p.location, 0.7, 1.5, None);
            return Outcome::Cancel;
        }
        let t = Target { id: p.id, kind: "minecraft:player".into(), at: p.location, health: p.health, player: true };
        new = self.hit_by(&t, new, cause, attacker);
        if let Some(by) = attacker.filter(|a| plays && *a != p.id && !c.contains("explosion")) {
            let foe = server::get_entity(by);
            if self.roll(p.id, Perk::Dodge) {
                new /= 2.0;
                self.note(p, "§aYou dodge!");
                let _ = server::spawn_particle("minecraft:poof", p.location.offset(0.0, 1.0, 0.0), 6, Vec3::new(0.3, 0.4, 0.3), 0.02, None);
                // Mobs only: two friends could hit each other all day.
                if foe.as_ref().is_some_and(|f| !f.is_player()) {
                    self.earn(p, Skill::Acrobatics, 120.0 * amount.min(p.health) as f64);
                }
            }
            if tool(p.held_item.as_ref().map(|i| i.id.as_str())) == Tool::Sword && !c.contains("arrow") && c != "trident" && self.roll(p.id, Perk::CounterAttack) {
                if let Some(f) = foe.filter(|f| f.location.distance(&p.location) < 6.0 && f.health > 0.0) {
                    server::damage(f.id, amount / 2.0, Some(p.id));
                    self.note(p, "§aYou strike back!");
                }
            }
        }
        self.settle(p.id, amount, new, attacker)
    }

    /// A player hits the ground.
    fn landed(&mut self, p: &Player, amount: f32) -> Outcome {
        if !self.may(p.id, Skill::Acrobatics) {
            return Outcome::Allow;
        }
        let at = p.block_pos();
        let Some(o) = self.players.get_mut(&p.id) else { return Outcome::Allow };
        // Jumping off the same ledge again and again teaches nothing.
        let known = o.landings.iter().filter(|l| l.dimension == at.dimension && (l.x - at.x).abs() <= 2 && (l.y - at.y).abs() <= 2 && (l.z - at.z).abs() <= 2).count();
        o.landings.push_back(at);
        if o.landings.len() > 20 {
            o.landings.pop_front();
        }
        let worth = if known >= 3 { 0.0 } else { 1.0 };
        let perk = if p.sneaking { Perk::GracefulRoll } else { Perk::Roll };
        let less = if p.sneaking { 14.0 } else { 7.0 };
        let new = (amount - less).max(0.0);
        // A roll that would not save them is no roll.
        if new < p.health && self.roll(p.id, perk) {
            self.note(p, if p.sneaking { "§aYou roll gracefully!" } else { "§aYou roll!" });
            sound(p, "minecraft:entity.player.attack.sweep", 0.4, 0.6);
            self.earn(p, Skill::Acrobatics, worth * 80.0 * amount as f64);
            return self.settle(p.id, amount, new, None);
        }
        // Only falls they live through count.
        if amount < p.health {
            self.earn(p, Skill::Acrobatics, worth * 120.0 * amount as f64);
        }
        Outcome::Allow
    }

    pub fn player_died(&mut self, p: &Player) {
        self.combat.bleeds.retain(|b| b.target != p.id);
        self.combat.rest.retain(|r| r.target != p.id);
        let (loss, steal) = (self.cfg.death_loss / 100.0, self.cfg.death_steal / 100.0);
        if loss <= 0.0 && steal <= 0.0 || !server::has_permission(p.id, "skills.limits.death") {
            return;
        }
        let killer = self.combat.blows.remove(&p.id).filter(|b| b.1 + 100 >= self.now && self.players.contains_key(&b.0)).map(|b| b.0);
        let Some(o) = self.players.get_mut(&p.id) else { return };
        let (mut lost, mut taken) = (0, Vec::new());
        for s in Skill::ALL {
            let l = o.prof.levels[s.i()];
            let gone = (l as f64 * loss) as u32;
            let stolen = if killer.is_some() { (l as f64 * steal) as u32 } else { 0 };
            o.prof.levels[s.i()] = l - (gone + stolen).min(l);
            lost += gone + stolen;
            taken.push((s, stolen));
        }
        o.prof.dirty = true;
        if lost > 0 {
            p.send_message(&format!("§cYou lost {lost} skill levels."));
        }
        if let Some(k) = killer {
            if let Some(o) = self.players.get_mut(&k) {
                let sum: u32 = taken.iter().map(|t| t.1).sum();
                for (s, n) in taken {
                    o.prof.levels[s.i()] += n;
                }
                o.prof.dirty = true;
                if sum > 0 {
                    server::send_message(k, &format!("§aYou took {sum} skill levels from {}.", p.name));
                }
            }
        }
    }

    // ----- projectiles -----

    /// An arrow left a bow.
    pub fn arrow_flies(&mut self, e: &Entity) {
        self.combat.flying.insert(e.id, Flight::default());
    }

    fn arrows_tick(&mut self) {
        self.combat.flying.retain(|&id, f| {
            let Some(v) = server::velocity(id) else { return false };
            let bolt = *f.bolt.get_or_insert_with(|| server::entity_data(id).is_some_and(|d| d.contains("weapon: {id: \"minecraft:crossbow\"") || d.contains("weapon:{id:\"minecraft:crossbow\"")));
            f.speed = bolt.then_some(v);
            // One that lies still has landed.
            v.x * v.x + v.y * v.y + v.z * v.z > 1e-4
        });
    }

    pub fn projectile_landed(&mut self, e: &Entity, shooter: Option<i32>, hit: &ProjectileHit) {
        let Some(p) = shooter.and_then(server::get_player).filter(|p| self.plays(p)) else { return };
        let kind = base(&e.kind);
        if kind == "fishing_bobber" {
            if let ProjectileHit::Entity(t) = hit {
                self.hooked(&p, t);
            }
            return;
        }
        if !matches!(kind, "arrow" | "spectral_arrow" | "trident") {
            return;
        }
        let flight = self.combat.flying.remove(&e.id).unwrap_or_default();
        let weapon = if kind == "trident" {
            Tool::Trident
        } else if flight.bolt.unwrap_or_else(|| tool(p.held_item.as_ref().map(|i| i.id.as_str())) == Tool::Crossbow) {
            Tool::Crossbow
        } else {
            Tool::Bow
        };
        match hit {
            ProjectileHit::Entity(t) => self.combat.shot = Some((t.id, weapon, self.now + 1)),
            ProjectileHit::Block(b) if weapon == Tool::Crossbow => {
                if let Some(v) = flight.speed {
                    self.bounce(&p, e, *b, v);
                }
            }
            _ => {}
        }
    }

    /// Trick Shot: the bolt leaves the block again, mirrored.
    fn bounce(&mut self, p: &Player, e: &Entity, block: BlockPos, v: Vec3) {
        let left = self.combat.bouncing.remove(&e.id).unwrap_or(self.rank(p.id, Perk::TrickShot) as u32);
        if left == 0 {
            return;
        }
        let speed = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
        if speed < 0.5 {
            return;
        }
        // Where the bolt came from, seen from the block's middle: the side it hit.
        let c = block.center();
        let (x, y, z) = (e.location.x - v.x / speed * 0.3 - c.x, e.location.y - v.y / speed * 0.3 - c.y, e.location.z - v.z / speed * 0.3 - c.z);
        let (ax, ay, az) = (x.abs(), y.abs(), z.abs());
        let mut out = Vec3::new(v.x, v.y, v.z);
        let mut from = e.location;
        if ax >= ay && ax >= az {
            out.x = -v.x;
            from.x = c.x + x.signum() * 0.6;
        } else if ay >= az {
            out.y = -v.y;
            from.y = c.y + y.signum() * 0.6;
        } else {
            out.z = -v.z;
            from.z = c.z + z.signum() * 0.6;
        }
        let k = 0.8;
        let Some(owner) = uuid_snbt(&p.uuid) else { return };
        // A bounced bolt cannot be picked up: the first one still can.
        let data = format!(
            "{{Owner:{owner},Motion:[{:.4}d,{:.4}d,{:.4}d],pickup:0b,shot_from_crossbow:1b,weapon:{{id:\"minecraft:crossbow\",count:1}}}}",
            out.x * k,
            out.y * k,
            out.z * k
        );
        if let Ok(id) = server::spawn_entity("minecraft:arrow", from, Some(&data)) {
            if self.combat.bouncing.len() > 200 {
                self.combat.bouncing.clear();
            }
            self.combat.bouncing.insert(id, left - 1);
        }
    }

    // ----- Taming -----

    /// A right-click on an animal: Beast Lore, or food that may tame it. True when the
    /// click is used up.
    pub fn animal_click(&mut self, p: &Player, e: &Entity) -> bool {
        if xp::taming(&e.kind).is_some() || matches!(base(&e.kind), "wolf" | "cat") {
            let bone = p.held_item.as_ref().is_some_and(|i| base(&i.id) == "bone");
            if p.sneaking && bone && self.rank(p.id, Perk::BeastLore) > 0 {
                self.beast_lore(p, e);
                return true;
            }
            if self.may(p.id, Skill::Taming) && self.owner_of(e).is_none() {
                // Horses take a while to give in; the rest know at once.
                let wait = if matches!(base(&e.kind), "horse" | "donkey" | "mule" | "llama" | "trader_llama") { 600 } else { 5 };
                self.combat.courted.retain(|c| c.0 != e.id);
                self.combat.courted.push((e.id, p.id, self.now + wait));
            }
        }
        false
    }

    fn beast_lore(&mut self, p: &Player, e: &Entity) {
        let data = server::entity_data(e.id).unwrap_or_default();
        let owner = uuid_in(&data, "Owner").map(|u| self.online(&u).and_then(server::get_player).map(|o| o.name).or_else(|| crate::store::Profile::name_of(&u)).unwrap_or("someone".into()));
        p.send_message(&format!("§6§l{}", e.name.clone().unwrap_or_else(|| title(&e.kind))));
        p.send_message(&format!("§eHealth: §f{:.0}§7/§f{:.0}", e.health, e.max_health));
        p.send_message(&format!("§eOwner: §f{}", owner.unwrap_or("nobody".into())));
        if matches!(base(&e.kind), "horse" | "donkey" | "mule") {
            let attr = |name: &str| {
                let at = data.find(&format!("minecraft:{name}"))?;
                let from = data[..at].rfind('{')?;
                let to = at + data[at..].find('}')?;
                number_in(&data[from..to], "base")
            };
            if let Some(s) = attr("movement_speed") {
                p.send_message(&format!("§eSpeed: §f{:.1} blocks a second", s * 43.17));
            }
            if let Some(j) = attr("jump_strength") {
                p.send_message(&format!("§eJump: §f{:.1} blocks", -0.1817 * j.powi(3) + 3.6897 * j * j + 2.1281 * j - 0.3439));
            }
        }
    }

    /// Call of the Wild: food in a sneaking player's hand calls an animal that is theirs.
    pub fn call_of_the_wild(&mut self, p: &Player, item: Option<&ItemStack>) -> bool {
        let Some(item) = item else { return false };
        let (kind, cost) = match base(&item.id) {
            "bone" => ("wolf", 10u32),
            "cod" => ("cat", 10),
            "apple" => ("horse", 10),
            _ => return false,
        };
        if self.rank(p.id, Perk::CallOfTheWild) == 0 {
            return false;
        }
        if (item.count as u32) < cost {
            p.send_action_bar(&format!("§7You need {cost} to call a {kind}."));
            // Raw cod and apples are food first.
            return kind == "wolf";
        }
        let near = server::entities_near(p.location, 40.0);
        let limit = if kind == "horse" { 1 } else { 2 };
        let mine = near.iter().filter(|e| base(&e.kind) == kind && self.owner_of(e).as_deref() == Some(&p.uuid)).count();
        if mine >= limit {
            p.send_action_bar(&format!("§cYou have enough {}s around you.", kind));
            return true;
        }
        let Some(owner) = uuid_snbt(&p.uuid) else { return false };
        let data = if kind == "horse" {
            let speed = 0.15 + self.rng.float() * 0.17;
            let jump = 0.5 + self.rng.float() * 0.4;
            format!(
                "{{Owner:{owner},Tame:1b,Variant:{},attributes:[{{id:\"minecraft:movement_speed\",base:{speed:.4}d}},{{id:\"minecraft:jump_strength\",base:{jump:.4}d}}]}}",
                self.rng.range(0, 6)
            )
        } else {
            format!("{{Owner:{owner}}}")
        };
        let yaw = (p.location.yaw as f64).to_radians();
        let at = p.location.offset(-yaw.sin() * 1.5, 0.2, yaw.cos() * 1.5);
        let at = if base(&server::get_block(at.block())) == "air" { at } else { p.location };
        match server::spawn_entity(&format!("minecraft:{kind}"), at, Some(&data)) {
            Ok(_) => {
                server::take_item(p.id, &item.id, cost);
                p.send_message(&format!("§aA {kind} answers your call."));
                server::play_sound("minecraft:entity.wolf.howl", p.location, if kind == "wolf" { 0.7 } else { 0.0 }, 1.0, None);
            }
            Err(e) => p.send_message(&format!("§cNothing answers: {e}")),
        }
        true
    }

    // ----- each tick -----

    pub fn combat_tick(&mut self) {
        let now = self.now;
        if !self.combat.rest.is_empty() {
            let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.combat.rest).into_iter().partition(|r| r.due <= now);
            self.combat.rest = later;
            for r in due {
                server::damage(r.target, r.total, Some(r.attacker));
            }
        }
        if !self.combat.bleeds.is_empty() {
            self.combat.bleeds.retain_mut(|b| {
                if b.next > now {
                    return true;
                }
                let Some(e) = server::get_entity(b.target).filter(|e| e.health > 0.0) else { return false };
                let _ = server::spawn_particle("minecraft:block{block_state:\"minecraft:redstone_block\"}", e.location.offset(0.0, 0.8, 0.0), 6, Vec3::new(0.2, 0.3, 0.2), 0.0, None);
                if e.health > b.each {
                    // Blood loss: it goes past armor and does not shield from the next blow.
                    server::set_health(b.target, e.health - b.each);
                } else {
                    server::damage(b.target, 1000.0, Some(b.attacker));
                }
                b.next = now + BLEED_EVERY;
                b.pulses -= 1;
                b.pulses > 0
            });
        }
        self.arrows_tick();
        if now % 5 == 0 && !self.combat.courted.is_empty() {
            for (animal, id, until) in std::mem::take(&mut self.combat.courted) {
                let Some(e) = server::get_entity(animal) else { continue };
                match self.owner_of(&e) {
                    Some(o) => {
                        if self.players.get(&id).is_some_and(|p| p.uuid == o) {
                            if let (Some(p), Some(x)) = (server::get_player(id), xp::taming(&e.kind)) {
                                self.earn(&p, Skill::Taming, x);
                            }
                        }
                    }
                    None if until > now => self.combat.courted.push((animal, id, until)),
                    None => {}
                }
            }
        }
        if now % 1200 == 0 {
            self.combat.wolves_moved.retain(|_, t| *t + 200 > now);
            self.combat.stuck.retain(|id, _| server::get_entity(*id).is_some());
        }
    }
}

fn wears_armor(t: &Target) -> bool {
    if t.player {
        return server::inventory(t.id).iter().skip(36).take(4).any(Option::is_some);
    }
    server::entity_data(t.id).is_some_and(|d| ["_helmet", "_chestplate", "_leggings", "_boots"].iter().any(|a| d.contains(a)))
}

/// `Zombie ❤❤❤❤❤❤❤❤❤❤ 12`.
pub fn health_text(name: &str, health: f32, max: f32) -> String {
    let full = (health / max.max(1.0) * 10.0).ceil().clamp(0.0, 10.0) as usize;
    format!("§f{name} §c{}§8{} §f{:.0}", "❤".repeat(full), "❤".repeat(10 - full), health.ceil())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_shows_in_hearts() {
        assert_eq!(health_text("Cow", 5.0, 10.0), "§fCow §c❤❤❤❤❤§8❤❤❤❤❤ §f5");
        assert_eq!(health_text("Cow", 0.0, 10.0), "§fCow §c§8❤❤❤❤❤❤❤❤❤❤ §f0");
        assert!(health_text("Cow", 0.3, 10.0).starts_with("§fCow §c❤§8"));
    }

    #[test]
    fn weapons_have_skills() {
        assert_eq!(skill_of(Tool::Spear), Some(Skill::Spears));
        assert_eq!(skill_of(Tool::Pickaxe), None);
    }
}
