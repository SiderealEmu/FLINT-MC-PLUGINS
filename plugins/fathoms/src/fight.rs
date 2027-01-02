//! What the bosses and the champion do: how they are called, fight, fall and go back to sleep.
//!
//! A fight under water has no ground to stand on, so everything here is a place in the water: it
//! shows itself first and hurts a moment later, and one can always swim out of it.

use crate::config::Bosses;
use crate::foes::{self, ARM, Attack, Element, FOES};
use crate::rng::Rng;
use crate::world::*;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use sight::Sight;
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// Ticks between two looks at each foe. The plugin beats every two ticks.
const ACT: u64 = 10;
/// How far from its home a foe goes, and how far around that players are in the fight.
const LEASH: f64 = 26.0;
const ARENA: f64 = 44.0;
/// How near a player has to come before the champion minds.
const NOTICE: f64 = 16.0;
/// Ticks without anyone to fight before a boss goes back to sleep and the champion recovers.
const PATIENCE: u64 = 400;
const HELPERS: usize = 4;
/// The most one blow takes from a boss.
const HARDEST_BLOW: f32 = 45.0;
const DAY: f64 = 24_000.0;
/// How far an arm of the Kraken strikes, and holds.
const REACH: f64 = 10.0;

#[derive(Clone, Copy)]
enum Step {
    /// Draws everyone in.
    Tug,
    /// An arm holds a player until then.
    Hold { player: i32, arm: i32, until: u64 },
    /// Goes under, and comes up elsewhere.
    Dive,
}

struct Live {
    foe: usize,
    /// The bell of a boss; where the champion lives.
    home: BlockPos,
    at: Location,
    health: f32,
    max_health: f32,
    next: Vec<u64>,
    steps: Vec<(u64, Step)>,
    /// When it last saw somebody to fight.
    seen: u64,
    alert: bool,
    angry: bool,
    /// Its shell is closed until, and open to blows until.
    shell: u64,
    open: u64,
    helpers: Vec<i32>,
    /// The Kraken's arms, and when each may strike again.
    arms: Vec<(i32, u64)>,
    /// Who hurt it, by UUID.
    fighters: HashSet<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum By {
    Foe(i32),
    Player(i32),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Nothing,
    /// Throws whom it hits away from its middle.
    Throw,
    Blind,
}

/// Where something hurts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reach {
    Ball(f64),
    /// Flat and wide: this far to every side, and this far up and down.
    Sheet(f64, f64),
}

/// Something announced that happens a moment later.
pub struct Burst {
    pub due: u64,
    pub at: Location,
    pub reach: Reach,
    pub damage: f32,
    pub element: Element,
    pub then: Then,
    pub by: By,
}

struct Waking {
    due: u64,
    bell: BlockPos,
    foe: usize,
}

pub struct Fight {
    pub rules: Bosses,
    pub rng: Rng,
    live: HashMap<i32, Live>,
    waking: Vec<Waking>,
    pub bursts: Vec<Burst>,
    /// Arms that were struck and let go.
    loose: HashSet<i32>,
    bars: HashSet<(i32, i32)>,
    /// What the other plugins were told of them.
    told: bars::Told,
    sight: Sight,
}

impl Reach {
    /// Whether a point lies in it. A swimmer's middle is a little above their feet.
    fn holds(self, middle: &Location, l: &Location) -> bool {
        let (x, y, z) = (l.x - middle.x, l.y + 0.7 - middle.y, l.z - middle.z);
        match self {
            Reach::Ball(r) => x * x + y * y + z * z <= r * r,
            Reach::Sheet(r, half) => x.hypot(z) <= r && y.abs() <= half + 0.6,
        }
    }

    /// A point on its edge, from three numbers between 0 and 1.
    fn edge(self, middle: &Location, a: f64, b: f64, c: f64) -> Location {
        match self {
            Reach::Ball(r) => {
                let (turn, y) = (a * TAU, 2.0 * b - 1.0);
                let flat = (1.0 - y * y).sqrt();
                middle.offset(turn.cos() * flat * r, y * r, turn.sin() * flat * r)
            }
            Reach::Sheet(r, half) => {
                let d = b.sqrt() * r;
                middle.offset((a * TAU).cos() * d, (2.0 * c - 1.0) * half, (a * TAU).sin() * d)
            }
        }
    }
}

/// What shows where it will hurt, what bursts, and how that sounds.
fn look(e: Element) -> (&'static str, &'static str, &'static str) {
    match e {
        Element::Ink => ("minecraft:reverse_portal", "minecraft:squid_ink", "minecraft:entity.squid.squirt"),
        Element::Pearl => ("minecraft:end_rod", "minecraft:glow", "minecraft:block.amethyst_cluster.break"),
        Element::Steam => ("minecraft:crit", "minecraft:campfire_cosy_smoke", "minecraft:block.fire.extinguish"),
    }
}

fn save_pos(p: BlockPos) -> String {
    format!("{} {} {} {}", dims::code(p.dimension), p.x, p.y, p.z)
}

fn read_pos(text: &str) -> Option<BlockPos> {
    let mut w = text.split(' ');
    let dimension = dims::from_code(w.next()?.parse().ok()?);
    let mut n = || w.next()?.parse::<i32>().ok();
    Some(BlockPos::in_dimension(dimension, n()?, n()?, n()?))
}

/// Whether a bell hangs in the place its boss belongs to, or an operator blessed it.
fn at_home(bell: BlockPos, foe: usize) -> bool {
    if storage::get(&format!("blessed/{}", save_pos(bell))).is_some() {
        return true;
    }
    let Some(place) = crate::list::PLACES.iter().find(|p| p.boss == Some(FOES[foe].id)) else { return false };
    server::structures_at(bell).iter().any(|s| s.in_piece && s.id.strip_prefix("fathoms:") == Some(place.id))
}

/// Where the Kraken lies: of the places around its bell, the ones where the ground is deepest.
fn pits(home: &Location) -> Vec<Location> {
    let mut found: Vec<Location> = (0..12)
        .filter_map(|k| {
            let a = k as f64 * TAU / 12.0;
            let l = floor(&home.offset(a.cos() * 15.0, 4.0, a.sin() * 15.0), 34)?;
            is_water(l.block().offset(0, 3, 0)).then_some(l)
        })
        .collect();
    found.sort_by(|a, b| a.y.total_cmp(&b.y));
    let deepest = found.first().map_or(0.0, |l| l.y);
    found.retain(|l| l.y < deepest + 5.0);
    found
}

impl Fight {
    pub fn new(rules: Bosses, rng: Rng) -> Fight {
        Fight { rules, rng, live: HashMap::new(), waking: Vec::new(), bursts: Vec::new(), loose: HashSet::new(), bars: HashSet::new(), told: bars::Told::default(), sight: Sight::new(200) }
    }

    pub fn is_live(&self, id: i32) -> bool {
        self.live.contains_key(&id)
    }

    pub fn stop(&mut self) {
        for (player, foe) in self.bars.drain() {
            server::remove_boss_bar(player, &format!("fathoms{foe}"));
        }
    }

    pub fn quit(&mut self, player: i32) {
        self.bars.retain(|(p, _)| *p != player);
    }

    /// Whether something is due now that happens to players.
    pub fn is_due(&self, now: u64) -> bool {
        self.waking.iter().any(|w| w.due <= now) || self.bursts.iter().any(|b| b.due <= now) || self.live.values().any(|b| b.steps.iter().any(|s| s.0 <= now))
    }

    /// Every two ticks. `players` may be some of them, unless something `is_due` or it is one of
    /// the beats for a look at each foe.
    pub fn beat(&mut self, beat: u64, now: u64, players: &[Player]) {
        for w in self.waking.extract_if(.., |w| w.due <= now).collect::<Vec<_>>() {
            self.wake(w.foe, w.bell, players);
        }
        for w in &self.waking {
            let c = w.bell.center();
            let r = (w.due - now) as f64 / 80.0 * 9.0;
            for k in 0..5 {
                let a = now as f64 * 0.3 + k as f64 * TAU / 5.0;
                particles(look(FOES[w.foe].element).0, &c.offset(a.cos() * r, 0.5, a.sin() * r), 3, 0.1, 0.01);
            }
        }
        for id in self.live.iter().filter(|l| l.1.steps.iter().any(|s| s.0 <= now)).map(|l| *l.0).collect::<Vec<_>>() {
            self.step(id, now, players);
        }
        self.burst(now, players);
        if beat.is_multiple_of(ACT / 2) {
            for id in self.live.keys().copied().collect::<Vec<_>>() {
                match server::get_entity(id).filter(|e| e.health > 0.0) {
                    Some(e) => self.act(id, &e, players, now),
                    None => {
                        if let Some(b) = self.live.remove(&id) {
                            self.dismiss_helpers(&b);
                        }
                        self.hide_bars(id);
                    }
                }
            }
            self.show_bars(players, now);
        }
        if beat.is_multiple_of(20) {
            self.search(players);
        }
    }

    /// Find those that live in a place, or came back with their chunk.
    pub fn search(&mut self, players: &[Player]) {
        let places: Vec<Location> = players.iter().map(|p| p.location).collect();
        for (e, foe) in around(&places, 56.0, |e| (e.health > 0.0).then(|| foes::of(&e.kind).map(Some).or((e.kind == ARM).then_some(None)))?) {
            match foe {
                Some(foe) if !self.live.contains_key(&e.id) => self.meet(&e, foe),
                // An arm whose Kraken is gone.
                None if !self.live.values().any(|b| b.arms.iter().any(|a| a.0 == e.id)) => drop(server::remove_entity(e.id)),
                _ => {}
            }
        }
    }

    /// Take a foe in that nobody called: the champion of a place, or one that was here before.
    fn meet(&mut self, e: &Entity, foe: usize) {
        if let Some(home) = e.data("home").and_then(|h| read_pos(&h)) {
            return self.follow(e, foe, home);
        }
        let home = e.location.block();
        let most = FOES[foe].max_health(self.rules.strength, 1, 0.0);
        if let Err(problem) = server::merge_entity_data(e.id, &FOES[foe].data(most, self.rules.strength)) {
            log(LogLevel::Warn, &format!("{} keeps the strength it had: {problem}", FOES[foe].name));
        }
        let _ = e.set_data("home", &save_pos(home));
        if let Some(e) = server::get_entity(e.id) {
            self.follow(&e, foe, home);
        }
    }

    fn follow(&mut self, e: &Entity, foe: usize, home: BlockPos) {
        let now = server::current_tick();
        let kind = &FOES[foe];
        let live = Live {
            foe,
            home,
            at: e.location,
            health: e.health,
            max_health: e.max_health,
            next: kind.attacks.iter().enumerate().map(|(i, a)| now + 70 + a.1 * (i as u64 + 1) / 4).collect(),
            steps: Vec::new(),
            seen: now,
            alert: kind.is_boss(),
            angry: false,
            shell: 0,
            open: 0,
            helpers: Vec::new(),
            arms: Vec::new(),
            fighters: HashSet::new(),
        };
        self.live.insert(e.id, live);
    }

    // ---------- bells ----------

    /// Whether this block is the bell of a boss, hanging where it belongs.
    pub fn is_bell(&self, pos: BlockPos, block: &str) -> Option<usize> {
        if !block.starts_with("minecraft:bell") {
            return None;
        }
        let foe = foes::called_by(&server::get_block(pos.offset(0, -1, 0)))?;
        (!self.rules.only_at_home || at_home(pos, foe)).then_some(foe)
    }

    /// Somebody rang a bell. True when it is a boss's (or looks like one).
    pub fn ring(&mut self, p: &Player, bell: BlockPos) -> bool {
        let Some(foe) = foes::called_by(&server::get_block(bell.offset(0, -1, 0))) else { return false };
        let b = &FOES[foe];
        if self.rules.only_at_home && !at_home(bell, foe) {
            if !p.has_permission(crate::plugin::ADMIN) {
                p.send_action_bar("§7This bell is inactive here.");
                return true;
            }
            // Made with /place, or by an operator's hand: from now on it counts.
            let _ = storage::set(&format!("blessed/{}", save_pos(bell)), "1");
        }
        let near = |at: BlockPos| at.dimension == bell.dimension && at.center().distance(&bell.center()) < 2.0 * ARENA;
        self.search(std::slice::from_ref(p));
        if self.waking.iter().any(|w| near(w.bell)) || self.live.values().any(|l| FOES[l.foe].is_boss() && near(l.home)) {
            p.send_action_bar("§7A boss is already active here.");
            return true;
        }
        let time = server::game_time();
        for key in storage::keys("asleep/") {
            let until = storage::get_as::<u64>(&key).unwrap_or(0);
            if until <= time {
                storage::delete(&key);
            } else if read_pos(&key["asleep/".len()..]).is_some_and(near) {
                let days = (until - time) as f64 / DAY;
                p.send_action_bar(&if days < 1.0 { format!("§7{} will be back within a day.", b.name) } else { format!("§7{} will be back in {} days.", b.name, days.ceil()) });
                return true;
            }
        }
        if peaceful() {
            p.send_action_bar("§7Bosses cannot be summoned on Peaceful difficulty.");
            return true;
        }
        let at = bell.center();
        sound("minecraft:block.bell.use", at, 3.0, 0.5);
        sound("minecraft:block.bell.resonate", at, 3.0, 0.5);
        self.waking.push(Waking { due: server::current_tick() + 80, bell, foe });
        true
    }

    /// The boss comes.
    pub fn wake(&mut self, foe: usize, bell: BlockPos, players: &[Player]) {
        let b = &FOES[foe];
        let middle = bell.center();
        let near: Vec<&Player> = players.iter().filter(|p| p.location.dimension == bell.dimension && p.location.distance(&middle) < ARENA).collect();
        let at = if b.is_rooted() {
            let pits = pits(&middle);
            self.rng.pick(&pits).copied().unwrap_or_else(|| middle.offset(7.0, 0.0, 0.0))
        } else {
            // Away from the players, and not in a wall.
            let first = near.iter().min_by(|x, y| x.location.distance(&middle).total_cmp(&y.location.distance(&middle)));
            let turn = first.map_or(0.0, |p| (middle.z - p.location.z).atan2(middle.x - p.location.x));
            let clear = |l: &Location| (0..3).all(|k| !solid(l.block().offset(0, k, 0)));
            [0.0, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.1].into_iter().map(|a: f64| middle.offset((turn + a).cos() * 5.0, 1.0, (turn + a).sin() * 5.0)).find(clear).unwrap_or_else(|| up(&middle, 1.5))
        };
        let players_in = if b.is_boss() { near.iter().filter(|p| fights(p)).count() } else { 1 };
        let most = b.max_health(self.rules.strength, players_in, self.rules.health_per_player);
        let mob = server::spawn_entity(&b.kind(), at, Some(&b.data(most, self.rules.strength))).map(server::get_entity);
        let Ok(Some(mob)) = mob else {
            return log(LogLevel::Warn, &format!("{} could not come: {:?}", b.name, mob.err()));
        };
        let _ = mob.set_data("home", &save_pos(bell));
        let _ = mob.play("rise");
        if b.is_boss() {
            sound(b.roar, at, 3.0, 0.6);
            particles(look(b.element).1, &up(&at, 2.0), 150, 3.0, 0.2);
            for p in &near {
                // The big line is short, so that it fits on every screen.
                if !titles::show_now(p, &format!("§b{}", b.name), "§3The bell was heard") {
                    p.send_title("§3The bell was heard", &format!("§b{}", b.name));
                }
                p.send_action_bar(&format!("§7{}", b.greeting));
                self.sight.told(p.id, mob.id, server::current_tick());
            }
        }
        self.follow(&mob, foe, bell);
    }

    /// Send every boss that was called back to sleep. The champion stays where it lives.
    pub fn clear(&mut self) -> usize {
        let all: Vec<i32> = self.live.iter().filter(|l| FOES[l.1.foe].is_boss()).map(|l| *l.0).collect();
        for id in &all {
            if let Some(b) = self.live.remove(id) {
                self.dismiss(*id, &b);
            }
        }
        all.len()
    }

    /// A boss nobody fights goes back to sleep. Its bell can be rung again at once.
    fn dismiss(&mut self, id: i32, b: &Live) {
        particles("minecraft:squid_ink", &up(&b.at, 2.0), 80, 2.0, 0.05);
        sound(FOES[b.foe].roar, b.at, 1.0, 0.5);
        server::remove_entity(id);
        self.dismiss_helpers(b);
        self.hide_bars(id);
    }

    fn dismiss_helpers(&self, b: &Live) {
        for h in b.helpers.iter().chain(b.arms.iter().map(|a| &a.0)) {
            if let Some(e) = server::get_entity(*h) {
                particles("minecraft:bubble", &up(&e.location, 1.0), 20, 0.8, 0.05);
                server::remove_entity(*h);
            }
        }
    }

    // ---------- blows ----------

    /// Somebody or something hurts a mob.
    pub fn hurt(&mut self, entity: &Entity, amount: f32, cause: &str, attacker: Option<i32>) -> DamageOutcome {
        let arm = entity.kind == ARM;
        let Some(foe) = foes::of(&entity.kind).or(foes::named("kraken").filter(|_| arm)) else { return DamageOutcome::Allow };
        if matches!(cause, "minecraft:generic_kill" | "minecraft:out_of_world") {
            return DamageOutcome::Allow;
        }
        // Its home does not hurt it, nor does the water, nor do its helpers.
        let Some(p) = attacker.and_then(server::get_player) else { return DamageOutcome::Cancel };
        let now = server::current_tick();
        if arm {
            self.loose.insert(entity.id);
            if let Some(b) = self.live.values_mut().find(|b| b.arms.iter().any(|a| a.0 == entity.id)) {
                b.fighters.insert(p.uuid);
                b.seen = now;
            }
            return DamageOutcome::Change(amount.min(HARDEST_BLOW));
        }
        if !self.live.contains_key(&entity.id) {
            self.meet(entity, foe);
        }
        let Some(b) = self.live.get_mut(&entity.id) else { return DamageOutcome::Allow };
        b.at = entity.location;
        b.alert = true;
        b.seen = now;
        b.fighters.insert(p.uuid.clone());
        let mut hit = amount.min(HARDEST_BLOW);
        if now < b.shell {
            sound("minecraft:item.shield.block", entity.location, 1.0, 0.7);
            hit *= 0.1;
        } else if !b.arms.is_empty() {
            p.send_action_bar("§7Its arms take the blow. §6Cut them first!");
            sound("minecraft:entity.squid.squirt", entity.location, 1.0, 0.6);
            hit *= 0.12;
        } else if now < b.open {
            particles("minecraft:crit", &up(&entity.location, 1.5), 12, 0.8, 0.3);
            hit *= 1.4;
        }
        DamageOutcome::Change(hit)
    }

    /// A foe is beaten: everyone who fought it gets a share. An arm that falls is one less.
    pub fn fallen(&mut self, e: &Entity, killer: Option<i32>) {
        if e.kind == ARM {
            self.loose.remove(&e.id);
            return self.cut(e);
        }
        let Some(live) = self.live.remove(&e.id) else { return };
        self.hide_bars(e.id);
        self.dismiss_helpers(&live);
        self.bursts.retain(|b| b.by != By::Foe(e.id));
        let b = &FOES[live.foe];
        let at = e.location;
        let winners: Vec<Player> = server::online_players()
            .into_iter()
            .filter(|p| (live.fighters.contains(&p.uuid) || Some(p.id) == killer) && p.location.dimension == at.dimension && p.location.distance(&at) < 2.0 * ARENA)
            .collect();
        if winners.is_empty() {
            return;
        }
        particles("minecraft:totem_of_undying", &up(&at, 1.5), if b.is_boss() { 140 } else { 50 }, 1.2, 0.5);
        for p in &winners {
            let key = format!("beaten/{}/{}", p.uuid, b.id);
            let before = storage::get_as::<u32>(&key).unwrap_or(0);
            for item in b.loot(&mut self.rng, before == 0) {
                if p.give_stack(&item).is_err() {
                    let _ = server::drop_item(&item, p.location);
                }
            }
            let _ = storage::set(&key, before + 1);
            let _ = p.grant_advancement(&format!("fathoms:beaten/{}", b.id));
            did(&p.uuid, &format!("beat/{}", b.id));
            if b.is_boss() {
                server::give_experience(p.id, 400);
                // Air to look around with, and to get home.
                p.add_effect("minecraft:conduit_power", 120, 0);
                let (name, line) = ("§bVictory", format!("§7{} is no more", b.name));
                if !titles::show_now(p, name, &line) {
                    p.send_title(name, &line);
                }
            } else {
                p.send_action_bar(&format!("§b{}§7 has been defeated.", b.name));
            }
        }
        if b.is_boss() {
            sound("minecraft:ui.toast.challenge_complete", at, 1.0, 0.9);
            let rest = (self.rules.return_days * DAY) as u64;
            if rest > 0 {
                let _ = storage::set(&format!("asleep/{}", save_pos(live.home)), server::game_time() + rest);
            }
            if self.rules.announce {
                let names: Vec<&str> = winners.iter().map(|p| p.name.as_str()).collect();
                server::broadcast(&format!("§b{}§7 beat §b{}§7.", names.join("§7, §b"), b.name));
            }
        }
    }

    /// An arm is gone. After the last one the head lies open.
    fn cut(&mut self, arm: &Entity) {
        let now = server::current_tick();
        particles("minecraft:squid_ink", &up(&arm.location, 2.0), 40, 1.0, 0.1);
        let Some((id, b)) = self.live.iter_mut().find(|(_, b)| b.arms.iter().any(|a| a.0 == arm.id)) else { return };
        b.arms.retain(|a| a.0 != arm.id);
        b.steps.retain(|s| !matches!(s.1, Step::Hold { arm: a, .. } if a == arm.id));
        let left = b.arms.len();
        if left == 0 {
            b.open = now + 420;
            b.steps.clear();
            sound(FOES[b.foe].roar, b.at, 2.0, 1.3);
            let _ = server::play_animation(*id, "roar");
        }
        let (at, line) = (b.at, if left == 0 { "§6It has no arms left. Strike the head!".to_string() } else { format!("§7Arms left: §e{left}") });
        for p in server::online_players().iter().filter(|p| p.location.dimension == at.dimension && p.location.distance(&at) < ARENA) {
            p.send_action_bar(&line);
        }
    }

    // ---------- the fight ----------

    /// One look at a foe: who it fights, where it is, what it does next.
    fn act(&mut self, id: i32, e: &Entity, players: &[Player], now: u64) {
        let Some(mut b) = self.live.remove(&id) else { return };
        let kind = &FOES[b.foe];
        (b.at, b.health, b.max_health) = (e.location, e.health, e.max_health);
        let home = b.home.center();
        let here: Vec<&Player> = players.iter().filter(|p| fights(p) && p.location.dimension == home.dimension && p.location.distance(&home) < ARENA).collect();
        if !b.alert {
            let eyes = up(&b.at, 1.6);
            b.alert = here.iter().any(|p| {
                let (to, far) = way(&eyes, &p.eyes());
                far < NOTICE && server::raycast(eyes, to, far, RayStops::BLOCKS, Some(id)).is_none()
            });
            if !b.alert {
                self.live.insert(id, b);
                return;
            }
            let _ = e.play("roar");
            sound(kind.roar, b.at, 1.2, 0.9);
        }
        if !here.is_empty() {
            b.seen = now;
        } else if now > b.seen + PATIENCE {
            if kind.is_boss() {
                return self.dismiss(id, &b);
            }
            self.dismiss_helpers(&b);
            b.helpers.clear();
            b.fighters.clear();
            (b.alert, b.angry, b.seen) = (false, false, now);
            server::set_health(id, b.max_health);
        }
        // It keeps to its home.
        if !kind.is_rooted() && b.at.distance(&home) > LEASH {
            let back = up(&home, 1.0);
            server::teleport(id, back);
            particles(look(kind.element).1, &back, 40, 0.8, 0.1);
            b.at = back;
            b.steps.clear();
        }
        if !b.angry && b.health < b.max_health * 0.5 {
            b.angry = true;
            let _ = e.play("roar");
            sound(kind.roar, b.at, 2.0, 0.8);
            particles("minecraft:angry_villager", &up(&b.at, 2.0 * kind.scale), 10, 0.8, 0.0);
        }
        let target = here.iter().map(|p| (*p, p.location.distance(&b.at))).filter(|t| t.1 < ARENA).min_by(|x, y| x.1.total_cmp(&y.1));
        if kind.is_rooted() {
            self.arms(id, &mut b, &here, now);
            if let Some((p, _)) = target {
                // It turns, slowly, to look at who is nearest.
                let want = (-(p.location.x - b.at.x)).atan2(p.location.z - b.at.z).to_degrees();
                let turn = (want - b.at.yaw as f64 + 540.0).rem_euclid(360.0) - 180.0;
                if turn.abs() > 4.0 {
                    b.at.yaw += turn.clamp(-14.0, 14.0) as f32;
                    server::teleport(id, b.at);
                }
            }
        } else if kind.id == "empress" {
            self.glide(id, &b, target, now);
        }
        if now < b.shell {
            particles(look(kind.element).0, &up(&b.at, 1.2 * kind.scale), 20, 1.2, 0.05);
            if now + ACT >= b.shell {
                sound("minecraft:item.shield.break", b.at, 1.5, 0.6);
                tell(&here, "§6Her shell opens. Now!");
            }
            self.live.insert(id, b);
            return;
        }
        if let Some((p, d)) = target.filter(|t| b.steps.is_empty() && (kind.is_boss() || t.1 < NOTICE + 6.0)) {
            for (i, (attack, wait)) in kind.attacks.iter().enumerate() {
                // Without arms and dazed, it does nothing but bleed.
                if kind.is_rooted() && now < b.open {
                    break;
                }
                if now >= b.next[i] && self.attack(*attack, id, &mut b, p, d, &here, now) {
                    let _ = e.play(match (kind.id, attack) {
                        ("kraken", Attack::Ink) => "ink",
                        ("kraken", Attack::Grab) => "grab",
                        ("kraken", Attack::Spouts) => "slam",
                        (_, Attack::Drill) => "slam",
                        (_, Attack::Veil) => "sweep",
                        (_, Attack::Call | Attack::Shell | Attack::Whirl) => "roar",
                        _ => "cast",
                    });
                    // Quicker once it is angry, and never quite in time.
                    let wait = if b.angry { wait * 2 / 3 } else { *wait };
                    b.next[i] = now + wait + self.rng.below(30) as u64;
                    // One thing at a time, and a breath after it.
                    let breath = if kind.is_boss() { 40 } else { 60 };
                    for n in &mut b.next {
                        *n = (*n).max(now + breath);
                    }
                    break;
                }
            }
        }
        self.live.insert(id, b);
    }

    /// The Kraken's arms: they grow, and strike whom they reach.
    fn arms(&mut self, id: i32, b: &mut Live, here: &[&Player], now: u64) {
        let had = b.arms.len();
        b.arms.retain(|a| server::get_entity(a.0).is_some_and(|e| e.health > 0.0));
        if had > 0 && b.arms.is_empty() && now >= b.open {
            b.open = now + 420;
        }
        if b.arms.is_empty() && now >= b.open {
            let home = b.home.center();
            let many = if b.angry { 6 } else { 5 };
            let turn = self.rng.unit() * TAU;
            let health = 46.0 * self.rules.strength * (1.0 + 0.5 * self.rules.health_per_player * here.len().saturating_sub(1) as f64);
            for k in 0..many {
                let a = turn + k as f64 * TAU / many as f64;
                let r = 8.0 + self.rng.unit() * 4.0;
                let Some(at) = floor(&home.offset(a.cos() * r, 5.0, a.sin() * r), 30).filter(|l| is_water(l.block().offset(0, 1, 0)) && l.distance(&b.at) > 5.0) else { continue };
                let data = format!("{{attributes:[{{id:\"minecraft:max_health\",base:{health:.1}d}}],Health:{health:.1}f}}");
                if let Ok(arm) = server::spawn_entity(ARM, Location { yaw: (a.to_degrees() + 90.0) as f32, pitch: 0.0, ..at }, Some(&data)) {
                    let _ = server::set_saved(arm, false);
                    let _ = server::play_animation(arm, "rise");
                    particles("minecraft:squid_ink", &up(&at, 1.0), 30, 0.8, 0.1);
                    b.arms.push((arm, now + 50 + self.rng.below(60) as u64));
                }
            }
            if b.arms.is_empty() {
                // No ground for them anywhere: then it fights without.
                b.open = now + 200;
            } else {
                sound("minecraft:entity.squid.squirt", home, 2.0, 0.5);
                tell(here, "§5Arms come up all around. §6Cut them!");
            }
            return;
        }
        let hurt = 8.0 * self.rules.strength as f32;
        let holds: Vec<i32> = b.steps.iter().filter_map(|s| if let Step::Hold { arm, .. } = s.1 { Some(arm) } else { None }).collect();
        for (arm, next) in b.arms.iter_mut().filter(|a| now >= a.1 && !holds.contains(&a.0)) {
            let Some(e) = server::get_entity(*arm) else { continue };
            let middle = up(&e.location, 2.5);
            let Some(p) = here.iter().find(|p| p.location.distance(&middle) < REACH) else { continue };
            *next = now + 70 + self.rng.below(50) as u64;
            let yaw = (-(p.location.x - middle.x)).atan2(p.location.z - middle.z).to_degrees() as f32;
            server::teleport(*arm, Location { yaw, ..e.location });
            let _ = e.play("attack");
            self.bursts.push(Burst { due: now + 18, at: up(&p.location, 0.7), reach: Reach::Ball(2.3), damage: hurt, element: Element::Ink, then: Then::Throw, by: By::Foe(id) });
        }
    }

    /// The Empress swims around who she fights, a few blocks off.
    fn glide(&mut self, id: i32, b: &Live, target: Option<(&Player, f64)>, now: u64) {
        let home = b.home.center();
        let goal = match target {
            Some(_) if now < b.shell => b.at,
            Some((p, _)) => {
                let a = now as f64 / 60.0;
                p.location.offset(a.cos() * 7.0, 1.0, a.sin() * 7.0)
            }
            None => up(&home, 2.0),
        };
        let (to, far) = way(&b.at, &goal);
        // Not into the ground or a wall.
        let ahead = b.at.offset(to.x * 1.5, to.y * 1.5 + 0.5, to.z * 1.5);
        let v = if far < 0.8 { Vec3::new(0.0, 0.0, 0.0) } else { times(to, (far * 0.06).min(if b.angry { 0.42 } else { 0.32 })) };
        server::set_velocity(id, if solid(ahead.block()) { Vec3::new(v.x * 0.3, 0.25, v.z * 0.3) } else { v });
        particles("minecraft:glow", &up(&b.at, 1.0), 3, 0.8, 0.02);
    }

    /// Start an attack. False when this was not the moment.
    #[allow(clippy::too_many_arguments)]
    fn attack(&mut self, attack: Attack, id: i32, b: &mut Live, p: &Player, d: f64, here: &[&Player], now: u64) -> bool {
        let kind = &FOES[b.foe];
        // The champion is for one player with iron in hand.
        let hurt = self.rules.strength as f32 * if kind.is_boss() { 1.0 } else { 0.65 };
        let (at, element, by) = (b.at, kind.element, By::Foe(id));
        let burst = |due: u64, at: Location, reach: Reach, damage: f32| Burst { due, at, reach, damage: damage * hurt, element, then: Then::Nothing, by };
        match attack {
            Attack::Spouts => {
                for q in here {
                    self.bursts.push(burst(now + 30, up(&q.location, 0.7), Reach::Ball(2.6), 9.0));
                    for _ in 0..if b.angry { 5 } else { 3 } {
                        let mut r = || self.rng.unit() * 12.0 - 6.0;
                        let l = q.location.offset(r(), r() * 0.6, r());
                        self.bursts.push(burst(now + 30 + self.rng.below(18) as u64, l, Reach::Ball(2.6), 9.0));
                    }
                }
                sound("minecraft:block.bubble_column.whirlpool_ambient", at, 2.0, 0.6);
            }
            Attack::Whirl if d < 30.0 => {
                for k in 0..22 {
                    b.steps.push((now + 6 + 2 * k, Step::Tug));
                }
                self.bursts.push(burst(now + 56, up(&at, 3.0), Reach::Ball(6.5), 13.0));
                tell(here, "§5It draws the water in. Swim away from it!");
                sound("minecraft:block.bubble_column.whirlpool_inside", at, 3.0, 0.5);
            }
            Attack::Ink => {
                self.bursts.push(Burst { then: Then::Blind, ..burst(now + 24, up(&at, 4.0), Reach::Ball(12.0), 2.0) });
                b.steps.push((now + 30, Step::Dive));
                sound("minecraft:entity.squid.squirt", at, 3.0, 0.4);
            }
            Attack::Grab => {
                let near = |arm: &(i32, u64)| server::get_entity(arm.0).filter(|e| up(&e.location, 2.5).distance(&p.location) < REACH + 3.0);
                let Some(arm) = b.arms.iter().find_map(near) else { return false };
                self.loose.remove(&arm.id);
                let _ = arm.play("attack");
                b.steps.push((now + 16, Step::Hold { player: p.id, arm: arm.id, until: now + 116 }));
                p.send_action_bar("§5An arm has you. §6Hit it!");
                sound("minecraft:entity.squid.squirt", p.location, 1.5, 0.5);
            }
            Attack::Call => return self.call(id, b, at, p),
            Attack::Pearls => {
                let (to, _) = way(&up(&at, 1.5), &up(&p.location, 0.7));
                for side in if b.angry { &[-0.5, 0.0, 0.5][..] } else { &[0.0f64][..] } {
                    let (x, z) = (to.x * side.cos() - to.z * side.sin(), to.x * side.sin() + to.z * side.cos());
                    self.row(up(&at, 1.5), Vec3::new(x, to.y, z), 10, now + 14, 1.6, 7.0 * hurt, element, by);
                }
                sound("minecraft:block.amethyst_block.resonate", at, 2.0, 1.2);
            }
            Attack::Tide => {
                self.bursts.push(burst(now + 46, up(&p.location, 0.7), Reach::Sheet(20.0, 1.4), 12.0));
                if b.angry {
                    let other = if self.rng.chance(0.5) { 5.0 } else { -5.0 };
                    self.bursts.push(burst(now + 76, up(&p.location, 0.7 + other), Reach::Sheet(20.0, 1.4), 12.0));
                }
                tell(here, "§dThe tide shines. Swim over it or under it!");
                sound("minecraft:block.beacon.power_select", at, 2.0, 0.5);
            }
            Attack::Veil if d > 5.0 => {
                let yaw = (p.location.yaw as f64).to_radians();
                let to = p.location.offset(yaw.sin() * 3.0, 0.3, -yaw.cos() * 3.0);
                if to.distance(&b.home.center()) > LEASH || solid(to.block()) || solid(to.block().offset(0, 1, 0)) {
                    return false;
                }
                particles("minecraft:bubble", &up(&at, 1.0), 60, 0.8, 0.1);
                server::teleport(id, Location { yaw: p.location.yaw, pitch: 0.0, ..to });
                particles("minecraft:glow", &up(&to, 1.0), 40, 0.8, 0.1);
                sound("minecraft:entity.illusioner.mirror_move", to, 1.5, 1.2);
                b.at = to;
                self.bursts.push(burst(now + 22, up(&to, 1.0), Reach::Ball(3.6), 8.0));
            }
            Attack::Shell if b.health < b.max_health * 0.85 => {
                b.shell = now + 110;
                b.open = now + 230;
                sound("minecraft:block.shulker_box.close", at, 2.0, 0.5);
                tell(here, "§6Her shell closes. Blades slide off it!");
            }
            Attack::Feast if b.health < b.max_health * 0.9 => {
                b.helpers.retain(|h| server::get_entity(*h).is_some_and(|e| e.health > 0.0));
                if b.helpers.is_empty() {
                    return false;
                }
                for h in &b.helpers {
                    if let Some(e) = server::get_entity(*h) {
                        for k in 0..8 {
                            let t = k as f64 / 8.0;
                            particles("minecraft:glow", &e.location.offset((at.x - e.location.x) * t, 1.0 + (at.y - e.location.y) * t, (at.z - e.location.z) * t), 2, 0.05, 0.0);
                        }
                    }
                }
                server::set_health(id, (b.health + b.max_health * 0.03 * b.helpers.len() as f32).min(b.max_health));
                particles("minecraft:heart", &up(&at, 3.0), 6, 0.6, 0.0);
                sound("minecraft:entity.witch.drink", at, 1.5, 0.6);
                tell(here, "§dHer jellies give her their light. Strike them down!");
            }
            Attack::Nova if d < 7.5 => {
                self.bursts.push(Burst { then: Then::Throw, ..burst(now + 28, up(&at, 1.0), Reach::Ball(if kind.is_boss() { 6.5 } else { 4.5 }), 9.0) });
                sound(if element == Element::Steam { "minecraft:block.piston.extend" } else { "minecraft:block.conduit.activate" }, at, 1.5, 0.6);
            }
            Attack::Drill if d > 2.0 => {
                let (to, _) = way(&at, &p.location);
                for side in if b.angry { &[-0.4, 0.0, 0.4][..] } else { &[0.0f64][..] } {
                    let (x, z) = (to.x * side.cos() - to.z * side.sin(), to.x * side.sin() + to.z * side.cos());
                    self.row(up(&at, 0.7), Vec3::new(x, 0.0, z), 7, now + 18, 1.7, 9.0 * hurt, element, by);
                }
                sound("minecraft:block.grindstone.use", at, 1.5, 0.5);
            }
            _ => return false,
        }
        true
    }

    /// A row of bursts, one after the other, until a wall stops it.
    #[allow(clippy::too_many_arguments)]
    pub fn row(&mut self, at: Location, to: Vec3, steps: u64, due: u64, r: f64, damage: f32, element: Element, by: By) {
        for k in 1..=steps {
            let l = at.offset(to.x * 2.0 * k as f64, to.y * 2.0 * k as f64, to.z * 2.0 * k as f64);
            if solid(l.block()) {
                break;
            }
            self.bursts.push(Burst { due: due + 3 * k, at: l, reach: Reach::Ball(r), damage, element, then: Then::Nothing, by });
        }
    }

    fn call(&mut self, id: i32, b: &mut Live, at: Location, p: &Player) -> bool {
        let kind = &FOES[b.foe];
        b.helpers.retain(|h| server::get_entity(*h).is_some_and(|e| e.health > 0.0));
        let mut came = false;
        for _ in 0..if b.angry { 3 } else { 2 } {
            if b.helpers.len() >= if kind.is_boss() { HELPERS } else { 1 } {
                break;
            }
            let a = self.rng.unit() * TAU;
            let spot = at.offset(a.cos() * 5.0, if kind.is_boss() { 3.0 } else { 0.0 }, a.sin() * 5.0);
            let Some(helper) = self.rng.pick(kind.helpers).filter(|_| !solid(spot.block()) && !solid(spot.block().offset(0, 1, 0))) else { continue };
            // Without loot: a fight must not be a farm.
            if let Ok(h) = server::spawn_entity(helper, spot, Some("{DeathLootTable:\"minecraft:empty\"}")) {
                let _ = server::set_saved(h, false);
                let _ = server::set_data(DataHolder::Entity(h), "helps", Some(&id.to_string()));
                let _ = server::set_attack_target(h, Some(p.id));
                particles("minecraft:bubble", &up(&spot, 0.8), 20, 0.4, 0.05);
                b.helpers.push(h);
                came = true;
            }
        }
        if came {
            sound("minecraft:entity.evoker.prepare_summon", at, 1.5, 0.7);
        }
        came
    }

    /// What was begun goes on.
    fn step(&mut self, id: i32, now: u64, players: &[Player]) {
        let Some(mut b) = self.live.remove(&id) else { return };
        let hurt = self.rules.strength as f32;
        let home = b.home.center();
        if let Some(e) = server::get_entity(id) {
            b.at = e.location;
        }
        let here: Vec<&Player> = players.iter().filter(|p| fights(p) && p.location.dimension == home.dimension && p.location.distance(&home) < ARENA).collect();
        for (_, what) in b.steps.extract_if(.., |s| s.0 <= now).collect::<Vec<_>>() {
            match what {
                Step::Tug => {
                    let mouth = up(&b.at, 3.0);
                    for q in &here {
                        let (to, far) = way(&q.location, &mouth);
                        if (1.5..30.0).contains(&far) {
                            server::add_velocity(q.id, times(to, 0.075));
                            particles("minecraft:bubble", &up(&q.location, 1.0), 4, 0.5, 0.05);
                        }
                    }
                }
                Step::Hold { player, arm, until } => {
                    let (Some(q), Some(e)) = (here.iter().find(|q| q.id == player), server::get_entity(arm)) else { continue };
                    if self.loose.remove(&arm) || now >= until {
                        q.send_action_bar("§aIt lets go.");
                        continue;
                    }
                    let (to, far) = way(&q.location, &up(&e.location, 3.0));
                    if far > REACH + 6.0 {
                        continue;
                    }
                    server::set_velocity(q.id, times(to, (far * 0.1).min(0.5)));
                    particles("minecraft:squid_ink", &up(&q.location, 1.0), 3, 0.3, 0.02);
                    if (until - now) % 20 < 4 {
                        server::damage(q.id, 3.0 * hurt, Some(id));
                    }
                    b.steps.push((now + 4, what));
                }
                Step::Dive => {
                    let elsewhere: Vec<Location> = pits(&home).into_iter().filter(|l| l.distance(&b.at) > 6.0).collect();
                    if let Some(to) = self.rng.pick(&elsewhere) {
                        particles("minecraft:squid_ink", &up(&b.at, 4.0), 200, 3.0, 0.1);
                        server::teleport(id, Location { yaw: b.at.yaw, pitch: 0.0, ..*to });
                        let _ = server::play_animation(id, "rise");
                        b.at = *to;
                    }
                }
            }
        }
        self.live.insert(id, b);
    }

    /// Show what is about to burst, and let burst what is due.
    fn burst(&mut self, now: u64, players: &[Player]) {
        let due: Vec<Burst> = self.bursts.extract_if(.., |b| b.due <= now).collect();
        let shown: Vec<(Location, Reach, Element)> = self.bursts.iter().filter(|b| matches!(b.by, By::Foe(_)) && b.due < now + 50).map(|b| (b.at, b.reach, b.element)).collect();
        for (at, reach, element) in shown {
            let n = match reach {
                Reach::Ball(r) => (r * 3.0) as u32,
                Reach::Sheet(r, _) => (r * 1.6) as u32,
            };
            for _ in 0..n.min(32) {
                let l = reach.edge(&at, self.rng.unit(), self.rng.unit(), self.rng.unit());
                particles(look(element).0, &l, 1, 0.0, 0.0);
            }
        }
        // A row is many bursts at once; one sound for each place is enough.
        let mut loud = 0;
        for b in due {
            let (_, puff, noise) = look(b.element);
            match b.reach {
                Reach::Ball(r) => particles(puff, &b.at, (r * 10.0) as u32, r * 0.45, 0.06),
                Reach::Sheet(r, _) => {
                    for _ in 0..90 {
                        let l = b.reach.edge(&b.at, self.rng.unit(), self.rng.unit(), self.rng.unit());
                        particles(puff, &l, 2, r * 0.03, 0.05);
                    }
                }
            }
            if loud < 3 {
                loud += 1;
                sound(noise, b.at, 1.0, 0.8);
            }
            let struck = |id: i32, l: &Location, attacker: Option<i32>, heavy: bool| {
                server::damage(id, b.damage, attacker);
                match b.then {
                    Then::Throw if !heavy => server::add_velocity(id, times(way(&b.at, &up(l, 0.7)).0, 0.7)),
                    Then::Blind => {
                        server::add_effect(id, &Effect::new("minecraft:blindness", 4, 0));
                        server::add_effect(id, &Effect::new("minecraft:darkness", 6, 0));
                    }
                    _ => {}
                }
            };
            let hit = |l: &Location| l.dimension == b.at.dimension && b.reach.holds(&b.at, l);
            match b.by {
                By::Foe(id) => {
                    let from = self.live.contains_key(&id).then_some(id);
                    players.iter().filter(|p| fights(p) && hit(&p.location)).for_each(|p| struck(p.id, &p.location, from, false));
                }
                By::Player(id) => {
                    let wide = match b.reach {
                        Reach::Ball(r) | Reach::Sheet(r, _) => r,
                    };
                    let heavy = |e: &Entity| self.live.contains_key(&e.id) || e.kind == ARM;
                    server::entities_near(b.at, wide + 3.0).iter().filter(|e| hostile(e) && (hit(&e.location) || (heavy(e) && e.location.distance(&b.at) < wide + 3.0))).for_each(|e| struck(e.id, &e.location, Some(id), heavy(e)));
                }
            }
        }
    }

    // ---------- boss bars ----------

    fn show_bars(&mut self, players: &[Player], now: u64) {
        let mut shown = HashSet::new();
        for (id, b) in self.live.iter().filter(|l| l.1.alert) {
            let kind = &FOES[b.foe];
            let title = match () {
                _ if !b.arms.is_empty() => format!("§b{} §7({} arms)", kind.name, b.arms.len()),
                _ if now < b.shell => format!("§b{} §7(closed)", kind.name),
                _ if now < b.open => format!("§b{} §e(open)", kind.name),
                _ => format!("§b{}", kind.name),
            };
            let colour = match kind.element {
                Element::Ink => BarColor::Purple,
                Element::Pearl => BarColor::Pink,
                Element::Steam => BarColor::Yellow,
            };
            let style = if kind.is_boss() { BarStyle::Notched10 } else { BarStyle::Solid };
            let bar = BossBar::new(&title, (b.health / b.max_health.max(1.0)).clamp(0.0, 1.0)).color(colour).style(style);
            let far = if kind.is_boss() { ARENA + 8.0 } else { NOTICE + 8.0 };
            for p in players.iter().filter(|p| p.location.dimension == b.at.dimension && p.location.distance(&b.at) < far) {
                // A bar would give away what is behind a wall.
                if self.sight.sees(p, *id, &b.at, now) {
                    p.set_boss_bar(&format!("fathoms{id}"), &bar);
                    shown.insert((p.id, *id));
                }
            }
        }
        for (player, id) in self.bars.difference(&shown) {
            server::remove_boss_bar(*player, &format!("fathoms{id}"));
        }
        self.bars = shown;
        self.tell_bars(now);
    }

    /// Who sees a bar, for plugins that want the same place.
    fn tell_bars(&mut self, now: u64) {
        if let Some(said) = self.told.news(now, self.bars.iter().map(|b| (b.0, Some(b.1)))) {
            server::publish(bars::TOPIC, &said);
        }
    }

    fn hide_bars(&mut self, foe: i32) {
        self.bars.retain(|(player, id)| {
            if *id == foe {
                server::remove_boss_bar(*player, &format!("fathoms{id}"));
            }
            *id != foe
        });
        self.tell_bars(server::current_tick());
    }
}

fn tell(here: &[&Player], what: &str) {
    here.iter().for_each(|p| p.send_action_bar(what));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_written_down_and_read_back() {
        let bell = BlockPos::in_dimension(Dimension::Overworld, 120, -44, -8);
        let back = read_pos(&save_pos(bell)).unwrap();
        assert_eq!((back.x, back.y, back.z), (120, -44, -8));
        assert!(["", "0 1 1", "x 1 1 1"].iter().all(|t| read_pos(t).is_none()));
    }

    #[test]
    fn one_can_swim_out_of_everything() {
        let middle = Location::new(0.0, 30.0, 0.0);
        let at = |x, y| Location::new(x, y - 0.7, 0.0);
        let ball = Reach::Ball(2.6);
        assert!(ball.holds(&middle, &at(2.0, 31.0)) && !ball.holds(&middle, &at(0.0, 33.0)) && !ball.holds(&middle, &at(3.0, 30.0)));
        let tide = Reach::Sheet(20.0, 1.4);
        assert!(tide.holds(&middle, &at(19.0, 31.0)) && !tide.holds(&middle, &at(0.0, 32.5)) && !tide.holds(&middle, &at(0.0, 27.5)));
    }

    #[test]
    fn what_shows_is_where_it_hurts() {
        let middle = Location::new(5.0, 30.0, 5.0);
        for k in 0..50 {
            let n = |m: f64| (k as f64 * m).fract();
            let l = Reach::Ball(4.0).edge(&middle, n(0.37), n(0.71), 0.0);
            assert!((l.distance(&middle) - 4.0).abs() < 1e-6);
            assert!(Reach::Sheet(20.0, 1.4).holds(&middle, &up(&Reach::Sheet(20.0, 1.4).edge(&middle, n(0.37), n(0.71), n(0.13)), -0.7)));
        }
    }
}
