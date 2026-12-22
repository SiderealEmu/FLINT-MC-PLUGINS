//! Chutes (`ChuteBlockEntity`): a column of them carries one stack at a time down by
//! gravity, or up when an encased fan blows or pulls through the column. They take from
//! containers above (or below, going up), and hand on into containers, the next chute, or
//! the open air.
//!
//! A smart chute (`SmartChuteBlockEntity`) is a chute with a filter: it takes and passes on
//! only the items its filter lets through, pulls whole stacks (64) from containers, and does
//! nothing at all while it is powered by redstone.
//!
//! A chute put beside a column whose chute one block lower is beside it, with nothing under
//! it, slants (`ChuteBlock.FACING` horizontal): it hands items down and across into that
//! chute, and never drops them.

use crate::inv;
use crate::kinetics::{Axis, Dir, Kind, Orient};
use crate::machines::{inside, item_entities, on_ground};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;

pub const CHUTE: &str = "create:chute";
pub const SMART_CHUTE: &str = "create:smart_chute";

pub fn is_chute(id: &str) -> bool {
    id == CHUTE || id == SMART_CHUTE
}

/// A chute's stack and how far down it it is (1 top, 0 bottom).
#[derive(Clone, Debug, Default)]
pub struct Chute {
    pub item: Option<Stack>,
    pub pos: f32,
    /// Ticks until it looks for items to take again.
    pub cooldown: i32,
    /// A smart chute, and the item its filter lets through (any when None).
    pub smart: bool,
    pub filter: Option<String>,
    /// `FACING`: None straight down, else the side its target chute is not on (the target is
    /// one block down and one block the other way).
    pub facing: Option<Dir>,
}

const HORIZONTAL: [Dir; 4] = [Dir::North, Dir::East, Dir::South, Dir::West];

pub fn save_chute(k: &Key, ch: &Chute) {
    let data = ch.item.as_ref().map(|s| format!("{}*{}", s.id, s.count)).unwrap_or_default();
    let filter = ch.filter.clone().unwrap_or_default();
    let facing = ch.facing.map(|d| d.name()).unwrap_or_default();
    save_thing(k, "chute", format!("{data}|{}|{}|{filter}|{facing}", ch.pos, ch.smart as u8));
}

pub fn load_chute(data: &str) -> Chute {
    let p: Vec<&str> = data.split('|').collect();
    let item = p[0].rsplit_once('*').and_then(|(id, n)| Some(Stack { id: id.to_string(), count: n.parse().ok()? }));
    let pos = p.get(1).and_then(|x| x.parse().ok()).unwrap_or(0.5);
    let smart = p.get(2) == Some(&"1");
    let filter = p.get(3).filter(|f| !f.is_empty()).map(|f| f.to_string());
    let facing = p.get(4).and_then(|d| Dir::from_name(d)).filter(|d| d.axis() != Axis::Y);
    Chute { item, pos, cooldown: 0, smart, filter, facing }
}

fn below(k: &Key) -> Key {
    (k.0, k.1.add(0, -1, 0))
}

fn above(k: &Key) -> Key {
    (k.0, k.1.add(0, 1, 0))
}

/// `getTargetChute`: the chute items go down into.
fn target(c: &Create, k: &Key) -> Option<Key> {
    let facing = c.chutes.get(k)?.facing;
    let b = below(k);
    let t = match facing {
        Some(d) => (b.0, b.1.offset(d.opposite())),
        None => b,
    };
    c.chutes.contains_key(&t).then_some(t)
}

/// `getInputChutes`: the chute above, if it goes straight down, and slanted chutes aimed here.
fn inputs(c: &Create, k: &Key) -> Vec<Key> {
    let a = above(k);
    let mut out = Vec::new();
    if c.chutes.get(&a).is_some_and(|ch| ch.facing.is_none()) {
        out.push(a);
    }
    for d in HORIZONTAL {
        let q = (a.0, a.1.offset(d));
        if c.chutes.get(&q).is_some_and(|ch| ch.facing == Some(d)) {
            out.push(q);
        }
    }
    out
}

/// `updateChuteState` when a chute is put down: with nothing under it and a chute one block
/// down to one side, it slants into that chute.
fn place_facing(c: &Create, k: &Key) -> Option<Dir> {
    let b = below(k);
    if c.chutes.contains_key(&b) || inv::has_inventory(c, &b) {
        return None;
    }
    let mut found = HORIZONTAL.iter().filter(|d| c.chutes.contains_key(&(b.0, b.1.offset(**d))));
    let d = *found.next()?;
    found.next().is_none().then_some(d.opposite())
}

/// `canActivate`: a powered smart chute does nothing.
fn active(c: &Create, k: &Key) -> bool {
    c.chutes.get(k).is_some_and(|ch| !ch.smart || !world::powered(k))
}

/// `canAcceptItem`: a smart chute takes only what its filter lets through, and nothing
/// while powered.
pub fn accepts(c: &Create, k: &Key, id: &str) -> bool {
    let Some(ch) = c.chutes.get(k) else { return false };
    ch.item.is_none() && (!ch.smart || (ch.filter.as_deref().map_or(true, |f| crate::filter::matches(f, id)) && !world::powered(k)))
}

/// A smart chute's filter: the item used on it, or none with an empty hand.
pub fn set_filter(c: &mut Create, player: &Player, k: Key, item: Option<&str>) -> bool {
    let Some(ch) = c.chutes.get_mut(&k) else { return false };
    if !ch.smart {
        return false;
    }
    ch.filter = item.map(|s| s.to_string());
    let what = item.map(crate::filter::show).unwrap_or_else(|| "anything".into());
    server::send_action_bar(player.id, &format!("§6Smart Chute§7: lets through §f{what}"));
    let ch = ch.clone();
    save_chute(&k, &ch);
    true
}

/// A block changed: chutes come and go; one that goes drops its stack.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new));
    if is_chute(old) && old != new {
        if let Some(ch) = c.chutes.remove(&k) {
            if let Some(s) = ch.item {
                let _ = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(64) as u8), pos.center());
            }
        }
        delete_thing(&k);
        // Slanted chutes aimed at it straighten up.
        for d in HORIZONTAL {
            let q = (k.0, k.1.add(0, 1, 0).offset(d));
            if let Some(ch) = c.chutes.get_mut(&q).filter(|ch| ch.facing == Some(d)) {
                ch.facing = None;
                let ch = ch.clone();
                save_chute(&q, &ch);
            }
        }
    }
    if is_chute(new) && !c.chutes.contains_key(&k) {
        let facing = place_facing(c, &k);
        let ch = Chute { pos: 0.5, smart: new == SMART_CHUTE, facing, ..Default::default() };
        if facing.is_some() {
            save_chute(&k, &ch);
        }
        c.chutes.insert(k, ch);
    }
}

/// Puts a stack into a chute, at a height (`ChuteItemHandler`: only when it is empty).
pub fn chute_insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool, at: f32) -> u32 {
    if !accepts(c, k, id) {
        return count;
    }
    let Some(ch) = c.chutes.get_mut(k) else { return count };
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
    for _ in 0..512 {
        match target(c, &bottom) {
            Some(t) => bottom = t,
            None => break,
        }
    }
    let mut top = *k;
    for _ in 0..512 {
        match inputs(c, &top).first() {
            Some(t) => top = *t,
            None => break,
        }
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
    let below = below(k);
    let slanted = c.chutes[k].facing.is_some();
    if !c.chutes.contains_key(&below) && inv::has_inventory(c, &below) {
        let left = inv::insert(c, &below, &item.id, item.count, simulate);
        if !simulate && left != item.count {
            crate::advancements::note(k, "chute");
        }
        if !simulate {
            let pos = c.chutes[k].pos;
            set_item(c, k, Some(Stack { id: item.id.clone(), count: left }), pos);
        }
        if left != item.count || !slanted {
            return left != item.count;
        }
    }
    if let Some(t) = target(c, k) {
        let ok = accepts(c, &t, &item.id);
        if ok && !simulate {
            chute_insert(c, &t, &item.id, item.count, false, if slanted { 0.51 } else { 1.0 });
            set_item(c, k, None, 0.5);
        }
        return ok;
    }
    // Slanted chutes never drop items.
    if slanted {
        return false;
    }
    let bpos = state::block_pos(&below);
    if solid(&server::get_block(bpos)) {
        return false;
    }
    if !simulate {
        let at = state::block_pos(k).center().offset(0.0, -0.75, 0.0);
        if let Ok(id) = server::drop_item(&crate::assembly::stack(&item.id, item.count.min(64) as u8), at) {
            server::set_velocity(id, Vec3::new(0.0, -0.25, 0.0));
        }
        set_item(c, k, None, 0.5);
    }
    true
}

/// `handleUpwardOutput`.
fn up(c: &mut Create, k: &Key, simulate: bool) -> bool {
    let Some(item) = c.chutes[k].item.clone() else { return false };
    let above = above(k);
    let open = c.chutes[k].facing.is_none();
    if open && !c.chutes.contains_key(&above) && inv::has_inventory(c, &above) {
        let left = inv::insert(c, &above, &item.id, item.count, simulate);
        if !simulate {
            let pos = c.chutes[k].pos;
            set_item(c, k, Some(Stack { id: item.id.clone(), count: left }), pos);
        }
        return left != item.count;
    }
    // The input chute items move up fastest in.
    let mut best: Option<(Key, f32)> = None;
    for q in inputs(c, k) {
        let m = motion(c, &q);
        if accepts(c, &q, &item.id) && m >= 0.0 && best.is_none_or(|(_, b)| b < m) {
            best = Some((q, m));
        }
    }
    if let Some((q, _)) = best {
        if !simulate {
            chute_insert(c, &q, &item.id, item.count, false, 0.0);
            set_item(c, k, None, 0.5);
        }
        return true;
    }
    if c.chutes.contains_key(&above) || solid(&server::get_block(state::block_pos(&above))) {
        return false;
    }
    if !simulate {
        let at = state::block_pos(k).center().offset(0.0, 0.5, 0.0);
        if let Ok(id) = server::drop_item(&crate::assembly::stack(&item.id, item.count.min(64) as u8), at) {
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
    let (smart, filter) = (ch.smart, ch.filter.clone());
    if !active(c, k) || c.chutes[k].facing.is_some() {
        return;
    }
    let pass = move |id: &str| filter.as_deref().map_or(true, |f| crate::filter::matches(f, id));
    let amount = if smart { 64 } else { 16 };
    let (from, at) = if m < 0.0 { ((k.0, k.1.add(0, 1, 0)), 1.0) } else { ((k.0, k.1.add(0, -1, 0)), 0.0) };
    if !c.chutes.contains_key(&from) && inv::has_inventory(c, &from) {
        if let Some(s) = inv::extract(c, &from, amount, &pass, false) {
            set_item(c, k, Some(s), at);
            return;
        }
    }
    let bpos = state::block_pos(&from);
    for it in item_entities(bpos.center(), 1.0) {
        if !inside(&it.at, &bpos, 0.0) || (m < 0.0 && !on_ground(it.id)) || !pass(&it.item) {
            continue;
        }
        server::remove_entity(it.id);
        // `AbstractChuteBlock.updateEntityAfterFallOn`: a thrown package caught by a chute.
        if let Some(name) = crate::packages::thrower(it.id) {
            crate::advancements::award(c, &name, "package_chute_throw");
        }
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
        // A powered smart chute holds its stack in the middle.
        let on = active(c, &k);
        if !on {
            next = next.clamp(pos.min(0.5), pos.max(0.5));
        }
        if on && m < 0.0 && next < 0.5 {
            if !down(c, &k, true) {
                next = 0.5;
            } else if next < 0.0 {
                down(c, &k, false);
                next = c.chutes.get(&k).map(|ch| ch.pos).unwrap_or(0.5);
            }
        } else if on && m > 0.0 && next > 0.5 {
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
    let mut what = ch.item.as_ref().map(|s| format!("{} x{}", s.id, s.count)).unwrap_or_else(|| "empty".into());
    if let Some(d) = ch.facing {
        what += &format!(" §7| slants down to the {}", d.opposite().name());
    }
    if ch.smart {
        let filter = ch.filter.as_deref().map(|x| format!(" §7| §f{}", crate::filter::show(x))).unwrap_or_default();
        return format!("§6Smart Chute§7: §f{what}{filter}");
    }
    format!("§6Chute§7: §f{what}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chutes_round_trip() {
        let data = "minecraft:coal*12|0.25|1|minecraft:coal|east";
        let ch = load_chute(data);
        assert!(ch.smart && ch.filter.as_deref() == Some("minecraft:coal") && ch.facing == Some(Dir::East));
        assert_eq!(ch.item.as_ref().map(|s| s.count), Some(12));
        // Chutes saved before smart and slanted chutes still load.
        let old = load_chute("minecraft:coal*3|0.5");
        assert!(!old.smart && old.filter.is_none() && old.facing.is_none());
    }
}
