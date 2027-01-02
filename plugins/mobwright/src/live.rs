//! Those in the world: how one is made, how it is known again after a restart, and what it does.

use crate::places::dimension_named;
use crate::acts::Step;
use crate::def::{Mob, SLOTS, TAG, When, plain, title};
use crate::fight::{Actor, Fights, Target, Wish, fair, footing};
use crate::places::Places;
use crate::rng::Rng;
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use sight::Sight;
use std::collections::HashMap;
use std::rc::Rc;

pub const KEY: &str = "mob/";
/// Boss bars a player sees at once, and from how far.
const BARS: usize = 3;
const BAR_RANGE: f64 = 48.0;
/// After so long with nobody near, one that recovers is whole again.
const ALONE: u64 = 20 * 20;
/// Ticks between two looks for those that came back with their chunk.
const SEARCH: u64 = 100;
/// So many looks into land that is there without finding one, and it is gone for good.
const MISSES: u8 = 3;
/// The most health the game gives anybody.
const MOST: f64 = 1024.0;

/// What is kept of one across a restart.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub mob: String,
    pub place: Option<u32>,
    /// What its kind has for speed and damage.
    speed: f64,
    damage: f64,
    phase: usize,
    pub at: Location,
    misses: u8,
}

impl Known {
    fn save(&self) -> String {
        let l = &self.at;
        format!("{} {} {} {} {} {} {:.0} {:.0} {:.0}", self.mob, self.place.unwrap_or(0), self.speed, self.damage, self.phase, l.dimension.id(), l.x, l.y, l.z)
    }

    fn read(t: &str) -> Option<Known> {
        let w: Vec<&str> = t.split(' ').collect();
        let [mob, place, speed, damage, phase, dimension, x, y, z] = w[..] else { return None };
        let n = |t: &str| t.parse::<f64>().ok();
        let at = dimension_named(dimension)?.at(n(x)?, n(y)?, n(z)?);
        Some(Known { mob: mob.into(), place: place.parse().ok().filter(|p| *p > 0), speed: n(speed)?, damage: n(damage)?, phase: phase.parse().ok()?, at, misses: 0 })
    }
}

/// One that is in the world now.
pub struct Live {
    pub uuid: String,
    pub mob: Rc<Mob>,
    pub at: Location,
    pub health: f32,
    pub most: f32,
    pub phase: usize,
    /// When each ability may be used again.
    next: Vec<u64>,
    helpers: Vec<i32>,
    /// Who hurt it: UUID, name, how much.
    pub hurt_by: HashMap<String, (String, f32)>,
    shield: Option<(u64, f64)>,
    /// Since when nobody has been near.
    alone: Option<u64>,
}

impl Live {
    fn percent(&self) -> f64 {
        (self.health / self.most.max(0.01) * 100.0) as f64
    }

    pub fn actor(&self, id: Option<i32>) -> Actor {
        let force = if self.phase == 0 { 1.0 } else { self.mob.phases[self.phase - 1].damage };
        Actor { id, at: self.at, mob: self.mob.clone(), force }
    }
}

/// A chain of abilities' steps to begin with.
type Begins = Vec<(Vec<Step>, Option<Target>)>;

#[derive(Default)]
pub struct Herd {
    pub live: HashMap<i32, Live>,
    /// All there are, by UUID, those in land that is not loaded too.
    pub known: HashMap<String, Known>,
    bars: HashMap<(i32, i32), (f32, usize)>,
    /// What the other plugins were told of them.
    told: bars::Told,
    searched: u64,
    pub fights: Fights,
}

/// Text for the chat of all: a letter beyond the usual ones throws Java players off on some servers.
fn safe(text: &str) -> String {
    text.chars().filter(|c| (*c as u32) < 0x1_0000).collect()
}

impl Herd {
    pub fn load(&mut self) {
        for k in storage::keys(KEY) {
            match storage::get(&k).and_then(|t| Known::read(&t)) {
                Some(known) => drop(self.known.insert(k[KEY.len()..].into(), known)),
                None => storage::delete(&k),
            }
        }
    }

    fn keep(&mut self, uuid: &str, k: Known) {
        if let Err(e) = storage::set(&format!("{KEY}{uuid}"), k.save()) {
            warn!("a mob cannot be saved: {e}");
        }
        self.known.insert(uuid.into(), k);
    }

    pub fn forget(&mut self, uuid: &str) -> Option<Known> {
        storage::delete(&format!("{KEY}{uuid}"));
        self.known.remove(uuid)
    }

    // ---------- into the world ----------

    /// Puts one into the world.
    pub fn call(&mut self, m: &Rc<Mob>, at: Location, place: Option<u32>, now: u64) -> Result<Entity, String> {
        let data = m.data(m.stays() || place.is_some());
        let own = format!("mobwright:{}", m.id);
        let id = if m.looks() {
            // (Its look is there from the server's next start on.)
            server::spawn_entity(&own, at, Some(&data)).or_else(|_| server::spawn_entity(&m.kind, at, Some(&data)))
        } else {
            server::spawn_entity(&m.kind, at, Some(&data))
        }?;
        let e = server::get_entity(id).ok_or("it is gone at once: on peaceful no monsters stay")?;
        self.make(m, &e, place, now);
        Ok(e)
    }

    /// Makes one that is there what its file says.
    pub fn make(&mut self, m: &Rc<Mob>, e: &Entity, place: Option<u32>, now: u64) {
        let usual = |name: &str| server::attribute(e.id, name).unwrap_or(0.0);
        let k = Known { mob: m.id.clone(), place, speed: usual("minecraft:movement_speed"), damage: usual("minecraft:attack_damage"), phase: 0, at: e.location, misses: 0 };
        let _ = server::add_entity_tag(e.id, &m.tag());
        strengths(m, e.id, &k);
        for ((_, name, slot), item) in SLOTS.iter().zip(m.gear.pieces()) {
            // (What its kind holds goes where the file says something else, and stays elsewhere.)
            let Some(item) = item else { continue };
            if let Err(e) = server::set_equipment(e.id, *slot, Some(&item.stack(1)), Some(m.gear.chance as f32)) {
                warn!("{} goes without {} ({name}): {e}", m.id, item.id());
            }
        }
        if !m.fights.is_empty() {
            let foes = m.fights.iter().map(|f| if f == "players" { "minecraft:player".into() } else { crate::def::full(f) });
            let mut f = Fighter::against(foes).striking_back().seeing(m.sight.unwrap_or(24.0).min(64.0) as f32);
            // One whose kind has no blows of its own needs some.
            if let Some(d) = m.damage.filter(|_| k.damage == 0.0) {
                f = f.blows(d as f32);
            }
            if let Err(e) = server::set_fighter(e.id, Some(&f)) {
                warn!("{} fights as its kind does: {e}", m.id);
            }
        }
        if !m.arrives.is_empty() {
            let words = safe(&m.arrives.replace("{mob}", &m.name));
            server::online_players().iter().filter(|p| p.location.dimension == e.location.dimension && p.location.distance(&e.location) < 64.0).for_each(|p| p.send_message(&words));
        }
        self.keep(&e.uuid, k);
        self.follow(m, e, 0, now);
        self.triggered(e.id, When::Spawn, None, now);
    }

    /// Begins to look after one.
    fn follow(&mut self, m: &Rc<Mob>, e: &Entity, phase: usize, now: u64) {
        let is = server::get_entity(e.id).unwrap_or_else(|| e.clone());
        let percent = (is.health / is.max_health.max(0.01) * 100.0) as f64;
        // What it does once was done, if it was that weak before.
        let next = m.abilities.iter().map(|a| if a.when == When::Once && a.below < 100.0 && percent <= a.below { u64::MAX } else { now + 30 }).collect();
        let l = Live { uuid: e.uuid.clone(), mob: m.clone(), at: e.location, health: is.health, most: is.max_health, phase: phase.min(m.phases.len()), next, helpers: Vec::new(), hurt_by: HashMap::new(), shield: None, alone: None };
        self.live.insert(e.id, l);
    }

    /// The files were read again.
    pub fn renewed(&mut self, mobs: &[Rc<Mob>], now: u64) {
        let ids: Vec<i32> = self.live.keys().copied().collect();
        for id in ids {
            let Some(old) = self.live.remove(&id) else { continue };
            self.hide(id);
            self.fights.forget(id);
            let (Some(m), Some(e)) = (mobs.iter().find(|m| m.id == old.mob.id), server::get_entity(id)) else { continue };
            let Some(k) = self.known.get(&old.uuid) else { continue };
            if **m != *old.mob {
                strengths(m, id, k);
                server::set_health(id, old.health / old.most.max(0.01) * server::get_entity(id).map_or(old.most, |e| e.max_health));
                server::set_entity_name(id, Some(&m.name));
            }
            self.follow(m, &e, old.phase, now);
        }
    }

    // ---------- what happens to them ----------

    fn begin(&mut self, id: i32, begins: Begins, now: u64) {
        let Some(l) = self.live.get(&id) else { return };
        let actor = l.actor(Some(id));
        for (steps, target) in begins {
            self.fights.begin(&actor, &steps, target, now);
        }
    }

    /// The abilities that answer to something: a blow, a wound, its first breath.
    pub fn triggered(&mut self, id: i32, when: When, target: Option<Target>, now: u64) {
        let Some(l) = self.live.get_mut(&id) else { return };
        let percent = l.percent();
        let far = target.as_ref().map_or(1.0, |t| if t.at.dimension == l.at.dimension { t.at.distance(&l.at) } else { f64::MAX });
        let mut begins = Begins::new();
        for (i, a) in l.mob.abilities.iter().enumerate() {
            if a.when != when || now < l.next[i] && when != When::Spawn || !a.fits(percent, far) {
                continue;
            }
            if server_chance(a.chance) {
                l.next[i] = now + (a.every * 20.0) as u64;
                begins.push((a.steps.clone(), target.clone()));
            }
        }
        // (Never in the middle of the event that told of it.)
        self.begin(id, begins, now + 1);
    }

    /// How much of a wound counts: less behind a shield, and for one with more health than the game has room for.
    pub fn counts(&mut self, id: i32, now: u64) -> f64 {
        let Some(l) = self.live.get_mut(&id) else { return 1.0 };
        l.shield = l.shield.filter(|s| now < s.0);
        let open = l.shield.map_or(1.0, |s| 1.0 - s.1);
        open * l.mob.health.map_or(1.0, |h| (MOST / h).min(1.0))
    }

    /// One is dead. What it leaves goes to who beat it.
    pub fn died(&mut self, e: &Entity, killer: Option<Player>, places: &mut Places, rng: &mut Rng, now: u64) {
        let Some(l) = self.live.remove(&e.id) else {
            return;
        };
        self.fights.forget(e.id);
        self.hide(e.id);
        let m = l.mob.clone();
        if let Some(n) = self.forget(&l.uuid).and_then(|k| k.place) {
            places.lost(n, server::game_time());
        }
        let actor = Actor { at: e.location, ..l.actor(None) };
        let target = killer.as_ref().map(Target::player);
        for a in m.abilities.iter().filter(|a| a.when == When::Death) {
            if server_chance(a.chance) {
                self.fights.begin(&actor, &a.steps, target.clone(), now + 1);
            }
        }
        let Some(player) = killer else { return };
        let at = e.location.offset(0.0, 0.5, 0.0);
        let there: Vec<Player> = server::online_players().into_iter().filter(|p| p.id == player.id || l.hurt_by.contains_key(&p.uuid) && p.location.dimension == at.dimension && p.location.distance(&at) < 96.0).collect();
        for d in &m.drops {
            for p in there.iter().filter(|p| d.each || p.id == player.id) {
                if !rng.chance(d.chance) {
                    continue;
                }
                let item = d.stack(rng.between(d.min, d.max));
                let given = if d.each { server::give_item(p.id, &item) } else { server::drop_item(&item, at).map(drop) };
                if let Err(e) = given {
                    warn!("{} cannot leave {}: {e}", m.id, item.id);
                }
            }
        }
        if let Some(xp) = m.experience.filter(|x| *x > 0) {
            let _ = server::spawn_entity("minecraft:experience_orb", at, Some(&format!("{{Value:{}s}}", xp.min(30_000))));
        }
        if m.boss {
            server::play_sound("minecraft:ui.toast.challenge_complete", at, 0.7, 1.0, None);
        }
        if !m.falls.is_empty() {
            let mut by: Vec<&(String, f32)> = l.hurt_by.values().collect();
            by.sort_by(|a, b| b.1.total_cmp(&a.1));
            let all = by.iter().map(|b| b.0.as_str()).collect::<Vec<_>>().join(", ");
            server::broadcast(&safe(&m.falls.replace("{mob}", &m.name).replace("{player}", &player.name).replace("{players}", if all.is_empty() { &player.name } else { &all })));
        }
        let l = &e.location;
        server::publish("mobwright:beaten", &format!("{} {} {:.1} {:.1} {:.1} {}", m.id, l.dimension.id(), l.x, l.y, l.z, player.uuid));
    }

    // ---------- time ----------

    /// Every half second.
    pub fn beat(&mut self, mobs: &[Rc<Mob>], places: &mut Places, players: &[Player], sight: &mut Sight, now: u64) {
        if now >= self.searched + SEARCH && self.known.len() > self.live.len() {
            self.searched = now;
            self.search(mobs, places, now);
        }
        let ids: Vec<i32> = self.live.keys().copied().collect();
        for id in ids {
            match server::get_entity(id).filter(|e| e.health > 0.0) {
                Some(e) => self.act(id, &e, places, players, now),
                None => self.away(id, places),
            }
        }
        self.wishes(mobs, now);
        self.show_bars(players, sight, now);
    }

    /// One is not in the world any more, and nobody told of its death: its land is not loaded now, or
    /// it went as monsters do that nobody is near.
    fn away(&mut self, id: i32, places: &mut Places) {
        let Some(l) = self.live.remove(&id) else { return };
        self.fights.forget(id);
        self.hide(id);
        if server::is_in_play(l.at.block()) && server::entity_by_uuid(&l.uuid).is_none() {
            if let Some(n) = self.forget(&l.uuid).and_then(|k| k.place) {
                places.lost(n, server::game_time());
            }
        } else if let Some(k) = self.known.get(&l.uuid) {
            self.keep(&l.uuid, Known { at: l.at, misses: 0, ..k.clone() });
        }
    }

    /// Finds those that came back with their land.
    fn search(&mut self, mobs: &[Rc<Mob>], places: &mut Places, now: u64) {
        let here: Vec<&str> = self.live.values().map(|l| l.uuid.as_str()).collect();
        let away: Vec<(String, Known)> = self.known.iter().filter(|(u, _)| !here.contains(&u.as_str())).map(|(u, k)| (u.clone(), k.clone())).collect();
        for (uuid, k) in away {
            if !server::is_in_play(k.at.block()) {
                continue;
            }
            match server::entity_by_uuid(&uuid).filter(|e| e.health > 0.0) {
                Some(e) => {
                    if let Some(m) = mobs.iter().find(|m| m.id == k.mob) {
                        self.follow(m, &e, k.phase, now);
                    }
                }
                None if k.misses + 1 >= MISSES => {
                    self.forget(&uuid);
                    if let Some(n) = k.place {
                        places.lost(n, server::game_time());
                    }
                }
                None => {
                    if let Some(k) = self.known.get_mut(&uuid) {
                        k.misses += 1;
                    }
                }
            }
        }
    }

    fn act(&mut self, id: i32, e: &Entity, places: &Places, players: &[Player], now: u64) {
        let Some(l) = self.live.get_mut(&id) else { return };
        (l.at, l.health, l.most) = (e.location, e.health, e.max_health);
        let m = l.mob.clone();
        let known = self.known.get(&l.uuid);
        let near = |r: f64| players.iter().any(|p| fair(p) && p.location.dimension == l.at.dimension && p.location.distance(&l.at) < r);

        // Back to its place, if it went too far.
        if let Some(p) = known.and_then(|k| k.place).and_then(|n| places.0.get(&n)).filter(|p| p.leash > 0.0)
            && (p.at.dimension != l.at.dimension || p.at.distance(&l.at) > p.leash)
        {
            server::teleport(id, p.at);
            let _ = server::set_attack_target(id, None);
            l.at = p.at;
            return;
        }
        // Whole again, once all have left it.
        if m.recovers() && l.health < l.most {
            if near(BAR_RANGE) {
                l.alone = None;
            } else if now >= *l.alone.get_or_insert(now) + ALONE {
                l.hurt_by.clear();
                l.alone = None;
                let phase = std::mem::take(&mut l.phase);
                l.next.fill(now + 30);
                server::set_health(id, l.most);
                if phase > 0
                    && let Some(k) = known.map(|k| Known { phase: 0, ..k.clone() })
                {
                    strengths(&m, id, &k);
                    let uuid = l.uuid.clone();
                    self.keep(&uuid, k);
                }
                return;
            }
        }
        // The next phase. (Never back, when it heals.)
        let phase = m.phase(l.percent());
        if phase > l.phase {
            l.phase = phase;
            let p = &m.phases[phase - 1];
            if !p.say.is_empty() {
                let words = format!("{}§r§7: §f{}", m.name, p.say.replace("{mob}", &m.name));
                players.iter().filter(|x| x.location.dimension == l.at.dimension && x.location.distance(&l.at) < BAR_RANGE).for_each(|x| x.send_message(&words));
            }
            server::play_sound("minecraft:entity.ravager.roar", l.at, 1.2, 0.7, None);
            if let Some(k) = known.map(|k| Known { phase, at: l.at, ..k.clone() }) {
                strengths(&m, id, &k);
                let uuid = l.uuid.clone();
                self.keep(&uuid, k);
            }
        }
        if m.abilities.iter().all(|a| !matches!(a.when, When::Every | When::Once)) {
            return;
        }
        // Whom it is after. A mob of a kind that fights nobody has no target: then who is near and hurt it.
        let target = server::attack_target(id).and_then(server::get_entity).filter(|t| t.health > 0.0).map(|t| Target::of(&t));
        let Some(l) = self.live.get_mut(&id) else { return };
        let target = target.or_else(|| {
            let mut all: Vec<(f64, &Player)> = players.iter().filter(|p| fair(p) && p.location.dimension == l.at.dimension && l.hurt_by.contains_key(&p.uuid)).map(|p| (p.location.distance(&l.at), p)).filter(|p| p.0 < 32.0).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            all.first().map(|p| Target::player(p.1))
        });
        let Some(target) = target.filter(|t| t.at.dimension == l.at.dimension) else { return };
        let (percent, far) = (l.percent(), target.at.distance(&l.at));
        // One at a time, so that one can tell them apart; what it does once comes first.
        let ready: Vec<usize> = (0..m.abilities.len()).filter(|i| now >= l.next[*i] && m.abilities[*i].fits(percent, far)).collect();
        let once = ready.iter().copied().find(|i| m.abilities[*i].when == When::Once);
        let every: Vec<usize> = ready.into_iter().filter(|i| m.abilities[*i].when == When::Every).collect();
        let Some(i) = once.or_else(|| every.iter().copied().min_by_key(|i| l.next[*i])) else { return };
        let a = &m.abilities[i];
        l.next[i] = if a.when == When::Once { u64::MAX } else { now + (a.every * 20.0) as u64 };
        // The others wait a moment.
        for n in every.into_iter().filter(|n| *n != i) {
            l.next[n] = l.next[n].max(now + 25);
        }
        if server_chance(a.chance) {
            self.begin(id, vec![(a.steps.clone(), Some(target))], now);
        }
    }

    /// What acts ask for that need more than a fight knows.
    pub fn wishes(&mut self, mobs: &[Rc<Mob>], now: u64) {
        for w in std::mem::take(&mut self.fights.wishes) {
            match w {
                Wish::Shield { of, until, keeps } => {
                    if let Some(l) = self.live.get_mut(&of) {
                        l.shield = Some((until, keeps));
                    }
                }
                Wish::Summon { by, mob, count, most } => {
                    let Some(l) = self.live.get_mut(&by) else { continue };
                    l.helpers.retain(|h| server::get_entity(*h).is_some_and(|e| e.health > 0.0));
                    let (at, n, foe) = (l.at, (count as usize).min(most.saturating_sub(l.helpers.len())), server::attack_target(by));
                    let caller = l.mob.id.clone();
                    let own = mobs.iter().find(|m| m.id == mob).cloned();
                    for i in 0..n {
                        let turn = i as f64 / n as f64 * std::f64::consts::TAU + now as f64;
                        let spot = at.offset(turn.cos() * 2.5, 0.0, turn.sin() * 2.5);
                        let spot = footing(&spot).unwrap_or(at);
                        let made = match &own {
                            Some(m) => self.call(m, spot, None, now).map(|e| e.id),
                            None => server::spawn_entity(&crate::def::full(&mob), spot, None),
                        };
                        match made {
                            Ok(id) => {
                                let _ = server::set_attack_target(id, foe);
                                crate::fight::particles("minecraft:poof", spot.offset(0.0, 0.6, 0.0), 10, 0.3, 0.02);
                                if let Some(l) = self.live.get_mut(&by) {
                                    l.helpers.push(id);
                                }
                            }
                            Err(e) => {
                                warn!("{caller} cannot summon {mob}: {e}");
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    // ---------- boss bars ----------

    fn show_bars(&mut self, players: &[Player], sight: &mut Sight, now: u64) {
        let mut shown = HashMap::new();
        if self.live.values().any(|l| l.mob.boss) {
            for p in players {
                let mut near: Vec<(f64, i32)> = self.live.iter().filter(|(_, l)| l.mob.boss && l.at.dimension == p.location.dimension).map(|(id, l)| (l.at.distance(&p.location), *id)).filter(|x| x.0 < BAR_RANGE).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                // Only those a player can see: a bar would give away what is behind a wall.
                for (_, id) in near.into_iter().filter(|x| sight.sees(p, x.1, &self.live[&x.1].at, now)).take(BARS) {
                    let l = &self.live[&id];
                    let is = ((l.health / l.most.max(0.01)).clamp(0.0, 1.0), l.phase);
                    if self.bars.get(&(p.id, id)) != Some(&is) {
                        let colour = l.mob.phases[..l.phase].iter().rev().find_map(|p| p.bar).unwrap_or(l.mob.bar);
                        p.set_boss_bar(&format!("mob{id}"), &BossBar::new(&l.mob.name, is.0).color(colour.colour()));
                    }
                    shown.insert((p.id, id), is);
                }
            }
        }
        for (player, id) in self.bars.keys().filter(|k| !shown.contains_key(k)) {
            server::remove_boss_bar(*player, &format!("mob{id}"));
        }
        self.bars = shown;
        self.tell_bars(now);
    }

    /// Who sees a bar, for plugins that want the same place.
    fn tell_bars(&mut self, now: u64) {
        if let Some(said) = self.told.news(now, self.bars.keys().map(|b| (b.0, Some(b.1)))) {
            server::publish(bars::TOPIC, &said);
        }
    }

    fn hide(&mut self, mob: i32) {
        self.bars.retain(|(player, id), _| {
            if *id == mob {
                server::remove_boss_bar(*player, &format!("mob{id}"));
            }
            *id != mob
        });
        self.tell_bars(server::current_tick());
    }

    pub fn hide_all(&mut self) {
        for ((player, id), _) in self.bars.drain() {
            server::remove_boss_bar(player, &format!("mob{id}"));
        }
    }

    pub fn left(&mut self, player: i32) {
        self.bars.retain(|(p, _), _| *p != player);
    }

    /// Takes them out of the world: all, or those of one mob. How many there were.
    pub fn clear(&mut self, mob: Option<&str>) -> usize {
        let gone: Vec<(i32, String)> = self.live.iter().filter(|(_, l)| mob.is_none_or(|m| l.mob.id == m)).map(|(id, l)| (*id, l.uuid.clone())).collect();
        for (id, uuid) in &gone {
            server::remove_entity(*id);
            self.live.remove(id);
            self.fights.forget(*id);
            self.hide(*id);
            self.forget(uuid);
        }
        gone.len()
    }
}

thread_local! {
    static DICE: std::cell::RefCell<Option<Rng>> = const { std::cell::RefCell::new(None) };
}

/// Whether something that happens so often happens now.
fn server_chance(chance: f64) -> bool {
    chance >= 1.0 || DICE.with_borrow_mut(|d| d.get_or_insert_with(|| Rng::new(server::game_time() ^ 0x5eed)).chance(chance))
}

/// Gives a mob the strengths of its file, as they are in its phase.
fn strengths(m: &Mob, id: i32, k: &Known) {
    let (damage, speed, size) = if k.phase == 0 { (1.0, 1.0, 1.0) } else { m.phases.get(k.phase - 1).map_or((1.0, 1.0, 1.0), |p| (p.damage, p.speed, p.size)) };
    let mut set: Vec<(&str, f64)> = Vec::new();
    let first = k.phase == 0;
    if let Some(h) = m.health {
        set.push(("minecraft:max_health", h.min(MOST)));
    }
    let blows = m.damage.unwrap_or(k.damage);
    if blows != k.damage || damage != 1.0 || !first {
        set.push(("minecraft:attack_damage", blows * damage));
    }
    set.push(("minecraft:movement_speed", k.speed * m.speed * speed));
    set.push(("minecraft:scale", m.size * size));
    set.extend([("minecraft:armor", m.armor), ("minecraft:knockback_resistance", m.steady), ("minecraft:follow_range", m.sight)].into_iter().filter_map(|(n, v)| Some((n, v?))));
    if m.size * size > 1.3 {
        // One that is large does not stop at every block.
        set.push(("minecraft:step_height", 1.1));
    }
    let own: Vec<(String, f64)> = m.attributes.iter().map(|(n, v)| (crate::def::full(n), *v)).collect();
    set.extend(own.iter().map(|(n, v)| (n.as_str(), *v)));
    let whole = server::get_entity(id).is_some_and(|e| e.health >= e.max_health);
    for (name, v) in set {
        // (An animal that never hits has no damage to set, for one.)
        if server::attribute(id, name).is_some()
            && let Err(e) = server::set_attribute(id, name, v)
        {
            warn!("{}: {} stays as it is: {e}", m.id, title(name));
        }
    }
    if whole && let Some(e) = server::get_entity(id) {
        server::set_health(id, e.max_health);
    }
}

/// The mob an entity is marked as.
pub fn marked<'a>(e: &Entity, mobs: &'a [Rc<Mob>]) -> Option<&'a Rc<Mob>> {
    if let Some(id) = e.kind.strip_prefix(TAG.trim_end_matches('.')).and_then(|k| k.strip_prefix(':')) {
        return mobs.iter().find(|m| m.id == id);
    }
    e.tags().iter().find_map(|t| t.strip_prefix(TAG)).and_then(|id| mobs.iter().find(|m| m.id == id))
}

/// How one is called in a list.
pub fn called(m: &Mob) -> String {
    format!("{}§r§7 ({})", plain(&m.name), m.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_known_again_as_it_was_saved() {
        let k = Known { mob: "frostking".into(), place: Some(3), speed: 0.23, damage: 3.0, phase: 1, at: Dimension::TheEnd.at(1.0, 2.0, -3.0), misses: 0 };
        assert_eq!(Known::read(&k.save()), Some(k.clone()));
        let free = Known { place: None, ..k };
        assert_eq!(Known::read(&free.save()), Some(free));
        assert_eq!(Known::read("frostking"), None);
    }

    #[test]
    fn no_letter_throws_anybody_off() {
        assert_eq!(safe("§6Ha \u{1F480}★"), "§6Ha ★");
    }
}
