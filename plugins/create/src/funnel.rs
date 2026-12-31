//! Funnels (`FunnelBlockEntity`, `FunnelBlock`): on the face of anything that holds items,
//! a funnel either collects items thrown into it, or extracts the inventory's items and
//! drops them in front of it. The wrench switches between the two; redstone pauses it.
//! A brass funnel only lets through the item it is set to (use it with that item; an empty
//! hand clears it).

use crate::inv;
use crate::kinetics::Dir;
use crate::machines::{inside, item_entities};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

pub const ANDESITE: &str = "create:andesite_funnel";
pub const BRASS: &str = "create:brass_funnel";

/// `defaultExtractionTimer`.
const COOLDOWN: i32 = 8;

#[derive(Clone, Debug, Default)]
pub struct Funnel {
    pub brass: bool,
    pub extracting: bool,
    pub filter: Option<String>,
    /// A funnel on a flat belt facing along it, reaching out over the belt
    /// (`BeltFunnelBlock.Shape.EXTENDED`): it meets items at the near edge of its segment.
    pub extended: bool,
    pub cooldown: i32,
    /// The last item it dropped: it waits until that has moved away (`lastObserved`).
    pub last: Option<i32>,
}

pub fn is_funnel(id: &str) -> bool {
    id == ANDESITE || id == BRASS
}

pub fn save_funnel(k: &Key, f: &Funnel) {
    save_thing(k, "funnel", format!("{}|{}|{}|{}", f.brass as u8, f.extracting as u8, f.extended as u8, f.filter.clone().unwrap_or_default()));
}

pub fn load_funnel(data: &str) -> Funnel {
    let p: Vec<&str> = data.splitn(4, '|').collect();
    // Saved before extended funnels: brass|extracting|filter.
    let (extended, filter) = if p.len() == 4 { (p[2] == "1", p.get(3)) } else { (false, p.get(2)) };
    Funnel {
        brass: p.first() == Some(&"1"),
        extracting: p.get(1) == Some(&"1"),
        extended,
        filter: filter.filter(|f| !f.is_empty()).map(|f| f.to_string()),
        cooldown: 0,
        last: None,
    }
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new));
    if is_funnel(old) && !is_funnel(new) {
        c.funnels.remove(&k);
        delete_thing(&k);
    }
    if is_funnel(new) && !c.funnels.contains_key(&k) {
        let f = Funnel { brass: new == BRASS, ..Default::default() };
        save_funnel(&k, &f);
        c.funnels.insert(k, f);
    }
}

/// Where a funnel's open side faces.
fn facing(k: &Key) -> Dir {
    let s = server::get_block(state::block_pos(k));
    world::prop(&s, "facing").and_then(Dir::from_name).unwrap_or(Dir::North)
}

/// Where a funnel's open side faces.
pub fn facing_of(k: &Key) -> Dir {
    facing(k)
}

/// Items handed to a funnel from in front (a belt's end, `handleDirectBeltInput`) go into
/// what it is on, if its filter lets them: what does not fit.
pub fn insert_through(c: &mut Create, k: &Key, id: &str, count: u32) -> u32 {
    let Some(f) = c.funnels.get(k).cloned() else { return count };
    if f.extracting || !passes(&f, id) || world::powered(k) {
        return count;
    }
    let behind: Key = (k.0, k.1.offset(facing(k).opposite()));
    inv::insert(c, &behind, id, count, false)
}

/// Has a funnel take out of what it is on (rig.rs).
pub fn extract_from_now(c: &mut Create, k: Key) -> bool {
    let Some(f) = c.funnels.get_mut(&k) else { return false };
    f.extracting = true;
    save_funnel(&k, f);
    true
}

/// The wrench switches a funnel between collecting and extracting.
pub fn wrench(c: &mut Create, player: &Player, k: Key) {
    // `BeltFunnelBlock.onWrenched`: on a flat belt, facing along it, the funnel reaches out
    // over the belt or draws back.
    let along = crate::belt::under(c, &k).is_some() && crate::belt::axis_under(c, &k) == Some(facing_of(&k).axis());
    let Some(f) = c.funnels.get_mut(&k) else { return };
    if along {
        f.extended = !f.extended;
        let what = if f.extended { "extended over belt" } else { "retracted" };
        server::send_action_bar(player.id, &format!("§6Funnel§7: {what}"));

    } else {
        f.extracting = !f.extracting;
        let what = if f.extracting { "§eextracting from" } else { "§ainserting into" };
        server::send_action_bar(player.id, &format!("§6Funnel§7: {what} §7attached inventory"));
    }
    let f = f.clone();
    save_funnel(&k, &f);
    // Two funnels reaching out to each other over the belt.
    let d = facing(&k);
    let o: Key = (k.0, k.1.offset(d));
    if along && f.extended && c.funnels.get(&o).is_some_and(|g| g.extended) && facing(&o) == d.opposite() {
        crate::advancements::award(c, &player.name, "belt_funnel_kiss");
    }
    server::play_sound("minecraft:block.wooden_trapdoor.click", state::block_pos(&k).center(), 0.6, 1.2, None);
}

/// A brass funnel's filter: the item used on it, or none with an empty hand.
pub fn set_filter(c: &mut Create, player: &Player, k: Key, item: Option<&str>) -> bool {
    let Some(f) = c.funnels.get_mut(&k) else { return false };
    if !f.brass {
        return false;
    }
    f.filter = item.map(|s| s.to_string());
    let what = item.map(crate::filter::show).unwrap_or_else(|| "anything".into());
    server::send_action_bar(player.id, &format!("§6Brass Funnel§7: lets through §f{what}"));
    let f = f.clone();
    save_funnel(&k, &f);
    true
}

pub fn passes(f: &Funnel, id: &str) -> bool {
    f.filter.as_deref().map_or(true, |x| crate::filter::matches(x, id))
}

/// `FunnelBlockEntity.tick` for every funnel.
pub fn tick(c: &mut Create) {
    let keys: Vec<Key> = c.funnels.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) || world::powered(&k) {
            continue;
        }
        let dir = facing(&k);
        let behind: Key = (k.0, k.1.offset(dir.opposite()));
        if !inv::has_inventory(c, &behind) {
            continue;
        }
        let f = c.funnels[&k].clone();
        // A funnel standing on a belt (`BeltFunnelBlock`): it takes from the belt as items
        // pass (the belt does that), or puts its inventory's items on the belt.
        if !matches!(dir, Dir::Up | Dir::Down) {
            if let Some((seg, mf)) = crate::belt::under_funnel(c, &k) {
                let pushing = if dir.axis() == mf.axis() { dir == mf } else { f.extracting };
                if pushing {
                    push_to_belt(c, k, dir, behind, seg, f);
                }
                continue;
            }
        }
        if f.extracting {
            extract(c, k, dir, behind, f);
        } else if c.tick % 2 == 0 {
            collect(c, k, behind, &f);
        }
    }
}

/// `FunnelBlock.entityInside`: items in the funnel go into what it is on.
fn collect(c: &mut Create, k: Key, behind: Key, f: &Funnel) {
    let pos = state::block_pos(&k);
    for it in item_entities(pos.center(), 1.0) {
        if !inside(&it.at, &pos, 0.0) || !passes(f, &it.item) {
            continue;
        }
        let left = inv::insert(c, &behind, &it.item, it.count, false);
        if left == it.count {
            continue;
        }
        crate::advancements::note(&k, "funnel");
        crate::machines::replace_item(&it, left, &[]);
        server::play_sound("minecraft:block.wooden_trapdoor.open", pos.center(), 0.3, 1.6, None);
    }
}

/// `activateExtractingBeltFunnel`: the inventory's items onto the belt below, when there
/// is room where they would land.
fn push_to_belt(c: &mut Create, k: Key, dir: Dir, behind: Key, seg: Key, f: Funnel) {
    if f.cooldown > 0 {
        c.funnels.get_mut(&k).unwrap().cooldown -= 1;
        return;
    }
    let filter = f.filter.clone();
    let accept = move |id: &str| filter.as_deref().map_or(true, |x| crate::filter::matches(x, id));
    let Some(s) = inv::extract(c, &behind, 64, &accept, true) else { return };
    let fits = s.count - crate::belt::insert_at(c, &seg, Some(dir), &s.id, s.count, true);
    if fits == 0 {
        return;
    }
    let id = s.id.clone();
    let Some(s) = inv::extract(c, &behind, fits, &move |x: &str| x == id, false) else { return };
    let left = crate::belt::insert_at(c, &seg, Some(dir), &s.id, s.count, false);
    if left > 0 {
        inv::insert(c, &behind, &s.id, left, false);
    }
    server::play_sound("minecraft:block.wooden_trapdoor.close", state::block_pos(&k).center(), 0.3, 1.6, None);
    c.funnels.get_mut(&k).unwrap().cooldown = COOLDOWN;
}

/// `activateExtractor`.
fn extract(c: &mut Create, k: Key, dir: Dir, behind: Key, f: Funnel) {
    if f.cooldown > 0 {
        c.funnels.get_mut(&k).unwrap().cooldown -= 1;
        return;
    }
    let pos = state::block_pos(&k);
    let n = dir.normal();
    let vertical = matches!(dir, Dir::Up | Dir::Down);
    let scale = if vertical { if dir == Dir::Up { 0.15 } else { 0.5 } } else { 0.25 };
    let mut out = pos.center().offset(n.0 as f64 * scale, n.1 as f64 * scale, n.2 as f64 * scale);
    if !vertical {
        out = out.offset(0.0, -0.45, 0.0);
    }
    // Wait while the last item (or any) still sits in front.
    if let Some(last) = f.last {
        if server::get_entity(last).is_some_and(|e| e.location.distance(&out) < 0.6) {
            return;
        }
        c.funnels.get_mut(&k).unwrap().last = None;
    }
    if item_entities(out, 0.5).iter().any(|e| e.at.distance(&out) < 0.5) {
        return;
    }
    let filter = f.filter.clone();
    let accept = move |id: &str| filter.as_deref().map_or(true, |x| crate::filter::matches(x, id));
    let Some(s) = inv::extract(c, &behind, 64, &accept, false) else { return };
    crate::advancements::note(&k, "funnel");
    let Ok(id) = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(64) as u8), out) else {
        // Put it back rather than lose it.
        inv::insert(c, &behind, &s.id, s.count, false);
        return;
    };
    server::set_velocity(id, Vec3::new(0.0, if dir == Dir::Up { 0.25 } else { 0.0 }, 0.0));
    server::play_sound("minecraft:block.wooden_trapdoor.close", pos.center(), 0.3, 1.6, None);
    let fm = c.funnels.get_mut(&k).unwrap();
    fm.last = Some(id);
    fm.cooldown = COOLDOWN;
}

pub fn describe(f: &Funnel) -> String {
    let name = if f.brass { "Brass Funnel" } else { "Andesite Funnel" };
    let mode = if f.extracting { "extracts" } else { "inserts" };
    let mode = if f.extended { format!("{mode} §7| §freaches over the belt") } else { mode.to_string() };
    let filter = f.filter.as_deref().map(|x| format!(" §7| §f{}", crate::filter::show(x))).unwrap_or_default();
    format!("§6{name}§7: §f{mode}{filter}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn funnels_round_trip() {
        let f = Funnel { brass: true, extended: true, filter: Some("minecraft:coal".into()), ..Default::default() };
        let data = format!("{}|{}|{}|{}", f.brass as u8, f.extracting as u8, f.extended as u8, f.filter.clone().unwrap());
        let back = load_funnel(&data);
        assert!(back.brass && back.extended && !back.extracting && back.filter.as_deref() == Some("minecraft:coal"));
        // Funnels saved before extended ones still load.
        let old = load_funnel("1|1|minecraft:coal");
        assert!(old.extracting && !old.extended && old.filter.as_deref() == Some("minecraft:coal"));
    }
}
