//! The rope pulley (`content/contraptions/pulley`).
//!
//! Turned one way it lets its rope down, turned the other it winds it in, a 512th of the
//! speed in blocks a tick (at most about half a block). The magnet at the end of the rope
//! takes along the block under it and whatever is glued, stuck or held by a chassis to that
//! (`PulleyContraption`); with nothing under it the rope goes down until it meets
//! something, and picks that up. It stops at the top, at a block in the way or when the shaft
//! stops, and puts its load down there with the rope hanging above it.

use crate::contraption;
use crate::kinetics::{Dir, Kind, Pos};
use crate::lost::Stray;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const ROPE: &str = "create:rope";
pub const MAGNET: &str = "create:pulley_magnet";
/// `maxRopeLength`.
const MAX_ROPE: i32 = 384;

#[derive(Clone, Debug)]
pub struct Run {
    pub magnet: i32,
    pub load: Option<i32>,
    pub magnet_at: Location,
    pub load_at: Option<Location>,
    pub from: f32,
    /// Blocks a tick (down when positive), and the length it stops at.
    pub v: f32,
    pub limit: f32,
}

#[derive(Clone, Debug)]
pub struct Pulley {
    /// How far down the magnet is (0: in the pulley).
    pub offset: f32,
    pub run: Option<Run>,
    pub tried: f32,
    pub problem: Option<String>,
}

pub fn is_pulley(id: &str) -> bool {
    id == "create:rope_pulley"
}

fn below(k: &Key, n: i32) -> Pos {
    k.1.add(0, -n, 0)
}

fn save(c: &Create, k: &Key) {
    if let Some(p) = c.pulleys.get(k) {
        let offset = p.run.as_ref().map(|r| r.limit).unwrap_or(p.offset);
        let run = p.run.as_ref().map(|r| format!("{}|{}|{}", contraption::uuid(r.magnet), r.load.map(contraption::uuid).unwrap_or_default(), r.from)).unwrap_or_default();
        save_thing(k, "pulley", format!("{offset}|{run}"));
    }
}

/// A move that was under way when the server stopped: the uuids of its structures, and the rope's
/// length it started from and was going to.
#[derive(Clone, Debug)]
pub struct Orphan {
    pub k: Key,
    pub magnet: String,
    pub load: String,
    pub from: f32,
    pub limit: f32,
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let p: Vec<&str> = data.split('|').collect();
    let offset: f32 = p.first().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    c.pulleys.insert(k, Pulley { offset, run: None, tried: 0.0, problem: None });
    let (magnet, load) = (p.get(1).copied().unwrap_or(""), p.get(2).copied().unwrap_or(""));
    if !magnet.is_empty() {
        // (Until 0.1.26 it was not saved where it came from.)
        let from = p.get(3).and_then(|s| s.parse().ok()).unwrap_or(if offset > 0.0 { 0.0 } else { MAX_ROPE as f32 });
        c.pulley_orphans.push(Orphan { k, magnet: magnet.to_string(), load: load.to_string(), from, limit: offset });
    }
}

/// After a restart: the load is put down on the nearest block with the rope above it, and goes
/// on from there with its shaft.
fn restore(c: &mut Create) {
    for o in std::mem::take(&mut c.pulley_orphans) {
        if !c.pulleys.contains_key(&o.k) {
            continue;
        }
        let (magnet, load) = (contraption::find(&o.magnet), contraption::find(&o.load));
        // (One wait for both: two would take turns for ever.)
        let missing = if magnet.is_none() { Some(&o.magnet) } else { Some(&o.load).filter(|u| load.is_none() && !u.is_empty()) };
        if missing.is_some_and(|u| crate::away::wait_for(&o.k, u)) {
            for id in magnet.into_iter().chain(load) {
                let _ = server::drive_structure(id, StructureMotion::STILL);
            }
            c.pulley_orphans.push(o);
            continue;
        }
        if let Some(magnet) = magnet {
            resume(c, o.k, magnet, load, (o.from.min(o.limit), o.from.max(o.limit)));
            continue;
        }
        // The world is from before a crash: as much rope is out as hangs there.
        if let Some(id) = load {
            contraption::put_down_near(c, id);
        }
        let n = hanging(&o.k);
        if n > 0 {
            hang(&o.k, n, n);
        }
        if let Some(p) = c.pulleys.get_mut(&o.k) {
            p.offset = n as f32;
        }
        save(c, &o.k);
    }
}

/// How much rope hangs from it, the magnet with it.
fn hanging(k: &Key) -> i32 {
    (1..=MAX_ROPE).take_while(|i| matches!(world::id(&contraption::block(k.0, below(k, *i))), ROPE | MAGNET)).count() as i32
}

/// Takes a magnet and its load that are somewhere on their way: both are put down on the nearest
/// block between `least` and `most` (`tick` does that, as often as it takes).
fn resume(c: &mut Create, k: Key, magnet: i32, load: Option<i32>, (least, most): (f32, f32)) {
    let magnet_at = state::block_pos(&k).center();
    let Some(n) = contraption::come(magnet, &magnet_at, Dir::Down) else { return };
    let limit = contraption::nearest_room(&k, Dir::Down, load, n, least, most);
    // (The load begins right below the magnet.)
    let load_at = load.map(|_| state::block_pos(&(k.0, below(&k, 1))).center());
    for id in load.into_iter().chain([magnet]) {
        let _ = server::drive_structure(id, StructureMotion::STILL);
    }
    if let Some(p) = c.pulleys.get_mut(&k) {
        // (So that all rope below it goes.)
        p.offset = n.max(hanging(&k) as f32);
        p.run = Some(Run { magnet, load, magnet_at, load_at, from: 0.0, v: 0.0, limit });
    }
    save(c, &k);
}

/// A magnet nobody knows of goes back to its pulley, if that has none (lost.rs).
pub fn take_back(c: &mut Create, s: &Stray, strays: &[Stray]) -> bool {
    let here = crate::lost::block_of(&s.at);
    let Some(k) = (0..=MAX_ROPE).map(|i| (here.0, here.1.add(0, i, 0))).find(|k| c.pulleys.contains_key(k)) else { return false };
    let middle = state::block_pos(&k).center();
    if c.pulleys[&k].run.is_some() || (middle.x - s.at.x).abs() > 0.01 || (middle.z - s.at.z).abs() > 0.01 || world::id(&contraption::block(k.0, below(&k, hanging(&k)))) == MAGNET {
        return false;
    }
    c.pulley_orphans.retain(|o| o.k != k);
    resume(c, k, s.id, crate::lost::beside(strays, &s.at, Dir::Down), (0.0, MAX_ROPE as f32));
    true
}

/// Holds what moves: the plugin stops, and nobody would stop it at its end.
pub fn hold_all(c: &Create) {
    for r in c.pulleys.values().filter_map(|p| p.run.as_ref()) {
        for id in r.load.into_iter().chain([r.magnet]) {
            let _ = server::drive_structure(id, StructureMotion::STILL);
        }
    }
}

/// Puts rope down from the pulley to `n` blocks below it, the magnet last, and takes away
/// any rope below that down to `old`.
fn hang(k: &Key, old: i32, n: i32) {
    for i in 1..=n {
        let id = if i == n { MAGNET } else { ROPE };
        let q = state::block_pos(&(k.0, below(k, i)));
        let here = server::get_block(q);
        if !contraption::needs_moving(&here) || matches!(world::id(&here), ROPE | MAGNET) {
            let _ = server::set_block(q, id);
        }
    }
    for i in n + 1..=old {
        let q = state::block_pos(&(k.0, below(k, i)));
        if matches!(world::id(&server::get_block(q)), ROPE | MAGNET) {
            let _ = server::set_block(q, "minecraft:air");
        }
    }
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if is_pulley(o) && !is_pulley(n) {
        if let Some(p) = c.pulleys.remove(&k) {
            if let Some(r) = p.run {
                if let Some(id) = r.load {
                    contraption::land(c, id);
                }
                server::remove_entity(r.magnet);
            }
            // Its rope goes with it.
            let mut i = 1;
            while matches!(world::id(&contraption::block(k.0, below(&k, i))), ROPE | MAGNET) && i <= MAX_ROPE {
                let _ = server::set_block(state::block_pos(&(k.0, below(&k, i))), "minecraft:air");
                i += 1;
            }
        }
        delete_thing(&k);
    }
    if is_pulley(n) && !c.pulleys.contains_key(&k) {
        c.pulleys.insert(k, Pulley { offset: 0.0, run: None, tried: 0.0, problem: None });
        save(c, &k);
    }
}

/// `PulleyBlockEntity.assemble`.
fn assemble(c: &mut Create, k: Key, v: f32) -> Result<(), String> {
    // The rope already out.
    let mut n = 0;
    while n < MAX_ROPE && matches!(world::id(&contraption::block(k.0, below(&k, n + 1))), ROPE | MAGNET) {
        n += 1;
    }
    let range = (k.1.y - 1 - (-64)).clamp(0, MAX_ROPE);
    if (v > 0.0 && n >= range) || (v < 0.0 && n <= 0) {
        if let Some(p) = c.pulleys.get_mut(&k) {
            p.offset = n as f32;
        }
        return Ok(());
    }
    let anchor = below(&k, n + 1);
    let s = contraption::block(k.0, anchor);
    let rope: HashSet<Pos> = (0..=n).map(|i| below(&k, i)).collect();
    let load = if contraption::needs_moving(&s) && !contraption::brittle(&s) { contraption::gather(c, k.0, &[anchor], None, &rope)? } else { Vec::new() };
    let mut moving: HashSet<Pos> = load.iter().copied().collect();
    if n > 0 {
        moving.insert(below(&k, n));
    }
    let d = if v > 0.0 { Dir::Down } else { Dir::Up };
    let most = if v > 0.0 { range - n } else { n };
    let free = contraption::free_travel(k.0, &moving, d, most, &rope);
    if free == 0 {
        return Err("blocked".into());
    }
    let limit = if v > 0.0 { n + free } else { n - free } as f32;
    // The magnet goes on as a structure, the rope stays and is let out or taken in.
    let magnet_at = state::block_pos(&(k.0, below(&k, n))).center();
    if n > 0 {
        let _ = server::set_block(state::block_pos(&(k.0, below(&k, n))), "minecraft:air");
    }
    let magnet = server::spawn_structure(&[StructureBlock::new(0, 0, 0, MAGNET)], magnet_at)?;
    let (load_id, load_at) = if load.is_empty() {
        (None, None)
    } else {
        match contraption::lift(c, k.0, &load, anchor) {
            Ok(id) => (Some(id), Some(state::block_pos(&(k.0, anchor)).center())),
            Err(e) => {
                server::remove_entity(magnet);
                hang(&k, n, n);
                return Err(e);
            }
        }
    };
    contraption::drive(magnet, Dir::Down, v as f64);
    if let Some(id) = load_id {
        contraption::drive(id, Dir::Down, v as f64);
    }
    let p = c.pulleys.get_mut(&k).ok_or("gone")?;
    p.offset = n as f32;
    p.run = Some(Run { magnet, load: load_id, magnet_at, load_at, from: n as f32, v, limit });
    p.problem = None;
    save(c, &k);
    Ok(())
}

fn finish(c: &mut Create, k: Key, n: i32) -> bool {
    let Some(p) = c.pulleys.get(&k).cloned() else { return true };
    let Some(r) = p.run.clone() else { return true };
    let shift = n as f64 - r.from as f64;
    let to = |l: &Location| Vec3::new(l.x, l.y - shift, l.z);
    if let (Some(id), Some(l)) = (r.load, r.load_at.as_ref())
        && contraption::settles(id, to(l))
    {
        let _ = server::move_structure(r.magnet, to(&r.magnet_at), Turn::NONE, 2);
        if let Some(run) = c.pulleys.get_mut(&k).and_then(|p| p.run.as_mut()) {
            run.v = 0.0;
            run.limit = n as f32;
        }
        return false;
    }
    let _ = server::move_structure(r.magnet, to(&r.magnet_at), Turn::NONE, 0);
    if let (Some(id), Some(l)) = (r.load, r.load_at.as_ref()) {
        let _ = server::move_structure(id, to(l), Turn::NONE, 0);
        if !contraption::land(c, id) {
            let _ = server::drive_structure(id, StructureMotion::STILL);
            let _ = server::drive_structure(r.magnet, StructureMotion::STILL);
            if let Some(p) = c.pulleys.get_mut(&k) {
                if let Some(run) = p.run.as_mut() {
                    run.v = 0.0;
                    run.limit = n as f32;
                }
            }
            return false;
        }
    }
    server::remove_entity(r.magnet);
    let old = (p.offset.ceil() as i32).max(r.from as i32);
    hang(&k, old, n);
    if let Some(p) = c.pulleys.get_mut(&k) {
        p.run = None;
        p.offset = n as f32;
    }
    save(c, &k);
    true
}

pub fn tick(c: &mut Create) {
    if !c.pulley_orphans.is_empty() && c.tick > 40 {
        restore(c);
    }
    let keys: Vec<Key> = c.pulleys.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let speed = if c.parts.get(&k).is_some_and(|e| e.part.kind == Kind::RopePulley) { c.speed_at(&k) } else { 0.0 };
        let v = (speed / 512.0).clamp(-0.49, 0.49);
        let Some(mut p) = c.pulleys.get(&k).cloned() else { continue };
        if crate::away::any(p.run.iter().flat_map(|r| std::iter::once(r.magnet).chain(r.load))) || c.pulley_orphans.iter().any(|o| o.k == k) {
            continue;
        }
        let Some(r) = p.run.clone() else {
            if v != 0.0 && v != p.tried {
                let res = assemble(c, k, v);
                if let Some(p) = c.pulleys.get_mut(&k) {
                    p.tried = v;
                    p.problem = res.err();
                }
            } else if v == 0.0 {
                if let Some(p) = c.pulleys.get_mut(&k) {
                    p.tried = 0.0;
                }
            }
            continue;
        };
        if let Some(n) = contraption::come(r.magnet, &r.magnet_at, Dir::Down) {
            p.offset = r.from + n;
        }
        if r.v == 0.0 {
            finish(c, k, r.limit as i32);
            continue;
        }
        if v == 0.0 || v.signum() != r.v.signum() {
            let n = p.offset.round() as i32;
            let n = if r.v > 0.0 { n.min(r.limit as i32) } else { n.max(r.limit as i32) };
            finish(c, k, n);
            if let Some(p) = c.pulleys.get_mut(&k) {
                p.tried = 0.0;
            }
            continue;
        }
        let ids: Vec<i32> = std::iter::once(r.magnet).chain(r.load).collect();
        if crate::interfaces::pause(&ids, Dir::Down, v as f64) {
            continue;
        }
        if v != r.v {
            contraption::drive(r.magnet, Dir::Down, v as f64);
            if let Some(id) = r.load {
                contraption::drive(id, Dir::Down, v as f64);
            }
        }
        let next = p.offset + v;
        if p.offset < 200.0 && next >= 200.0 {
            crate::advancements::note(&k, "pulley_maxed");
        }
        // Rope above the magnet: let out as it goes down, wound in as it comes up.
        let (was, now) = (p.offset.floor() as i32, next.floor() as i32);
        if now > was {
            for i in was.max(1)..=now.min(r.limit as i32 - 1) {
                let q = state::block_pos(&(k.0, below(&k, i)));
                if world::is_air(&server::get_block(q)) {
                    let _ = server::set_block(q, ROPE);
                }
            }
        } else if now < was {
            for i in (now.max(0) + 1)..=was {
                let q = state::block_pos(&(k.0, below(&k, i)));
                if world::id(&server::get_block(q)) == ROPE {
                    let _ = server::set_block(q, "minecraft:air");
                }
            }
        }
        let done = if v > 0.0 { next >= r.limit } else { next <= r.limit };
        if let (Some(id), true) = (r.load, c.tick % 2 == 0 && !done) {
            contraption::act(id);
        }
        // With nothing on the magnet yet, it picks up what it meets (`lazyTick`).
        let meets = r.load.is_none() && v > 0.0 && {
            let s = contraption::block(k.0, below(&k, next.floor() as i32 + 1));
            contraption::needs_moving(&s) && !contraption::brittle(&s)
        };
        if done || meets {
            let n = if done { r.limit as i32 } else { next.floor() as i32 };
            finish(c, k, n);
            if meets {
                if let Some(p) = c.pulleys.get_mut(&k) {
                    p.tried = 0.0;
                }
            }
        } else if let Some(p) = c.pulleys.get_mut(&k) {
            p.offset = next;
            if let Some(run) = p.run.as_mut() {
                run.v = v;
            }
        }
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let p = c.pulleys.get(k)?;
    let state = match (&p.run, &p.problem) {
        (Some(r), _) => format!("§amoving §7{} §f{:.2} §7blocks a tick", if r.v > 0.0 { "down" } else { "up" }, r.v.abs()),
        (None, Some(e)) => format!("§c{e}"),
        _ => "§fstill".to_string(),
    };
    Some(format!("rope §f{} §7| {state}", p.offset.round() as i32))
}
