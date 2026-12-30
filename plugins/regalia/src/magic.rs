//! What sets, talismans and spells do.

use crate::ID;
use crate::config::Config;
use crate::rng::Rng;
use crate::things::{Charm, Kind, SPELLS, Set, Spell, THINGS, focus, of, spell_name};
use crate::wearer::{Known, whole_set};
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::collections::{HashMap, HashSet};

/// How far the Gatherer's Knot reaches, in blocks.
const GATHERS: f64 = 7.0;
/// Caves begin below this, for essences and the Mole's Claw.
pub const DEEP: f64 = 45.0;
const HIGH: f64 = 110.0;
/// How long the ward of the Aegis Set takes to come back, in ticks.
const WARD: u64 = 15 * 20;
const IDOL: u64 = 8 * 20;
const PHOENIX: u64 = 20 * 60 * 20;
/// How much focus comes back in a tick.
const FOCUS: f64 = 0.25;
/// How long after they step out of the shade their first blow still counts double, in ticks.
const FROM_SHADE: u64 = 20;

/// A change to one of a player's attributes, by the game's own `/attribute`.
struct Mod {
    name: &'static str,
    attribute: &'static str,
    amount: f64,
    how: &'static str,
}

static MODS: [Mod; 4] = [
    Mod { name: "roamer", attribute: "movement_speed", amount: 0.12, how: "add_multiplied_base" },
    Mod { name: "aegis", attribute: "max_health", amount: 4.0, how: "add_value" },
    Mod { name: "heartwood", attribute: "max_health", amount: 6.0, how: "add_value" },
    Mod { name: "anchor", attribute: "knockback_resistance", amount: 1.0, how: "add_value" },
];

/// A player who is here.
#[derive(Default)]
pub struct Wearer {
    pub known: Known,
    /// The set they wear all of and have learnt.
    pub set: Option<Set>,
    mods: u8,
    focus: f64,
    focus_at: u64,
    ward_from: u64,
    idol_from: u64,
    /// They sneak in the Shade Set.
    hidden: bool,
    shade_until: u64,
    hushed_until: u64,
    /// Monsters that are marked on their bar.
    hunters: HashSet<i32>,
    /// We let them fly, to hear of the second jump.
    flight: bool,
}

pub struct Magic {
    pub rules: Config,
    pub rng: Rng,
    pub now: u64,
    pub wearers: HashMap<i32, Wearer>,
    /// We are hurting somebody ourselves.
    striking: bool,
    /// Items that must stay where they are, or need not: whether the knot may move them.
    loose: HashMap<i32, bool>,
}

pub fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(&format!("minecraft:{id}"), at, volume, pitch, None);
}

pub fn particles(id: &str, at: Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(&format!("minecraft:{id}"), at, count, Vec3::new(spread, spread, spread), speed, None);
}

fn effect(whom: i32, id: &str, ticks: i32, amplifier: u8, particles: bool) {
    server::add_effect(whom, &Effect { id: format!("minecraft:{id}"), amplifier, duration: ticks, particles });
}

/// Mobs that powers are meant for. Animals, villagers and pets have nothing to fear.
pub fn hostile(e: &Entity) -> bool {
    e.health > 0.0 && fierce(&e.kind)
}

fn fierce(kind: &str) -> bool {
    const FRIENDS: &[&str] = &[
        "player", "villager", "wandering_trader", "iron_golem", "copper_golem", "snow_golem", "armor_stand", "mannequin", "wolf", "cat", "ocelot", "parrot", "horse", "donkey", "mule", "camel",
        "llama", "trader_llama", "allay", "happy_ghast", "strider", "skeleton_horse", "zombie_horse", "mooshroom", "axolotl", "fox", "nautilus", "zombie_nautilus", "bee", "cow", "sheep", "pig",
        "chicken", "goat", "rabbit", "turtle", "panda", "polar_bear", "armadillo", "sniffer", "dolphin", "frog", "tadpole", "squid", "glow_squid", "bat", "cod", "salmon", "pufferfish",
        "tropical_fish",
    ];
    // Townsfolk has people and guards of its own, and Wilderkin animals.
    let others = ["townsfolk:", "wilderkin:"].iter().any(|p| kind.starts_with(p));
    !others && !FRIENDS.contains(&kind.strip_prefix("minecraft:").unwrap_or(kind))
}

fn heal(p: &Player, by: f32) {
    if p.health > 0.0 && p.health < p.max_health {
        server::set_health(p.id, (p.health + by).min(p.max_health));
    }
}

fn middle(l: &Location) -> Location {
    l.offset(0.0, 0.9, 0.0)
}

fn plays(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure)
}

/// The essence a monster leaves, by where it died.
pub fn essence_at(kind: &str, dimension: Dimension, y: f64, wet: bool) -> &'static str {
    match (dimension, kind) {
        (Dimension::Nether, _) => "ember",
        (Dimension::TheEnd, _) => "void",
        (_, "minecraft:phantom" | "minecraft:breeze") => "gale",
        _ if wet => "tide",
        _ if y < DEEP => "stone",
        _ if y >= HIGH => "gale",
        _ => "wild",
    }
}

fn key(p: &Player) -> String {
    format!("known/{}", p.uuid)
}

impl Wearer {
    pub fn has(&self, c: Charm) -> bool {
        self.known.wears(c)
    }

    fn focus(&self, now: u64) -> f64 {
        (self.focus + now.saturating_sub(self.focus_at) as f64 * FOCUS).min(100.0)
    }

    fn unseen(&self, now: u64) -> bool {
        self.hidden || self.hushed_until > now
    }

    /// Whether the beat has anything to do for them.
    fn busy(&self) -> bool {
        self.set.is_some() || !self.hunters.is_empty() || [Charm::Knot, Charm::Coal, Charm::Claw].iter().any(|c| self.has(*c))
    }
}

impl Magic {
    pub fn new(rules: Config, rng: Rng) -> Magic {
        Magic { rules, rng, now: server::current_tick(), wearers: HashMap::new(), striking: false, loose: HashMap::new() }
    }

    pub fn arrives(&mut self, p: &Player) {
        let known = storage::get(&key(p)).map(|t| Known::read(&t)).unwrap_or_default();
        self.wearers.insert(p.id, Wearer { known, focus: 100.0, focus_at: self.now, ..Wearer::default() });
        // A server that stopped short may have left some on them.
        for m in &MODS {
            let _ = server::run_quietly(&format!("attribute {} minecraft:{} modifier remove {ID}:{}", p.uuid, m.attribute, m.name));
        }
        self.look_over(p);
        self.travels(p);
    }

    /// Back from the dead, and so without anything that was on their attributes.
    pub fn reborn(&mut self, p: &Player) {
        let w = self.at(p);
        (w.mods, w.flight, w.hidden) = (0, false, false);
        self.look_over(p);
    }

    pub fn leaves(&mut self, p: &Player) {
        if let Some(w) = self.wearers.remove(&p.id) {
            strip(p, &w);
        }
    }

    /// Takes everything off that would stay on them without us.
    pub fn stop(&mut self) {
        for p in server::online_players() {
            if let Some(w) = self.wearers.remove(&p.id) {
                strip(&p, &w);
                if w.flight {
                    p.allow_flight(false);
                }
                w.hunters.iter().for_each(|h| p.remove_mark(&format!("hunter{h}")));
            }
        }
    }

    pub fn save(&self, p: &Player) {
        if let Some(w) = self.wearers.get(&p.id)
            && let Err(e) = storage::set(&key(p), w.known.write())
        {
            warn!("what {} knows cannot be saved: {e}", p.name);
        }
    }

    pub fn at(&mut self, p: &Player) -> &mut Wearer {
        if !self.wearers.contains_key(&p.id) {
            self.arrives(p);
        }
        self.wearers.entry(p.id).or_default()
    }

    /// Remembers where they have been.
    pub fn travels(&mut self, p: &Player) {
        let k = &mut self.at(p).known;
        let was = (k.nether, k.end);
        k.nether |= p.location.dimension == Dimension::Nether;
        k.end |= p.location.dimension == Dimension::TheEnd;
        if was != (k.nether, k.end) {
            self.save(p);
        }
        self.look_over(p);
    }

    /// Looks at what they wear, and puts on or takes off what goes with it.
    pub fn look_over(&mut self, p: &Player) {
        let worn: Vec<Option<String>> = server::inventory(p.id).into_iter().skip(36).take(4).map(|i| i.map(|i| i.id)).collect();
        let resting = !self.rules.powers.not_in.is_empty() && self.rules.powers.not_in.contains(&p.location.dimension.id());
        let Some(w) = self.wearers.get_mut(&p.id) else { return };
        let set = whole_set(&worn).filter(|s| !resting && w.known.knows(of(Kind::Set(*s))));
        if set != w.set {
            w.set = set;
            if let Some(s) = set {
                w.ward_from = self.now + 40;
                p.play_sound("minecraft:block.beacon.power_select");
                p.send_action_bar(&format!("§dThe {} wakes", THINGS[of(Kind::Set(s))].name));
                crate::advancements::wakes(p, s);
            }
        }
        if set != Some(Set::Shade) {
            w.hidden = false;
        }
        let want = [set == Some(Set::Roamer), set == Some(Set::Aegis), !resting && w.has(Charm::Heartwood), !resting && w.has(Charm::Anchor)];
        for (i, m) in MODS.iter().enumerate() {
            let on = w.mods >> i & 1 == 1;
            if on == want[i] {
                continue;
            }
            let end = if want[i] { format!("add {ID}:{} {} {}", m.name, m.amount, m.how) } else { format!("remove {ID}:{}", m.name) };
            if let Err(e) = server::run_quietly(&format!("attribute {} minecraft:{} modifier {end}", p.uuid, m.attribute)) {
                warn!("{} of {} cannot be changed: {e}", m.attribute, p.name);
            }
            w.mods ^= 1 << i;
        }
        // Whoever has fewer hearts now has no more life than they hold.
        if set != Some(Set::Gale) && w.flight {
            w.flight = false;
            if plays(p) {
                p.allow_flight(false);
            }
        }
    }

    fn strike(&mut self, p: &Player, whom: i32, harm: f32) {
        self.striking = true;
        server::damage(whom, harm * self.rules.powers.strength, Some(p.id));
        self.striking = false;
    }

    // ---------- blows ----------

    /// A player is about to be hurt.
    pub fn hurt(&mut self, p: &Player, amount: f32, cause: &str, attacker: Option<i32>) -> DamageOutcome {
        let now = self.now;
        if self.striking || amount <= 0.0 {
            return DamageOutcome::Allow;
        }
        let shot = ["arrow", "trident", "thrown", "mob_projectile", "fireball", "wither_skull", "spit", "wind_charge"].iter().any(|s| cause.contains(s));
        let luck = shot && self.rng.chance(0.4);
        let Some(w) = self.wearers.get_mut(&p.id) else { return DamageOutcome::Allow };
        if luck && w.has(Charm::Feather) {
            particles("small_gust", middle(&p.location), 3, 0.5, 0.0);
            sound("entity.breeze.deflect", p.location, 0.7, 1.4);
            return DamageOutcome::Cancel;
        }
        let Some(by) = attacker.filter(|a| *a != p.id) else { return DamageOutcome::Allow };
        let warded = w.set == Some(Set::Aegis) && w.ward_from <= now;
        if warded {
            w.ward_from = now + WARD;
        }
        let briar = w.set == Some(Set::Briar) && !shot;
        let idol = w.has(Charm::Idol) && w.idol_from <= now;
        let foe = if briar || idol { server::get_entity(by).filter(|e| hostile(e) || self.rules.powers.players && e.is_player()) } else { None };
        if idol && foe.is_some() {
            w.idol_from = now + IDOL;
            self.throw_back(p);
        }
        if briar && let Some(e) = &foe {
            self.strike(p, e.id, 3.0);
            particles("crit", middle(&e.location), 6, 0.3, 0.1);
        }
        if warded {
            particles("enchanted_hit", middle(&p.location), 30, 0.7, 0.3);
            sound("block.amethyst_block.break", p.location, 1.0, 0.7);
            p.send_action_bar("§bYour ward swallows the blow");
            return DamageOutcome::Cancel;
        }
        DamageOutcome::Allow
    }

    fn throw_back(&mut self, p: &Player) {
        let l = p.location;
        for e in server::entities_near(middle(&l), 5.0).iter().filter(|e| hostile(e)) {
            let (dx, dz) = (e.location.x - l.x, e.location.z - l.z);
            let far = dx.hypot(dz).max(0.3);
            server::add_velocity(e.id, Vec3::new(dx / far * 1.1, 0.45, dz / far * 1.1));
        }
        particles("electric_spark", middle(&l), 40, 0.8, 0.6);
        sound("entity.lightning_bolt.impact", l, 0.6, 1.3);
    }

    /// A mob or a player is about to be hurt by somebody.
    pub fn strikes(&mut self, whom: &Entity, amount: f32, cause: &str, attacker: Option<i32>) -> DamageOutcome {
        if self.striking || amount <= 0.0 {
            return DamageOutcome::Allow;
        }
        let Some((id, w)) = attacker.and_then(|a| Some((a, self.wearers.get_mut(&a)?))) else { return DamageOutcome::Allow };
        let mut more = 1.0;
        if w.set == Some(Set::Shade) && (w.hidden || w.shade_until > self.now) && !(whom.is_player() && !self.rules.powers.players) {
            // Only the first one.
            (w.hidden, w.shade_until) = (false, 0);
            more *= 2.0;
            particles("large_smoke", middle(&whom.location), 10, 0.3, 0.05);
            sound("entity.player.attack.crit", whom.location, 1.0, 0.6);
        }
        if w.has(Charm::Knuckle) && cause.contains("player_attack") && server::get_player(id).is_some_and(|p| p.health < p.max_health / 2.0) {
            more *= 1.4;
        }
        if more > 1.0 { DamageOutcome::Change(amount * more) } else { DamageOutcome::Allow }
    }

    /// A player would die now.
    pub fn dies(&mut self, p: &Player) -> DyingOutcome {
        let time = server::game_time();
        let Some(w) = self.wearers.get_mut(&p.id).filter(|w| w.has(Charm::Phoenix) && w.known.phoenix <= time) else { return DyingOutcome::Allow };
        w.known.phoenix = time + PHOENIX;
        self.save(p);
        particles("flame", middle(&p.location), 60, 0.4, 0.2);
        sound("item.firecharge.use", p.location, 1.0, 0.6);
        effect(p.id, "fire_resistance", 200, 0, true);
        p.send_message("§6The phoenix ash flares up, and you live. It needs 20 minutes to gather itself.");
        crate::advancements::give(p, "phoenix");
        DyingOutcome::Save(8.0)
    }

    /// Somebody's foe fell.
    pub fn fallen(&mut self, e: &Entity, p: &Player) {
        if !fierce(&e.kind) {
            return;
        }
        let great = e.max_health >= self.rules.essences.great;
        if self.wearers.get(&p.id).is_some_and(|w| w.has(Charm::Bloodroot)) {
            heal(p, 2.0);
        }
        let count = if great { self.rng.between(4, 6) } else { self.rng.chance(self.rules.essences.monsters) as u8 };
        if count > 0 {
            let wet = server::get_fluid(e.location.block()).is_some_and(|f| f.id.contains("water"));
            let essence = essence_at(&e.kind, e.location.dimension, e.location.y, wet);
            if let Err(why) = server::drop_item(&ItemStack::new(&format!("{ID}:{essence}_essence"), count), e.location.offset(0.0, 0.4, 0.0)) {
                warn!("no essence for {}: {why}", e.kind);
            }
        }
        if great {
            let w = self.at(p);
            w.known.great += 1;
            self.save(p);
        }
    }

    // ---------- being seen ----------

    /// A mob goes after a player. False: it had better not.
    pub fn may_hunt(&mut self, mob: &Entity, player: i32) -> bool {
        let now = self.now;
        let Some(w) = self.wearers.get_mut(&player) else { return true };
        let shy = matches!(mob.kind.as_str(), "minecraft:creeper" | "minecraft:phantom");
        // (A great foe is not fooled.)
        if shy && w.has(Charm::Whisker) || w.unseen(now) && mob.max_health < self.rules.essences.great {
            return false;
        }
        if w.has(Charm::Lens) && w.hunters.len() < 12 && w.hunters.insert(mob.id) {
            let _ = server::set_mark(player, &format!("hunter{}", mob.id), &Mark::on(mob.id).color(0xE0_4848));
        }
        true
    }

    /// Those who hunt a player lose them.
    fn lose_them(&self, p: &Player) {
        for e in server::entities_near(p.location, 24.0) {
            if hostile(&e) && e.max_health < self.rules.essences.great && e.attack_target() == Some(p.id) {
                let _ = e.set_attack_target(None);
            }
        }
    }

    pub fn sneaks(&mut self, p: &Player, sneaking: bool) {
        let now = self.now;
        let Some(w) = self.wearers.get_mut(&p.id).filter(|w| w.set == Some(Set::Shade)) else { return };
        if sneaking {
            w.hidden = true;
            particles("smoke", middle(&p.location), 16, 0.4, 0.02);
            sound("entity.illusioner.mirror_move", p.location, 0.4, 1.3);
            self.lose_them(p);
        } else if w.hidden {
            (w.hidden, w.shade_until) = (false, now + FROM_SHADE);
        }
    }

    // ---------- the second jump ----------

    /// They pressed jump in the air. True: that was the Gale Set's jump and no take-off.
    pub fn leaps(&mut self, p: &Player) -> bool {
        let Some(w) = self.wearers.get_mut(&p.id).filter(|w| w.flight && plays(p)) else { return false };
        w.flight = false;
        p.allow_flight(false);
        let (yaw, keys) = ((p.location.yaw as f64).to_radians(), server::held_keys(p.id));
        let on = if keys.is_some_and(|k| k.forward) { 0.45 } else { 0.0 };
        server::set_velocity(p.id, Vec3::new(-yaw.sin() * on, 0.62, yaw.cos() * on));
        particles("gust", p.location, 1, 0.0, 0.0);
        sound("entity.breeze.jump", p.location, 0.8, 1.2);
        crate::advancements::give(p, "leap");
        true
    }

    // ---------- small things ----------

    pub fn experience(&mut self, p: &Player, points: u32) -> Option<u32> {
        self.wearers.get(&p.id).filter(|w| w.has(Charm::Seal))?;
        Some(points + points / 4 + self.rng.chance((points % 4) as f64 / 4.0) as u32)
    }

    pub fn wear(&mut self, p: &Player, amount: u32) -> Option<u32> {
        self.wearers.get(&p.id).filter(|w| w.has(Charm::Ironwood))?;
        Some((0..amount.min(64)).filter(|_| !self.rng.chance(1.0 / 3.0)).count() as u32)
    }

    pub fn hungers(&mut self, p: &Player, food: u32) -> bool {
        let spared = food < p.food as u32 && self.wearers.get(&p.id).is_some_and(|w| w.set == Some(Set::Roamer)) && self.rng.chance(0.5);
        !spared
    }

    // ---------- the staff ----------

    /// Casts the spell the staff is turned to. Whether anything came of it.
    pub fn cast(&mut self, p: &Player) -> bool {
        let now = self.now;
        let w = self.at(p);
        let spell = w.known.spell();
        let (takes, _) = focus(spell);
        let has = w.focus(now);
        if has < takes {
            p.send_action_bar(&format!("§c{} takes {takes:.0} focus, you have {has:.0}", spell_name(spell)));
            p.play_sound("minecraft:block.fire.extinguish");
            return false;
        }
        let done = match spell {
            Spell::Spark => self.spark(p),
            Spell::Mend => self.mend(p),
            Spell::Bloom => self.bloom(p),
            Spell::Lift => self.lift(p),
            Spell::Hush => self.hush(p),
            Spell::Scatter => self.scatter(p),
        };
        let w = self.at(p);
        match done {
            Ok(()) => {
                (w.focus, w.focus_at) = (has - takes, now);
                p.send_action_bar(&format!("§d{}  §b{:.0}§7/100 focus", spell_name(spell), has - takes));
                crate::advancements::casts(p, spell);
                true
            }
            Err(why) => {
                p.send_action_bar(&format!("§7{why}"));
                false
            }
        }
    }

    /// Turns the staff to the next spell.
    pub fn turn(&mut self, p: &Player) {
        let now = self.now;
        let w = self.at(p);
        let one = SPELLS.iter().filter(|s| w.known.knows_spell(**s)).count() < 2;
        let s = w.known.next_spell();
        let more = if one { "  §7Learn more spells in /regalia".to_string() } else { format!("  §b{:.0}§7/100 focus", w.focus(now)) };
        p.send_action_bar(&format!("§d{}{more}", spell_name(s)));
        p.play_sound("minecraft:item.book.page_turn");
        self.save(p);
    }

    /// The monster a player looks at.
    fn looked_at(&self, p: &Player, far: f64) -> (Location, Option<Entity>) {
        let eyes = server::eye_location(p.id).unwrap_or(p.location.offset(0.0, 1.6, 0.0));
        let d = eyes.direction();
        match server::raycast(eyes, d, far, RayStops::BLOCKS | RayStops::ENTITIES, Some(p.id)) {
            Some(hit) => {
                let at = Location { x: hit.x, y: hit.y, z: hit.z, ..eyes };
                (at, if let RayTarget::Entity(e) = hit.target { Some(e).filter(hostile) } else { None })
            }
            None => (eyes.offset(d.x * far, d.y * far, d.z * far), None),
        }
    }

    fn spark(&mut self, p: &Player) -> Result<(), String> {
        let (at, whom) = self.looked_at(p, 24.0);
        let from = p.location.offset(0.0, 1.3, 0.0);
        let far = from.distance(&at);
        let steps = (far * 1.5) as i32 + 1;
        // (Not right before their own eyes.)
        for i in 2..=steps {
            let k = i as f64 / steps as f64;
            particles("end_rod", from.offset((at.x - from.x) * k, (at.y - from.y) * k, (at.z - from.z) * k), 1, 0.0, 0.0);
        }
        sound("entity.allay.item_thrown", p.location, 1.0, 1.6);
        if let Some(e) = whom {
            particles("firework", at, 8, 0.1, 0.12);
            self.strike(p, e.id, 6.0);
        }
        Ok(())
    }

    fn mend(&mut self, p: &Player) -> Result<(), String> {
        let near: Vec<Player> = server::online_players().into_iter().filter(|o| o.location.dimension == p.location.dimension && o.location.distance(&p.location) <= 6.0 && o.health > 0.0).collect();
        if near.iter().all(|o| o.health >= o.max_health) {
            return Err("Nobody here is hurt".into());
        }
        for o in &near {
            heal(o, 6.0);
            particles("heart", middle(&o.location), 5, 0.5, 0.0);
        }
        sound("block.amethyst_block.resonate", p.location, 1.0, 1.3);
        Ok(())
    }

    fn bloom(&mut self, p: &Player) -> Result<(), String> {
        let grows = |b: &str| {
            let id = b.split('[').next().unwrap_or(b);
            let name = id.strip_prefix("minecraft:").unwrap_or(id);
            id.starts_with("homegrown:") || name.ends_with("_sapling") || ["wheat", "carrots", "potatoes", "beetroots", "melon_stem", "pumpkin_stem", "torchflower_crop", "pitcher_crop", "cocoa", "sweet_berry_bush"].contains(&name)
        };
        let (at, _) = self.looked_at(p, 12.0);
        let (b, mut grown) = (at.block(), 0);
        for (x, y, z) in (-2..=2).flat_map(|x| (-1..=1).flat_map(move |y| (-2..=2).map(move |z| (x, y, z)))) {
            let pos = b.offset(x, y, z);
            if grows(&server::get_block(pos)) && claims::player(&p.uuid, pos) && server::bone_meal(pos) {
                grown += 1;
            }
        }
        if grown == 0 {
            return Err("Nothing here wants to grow".into());
        }
        sound("item.bone_meal.use", at, 1.0, 0.8);
        Ok(())
    }

    fn lift(&mut self, p: &Player) -> Result<(), String> {
        let Some(e) = self.looked_at(p, 20.0).1 else { return Err("Look at a monster".into()) };
        if e.max_health >= self.rules.essences.great {
            return Err("It is far too heavy".into());
        }
        effect(e.id, "levitation", 50, 4, true);
        particles("portal", middle(&e.location), 30, 0.4, 0.4);
        sound("entity.shulker.shoot", e.location, 1.0, 1.2);
        Ok(())
    }

    fn hush(&mut self, p: &Player) -> Result<(), String> {
        let until = self.now + 200;
        self.at(p).hushed_until = until;
        self.lose_them(p);
        particles("sculk_soul", middle(&p.location), 12, 0.5, 0.03);
        sound("block.sculk_shrieker.break", p.location, 0.7, 0.6);
        Ok(())
    }

    fn scatter(&mut self, p: &Player) -> Result<(), String> {
        let foes: Vec<Entity> = server::entities_near(middle(&p.location), 7.0).into_iter().filter(|e| hostile(e) && e.max_health < self.rules.essences.great).collect();
        if foes.is_empty() {
            return Err("There are no monsters around you".into());
        }
        let mut gone = 0;
        for e in &foes {
            // A few tries to find them a place to stand.
            for _ in 0..8 {
                let (turn, far) = (self.rng.unit() * std::f64::consts::TAU, 10.0 + self.rng.unit() * 5.0);
                let to = p.location.offset(turn.cos() * far, 0.0, turn.sin() * far);
                let Some(to) = footing(&to) else { continue };
                particles("reverse_portal", middle(&e.location), 20, 0.3, 0.1);
                server::teleport(e.id, Location { yaw: e.location.yaw, pitch: e.location.pitch, ..to });
                particles("reverse_portal", middle(&to), 20, 0.3, 0.1);
                gone += 1;
                break;
            }
        }
        if gone == 0 {
            return Err("There is nowhere to send them".into());
        }
        sound("entity.enderman.teleport", p.location, 1.0, 0.7);
        Ok(())
    }

    // ---------- the beat, every other tick ----------

    pub fn beat(&mut self, beat: u64) {
        self.now = server::current_tick();
        for (id, w) in self.wearers.iter_mut().filter(|(_, w)| w.set == Some(Set::Gale) && !w.flight) {
            // Back on the ground they have their second jump again.
            if server::on_ground(*id)
                && let Some(p) = server::get_player(*id).filter(plays)
                && !p.flight().allowed
            {
                p.allow_flight(true);
                w.flight = true;
            }
        }
        if !beat.is_multiple_of(5) {
            return;
        }
        let some: Vec<i32> = self.wearers.iter().filter(|(_, w)| w.busy() || w.unseen(self.now)).map(|(id, _)| *id).collect();
        for id in some {
            if let Some(p) = server::get_player(id).filter(|p| p.health > 0.0 && p.game_mode != GameMode::Spectator) {
                self.carry(&p, beat);
            }
        }
        if beat.is_multiple_of(600) {
            self.loose.clear();
        }
    }

    /// Twice a second, for who has something that works all the time.
    fn carry(&mut self, p: &Player, beat: u64) {
        // A mob that finds them again right after it lost them is not told of as new.
        if self.wearers.get(&p.id).is_some_and(|w| w.unseen(self.now)) {
            self.lose_them(p);
        }
        let Some(w) = self.wearers.get_mut(&p.id) else { return };
        let l = p.location;
        if w.has(Charm::Claw) && l.y < DEEP && l.dimension != Dimension::TheEnd {
            effect(p.id, "haste", 45, 0, false);
        }
        if w.has(Charm::Coal) && beat.is_multiple_of(20) {
            server::set_frozen_ticks(p.id, 0);
        }
        if !w.hunters.is_empty() {
            let lens = w.has(Charm::Lens);
            w.hunters.retain(|h| {
                let still = lens && server::attack_target(*h) == Some(p.id);
                if !still {
                    server::remove_mark(p.id, &format!("hunter{h}"));
                }
                still
            });
        }
        if w.set == Some(Set::Aegis) && w.ward_from <= self.now && beat.is_multiple_of(10) {
            particles("enchant", middle(&l), 6, 0.6, 0.1);
        }
        if w.set == Some(Set::Briar) && beat.is_multiple_of(40) && p.health < p.max_health {
            let day = l.dimension == Dimension::Overworld && (0..12_500).contains(&(server::time_of_day() % 24_000));
            if day && server::light(l.offset(0.0, 1.0, 0.0).block()).is_some_and(|s| s.sky == 15) {
                heal(p, 1.0);
                particles("happy_villager", middle(&l), 4, 0.4, 0.0);
            }
        }
        if w.has(Charm::Knot) && !p.sneaking {
            self.gather(p);
        }
    }

    fn gather(&mut self, p: &Player) {
        let to = p.location.offset(0.0, 0.5, 0.0);
        for e in server::entities_near(to, GATHERS).into_iter().filter(|e| e.kind == "minecraft:item") {
            let far = e.location.distance(&to);
            if far < 1.2 {
                continue;
            }
            // Some plugins show things as items that nobody may pick up.
            let loose = *self.loose.entry(e.id).or_insert_with(|| server::entity_data(e.id).is_none_or(|d| !d.contains("PickupDelay:32767")));
            if loose && e.item.as_ref().is_none_or(|i| server::room_for(p.id, i) > 0) {
                let k = 0.45 / far;
                server::set_velocity(e.id, Vec3::new((to.x - e.location.x) * k, ((to.y - e.location.y) * k).max(0.0) + 0.12, (to.z - e.location.z) * k));
            }
        }
    }
}

/// Takes our changes to their attributes off a player.
fn strip(p: &Player, w: &Wearer) {
    for (_, m) in MODS.iter().enumerate().filter(|(i, _)| w.mods >> i & 1 == 1) {
        let _ = server::run_quietly(&format!("attribute {} minecraft:{} modifier remove {ID}:{}", p.uuid, m.attribute, m.name));
    }
}

/// Where one can stand near a place, a few blocks up or down.
fn footing(l: &Location) -> Option<Location> {
    let info = |p: BlockPos| server::get_block_info(&server::get_block(p));
    if !server::is_loaded(l.block()) {
        return None;
    }
    [0, 1, -1, 2, -2, 3, -3, 4, -4].into_iter().find_map(|dy| {
        let feet = l.block().offset(0, dy, 0);
        let free = |p: BlockPos| info(p).is_some_and(|i| !i.solid) && server::get_fluid(p).is_none();
        (info(feet.offset(0, -1, 0)).is_some_and(|i| i.solid) && free(feet) && free(feet.offset(0, 1, 0))).then(|| Location { x: feet.x as f64 + 0.5, y: feet.y as f64, z: feet.z as f64 + 0.5, ..*l })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powers_are_for_monsters() {
        assert!(fierce("minecraft:zombie") && fierce("lastlight:vesper"));
        assert!(!fierce("minecraft:cow") && !fierce("minecraft:player") && !fierce("townsfolk:guard"));
    }

    #[test]
    fn essences_are_of_their_place() {
        let at = |k, d, y, wet| essence_at(k, d, y, wet);
        assert_eq!(at("minecraft:zombie", Dimension::Overworld, 70.0, false), "wild");
        assert_eq!(at("minecraft:zombie", Dimension::Overworld, 10.0, false), "stone");
        assert_eq!(at("minecraft:drowned", Dimension::Overworld, 10.0, true), "tide");
        assert_eq!(at("minecraft:skeleton", Dimension::Overworld, 150.0, false), "gale");
        assert_eq!(at("minecraft:phantom", Dimension::Overworld, 70.0, false), "gale");
        assert_eq!(at("minecraft:zombie", Dimension::Nether, 70.0, false), "ember");
        assert_eq!(at("minecraft:enderman", Dimension::TheEnd, 70.0, false), "void");
    }

    #[test]
    fn focus_comes_back() {
        let w = Wearer { focus: 10.0, focus_at: 100, ..Wearer::default() };
        assert_eq!(w.focus(100), 10.0);
        assert_eq!(w.focus(140), 20.0);
        assert_eq!(w.focus(9999), 100.0);
    }
}
