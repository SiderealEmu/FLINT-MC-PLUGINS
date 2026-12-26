//! What the creatures of `creatures` do, and the tricks of ordinary zombies and skeletons.
//!
//! Only those who fight or lie in wait are looked after: a mob is taken in when it finds somebody
//! (`on_target`) or when it is put in its hiding place, and let go when it calms down.

use crate::creatures::{self, Blast, CREATURES, SMALL_FUSE, Spit, Trick, Way};
use crate::moves::{self, Aloft, Ball, Players, Step, Web, facing, fights, flat, particles, play, sound, solid, think, up};
use crate::rng::Rng;
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// Ticks between two looks at those in motion.
pub const PACE: u32 = 2;
/// Ticks without anyone to fight before one is let go.
const CALM: u64 = 200;
/// How near a player has to come to one that hides, and how far away all of them have to be
/// for it to be gone, as the game's monsters are.
const NOTICE: f64 = 4.5;
const GONE: f64 = 80.0;
/// How long a heap of bones lies, and how often one gets up again.
const HEAP: u64 = 90;
const MENDS: u8 = 2;
/// At most so many hide at once.
const HIDERS: usize = 40;

#[derive(Debug)]
enum State {
    Free,
    /// Hides, playing this, until somebody comes near.
    Hides,
    Aloft(Aloft),
    /// Let go of the ceiling.
    Falls { since: u64 },
    /// Under the sand, on its way to somebody.
    Dug { up_at: u64, to: Location },
    /// Comes out of the ground.
    Rises { until: u64 },
    /// A heap of bones that gets up again.
    Heap { until: u64 },
    Mends { until: u64 },
}

struct Wild {
    creature: Option<usize>,
    trick: Option<Trick>,
    state: State,
    at: Location,
    target: Option<i32>,
    seen: u64,
    /// When it may do its own thing again.
    next: u64,
    mended: u8,
    climbs: bool,
    swells: bool,
    called: bool,
}

/// Ground that glows for a while.
struct Embers {
    at: Location,
    until: u64,
}

#[derive(Default)]
pub struct Pack {
    all: HashMap<i32, Wild>,
    pub balls: HashMap<i32, Ball>,
    webs: Vec<Web>,
    embers: Vec<Embers>,
    /// Fuselings that come when the bang is over, or it would take them along: where, and after whom.
    splits: Vec<(Location, Option<i32>)>,
}

impl Wild {
    fn new(creature: Option<usize>, trick: Option<Trick>, at: Location, now: u64) -> Wild {
        Wild { creature, trick, state: State::Free, at, target: None, seen: now, next: now + 30, mended: 0, climbs: false, swells: false, called: false }
    }

    fn way(&self) -> Way {
        self.creature.map_or(Way::Plain, |c| CREATURES[c].way)
    }

    fn body(&self) -> (f64, f64) {
        self.creature.map_or((1.9, 0.6), |c| CREATURES[c].body())
    }

    fn pace(&self) -> f64 {
        self.creature.map_or(0.2, |c| CREATURES[c].speed * 0.75)
    }

    /// Whether `step` can have anything to do for it now: one that walks about is mostly left to the game.
    fn stirs(&self, has_prey: bool, now: u64) -> bool {
        if !matches!(self.state, State::Free) {
            return !matches!(self.state, State::Hides);
        }
        match self.way() {
            Way::Spider(_) => true,
            Way::Fuse(_) => has_prey || self.swells,
            Way::Digger => has_prey && now >= self.next,
            _ => has_prey && now >= self.next && self.trick.is_some_and(|t| t != Trick::Howler || !self.called),
        }
    }
}

impl Pack {
    /// Whether anything of it needs a quick look.
    pub fn busy(&self) -> bool {
        !self.splits.is_empty() || self.all.values().any(|w| !matches!(w.state, State::Hides))
    }

    pub fn idle(&self) -> bool {
        self.all.is_empty() && self.webs.is_empty() && self.embers.is_empty() && self.balls.is_empty()
    }

    /// A mob has found somebody.
    pub fn found(&mut self, mob: &Entity, target: &Entity, tricks: f64, now: u64) {
        if !target.is_player() {
            return;
        }
        let creature = creatures::of(&mob.kind);
        let trick = if creature.is_none() { creatures::trick(&mob.kind, &mob.uuid, tricks) } else { None };
        if creature.is_some_and(|c| CREATURES[c].id == creatures::GIANT) || (creature.is_none() && trick.is_none()) {
            return;
        }
        let w = self.all.entry(mob.id).or_insert_with(|| Wild::new(creature, trick, mob.location, now));
        (w.target, w.seen) = (Some(target.id), now);
    }

    /// Puts a creature where it lies in wait, if there is such a place here: a spider under the ceiling,
    /// a bush among bushes, half a dead man in his grave.
    pub fn hide(&mut self, id: i32, creature: usize, at: &Location, now: u64) -> bool {
        if self.all.values().filter(|w| matches!(w.state, State::Hides)).count() >= HIDERS {
            return false;
        }
        let c = &CREATURES[creature];
        let (tall, half) = c.body();
        let (pose, at) = match c.way {
            Way::Spider(_) => match moves::ceiling(at, tall, half, 2.0, 14.0) {
                Some(y) => ("cling", Location { y: y - tall, ..*at }),
                None => return false,
            },
            Way::Fuse(Blast::Thorns) => ("hide", *at),
            Way::Crawler if soft(at) => ("under", *at),
            _ => return false,
        };
        think(id, false);
        // It is not to stay behind without this plugin, hanging in the air.
        let _ = server::set_saved(id, false);
        server::teleport(id, at);
        play(id, pose);
        let mut w = Wild::new(Some(creature), None, at, now);
        w.state = State::Hides;
        self.all.insert(id, w);
        true
    }

    /// Everybody back on their feet, as the plugin stops.
    pub fn release(&mut self) {
        for (id, w) in self.all.drain() {
            if !matches!(w.state, State::Free) {
                moves::let_go(id);
            }
        }
        for w in self.webs.drain(..) {
            server::remove_entity(w.shown);
        }
    }

    /// Ten ticks went by: who hides looks whether anybody comes, the rest whether they still fight.
    pub fn beat(&mut self, players: &Players, now: u64, rng: &mut Rng) {
        self.webs.retain(|w| {
            let holds = now < w.until;
            if !holds {
                server::remove_entity(w.shown);
            }
            holds
        });
        self.balls.retain(|_, b| now < b.until);
        self.embers.retain(|e| {
            particles("minecraft:flame", &up(&e.at, 0.2), 10, 1.2, 0.01);
            particles("minecraft:lava", &up(&e.at, 0.1), 2, 1.0, 0.0);
            for p in players.all().iter().filter(|p| fights(p) && flat(&p.location, &e.at) < 2.4 && (p.location.y - e.at.y).abs() < 1.2) {
                server::set_on_fire(p.id, 60);
            }
            now < e.until
        });
        let mut gone = Vec::new();
        for (id, w) in &mut self.all {
            if !matches!(w.state, State::Hides) {
                match server::attack_target(*id) {
                    Some(t) => (w.target, w.seen) = (Some(t), now),
                    None if matches!(w.state, State::Free) && (now > w.seen + CALM || server::get_entity(*id).is_none()) => gone.push((*id, false)),
                    None => {}
                }
                continue;
            }
            let players = players.all();
            let near = players.iter().filter(|p| p.location.dimension == w.at.dimension).map(|p| p.location.distance(&w.at)).fold(f64::MAX, f64::min);
            // Nobody thinks for it, so nobody else has it vanish.
            if near > GONE || (near > 32.0 && rng.chance(0.004)) || server::get_entity(*id).is_none() {
                gone.push((*id, true));
                continue;
            }
            let above = matches!(w.way(), Way::Spider(_));
            let reach = if above { NOTICE + 1.0 } else { NOTICE };
            let comes = |p: &&Player| {
                let dy = p.location.y - w.at.y;
                fights(p) && flat(&p.location, &w.at) < reach && if above { (-16.0..0.5).contains(&dy) } else { dy.abs() < 3.0 }
            };
            if let Some(p) = players.iter().find(comes) {
                wake(*id, w, Some(p.id), now);
            } else if near < 20.0 && matches!(w.way(), Way::Crawler) && rng.chance(0.15) {
                particles("minecraft:mycelium", &up(&w.at, 0.1), 5, 0.4, 0.0);
            }
        }
        for (id, away) in gone {
            self.all.remove(&id);
            if away {
                server::remove_entity(id);
            }
        }
    }

    /// Whom those are after that `step` may have something to do for.
    pub fn targets(&self, now: u64) -> impl Iterator<Item = i32> {
        self.all.values().filter(move |w| w.stirs(true, now)).filter_map(|w| w.target)
    }

    /// One of them died.
    pub fn died(&mut self, id: i32) {
        if self.all.get(&id).is_some_and(|w| matches!(w.state, State::Free)) {
            self.all.remove(&id);
        }
    }

    /// Two ticks went by.
    pub fn step(&mut self, players: &Players, now: u64, rng: &mut Rng) {
        for (at, target) in std::mem::take(&mut self.splits) {
            for i in 0..3 {
                let a = i as f64 * 2.094 + rng.unit();
                if let Ok(id) = server::spawn_entity(&format!("{}:{SMALL_FUSE}", crate::looks::ID), at, None) {
                    server::set_velocity(id, Vec3::new(a.cos() * 0.35, 0.45, a.sin() * 0.35));
                    let _ = server::set_attack_target(id, target);
                }
            }
        }
        let mut gone = Vec::new();
        let Pack { all, balls, .. } = self;
        for (id, w) in all.iter_mut().filter(|(_, w)| w.stirs(true, now)) {
            let prey = w.target.and_then(|t| players.one(t)).filter(|p| fights(p));
            if !w.stirs(prey.is_some(), now) {
                continue;
            }
            let Some(e) = server::get_entity(*id).filter(|e| e.health > 0.0) else {
                gone.push(*id);
                continue;
            };
            let before = w.at;
            w.at = e.location;
            let prey = prey.filter(|p| p.location.dimension == w.at.dimension);
            match &mut w.state {
                State::Free => free(*id, w, &before, prey, now, rng, balls),
                State::Aloft(a) => {
                    let mut at = w.at;
                    if let Step::Falls = a.step(*id, &mut at, prey.map(|p| p.location), now) {
                        moves::let_go(*id);
                        w.state = State::Falls { since: now };
                    }
                    w.at = at;
                }
                State::Falls { since } => {
                    if server::on_ground(*id) || now > *since + 100 {
                        if now <= *since + 100 {
                            land(*id, w, players.all());
                        }
                        let _ = server::set_saved(*id, true);
                        (w.state, w.next) = (State::Free, now + 200);
                    }
                }
                State::Dug { up_at, to } => {
                    let to = *to;
                    // The dust runs ahead to where it comes up.
                    let left = (up_at.saturating_sub(now) as f64 / 30.0).clamp(0.0, 1.0);
                    let dust = Location { x: to.x + (w.at.x - to.x) * left, z: to.z + (w.at.z - to.z) * left, ..to };
                    particles("minecraft:white_ash", &up(&dust, 0.2), 6, 0.3, 0.0);
                    particles("minecraft:dust_plume", &up(&dust, 0.1), 3, 0.25, 0.01);
                    if now >= *up_at {
                        server::teleport(*id, to);
                        play(*id, "rise");
                        sound("minecraft:block.sand.break", to, 1.6, 0.6);
                        w.at = to;
                        strike(*id, w, players.all(), 1.7, 1.5, 0.55);
                        w.state = State::Rises { until: now + 10 };
                    } else if (*up_at - now) % 6 < 2 {
                        sound("minecraft:block.sand.step", dust, 0.9, 0.7);
                    }
                }
                State::Rises { until } => {
                    if now >= *until {
                        free_again(*id, w, now + 160);
                    }
                }
                State::Heap { until } => {
                    if now >= *until {
                        play(*id, "mend");
                        sound("minecraft:entity.skeleton.ambient", w.at, 1.0, 0.6);
                        w.state = State::Mends { until: now + 28 };
                    }
                }
                State::Mends { until } => {
                    if now >= *until {
                        server::set_health(*id, e.max_health * 0.6);
                        free_again(*id, w, now);
                    }
                }
                State::Hides => {}
            }
        }
        for id in gone {
            self.all.remove(&id);
        }
    }

    /// Something is about to hurt one of them. Gives what becomes of that, if it is not what it would be.
    pub fn hurt(&mut self, e: &Entity, amount: f32, cause: &str, now: u64) -> Option<DamageOutcome> {
        let creature = creatures::of(&e.kind)?;
        let c = &CREATURES[creature];
        if cause == "fall" && c.is_spider() {
            return Some(DamageOutcome::Cancel);
        }
        if c.way == Way::Rattler && amount >= e.health && e.health > 0.0 {
            let w = self.all.entry(e.id).or_insert_with(|| Wild::new(Some(creature), None, e.location, now));
            if matches!(w.state, State::Free) && w.mended < MENDS {
                w.mended += 1;
                w.at = e.location;
                w.state = State::Heap { until: now + HEAP };
                think(e.id, false);
                let _ = server::set_saved(e.id, false);
                server::set_health(e.id, 5.0);
                play(e.id, "collapse");
                sound("minecraft:entity.skeleton.death", e.location, 1.0, 0.8);
                sound("minecraft:block.bone_block.break", e.location, 1.2, 0.8);
                return Some(DamageOutcome::Cancel);
            }
        }
        let w = self.all.get_mut(&e.id)?;
        match w.state {
            State::Dug { .. } => return Some(DamageOutcome::Cancel),
            State::Hides if cause != "in_wall" => wake(e.id, w, None, now),
            // Whoever hits it in the air has it down.
            State::Aloft(_) if cause != "in_wall" => {
                moves::let_go(e.id);
                w.state = State::Falls { since: now };
            }
            State::Hides | State::Aloft(_) => return Some(DamageOutcome::Cancel),
            _ => {}
        }
        None
    }

    /// One of them bit a player.
    pub fn bit(&self, by: &Entity, p: &Player) {
        let Some(c) = creatures::of(&by.kind).map(|c| &CREATURES[c]) else { return };
        match c.way {
            Way::Spider(Spit::Venom) => drop(p.add_effect("minecraft:poison", 3, 0)),
            Way::Spider(Spit::Rime) => drop(p.add_effect("minecraft:slowness", 3, 1)),
            Way::Crawler => drop(p.add_effect("minecraft:slowness", 2, 2)),
            _ => {}
        }
    }

    /// One of the creepers' kin goes off: what comes on top of the bang.
    pub fn blast(&mut self, at: Location, e: &Entity, players: &[Player], rng: &mut Rng, now: u64) {
        let Some(Way::Fuse(blast)) = creatures::of(&e.kind).map(|c| CREATURES[c].way) else { return };
        self.all.remove(&e.id);
        let hit = |reach: f64| players.iter().filter(move |p| fights(p) && p.location.dimension == at.dimension && p.location.distance(&at) < reach && sight::in_view(p, e.id, &e.location));
        match blast {
            Blast::Thorns => {
                for p in hit(7.0) {
                    p.add_effect("minecraft:poison", 6, 0);
                    p.add_effect("minecraft:slowness", 4, 1);
                }
                particles("minecraft:cherry_leaves", &up(&at, 1.0), 60, 2.0, 0.1);
                particles("minecraft:item_slime", &up(&at, 1.0), 40, 2.5, 0.2);
                sound("minecraft:block.sweet_berry_bush.break", at, 2.0, 0.6);
            }
            Blast::Frost => {
                for p in hit(7.0) {
                    p.add_effect("minecraft:slowness", 5, 3);
                    server::set_frozen_ticks(p.id, 300);
                }
                particles("minecraft:snowflake", &up(&at, 1.0), 150, 2.5, 0.2);
                sound("minecraft:block.glass.break", at, 2.0, 0.6);
            }
            Blast::Embers => {
                for i in 0..5 {
                    let a = i as f64 * 1.257 + rng.unit();
                    let r = if i == 0 { 0.0 } else { 2.0 + rng.unit() * 1.5 };
                    let spot = at.offset(a.cos() * r, 1.0, a.sin() * r);
                    if let Some(y) = moves::ground(&spot, 5.0) {
                        self.embers.push(Embers { at: Location { y, ..spot }, until: now + 110 });
                    }
                }
                particles("minecraft:lava", &up(&at, 1.0), 40, 1.5, 0.2);
                sound("minecraft:item.firecharge.use", at, 1.5, 0.6);
            }
            Blast::Storm => {
                for p in hit(6.0) {
                    server::add_velocity(p.id, Vec3::new(0.0, 1.0, 0.0));
                }
                // One bolt, on whoever is nearest, and it lets them see it come.
                let near = hit(12.0).min_by(|a, b| a.location.distance(&at).total_cmp(&b.location.distance(&at)));
                server::strike_lightning(near.map_or(at, |p| p.location), true);
                for p in hit(9.0) {
                    server::damage(p.id, 3.0, None);
                }
                particles("minecraft:electric_spark", &up(&at, 1.0), 120, 2.5, 0.4);
            }
            Blast::Split => {
                self.splits.push((up(&at, 0.5), server::attack_target(e.id)));
                sound("minecraft:entity.slime.squish", at, 1.5, 0.6);
            }
            Blast::Small => {}
        }
    }

    /// Something spat hit something.
    pub fn splat(&mut self, ball: i32, at: &Location, hit: &ProjectileHit) {
        let Some(b) = self.balls.remove(&ball) else { return };
        particles("minecraft:item_cobweb", at, 12, 0.3, 0.05);
        let ProjectileHit::Entity(e) = hit else { return };
        let Some(p) = server::get_player(e.id).filter(|p| b.mock || fights(p)) else { return };
        if !b.mock {
            server::damage(p.id, b.damage, Some(b.by));
        }
        match b.what {
            Spit::Web => self.webs.extend(moves::web(&p, 3)),
            Spit::Venom => drop(p.add_effect("minecraft:poison", 5, 0)),
            Spit::Rime => {
                p.add_effect("minecraft:slowness", 4, 1);
                server::set_frozen_ticks(p.id, 220);
            }
        }
    }

    /// How many are looked after, and what they do.
    pub fn list(&self) -> Vec<String> {
        self.all
            .iter()
            .filter_map(|(id, w)| server::get_entity(*id).map(|e| (w, e.location)))
            .map(|(w, at)| {
                let what = w.creature.map_or_else(|| format!("{:?}", w.trick), |c| CREATURES[c].name.to_string());
                let state = format!("{:?}", w.state);
                format!("{what}: {} at {:.0} {:.0} {:.0}", state.split([' ', '(']).next().unwrap_or_default(), at.x, at.y, at.z)
            })
            .collect()
    }
}

/// Whether one can lie in the ground here.
fn soft(at: &Location) -> bool {
    let below = server::get_block(at.block().offset(0, -1, 0));
    ["dirt", "grass_block", "podzol", "mycelium", "mud", "sand", "gravel", "moss_block", "snow_block", "clay", "farmland"].iter().any(|b| below.split('[').next().is_some_and(|id| id.ends_with(b)))
}

/// Out of its hiding place.
fn wake(id: i32, w: &mut Wild, whom: Option<i32>, now: u64) {
    w.seen = now;
    if whom.is_some() {
        w.target = whom;
    }
    match w.way() {
        Way::Spider(_) => w.state = State::Aloft(Aloft::wake(&w.at, w.body(), w.pace(), now)),
        Way::Crawler => {
            play(id, "rise");
            sound("minecraft:block.rooted_dirt.break", w.at, 1.5, 0.6);
            sound("minecraft:entity.zombie.ambient", w.at, 1.0, 1.3);
            particles("minecraft:dust_plume", &up(&w.at, 0.2), 20, 0.5, 0.05);
            w.state = State::Rises { until: now + 20 };
        }
        _ => {
            sound("minecraft:block.azalea_leaves.break", w.at, 1.5, 0.6);
            particles("minecraft:cherry_leaves", &up(&w.at, 1.0), 12, 0.5, 0.05);
            free_again(id, w, now);
        }
    }
}

fn free_again(id: i32, w: &mut Wild, next: u64) {
    moves::stop(id);
    think(id, true);
    let _ = server::set_saved(id, true);
    if w.target.is_some() {
        let _ = server::set_attack_target(id, w.target);
    }
    (w.state, w.next) = (State::Free, next);
}

/// Hurts who stands within `reach`, `times` as hard as its bite, and throws them up.
fn strike(id: i32, w: &Wild, players: &[Player], reach: f64, times: f64, throw: f64) {
    let damage = w.creature.map_or(2.0, |c| CREATURES[c].damage) * times;
    for p in players.iter().filter(|p| fights(p) && flat(&p.location, &w.at) < reach && (p.location.y - w.at.y).abs() < 2.0) {
        if server::damage(p.id, damage as f32, Some(id)) {
            server::add_velocity(p.id, Vec3::new(0.0, throw, 0.0));
        }
    }
}

/// Came down from a ceiling.
fn land(id: i32, w: &Wild, players: &[Player]) {
    particles("minecraft:poof", &up(&w.at, 0.2), 12, 0.6, 0.03);
    sound("minecraft:entity.spider.step", w.at, 1.5, 0.5);
    strike(id, w, players, 1.6, 1.5, 0.2);
    let _ = server::set_attack_target(id, w.target);
}

/// One that walks about and fights as its kind does.
#[allow(clippy::too_many_arguments)]
fn free(id: i32, w: &mut Wild, before: &Location, prey: Option<&Player>, now: u64, rng: &mut Rng, balls: &mut HashMap<i32, Ball>) {
    if w.creature.is_some_and(|c| CREATURES[c].is_spider()) {
        w.climbs = climbs(id, w.climbs, before, &w.at, w.body().1);
    }
    let Some(p) = prey else {
        if w.swells {
            w.swells = false;
            moves::stop(id);
        }
        return;
    };
    let d = p.location.distance(&w.at);
    if let Way::Fuse(_) = w.way() {
        // The game lights its fuse within three blocks and lets it go out again beyond seven.
        let lit = if w.swells { d < 7.0 } else { d < 3.0 };
        if lit != w.swells {
            w.swells = lit;
            if lit { play(id, "swell") } else { moves::stop(id) }
        }
        return;
    }
    if now < w.next || w.climbs {
        return;
    }
    let body = w.body();
    let sees = |w: &Wild| sight::in_view(p, id, &w.at);
    match (w.way(), w.trick) {
        (Way::Spider(what), _) if (4.0..14.0).contains(&d) => {
            w.next = now + 20;
            if !server::on_ground(id) || !sees(w) {
                return;
            }
            // Up to the ceiling where there is one, now and then; else it spits.
            if rng.chance(0.45) {
                if let Some(y) = moves::ceiling(&w.at, body.0, body.1, 2.0, 12.0) {
                    let _ = server::set_saved(id, false);
                    w.state = State::Aloft(Aloft::rise(id, &w.at, y, body, w.pace()));
                    return;
                }
            }
            server::teleport(id, facing(&w.at, &p.location));
            play(id, "spit");
            sound("minecraft:entity.llama.spit", w.at, 1.0, 1.4);
            if let Some(ball) = moves::spit(id, &up(&w.at, body.0), p, 1.5, rng) {
                balls.insert(ball, Ball { by: id, damage: 1.5, what, mock: false, until: now + 100 });
            }
            w.next = now + 90 + rng.below(60) as u64;
        }
        (Way::Digger, _) if (4.0..16.0).contains(&d) => {
            w.next = now + 20;
            if !server::on_ground(id) || !server::on_ground(p.id) || !soft(&w.at) || !soft(&p.location) || (p.location.y - w.at.y).abs() > 3.0 {
                return;
            }
            think(id, false);
            let _ = server::set_saved(id, false);
            play(id, "dig");
            sound("minecraft:block.sand.break", w.at, 1.5, 0.7);
            particles("minecraft:dust_plume", &up(&w.at, 0.2), 25, 0.7, 0.05);
            // Where they stand now: whoever moves on is safe.
            w.state = State::Dug { up_at: now + 34, to: facing(&Location { yaw: w.at.yaw, pitch: 0.0, ..p.location }, &p.location) };
        }
        (_, Some(Trick::Howler)) if !w.called && d < 20.0 => {
            w.called = true;
            sound("minecraft:entity.zombie_villager.ambient", w.at, 2.0, 0.5);
            particles("minecraft:angry_villager", &up(&w.at, 2.0), 5, 0.4, 0.0);
            for e in server::entities_near(w.at, 20.0) {
                if e.id != id && e.kind.starts_with("minecraft:") && matches!(e.kind["minecraft:".len()..].as_ref(), "zombie" | "husk" | "zombie_villager" | "drowned") && server::attack_target(e.id).is_none() {
                    let _ = server::set_attack_target(e.id, Some(p.id));
                }
            }
        }
        (_, Some(Trick::Lunger)) if (3.5..8.0).contains(&d) && server::on_ground(id) && sees(w) => {
            sound("minecraft:entity.zombie.ambient", w.at, 1.3, 1.5);
            let k = 0.13;
            server::set_velocity(id, Vec3::new((p.location.x - w.at.x) * k, 0.42, (p.location.z - w.at.z) * k));
            w.next = now + 100 + rng.below(60) as u64;
        }
        (_, Some(Trick::Skirmisher)) if d < 4.5 && server::on_ground(id) => {
            let far = flat(&w.at, &p.location).max(0.1);
            let side = if rng.chance(0.5) { 0.35 } else { -0.35 };
            let (x, z) = ((w.at.x - p.location.x) / far, (w.at.z - p.location.z) / far);
            server::set_velocity(id, Vec3::new(x * 0.6 - z * side, 0.4, z * 0.6 + x * side));
            sound("minecraft:entity.skeleton.step", w.at, 1.2, 1.4);
            w.next = now + 60;
        }
        (_, Some(Trick::Volley)) if (5.0..16.0).contains(&d) && sees(w) => {
            let from = server::eye_location(id).unwrap_or(up(&w.at, 1.6));
            let (dx, dz) = (p.location.x - from.x, p.location.z - from.z);
            let far = dx.hypot(dz);
            let dy = p.location.y + 1.0 - from.y + far * far * 0.0075;
            for a in [-0.16f64, 0.0, 0.16] {
                let (s, c) = a.sin_cos();
                let _ = server::shoot(id, &Shot::new("minecraft:arrow", 1.7).towards(Vec3::new(dx * c - dz * s, dy, dx * s + dz * c)).spread(1.0).damage(2.5).no_pickup());
            }
            sound("minecraft:entity.skeleton.shoot", w.at, 1.0, 0.7);
            w.next = now + 140 + rng.below(80) as u64;
        }
        _ => {}
    }
}

/// Turns a spider to the wall it climbs, and back. Gives whether it climbs now.
pub fn climbs(id: i32, was: bool, before: &Location, at: &Location, half: f64) -> bool {
    let rises = at.y - before.y > 0.12;
    let still = (at.y - before.y).abs() < 0.12;
    if !rises && !(was && still) {
        if was {
            moves::stop(id);
        }
        return false;
    }
    // Against something, and not only in a leap or up a step.
    let yaw = (at.yaw as f64).to_radians();
    let (x, z) = (-yaw.sin(), yaw.cos());
    let wall = [0.0, 0.6, -0.6].into_iter().any(|a: f64| {
        let (s, c) = a.sin_cos();
        let next = at.offset((x * c - z * s) * (half + 0.4), 0.3, (x * s + z * c) * (half + 0.4));
        solid(&server::get_block(next.block()))
    });
    let on = wall && !server::on_ground(id);
    if on != was {
        if on { play(id, "climb") } else { moves::stop(id) }
    }
    on
}
