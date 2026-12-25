//! What people and animals do with each other: feeding until one trusts you, and then petting,
//! leading, riding, brushing, tricks, gifts and young ones.

use crate::content::*;
use crate::species::*;
use crate::species::Rarity;
use crate::wild::{Wild, guard, spray};
use crate::world::*;
use crate::notes;
use flint_plugin::prelude::*;

/// Ticks between two brushings, and between two vials of venom.
const COAT_GROWS: u64 = 12_000;
const VENOM_COMES: u64 = 6_000;
/// How far a whistle is heard.
const HEARD: f64 = 72.0;

/// What a friend was told to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Follow,
    Stay,
    Roam,
}

impl Mode {
    fn word(self) -> &'static str {
        match self {
            Mode::Follow => "follow",
            Mode::Stay => "stay",
            Mode::Roam => "roam",
        }
    }
    fn read(word: &str) -> Mode {
        [Mode::Stay, Mode::Roam].into_iter().find(|m| m.word() == word).unwrap_or(Mode::Follow)
    }
    fn next(self) -> Mode {
        match self {
            Mode::Follow => Mode::Stay,
            Mode::Stay => Mode::Roam,
            Mode::Roam => Mode::Follow,
        }
    }
}

/// Whose friend an animal is. It is written on the animal itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Bond {
    pub owner: String,
    pub mode: Mode,
    /// The game's time from which it may bring something again.
    pub gift: u64,
}

impl Bond {
    pub fn read(e: &Entity) -> Option<Bond> {
        let owner = e.data("friend")?;
        Some(Bond { owner, mode: Mode::read(&e.data("mode").unwrap_or_default()), gift: e.data("gift").and_then(|t| t.parse().ok()).unwrap_or(0) })
    }
}

fn note(e: &Entity, key: &str, value: &str) {
    if let Err(e) = e.set_data(key, value) {
        flint_plugin::warn!("an animal can't remember something: {e}");
    }
}

/// Whether enough time went by since `key`; if so, it begins anew.
fn ready(e: &Entity, key: &str, ticks: u64) -> bool {
    let now = server::game_time();
    if e.data(key).and_then(|t| t.parse::<u64>().ok()).is_some_and(|t| now < t + ticks && now >= t) {
        return false;
    }
    note(e, key, &now.to_string());
    true
}

fn hearts(e: &Entity, sp: &Species, n: u32) {
    let h = 0.6 + sp.size();
    particles("minecraft:heart", e.location.offset(0.0, h, 0.0), n, 0.5, 0.0);
}

/// What it is called: its name, or "the badger".
fn called(e: &Entity, sp: &Species) -> String {
    e.name.clone().unwrap_or_else(|| format!("The {}", sp.name.to_lowercase()))
}

/// What a friend does for whoever has it near: an effect, for how long, how strong.
fn aura(sp: &Species, p: &Player) -> Option<(&'static str, u32, u8)> {
    Some(match sp.id {
        "capybara" => ("regeneration", 4, 0),
        "cheetah" => ("speed", 8, 0),
        "owl" | "moonstag" => ("night_vision", 16, 0),
        "otter" | "seal" if is_water(p.location.block()) => ("dolphins_grace", 6, 0),
        "jackalope" => ("luck", 8, 1),
        "phoenix" => ("fire_resistance", 12, 0),
        "voidmoth" => ("slow_falling", 6, 0),
        "tortoise" | "mossback" => ("resistance", 6, 0),
        "monkey" => ("jump_boost", 6, 0),
        "gorilla" => ("strength", 6, 0),
        _ => return None,
    })
}

impl Wild {
    /// Gives a friend its orders.
    pub fn order(&mut self, e: &Entity, mode: Mode) {
        let Some(w) = self.of(e) else { return };
        w.wake(e);
        let Some(b) = &mut w.bond else { return };
        b.mode = mode;
        note(e, "mode", mode.word());
        let at = Vec3::new(e.location.x, e.location.y, e.location.z);
        let done = match mode {
            Mode::Follow => e.set_task(FollowTask::after(&b.owner).between(3.0, 6.0).jumping(18.0).at_speed(1.3)),
            Mode::Stay => e.set_task(StayTask::near(at, 0.9)),
            Mode::Roam => e.set_task(StayTask::near(at, 12.0)),
        };
        if let Err(why) = done {
            flint_plugin::warn!("{} takes no orders: {why}", w.sp.name);
        }
    }

    /// From now on it belongs to somebody.
    pub fn befriend(&mut self, e: &Entity, p: &Player) {
        let Some(w) = self.of(e) else { return };
        let sp = w.sp;
        w.wake(e);
        let first = server::game_time() + 4_000;
        w.bond = Some(Bond { owner: p.uuid.clone(), mode: Mode::Follow, gift: first });
        w.trust = None;
        note(e, "friend", &p.uuid);
        note(e, "friend_name", &p.name);
        note(e, "gift", &first.to_string());
        let _ = e.set_attack_target(None);
        let _ = e.set_fighter(Some(&guard(sp, &p.uuid)));
        if sp.is(RIDES) {
            let _ = e.set_owner(Some(&p.uuid));
        }
        let _ = e.set_touch_button(Some(if sp.is(RIDES) { "Ride" } else { "Pet" }));
        self.keep(e.id);
        self.order(e, Mode::Follow);
    }

    /// Something was held out to it that it eats. True: it took it.
    fn feed(&mut self, p: &Player, e: &Entity, item: &str) -> bool {
        let baby = e.mob().is_some_and(|m| m.baby);
        let Some(w) = self.of(e) else { return false };
        let sp = w.sp;
        let owner = w.bond.as_ref().map(|_| ());
        if owner.is_some() && e.health >= e.max_health && !baby && e.mob().is_some_and(|m| m.rests > 0 || m.in_love > 0) {
            p.send_action_bar("§7It is not hungry.");
            return true;
        }
        if p.game_mode != GameMode::Creative && server::take_item(p.id, item, 1) == 0 {
            return true;
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        w.wake(e);
        sound("minecraft:entity.generic.eat", e.location, 0.8, 1.1);
        notes::saw(p, sp);
        if owner.is_some() {
            if e.health < e.max_health {
                e.set_health((e.health + 6.0).min(e.max_health));
                hearts(e, sp, 3);
            } else if baby {
                // It grows up a little sooner.
                if let Some(left) = e.mob().and_then(|m| m.grows_in) {
                    let _ = e.set_baby(Some((left * 9 / 10).max(20)));
                }
                particles("minecraft:happy_villager", e.location.offset(0.0, 0.6, 0.0), 6, 0.4, 0.0);
            } else {
                self.court(p, e, sp);
            }
            return true;
        }
        let steps = if item == TREAT { 2 } else { 1 };
        let n = w.trust.as_ref().filter(|t| t.0 == p.uuid).map_or(0, |t| t.1) + steps;
        if n < sp.meals() {
            w.trust = Some((p.uuid.clone(), n));
            w.busy = server::current_tick() + 100;
            let _ = e.play("glad");
            particles("minecraft:happy_villager", e.location.offset(0.0, 0.8, 0.0), 6, 0.4, 0.0);
            p.send_action_bar(&format!("§a{} is getting used to you. §7({n} of {})", called(e, sp), sp.meals()));
            return true;
        }
        self.befriend(e, p);
        let _ = e.play("glad");
        hearts(e, sp, 8);
        sound(sp.call.0, e.location, 1.0, sp.call.1);
        p.send_action_bar(&format!("§6{} is your friend now! §7Click it to tell it to stay or to follow.", called(e, sp)));
        feats::give(p, "wilderkin:friend");
        if !sp.is_myth() {
            feats::step(p, "wilderkin:friends", sp.id);
        }
        if matches!(sp.nature, Nature::Hunter(..)) {
            feats::give(p, "wilderkin:brave");
        }
        if sp.rarity == Rarity::Myth {
            feats::give(p, "wilderkin:legend");
        }
        did(&p.uuid, "befriended");
        // Skills has a skill for that.
        server::publish("skills:add_xp", &format!("{} Taming {}", p.uuid, 150 * sp.meals()));
        true
    }

    /// A fed friend looks for another one that was fed.
    fn court(&mut self, p: &Player, e: &Entity, sp: &'static Species) {
        hearts(e, sp, 5);
        note(e, "love", &server::game_time().to_string());
        let now = server::game_time();
        let willing = |o: &Entity| o.data("love").and_then(|t| t.parse::<u64>().ok()).is_some_and(|t| now < t + 600 && now >= t);
        let mate = server::entities_near(e.location, 9.0).into_iter().find(|o| o.id != e.id && of(&o.kind).is_some_and(|s| s.pairs(sp)) && willing(o) && o.data("friend").is_some());
        let Some(mate) = mate else {
            p.send_action_bar(&format!("§d{} would like company. §7Feed another one close by.", called(e, sp)));
            return;
        };
        for o in [e, &mate] {
            let _ = o.remove_data("love");
        }
        if !ready(e, "bred", 6_000) || !ready(&mate, "bred", 6_000) {
            p.send_action_bar("§7Not so soon after the last one.");
            return;
        }
        // It takes after one of its parents.
        let kind = if self.rng.chance(0.5) { sp } else { of(&mate.kind).unwrap_or(sp) };
        let Some(id) = self.spawn(kind, e.location, true) else { return };
        if let Some(child) = server::get_entity(id) {
            self.befriend(&child, p);
            hearts(&child, kind, 6);
        }
        server::give_experience(p.id, 4);
        p.send_action_bar(&format!("§d{} has a young one!", called(e, sp)));
        feats::give(p, "wilderkin:young");
        did(&p.uuid, "bred");
    }

    /// A player clicked one of ours. True: that was all there is to the click.
    pub fn click(&mut self, p: &Player, e: &Entity) -> bool {
        let Some(w) = self.of(e) else { return false };
        let sp = w.sp;
        let item = held(p).to_string();
        // The game knows best what to do with these.
        if matches!(item.as_str(), "minecraft:lead" | "minecraft:name_tag") || item.ends_with("_spawn_egg") {
            return false;
        }
        notes::saw(p, sp);
        let friend = w.bond.as_ref().map(|b| (b.owner == p.uuid, b.mode));
        let mine = friend.is_some_and(|f| f.0);
        let act = server::current_tick();
        match item.as_str() {
            NOTES => return false,
            BRUSH => self.brush(p, e, sp, mine),
            BASKET => self.pack_up(p, e, sp, mine),
            "minecraft:saddle" if sp.is(RIDES) => {
                if !mine {
                    p.send_action_bar(&format!("§e{} does not trust you that far.", called(e, sp)));
                } else if e.mob().is_some_and(|m| m.baby) {
                    p.send_action_bar("§7It is too young for that.");
                } else if e.mob().is_some_and(|m| m.saddle.is_none()) {
                    match e.set_saddle(Some(&ItemStack::new("minecraft:saddle", 1))) {
                        Ok(()) => {
                            if p.game_mode != GameMode::Creative {
                                server::take_item(p.id, &item, 1);
                            }
                            sound("minecraft:entity.horse.saddle", e.location, 0.8, 1.0);
                            p.send_action_bar("§aClick it with an empty hand to ride.");
                        }
                        Err(why) => flint_plugin::warn!("{} takes no saddle: {why}", sp.name),
                    }
                }
            }
            "minecraft:bucket" if sp.is(MILK) => {
                if e.mob().is_some_and(|m| m.baby) {
                    return true;
                }
                if server::take_item(p.id, &item, 1) == 1 || p.game_mode == GameMode::Creative {
                    give(p, &ItemStack::new("minecraft:milk_bucket", 1));
                    sound("minecraft:entity.cow.milk", e.location, 1.0, 1.1);
                    feats::give(p, "wilderkin:milk");
                }
            }
            "minecraft:glass_bottle" if sp.id == "rattlesnk" => {
                if !mine {
                    p.send_action_bar("§eYou would need it to be your friend for that.");
                } else if !ready(e, "venom", VENOM_COMES) {
                    p.send_action_bar("§7It has none left. Try again later.");
                } else if server::take_item(p.id, &item, 1) == 1 || p.game_mode == GameMode::Creative {
                    give(p, &ItemStack::new(VENOM, 1));
                    sound("minecraft:item.bottle.fill", e.location, 1.0, 0.8);
                }
            }
            "minecraft:water_bucket" if sp.id == "elephant" => {
                if mine {
                    if p.game_mode != GameMode::Creative && server::take_item(p.id, &item, 1) == 1 {
                        give(p, &ItemStack::new("minecraft:bucket", 1));
                    }
                    self.shower(p, e, act);
                } else {
                    p.send_action_bar("§7It looks at the bucket, and at you, and waits to be introduced.");
                }
            }
            "minecraft:stick" => {
                if !mine {
                    p.send_action_bar("§7Only a friend shows you its tricks.");
                } else {
                    self.trick(p, e, act);
                }
            }
            "" => match friend {
                Some((true, _)) if sp.is(RIDES) && !p.sneaking && e.mob().is_some_and(|m| m.saddle.is_some()) => {
                    if let Some(w) = self.wits.get_mut(&e.id) {
                        w.wake(e);
                    }
                    if server::mount(p.id, e.id).is_ok() {
                        feats::give(p, "wilderkin:ride");
                        if !sp.is_myth() {
                            feats::step(p, "wilderkin:rides", sp.id);
                        }
                        if sp.is(SOARS) {
                            p.send_action_bar("§6Hold jump to rise. §7Let go to glide where you look.");
                        }
                    }
                }
                Some((true, _)) if p.sneaking && !sp.is(RIDES) => self.pet(p, e, sp),
                Some((true, mode)) => {
                    let mode = mode.next();
                    self.order(e, mode);
                    let words = match mode {
                        Mode::Follow => "comes with you.",
                        Mode::Stay => "stays right here.",
                        Mode::Roam => "makes itself at home around here.",
                    };
                    p.send_action_bar(&format!("§a{} {words}", called(e, sp)));
                }
                Some((false, _)) => {
                    let whose = e.data("friend_name").unwrap_or_else(|| "somebody else".into());
                    p.send_action_bar(&format!("§7{} belongs with {whose}.", called(e, sp)));
                }
                None => p.send_action_bar(&format!("§7{} likes {}.", called(e, sp), sp.diet.name())),
            },
            _ if sp.diet.likes(&item) => return self.feed(p, e, &item),
            _ => {
                if friend.is_none() {
                    p.send_action_bar(&format!("§7{} likes {}.", called(e, sp), sp.diet.name()));
                }
            }
        }
        true
    }

    fn pet(&mut self, p: &Player, e: &Entity, sp: &Species) {
        let _ = server::swing_arm(p.id, Hand::MainHand);
        let _ = e.look_at(p.eyes());
        let _ = e.play("glad");
        hearts(e, sp, 3);
        sound(sp.call.0, e.location, 0.7, sp.call.1 * 1.1);
        feats::give(p, "wilderkin:pet");
    }

    fn brush(&mut self, p: &Player, e: &Entity, sp: &Species, mine: bool) {
        let Some(coat) = sp.coat else {
            p.send_action_bar(&format!("§7There is nothing to brush on {}.", called(e, sp).to_lowercase()));
            return;
        };
        if !mine && !matches!(sp.nature, Nature::Calm) {
            p.send_action_bar(&format!("§e{} does not hold still for you.", called(e, sp)));
            return;
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        sound("minecraft:item.brush.brushing.generic", e.location, 1.0, 1.0);
        let _ = e.play("glad");
        if !ready(e, "coat", COAT_GROWS) {
            hearts(e, sp, 1);
            p.send_action_bar("§7Shiny already. It likes it all the same.");
            return;
        }
        let n = self.rng.between(1, if coat == "wilderkin:soft_fur" || coat == "wilderkin:quill" { 3 } else { 1 });
        let _ = server::drop_item(&ItemStack::new(coat, n as u8), e.location.offset(0.0, 0.6, 0.0));
        let _ = server::wear_item(p.id, Hand::MainHand, 1);
        hearts(e, sp, 3);
        feats::give(p, "wilderkin:brush");
        did(&p.uuid, "brushed");
    }

    /// What it can do, for whoever holds out a stick.
    fn trick(&mut self, p: &Player, e: &Entity, now: u64) {
        let Some(w) = self.wits.get_mut(&e.id) else { return };
        let sp = w.sp;
        if w.act.is_some() {
            w.wake(e);
            return;
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        let _ = e.look_at(p.eyes());
        let what = if sp.trick == "call" && sp.can("stand") { "stand" } else { sp.trick };
        w.show(e, what, 60, now);
        sound(sp.call.0, e.location, 1.2, sp.call.1);
        if sp.id == "skunk" {
            spray(e, None);
            // Whoever smells that thinks of leaving.
            for m in server::entities_near(e.location, 7.0).iter().filter(|m| server::has_tag(TagKind::EntityType, &m.kind, "minecraft:undead") || matches!(m.kind.as_str(), "minecraft:spider" | "minecraft:creeper" | "minecraft:pillager" | "minecraft:witch")) {
                for (id, amplifier) in [("minecraft:weakness", 1), ("minecraft:slowness", 1)] {
                    server::add_effect(m.id, &Effect { id: id.into(), amplifier, duration: 200, particles: true });
                }
                let _ = m.set_attack_target(None);
            }
        }
        feats::give(p, "wilderkin:trick");
        if !sp.is_myth() && sp.trick != "call" {
            feats::step(p, "wilderkin:tricks", sp.trick);
        }
    }

    /// An elephant with a trunk full of water.
    fn shower(&mut self, p: &Player, e: &Entity, now: u64) {
        if let Some(w) = self.wits.get_mut(&e.id) {
            w.wake(e);
            w.show(e, "shower", 48, now);
        }
        for h in 0..4 {
            particles("minecraft:splash", e.location.offset(0.0, 2.6 + h as f64 * 0.5, 0.0), 80, 2.2, 0.2);
        }
        particles("minecraft:falling_water", e.location.offset(0.0, 4.2, 0.0), 120, 2.6, 0.0);
        sound("minecraft:entity.generic.splash", e.location, 1.4, 0.8);
        let b = e.location.block();
        let mut out = 0;
        for x in -6..=6 {
            for z in -6..=6 {
                for y in -2..=2 {
                    let at = b.offset(x, y, z);
                    let block = server::get_block(at);
                    match id_of(&block) {
                        "minecraft:fire" | "minecraft:soul_fire" => {
                            let _ = server::set_block(at, "minecraft:air");
                            out += 1;
                        }
                        "minecraft:farmland" => _ = server::set_block_property(at, "moisture", "7"),
                        _ => {}
                    }
                }
            }
        }
        for q in server::online_players().iter().filter(|q| q.location.distance(&e.location) < 7.0) {
            let _ = server::merge_entity_data(q.id, "{Fire:0s}");
            effect(q, "fire_resistance", 20, 0);
        }
        p.send_action_bar(if out > 0 { "§bThe fire is out!" } else { "§bWashed, watered and very wet." });
        feats::give(p, "wilderkin:shower");
    }

    /// Into the basket with it.
    fn pack_up(&mut self, p: &Player, e: &Entity, sp: &Species, mine: bool) {
        if !sp.is(SMALL) {
            p.send_action_bar("§7It would never fit.");
        } else if !mine {
            p.send_action_bar(&format!("§e{} would have to be your friend first.", called(e, sp)));
        } else if server::take_item(p.id, BASKET, 1) == 1 || p.game_mode == GameMode::Creative {
            let baby = e.mob().is_some_and(|m| m.baby);
            let name = e.name.clone().unwrap_or_default();
            let data = serde_json::json!({ "minecraft:custom_data": { "wilderkin": sp.id, "baby": baby, "name": name } }).to_string();
            let who = if name.is_empty() { sp.name.to_string() } else { format!("{name} the {}", sp.name) };
            let full = ItemStack::new(BASKET_FULL, 1).named(&format!("§eBasket with {who}")).components(&data);
            particles("minecraft:poof", e.location.offset(0.0, 0.3, 0.0), 8, 0.3, 0.02);
            sound("minecraft:item.bundle.insert", e.location, 1.0, 1.0);
            self.wits.remove(&e.id);
            e.remove();
            give(p, &full);
            feats::give(p, "wilderkin:basket");
        }
    }

    /// Out of the basket with it, at a spot.
    pub fn unpack(&mut self, p: &Player, item: &ItemStack, at: Location) -> bool {
        let Some(data) = item.components.as_deref() else { return false };
        // (It comes back as SNBT, which is JSON but for its quotes and bytes.)
        let field = |key: &str| -> Option<String> {
            let rest = &data[data.find(&format!("{key}:")).map(|i| i + key.len() + 1).or_else(|| data.find(&format!("\"{key}\":")).map(|i| i + key.len() + 3))?..];
            let rest = rest.trim_start();
            match rest.chars().next()? {
                q @ ('"' | '\'') => rest[1..].split(q).next().map(str::to_string),
                _ => rest.split([',', '}']).next().map(|t| t.trim().to_string()),
            }
        };
        let Some(sp) = field("wilderkin").and_then(|id| of(&format!("wilderkin:{id}"))) else { return false };
        if server::take_item(p.id, BASKET_FULL, 1) == 0 && p.game_mode != GameMode::Creative {
            return false;
        }
        let baby = field("baby").is_some_and(|b| b == "true" || b == "1b");
        let Some(e) = self.spawn(sp, at, baby).and_then(server::get_entity) else { return false };
        if let Some(name) = field("name").filter(|n| !n.is_empty()) {
            let _ = server::merge_entity_data(e.id, &format!("{{CustomName:{}}}", serde_json::Value::from(name)));
        }
        self.befriend(&e, p);
        sound("minecraft:item.bundle.remove_one", at, 1.0, 1.0);
        give(p, &ItemStack::new(BASKET, 1));
        true
    }

    /// The whistle: all friends of a player that hear it.
    pub fn whistle(&mut self, p: &Player) {
        let mode = if p.sneaking { Mode::Stay } else { Mode::Follow };
        sound("minecraft:block.note_block.flute", p.location, 2.0, if p.sneaking { 1.2 } else { 1.7 });
        let mut n = 0;
        for e in server::entities_near(p.location, HEARD) {
            if of(&e.kind).is_some() && self.of(&e).is_some_and(|w| w.bond.as_ref().is_some_and(|b| b.owner == p.uuid)) {
                self.order(&e, mode);
                n += 1;
            }
        }
        p.send_action_bar(&match (n, mode) {
            (0, _) => "§7Nobody hears it who knows you.".to_string(),
            (1, Mode::Stay) => "§aYour friend stays where it is.".to_string(),
            (1, _) => "§aYour friend is on its way.".to_string(),
            (n, Mode::Stay) => format!("§a{n} friends stay where they are."),
            (n, _) => format!("§a{n} friends are on their way."),
        });
        if n >= 5 && mode == Mode::Follow {
            feats::give(p, "wilderkin:piper");
        }
    }

    /// Every four seconds: what friends do for those they belong to.
    pub fn tend(&mut self, players: &[Player]) {
        let time = server::game_time();
        let now = server::current_tick();
        let friends: Vec<(i32, &'static Species, Bond)> = self.wits.iter().filter(|(_, w)| w.bond.is_some()).filter_map(|(id, w)| Some((*id, w.sp, w.bond.clone()?))).collect();
        for (id, sp, bond) in friends {
            let Some(p) = players.iter().find(|p| p.uuid == bond.owner) else { continue };
            let Some(e) = server::get_entity(id).filter(|e| e.health > 0.0) else { continue };
            if p.location.distance(&e.location) > 16.0 {
                continue;
            }
            if let Some((what, seconds, amplifier)) = aura(sp, p) {
                effect(p, what, seconds, amplifier);
            }
            match sp.id {
                "unicorn" => ["poison", "wither", "blindness", "nausea", "weakness", "mining_fatigue", "slowness"].iter().for_each(|x| _ = server::remove_effect(p.id, &format!("minecraft:{x}"))),
                "meerkat" | "goose" => self.alarm(p, &e, sp),
                "mossback" => self.shade(&e),
                "moonstag" if is_night() => bloom(&e, &mut self.rng),
                _ => {}
            }
            // (An `Entity` is what it was a moment ago, its wits are what counts.)
            if !self.cfg.gifts || time < bond.gift || self.wits.get(&id).is_some_and(|w| w.act.is_some()) || !server::passengers(id).is_empty() || p.game_mode == GameMode::Spectator {
                continue;
            }
            let next = time + self.cfg.gift_minutes * 1200 * (75 + self.rng.below(50) as u64) / 100;
            note(&e, "gift", &next.to_string());
            if let Some(b) = self.wits.get_mut(&id).and_then(|w| w.bond.as_mut()) {
                b.gift = next;
            }
            if bond.gift == 0 || e.mob().is_some_and(|m| m.baby) {
                continue;
            }
            let Some((item, min, max)) = self.rng.pick(sp.gifts).copied() else { continue };
            let count = self.rng.between(min as u32, max as u32) as u8;
            if let Some(w) = self.wits.get_mut(&id).filter(|_| server::on_ground(id)) {
                w.show(&e, if sp.can("dig") && !sp.can("trumpet") { "dig" } else { "call" }, 36, now);
            }
            let _ = server::drop_item(&ItemStack::new(item, count), e.location.offset(0.0, 0.4, 0.0));
            particles("minecraft:happy_villager", e.location.offset(0.0, 0.6, 0.0), 8, 0.4, 0.0);
            sound(sp.call.0, e.location, 0.9, sp.call.1);
            p.send_action_bar(&format!("§6{} brought you something.", called(&e, sp)));
            feats::give(p, "wilderkin:gift");
            if item == TRUFFLE {
                feats::give(p, "wilderkin:truffle");
            }
        }
    }

    /// Somebody is creeping up.
    fn alarm(&mut self, p: &Player, e: &Entity, sp: &'static Species) {
        let monsters = server::entities_near(e.location, 18.0).iter().filter(|m| server::attack_target(m.id) == Some(p.id)).count();
        if monsters == 0 {
            return;
        }
        let now = server::current_tick();
        let Some(w) = self.wits.get_mut(&e.id).filter(|w| now >= w.busy) else { return };
        w.busy = now + 400;
        w.show(e, if sp.can("stand") { "stand" } else { "call" }, 40, now);
        sound(sp.call.0, e.location, 1.8, sp.call.1 * 1.2);
        p.send_action_bar(&format!("§c{} raises the alarm: something is after you!", called(e, sp)));
    }

    /// Plants like the shade of a mossback.
    fn shade(&mut self, e: &Entity) {
        let b = e.location.block();
        for _ in 0..3 {
            let at = b.offset(self.rng.below(13) as i32 - 6, self.rng.below(3) as i32 - 1, self.rng.below(13) as i32 - 6);
            let block = server::get_block(at);
            let Some(age) = block_property(&block, "age").and_then(|a| a.parse::<u32>().ok()) else { continue };
            let most = match id_of(&block) {
                "minecraft:wheat" | "minecraft:carrots" | "minecraft:potatoes" | "minecraft:melon_stem" | "minecraft:pumpkin_stem" => 7,
                "minecraft:beetroots" | "minecraft:nether_wart" | "minecraft:sweet_berry_bush" => 3,
                _ => continue,
            };
            if age < most && server::set_block_property(at, "age", &(age + 1).to_string()).is_ok() {
                particles("minecraft:happy_villager", at.center(), 5, 0.3, 0.0);
            }
        }
    }
}

/// A flower where the stag stood.
fn bloom(e: &Entity, rng: &mut Rng) {
    if !rng.chance(0.12) || !server::on_ground(e.id) {
        return;
    }
    let at = e.location.block();
    if id_of(&server::get_block(at.offset(0, -1, 0))) == "minecraft:grass_block" && is_air(&server::get_block(at)) {
        let flower = rng.pick(&["minecraft:cornflower", "minecraft:azure_bluet", "minecraft:lily_of_the_valley", "minecraft:white_tulip"]).copied().unwrap_or("minecraft:cornflower");
        let _ = server::set_block(at, flower);
        particles("minecraft:end_rod", at.center(), 8, 0.3, 0.01);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_come_round() {
        assert_eq!(Mode::Follow.next().next().next(), Mode::Follow);
        for m in [Mode::Follow, Mode::Stay, Mode::Roam] {
            assert_eq!(Mode::read(m.word()), m);
        }
    }
}
