//! Seats (`content/contraptions/actors/seat`).
//!
//! A seat is a slab of dyed wool: a player sits on it by using it, and gets off by
//! sneaking; a mob that walks onto one sits down too, and a player who uses the seat
//! sends it on its way. A dye recolours a seat. The rider sits on a small display entity
//! the seat keeps under it, which goes when the rider gets off or the seat is broken.

use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

pub const TAG: &str = "create_seat";

/// A seat, and the entity its rider sits on while someone does.
#[derive(Clone, Debug, Default)]
pub struct Seat {
    pub ridden: Option<i32>,
    /// Until this tick no mob sits down (one a player just sent off).
    pub free_at: u64,
}

pub fn is_seat(id: &str) -> bool {
    id.strip_prefix("create:").and_then(|n| n.strip_suffix("_seat")).is_some_and(|c| crate::bearing::COLORS.contains(&c))
}

pub fn load(c: &mut Create, k: Key) {
    clear_old(&k);
    c.seats.insert(k, Seat::default());
}

/// Seat entities left from before a restart.
fn clear_old(k: &Key) {
    for e in server::entities_near(state::block_pos(k).center(), 1.0) {
        if e.kind == "minecraft:item_display" && server::entity_data(e.id).is_some_and(|d| d.contains(TAG)) {
            for p in server::passengers(e.id) {
                server::dismount(p);
            }
            server::remove_entity(e.id);
        }
    }
}

/// A block changed: seats come and go.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if is_seat(o) && !is_seat(n) {
        if let Some(id) = c.seats.remove(&k).and_then(|s| s.ridden) {
            for p in server::passengers(id) {
                server::dismount(p);
            }
            server::remove_entity(id);
        }
        clear_old(&k);
        delete_thing(&k);
    }
    if is_seat(n) && !c.seats.contains_key(&k) {
        c.seats.insert(k, Seat::default());
        save_thing(&k, "seat", String::new());
    }
}

/// Sits an entity down on the seat at `k`.
fn sit(c: &mut Create, k: Key, who: i32) -> bool {
    let at = state::block_pos(&k).center().offset(0.0, -0.3, 0.0);
    let data = format!("{{Tags:[\"{TAG}\"]}}");
    let Ok(id) = server::spawn_entity("minecraft:item_display", at, Some(&data)) else { return false };
    if server::mount(who, id).is_err() {
        server::remove_entity(id);
        return false;
    }
    if let Some(s) = c.seats.get_mut(&k) {
        s.ridden = Some(id);
    }
    true
}

/// A player uses a seat: a dye recolours it; an empty seat seats them; a mob on it is
/// sent off.
pub fn interact(c: &mut Create, player: &Player, k: Key, held: &str) -> bool {
    let pos = state::block_pos(&k);
    if let Some(color) = held.strip_prefix("minecraft:").and_then(|h| h.strip_suffix("_dye")).filter(|d| crate::bearing::COLORS.contains(d)) {
        let now = server::get_block(pos);
        let want = format!("create:{color}_seat");
        if world::id(&now) != want {
            // Create keeps the dye (`SeatBlock.useItemOn`).
            let _ = server::set_block(pos, &want);
        }
        return true;
    }
    if player.sneaking {
        return false;
    }
    let Some(seat) = c.seats.get(&k).cloned() else { return false };
    if let Some(id) = seat.ridden {
        let riders = server::passengers(id);
        if riders.contains(&player.id) {
            return true;
        }
        if let Some(&r) = riders.first() {
            if r >= 0 && server::get_player(r).is_none() {
                server::dismount(r);
                server::remove_entity(id);
                if let Some(s) = c.seats.get_mut(&k) {
                    s.ridden = None;
                    s.free_at = c.tick + 60;
                }
            }
            return true;
        }
        server::remove_entity(id);
    }
    sit(c, k, player.id)
}

/// Empty seat entities go; mobs that stand on a free seat sit down.
pub fn tick(c: &mut Create) {
    if c.tick % 5 != 0 {
        return;
    }
    let keys: Vec<Key> = c.seats.keys().copied().collect();
    for k in keys {
        let Some(s) = c.seats.get(&k).cloned() else { continue };
        if let Some(id) = s.ridden {
            if server::passengers(id).is_empty() {
                server::remove_entity(id);
                if let Some(s) = c.seats.get_mut(&k) {
                    s.ridden = None;
                    s.free_at = c.tick + 20;
                }
            }
            continue;
        }
        if c.tick < s.free_at {
            continue;
        }
        let top = state::block_pos(&k).center().offset(0.0, 0.25, 0.0);
        let mob = server::entities_near(top, 0.75).into_iter().find(|e| {
            e.kind != "minecraft:player" && e.max_health > 0.0 && !e.kind.ends_with("_display") && server::vehicle(e.id).is_none()
        });
        if let Some(m) = mob {
            sit(c, k, m.id);
        }
    }
}
