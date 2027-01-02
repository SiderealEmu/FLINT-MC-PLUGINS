//! The mechanical piston (`content/contraptions/piston`).
//!
//! Extension poles behind the piston say how far it reaches. Turned, it picks up its poles,
//! its head and the blocks in front of the head (`PistonContraption`) and moves them out,
//! or back in (a sticky piston pulls the block on its head along), at Create's speed: a
//! 512th of the speed in blocks a tick, at most about half a block. It stops at the end, at
//! a block in the way or when the shaft stops, and puts everything down there.

use crate::contraption;
use crate::kinetics::{Axis, Dir, Kind, Pos};
use crate::lost::Stray;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const POLE: &str = "create:piston_extension_pole";
pub const HEAD: &str = "create:mechanical_piston_head";
/// `maxPistonPoles`.
const MAX_POLES: i32 = 64;

/// A move under way: the structures and how far it goes.
#[derive(Clone, Debug)]
pub struct Run {
    /// The poles and head, and what they push or pull (if anything).
    pub arm: i32,
    pub load: Option<i32>,
    /// Where each structure started (the middle of the block it turns round), and the
    /// extension then.
    pub arm_at: Location,
    pub load_at: Option<Location>,
    pub from: f32,
    /// Blocks a tick (out when positive), and the extension it stops at.
    pub v: f32,
    pub limit: f32,
    /// How many poles it has.
    pub poles: i32,
}

#[derive(Clone, Debug)]
pub struct Piston {
    pub facing: Dir,
    pub sticky: bool,
    /// How far out the head is.
    pub offset: f32,
    pub run: Option<Run>,
    /// The speed it last tried to start at (a piston that cannot move tries again only
    /// once its speed changes, as Create's `assembleNextTick` does).
    pub tried: f32,
    /// Why it last could not start.
    pub problem: Option<String>,
}

pub fn is_piston(id: &str) -> bool {
    matches!(id, "create:mechanical_piston" | "create:sticky_mechanical_piston")
}

fn save(c: &Create, k: &Key) {
    if let Some(p) = c.pistons.get(k) {
        // (Of a move under way: where it will stop.)
        let offset = p.run.as_ref().map(|r| r.limit).unwrap_or(p.offset);
        let run = p.run.as_ref().map(|r| format!("{}|{}|{}|{}", r.poles, contraption::uuid(r.arm), r.load.map(contraption::uuid).unwrap_or_default(), r.from)).unwrap_or_default();
        save_thing(k, "piston", format!("{}|{}|{}|{}", p.facing.name(), p.sticky as u8, offset, run));
    }
}

/// A move that was under way when the server stopped.
#[derive(Clone, Debug)]
pub struct Orphan {
    pub k: Key,
    pub poles: i32,
    /// The uuids of its structures (the second one empty if it pushed nothing).
    pub arm: String,
    pub load: String,
    /// The extension it started from and the one it was going to.
    pub from: f32,
    pub limit: f32,
}

/// Saved pistons; one that was moving when the server stopped goes on from where it was.
pub fn load(c: &mut Create, k: Key, data: &str) {
    let p: Vec<&str> = data.split('|').collect();
    let Some(facing) = p.first().and_then(|s| Dir::from_name(s)) else { return };
    let offset: f32 = p.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    c.pistons.insert(k, Piston { facing, sticky: p.get(1) == Some(&"1"), offset, run: None, tried: 0.0, problem: None });
    let poles: i32 = p.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
    let (arm, load) = (p.get(4).copied().unwrap_or(""), p.get(5).copied().unwrap_or(""));
    if poles > 0 {
        // (Until 0.1.26 it was not saved where it came from.)
        let from = p.get(6).and_then(|s| s.parse().ok()).unwrap_or(if offset > 0.0 { 0.0 } else { poles as f32 });
        c.piston_orphans.push(Orphan { k, poles, arm: arm.to_string(), load: load.to_string(), from, limit: offset });
    }
}

/// After a restart: what was moving is put down on the nearest block, and goes on from there
/// with its shaft.
pub fn restore(c: &mut Create) {
    for o in std::mem::take(&mut c.piston_orphans) {
        let Some(p) = c.pistons.get(&o.k).cloned() else { continue };
        let (arm, load) = (contraption::find(&o.arm), contraption::find(&o.load));
        // (One wait for both: two would take turns for ever.)
        let missing = if arm.is_none() { Some(&o.arm) } else { Some(&o.load).filter(|u| load.is_none() && !u.is_empty()) };
        if missing.is_some_and(|u| crate::away::wait_for(&o.k, u)) {
            for id in arm.into_iter().chain(load) {
                let _ = server::drive_structure(id, StructureMotion::STILL);
            }
            c.piston_orphans.push(o);
            continue;
        }
        if let Some(arm) = arm {
            resume(c, o.k, arm, load, o.poles, (o.from.min(o.limit), o.from.max(o.limit)));
            continue;
        }
        // The world is from before a crash: the arm stands in it, or has gone with its land.
        if let Some(id) = load {
            contraption::put_down_near(c, id);
        }
        let (front, back) = standing(c, &o.k, &p);
        if front + back == 0 {
            for q in (1..=o.poles).map(|i| state::block_pos(&(o.k.0, at(&o.k, p.facing, -i)))) {
                if contraption::needs_moving(&server::get_block(q)) {
                    let _ = server::drop_item(&ItemStack::new(POLE, 1), q.center());
                } else {
                    let _ = server::set_block(q, &format!("{POLE}[facing={}]", p.facing.name()));
                }
            }
        }
        if let Some(p) = c.pistons.get_mut(&o.k) {
            p.offset = front as f32;
        }
        save(c, &o.k);
    }
}

/// How many poles stand in front (with the head) and behind.
fn standing(c: &Create, k: &Key, p: &Piston) -> (i32, i32) {
    extensions(c, k, &Piston { offset: 1.0, ..p.clone() }).unwrap_or((0, 0))
}

/// Takes an arm and its load that are somewhere on their way: both are put down on the nearest
/// block between `least` and `most` (`tick` does that, as often as it takes).
fn resume(c: &mut Create, k: Key, arm: i32, load: Option<i32>, poles: i32, (least, most): (f32, f32)) {
    let Some(f) = c.pistons.get(&k).map(|p| p.facing) else { return };
    let arm_at = state::block_pos(&k).center();
    let Some(n) = contraption::come(arm, &arm_at, f) else { return };
    let limit = contraption::nearest_room(&k, f, load, n, least, most);
    // (The load begins right in front of the head.)
    let load_at = load.map(|_| state::block_pos(&(k.0, at(&k, f, 1))).center());
    for id in load.into_iter().chain([arm]) {
        let _ = server::drive_structure(id, StructureMotion::STILL);
    }
    if let Some(p) = c.pistons.get_mut(&k) {
        p.offset = n;
        p.run = Some(Run { arm, load, arm_at, load_at, from: 0.0, v: 0.0, limit, poles });
    }
    save(c, &k);
}

/// An arm nobody knows of goes back to its piston, if that has none (lost.rs).
pub fn take_back(c: &mut Create, s: &Stray, strays: &[Stray]) -> bool {
    let Some(f) = world::prop(&s.middle, "facing").and_then(Dir::from_name) else { return false };
    let poles = server::structure_blocks(s.id).len() as i32 - 1;
    let here = crate::lost::block_of(&s.at);
    let Some(k) = (0..=poles + 1).map(|i| (here.0, here.1.offset_by(f, -i))).find(|k| {
        c.pistons.get(k).is_some_and(|p| {
            let (a, b) = (state::block_pos(k).center(), &s.at);
            let off = [(a.x - b.x, f.axis() == Axis::X), (a.y - b.y, f.axis() == Axis::Y), (a.z - b.z, f.axis() == Axis::Z)];
            p.facing == f && p.run.is_none() && off.iter().all(|(d, along)| *along || d.abs() < 0.01) && standing(c, k, p) == (0, 0)
        })
    }) else {
        return false;
    };
    c.piston_orphans.retain(|o| o.k != k);
    resume(c, k, s.id, crate::lost::beside(strays, &s.at, f), poles, (0.0, poles as f32));
    true
}

/// Holds what moves: the plugin stops, and nobody would stop it at its end.
pub fn hold_all(c: &Create) {
    for r in c.pistons.values().filter_map(|p| p.run.as_ref()) {
        for id in r.load.into_iter().chain([r.arm]) {
            let _ = server::drive_structure(id, StructureMotion::STILL);
        }
    }
}

/// `MechanicalPistonBlockEntity.getMovementSpeed`: out is positive.
pub fn movement(speed: f32, facing: Dir) -> f32 {
    let v = (speed / 512.0).clamp(-0.49, 0.49);
    let step = if facing.positive() { 1.0 } else { -1.0 };
    let modifier = step * if facing.axis() == crate::kinetics::Axis::Z { -1.0 } else { 1.0 };
    v * -modifier
}

fn at(k: &Key, facing: Dir, n: i32) -> Pos {
    let (x, y, z) = facing.normal();
    k.1.add(x * n, y * n, z * n)
}

/// A block changed: pistons come and go; breaking a pole or the head of an extended
/// piston takes the rest of its extension with it (`PistonExtensionPoleBlock`).
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if is_piston(o) && !is_piston(n) {
        if let Some(p) = c.pistons.remove(&k) {
            if let Some(r) = p.run {
                // Its blocks are put down where they are.
                if let Some(id) = r.load {
                    contraption::land(c, id);
                }
                server::remove_entity(r.arm);
            } else if p.offset > 0.0 {
                for i in 1..=p.offset as i32 {
                    let q = state::block_pos(&(k.0, at(&k, p.facing, i)));
                    let s = world::id(&server::get_block(q)).to_string();
                    if s == POLE || s == HEAD {
                        server::break_block(q, s == POLE);
                    }
                }
            }
        }
        delete_thing(&k);
    }
    if is_piston(n) && !c.pistons.contains_key(&k) {
        let facing = world::prop(new, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
        c.pistons.insert(k, Piston { facing, sticky: n.contains("sticky"), offset: 0.0, run: None, tried: 0.0, problem: None });
        save(c, &k);
    }
    if (o == POLE || o == HEAD) && n != o {
        // Whose extension was it?
        let owner = c.pistons.iter().find(|(pk, p)| {
            p.run.is_none() && p.offset > 0.0 && pk.0 == k.0 && (1..=p.offset as i32).any(|i| at(pk, p.facing, i) == k.1)
        });
        if let Some((pk, p)) = owner.map(|(a, b)| (*a, b.clone())) {
            for i in 1..=p.offset as i32 {
                let q = state::block_pos(&(k.0, at(&pk, p.facing, i)));
                let s = world::id(&server::get_block(q)).to_string();
                if q != pos && (s == POLE || s == HEAD) {
                    server::break_block(q, s == POLE);
                }
            }
            if let Some(p) = c.pistons.get_mut(&pk) {
                p.offset = 0.0;
            }
            save(c, &pk);
        }
    }
}

/// `PistonContraption.collectExtensions`: the poles in front (with the head) and behind.
fn extensions(c: &Create, k: &Key, p: &Piston) -> Result<(i32, i32), String> {
    let pole_on_axis = |s: &str| world::id(s) == POLE && world::prop(s, "facing").and_then(Dir::from_name).is_some_and(|d| d.axis() == p.facing.axis());
    let mut front = 0;
    if p.offset > 0.0 {
        let mut i = 1;
        loop {
            let s = contraption::block(k.0, at(k, p.facing, i));
            if world::id(&s) == HEAD && world::prop(&s, "facing").and_then(Dir::from_name) == Some(p.facing) {
                front = i;
                break;
            }
            if !pole_on_axis(&s) || i > MAX_POLES {
                break;
            }
            i += 1;
        }
    }
    let mut back = 0;
    while pole_on_axis(&contraption::block(k.0, at(k, p.facing, -(back + 1)))) {
        back += 1;
        if front + back > MAX_POLES {
            return Err("too many extension poles".into());
        }
    }
    let _ = c;
    if front + back == 0 {
        return Err("no extension poles behind it".into());
    }
    Ok((front, back))
}

/// Starts moving at `v` blocks a tick (`assemble`).
fn assemble(c: &mut Create, k: Key, v: f32) -> Result<(), String> {
    let mut p = c.pistons.get(&k).cloned().ok_or("gone")?;
    if c.killed && p.offset == 0.0 {
        // The world may be from a time when it was out.
        p.offset = standing(c, &k, &p).0 as f32;
    }
    let (front, back) = extensions(c, &k, &p)?;
    let range = front + back;
    p.offset = front as f32;
    if (v > 0.0 && front >= range) || (v < 0.0 && front <= 0) {
        c.pistons.insert(k, p);
        return Ok(());
    }
    let f = p.facing;
    let d = if v > 0.0 { f } else { f.opposite() };
    // The arm: the head where it is, the poles in a line behind it through the piston.
    let arm: Vec<Pos> = (0..=range).map(|i| at(&k, f, front - i)).collect();
    let mut anchors: HashSet<Pos> = arm.iter().copied().collect();
    anchors.insert(k.1);
    let face = at(&k, f, front + 1);
    let load = if v > 0.0 || p.sticky {
        let s = contraption::block(k.0, face);
        if contraption::needs_moving(&s) && (!contraption::brittle(&s) || world::id(&s).ends_with("_carpet")) {
            contraption::gather(c, k.0, &[face], Some(d), &anchors)?
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    let mut moving: HashSet<Pos> = load.iter().copied().collect();
    moving.extend(arm.iter().filter(|q| **q != k.1));
    let most = if v > 0.0 { range - front } else { front };
    let through = HashSet::from([k.1]);
    let free = contraption::free_travel(k.0, &moving, d, most, &through);
    if free == 0 {
        return Err("blocked".into());
    }
    let limit = if v > 0.0 { front + free } else { front - free } as f32;
    // Take the poles and head out of the world; they go on as a structure. (It counts as
    // retracted meanwhile, so their going breaks nothing else.)
    if let Some(p) = c.pistons.get_mut(&k) {
        p.offset = 0.0;
    }
    for q in arm.iter().filter(|q| **q != k.1) {
        let _ = server::set_block(state::block_pos(&(k.0, *q)), "minecraft:air");
    }
    let blocks: Vec<StructureBlock> = (0..=range)
        .map(|i| {
            let (x, y, z) = f.normal();
            let id = if i == 0 { format!("{HEAD}[facing={}]", f.name()) } else { format!("{POLE}[facing={}]", f.name()) };
            StructureBlock::new(-x * i, -y * i, -z * i, &id)
        })
        .collect();
    let arm_at = state::block_pos(&(k.0, at(&k, f, front))).center();
    let arm_id = server::spawn_structure(&blocks, arm_at)?;
    server::set_structure_solid(arm_id, true)?;
    let (load_id, load_at) = if load.is_empty() {
        (None, None)
    } else {
        match contraption::lift(c, k.0, &load, load[0]) {
            Ok(id) => (Some(id), Some(state::block_pos(&(k.0, load[0])).center())),
            Err(e) => {
                server::remove_entity(arm_id);
                place_arm(&k, f, front, range);
                return Err(e);
            }
        }
    };
    contraption::drive(arm_id, f, v as f64);
    if let Some(id) = load_id {
        contraption::drive(id, f, v as f64);
    }
    server::play_sound("minecraft:block.piston.extend", state::block_pos(&k).center(), 0.3, 0.7, None);
    p.run = Some(Run { arm: arm_id, load: load_id, arm_at, load_at, from: front as f32, v, limit, poles: range });
    p.problem = None;
    c.pistons.insert(k, p);
    save(c, &k);
    Ok(())
}

/// Puts the poles and head down for an extension of `n` (the head inside the piston when
/// it is 0, and so not put down).
fn place_arm(k: &Key, f: Dir, n: i32, poles: i32) {
    for i in 0..=poles {
        let q = at(k, f, n - i);
        if q == k.1 {
            continue;
        }
        // What came in its way meanwhile drops.
        let b = state::block_pos(&(k.0, q));
        let here = server::get_block(b);
        if contraption::needs_moving(&here) && !matches!(world::id(&here), POLE | HEAD) {
            server::break_block(b, true);
        }
        let id = if i == 0 { format!("{HEAD}[facing={}]", f.name()) } else { format!("{POLE}[facing={}]", f.name()) };
        let _ = server::set_block(state::block_pos(&(k.0, q)), &id);
    }
}

/// Stops at extension `n`, puts everything down there (`disassemble`).
fn finish(c: &mut Create, k: Key, n: i32) -> bool {
    let Some(p) = c.pistons.get(&k).cloned() else { return true };
    let Some(r) = p.run.clone() else { return true };
    let f = p.facing;
    let (x, y, z) = f.normal();
    let shift = n as f64 - r.from as f64;
    let to = |l: &Location| Vec3::new(l.x + x as f64 * shift, l.y + y as f64 * shift, l.z + z as f64 * shift);
    if let (Some(id), Some(l)) = (r.load, r.load_at.as_ref())
        && contraption::settles(id, to(l))
    {
        let _ = server::move_structure(r.arm, to(&r.arm_at), Turn::NONE, 2);
        if let Some(run) = c.pistons.get_mut(&k).and_then(|p| p.run.as_mut()) {
        run.v = 0.0;
        run.limit = n as f32;
        }
        return false;
    }
    let _ = server::move_structure(r.arm, to(&r.arm_at), Turn::NONE, 0);
    if let (Some(id), Some(l)) = (r.load, r.load_at.as_ref()) {
        let _ = server::move_structure(id, to(l), Turn::NONE, 0);
        if !contraption::land(c, id) {
            // Something got in the way: try again next tick.
            let _ = server::drive_structure(id, StructureMotion::STILL);
            let _ = server::drive_structure(r.arm, StructureMotion::STILL);
            if let Some(p) = c.pistons.get_mut(&k) {
                if let Some(run) = p.run.as_mut() {
                    run.v = 0.0;
                    run.limit = n as f32;
                }
                p.offset = n as f32;
            }
            return false;
        }
    }
    place_arm(&k, f, n, r.poles);
    server::remove_entity(r.arm);
    if let Some(p) = c.pistons.get_mut(&k) {
        p.run = None;
        p.offset = n as f32;
    }
    server::play_sound("minecraft:block.piston.contract", state::block_pos(&k).center(), 0.3, 0.7, None);
    save(c, &k);
    true
}

/// Each tick: pistons start, move and stop with their shaft.
pub fn tick(c: &mut Create) {
    if !c.piston_orphans.is_empty() && c.tick > 40 {
        restore(c);
    }
    let keys: Vec<Key> = c.pistons.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let speed = if c.parts.get(&k).is_some_and(|e| e.part.kind == Kind::Piston || e.part.kind == Kind::StickyPiston) { c.speed_at(&k) } else { 0.0 };
        let Some(p) = c.pistons.get(&k).cloned() else { continue };
        if crate::away::any(p.run.iter().flat_map(|r| std::iter::once(r.arm).chain(r.load))) || c.piston_orphans.iter().any(|o| o.k == k) {
            continue;
        }
        let v = movement(speed, p.facing);
        match &p.run {
            None => {
                if v != 0.0 && v != p.tried {
                    let res = assemble(c, k, v);
                    if let Some(p) = c.pistons.get_mut(&k) {
                        p.tried = v;
                        p.problem = res.err();
                    }
                } else if v == 0.0 {
                    if let Some(p) = c.pistons.get_mut(&k) {
                        p.tried = 0.0;
                    }
                }
            }
            Some(r) => {
                let offset = contraption::come(r.arm, &r.arm_at, p.facing).map_or(p.offset, |n| r.from + n);
                if r.v == 0.0 {
                    // Waiting for room to be put down.
                    finish(c, k, r.limit as i32);
                    continue;
                }
                if v == 0.0 || v.signum() != r.v.signum() {
                    // The shaft stopped or turned round: put it down on the nearest block
                    // (then it starts again the other way).
                    let n = offset.round() as i32;
                    let n = if r.v > 0.0 { n.min(r.limit as i32) } else { n.max(r.limit as i32) };
                    finish(c, k, n);
                    if let Some(p) = c.pistons.get_mut(&k) {
                        p.tried = 0.0;
                    }
                    continue;
                }
                // A storage interface on it holds it while it trades.
                let ids: Vec<i32> = std::iter::once(r.arm).chain(r.load).collect();
                if crate::interfaces::pause(&ids, p.facing, v as f64) {
                    continue;
                }
                if v != r.v {
                    contraption::drive(r.arm, p.facing, v as f64);
                    if let Some(id) = r.load {
                        contraption::drive(id, p.facing, v as f64);
                    }
                }
                let next = offset + v;
                let done = if v > 0.0 { next >= r.limit } else { next <= r.limit };
                if let (Some(id), true) = (r.load, c.tick % 2 == 0 && !done) {
                    contraption::act(id);
                }
                if done {
                    finish(c, k, r.limit as i32);
                } else if let Some(p) = c.pistons.get_mut(&k) {
                    p.offset = next;
                    if let Some(run) = p.run.as_mut() {
                        run.v = v;
                    }
                }
            }
        }
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let p = c.pistons.get(k)?;
    let state = match (&p.run, &p.problem) {
        (Some(r), _) => format!("§amoving §7{} §f{:.2} §7blocks a tick", if r.v > 0.0 { "out" } else { "in" }, r.v.abs()),
        (None, Some(e)) => format!("§c{e}"),
        (None, None) if p.offset > 0.0 => "§fextended".to_string(),
        _ => "§fretracted".to_string(),
    };
    Some(format!("§6{}§7: out §f{} §7| {state}", if p.sticky { "Sticky Mechanical Piston" } else { "Mechanical Piston" }, p.offset.round() as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed() {
        // Positive speed pulls an east-facing piston in and pushes a south-facing one out.
        assert_eq!(movement(64.0, Dir::East), -0.125);
        assert_eq!(movement(64.0, Dir::South), 0.125);
        assert_eq!(movement(-64.0, Dir::Up), 0.125);
        assert_eq!(movement(256.0, Dir::Down), 0.49);
    }
}
