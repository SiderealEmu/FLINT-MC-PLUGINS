//! What the gear does: air and fins, the scooter, the sonar, air bells, harpoons and the powers
//! of the weapons.

use crate::config::Players;
use crate::fight::{Burst, By, Fight, Reach, Then};
use crate::foes::Element;
use crate::list::PLACES;
use crate::rng::Rng;
use crate::world::*;
use crate::{creatures, gear, places};
use flint_plugin::prelude::*;
use flint_plugin::{PlaceKind, storage};
use std::collections::{HashMap, HashSet};

/// How far the air of a bell reaches.
const BELL: f64 = 5.5;
/// How far the sonar hears.
const HEARS: f64 = 40.0;
/// The speed the scooter pulls with, in blocks a tick.
const SCOOTER: f64 = 0.62;

/// What of the diving gear somebody wears: none, the copper one (false) or the abyssal (true).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outfit {
    helmet: Option<bool>,
    suit: Option<bool>,
    leggings: Option<bool>,
    flippers: Option<bool>,
}

impl Outfit {
    fn of(worn: &[Option<ItemStack>]) -> Outfit {
        let mut o = Outfit::default();
        for id in worn.iter().flatten().filter_map(|s| s.id.strip_prefix("fathoms:")) {
            let Some((kind, piece)) = id.split_once('_') else { continue };
            let abyssal = match kind {
                "diving" => false,
                "abyssal" => true,
                _ => continue,
            };
            match piece {
                "helmet" => o.helmet = Some(abyssal),
                "suit" => o.suit = Some(abyssal),
                "leggings" => o.leggings = Some(abyssal),
                "flippers" => o.flippers = Some(abyssal),
                _ => {}
            }
        }
        o
    }

    /// All four pieces, of whichever metal.
    fn whole(&self) -> bool {
        self.helmet.and(self.suit).and(self.leggings).and(self.flippers).is_some()
    }

    fn abyssal(&self) -> bool {
        [self.helmet, self.suit, self.leggings, self.flippers].iter().all(|p| *p == Some(true))
    }

    /// The ticks of air its tank holds; none for one that never ends.
    fn tank(&self, seconds: u32) -> Option<u32> {
        match self.helmet {
            Some(false) => Some(seconds * 20 * if self.suit.is_some() { 2 } else { 1 }),
            _ => None,
        }
    }
}

/// What a search for a place is for.
pub enum Asked {
    /// The sonar's needle.
    Way(i32),
    /// A message in a bottle, with the place it tells of.
    Note(i32, usize),
}

pub struct Dive {
    pub rules: Players,
    pub rng: Rng,
    outfits: HashMap<i32, Outfit>,
    /// Who holds on to a running scooter.
    scooting: HashSet<i32>,
    /// Ticks of air left in each tank.
    air: HashMap<i32, u32>,
    bells: Vec<BlockPos>,
    /// Harpoons and depth charges on their way, and who sent them.
    harpoons: HashMap<i32, i32>,
    charges: HashMap<i32, i32>,
    /// Who bleeds, and until when.
    bleeding: HashMap<i32, u64>,
    /// The place each player's sonar is set to; none: whatever is nearest.
    pub ways: HashMap<i32, usize>,
    pub asked: HashMap<u32, Asked>,
}

fn quiet(id: &str, ticks: i32) -> Effect {
    Effect { id: id.into(), amplifier: 0, duration: ticks, particles: false }
}

fn bell_key(p: BlockPos) -> String {
    format!("bell/{} {} {} {}", dims::code(p.dimension), p.x, p.y, p.z)
}

fn bell_at(key: &str) -> Option<BlockPos> {
    let mut w = key.strip_prefix("bell/")?.split(' ').filter_map(|n| n.parse::<i32>().ok());
    let dimension = dims::from_code(w.next()?.try_into().ok()?);
    Some(BlockPos::in_dimension(dimension, w.next()?, w.next()?, w.next()?))
}

impl Dive {
    pub fn new(rules: Players, rng: Rng) -> Dive {
        let bells = storage::keys("bell/").iter().filter_map(|k| bell_at(k)).collect();
        Dive { rules, rng, outfits: HashMap::new(), scooting: HashSet::new(), air: HashMap::new(), bells, harpoons: HashMap::new(), charges: HashMap::new(), bleeding: HashMap::new(), ways: HashMap::new(), asked: HashMap::new() }
    }

    pub fn quit(&mut self, player: i32) {
        self.outfits.remove(&player);
        self.scooting.remove(&player);
        self.air.remove(&player);
        self.ways.remove(&player);
        self.asked.retain(|_, a| !matches!(a, Asked::Way(p) | Asked::Note(p, _) if *p == player));
    }

    /// Somebody put something on or took it off.
    pub fn dressed(&mut self, player: i32) {
        self.outfits.remove(&player);
    }

    fn outfit(&mut self, player: i32) -> Outfit {
        *self.outfits.entry(player).or_insert_with(|| Outfit::of(server::inventory(player).get(36..40).unwrap_or(&[])))
    }

    /// Whether the whole abyssal set keeps this from hurting them.
    pub fn shrugs_off(&mut self, p: &Player, attacker: Option<i32>) -> bool {
        self.outfit(p.id).abyssal() && attacker.and_then(server::get_entity).is_some_and(|e| matches!(creatures::of(&e.kind).map(|c| c.way), Some(creatures::Way::Stings)))
    }

    // ---------- every beat ----------

    /// Somebody starts to use a scooter.
    pub fn starts_scooter(&mut self, player: i32) {
        self.scooting.insert(player);
    }

    /// Those whom `swim` may have to move: with a scooter or flippers.
    pub fn moving(&self) -> Vec<Player> {
        let finned = self.outfits.iter().filter(|(id, o)| o.flippers.is_some() && !self.scooting.contains(id)).map(|o| o.0);
        self.scooting.iter().chain(finned).filter_map(|id| server::get_player(*id)).collect()
    }

    /// Every two ticks: what pulls and pushes. Between two looks at everybody, `players` are only
    /// those `moving`.
    pub fn swim(&mut self, now: u64, players: &[Player]) {
        for p in players {
            // Also of those who only look on: they may come back before the next look at all.
            let outfit = self.outfit(p.id);
            if p.game_mode == GameMode::Spectator {
                continue;
            }
            let on = p.held_item.as_ref().is_some_and(|i| i.id == "fathoms:sea_scooter") && server::item_in_use(p.id).is_some_and(|u| u.item.id == "fathoms:sea_scooter");
            if on {
                self.scooting.insert(p.id);
            } else {
                self.scooting.remove(&p.id);
            }
            if on && under_water(p) && server::vehicle(p.id).is_none() {
                let to = p.eyes().direction();
                server::set_velocity(p.id, times(to, SCOOTER));
                let behind = p.location.offset(-to.x * 0.9, 0.6 - to.y * 0.9, -to.z * 0.9);
                particles("minecraft:bubble", &behind, 4, 0.15, 0.05);
                if now % 20 < 2 {
                    sound("minecraft:entity.minecart.inside.underwater", p.location, 0.25, 1.6);
                }
                if now % 40 < 2 {
                    let _ = server::wear_item(p.id, Hand::MainHand, 1);
                }
                continue;
            }
            let Some(abyssal) = outfit.flippers else { continue };
            if under_water(p) && server::held_keys(p.id).is_some_and(|k| k.forward) {
                server::add_velocity(p.id, times(p.eyes().direction(), if abyssal { 0.055 } else { 0.03 }));
            }
        }
    }

    /// Every ten ticks: air, sight and bells. `under` says of each whether they are under water.
    pub fn breathe(&mut self, now: u64, players: &[Player], under: &[bool]) {
        for (p, &under) in players.iter().zip(under).filter(|(p, _)| p.game_mode != GameMode::Spectator) {
            let outfit = self.outfit(p.id);
            let bell = under && self.bell_near(&p.location);
            if bell && now % 40 < 10 {
                server::add_effect(p.id, &quiet("minecraft:water_breathing", 100));
                particles("minecraft:bubble", &up(&p.location, 1.5), 4, 0.3, 0.02);
            }
            if outfit.helmet.is_none() {
                self.air.remove(&p.id);
                continue;
            }
            let mut breath = under;
            if let Some(tank) = outfit.tank(self.rules.air_seconds) {
                let left = self.air.entry(p.id).or_insert(tank);
                if !under || bell {
                    if *left < tank {
                        *left = (*left + tank / 20).min(tank);
                        if *left == tank {
                            p.send_action_bar("§bThe tank is full.");
                            sound("minecraft:block.fire.extinguish", p.location, 0.3, 1.8);
                        }
                    }
                } else if fights(p) {
                    let before = *left;
                    *left = left.saturating_sub(10);
                    breath = *left > 0;
                    let passed = |s: u32| before > s * 20 && *left <= s * 20;
                    match () {
                        _ if passed(0) => {
                            p.send_action_bar("§cThe tank is empty!");
                            sound("minecraft:block.note_block.bass", p.location, 1.0, 0.6);
                        }
                        _ if [10, 20, 30].iter().any(|s| passed(*s)) => {
                            p.send_action_bar(&format!("§6Air for {} seconds.", *left / 20));
                            sound("minecraft:block.note_block.hat", p.location, 1.0, 0.8);
                        }
                        _ if [60, 120, 180, 240, 300].iter().any(|s| passed(*s)) => p.send_action_bar(&format!("§bAir for {} minutes.", (*left).div_ceil(1200))),
                        _ => {}
                    }
                }
            }
            if breath && now % 40 < 10 {
                let effect = if outfit.whole() { "minecraft:conduit_power" } else { "minecraft:water_breathing" };
                server::add_effect(p.id, &quiet(effect, if outfit.whole() { 260 } else { 80 }));
            }
        }
        if now % 20 < 10 {
            self.bleeding.retain(|id, until| {
                let Some(e) = server::get_entity(*id).filter(|e| e.health > 0.0 && now < *until) else { return false };
                server::damage(*id, 1.5, None);
                particles("minecraft:damage_indicator", &up(&e.location, 0.8), 3, 0.3, 0.05);
                true
            });
            self.harpoons.retain(|id, _| server::get_entity(*id).is_some());
            self.charges.retain(|id, _| server::get_entity(*id).is_some());
        }
    }

    // ---------- air bells ----------

    fn bell_near(&mut self, l: &Location) -> bool {
        let near: Vec<BlockPos> = self.bells.iter().filter(|b| b.dimension == l.dimension && b.center().distance(l) < BELL).copied().collect();
        // One that went another way than by a player's hand.
        for b in &near {
            if server::is_loaded(*b) && server::get_block(*b) != "fathoms:air_bell" {
                self.bell_gone(*b);
            }
        }
        self.bells.iter().any(|b| near.contains(b))
    }

    pub fn bell_placed(&mut self, pos: BlockPos) {
        let _ = storage::set(&bell_key(pos), "1");
        if !self.bells.contains(&pos) {
            self.bells.push(pos);
        }
        particles("minecraft:bubble", &pos.center(), 40, 1.0, 0.1);
        sound("minecraft:block.conduit.activate", pos.center(), 0.7, 1.4);
    }

    pub fn bell_gone(&mut self, pos: BlockPos) {
        storage::delete(&bell_key(pos));
        self.bells.retain(|b| *b != pos);
    }

    /// Somebody opened an oyster bed.
    pub fn oysters(&mut self, p: &Player, pos: BlockPos) {
        let roll = self.rng.unit();
        let found = match () {
            _ if roll < 0.012 => "black_pearl",
            _ if roll < 0.22 => "pearl",
            _ => return,
        };
        let _ = server::drop_item(&gear::stack(found, 1), pos.center());
        sound("minecraft:block.amethyst_block.chime", pos.center(), 0.7, 1.6);
        if found == "black_pearl" {
            p.send_action_bar("§5A black one!");
        }
        let _ = p.grant_advancement("fathoms:pearl");
        did(&p.uuid, &format!("found/{found}"));
    }

    // ---------- blows and shots ----------

    /// A player strikes a mob with what they hold.
    pub fn struck(&mut self, p: &Player, e: &Entity, cause: &str, now: u64) {
        if cause == "minecraft:player_attack" && p.held_item.as_ref().is_some_and(|i| i.id == "fathoms:tooth_blade") {
            self.bleeding.insert(e.id, now + 110);
        }
    }

    /// A harpoon or a depth charge arrives. True when it was one of ours.
    pub fn landed(&mut self, projectile: &Entity, hit: &ProjectileHit, fight: &mut Fight, now: u64) -> bool {
        if let Some(by) = self.charges.remove(&projectile.id) {
            let at = projectile.location;
            particles("minecraft:explosion_emitter", &at, 1, 0.0, 0.0);
            sound("minecraft:entity.generic.explode", at, 2.0, 0.7);
            fight.bursts.push(Burst { due: now, at, reach: Reach::Ball(5.0), damage: 16.0, element: Element::Steam, then: Then::Throw, by: By::Player(by) });
            if let Some(p) = server::get_player(by).filter(|p| fights(p) && p.location.dimension == at.dimension && p.location.distance(&at) < 3.5) {
                server::damage(p.id, 5.0, None);
            }
            server::remove_entity(projectile.id);
            return true;
        }
        let Some(by) = self.harpoons.remove(&projectile.id) else { return false };
        if let ProjectileHit::Entity(id) = hit
            && let (Some(p), Some(e)) = (server::get_player(by), server::get_entity(id.id))
            && !fight.is_live(e.id)
            && e.kind != crate::foes::ARM
        {
            let (to, far) = way(&e.location, &p.location);
            server::add_velocity(e.id, times(to, (far * 0.13).min(1.6)));
            sound("minecraft:item.trident.return", p.location, 1.0, 0.8);
        }
        true
    }

    // ---------- things in the hand ----------

    /// Use something of ours. Gives the ticks it rests, or none when it has no use of its own
    /// (or, as the scooter, one that goes on while it is held).
    pub fn power(&mut self, p: &Player, name: &str, fight: &mut Fight, now: u64) -> Option<u32> {
        let here = p.location;
        let eyes = p.eyes();
        let to = eyes.direction();
        let creative = p.game_mode == GameMode::Creative;
        let take = |item: &str| creative || server::take_item(p.id, item, 1) > 0;
        Some(match name {
            "harpoon_gun" => {
                if !take("fathoms:harpoon") {
                    p.send_action_bar("§7You have no harpoons.");
                    sound("minecraft:block.dispenser.fail", here, 0.6, 1.4);
                    return Some(10);
                }
                let shot = Shot::new("minecraft:trident", 3.2).spread(0.2).item(gear::stack("harpoon", 1));
                let shot = if creative { shot.no_pickup() } else { shot };
                if let Ok(id) = p.shoot(&shot) {
                    self.harpoons.insert(id, p.id);
                }
                particles("minecraft:bubble", &eyes.offset(to.x, to.y - 0.2, to.z), 12, 0.15, 0.1);
                sound("minecraft:item.crossbow.shoot", here, 1.0, 0.7);
                26
            }
            "depth_charge" => {
                if !take("fathoms:depth_charge") {
                    return Some(5);
                }
                if let Ok(id) = p.shoot(&Shot::new("minecraft:snowball", 1.6).item(gear::stack("depth_charge", 1))) {
                    self.charges.insert(id, p.id);
                }
                sound("minecraft:entity.tnt.primed", here, 0.8, 1.2);
                20
            }
            "volt_spear" => {
                let Some(first) = p.target_entity(12.0).filter(hostile).or_else(|| nearest(&up(&here, 1.0), if wet(p) { 8.0 } else { 4.5 }, &HashSet::new())) else {
                    p.send_action_bar("§7Nothing near enough to jump to.");
                    return Some(8);
                };
                let (mut from, mut next, mut done, mut damage) = (eyes, Some(first), HashSet::new(), 10.0f32);
                while let Some(e) = next.take().filter(|_| done.len() < 5) {
                    let at = up(&e.location, 0.8);
                    spark(&from, &at);
                    done.insert(e.id);
                    server::damage(e.id, damage, Some(p.id));
                    damage *= 0.85;
                    from = at;
                    next = nearest(&at, if is_water(at.block()) { 8.0 } else { 4.0 }, &done);
                }
                sound("minecraft:entity.lightning_bolt.impact", here, 0.5, 1.8);
                100
            }
            "maw_lash" => {
                let ahead = eyes.offset(to.x * 6.0, to.y * 6.0, to.z * 6.0);
                for e in server::entities_near(ahead, 6.5).iter().filter(|e| hostile(e)) {
                    server::damage(e.id, 9.0, Some(p.id));
                    server::add_effect(e.id, &Effect::new("minecraft:slowness", 3, 2));
                    if !fight.is_live(e.id) && e.kind != crate::foes::ARM {
                        let (back, far) = way(&e.location, &here);
                        server::add_velocity(e.id, times(back, (far * 0.14).min(1.4)));
                    }
                }
                for k in 1..12 {
                    particles("minecraft:squid_ink", &eyes.offset(to.x * k as f64, to.y * k as f64 - 0.3, to.z * k as f64), 3, 0.2, 0.02);
                }
                sound("minecraft:entity.squid.squirt", here, 1.2, 0.6);
                120
            }
            "moon_sceptre" => {
                fight.bursts.push(Burst { due: now, at: up(&here, 0.8), reach: Reach::Ball(6.5), damage: 8.0, element: Element::Pearl, then: Then::Throw, by: By::Player(p.id) });
                server::set_health(p.id, (p.health + 6.0).min(p.max_health));
                particles("minecraft:heart", &up(&here, 2.0), 4, 0.4, 0.0);
                sound("minecraft:block.amethyst_block.resonate", here, 1.5, 0.8);
                160
            }
            "bottle_note" => {
                let Some(place) = self.rumour(p) else { return Some(20) };
                if self.asked.values().any(|a| matches!(a, Asked::Note(q, _) if *q == p.id)) {
                    return Some(20);
                }
                let ask = server::find_place(here.block(), PlaceKind::Structure, &format!("fathoms:{}", PLACES[place].id));
                match ask {
                    Ok(id) if here.dimension == Dimension::Overworld => {
                        self.asked.insert(id, Asked::Note(p.id, place));
                        p.send_action_bar("§7You work the cork loose...");
                        sound("minecraft:item.bottle.empty", here, 0.8, 0.8);
                    }
                    _ => p.send_action_bar("§7The cork does not move. Try again near the sea."),
                }
                30
            }
            "sonar" => {
                self.ping(p);
                60
            }
            _ => return None,
        })
    }

    /// A place a message tells of: one they have not seen, if there is one left.
    fn rumour(&mut self, p: &Player) -> Option<usize> {
        let found = places::found_by(&p.uuid);
        let new: Vec<usize> = (0..PLACES.len()).filter(|i| !found.contains(PLACES[*i].id)).collect();
        let all: Vec<usize> = (0..PLACES.len()).collect();
        self.rng.pick(if new.is_empty() { &all } else { &new }).copied()
    }

    /// The sonar: who is near, and which way to a place.
    fn ping(&mut self, p: &Player) {
        let here = p.location;
        sound("minecraft:block.conduit.ambient.short", here, 1.2, 1.8);
        sound("minecraft:block.note_block.bell", here, 0.7, 0.7);
        particles("minecraft:glow", &up(&here, 1.0), 60, 2.5, 0.05);
        for e in server::entities_near(here, HEARS).iter().filter(|e| hostile(e)) {
            server::add_effect(e.id, &Effect::new("minecraft:glowing", 10, 0));
        }
        if here.dimension != Dimension::Overworld {
            return p.send_action_bar("§7Only rock answers. The sonar knows the overworld.");
        }
        if self.asked.values().any(|a| matches!(a, Asked::Way(q) if *q == p.id)) {
            return;
        }
        let what = self.ways.get(&p.id).map_or("#fathoms:places".to_string(), |i| format!("fathoms:{}", PLACES[*i].id));
        match server::find_place(here.block(), PlaceKind::Structure, &what) {
            Ok(id) => {
                self.asked.insert(id, Asked::Way(p.id));
            }
            Err(_) => p.send_action_bar("§7Too much noise. Try again in a moment."),
        }
    }

    /// The answer to a search. Gives the place a player learned of, and where it is.
    pub fn answered(&mut self, request: u32, found: Option<FoundPlace>) -> Option<(usize, BlockPos)> {
        match self.asked.remove(&request)? {
            Asked::Way(player) => {
                let p = server::get_player(player)?;
                let Some(f) = found else {
                    p.send_action_bar("§7Nothing answers anywhere near.");
                    return None;
                };
                let place = PLACES.iter().find(|q| f.id == format!("fathoms:{}", q.id)).map_or("Something", |q| q.name);
                let (dx, dz) = (f.pos.x as f64 + 8.0 - p.location.x, f.pos.z as f64 + 8.0 - p.location.z);
                let away = dx.hypot(dz);
                if away < 40.0 {
                    p.send_action_bar(&format!("§b{place}§7: right here, or below you."));
                } else {
                    p.send_action_bar(&format!("§b{place}§7: §e{away:.0}§7 blocks to the §e{}§7. Sneak to choose.", places::bearing(dx, dz)));
                }
                for k in 1..=10 {
                    let at = p.eyes().offset(dx / away.max(1.0) * k as f64 * 0.6, -0.2, dz / away.max(1.0) * k as f64 * 0.6);
                    let _ = server::spawn_particle("minecraft:end_rod", at, 1, Vec3::new(0.0, 0.0, 0.0), 0.0, Some(p.id));
                }
                None
            }
            Asked::Note(player, place) => {
                let p = server::get_player(player)?;
                let Some(f) = found else {
                    p.send_action_bar("§7The ink has run. Nothing can be read, but you keep the bottle.");
                    return None;
                };
                if p.game_mode != GameMode::Creative && server::take_item(p.id, "fathoms:bottle_note", 1) == 0 {
                    return None;
                }
                let q = &PLACES[place];
                let words = NOTES[self.rng.below(NOTES.len())];
                let book = Book::new("Message in a Bottle", "Somebody").page(&format!("{words}\n\n{}\n\nx {}\nz {}\n\nIf you read this, look for it. I could not.", q.name, f.pos.x + 8, f.pos.z + 8));
                let _ = p.show_book(&book);
                p.send_message(&format!("§7The message tells of §b{}§7 at §ex {} z {}§7.", q.name, f.pos.x + 8, f.pos.z + 8));
                Some((place, f.pos))
            }
        }
    }
}

static NOTES: [&str; 6] = [
    "Day 40. The water is in the hold and the captain says it is not.",
    "To whoever finds this: the chart was wrong, the sea was not.",
    "We saw it when the storm had passed. It was right below us, and it was lit.",
    "My rope ends here. What I came for does not.",
    "They told me not to write this down. So I threw it as far as I could.",
    "I have counted the waves. There is one too many, and it does not move.",
];

/// The nearest monster around a point that was not reached yet.
fn nearest(at: &Location, r: f64, done: &HashSet<i32>) -> Option<Entity> {
    server::entities_near(*at, r).into_iter().filter(|e| hostile(e) && !done.contains(&e.id)).min_by(|a, b| a.location.distance(at).total_cmp(&b.location.distance(at)))
}

/// A line of sparks from one point to another.
fn spark(from: &Location, to: &Location) {
    let n = (from.distance(to) * 2.0).ceil().clamp(1.0, 40.0);
    for k in 0..n as u32 {
        let t = k as f64 / n;
        particles("minecraft:electric_spark", &from.offset((to.x - from.x) * t, (to.y - from.y) * t, (to.z - from.z) * t), 2, 0.08, 0.02);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worn(ids: &[&str]) -> Outfit {
        Outfit::of(&ids.iter().map(|i| Some(ItemStack::new(&format!("fathoms:{i}"), 1))).collect::<Vec<_>>())
    }

    #[test]
    fn a_set_may_be_mixed_but_only_the_abyssal_one_is_whole() {
        let copper = worn(&["diving_helmet", "diving_suit", "diving_leggings", "diving_flippers"]);
        assert!(copper.whole() && !copper.abyssal());
        assert!(worn(&["abyssal_helmet", "diving_suit", "diving_leggings", "abyssal_flippers"]).whole());
        assert!(worn(&["abyssal_helmet", "abyssal_suit", "abyssal_leggings", "abyssal_flippers"]).abyssal());
        assert!(!worn(&["diving_helmet", "diving_suit"]).whole());
        assert_eq!(Outfit::of(&[Some(ItemStack::new("minecraft:diamond_helmet", 1)), None]), Outfit::default());
    }

    #[test]
    fn the_suit_doubles_the_air_and_the_abyss_needs_none() {
        assert_eq!(worn(&["diving_helmet"]).tank(180), Some(3600));
        assert_eq!(worn(&["diving_helmet", "diving_suit"]).tank(180), Some(7200));
        assert_eq!(worn(&["abyssal_helmet"]).tank(180), None);
    }

    #[test]
    fn bells_are_remembered() {
        let p = BlockPos::in_dimension(Dimension::Overworld, -12, 33, 900);
        assert_eq!(bell_at(&bell_key(p)), Some(p));
        assert!(bell_at("bell/0 1").is_none() && bell_at("found/x").is_none());
    }
}
