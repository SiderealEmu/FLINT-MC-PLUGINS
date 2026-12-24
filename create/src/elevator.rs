//! The elevator pulley and contacts (`content/contraptions/elevator`,
//! `content/redstone/contact`).
//!
//! Used with an empty hand while its shaft turns, an elevator pulley picks up the cabin
//! hanging below it. The cabin needs one redstone contact on a side: the column of blocks
//! in front of that contact is the lift shaft's wall, and elevator contacts on that wall,
//! facing the cabin, are its floors. A redstone signal on a floor's contact (or using it
//! with an empty hand) calls the cabin there; it speeds up and slows down as Create's does,
//! as fast as its shaft allows, and the floor's contact gives a short redstone pulse when it
//! arrives. Using the pulley again puts the cabin down.
//!
//! Two redstone contacts facing each other both give a signal; one moving on a structure
//! past another gives it a pulse.

use crate::contraption;
use crate::kinetics::{Dir, Kind, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::cell::RefCell;
use std::collections::HashSet;

pub const PULLEY: &str = "create:elevator_pulley";
pub const CONTACT: &str = "create:redstone_contact";
pub const FLOOR: &str = "create:elevator_contact";
const MAX_ROPE: i32 = 384;
/// How long a contact's pulse lasts, in ticks.
const PULSE: u64 = 4;

thread_local! {
    /// Contacts touched this tick by contacts riding on moving structures.
    static TOUCHED: RefCell<Vec<BlockPos>> = const { RefCell::new(Vec::new()) };
}

/// A redstone contact on a moving structure passes one in the world facing it.
pub fn touch(pos: BlockPos) {
    TOUCHED.with(|t| t.borrow_mut().push(pos));
}

/// The column a cabin runs along: the dimension and the x and z of its floor contacts.
pub type Column = (u8, i32, i32);

#[derive(Clone, Debug)]
pub struct Run {
    pub id: i32,
    /// Where the structure was picked up, and the height of its contact then.
    pub at: Location,
    pub from: f64,
    /// The height of its contact now, and its speed (blocks a tick, up when positive).
    pub y: f64,
    pub v: f32,
    pub column: Column,
    pub arrived: bool,
    pub moving: Vec<Pos>,
}

#[derive(Clone, Debug, Default)]
pub struct Elevator {
    pub run: Option<Run>,
    pub target: Option<i32>,
    pub problem: Option<String>,
}

fn save(c: &Create, k: &Key) {
    if let Some(e) = c.elevators.get(k) {
        let uuid = e.run.as_ref().map(|r| contraption::uuid(r.id)).unwrap_or_default();
        save_thing(k, "elevator", uuid);
    }
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    c.elevators.insert(k, Elevator::default());
    if !data.is_empty() {
        c.elevator_orphans.push((k, data.to_string()));
    }
}

/// After a restart a cabin is put down where it is, to the nearest block.
fn restore(c: &mut Create) {
    for (k, uuid) in std::mem::take(&mut c.elevator_orphans) {
        if let Some(id) = contraption::find(&uuid) {
            if let Some(st) = server::get_structure(id) {
                let at = st.at;
                let _ = server::move_structure(id, Vec3::new(at.x, (at.y - 0.5).round() + 0.5, at.z), Turn::NONE, 0);
            }
            contraption::land(c, id);
        } else if crate::away::wait_for(&k, &uuid) {
            c.elevator_orphans.push((k, uuid));
        }
    }
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == PULLEY && n != PULLEY {
        if let Some(e) = c.elevators.remove(&k) {
            if let Some(r) = e.run {
                put_down(c, &r);
                c.columns.remove(&r.column);
            }
        }
        delete_thing(&k);
    }
    if n == PULLEY && !c.elevators.contains_key(&k) {
        c.elevators.insert(k, Elevator::default());
        save(c, &k);
    }
    if o == CONTACT && n != CONTACT {
        c.contacts.remove(&k);
        delete_thing(&k);
        let _ = server::set_redstone_output(pos, 0);
        // The one it faced loses its signal.
        if let Some(f) = world::prop(old, "facing").and_then(Dir::from_name) {
            c.contacts_dirty.insert((k.0, k.1.offset(f)));
        }
    }
    if n == CONTACT && !c.contacts.contains(&k) {
        c.contacts.insert(k);
        save_thing(&k, "contact", String::new());
        c.contacts_dirty.insert(k);
        if let Some(f) = world::prop(new, "facing").and_then(Dir::from_name) {
            c.contacts_dirty.insert((k.0, k.1.offset(f)));
        }
    }
    if o == FLOOR && n != FLOOR {
        delete_thing(&k);
    }
}

pub fn load_contact(c: &mut Create, k: Key) {
    c.contacts.insert(k);
    c.contacts_dirty.insert(k);
}

/// Sets the cabin moving to a floor: a floor contact at `pos` was powered or used.
pub fn call(c: &mut Create, pos: BlockPos) -> bool {
    let k = state::key(&pos);
    let Some(e) = c.columns.get(&(k.0, k.1.x, k.1.z)).copied() else { return false };
    if let Some(el) = c.elevators.get_mut(&e) {
        el.target = Some(k.1.y);
        if let Some(r) = el.run.as_mut() {
            r.arrived = false;
        }
        return true;
    }
    false
}

/// `ElevatorPulleyBlockEntity.clicked`: picks the cabin up, or puts it down.
pub fn clicked(c: &mut Create, player: &Player, k: Key) -> bool {
    let Some(e) = c.elevators.get(&k).cloned() else { return false };
    if let Some(r) = e.run {
        put_down(c, &r);
        c.columns.remove(&r.column);
        if let Some(e) = c.elevators.get_mut(&k) {
            e.run = None;
            e.target = None;
        }
        save(c, &k);
        return true;
    }
    let res = assemble(c, k);
    let msg = match &res {
        Ok(()) => "§6Elevator Pulley§7: §acabin picked up".to_string(),
        Err(e) => format!("§6Elevator Pulley§7: §c{e}"),
    };
    server::send_action_bar(player.id, &msg);
    if let Some(el) = c.elevators.get_mut(&k) {
        el.problem = res.err();
    }
    save(c, &k);
    true
}

fn put_down(c: &mut Create, r: &Run) {
    let shift = (r.y - r.from).round();
    let _ = server::move_structure(r.id, Vec3::new(r.at.x, r.at.y + shift, r.at.z), Turn::NONE, 0);
    contraption::land(c, r.id);
}

/// `ElevatorPulleyBlockEntity.assemble` with `ElevatorContraption`: the cabin is the first
/// block below the pulley and what is joined to it, with exactly one redstone contact
/// facing sideways.
fn assemble(c: &mut Create, k: Key) -> Result<(), String> {
    let speed = if c.parts.get(&k).is_some_and(|e| e.part.kind == Kind::ElevatorPulley) { c.speed_at(&k) } else { 0.0 };
    if speed == 0.0 {
        return Err("its shaft does not turn".into());
    }
    let mut i = 1;
    while i <= MAX_ROPE && !contraption::needs_moving(&contraption::block(k.0, k.1.add(0, -i, 0))) {
        i += 1;
    }
    if i > MAX_ROPE {
        return Err("nothing hangs below it".into());
    }
    let anchor = k.1.add(0, -i, 0);
    let blocks = contraption::gather(c, k.0, &[anchor], None, &HashSet::from([k.1]))?;
    let contacts: Vec<(Pos, Dir)> = blocks
        .iter()
        .filter_map(|p| {
            let s = contraption::block(k.0, *p);
            let f = world::prop(&s, "facing").and_then(Dir::from_name)?;
            (world::id(&s) == CONTACT && f != Dir::Up && f != Dir::Down).then_some((*p, f))
        })
        .collect();
    let (cp, cf) = match contacts.as_slice() {
        [] => return Err("the cabin needs a redstone contact on a side".into()),
        [one] => *one,
        _ => return Err("the cabin has more than one redstone contact".into()),
    };
    let wall = cp.offset(cf);
    let column = (k.0, wall.x, wall.z);
    if c.columns.get(&column).is_some_and(|o| *o != k) {
        return Err("another elevator runs along that wall".into());
    }
    let id = contraption::lift(c, k.0, &blocks, anchor)?;
    let at = state::block_pos(&(k.0, anchor)).center();
    let y = cp.y as f64;
    c.columns.insert(column, k);
    if let Some(e) = c.elevators.get_mut(&k) {
        e.run = Some(Run { id, at, from: y, y, v: 0.0, column, arrived: true, moving: blocks });
        e.target = Some(cp.y);
    }
    Ok(())
}

/// `getMovementSpeed`: towards the target, no faster than the shaft allows, speeding up
/// and slowing down gently.
pub fn step(diff: f32, rpm: f32, prev: f32) -> f32 {
    let most = (rpm * 2.0 / 512.0).clamp(-1.99, 1.99).abs();
    let acc = 0.0075 + (0.0175 - 0.0075) * most;
    let brake = (2.0 * diff.abs() * acc).sqrt();
    diff.clamp(-most, most).clamp(prev - acc, prev + acc).clamp(-brake, brake)
}

fn pulse(c: &mut Create, pos: BlockPos) {
    let _ = server::set_redstone_output(pos, 15);
    c.pulses.insert(state::key(&pos), c.tick + PULSE);
}

pub fn tick(c: &mut Create) {
    if !c.elevator_orphans.is_empty() && c.tick > 40 {
        restore(c);
    }
    let keys: Vec<Key> = c.elevators.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let Some(e) = c.elevators.get(&k).cloned() else { continue };
        let Some(mut r) = e.run else { continue };
        if crate::away::any([r.id]) {
            continue;
        }
        let speed = if c.parts.get(&k).is_some_and(|p| p.part.kind == Kind::ElevatorPulley) { c.speed_at(&k) } else { 0.0 };
        let target = e.target.map(|t| t as f64).unwrap_or(r.y.round());
        let diff = (target - r.y) as f32;
        let before = r.y;
        let was = r.arrived;
        if !r.arrived {
            r.v = if speed == 0.0 { 0.0 } else { step(diff, speed, r.v) };
            r.y += r.v as f64;
            r.arrived = (target - r.y).abs() < 0.5;
        } else {
            // `tick`: settles onto the floor.
            let d = target - r.y;
            r.y += if d.abs() > 1.0 / 128.0 { d * 0.25 } else { d };
            r.v = 0.0;
        }
        if r.arrived && !was {
            let floor = BlockPos::in_dimension(r.at.dimension, r.column.1, target as i32, r.column.2);
            if world::id(&server::get_block(floor)) == FLOOR {
                pulse(c, floor);
            }
        }
        if r.y != before {
            let shift = r.y - r.from;
            let _ = server::move_structure(r.id, Vec3::new(r.at.x, r.at.y + shift, r.at.z), Turn::NONE, 1);
            let rounded = shift.round() as i32;
            let set: HashSet<Pos> = r.moving.iter().map(|q| q.add(0, rounded, 0)).collect();
            contraption::carry(k.0, &contraption::tops(&set), Dir::Up, r.y - before);
            if c.tick % 2 == 0 {
                contraption::act(r.id);
            }
        }
        if let Some(e) = c.elevators.get_mut(&k) {
            e.run = Some(r);
        }
    }
    // Contacts: pairs facing each other give a signal; pulses run out.
    let touched: Vec<BlockPos> = TOUCHED.with(|t| std::mem::take(&mut *t.borrow_mut()));
    for p in touched {
        if c.contacts.contains(&state::key(&p)) {
            pulse(c, p);
        }
    }
    let ended: Vec<Key> = c.pulses.iter().filter(|(_, until)| **until <= c.tick).map(|(k, _)| *k).collect();
    for k in ended {
        c.pulses.remove(&k);
        c.contacts_dirty.insert(k);
        if !c.contacts.contains(&k) {
            let _ = server::set_redstone_output(state::block_pos(&k), 0);
        }
    }
    for k in std::mem::take(&mut c.contacts_dirty) {
        if !c.contacts.contains(&k) || c.pulses.contains_key(&k) || !world::loaded(&k) {
            continue;
        }
        let s = contraption::block(k.0, k.1);
        let paired = world::prop(&s, "facing").and_then(Dir::from_name).is_some_and(|f| {
            let o = contraption::block(k.0, k.1.offset(f));
            world::id(&o) == CONTACT && world::prop(&o, "facing").and_then(Dir::from_name) == Some(f.opposite())
        });
        let _ = server::set_redstone_output(state::block_pos(&k), if paired { 15 } else { 0 });
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let e = c.elevators.get(k)?;
    Some(match (&e.run, &e.problem) {
        (Some(r), _) if r.arrived => format!("§acabin at §f{}", r.y.round() as i32),
        (Some(r), _) => format!("§amoving §7to §f{} §7({:.2} blocks a tick)", e.target.unwrap_or(0), r.v.abs()),
        (None, Some(p)) => format!("§c{p}"),
        _ => "§fidle §7(use with an empty hand to pick the cabin up)".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_up_and_slows_down() {
        // 64 RPM: at most a quarter block a tick; it gains at most about 0.01 a tick.
        let v = step(10.0, 64.0, 0.0);
        assert!(v > 0.0 && v < 0.011);
        assert!((step(10.0, 64.0, 0.25) - 0.25).abs() < 1e-6);
        // Close to the floor it brakes.
        assert!(step(0.05, 64.0, 0.25) < 0.05);
        assert!(step(-3.0, 64.0, 0.0) < 0.0);
    }
}
