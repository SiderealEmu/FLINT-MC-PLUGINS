//! The people of the Hearth do not stand by. When a monster comes near, or anything else
//! goes for a player, whoever can fight (`defends` in the story) goes for it, turns it away from the
//! players, and walks back to where they stood. They cannot be hurt, so they never win a
//! player's fight for them: of a `[[stand]]` and of any strong monster they leave the last
//! quarter to the players.

use crate::fights::{Fights, can_fight, sound};
use crate::goal::like;
use crate::land::{flat, footing, short};
use crate::people::{People, dress};
use crate::story::{Defends, Story};
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// How far from where they stand they go for a monster, and how far they follow it. From the
/// forge or the pond to the fire is 30.
const SEES: f64 = 40.0;
const LEASH: f64 = 48.0;
/// How far round the fire is looked for monsters.
const ROUND: f64 = 48.0;
const REACH: f64 = 2.8;
/// How near and how far one can shoot.
const SHOT: std::ops::Range<f64> = 3.5..30.0;
/// Ticks without a blow until they give one up, and for how long they leave it alone then.
const PATIENCE: u64 = 160;
const LEFT_ALONE: u64 = 300;
/// Ticks without getting any further until they hop over what is in their way.
const HELD: u64 = 30;
/// Ticks between two things they call out.
const BREATH: u64 = 1200;
/// Ticks after which an animal that is after nobody any more is let go, if it is this far from
/// every player. A boar next to one only takes a breath.
const CALM: u64 = 30;
const AWAY: f64 = 12.0;
/// Healthier than this is strong.
const STRONG: f32 = 60.0;

/// Ticks for which whoever hurt a player counts as after them.
const GRUDGE: u64 = 100;

/// They are after everybody, so nobody waits until they attack.
const MONSTERS: [&str; 27] = [
    "zombie", "zombie_villager", "husk", "drowned", "skeleton", "stray", "bogged", "parched", "spider", "cave_spider", "creeper", "witch", "slime", "magma_cube", "phantom", "pillager", "vindicator", "evoker", "vex",
    "illusioner", "ravager", "silverfish", "blaze", "wither_skeleton", "frostbite", "endermite", "breeze",
];
/// Animals of the game that can turn on a player.
const ANIMALS: [&str; 10] = ["wolf", "polar_bear", "bee", "llama", "panda", "dolphin", "fox", "goat", "rabbit", "nautilus"];

fn is_monster(kind: &str) -> bool {
    like(kind).strip_prefix("minecraft:").is_some_and(|k| MONSTERS.contains(&k))
}

/// Whether something is an animal: it is an enemy only for as long as it is after somebody.
fn is_animal(kind: &str) -> bool {
    match kind.split_once(':') {
        Some(("minecraft", k)) => ANIMALS.contains(&k),
        Some(("wilderkin", _)) => true,
        _ => false,
    }
}

/// Whether something is somebody's, by its saved data: a pet or a mount of the game, or a friend
/// from Wilderkin.
fn is_somebodys(data: &str) -> bool {
    data.contains("Owner:") || data.contains("friend:")
}

/// Whether something is an enemy, by what it is, its name, and whether it is after a player:
/// whatever is after one is, also what no plugin of ours has brought yet.
fn is_foe(kind: &str, named: bool, after: impl FnOnce() -> bool) -> bool {
    match kind.split_once(':') {
        // One with a name may be somebody's pet.
        Some(("minecraft", k)) if MONSTERS.contains(&k) => !named || after(),
        // They guard the villages, and go for a player only who hurt somebody there.
        Some(("minecraft", "iron_golem") | ("townsfolk", _)) => false,
        _ => after(),
    }
}

/// What a blow takes. They leave the end of a strong one to the players.
fn blow(damage: f32, creeper: bool, health: f32, whole: f32, leave: bool) -> f32 {
    // It must not get to the end of its fuse.
    let damage = if creeper { damage * 2.0 } else { damage };
    if leave { damage.min(health - whole * 0.25).max(0.0) } else { damage }
}

struct Duty {
    person: String,
    post: Location,
    does: Defends,
    /// None: on the way back.
    foe: Option<i32>,
    /// When the next blow falls, and when the last one did.
    next: u64,
    last: u64,
    /// When the animal they went for was last seen to be after somebody.
    wild: u64,
    /// Where they last were when they got on, and when.
    came: (Location, u64),
}

#[derive(Default)]
pub struct Guards {
    on: HashMap<i32, Duty>,
    /// Whom somebody could not get at, and until when they let it be.
    left: HashMap<(i32, i32), u64>,
    /// Which player last struck a monster near the Hearth.
    struck: HashMap<i32, (i32, u64)>,
    /// Who last hurt a player, and when.
    hurt: HashMap<i32, u64>,
    quiet_until: u64,
    turn: usize,
}

impl Guards {
    pub fn is_quiet(&self) -> bool {
        self.on.is_empty()
    }

    pub fn is_on(&self, entity: i32) -> bool {
        self.on.contains_key(&entity)
    }

    /// A player struck something.
    pub fn struck(&mut self, mob: i32, by: i32, now: u64) {
        self.struck.insert(mob, (by, now));
    }

    /// Something hurt a player.
    pub fn hurt(&mut self, by: i32, now: u64) {
        self.hurt.insert(by, now);
    }

    /// Whose kill it is when one of the Hearth ended it: the player's who fought it.
    pub fn kill_of(&mut self, mob: i32, now: u64) -> Option<i32> {
        self.struck.remove(&mob).filter(|(_, t)| now < t + 600).map(|(by, _)| by)
    }

    /// Looks for monsters, and for somebody to go. Once a second, while a player is near.
    pub fn look(&mut self, home: Location, people: &People, story: &Story, fights: &Fights, players: &[Player], now: u64) {
        self.left.retain(|_, t| *t > now);
        self.struck.retain(|_, (_, t)| now < *t + 600);
        self.hurt.retain(|_, t| now < *t + GRUDGE);
        let free = people.free();
        // Whoever is needed elsewhere stops.
        self.on.retain(|e, d| {
            let stays = free.iter().any(|s| s.0 == *e);
            if !stays {
                rest(*e, &d.person);
            }
            stays
        });
        let able: Vec<(i32, &str, Location, &Defends)> = free
            .iter()
            .filter(|(e, _, at)| at.dimension == home.dimension && flat(at, &home) < ROUND + 12.0 && self.on.get(e).is_none_or(|d| d.foe.is_none()))
            .filter_map(|(e, who, at)| Some((*e, *who, *at, story.person(who)?.defends.as_ref()?)))
            .collect();
        if able.is_empty() || !players.iter().any(|p| p.location.dimension == home.dimension && flat(&p.location, &home) < ROUND + 16.0) {
            return;
        }
        let mut foes: Vec<Entity> = server::entities_near(home, ROUND + 12.0)
            .into_iter()
            .filter(|e| e.health > 0.0 && e.kind != "minecraft:player")
            .filter(|e| is_foe(&like(&e.kind), e.name.is_some() && !fights.is_ours(e.id), || self.hurt.contains_key(&e.id) || server::attack_target(e.id).is_some_and(|t| players.iter().any(|p| p.id == t))))
            .filter(|e| wanted(e, fights) && !(!is_monster(&e.kind) && server::entity_data(e.id).is_some_and(|d| is_somebodys(&d))))
            .collect();
        // The ones next to a player first.
        let danger = |e: &Entity| players.iter().filter(|p| can_fight(p) && p.location.dimension == e.location.dimension).map(|p| p.location.distance(&e.location)).fold(f64::MAX, f64::min);
        foes.sort_by(|a, b| danger(a).total_cmp(&danger(b)));
        for (guard, who, post, does) in able {
            let from = server::get_entity(guard).map_or(post, |e| e.location);
            // One each, as long as there are enough of them.
            let busy = |f: &Entity| self.on.values().filter(|d| d.foe == Some(f.id)).count();
            let mut near: Vec<&Entity> = foes.iter().filter(|f| !self.left.contains_key(&(guard, f.id)) && flat(&f.location, &post) < SEES && (f.location.y - post.y).abs() < 8.0).collect();
            near.sort_by_key(|f| (busy(f), (from.distance(&f.location) / 8.0) as i32));
            let Some(foe) = near.into_iter().find(|f| sees(guard, &from, f, false) || danger(f) < 10.0) else { continue };
            // It takes them a while to get there.
            let last = now + (from.distance(&foe.location) * 5.0) as u64;
            let foe = foe.id;
            if !self.on.contains_key(&guard) {
                rouse(guard, &does.with);
            }
            self.on.insert(guard, Duty { person: who.to_string(), post, does: does.clone(), foe: Some(foe), next: now + 6, last, wild: now, came: (from, now) });
            self.turn += 1;
            if now >= self.quiet_until && !does.says.is_empty() {
                self.quiet_until = now + BREATH;
                let name = story.person(who).map_or(who, |p| p.name.as_str());
                let line = format!("§7{name}: §f\"{}\"", does.says[self.turn % does.says.len()]);
                for p in players.iter().filter(|p| people.seen_by(guard, &p.uuid) && p.location.dimension == from.dimension && p.location.distance(&from) < 28.0) {
                    p.send_message(&line);
                }
            }
        }
    }

    /// Goes on with it. Every beat.
    pub fn beat(&mut self, beat: u64, now: u64, fights: &Fights) {
        let mut done = Vec::new();
        for (&id, d) in &mut self.on {
            let Some(me) = server::get_entity(id) else {
                done.push(id);
                continue;
            };
            let foe = d.foe.and_then(server::get_entity).filter(|f| f.health > 0.0 && f.location.dimension == d.post.dimension && flat(&f.location, &d.post) < LEASH && wanted(f, fights));
            let Some(foe) = foe else {
                if d.foe.take().is_some() {
                    let _ = server::walk_to(id, spot(&d.post), 1.0);
                    (d.last, d.came) = (now, (me.location, now));
                }
                if flat(&me.location, &d.came.0) > 0.4 {
                    d.came = (me.location, now);
                }
                // Home, or as near as there is a way.
                if me.location.distance(&d.post) < 1.2 || now > d.came.1 + HELD || now > d.last + PATIENCE * 2 {
                    server::teleport(id, d.post);
                    rest(id, &d.person);
                    done.push(id);
                }
                continue;
            };
            if now > d.last + PATIENCE {
                self.left.insert((id, foe.id), now + LEFT_ALONE);
                d.foe = Some(-1);
                continue;
            }
            if is_animal(&foe.kind) {
                if server::attack_target(foe.id).is_some() {
                    d.wild = now;
                } else if now > d.wild + CALM && !server::online_players().iter().any(|p| can_fight(p) && p.location.dimension == foe.location.dimension && p.location.distance(&foe.location) < AWAY) {
                    // It has had enough, and may go.
                    d.foe = Some(-1);
                    continue;
                }
            }
            let _ = server::look_at(id, spot(&foe.location.offset(0.0, 1.0, 0.0)));
            let far = me.location.distance(&foe.location);
            let shoots = d.does.shoots && SHOT.contains(&far) && sees(id, &me.location, &foe, true);
            if shoots {
                server::stop_walking(id);
                d.came = (me.location, now);
            } else if far > REACH * 0.8 && (beat + id as u64).is_multiple_of(5) {
                if far < REACH || flat(&me.location, &d.came.0) > 0.4 {
                    d.came = (me.location, now);
                } else if now > d.came.1 + HELD {
                    let way = (foe.location.x - me.location.x, foe.location.z - me.location.z);
                    let on = me.location.offset(way.0 / far * 1.5, 0.0, way.1 / far * 1.5);
                    if let Some(l) = footing(&on, 3) {
                        server::teleport(id, Location { yaw: me.location.yaw, pitch: 0.0, ..l });
                    }
                    d.came = (me.location, now);
                }
                let _ = server::walk_to(id, spot(&foe.location), 1.3);
            }
            if now < d.next || !shoots && (far > REACH || !sees(id, &me.location, &foe, false)) {
                continue;
            }
            let leave = is_left(&foe, fights.is_ours(foe.id));
            let hurts = blow(d.does.damage, like(&foe.kind) == "minecraft:creeper", foe.health, foe.max_health, leave);
            d.next = now + if shoots { 30 } else { 16 };
            let _ = server::swing_arm(id, Hand::MainHand);
            if shoots {
                let to = foe.location;
                // An arrow drops a little on its way.
                let way = Vec3::new(to.x - me.location.x, to.y + 1.1 + far * far * 0.0045 - me.location.y - 1.6, to.z - me.location.z);
                // What an arrow does is its damage times its speed.
                let arrow = Shot::new("minecraft:arrow", 2.4).towards(way).spread(0.4).damage(hurts / 2.4).no_pickup();
                if server::shoot(id, &arrow).is_ok() {
                    d.last = now;
                    sound("minecraft:entity.arrow.shoot", me.location, 1.0, 0.9);
                }
            } else {
                // What nothing can hurt they give up after a while.
                if server::damage(foe.id, hurts, Some(id)) {
                    d.last = now;
                }
                sound("minecraft:entity.player.attack.strong", me.location, 0.8, 0.95);
            }
            // It turns on whoever hit it, and lets go of the player.
            if like(&foe.kind) != "minecraft:creeper" {
                let _ = server::set_attack_target(foe.id, Some(id));
            }
        }
        for id in done {
            self.on.remove(&id);
        }
    }
}

fn spot(l: &Location) -> Vec3 {
    Vec3::new(l.x, l.y, l.z)
}

/// Whether they leave the end of it to the players: of what the story sends, and of anything
/// strong but an animal, which nobody has to win against.
fn is_left(e: &Entity, ours: bool) -> bool {
    ours || e.max_health > STRONG && !is_animal(&e.kind)
}

/// Whether there is something for them to do about it.
fn wanted(e: &Entity, fights: &Fights) -> bool {
    let ours = fights.stand_of(e.id);
    // The drill is for whoever is being drilled.
    if ours == Some("drill") {
        return false;
    }
    if is_left(e, ours.is_some()) && e.health <= e.max_health * 0.26 {
        return false;
    }
    // One in a boat or a cart was put there by somebody.
    if server::vehicle(e.id).and_then(server::get_entity).is_some_and(|v| v.kind.contains("boat") || v.kind.contains("raft") || v.kind.contains("minecart")) {
        return false;
    }
    // One that is being healed.
    !(short(&e.kind) == "zombie_villager" && server::entity_data(e.id).is_some_and(|d| d.contains("ConversionTime:") && !d.contains("ConversionTime:-1")))
}

/// Whether no wall is between somebody and what they are after, and for a shot nobody else.
fn sees(id: i32, from: &Location, foe: &Entity, clear: bool) -> bool {
    let eye = from.offset(0.0, 1.6, 0.0);
    let to = foe.location.offset(0.0, 0.8, 0.0);
    let way = Vec3::new(to.x - eye.x, to.y - eye.y, to.z - eye.z);
    match server::raycast(eye, way, eye.distance(&to) + 1.0, if clear { RayStops::BLOCKS | RayStops::ENTITIES } else { RayStops::BLOCKS }, Some(id)) {
        Some(RayHit { target: RayTarget::Entity(e), .. }) => e.id == foe.id,
        Some(hit) => hit.distance >= eye.distance(&to) - 0.6,
        None => true,
    }
}

/// Somebody takes up arms, or a tool, and can walk.
pub fn rouse(id: i32, with: &str) {
    if let Some(mut npc) = server::get_npc(id) {
        npc.immovable = false;
        npc.watches = 0.0;
        let _ = server::set_npc(id, &npc);
    }
    let _ = server::set_equipment(id, EquipmentSlot::MainHand, Some(&ItemStack::new(with, 1)), Some(0.0));
}

/// And puts them away again.
pub fn rest(id: i32, person: &str) {
    server::stop_walking(id);
    if let Some(mut npc) = server::get_npc(id) {
        npc.immovable = true;
        npc.watches = crate::people::WATCHES;
        let _ = server::set_npc(id, &npc);
    }
    let held = dress(person).into_iter().find(|(slot, _)| *slot == EquipmentSlot::MainHand).map(|(_, item)| ItemStack::new(item, 1));
    let _ = server::set_equipment(id, EquipmentSlot::MainHand, held.as_ref(), Some(0.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemies_are_told_from_the_rest() {
        assert!(is_foe("minecraft:zombie", false, || false));
        assert!(!is_foe("minecraft:zombie", true, || false), "somebody's pet");
        assert!(is_foe("minecraft:zombie", true, || true));
        assert!(!is_foe("minecraft:enderman", false, || false));
        assert!(is_foe("minecraft:enderman", false, || true));
        assert!(is_foe("minecraft:frostbite", false, || false));
        for other in ["minecraft:goat", "minecraft:warden", "mobwright:frostking", "someone:new"] {
            assert!(is_foe(other, false, || true), "{other} attacks");
            assert!(!is_foe(other, false, || false), "{other} is quiet");
        }
        for friend in ["minecraft:iron_golem", "townsfolk:grd_plains"] {
            assert!(!is_foe(friend, false, || true), "{friend}");
        }
        for animal in ["minecraft:wolf", "minecraft:polar_bear", "wilderkin:boar"] {
            assert!(is_foe(animal, false, || true), "{animal} attacks");
            assert!(!is_foe(animal, false, || false), "{animal} is quiet");
        }
        assert!(is_foe("saga:hushed", false, || true));
        assert!(!is_foe("saga:hushed", false, || false));
    }

    #[test]
    fn the_last_blow_is_the_players() {
        assert_eq!(blow(6.0, false, 20.0, 20.0, false), 6.0);
        assert_eq!(blow(6.0, true, 20.0, 20.0, false), 12.0);
        assert_eq!(blow(6.0, false, 8.0, 20.0, true), 3.0);
        assert_eq!(blow(6.0, false, 4.0, 20.0, true), 0.0);
    }
}
