//! Loading, aiming and firing the guns that stand on the ground, and those aboard a ship.
//!
//! A gun nobody has turned is one block. One that is turned is drawn as two models, its carriage and its barrel, and its
//! block shows only a speck (`bare`). The models are not saved: they are put up again when the block comes into play.

use crate::advancements;
use crate::arms::thing;
use crate::battery::{Flyer, Spare, Volley, Who, plus};
use crate::ordnance::{Held, Piece, along, between, piece, rest_yaw};
use crate::own;
use crate::plugin::{Due, Powderkeg, hear_clicks};
use flint_plugin::prelude::*;

/// So far from it one still has hold of a gun.
const REACH: f64 = 5.0;

/// A gun that is drawn as models.
pub struct Stand {
    pub piece: &'static Piece,
    pub yaw: f32,
    pub up: f32,
    /// Where it points when nobody has turned it.
    pub rest: f32,
    pub carriage: i32,
    pub barrel: i32,
    /// Still on its way back from a shot.
    pub rolls: u64,
    /// In how many ticks its models get to where they are moved.
    pub glides: u32,
}

/// Who aims a gun.
pub struct Crew {
    pub pos: BlockPos,
    pub since: u64,
}

/// What a click with something in hand does to a gun.
pub enum Deed {
    Nothing,
    Loaded,
    Fire,
    /// Take hold of it.
    Aim,
}

fn holds(p: &Player, id: &str) -> u32 {
    server::inventory(p.id).iter().flatten().filter(|i| i.id == id).map(|i| i.count as u32).sum()
}

fn named(load: &str) -> &'static str {
    thing(&format!("{}:{load}", crate::ID)).map_or("something", |t| t.name)
}

impl Stand {
    fn at(&self, pos: BlockPos) -> (Location, Location) {
        let c = pos.center();
        (c, c.offset(0.0, self.piece.high, 0.0))
    }

    fn pose(&self) {
        let under = if self.piece.whole { self.yaw } else { self.rest };
        let _ = server::pose_model(self.carriage, ModelPose::new(0.0, under));
        let _ = server::pose_model(self.barrel, ModelPose::new(self.up, self.yaw));
    }

    /// Moves it back from where it stands, in so many ticks.
    fn shoved(&mut self, pos: BlockPos, by: f64, ticks: u32) {
        let back = along(self.yaw, 0.0);
        let (c, b) = self.at(pos);
        for (id, at) in [(self.carriage, c), (self.barrel, b)] {
            // A swivel gun's fork stays where it is.
            if id == self.carriage && !self.piece.whole {
                continue;
            }
            if self.glides != ticks {
                let _ = server::merge_entity_data(id, &format!("{{teleport_duration:{ticks}}}"));
            }
            server::teleport(id, plus(at, back, -by));
        }
        self.glides = ticks;
    }

    fn at_rest(&self) -> bool {
        between(self.rest, self.yaw).abs() < 0.6 && (self.up - self.piece.rest).abs() < 0.6
    }

    fn remove(&self) {
        server::remove_entity(self.carriage);
        server::remove_entity(self.barrel);
    }
}

impl Powderkeg {
    /// What somebody does to a gun with what they hold. (`held` changes; the caller keeps it.)
    pub fn serves(&mut self, p: &Player, pc: &'static Piece, held: &mut Held, at: Location) -> Deed {
        let item = p.held_item.as_ref();
        let id = item.map_or("", |i| i.id.as_str());
        if matches!(id, "powderkeg:linstock" | "minecraft:flint_and_steel") {
            return Deed::Fire;
        }
        let Some(load) = own(id).filter(|n| thing(id).is_some() && *n != "linstock") else { return Deed::Aim };
        let say = |t: &str| p.send_action_bar(t);
        if !pc.takes.contains(&load) {
            say(&format!("§7A {} takes {}.", pc.name.to_lowercase(), list(pc.takes)));
        } else if held.n >= pc.holds || held.load.as_deref().is_some_and(|l| l != load) {
            say(&format!("§7There is {} in it already.", held.load.as_deref().map_or("something", named).to_lowercase()));
        } else if held.too_hot(self.now) {
            say("§7It is still too hot.");
        } else if p.game_mode != GameMode::Creative && holds(p, "minecraft:gunpowder") < pc.powder {
            say(&format!("§7It needs {} gunpowder too.", pc.powder));
        } else {
            // A rack is filled with one click.
            let n = if p.sneaking { 1 } else { (pc.holds - held.n).min(item.map_or(1, |i| i.count)) };
            if p.game_mode != GameMode::Creative {
                server::take_item(p.id, id, n as u32);
                server::take_item(p.id, "minecraft:gunpowder", pc.powder);
            }
            held.load = Some(load.to_string());
            held.n += n;
            held.by = Some(p.uuid.clone());
            server::play_sound("powderkeg:load_big", at, 1.0, if pc.powder > 1 { 0.9 } else { 1.2 }, None);
            say(&if pc.holds > 1 { format!("§6{} of {} rockets", held.n, pc.holds) } else { format!("§6Loaded: {}", named(load)) });
            return Deed::Loaded;
        }
        Deed::Nothing
    }

    /// Fires what is in a gun, if anything. `pivot` is what its barrel turns about.
    pub fn discharges(&mut self, pc: &'static Piece, held: &mut Held, pivot: Location, aim: (f32, f32), by: Option<Who>, spare: Spare) -> bool {
        let Some(load) = held.load.take() else {
            server::play_sound("powderkeg:dry", pivot, 1.0, 0.7, None);
            return false;
        };
        let n = std::mem::take(&mut held.n);
        held.hot = self.now + pc.cools;
        let gunner = by.as_ref().and_then(|w| server::get_player(w.id));
        if load == "rocket" {
            for i in 0..n {
                self.due.push((self.now + 1 + i as u64 * 4, Due::Rocket { pivot, aim, by: by.clone(), spare: spare.clone(), i }));
            }
            held.hot += n as u64 * 4;
            if let Some(p) = gunner.filter(|_| n == pc.holds) {
                advancements::give(&p, "rack");
            }
            self.wake();
            return true;
        }
        let dir = along(aim.0, aim.1);
        let muzzle = plus(pivot, dir, pc.muzzle);
        server::play_sound(&format!("powderkeg:{}", pc.sound), muzzle, 1.0, 0.94 + self.rng.unit() as f32 * 0.12, None);
        self.muzzle(muzzle, dir, pc.smoke, true);
        self.shakes(&muzzle, 9.0, if pc.cools > 30 { 0.7 } else { 0.35 });
        match load.as_str() {
            "grape_shot" | "scatter_cartridge" => {
                let (bullets, damage, range) = if load == "grape_shot" { (18, 6.0, 52.0) } else { (10, 4.5, 36.0) };
                let damage = damage * spare.crew.unwrap_or(1.0);
                let v = Volley { bullets, damage, strays: 6.5, fan: 0.0, range, push: 1.0, through: 2, fire: false };
                self.volley(muzzle, dir, &v, by.as_ref(), &spare, None);
            }
            _ => {
                let what = thing(&format!("{}:{load}", crate::ID)).map_or("round_shot", |t| t.id);
                let v = Vec3::new(dir.x * pc.speed, dir.y * pc.speed, dir.z * pc.speed);
                let mut f = Flyer::new(what, muzzle, v, by.clone(), spare);
                f.bursts |= what == "grenade";
                self.fling(f);
            }
        }
        if let Some(p) = gunner {
            advancements::give(&p, "cannon");
        }
        true
    }

    pub fn rocket_leaves(&mut self, pivot: Location, aim: (f32, f32), by: Option<Who>, spare: Spare, i: u8) {
        let dir = along(aim.0, aim.1);
        let side = along(aim.0 + 90.0, 0.0);
        // Out of one of its nine boxes.
        let at = plus(plus(pivot, dir, 0.75), side, (i % 3) as f64 * 0.2 - 0.2).offset(0.0, 0.18 - (i / 3) as f64 * 0.17, 0.0);
        let d = along(aim.0 + ((self.rng.unit() - 0.5) * 5.0) as f32, aim.1 + ((self.rng.unit() - 0.5) * 4.0) as f32);
        server::play_sound("powderkeg:rocket", at, 1.0, 0.9 + self.rng.unit() as f32 * 0.25, None);
        self.muzzle(plus(at, dir, -1.4), Vec3::new(-dir.x, -dir.y, -dir.z), 3, false);
        self.fling(Flyer::new("rocket", at, Vec3::new(d.x * 0.6, d.y * 0.6, d.z * 0.6), by, spare));
    }

    // ---------- on the ground ----------

    /// Somebody clicks on a gun.
    pub fn works(&mut self, p: &Player, pos: BlockPos, block: &str, pc: &'static Piece) {
        if let Some(c) = self.crews.get(&p.id).filter(|c| c.pos == pos) {
            // (Held down, the button says so again and again.)
            if c.since + 10 > self.now {
                return;
            }
        }
        let mut held = Held::read(DataHolder::Block(pos));
        match self.serves(p, pc, &mut held, pos.center()) {
            Deed::Nothing => {}
            Deed::Loaded => held.write(DataHolder::Block(pos)),
            Deed::Fire => _ = self.shoots(pos, Some(Who::of(p))),
            Deed::Aim if self.crews.get(&p.id).is_some_and(|c| c.pos == pos) => _ = self.shoots(pos, Some(Who::of(p))),
            Deed::Aim => self.takes_hold(p, pos, block, pc),
        }
    }

    fn takes_hold(&mut self, p: &Player, pos: BlockPos, block: &str, pc: &'static Piece) {
        if self.crews.values().any(|c| c.pos == pos) {
            p.send_action_bar("§7Somebody else has hold of it.");
            return;
        }
        self.lets_go(p.id);
        if !self.stands_up(pos, block, pc) {
            return;
        }
        self.crews.insert(p.id, Crew { pos, since: self.now });
        self.listens();
        p.send_action_bar("§6Look where to aim. §eUse or hit §6fires, §esneak §6lets go.");
        server::play_sound("minecraft:block.wood.place", pos.center(), 0.7, 0.6, None);
        self.wake();
    }

    /// Hears of blows only while somebody aims: they are the trigger.
    pub fn listens(&mut self) {
        let hears = !self.crews.is_empty();
        if hears != self.hears {
            self.hears = hears;
            for e in ["on_swing", "on_block_hit"] {
                let _ = server::hear(e, hears);
            }
        }
    }

    /// Draws a gun as two models. Whether it is now.
    pub fn stands_up(&mut self, pos: BlockPos, block: &str, pc: &'static Piece) -> bool {
        if self.stands.contains_key(&pos) {
            return true;
        }
        let rest = rest_yaw(block);
        let (yaw, up) = Held::read(DataHolder::Block(pos)).aim.unwrap_or((rest, pc.rest));
        let c = pos.center();
        let put = |part: &str, at: Location, pose: ModelPose| {
            let id = server::spawn_model(&format!("powderkeg:{}_{part}", pc.model), at, pose)?;
            let _ = server::set_saved(id, false);
            let _ = server::merge_entity_data(id, "{teleport_duration:2,view_range:2f}");
            Ok::<i32, String>(id)
        };
        let carriage = put("carriage", c, ModelPose::new(0.0, if pc.whole { yaw } else { rest }));
        let barrel = put("barrel", c.offset(0.0, pc.high, 0.0), ModelPose::new(up, yaw));
        match (carriage, barrel) {
            (Ok(carriage), Ok(barrel)) => {
                self.stands.insert(pos, Stand { piece: pc, yaw, up, rest, carriage, barrel, rolls: 0, glides: 2 });
                // (The models are there before the block goes, so that nothing blinks.)
                if block_property(block, "bare") != Some("true") {
                    self.due.push((self.now + 2, Due::Bare(pos)));
                    self.wake();
                }
                true
            }
            (a, b) => {
                [a, b].into_iter().for_each(|r| match r {
                    Ok(id) => _ = server::remove_entity(id),
                    Err(e) => flint_plugin::warn!("a gun cannot be turned: {e}"),
                });
                false
            }
        }
    }

    /// A gun that points where it did when it was put down is a block again.
    pub fn lies_down(&mut self, pos: BlockPos) {
        if self.crews.values().any(|c| c.pos == pos) || self.stands.get(&pos).is_none_or(|s| !s.at_rest() || s.rolls > self.now) {
            return;
        }
        if let Some(s) = self.stands.remove(&pos) {
            let _ = server::set_block_property(pos, "bare", "false");
            self.due.push((self.now + 2, Due::Gone([s.carriage, s.barrel])));
            self.wake();
        }
    }

    pub fn lets_go(&mut self, player: i32) {
        let Some(c) = self.crews.remove(&player) else { return };
        self.listens();
        if let Some(s) = self.stands.get(&c.pos) {
            let holder = DataHolder::Block(c.pos);
            let mut held = Held::read(holder);
            held.aim = (!s.at_rest()).then_some((s.yaw, s.up));
            held.write(holder);
        }
        if let Some(p) = server::get_player(player) {
            p.send_action_bar("");
        }
        self.lies_down(c.pos);
    }

    /// Fires a gun on the ground: whoever has hold of it, a light, redstone.
    pub fn shoots(&mut self, pos: BlockPos, by: Option<Who>) -> bool {
        let block = server::get_block(pos);
        let Some(pc) = piece(&block) else { return false };
        let holder = DataHolder::Block(pos);
        let mut held = Held::read(holder);
        let aim = match self.stands.get(&pos) {
            Some(s) => (s.yaw, s.up),
            None => held.aim.unwrap_or((rest_yaw(&block), pc.rest)),
        };
        // Where nobody is near to be blamed, it was whoever loaded it.
        let by = by.or_else(|| {
            let uuid = held.by.clone()?;
            Some(Who { id: server::online_players().iter().find(|p| p.uuid == uuid)?.id, uuid })
        });
        let empty = held.load.is_none();
        if empty && let Some(p) = by.as_ref().and_then(|w| server::get_player(w.id)) {
            p.send_action_bar(&format!("§7It is empty. It takes {}{}.", list(pc.takes), if pc.powder > 0 { format!(", and {} gunpowder", pc.powder) } else { String::new() }));
        }
        let spare = Spare { entities: by.iter().map(|w| w.id).collect(), hull: None, crew: None };
        let pivot = pos.center().offset(0.0, pc.high, 0.0);
        if !self.discharges(pc, &mut held, pivot, aim, by, spare) {
            return false;
        }
        held.write(holder);
        if self.stands_up(pos, &block, pc)
            && let Some(s) = self.stands.get_mut(&pos)
        {
            s.rolls = self.now + 22;
            let by = if pc.id == "rocket_rack" { 0.08 } else if pc.id == "mortar" { 0.12 } else { 0.42 };
            s.shoved(pos, by, 2);
            self.due.push((self.now + 5, Due::Rolls(pos)));
            self.due.push((self.now + 24, Due::Rests(pos)));
        }
        true
    }

    pub fn rolls_back(&mut self, pos: BlockPos) {
        if let Some(s) = self.stands.get_mut(&pos) {
            s.shoved(pos, 0.0, 14);
        }
    }

    /// Those who aim turn their guns.
    pub fn aims(&mut self) {
        let ids: Vec<i32> = self.crews.keys().copied().collect();
        for id in ids {
            let Some(pos) = self.crews.get(&id).map(|c| (c.pos, c.since)) else { continue };
            let (pos, since) = pos;
            let p = server::get_player(id).filter(|p| !p.sneaking && p.health > 0.0 && p.location.distance(&pos.center()) < REACH);
            let (Some(p), Some(s)) = (p, self.stands.get_mut(&pos)) else {
                self.lets_go(id);
                continue;
            };
            let eyes = p.eyes();
            let way = between(s.yaw, eyes.yaw).clamp(-s.piece.turns, s.piece.turns);
            let rise = (s.piece.raised(eyes.pitch) - s.up).clamp(-s.piece.turns, s.piece.turns);
            if way.abs() > 0.15 || rise.abs() > 0.15 {
                s.yaw = (s.yaw + way).rem_euclid(360.0);
                s.up += rise;
                s.pose();
                if self.now.is_multiple_of(9) && s.piece.whole {
                    server::play_sound("minecraft:block.wood.step", pos.center(), 0.5, 0.5, None);
                }
            }
            if self.now.is_multiple_of(5) && self.now > since + 50 {
                let held = Held::read(DataHolder::Block(pos));
                let text = match &held.load {
                    _ if held.too_hot(self.now) && held.load.is_none() => format!("§6{:.0}° §8| §7too hot to load", s.up),
                    None => format!("§6{:.0}° §8| §7empty: use {} on it", s.up, list(s.piece.takes)),
                    Some(l) if l.contains("grape") || l.contains("scatter") => format!("§6{:.0}° §8| §e{} §8| §7best up close", s.up, named(l)),
                    Some(l) => format!("§6{:.0}° §8| §e{} §8| §7lands about {:.0} blocks away", s.up, named(l), s.piece.reaches(s.up, l)),
                };
                p.send_action_bar(&text);
            }
        }
    }

    /// The trigger of whoever has hold of a gun. Whether they had.
    pub fn trigger(&mut self, p: &Player) -> bool {
        let Some(c) = self.crews.get(&p.id) else { return false };
        // (A gun in hand is not the one they mean, but they mean to shoot.)
        if c.since + 8 <= self.now {
            let pos = c.pos;
            self.shoots(pos, Some(Who::of(p)));
        }
        true
    }

    /// Blocks of ours came into play, or left it.
    pub fn followed(&mut self, all: Vec<FollowedBlock>) {
        let any = !self.guns.is_empty();
        for b in all {
            match b.news {
                BlockNews::Here => {
                    self.guns.insert(b.pos);
                    if let Some(pc) = piece(&b.block).filter(|_| block_property(&b.block, "bare") == Some("true")) {
                        self.stands_up(b.pos, &b.block, pc);
                    }
                }
                BlockNews::Turned => {}
                BlockNews::Gone | BlockNews::Away => {
                    self.guns.remove(&b.pos);
                    if let Some(s) = self.stands.remove(&b.pos) {
                        s.remove();
                    }
                    if let Some(id) = self.crews.iter().find(|c| c.1.pos == b.pos).map(|c| *c.0) {
                        self.crews.remove(&id);
                        self.listens();
                    }
                    if matches!(b.news, BlockNews::Gone) && block_property(&b.block, "bare") == Some("true") {
                        dressed();
                    }
                }
            }
        }
        if any == self.guns.is_empty()
            && let Err(e) = hear_clicks(!any)
        {
            flint_plugin::warn!("the guns may not hear who clicks on them: {e}");
        }
    }

    // ---------- aboard ----------

    /// Fires or loads a gun aboard a ship. It points where the player looks, as far as it can.
    #[allow(clippy::too_many_arguments)]
    fn aboard(&mut self, p: &Player, pc: &'static Piece, held: &mut Held, pivot: Location, rest: f32, spare: Spare) -> bool {
        match self.serves(p, pc, held, pivot) {
            Deed::Nothing => return false,
            Deed::Loaded => return true,
            Deed::Fire | Deed::Aim => {}
        }
        if held.load.is_none() {
            p.send_action_bar(&format!("§7It is empty. It takes {}.", list(pc.takes)));
            return false;
        }
        let eyes = p.eyes();
        let wide = if pc.whole { 18.0 } else { 75.0 };
        let aim = (rest + between(rest, eyes.yaw).clamp(-wide, wide), pc.raised(eyes.pitch));
        if self.discharges(pc, held, pivot, aim, Some(Who::of(p)), spare) {
            advancements::give(p, "ship");
        }
        true
    }

    /// A click on a gun of a ship that is a moving structure.
    pub fn on_ship(&mut self, p: &Player, at: StructurePos, block: &str, pc: &'static Piece) {
        let Some(s) = server::get_structure(at.structure) else { return };
        let Some(m) = server::structure_point(at.structure, Vec3::new(at.x as f64, at.y as f64 + pc.high, at.z as f64)) else { return };
        let pivot = Location::in_dimension(s.at.dimension, m.x, m.y, m.z);
        let way = s.turn.apply(along(rest_yaw(block), 0.0));
        let rest = Location::new(0.0, 0.0, 0.0).facing(way).yaw;
        let mut entities = vec![p.id];
        entities.extend(server::structure_standing(at.structure).into_iter().filter(|e| *e != p.id));
        let holder = DataHolder::Structure(at);
        let mut held = Held::read(holder);
        if self.aboard(p, pc, &mut held, pivot, rest, Spare { entities, hull: Some(at.structure), crew: None }) {
            held.write(holder);
        }
    }

    /// The same for a plugin whose ships are no structures (Skywright), which tells where the gun is and what its block
    /// holds. The answer is what it holds from now on, or nothing where that is the same.
    pub fn on_airship(&mut self, details: &str) -> Result<String, String> {
        #[derive(serde::Deserialize)]
        struct Click {
            player: i32,
            block: String,
            at: [f64; 3],
            /// Where the front of the block looks now, x and z.
            front: [f64; 2],
            #[serde(default)]
            crew: Vec<i32>,
            #[serde(default)]
            data: Option<String>,
        }
        let c: Click = serde_json::from_str(details).map_err(|e| e.to_string())?;
        let (p, pc) = (server::get_player(c.player).ok_or("nobody has that number")?, piece(&c.block).ok_or("that is no gun")?);
        let pivot = Location::in_dimension(p.location.dimension, c.at[0], c.at[1] + pc.high, c.at[2]);
        let rest = Location::new(0.0, 0.0, 0.0).facing(Vec3::new(-c.front[0], 0.0, -c.front[1])).yaw;
        let mut held = c.data.as_deref().map(Held::within).unwrap_or_default();
        let entities = std::iter::once(p.id).chain(c.crew.into_iter().filter(|e| *e != p.id)).collect();
        if self.aboard(&p, pc, &mut held, pivot, rest, Spare { entities, hull: None, crew: None }) {
            // (Which way it pointed on land says nothing once the ship has turned.)
            held.aim = None;
            return Ok(held.packed());
        }
        Ok(String::new())
    }
}

/// What the crew of a ship of another plugin does with a gun (the questions `shoot` and `fire`).
#[derive(serde::Deserialize)]
struct Order {
    /// Who fires, by entity id.
    by: i32,
    /// What it is fired at, and how fast that moves, in blocks a tick.
    at: [f64; 3],
    #[serde(default)]
    moves: [f64; 3],
    /// Whom and whose ship it must not hit.
    #[serde(default)]
    spare: Vec<i32>,
    #[serde(default)]
    ship: Option<i32>,
    /// How strong it is, against a player's shot, and how many degrees it may stray.
    #[serde(default = "whole")]
    might: f32,
    #[serde(default)]
    strays: f64,
    /// A hand gun by its name.
    #[serde(default)]
    gun: String,
    /// A gun aboard `ship`: its place, and what is in it.
    #[serde(default)]
    cell: [i32; 3],
    #[serde(default)]
    load: String,
}

fn whole() -> f32 {
    1.0
}

impl Powderkeg {
    /// `shoot`: a mob fires a hand gun. The answer is how many it hit.
    pub fn mob_shoots(&mut self, details: &str) -> Result<String, String> {
        let o: Order = serde_json::from_str(details).map_err(|e| e.to_string())?;
        let e = server::get_entity(o.by).ok_or("nobody has that number")?;
        let (g, _) = crate::arms::gun(&format!("{}:{}", crate::ID, o.gun)).filter(|g| g.0.bullets > 0 && g.0.damage > 0.0).ok_or("that is no gun for this")?;
        let eyes = server::eye_location(o.by).ok_or("they have no eyes")?;
        let look = eyes.facing(Vec3::new(o.at[0], o.at[1], o.at[2]));
        let dir = look.direction();
        let side = Location { yaw: look.yaw + 90.0, pitch: 0.0, ..look }.direction();
        let muzzle = plus(plus(eyes, dir, 0.7 + 0.35 * g.size as f64), side, 0.3).offset(0.0, -0.3, 0.0);
        server::play_sound(&format!("powderkeg:{}", g.sound), muzzle, 1.0, 0.94 + self.rng.unit() as f32 * 0.12, None);
        self.muzzle(muzzle, dir, g.smoke, false);
        let v = Volley { bullets: g.bullets, damage: g.damage * o.might, strays: g.aimed + o.strays, fan: g.fan, range: g.range, push: g.push, through: 1, fire: false };
        let spare = Spare { entities: std::iter::once(o.by).chain(o.spare).collect(), hull: o.ship, crew: Some(o.might) };
        let by = Who { id: o.by, uuid: e.uuid };
        Ok(self.volley(eyes, dir, &v, Some(&by), &spare, Some(g)).0.to_string())
    }

    /// `fire`: a mob fires a gun of its ship. The answer is how many ticks the shot flies. Refused, with nothing fired,
    /// where the gun cannot point there (`side`) or not shoot so far (`far`).
    pub fn mob_fires(&mut self, details: &str) -> Result<String, String> {
        let o: Order = serde_json::from_str(details).map_err(|e| e.to_string())?;
        let ship = o.ship.ok_or("no ship is named")?;
        let s = server::get_structure(ship).ok_or("that ship is not there")?;
        let [x, y, z] = o.cell;
        let block = StructurePos::new(ship, x, y, z).block().ok_or("nothing is there")?;
        let pc = piece(&block).ok_or("that is no gun")?;
        let load = if pc.takes.contains(&o.load.as_str()) { o.load.clone() } else { pc.takes[0].to_string() };
        let m = server::structure_point(ship, Vec3::new(x as f64, y as f64 + pc.high, z as f64)).ok_or("that ship is not there")?;
        let pivot = Location::in_dimension(s.at.dimension, m.x, m.y, m.z);
        let rest = Location::new(0.0, 0.0, 0.0).facing(s.turn.apply(along(rest_yaw(&block), 0.0))).yaw;
        let bullets = matches!(load.as_str(), "grape_shot" | "scatter_cartridge");
        let (mut ticks, mut aim) = (0.0, (rest, 0.0));
        for _ in 0..3 {
            let to = Vec3::new(o.at[0] + o.moves[0] * ticks - pivot.x, o.at[1] + o.moves[1] * ticks - pivot.y, o.at[2] + o.moves[2] * ticks - pivot.z);
            let flat = to.x.hypot(to.z);
            aim.0 = Location::new(0.0, 0.0, 0.0).facing(Vec3::new(to.x, 0.0, to.z)).yaw;
            (aim.1, ticks) = if bullets { (to.y.atan2(flat).to_degrees() as f32, 0.0) } else { pc.lays(flat, to.y).ok_or("far")? };
        }
        let turned = between(rest, aim.0);
        if turned.abs() > (if pc.whole { 18.0 } else { 75.0 }) || aim.1 < pc.up.0 - 2.0 || aim.1 > pc.up.1 {
            return Err("side".into());
        }
        let mut off = || ((self.rng.unit() + self.rng.unit() - 1.0) * o.strays) as f32;
        let aim = (rest + turned + off(), aim.1 + off() * 0.5);
        let by = Who { id: o.by, uuid: server::get_entity(o.by).ok_or("nobody has that number")?.uuid };
        let spare = Spare { entities: std::iter::once(o.by).chain(o.spare).collect(), hull: Some(ship), crew: Some(o.might) };
        let mut held = Held { load: Some(load), n: 1, ..Held::default() };
        self.discharges(pc, &mut held, pivot, aim, Some(by), spare);
        Ok(format!("{ticks:.0}"))
    }
}

/// Guns that were turned before their ship cast off are blocks aboard, not specks.
fn dressed() {
    for id in server::structures() {
        for b in server::structure_blocks(id) {
            if piece(&b.block).is_some() && block_property(&b.block, "bare") == Some("true") {
                let _ = StructurePos::new(id, b.x, b.y, b.z).set_block(&b.block.replace("bare=true", "bare=false"));
            }
        }
    }
}

/// `round shot, grape shot or shell`
fn list(takes: &[&str]) -> String {
    let names: Vec<String> = takes.iter().map(|t| named(t).to_lowercase()).collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_gun_takes_reads_well() {
        assert_eq!(list(&["round_shot", "grape_shot", "shell"]), "round shot, grape shot or shell");
        assert_eq!(list(&["rocket"]), "war rocket");
    }
}
