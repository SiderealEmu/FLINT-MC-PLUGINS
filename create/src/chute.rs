//! Chutes (`ChuteBlockEntity`): a column of them carries one stack at a time down by
//! gravity, or up when an encased fan blows or pulls through the column. They take from
//! containers above (or below, going up), and hand on into containers, the next chute, or
//! the open air.

use crate::inv;
use crate::kinetics::{Dir, Kind, Orient};
use crate::machines::{inside, item_entities, on_ground};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;

pub const CHUTE: &str = "create:chute";

/// A chute's stack and how far down it it is (1 top, 0 bottom).
#[derive(Clone, Debug, Default)]
pub struct Chute {
    pub item: Option<Stack>,
    pub pos: f32,
    /// Ticks until it looks for items to take again.
    pub cooldown: i32,
}

pub fn save_chute(k: &Key, ch: &Chute) {
    let data = ch.item.as_ref().map(|s| format!("{}*{}", s.id, s.count)).unwrap_or_default();
    save_thing(k, "chute", format!("{data}|{}", ch.pos));
}

pub fn load_chute(data: &str) -> Chute {
    let (item, pos) = data.split_once('|').unwrap_or((data, "0.5"));
    let item = item.rsplit_once('*').and_then(|(id, n)| Some(Stack { id: id.to_string(), count: n.parse().ok()? }));
    Chute { item, pos: pos.parse().unwrap_or(0.5), cooldown: 0 }
}

/// A block changed: chutes come and go; one that goes drops its stack.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new));
    if old == CHUTE && new != CHUTE {
        if let Some(ch) = c.chutes.remove(&k) {
            if let Some(s) = ch.item {
                let _ = server::drop_item(&ItemStack::new(&s.id, s.count.min(64) as u8), pos.center());
            }
        }
        delete_thing(&k);
    }
    if new == CHUTE && !c.chutes.contains_key(&k) {
        c.chutes.insert(k, Chute { pos: 0.5, ..Default::default() });
    }
}

/// Puts a stack into a chute, at a height (`ChuteItemHandler`: only when it is empty).
pub fn chute_insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool, at: f32) -> u32 {
    let Some(ch) = c.chutes.get_mut(k) else { return count };
    if ch.item.is_some() {
        return count;
    }
    let put = count.min(inv::max_stack(id));
    if !simulate {
        ch.item = Some(Stack { id: id.to_string(), count: put });
        ch.pos = at;
        let ch = ch.clone();
        save_chute(k, &ch);
    }
    count - put
}

/// A fan's push through a chute column from beside its end: positive blows upwards.
fn fan_at(c: &Create, k: &Key) -> f32 {
    let Some(e) = c.parts.get(k) else { return 0.0 };
    if e.part.kind != Kind::Fan {
        return 0.0;
    }
    let s = c.speed_at(k).abs();
    match e.part.orient {
        Orient::Facing(Dir::Up) => s,
        Orient::Facing(Dir::Down) => -s,
        _ => 0.0,
    }
}

/// `getItemMotion`: blocks per tick, negative falling. Fans under or over the column push
/// (`push`) or pull (`pull`) its air.
fn motion(c: &Create, k: &Key) -> f32 {
    let mut bottom = *k;
    while c.chutes.contains_key(&(bottom.0, bottom.1.add(0, -1, 0))) {
        bottom = (bottom.0, bottom.1.add(0, -1, 0));
    }
    let mut top = *k;
    while c.chutes.contains_key(&(top.0, top.1.add(0, 1, 0))) {
        top = (top.0, top.1.add(0, 1, 0));
    }
    let push = fan_at(c, &(bottom.0, bottom.1.add(0, -1, 0)));
    let pull = fan_at(c, &(top.0, top.1.add(0, 1, 0)));
    let m = (push + pull) / 64.0;
    (m.clamp(-20.0, 20.0) + if m <= 0.0 { -4.0 } else { 0.0 }) / 20.0
}

fn set_item(c: &mut Create, k: &Key, item: Option<Stack>, at: f32) {
    if let Some(ch) = c.chutes.get_mut(k) {
        ch.item = item.filter(|s| s.count > 0);
        ch.pos = at;
        let ch = ch.clone();
        save_chute(k, &ch);
    }
}

fn solid(s: &str) -> bool {
    !world::is_passable(s)
}

/// `handleDownwardOutput`.
fn down(c: &mut Create, k: &Key, simulate: bool) -> bool {
    let Some(item) = c.chutes[k].item.clone() else { return false };
    let below = (k.0, k.1.add(0, -1, 0));
    if c.chutes.contains_key(&below) {
        let ok = c.chutes[&below].item.is_none();
        if ok && !simulate {
            chute_insert(c, &below, &item.id, item.count, false, 1.0);
            set_item(c, k, None, 0.5);
        }
        return ok;
    }
    if inv::has_inventory(c, &below) {
        let left = inv::insert(c, &below, &item.id, item.count, simulate);
        if !simulate {
            let pos = c.chutes[k].pos;
            set_item(c, k, Some(Stack { id: item.id.clone(), count: left }), pos);
        }
        return left != item.count;
    }
    let bpos = state::block_pos(&below);
    if solid(&server::get_block(bpos)) {
        return false;
    }
    if !simulate {
        let at = state::block_pos(k).center().offset(0.0, -0.75, 0.0);
        if let Ok(id) = server::drop_item(&ItemStack::new(&item.id, item.count.min(64) as u8), at) {
            server::set_velocity(id, Vec3::new(0.0, -0.25, 0.0));
        }
        set_item(c, k, None, 0.5);
    }
    true
}

/// `handleUpwardOutput`.
fn up(c: &mut Create, k: &Key, simulate: bool) -> bool {
    let Some(item) = c.chutes[k].item.clone() else { return false };
    let above = (k.0, k.1.add(0, 1, 0));
    if c.chutes.contains_key(&above) {
        let ok = c.chutes[&above].item.is_none() && motion(c, &above) >= 0.0;
        if ok && !simulate {
            chute_insert(c, &above, &item.id, item.count, false, 0.0);
            set_item(c, k, None, 0.5);
        }
        return ok;
    }
    if inv::has_inventory(c, &above) {
        let left = inv::insert(c, &above, &item.id, item.count, simulate);
        if !simulate {
            let pos = c.chutes[k].pos;
            set_item(c, k, Some(Stack { id: item.id.clone(), count: left }), pos);
        }
        return left != item.count;
    }
    if solid(&server::get_block(state::block_pos(&above))) {
        return false;
    }
    if !simulate {
        let at = state::block_pos(k).center().offset(0.0, 0.5, 0.0);
        if let Ok(id) = server::drop_item(&ItemStack::new(&item.id, item.count.min(64) as u8), at) {
            server::set_velocity(id, Vec3::new(0.0, 0.25, 0.0));
        }
        set_item(c, k, None, 0.5);
    }
    true
}

/// An empty chute takes from what feeds it: a container (16 at a time,
/// `getExtractionAmount`), or items dropped on it (`ChuteBlock.updateEntityAfterFallOn`), or
/// going up, items in the air under it (`findEntities`).
fn take_input(c: &mut Create, k: &Key, m: f32) {
    let ch = c.chutes.get_mut(k).unwrap();
    ch.cooldown -= 1;
    if ch.cooldown > 0 {
        return;
    }
    ch.cooldown = 5;
    let (from, at) = if m < 0.0 { ((k.0, k.1.add(0, 1, 0)), 1.0) } else { ((k.0, k.1.add(0, -1, 0)), 0.0) };
    if !c.chutes.contains_key(&from) && inv::has_inventory(c, &from) {
        if let Some(s) = inv::extract(c, &from, 16, &|_| true, false) {
            set_item(c, k, Some(s), at);
            return;
        }
    }
    let bpos = state::block_pos(&from);
    for it in item_entities(bpos.center(), 1.0) {
        if !inside(&it.at, &bpos, 0.0) || (m < 0.0 && !on_ground(it.id)) {
            continue;
        }
        server::remove_entity(it.id);
        set_item(c, k, Some(Stack { id: it.item.clone(), count: it.count }), at);
        return;
    }
}

/// `ChuteBlockEntity.tick` for every chute.
pub fn tick(c: &mut Create) {
    let keys: Vec<Key> = c.chutes.keys().copied().collect();
    for k in keys {
        if !c.chutes.contains_key(&k) || !world::loaded(&k) {
            continue;
        }
        let m = motion(c, &k);
        if c.chutes[&k].item.is_none() {
            take_input(c, &k, m);
            continue;
        }
        let pos = c.chutes[&k].pos;
        let mut next = pos + m;
        if m < 0.0 && next < 0.5 {
            if !down(c, &k, true) {
                next = 0.5;
            } else if next < 0.0 {
                down(c, &k, false);
                next = c.chutes.get(&k).map(|ch| ch.pos).unwrap_or(0.5);
            }
        } else if m > 0.0 && next > 0.5 {
            if !up(c, &k, true) {
                next = 0.5;
            } else if next > 1.0 {
                up(c, &k, false);
                next = c.chutes.get(&k).map(|ch| ch.pos).unwrap_or(0.5);
            }
        }
        if let Some(ch) = c.chutes.get_mut(&k) {
            ch.pos = next;
        }
    }
}

pub fn describe(ch: &Chute) -> String {
    let what = ch.item.as_ref().map(|s| format!("{} x{}", s.id, s.count)).unwrap_or_else(|| "empty".into());
    format!("§6Chute§7: §f{what}")
}
