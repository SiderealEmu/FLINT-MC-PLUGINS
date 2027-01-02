//! What bosses and champions do: how they wake, fight, fall and go back to sleep.
//!
//! What is announced (`Burst`) shows itself on the ground first and hurts a moment later, so
//! every attack can be walked out of, jumped over or looked away from.

use crate::config::Bosses;
use crate::foes::{self, Attack, Element, FOES};
use crate::rng::Rng;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use sight::Sight;
use std::cell::{LazyCell, OnceCell};
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// Ticks between two looks at each foe. The plugin beats every two ticks.
const ACT: u64 = 10;
/// How far from its home a foe goes, and how far around that players are in the fight.
const LEASH: f64 = 24.0;
const ARENA: f64 = 40.0;
/// How near a player has to come before a champion minds.
const NOTICE: f64 = 18.0;
/// Ticks without anyone to fight before a boss goes back to sleep and a champion recovers.
const PATIENCE: u64 = 400;
const HELPERS: usize = 4;
/// The most one blow takes from a boss.
const HARDEST_BLOW: f32 = 45.0;
/// How far a pool of light reaches.
const POOL: f64 = 3.2;
const DAY: f64 = 24_000.0;

/// The most a player and what comes with their chunks may be apart to be met.
const MEET: f64 = 56.0;

/// Everybody online, asked for once in a beat and only when something needs to know: all of them
/// are copied over from the server each time, and most beats only show where it will hurt.
#[derive(Default)]
pub struct Online(OnceCell<Vec<Player>>);

impl Online {
    pub fn all(&self) -> &[Player] {
        self.0.get_or_init(server::online_players)
    }
}

/// Something a foe does a little later.
#[derive(Clone, Copy)]
enum Step {
    /// Lightning is announced where every player stands now.
    Bolt,
    Tug,
    /// The pools of light shine, so that everyone finds one.
    Shine,
    /// The light goes out: whoever stands in no pool is struck.
    Eclipse,
    /// From now on nobody may move.
    Listen,
    /// Whoever moved since is struck.
    Strike,
    /// Runs this way for some ticks.
    Run { x: f64, z: f64, until: u64 },
}

/// A boss or champion that is awake.
struct Live {
    foe: usize,
    /// The seal of a boss; where a champion lives.
    home: BlockPos,
    at: Location,
    health: f32,
    max_health: f32,
    /// When each attack may come again.
    next: Vec<u64>,
    steps: Vec<(u64, Step)>,
    /// When it last saw somebody to fight.
    seen: u64,
    /// Whether it has noticed anyone. A boss always has.
    alert: bool,
    angry: bool,
    /// Its guard is up until, and open to blows until.
    shell: u64,
    open: u64,
    helpers: Vec<i32>,
    /// Where light is left while it swallows the rest.
    pools: Vec<Location>,
    /// Where everyone stood when it began to listen.
    stood: Vec<(i32, Location)>,
    /// Who hurt it, by UUID.
    fighters: HashSet<String>,
    /// What its bar says: the title and how full it is.
    bar: (String, f32),
}

#[derive(Clone, Copy, PartialEq)]
pub enum By {
    Foe(i32),
    Player(i32),
}

/// What a burst does besides hurting.
#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Nothing,
    /// Holds whom it hits in place.
    Hold,
    /// Throws them away from its middle.
    Throw,
    /// Lightning, to be seen and heard.
    Flash,
}

/// Something announced that happens a moment later.
pub struct Burst {
    pub due: u64,
    pub at: Location,
    /// It hurts between these distances.
    pub from: f64,
    pub to: f64,
    pub damage: f32,
    pub element: Element,
    pub then: Then,
    pub by: By,
}

/// A boss on its way: its seal shines until it is there.
struct Waking {
    due: u64,
    seal: BlockPos,
    foe: usize,
}

pub struct Fight {
    pub rules: Bosses,
    pub rng: Rng,
    live: HashMap<i32, Live>,
    waking: Vec<Waking>,
    pub bursts: Vec<Burst>,
    bars: HashSet<(i32, i32)>,
    /// What the other plugins were told of them.
    told: bars::Told,
    sight: Sight,
    pub ground: Ground,
}

pub fn up(l: &Location, h: f64) -> Location {
    l.offset(0.0, h, 0.0)
}

pub fn fights(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

pub fn particles(id: &str, at: &Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, *at, count, Vec3::new(spread, spread * 0.6, spread), speed, None);
}

pub fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(id, at, volume, pitch, None);
}

fn flat(a: &Location, b: &Location) -> f64 {
    (a.x - b.x).hypot(a.z - b.z)
}

/// A direction along the ground from `a` to `b`.
pub fn towards(a: &Location, b: &Location) -> (f64, f64) {
    let d = flat(a, b).max(0.01);
    ((b.x - a.x) / d, (b.z - a.z) / d)
}

/// Kinds of blocks remembered at most.
const KINDS: usize = 1024;

/// What of the ground carries somebody. What a kind of block is like stays the same, so the
/// server is asked once for each.
#[derive(Default)]
pub struct Ground(HashMap<String, Kind>);

#[derive(Clone, Copy)]
struct Kind {
    /// The server knows it and it is solid.
    holds: bool,
    /// Nobody fits in: it is solid or unknown.
    fills: bool,
    lava: bool,
}

impl Ground {
    fn kind(&mut self, block: &str) -> Kind {
        if let Some(known) = self.0.get(block) {
            return *known;
        }
        let solid = server::get_block_info(block).map(|i| i.solid);
        let kind = Kind { holds: solid == Some(true), fills: solid != Some(false), lava: block.starts_with("minecraft:lava") };
        if self.0.len() >= KINDS {
            self.0.clear();
        }
        self.0.insert(block.to_string(), kind);
        kind
    }

    pub fn holds(&mut self, block: &str) -> bool {
        self.kind(block).holds
    }

    /// The nearest place to stand at a column, a few blocks up or down.
    pub fn footing(&mut self, l: &Location) -> Option<Location> {
        let middle = l.block();
        let dy = foothold(|dy| {
            let k = self.kind(&server::get_block(middle.offset(0, dy, 0)));
            (k.fills, k.lava)
        })?;
        Some(Location { y: (middle.y + dy) as f64, ..*l })
    }
}

/// How far up or down one can stand, with whether a block of the column is full and whether it
/// is lava. Asks for each block once and only when it matters.
fn foothold(mut block: impl FnMut(i32) -> (bool, bool)) -> Option<i32> {
    let mut known = [None; 9];
    let mut at = |dy: i32| *known[(dy + 4) as usize].get_or_insert_with(|| block(dy));
    [0, 1, -1, 2, -2, 3, -3].into_iter().find(|dy| at(*dy) == (false, false) && !at(dy + 1).0 && at(dy - 1).0)
}

/// How many of a mob of ours the game has, in all dimensions. (None: it did not say.) Much
/// cheaper than to look around everybody.
pub fn count_of(mob: &str) -> Option<usize> {
    counted(&server::run_command(&format!("execute if entity @e[type=lastlight:{mob}]")))
}

/// What `execute if entity` answered.
fn counted(said: &[String]) -> Option<usize> {
    match said {
        [one] if one == "Test failed" => Some(0),
        [one] => one.strip_prefix("Test passed. Count: ")?.parse().ok(),
        _ => None,
    }
}

/// A mob that a player's magic may hurt.
pub fn hostile(e: &Entity) -> bool {
    const FRIENDS: &[&str] = &[
        "player", "villager", "wandering_trader", "iron_golem", "copper_golem", "snow_golem", "armor_stand", "mannequin", "wolf", "cat", "parrot", "horse", "donkey", "mule", "camel", "llama",
        "trader_llama", "allay", "happy_ghast", "strider", "skeleton_horse", "zombie_horse", "mooshroom", "axolotl", "fox", "nautilus", "zombie_nautilus", "bee", "cow", "sheep", "pig", "chicken",
        "goat", "rabbit", "turtle", "panda", "sniffer", "dolphin", "frog", "lastlight:stargrazer", "lastlight:lanternmoth", "lastlight:drifter",
    ];
    // Townsfolk has people and guards of its own.
    e.health > 0.0 && !e.kind.starts_with("townsfolk:") && !FRIENDS.contains(&e.kind.strip_prefix("minecraft:").unwrap_or(&e.kind))
}

/// What shows where it will hurt, what bursts, and how that sounds.
fn look(e: Element) -> (&'static str, &'static str, &'static str) {
    match e {
        Element::Star => ("minecraft:end_rod", "minecraft:firework", "minecraft:entity.firework_rocket.large_blast"),
        Element::Void => ("minecraft:reverse_portal", "minecraft:portal", "minecraft:entity.shulker_bullet.hit"),
        Element::Glass => ("minecraft:witch", "minecraft:enchanted_hit", "minecraft:block.glass.break"),
        Element::Hush => ("minecraft:sculk_soul", "minecraft:squid_ink", "minecraft:block.sculk_shrieker.break"),
        Element::Bone => ("minecraft:crit", "minecraft:white_ash", "minecraft:block.bone_block.break"),
    }
}

/// What the element does to whom it hits, besides the damage.
fn touch(e: Element, id: i32) {
    let effect = |name: &str, seconds, level| {
        server::add_effect(id, &Effect::new(name, seconds, level));
    };
    match e {
        Element::Star => effect("minecraft:glowing", 5, 0),
        Element::Void => effect("minecraft:slowness", 3, 0),
        Element::Glass => effect("minecraft:weakness", 4, 0),
        Element::Hush => effect("minecraft:darkness", 4, 0),
        Element::Bone => {}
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

/// Whether a seal stands in the place its boss belongs to, or an operator blessed it.
fn at_home(seal: BlockPos, foe: usize) -> bool {
    if storage::get(&format!("blessed/{}", save_pos(seal))).is_some() {
        return true;
    }
    let Some(place) = crate::list::PLACES.iter().find(|p| p.boss == Some(FOES[foe].id)) else { return false };
    server::structures_at(seal).iter().any(|s| s.in_piece && s.id.strip_prefix("lastlight:") == Some(place.id))
}

impl Fight {
    pub fn new(rules: Bosses, rng: Rng) -> Fight {
        Fight { rules, rng, live: HashMap::new(), waking: Vec::new(), bursts: Vec::new(), bars: HashSet::new(), told: bars::Told::default(), sight: Sight::new(200), ground: Ground::default() }
    }

    pub fn is_live(&self, id: i32) -> bool {
        self.live.contains_key(&id)
    }

    pub fn stop(&mut self) {
        for (player, foe) in self.bars.drain() {
            server::remove_boss_bar(player, &format!("lastlight{foe}"));
        }
    }

    pub fn quit(&mut self, player: i32) {
        self.bars.retain(|(p, _)| *p != player);
    }

    /// Every two ticks.
    pub fn beat(&mut self, beat: u64, now: u64, online: &Online) {
        for w in self.waking.extract_if(.., |w| w.due <= now).collect::<Vec<_>>() {
            self.wake(w.foe, w.seal, online.all());
        }
        for w in &self.waking {
            let c = up(&w.seal.center(), 0.8);
            let turn = now as f64 * 0.35;
            let r = (w.due - now) as f64 / 60.0 * 4.0;
            for k in 0..3 {
                let a = turn + k as f64 * TAU / 3.0;
                particles(look(FOES[w.foe].element).0, &c.offset(a.cos() * r, 0.3, a.sin() * r), 2, 0.05, 0.01);
            }
        }
        for id in self.live.iter().filter(|l| l.1.steps.iter().any(|s| s.0 <= now)).map(|l| *l.0).collect::<Vec<_>>() {
            self.step(id, now, online);
        }
        self.burst(now, online);
        if beat.is_multiple_of(ACT / 2) && !(self.live.is_empty() && self.bars.is_empty()) {
            let players = online.all();
            for id in self.live.keys().copied().collect::<Vec<_>>() {
                match server::get_entity(id).filter(|e| e.health > 0.0) {
                    Some(e) => self.act(id, &e, players, now),
                    None => {
                        self.live.remove(&id);
                        self.hide_bars(id);
                    }
                }
            }
            self.show_bars(players, now);
        }
        // Not in a beat in which they act: one long tick is worse than two short ones.
        if beat % 20 == 13 && self.any_new() {
            self.search(online.all());
        }
    }

    /// Whether there may be a foe somewhere that is not in `live`.
    fn any_new(&self) -> bool {
        FOES.iter().enumerate().any(|(i, foe)| count_of(foe.id).is_none_or(|n| n > self.live.values().filter(|l| l.foe == i).count()))
    }

    /// Find those that live in a place, or came back with their chunk.
    pub fn search(&mut self, players: &[Player]) {
        let places: Vec<Location> = players.iter().map(|p| p.location).collect();
        // A crowd costs one look, not one for everybody in it.
        for ball in crowd::balls(&places, MEET) {
            for e in server::entities_near(ball.middle, ball.radius) {
                if let Some(foe) = foes::of(&e.kind)
                    && e.health > 0.0
                    && !self.live.contains_key(&e.id)
                    && places.iter().any(|p| p.distance(&e.location) <= MEET)
                {
                    self.meet(&e, foe);
                }
            }
        }
    }

    /// Take a foe in that nobody woke: a champion of a place, or one that was here before.
    fn meet(&mut self, e: &Entity, foe: usize) {
        let home = e.data("home").and_then(|h| read_pos(&h));
        if let Some(home) = home {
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
            next: kind.attacks.iter().enumerate().map(|(i, a)| now + 50 + a.1 * (i as u64 + 1) / 4).collect(),
            steps: Vec::new(),
            seen: now,
            alert: kind.is_boss(),
            angry: false,
            shell: 0,
            open: 0,
            helpers: Vec::new(),
            pools: Vec::new(),
            stood: Vec::new(),
            fighters: HashSet::new(),
            bar: Default::default(),
        };
        self.live.insert(e.id, live);
    }

    // ---------- seals ----------

    /// Whether this block is the seal of a boss, standing where it belongs.
    pub fn is_seal(&self, pos: BlockPos, block: &str) -> Option<usize> {
        if block != "minecraft:lodestone" {
            return None;
        }
        let foe = foes::sealed_by(&server::get_block(pos.offset(0, -1, 0)))?;
        (!self.rules.only_at_home || at_home(pos, foe)).then_some(foe)
    }

    /// Somebody touched a lodestone. True when it is a seal (or looks like one).
    pub fn touch_seal(&mut self, p: &Player, seal: BlockPos) -> bool {
        let Some(foe) = foes::sealed_by(&server::get_block(seal.offset(0, -1, 0))) else { return false };
        let b = &FOES[foe];
        if self.rules.only_at_home && !at_home(seal, foe) {
            if !p.has_permission(crate::plugin::ADMIN) {
                p.send_action_bar("§7This seal is inactive here.");
                return true;
            }
            // Made with /place, or by an operator's hand: from now on it counts.
            let _ = storage::set(&format!("blessed/{}", save_pos(seal)), "1");
        }
        let near = |at: BlockPos| at.dimension == seal.dimension && at.center().distance(&seal.center()) < 2.0 * ARENA;
        self.search(std::slice::from_ref(p));
        if self.waking.iter().any(|w| near(w.seal)) || self.live.values().any(|l| FOES[l.foe].is_boss() && near(l.home)) {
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
                p.send_action_bar(&if days < 1.0 { format!("§7{} will respawn within a day.", b.name) } else { format!("§7{} will respawn in {} days.", b.name, days.ceil()) });
                sound("minecraft:block.respawn_anchor.deplete", seal.center(), 0.6, 0.5);
                return true;
            }
        }
        if server::run_command("difficulty").iter().any(|l| l.contains("Peaceful")) {
            p.send_action_bar("§7Bosses cannot be summoned on Peaceful difficulty.");
            return true;
        }
        let at = seal.center();
        sound("minecraft:block.respawn_anchor.charge", at, 1.5, 0.6);
        sound("minecraft:block.end_portal.spawn", at, 0.5, 0.7);
        self.waking.push(Waking { due: server::current_tick() + 60, seal, foe });
        true
    }

    /// The boss steps out beside its seal.
    pub fn wake(&mut self, foe: usize, seal: BlockPos, players: &[Player]) {
        let b = &FOES[foe];
        let middle = seal.center();
        let near: Vec<&Player> = players.iter().filter(|p| p.location.dimension == seal.dimension && p.location.distance(&middle) < ARENA).collect();
        let first = near.iter().min_by(|x, y| x.location.distance(&middle).total_cmp(&y.location.distance(&middle)));
        // Away from the players, and not into a wall.
        let turn = first.map_or(0.0, |p| (middle.z - p.location.z).atan2(middle.x - p.location.x));
        let at = [0.0, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.1]
            .into_iter()
            .find_map(|a: f64| self.ground.footing(&middle.offset((turn + a).cos() * 4.0, -0.5, (turn + a).sin() * 4.0)))
            .unwrap_or_else(|| up(&middle, 0.5));
        let players_in = if b.is_boss() { near.iter().filter(|p| fights(p)).count() } else { 1 };
        let most = b.max_health(self.rules.strength, players_in, self.rules.health_per_player);
        let mob = server::spawn_entity(&b.kind(), at, Some(&b.data(most, self.rules.strength))).map(server::get_entity);
        let Ok(Some(mob)) = mob else {
            return log(LogLevel::Warn, &format!("{} could not come: {:?}", b.name, mob.err()));
        };
        let _ = mob.set_data("home", &save_pos(seal));
        let _ = mob.play("rise");
        if b.is_boss() {
            server::strike_lightning(at, true);
            sound(b.roar, at, 2.0, 0.6);
            particles("minecraft:explosion_emitter", &at, 1, 0.0, 0.0);
            for p in &near {
                // The big line is short, so that it fits on every screen.
                if !titles::show_now(p, &format!("§e{}", b.name), "§6It wakes") {
                    p.send_title("§6Boss Awakened", &format!("§e{}", b.name));
                }
                p.send_action_bar(&format!("§7{}", b.greeting));
                self.sight.told(p.id, mob.id, server::current_tick());
            }
        }
        self.follow(&mob, foe, seal);
    }

    /// Send every foe that was woken back to sleep. Champions stay where they live.
    pub fn clear(&mut self) -> usize {
        let all: Vec<i32> = self.live.iter().filter(|l| FOES[l.1.foe].is_boss()).map(|l| *l.0).collect();
        for id in &all {
            if let Some(b) = self.live.remove(id) {
                self.dismiss(*id, &b);
            }
        }
        all.len()
    }

    /// A boss nobody fights goes back to sleep. Its seal can be touched again at once.
    fn dismiss(&mut self, id: i32, b: &Live) {
        particles("minecraft:large_smoke", &up(&b.at, 1.0), 60, 1.0, 0.05);
        sound(FOES[b.foe].roar, b.at, 1.0, 0.5);
        server::remove_entity(id);
        self.dismiss_helpers(b);
        self.hide_bars(id);
    }

    fn dismiss_helpers(&self, b: &Live) {
        for h in &b.helpers {
            if let Some(e) = server::get_entity(*h) {
                particles("minecraft:poof", &up(&e.location, 0.8), 12, 0.4, 0.05);
                server::remove_entity(*h);
            }
        }
    }

    // ---------- blows ----------

    /// Somebody or something hurts a mob.
    pub fn hurt(&mut self, entity: &Entity, amount: f32, cause: &str, attacker: Option<i32>) -> DamageOutcome {
        let Some(foe) = foes::of(&entity.kind) else { return DamageOutcome::Allow };
        if matches!(cause, "minecraft:generic_kill" | "minecraft:out_of_world") {
            return DamageOutcome::Allow;
        }
        // Its home does not hurt it, nor do its helpers.
        let Some(p) = attacker.and_then(server::get_player) else { return DamageOutcome::Cancel };
        if !self.live.contains_key(&entity.id) {
            self.meet(entity, foe);
        }
        let Some(b) = self.live.get_mut(&entity.id) else { return DamageOutcome::Allow };
        let now = server::current_tick();
        b.at = entity.location;
        b.alert = true;
        b.seen = now;
        b.fighters.insert(p.uuid);
        let mut hit = amount.min(HARDEST_BLOW);
        if now < b.shell {
            sound("minecraft:item.shield.block", entity.location, 1.0, 0.7);
            hit *= 0.1;
        } else if now < b.open {
            particles("minecraft:crit", &up(&entity.location, 1.5), 12, 0.8, 0.3);
            hit *= 1.5;
        }
        DamageOutcome::Change(hit)
    }

    /// A foe is beaten: everyone who fought it gets a share. True when it was one.
    pub fn fallen(&mut self, e: &Entity, killer: Option<i32>) -> bool {
        let Some(live) = self.live.remove(&e.id) else { return false };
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
            return true;
        }
        particles("minecraft:totem_of_undying", &up(&at, 1.5), if b.is_boss() { 120 } else { 50 }, 0.8, 0.5);
        for p in &winners {
            let key = format!("beaten/{}/{}", p.uuid, b.id);
            let before = storage::get_as::<u32>(&key).unwrap_or(0);
            for item in b.loot(&mut self.rng, before == 0) {
                if p.give_stack(&item).is_err() {
                    let _ = server::drop_item(&item, p.location);
                }
            }
            let _ = storage::set(&key, before + 1);
            crate::plugin::did(p, &format!("beat/{}", b.id), 1);
            if b.is_boss() {
                server::give_experience(p.id, 300);
                server::run_command(&format!("advancement grant {} only lastlight:beaten/{}", p.name, b.id));
                let (name, line) = ("§6Victory", format!("§7{} is no more", b.name));
                if !titles::show_now(p, name, &line) {
                    p.send_title(name, &line);
                }
            } else {
                p.send_action_bar(&format!("§6{}§7 has been defeated.", b.name));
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
                server::broadcast(&format!("§6{}§7 beat §6{}§7.", names.join("§7, §6"), b.name));
            }
        }
        true
    }

    // ---------- the fight ----------

    /// One look at a foe: who it fights, where it is, what it does next.
    fn act(&mut self, id: i32, e: &Entity, players: &[Player], now: u64) {
        let Some(mut b) = self.live.remove(&id) else { return };
        let kind = &FOES[b.foe];
        (b.at, b.health, b.max_health) = (e.location, e.health, e.max_health);
        let home = b.home.center();
        let (spark, ..) = look(kind.element);
        let near = |p: &&Player| fights(p) && p.location.dimension == home.dimension && p.location.distance(&home) < ARENA;
        let mut here: Vec<&Player> = players.iter().filter(near).collect();
        if !b.alert {
            // A champion minds whom it can see.
            let eyes = up(&b.at, 1.6 * kind.scale);
            b.alert = here.iter().any(|p| {
                let to = p.eyes();
                let far = to.distance(&eyes);
                far < NOTICE && server::raycast(eyes, Vec3::new(to.x - eyes.x, to.y - eyes.y, to.z - eyes.z), far, RayStops::BLOCKS, Some(id)).is_none()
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
            server::remove_effect(id, "minecraft:speed");
        }
        // It keeps to its home.
        if b.at.distance(&home) > LEASH || b.at.y < home.y - 8.0 {
            let back = self.ground.footing(&home.offset(2.5, 0.0, 0.0)).or_else(|| self.ground.footing(&home)).unwrap_or_else(|| up(&home, 0.5));
            particles(spark, &up(&b.at, 1.0), 40, 0.6, 0.1);
            server::teleport(id, back);
            sound("minecraft:entity.enderman.teleport", back, 1.0, 0.5);
            b.at = back;
            b.steps.clear();
        }
        if kind.is_boss() {
            particles(spark, &up(&b.at, kind.scale), 2, 0.6, 0.02);
        }
        if !b.angry && b.health < b.max_health * 0.5 {
            b.angry = true;
            let _ = e.play("roar");
            sound(kind.roar, b.at, 2.0, 0.8);
            particles("minecraft:angry_villager", &up(&b.at, 2.0 * kind.scale), 10, 0.8, 0.0);
            server::add_effect(id, &Effect::forever("minecraft:speed", 0));
        }
        if now < b.shell {
            self.guard(id, &b, now);
            self.live.insert(id, b);
            return;
        }
        if b.open > now {
            particles("minecraft:campfire_cosy_smoke", &up(&b.at, 1.5), 2, 0.5, 0.02);
        }
        // Fresh places: `players` was read this very tick, but who died since is out.
        here.retain(|p| p.location.distance(&b.at) < ARENA && (p.location.y - b.at.y).abs() < 14.0);
        let target = here.iter().map(|p| (*p, p.location.distance(&b.at))).min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((p, d)) = target.filter(|t| b.steps.is_empty() && (kind.is_boss() || t.1 < NOTICE + 4.0)) {
            for (i, (attack, wait)) in kind.attacks.iter().enumerate() {
                if now >= b.next[i] && self.attack(*attack, id, &mut b, p, d, &here, now) {
                    let _ = e.play(match attack {
                        Attack::Rings | Attack::Star | Attack::Leap => "slam",
                        Attack::Charge | Attack::Blink => "sweep",
                        Attack::Call | Attack::Shell | Attack::Eclipse | Attack::Silence => "roar",
                        _ => "cast",
                    });
                    // Quicker once it is angry, and never quite in time.
                    let wait = if b.angry { wait * 2 / 3 } else { *wait };
                    b.next[i] = now + wait + self.rng.below(30) as u64;
                    // One thing at a time, and a breath after it.
                    let breath = if kind.is_boss() { 36 } else { 60 };
                    for n in &mut b.next {
                        *n = (*n).max(now + breath);
                    }
                    break;
                }
            }
        }
        self.live.insert(id, b);
    }

    /// Start an attack. False when this was not the moment.
    #[allow(clippy::too_many_arguments)]
    fn attack(&mut self, attack: Attack, id: i32, b: &mut Live, p: &Player, d: f64, here: &[&Player], now: u64) -> bool {
        let kind = &FOES[b.foe];
        // Champions are for one player with iron in hand.
        let hurt = self.rules.strength as f32 * if kind.is_boss() { 1.0 } else { 0.65 };
        let (at, element, by) = (b.at, kind.element, By::Foe(id));
        let burst = |due: u64, at: Location, to: f64, damage: f32| Burst { due, at, from: 0.0, to, damage: damage * hurt, element, then: Then::Nothing, by };
        match attack {
            Attack::Rings => {
                for k in 0..3u64 {
                    let r = 2.0 + 3.0 * k as f64;
                    self.bursts.push(Burst { from: r - 1.6, ..burst(now + 24 + 14 * k, at, r + 1.6, 8.0) });
                }
                sound(kind.roar, at, 1.5, 0.7);
            }
            Attack::Rain => {
                for q in here {
                    self.bursts.push(burst(now + 28, q.location, 2.4, 9.0));
                    for _ in 0..if b.angry { 5 } else { 3 } {
                        let (a, r) = (self.rng.unit() * TAU, 3.0 + self.rng.unit() * 6.0);
                        if let Some(l) = self.ground.footing(&q.location.offset(a.cos() * r, 0.0, a.sin() * r)) {
                            self.bursts.push(burst(now + 28 + self.rng.below(16) as u64, l, 2.4, 9.0));
                        }
                    }
                }
                sound("minecraft:entity.ghast.warn", at, 1.2, 0.6);
            }
            Attack::Line => {
                let (x, z) = towards(&at, &p.location);
                for side in if b.angry { &[-0.45, 0.0, 0.45][..] } else { &[0.0][..] } {
                    self.row(at, (x, z), *side, 8, now + 16, 1.5, 6.0 * hurt, element, by);
                }
                sound("minecraft:entity.evoker.prepare_attack", at, 1.2, 1.1);
            }
            Attack::Star if d < 14.0 => {
                let rays = if b.angry { 8 } else { 6 };
                let turn = self.rng.unit() * TAU;
                for k in 0..rays {
                    self.row(at, (1.0, 0.0), turn + k as f64 * TAU / rays as f64, 6, now + 24, 1.4, 8.0 * hurt, element, by);
                }
                sound(kind.roar, at, 1.5, 0.9);
            }
            Attack::Nova if d < 7.0 => {
                self.bursts.push(burst(now + 28, at, 6.0, 9.0));
                particles(look(element).0, &up(&at, 1.0), 60, 2.2, 0.05);
                sound("minecraft:block.beacon.power_select", at, 1.5, 0.6);
            }
            Attack::Leap if (6.0..24.0).contains(&d) => {
                let (x, z) = towards(&at, &p.location);
                let v = (d * 0.13).min(1.9);
                server::set_velocity(id, Vec3::new(x * v, 0.55, z * v));
                self.bursts.push(burst(now + 22, p.location, 3.0, 9.0));
                sound(kind.roar, at, 1.5, 1.2);
            }
            Attack::Charge if d > 3.0 => {
                let (x, z) = towards(&at, &p.location);
                let far = ((d + 5.0) / 1.8).clamp(4.0, 12.0) as u64;
                for k in 1..=far {
                    // Two ticks for each step: 0.9 blocks a tick.
                    if let Some(l) = self.ground.footing(&at.offset(x * 1.8 * k as f64, 0.0, z * 1.8 * k as f64)) {
                        self.bursts.push(burst(now + 20 + 2 * k, l, 1.9, 10.0));
                    }
                }
                server::add_effect(id, &Effect::new("minecraft:slowness", 1, 6));
                b.steps.push((now + 20, Step::Run { x, z, until: now + 20 + 2 * far }));
                sound(kind.roar, at, 1.5, 0.9);
            }
            Attack::Blink if d > 4.0 => {
                let yaw = (p.location.yaw as f64).to_radians();
                let Some(to) = self.ground.footing(&p.location.offset(yaw.sin() * 3.0, 0.0, -yaw.cos() * 3.0)) else { return false };
                if to.distance(&b.home.center()) > LEASH {
                    return false;
                }
                let spark = look(element).1;
                particles(spark, &up(&at, 1.0), 50, 0.5, 0.1);
                server::teleport(id, Location { yaw: p.location.yaw, pitch: 0.0, ..to });
                particles(spark, &up(&to, 1.0), 50, 0.5, 0.1);
                sound("minecraft:entity.illusioner.mirror_move", to, 1.5, 0.8);
                b.at = to;
                self.bursts.push(burst(now + 22, to, 3.5, 7.0));
            }
            Attack::Call => return self.call(id, b, at),
            Attack::Pull if d < 20.0 => {
                for k in 0..15 {
                    b.steps.push((now + 6 + 2 * k, Step::Tug));
                }
                self.bursts.push(burst(now + 40, at, 5.0, 11.0));
                tell(here, "§5It pulls. Run away from it!");
                sound("minecraft:block.portal.trigger", at, 0.8, 1.6);
            }
            Attack::Eclipse => {
                let home = b.home.center();
                let turn = self.rng.unit() * TAU;
                b.pools = (0..3)
                    .filter_map(|k| {
                        let (a, r) = (turn + k as f64 * TAU / 3.0, 6.0 + self.rng.unit() * 6.0);
                        self.ground.footing(&home.offset(a.cos() * r, 0.0, a.sin() * r))
                    })
                    .collect();
                if b.pools.is_empty() {
                    return false;
                }
                for k in 0..20 {
                    b.steps.push((now + 4 * k, Step::Shine));
                }
                b.steps.push((now + 80, Step::Eclipse));
                server::add_effect(id, &Effect::new("minecraft:slowness", 4, 6));
                tell(here, "§6The light goes out. Run to a pool of stars!");
                sound("minecraft:block.beacon.deactivate", at, 2.0, 0.5);
                sound("minecraft:block.portal.trigger", at, 0.6, 0.6);
            }
            Attack::Silence => {
                b.steps.push((now + 30, Step::Listen));
                b.steps.push((now + 62, Step::Strike));
                server::add_effect(id, &Effect::new("minecraft:slowness", 3, 6));
                tell(here, "§7It listens. Stand still!");
                sound("minecraft:block.sculk_shrieker.shriek", at, 1.2, 0.6);
            }
            Attack::Bolts => {
                for k in 0..if b.angry { 5 } else { 3 } {
                    b.steps.push((now + 2 + 14 * k, Step::Bolt));
                }
                sound("minecraft:item.trident.thunder", at, 0.7, 1.4);
            }
            Attack::Shell if b.health < b.max_health * 0.85 => {
                b.shell = now + 110;
                b.open = now + 230;
                server::add_effect(id, &Effect::new("minecraft:slowness", 5, 3));
                sound("minecraft:block.anvil.land", at, 1.2, 0.5);
                tell(here, "§6Its guard is up. Blades slide off it!");
            }
            Attack::Feast if b.health < b.max_health * 0.9 => {
                b.helpers.retain(|h| server::get_entity(*h).is_some_and(|e| e.health > 0.0));
                if b.helpers.is_empty() {
                    return false;
                }
                let heal = b.max_health * 0.03 * b.helpers.len() as f32;
                for h in &b.helpers {
                    if let Some(e) = server::get_entity(*h) {
                        for k in 0..8 {
                            let t = k as f64 / 8.0;
                            let l = e.location.offset((at.x - e.location.x) * t, 1.0 + (at.y - e.location.y) * t, (at.z - e.location.z) * t);
                            particles("minecraft:damage_indicator", &l, 1, 0.05, 0.0);
                        }
                    }
                }
                server::set_health(id, (b.health + heal).min(b.max_health));
                particles("minecraft:heart", &up(&at, 2.0 * kind.scale), 6, 0.6, 0.0);
                sound("minecraft:entity.witch.drink", at, 1.5, 0.6);
                tell(here, "§6It feeds on its helpers. Strike them down!");
            }
            _ => return false,
        }
        true
    }

    /// A row of bursts along the ground, turned by `turn` from `way`.
    #[allow(clippy::too_many_arguments)]
    pub fn row(&mut self, at: Location, way: (f64, f64), turn: f64, steps: u64, due: u64, to: f64, damage: f32, element: Element, by: By) {
        let (x, z) = (way.0 * turn.cos() - way.1 * turn.sin(), way.0 * turn.sin() + way.1 * turn.cos());
        let mut y = at.y;
        for k in 1..=steps {
            let r = 1.8 * k as f64;
            // It follows the ground, and a wall or an edge stops it.
            let Some(l) = self.ground.footing(&Location { y, ..at.offset(x * r, 0.0, z * r) }) else { break };
            y = l.y;
            self.bursts.push(Burst { due: due + 3 * k, at: l, from: 0.0, to, damage, element, then: Then::Nothing, by });
        }
    }

    fn call(&mut self, id: i32, b: &mut Live, at: Location) -> bool {
        let kind = &FOES[b.foe];
        b.helpers.retain(|h| server::get_entity(*h).is_some_and(|e| e.health > 0.0));
        let mut came = false;
        for _ in 0..if b.angry { 3 } else { 2 } {
            if b.helpers.len() >= if kind.is_boss() { HELPERS } else { 2 } {
                break;
            }
            let a = self.rng.unit() * TAU;
            let Some(spot) = self.ground.footing(&at.offset(a.cos() * 4.0, 0.0, a.sin() * 4.0)) else { continue };
            let Some(helper) = self.rng.pick(kind.helpers) else { continue };
            // Without loot: a fight must not be a farm.
            if let Ok(h) = server::spawn_entity(helper, spot, Some("{DeathLootTable:\"minecraft:empty\"}")) {
                let _ = server::set_data(DataHolder::Entity(h), "helps", Some(&id.to_string()));
                particles("minecraft:poof", &up(&spot, 0.8), 12, 0.4, 0.05);
                b.helpers.push(h);
                came = true;
            }
        }
        if came {
            sound("minecraft:entity.evoker.prepare_summon", at, 1.5, 0.7);
        }
        came
    }

    /// What was begun goes on: pulls, songs, a run.
    fn step(&mut self, id: i32, now: u64, online: &Online) {
        let Some(mut b) = self.live.remove(&id) else { return };
        let kind = &FOES[b.foe];
        let hurt = self.rules.strength as f32 * if kind.is_boss() { 1.0 } else { 0.65 };
        let home = b.home.center();
        if let Some(e) = server::get_entity(id) {
            b.at = e.location;
        }
        let at = b.at;
        // Pools that shine and a run need nobody.
        let here = LazyCell::new(|| online.all().iter().filter(|p| fights(p) && p.location.dimension == at.dimension && p.location.distance(&home) < ARENA).collect::<Vec<_>>());
        for (_, what) in b.steps.extract_if(.., |s| s.0 <= now).collect::<Vec<_>>() {
            match what {
                Step::Bolt => {
                    for q in here.iter() {
                        self.bursts.push(Burst { due: now + 18, at: q.location, from: 0.0, to: 2.0, damage: 8.0 * hurt, element: kind.element, then: Then::Flash, by: By::Foe(id) });
                    }
                }
                Step::Tug => {
                    for q in here.iter() {
                        let d = flat(&q.location, &at);
                        if (1.5..20.0).contains(&d) {
                            let (x, z) = towards(&q.location, &at);
                            server::add_velocity(q.id, Vec3::new(x * 0.14, 0.0, z * 0.14));
                            particles("minecraft:reverse_portal", &up(&q.location, 1.0), 3, 0.3, 0.05);
                        }
                    }
                }
                Step::Shine => {
                    for l in &b.pools {
                        for k in 0..14 {
                            let a = (k as f64 + (now % 8) as f64 / 8.0) * TAU / 14.0;
                            particles("minecraft:end_rod", &l.offset(a.cos() * POOL, 0.2, a.sin() * POOL), 1, 0.0, 0.0);
                        }
                        particles("minecraft:firework", &up(l, 2.0), 3, 0.5, 0.02);
                        particles("minecraft:glow", &up(l, 0.6), 4, 1.0, 0.0);
                    }
                    particles("minecraft:squid_ink", &up(&at, 2.0 * kind.scale), 6, 1.2, 0.02);
                }
                Step::Eclipse => {
                    sound("minecraft:entity.warden.sonic_boom", at, 1.5, 0.6);
                    particles("minecraft:reverse_portal", &up(&at, 2.0), 200, 6.0, 0.4);
                    for q in here.iter() {
                        if !b.pools.iter().any(|l| flat(l, &q.location) < POOL && (q.location.y - l.y).abs() < 4.0) {
                            server::damage(q.id, 16.0 * hurt, Some(id));
                            q.add_effect("minecraft:darkness", 5, 0);
                            q.add_effect("minecraft:wither", 4, 0);
                        }
                    }
                    b.pools.clear();
                }
                Step::Listen => {
                    b.stood = here.iter().map(|q| (q.id, q.location)).collect();
                    here.iter().for_each(|q| {
                        q.add_effect("minecraft:darkness", 3, 0);
                    });
                    sound("minecraft:block.sculk_sensor.clicking", at, 2.0, 0.5);
                }
                Step::Strike => {
                    for q in here.iter() {
                        let moved = b.stood.iter().find(|s| s.0 == q.id).is_some_and(|s| flat(&s.1, &q.location) > 1.2);
                        if moved {
                            particles("minecraft:sonic_boom", &up(&q.location, 1.0), 1, 0.0, 0.0);
                            sound("minecraft:entity.warden.attack_impact", q.location, 1.0, 0.7);
                            server::damage(q.id, 13.0 * hurt, Some(id));
                            q.add_effect("minecraft:slowness", 3, 1);
                        }
                    }
                    b.stood.clear();
                }
                Step::Run { x, z, until } => {
                    let v = server::velocity(id).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
                    server::set_velocity(id, Vec3::new(x * 0.95, v.y.min(0.1), z * 0.95));
                    particles("minecraft:cloud", &up(&at, 0.2), 3, 0.3, 0.02);
                    if now < until && at.offset(x, 0.0, z).distance(&home) < LEASH {
                        b.steps.push((now + 2, what));
                    }
                }
            }
        }
        self.live.insert(id, b);
    }

    /// Its guard is up. Glass flies off it in splinters.
    fn guard(&mut self, id: i32, b: &Live, now: u64) {
        let kind = &FOES[b.foe];
        particles(look(kind.element).0, &up(&b.at, 1.2 * kind.scale), 12, 0.9, 0.1);
        if kind.element == Element::Glass {
            let hurt = self.rules.strength as f32 * if kind.is_boss() { 1.0 } else { 0.65 };
            for _ in 0..2 {
                let (a, r) = (self.rng.unit() * TAU, 2.5 + self.rng.unit() * 9.0);
                if let Some(at) = self.ground.footing(&b.at.offset(a.cos() * r, 0.0, a.sin() * r)) {
                    self.bursts.push(Burst { due: now + 24, at, from: 0.0, to: 2.0, damage: 7.0 * hurt, element: kind.element, then: Then::Nothing, by: By::Foe(id) });
                }
            }
        }
        if now + ACT >= b.shell {
            sound("minecraft:item.shield.break", b.at, 1.5, 0.6);
        }
    }

    /// Show what is about to burst, and let burst what is due.
    fn burst(&mut self, now: u64, online: &Online) {
        let due: Vec<Burst> = self.bursts.extract_if(.., |b| b.due <= now).collect();
        // Players see where it will hurt; their own powers need no warning.
        for b in self.bursts.iter().filter(|b| matches!(b.by, By::Foe(_)) && b.due < now + 30) {
            let n = (b.to * 4.0) as u32;
            let ring = if b.from > 0.0 { (b.from + b.to) / 2.0 } else { b.to };
            for k in 0..n {
                let a = (k as f64 + (now % 4) as f64 / 4.0) * TAU / n as f64;
                particles(look(b.element).0, &b.at.offset(a.cos() * ring, 0.15, a.sin() * ring), 1, 0.0, 0.0);
            }
        }
        // A row is many bursts at once; one sound for each place is enough.
        let mut loud = 0;
        for b in due {
            let (_, puff, noise) = look(b.element);
            let wide = (b.from + b.to) / 2.0;
            let n = if b.from > 0.0 { (wide * 5.0) as u32 } else { 1 };
            for k in 0..n {
                let a = k as f64 * TAU / n as f64;
                if n > 1 {
                    particles(puff, &b.at.offset(a.cos() * wide, 0.4, a.sin() * wide), 3, 0.4, 0.06);
                } else {
                    particles(puff, &up(&b.at, 0.5), (b.to * 9.0) as u32, b.to * 0.45, 0.06);
                }
            }
            if b.then == Then::Flash {
                server::strike_lightning(b.at, true);
            }
            if loud < 3 {
                loud += 1;
                sound(noise, b.at, 0.8, 0.8);
            }
            let hit = |l: &Location| l.dimension == b.at.dimension && (b.from..=b.to).contains(&flat(l, &b.at)) && (-1.5..2.5).contains(&(l.y - b.at.y));
            let struck = |id: i32, l: &Location, attacker: Option<i32>, heavy: bool| {
                server::damage(id, b.damage, attacker);
                touch(b.element, id);
                match b.then {
                    Then::Hold => {
                        server::add_effect(id, &Effect::new("minecraft:slowness", 3, 6));
                        particles("minecraft:composter", l, 20, 0.4, 0.0);
                    }
                    Then::Throw if !heavy => {
                        let (x, z) = towards(&b.at, l);
                        server::add_velocity(id, Vec3::new(x * 0.9, 0.55, z * 0.9));
                    }
                    _ => {}
                }
            };
            match b.by {
                By::Foe(id) => {
                    let from = self.live.contains_key(&id).then_some(id);
                    // Rings are jumped over: only who stands on the ground is hit.
                    online.all().iter().filter(|p| fights(p) && hit(&p.location) && (b.from == 0.0 || server::on_ground(p.id))).for_each(|p| struck(p.id, &p.location, from, false));
                }
                By::Player(id) => {
                    server::entities_near(b.at, b.to + 1.0).iter().filter(|e| hostile(e) && hit(&e.location)).for_each(|e| struck(e.id, &e.location, Some(id), self.live.contains_key(&e.id)));
                }
            }
        }
    }

    // ---------- boss bars ----------

    fn show_bars(&mut self, players: &[Player], now: u64) {
        let mut shown = HashSet::new();
        for (id, b) in self.live.iter_mut().filter(|l| l.1.alert) {
            let kind = &FOES[b.foe];
            let title = match () {
                _ if now < b.shell => format!("§6{} §7(on guard)", kind.name),
                _ if now < b.open => format!("§6{} §e(open)", kind.name),
                _ => format!("§6{}", kind.name),
            };
            let colour = match kind.element {
                Element::Star => BarColor::Yellow,
                Element::Void => BarColor::Purple,
                Element::Glass => BarColor::Pink,
                Element::Hush => BarColor::Blue,
                Element::Bone => BarColor::White,
            };
            let style = if kind.is_boss() { BarStyle::Notched10 } else { BarStyle::Solid };
            let says = (title, (b.health / b.max_health.max(1.0)).clamp(0.0, 1.0));
            let changed = says != b.bar;
            let bar = BossBar::new(&says.0, says.1).color(colour).style(style);
            b.bar = says;
            let far = if kind.is_boss() { ARENA + 8.0 } else { NOTICE + 8.0 };
            for p in players.iter().filter(|p| p.location.dimension == b.at.dimension && p.location.distance(&b.at) < far) {
                // A bar would give away what is behind a wall.
                if self.sight.sees(p, *id, &b.at, now) {
                    if changed || !self.bars.contains(&(p.id, *id)) {
                        p.set_boss_bar(&format!("lastlight{id}"), &bar);
                    }
                    shown.insert((p.id, *id));
                }
            }
        }
        for (player, id) in self.bars.difference(&shown) {
            server::remove_boss_bar(*player, &format!("lastlight{id}"));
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
                server::remove_boss_bar(*player, &format!("lastlight{id}"));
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
    fn a_foothold_has_room_and_ground() {
        // `x` is full, `~` lava, from four below to four above.
        let of = |column: &str| foothold(|dy| { let c = column.as_bytes()[(dy + 4) as usize]; (c == b'x', c == b'~') });
        assert_eq!(of("xxxx....."), Some(0));
        assert_eq!(of("xxxxx...."), Some(1));
        assert_eq!(of("xxx......"), Some(-1));
        assert_eq!(of("xxxx~...."), None);
        assert_eq!(of("xxxx.x..."), Some(2));
        assert_eq!(of("x........"), Some(-3));
        assert_eq!((of("........."), of("xxxxxxxxx")), (None, None));
    }

    #[test]
    fn places_are_written_down_and_read_back() {
        let seal = BlockPos::in_dimension(Dimension::Overworld, 120, 44, -8);
        let back = read_pos(&save_pos(seal)).unwrap();
        assert_eq!((back.x, back.y, back.z, back.dimension == Dimension::Overworld), (120, 44, -8, true));
        assert!(["", "0 1 1", "x 1 1 1"].iter().all(|t| read_pos(t).is_none()));
    }
}
