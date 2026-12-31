//! What runs on the clock: stones going up and coming down, warp plates, portals and
//! memorials.

use crate::content::{MEMORIAL_MODEL, PORTAL_MODEL, Part};
use crate::plugin::Waystones;
use crate::store::{Access, Memorial, Pick, Point, Power, Spot, pos, spot, up};
use crate::travel::{Dest, Spotted, Via, landing, move_entity, passable, stays_put};
use flint_plugin::prelude::*;
use std::collections::BTreeSet;

/// A stone a player is putting up. It is finished a tick later, when nothing (another
/// plugin's protection, say) has stopped it.
pub struct Placing {
    pub player: Player,
    pub at: Spot,
    pub part: Part,
    pub front: u8,
    /// The stone the item was before it was picked up.
    pub before: Option<i64>,
}

/// A stone a player is taking down, and the half they hit.
pub struct Breaking {
    pub player: Player,
    pub point: i64,
    pub hit: Spot,
}

/// Takes away the models that float at a place.
pub fn clear_models(at: Location) {
    for e in server::entities_near(at, 0.3) {
        if e.kind == "minecraft:item_display" {
            server::remove_entity(e.id);
        }
    }
}

/// With more plates and portals than this it is cheaper to look at every player there is than
/// around each of them.
const FEW: usize = 8;

/// The middle of the room above a plate, where one stands on it.
fn above(plate: &Point) -> Location {
    pos(up(plate.at, 1)).center().offset(0.0, -0.3, 0.0)
}

fn crystal_place(p: &Point) -> Location {
    pos(up(p.at, 2)).center()
}

impl Waystones {
    pub fn tick(&mut self) {
        self.tick += 1;
        self.listen_for_places(false);
        for p in std::mem::take(&mut self.placing) {
            self.finish_placing(p);
        }
        for b in std::mem::take(&mut self.breaking) {
            self.finish_breaking(b);
        }
        self.tick_charges();
        self.tick_landings();
        if self.tick % 2 == 0 {
            self.tick_players();
        }
        if self.config.plates_take_entities && self.tick % 10 == 0 {
            self.tick_entities();
        }
        if self.tick % 20 == 0 {
            self.close_old();
        }
    }

    fn finish_placing(&mut self, b: Placing) {
        if Part::parse(&server::get_block(pos(b.at))) != Some(b.part) {
            return;
        }
        if b.part.tall() {
            if let Err(e) = server::set_block(pos(up(b.at, 1)), &b.part.half(true).id()) {
                flint_plugin::warn!("no upper half for a stone: {e}");
            }
        }
        let p = &b.player;
        let again = b.before.filter(|id| self.store.points.get(id).is_some_and(|p| p.packed && p.part == b.part));
        let id = match again {
            Some(id) => {
                self.store.change(id, |s| {
                    (s.at, s.front, s.packed) = (b.at, b.front, false);
                    if s.owner.is_none() {
                        (s.owner, s.owner_name, s.natural) = (Some(p.uuid.clone()), p.name.clone(), false);
                    }
                });
                id
            }
            None => {
                let seed = crate::names::hash(&[self.seed, b.at.0 as i64, b.at.1 as i64, b.at.2 as i64, b.at.3 as i64, self.tick as i64]);
                let added = self.store.add(Point {
                    id: 0,
                    part: b.part,
                    at: b.at,
                    front: b.front,
                    name: self.store.free_name(seed),
                    owner: Some(p.uuid.clone()),
                    owner_name: p.name.clone(),
                    access: Access::Found,
                    natural: false,
                    packed: false,
                    mods: Vec::new(),
                    shards: Vec::new(),
                    pick: Pick::First,
                    power: Power::Ignore,
                });
                match added {
                    Ok(id) => id,
                    Err(e) => {
                        flint_plugin::error!("a stone could not be kept: {e}");
                        return;
                    }
                }
            }
        };
        self.mend(id);
        self.announce(id, false);
        if matches!(b.part, Part::Way { .. }) {
            let k = self.store.known(&p.uuid, id).unwrap_or_default();
            self.store.set_known(&p.uuid, id, k);
            crate::advancements::known(p, self.store.knows(&p.uuid));
            feats::give(p, "waystones:built");
        }
        let name = self.dest_name(&Dest::Point(id));
        if again.is_some() {
            p.send_message(&format!("§b{name}§7 has been placed again."));
        } else if b.part == Part::Plate {
            p.send_message(&format!("§7Warp plate §b{name}§7 created. Use a §5Dormant Shard§7 on it to attune it, then insert that shard into another warp plate."));
        } else {
            self.ask_name(p, id, true);
        }
        server::play_sound("minecraft:block.beacon.activate", pos(b.at).center(), 0.6, 1.4, None);
    }

    fn finish_breaking(&mut self, b: Breaking) {
        if Part::parse(&server::get_block(pos(b.hit))).is_some() {
            return;
        }
        let Some(p) = self.store.points.get(&b.point).cloned() else { return };
        self.clear_blocks(&p);
        self.plates_in_play.remove(&p.at);
        if b.player.game_mode == GameMode::Creative {
            self.announce(p.id, true);
            self.store.remove(p.id);
            return;
        }
        let stack = crate::data::put(ItemStack::new(&p.part.id(), 1), &[("ws_point", p.id)])
            .lore(&format!("§b{}", p.name))
            .lore("§8Retains its name and discovered players");
        if let Err(e) = server::drop_item(&stack, pos(p.at).center()) {
            flint_plugin::warn!("a stone did not drop: {e}");
        }
        self.announce(p.id, true);
        self.store.change(p.id, |p| p.packed = true);
    }

    /// Takes the blocks and the crystal of a stone out of the world.
    pub fn clear_blocks(&self, p: &Point) {
        for s in if p.part.tall() { vec![up(p.at, 1), p.at] } else { vec![p.at] } {
            if Part::parse(&server::get_block(pos(s))).is_some_and(|q| q.half(false) == p.part) {
                let _ = server::set_block(pos(s), "minecraft:air");
            }
        }
        if p.part.crystal().is_some() {
            clear_models(crystal_place(p));
        }
    }

    /// Forgets a stone whose blocks are gone, with what is left of it.
    pub fn forget_point(&mut self, id: i64) {
        let Some(p) = self.store.points.get(&id).cloned() else { return };
        self.clear_blocks(&p);
        self.announce(id, true);
        self.store.remove(id);
    }

    /// Makes a stone in a loaded chunk whole: its upper half and its crystal.
    pub fn mend(&mut self, id: i64) {
        let Some(p) = self.store.points.get(&id).cloned() else { return };
        if Part::parse(&server::get_block(pos(p.at))) != Some(p.part) {
            self.forget_point(id);
            return;
        }
        if p.part.tall() {
            let top = pos(up(p.at, 1));
            if passable(&server::get_block(top)) {
                let _ = server::set_block(top, &p.part.half(true).id());
            }
        }
        let Some(model) = p.part.crystal() else { return };
        let at = crystal_place(&p);
        let mut there = server::entities_near(at, 0.3).into_iter().filter(|e| e.kind == "minecraft:item_display");
        if there.next().is_some() {
            there.for_each(|e| {
                server::remove_entity(e.id);
            });
            return;
        }
        let put = server::spawn_model(&model, at, ModelPose::new(0.0, 0.0)).and_then(|id| server::spin_model(id, ModelAxis::Y, 2.0));
        if let Err(e) = put {
            flint_plugin::warn!("no crystal for {}: {e}", p.name);
        }
    }

    /// A chunk is back in play: its stones are looked over.
    pub fn chunk_back(&mut self, dim: u8, x: i32, z: i32) {
        for id in self.store.in_chunk(dim, x, z) {
            self.mend(id);
        }
        let left: Vec<Spot> = self.store.leftovers.iter().copied().filter(|s| s.0 == dim && s.1 >> 4 == x && s.3 >> 4 == z).collect();
        for s in left {
            clear_leftover_models(s);
            self.store.clear_leftover(s);
        }
    }

    /// A chunk was made only now: stones that are not in it were lost, with a world that was not
    /// saved in time or that is another one now. (One may be there: a village's, put up from the
    /// chunk beside it.)
    pub fn chunk_lost(&mut self, dim: u8, x: i32, z: i32) {
        for id in self.store.in_chunk(dim, x, z) {
            let p = &self.store.points[&id];
            if Part::parse(&server::get_block(pos(p.at))) != Some(p.part) {
                self.announce(id, true);
                self.store.remove(id);
            }
        }
    }

    /// Takes away a model now, or when its chunk is back.
    fn drop_model(&mut self, at: Location) {
        let s = spot(at.block());
        if server::is_loaded(pos(s)) && server::entities_near(at, 0.3).iter().any(|e| e.kind == "minecraft:item_display") {
            clear_models(at);
        } else {
            self.store.add_leftover(s);
        }
    }

    // ----- players on plates and in portals -----

    /// Flint tells of a warp plate.
    pub fn plate_news(&mut self, at: Spot, news: BlockNews) {
        match news {
            BlockNews::Here | BlockNews::Turned => self.plates_in_play.insert(at),
            BlockNews::Gone if self.store.at(at).is_some() => false,
            BlockNews::Gone | BlockNews::Away => self.plates_in_play.remove(&at),
        };
    }

    /// The plates something can stand on now: those in land that is not in play need no look.
    fn plates_to_look_at(&self) -> Vec<&Point> {
        let all = self.follows_too_many();
        self.store.plates.iter().filter_map(|id| self.store.points.get(id)).filter(|p| all || self.plates_in_play.contains(&p.at)).collect()
    }

    fn tick_players(&mut self) {
        for p in self.players_to_look_at() {
            if p.game_mode == GameMode::Spectator || p.health <= 0.0 {
                continue;
            }
            self.on_plate(&p);
            self.in_portal(&p);
        }
    }

    /// Whoever may be on a plate or in a portal, or was when last looked at. To be told of every
    /// player costs far more than to look around a few places.
    fn players_to_look_at(&self) -> Vec<Player> {
        let plates = self.plates_to_look_at();
        if plates.len() + self.store.portals.len() > FEW {
            return server::online_players();
        }
        let mut ids: BTreeSet<i32> = self.standing.keys().chain(self.stay.keys()).chain(self.passed.keys()).copied().collect();
        // (Both are a little more than `plate_under` and `in_portal` go by.)
        let plates = plates.into_iter().map(|p| (above(p).offset(0.0, -0.6, 0.0), 1.1));
        let portals = self.store.portals.iter().map(|q| (q.at.offset(0.0, -1.0, 0.0), 1.6));
        for (at, reach) in plates.chain(portals) {
            ids.extend(server::entities_near(at, reach).into_iter().filter(Entity::is_player).map(|e| e.id));
        }
        ids.into_iter().filter_map(server::get_player).collect()
    }

    fn plate_under(&self, l: &Location) -> Option<&Point> {
        let below = l.offset(0.0, -0.1, 0.0).block();
        self.store.by_spot.get(&spot(below)).and_then(|id| self.store.points.get(id)).filter(|p| p.part == Part::Plate)
    }

    fn on_plate(&mut self, p: &Player) {
        let Some(plate) = self.plate_under(&p.location).cloned() else {
            self.standing.remove(&p.id);
            self.stay.remove(&p.id);
            return;
        };
        // Whoever has just arrived on a plate steps off it before it works again.
        if self.stay.get(&p.id) == Some(&plate.id) || plate.shards.is_empty() {
            return;
        }
        let since = match self.standing.get(&p.id) {
            Some(&(id, n)) if id == plate.id => n + 2,
            _ => 2,
        };
        self.standing.insert(p.id, (plate.id, since));
        if since < self.config.plate_ticks {
            let _ = server::spawn_particle("minecraft:witch", pos(up(plate.at, 1)).center().offset(0.0, -0.3, 0.0), 3, Vec3::new(0.3, 0.2, 0.3), 0.0, None);
            return;
        }
        // It works once for each time one steps on it.
        self.stay.insert(p.id, plate.id);
        if !powered_right(&plate) {
            p.send_action_bar("§7This warp plate is disabled");
            return;
        }
        if plate.pick == Pick::Ask && plate.shards.len() > 1 {
            self.show_plate_choice(p, &plate);
            return;
        }
        if let Some(to) = self.next_shard(&plate) {
            self.depart(p, Dest::Point(to), Via::Plate(plate.at));
        }
    }

    /// Where a plate sends the next one who stands on it.
    fn next_shard(&mut self, plate: &Point) -> Option<i64> {
        let open: Vec<i64> = plate.shards.iter().copied().filter(|id| self.store.points.get(id).is_some_and(|p| !p.packed)).collect();
        if open.is_empty() {
            return None;
        }
        Some(match plate.pick {
            Pick::First | Pick::Ask => open[0],
            Pick::Turns => {
                let n = self.turns.entry(plate.id).or_insert(0);
                *n += 1;
                open[(*n - 1) % open.len()]
            }
            Pick::Random => open[crate::names::hash(&[self.seed, self.tick as i64, plate.id]) as usize % open.len()],
        })
    }

    /// Mobs and dropped items on plates near players.
    fn tick_entities(&mut self) {
        let plates = self.plates_to_look_at();
        if plates.is_empty() && self.waiting.is_empty() {
            return;
        }
        // Asked for when something is on a plate, or when there are too many to look at them all.
        let mut players = (plates.len() > FEW).then(server::online_players);
        let near = |players: &[Player], p: &Point| players.iter().any(|q| q.location.distance(&pos(p.at).center()) < 40.0);
        let plates: Vec<Point> = plates.into_iter().filter(|p| players.as_ref().is_none_or(|all| near(all, p))).cloned().collect();
        let mut seen = std::collections::HashSet::new();
        for plate in plates {
            for e in server::entities_near(above(&plate), 0.9) {
                if stays_put(&e.kind) || self.plate_under(&e.location).is_none_or(|p| p.id != plate.id) {
                    continue;
                }
                if !near(players.get_or_insert_with(server::online_players), &plate) {
                    break;
                }
                seen.insert(e.id);
                let since = match self.waiting.get(&e.id) {
                    // It came by this plate, or was sent already: it stays till it leaves.
                    Some(&(id, u32::MAX)) if id == plate.id => continue,
                    Some(&(id, n)) if id == plate.id => n + 10,
                    _ => 0,
                };
                self.waiting.insert(e.id, (plate.id, since));
                if since < self.config.plate_ticks || plate.shards.is_empty() || !powered_right(&plate) {
                    continue;
                }
                let Some(to) = self.next_shard(&plate) else { continue };
                let Some(dest) = self.store.points.get(&to).cloned() else { continue };
                if !self.config.cross_dimension && dest.at.0 != plate.at.0 || [dest.at.0, plate.at.0].iter().any(|d| self.config.blocked.contains(d)) {
                    continue;
                }
                let (Spotted::Safe(at) | Spotted::Unseen(at)) = landing(&dest) else { continue };
                if let Some(id) = move_entity(&e, at) {
                    seen.insert(id);
                    self.waiting.remove(&e.id);
                    self.waiting.insert(id, (dest.id, u32::MAX));
                    crate::travel::poof(e.location, None);
                }
            }
        }
        // Entities that left their plate; one just sent far away counts as there still.
        self.waiting.retain(|id, (_, n)| seen.contains(id) || *n == u32::MAX && server::get_entity(*id).is_some_and(|e| self.store.at(spot(e.location.offset(0.0, -0.1, 0.0).block())).is_some()));
    }

    // ----- portals -----

    /// Opens a portal in front of a player.
    pub fn open_portal(&mut self, p: &Player, to: i64) -> Result<(), String> {
        let dest = self.store.points.get(&to).cloned().ok_or("That stone is gone")?;
        if matches!(landing(&dest), Spotted::Gone) {
            self.forget_point(to);
            return Err(format!("{} is no longer there", dest.name));
        }
        let (sin, cos) = (p.location.yaw as f64).to_radians().sin_cos();
        let mut at = None;
        for far in [2.5, 1.8] {
            let l = p.location.offset(-sin * far, 0.0, cos * far);
            let s = spot(l.block());
            if (0..2).all(|n| passable(&server::get_block(pos(up(s, n))))) {
                at = Some(Location { y: l.y + 1.1, pitch: 0.0, ..l });
                break;
            }
        }
        let at = at.ok_or("There is no room for a portal in front of you")?;
        server::spawn_model(PORTAL_MODEL, at, ModelPose::new(0.0, p.location.yaw.rem_euclid(360.0)))?;
        let until = server::game_time() as i64 + self.config.portal_seconds as i64 * 20;
        self.store.add_portal(at, to, until)?;
        feats::give(p, "waystones:portal");
        server::play_sound("minecraft:block.end_portal.spawn", at, 0.4, 1.6, None);
        p.send_message(&format!("§dA portal to §b{}§d is open for {} seconds.", dest.name, self.config.portal_seconds));
        Ok(())
    }

    fn in_portal(&mut self, p: &Player) {
        let middle = p.location.offset(0.0, 1.0, 0.0);
        let hit = self.store.portals.iter().find(|q| {
            let (dx, dy, dz) = (middle.x - q.at.x, middle.y - q.at.y, middle.z - q.at.z);
            p.location.dimension == q.at.dimension && dx * dx + dz * dz < 0.64 && dy.abs() < 1.3
        });
        let Some(q) = hit else {
            self.passed.remove(&p.id);
            return;
        };
        // Once for each time one walks in (a trip that was refused is not tried again
        // until they step out).
        let (id, to) = (q.id, q.to);
        if self.passed.insert(p.id, id) != Some(id) {
            self.depart(p, Dest::Point(to), Via::Portal);
        }
    }

    /// Closes portals and memorials whose time is up; open portals shimmer.
    fn close_old(&mut self) {
        let now = server::game_time() as i64;
        let old: Vec<(i64, Location)> = self.store.portals.iter().filter(|p| p.until <= now || !self.store.points.contains_key(&p.to)).map(|p| (p.id, p.at)).collect();
        for (id, at) in old {
            self.store.remove_portal(id);
            self.drop_model(at);
        }
        for p in &self.store.portals {
            let _ = server::spawn_particle("minecraft:portal", p.at, 12, Vec3::new(0.4, 0.8, 0.4), 0.3, None);
        }
        let old: Vec<String> = self.store.memorials.iter().filter(|(_, m)| m.until <= now).map(|(p, _)| p.clone()).collect();
        for player in old {
            self.close_memorial(&player);
        }
    }

    // ----- memorials -----

    /// A player died: a charm they carried marks the place.
    pub fn died(&mut self, p: &Player) {
        let charm = crate::content::MEMORIAL_CHARM;
        if !crate::plugin::use_up(p.id, charm, None) {
            // Their things are on the ground already.
            let dropped = server::entities_near(p.location, 4.0).into_iter().find(|e| e.item.as_ref().is_some_and(|i| i.id == charm));
            let Some(e) = dropped else { return };
            server::remove_entity(e.id);
        }
        self.close_memorial(&p.uuid);
        let at = Location { x: p.location.x.floor() + 0.5, y: p.location.y.floor() + 0.5, z: p.location.z.floor() + 0.5, pitch: 0.0, ..p.location };
        if let Err(e) = server::spawn_model(MEMORIAL_MODEL, at, ModelPose::new(0.0, 0.0)) {
            flint_plugin::warn!("no memorial: {e}");
        }
        let until = server::game_time() as i64 + self.config.memorial_minutes as i64 * 1200;
        self.store.set_memorial(&p.uuid, Memorial { at, until });
        self.mourning.insert(p.uuid.clone());
    }

    pub fn close_memorial(&mut self, player: &str) {
        if let Some(m) = self.store.take_memorial(player) {
            self.drop_model(m.at);
        }
    }
}

fn clear_leftover_models(s: Spot) {
    // Portals and memorials float anywhere in their block, so look through all of it.
    for e in server::entities_near(pos(s).center(), 0.9) {
        if e.kind == "minecraft:item_display" && spot(e.location.block()) == s {
            server::remove_entity(e.id);
        }
    }
}

fn powered_right(plate: &Point) -> bool {
    match plate.power {
        Power::Ignore => true,
        Power::Stops => server::redstone_power(pos(plate.at)) == 0,
        Power::Needs => server::redstone_power(pos(plate.at)) > 0,
    }
}
