//! Gantries (`content/contraptions/gantry`, `content/kinetics/gantry`).
//!
//! A gantry carriage sits on a line of gantry shafts, facing away from them. When the shafts
//! turn, the carriage picks up itself and what is on its face (`GantryContraption`) and runs
//! along the line, a 512th of the shafts' speed in blocks a tick (`getPinionMovementSpeed`,
//! at most about half a block), until the line ends, something is in the way or the shafts
//! stop; then it puts everything down.

use crate::contraption;
use crate::kinetics::{Dir, Kind, Orient, Pos};
use crate::lost::Stray;
use crate::plugin::Create;
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const CARRIAGE: &str = "create:gantry_carriage";

#[derive(Clone, Debug)]
pub struct Run {
    pub id: i32,
    pub at: Location,
    pub shaft: Key,
    pub d: Dir,
    pub v: f32,
    pub moved: f32,
    pub limit: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Carriage {
    pub tried: f32,
    pub problem: Option<String>,
}

/// The gantry shaft a carriage sits on, and the way the shaft line runs.
fn shaft_under(c: &Create, k: &Key) -> Option<(Key, Dir)> {
    let f = world::prop(&contraption::block(k.0, k.1), "facing").and_then(Dir::from_name)?;
    let s = (k.0, k.1.offset(f.opposite()));
    match c.parts.get(&s)?.part {
        p if p.kind == Kind::GantryShaft => match p.orient {
            Orient::Facing(d) if d.axis() != f.axis() => Some((s, d)),
            _ => None,
        },
        _ => None,
    }
}

fn is_shaft(c: &Create, k: &Key, d: Dir) -> bool {
    c.parts.get(k).is_some_and(|e| e.part.kind == Kind::GantryShaft && matches!(e.part.orient, Orient::Facing(x) if x.axis() == d.axis()))
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    if world::id(new) == CARRIAGE && !c.carriages.contains_key(&k) {
        c.carriages.insert(k, Carriage::default());
    }
    if world::id(old) == CARRIAGE && world::id(new) != CARRIAGE {
        c.carriages.remove(&k);
    }
}

fn assemble(c: &mut Create, k: Key, shaft: Key, line: Dir, v: f32) -> Result<Run, String> {
    let f = world::prop(&contraption::block(k.0, k.1), "facing").and_then(Dir::from_name).ok_or("no facing")?;
    let d = if v > 0.0 { line } else { line.opposite() };
    // How far the shaft line goes on.
    let mut run_out = 0;
    let mut s = shaft.1;
    while run_out < 256 && is_shaft(c, &(k.0, s.offset(d)), d) {
        s = s.offset(d);
        run_out += 1;
    }
    if run_out == 0 {
        return Err("at the end of its shaft".into());
    }
    let mut line_set = HashSet::new();
    let mut s = shaft.1;
    line_set.insert(s);
    for dir in [d, d.opposite()] {
        s = shaft.1;
        while is_shaft(c, &(k.0, s.offset(dir)), dir) {
            s = s.offset(dir);
            line_set.insert(s);
        }
    }
    let mut start = vec![k.1];
    let front = k.1.offset(f);
    if contraption::needs_moving(&contraption::block(k.0, front)) {
        start.push(front);
    }
    let blocks = contraption::gather(c, k.0, &start, None, &line_set)?;
    let set: HashSet<Pos> = blocks.iter().copied().collect();
    let free = contraption::free_travel(k.0, &set, d, run_out, &HashSet::new());
    if free == 0 {
        return Err("blocked".into());
    }
    let id = contraption::lift(c, k.0, &blocks, k.1)?;
    contraption::drive(id, d, v.abs() as f64);
    Ok(Run { id, at: state::block_pos(&k).center(), shaft, d, v, moved: 0.0, limit: free as f32 })
}

/// Puts a carriage down `n` blocks from where it started; `gently`: not before who stands on it
/// has come to rest.
fn finish(c: &mut Create, i: usize, n: i32, gently: bool) -> bool {
    let r = c.gantry_runs[i].clone();
    let (x, y, z) = r.d.normal();
    let to = Vec3::new(r.at.x + x as f64 * n as f64, r.at.y + y as f64 * n as f64, r.at.z + z as f64 * n as f64);
    if gently && contraption::settles(r.id, to) {
        c.gantry_runs[i].v = 0.0;
        c.gantry_runs[i].limit = n as f32;
        return false;
    }
    let _ = server::drive_structure(r.id, StructureMotion::STILL);
    let _ = server::move_structure(r.id, to, Turn::NONE, 0);
    if !contraption::land(c, r.id) {
        c.gantry_runs[i].v = 0.0;
        c.gantry_runs[i].limit = n as f32;
        return false;
    }
    c.gantry_runs.remove(i);
    true
}

pub fn tick(c: &mut Create) {
    // Carriages at rest start when their shafts turn.
    let keys: Vec<Key> = c.carriages.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let Some((shaft, line)) = shaft_under(c, &k) else { continue };
        // On a powered line the carriage turns with the shafts instead of running along.
        if c.parts.get(&shaft).is_some_and(|e| e.st.powered) {
            continue;
        }
        let v = (-c.speed_at(&shaft) / 512.0).clamp(-0.49, 0.49);
        let tried = c.carriages.get(&k).map(|g| g.tried).unwrap_or(0.0);
        if v != 0.0 && v != tried {
            let res = assemble(c, k, shaft, line, v);
            match res {
                Ok(run) => {
                    c.carriages.remove(&k);
                    c.gantry_runs.push(run);
                }
                Err(e) => {
                    if let Some(g) = c.carriages.get_mut(&k) {
                        g.tried = v;
                        g.problem = Some(e);
                    }
                }
            }
        } else if v == 0.0 {
            if let Some(g) = c.carriages.get_mut(&k) {
                g.tried = 0.0;
            }
        }
    }
    // Moving carriages.
    let mut i = 0;
    while i < c.gantry_runs.len() {
        let r = c.gantry_runs[i].clone();
        if crate::away::any([r.id]) {
            i += 1;
            continue;
        }
        if r.v == 0.0 {
            if !finish(c, i, r.limit as i32, true) {
                i += 1;
            }
            continue;
        }
        let moved = contraption::come(r.id, &r.at, r.d).unwrap_or(r.moved);
        let powered = c.parts.get(&r.shaft).is_some_and(|e| e.st.powered);
        let v = if powered { 0.0 } else { (-c.speed_at(&r.shaft) / 512.0).clamp(-0.49, 0.49) };
        if v == 0.0 || v.signum() != r.v.signum() {
            let n = (moved.round() as i32).min(r.limit as i32);
            if !finish(c, i, n, true) {
                i += 1;
            }
            continue;
        }
        if crate::interfaces::pause(&[r.id], r.d, v.abs() as f64) {
            i += 1;
            continue;
        }
        if v != r.v {
            contraption::drive(r.id, r.d, v.abs() as f64);
        }
        let next = moved + v.abs();
        if c.tick % 2 == 0 && next < r.limit {
            contraption::act(r.id);
        }
        if next >= r.limit {
            if !finish(c, i, r.limit as i32, true) {
                i += 1;
            }
            continue;
        }
        c.gantry_runs[i].moved = next;
        c.gantry_runs[i].v = v;
        i += 1;
    }
}

/// Moving carriages are put down at once when the plugin stops (they are not saved). False if
/// one could not be.
pub fn land_all(c: &mut Create) -> bool {
    let mut all = true;
    while !c.gantry_runs.is_empty() {
        let r = c.gantry_runs[0].clone();
        let n = r.moved.round() as i32;
        if !finish(c, 0, n.min(r.limit as i32), false) {
            c.gantry_runs.remove(0);
            all = false;
        }
    }
    all
}

/// A carriage nobody knows of is put down on its line of shafts, on the nearest block that has
/// room for it (lost.rs).
pub fn take_back(c: &mut Create, s: &Stray) -> bool {
    /// How far it may have run on by itself.
    const FAR: i32 = 64;
    let Some(f) = world::prop(&s.middle, "facing").and_then(Dir::from_name) else { return false };
    let (dim, here) = crate::lost::block_of(&s.at);
    let cells: Vec<Pos> = server::structure_blocks(s.id).iter().map(|b| Pos::new(b.x, b.y, b.z)).collect();
    let ways: Vec<Dir> = Dir::ALL.into_iter().filter(|d| d.axis() != f.axis()).collect();
    let room = |c: &Create, p: Pos, d: Dir| is_shaft(c, &(dim, p.offset(f.opposite())), d) && cells.iter().all(|q| !contraption::needs_moving(&contraption::block(dim, p.add(q.x, q.y, q.z))));
    let Some(to) = (0..=FAR).find_map(|n| ways.iter().find(|d| room(c, here.offset_by(**d, n), **d)).map(|d| here.offset_by(*d, n))) else { return false };
    let _ = server::drive_structure(s.id, StructureMotion::STILL);
    let at = state::block_pos(&(dim, to)).center();
    let _ = server::move_structure(s.id, Vec3::new(at.x, at.y, at.z), Turn::NONE, 0);
    contraption::land(c, s.id)
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let g = c.carriages.get(k)?;
    Some(match &g.problem {
        Some(e) => format!("§6Gantry Carriage§7: §c{e}"),
        None if shaft_under(c, k).is_some() => "§6Gantry Carriage§7: §fon its shaft".to_string(),
        None => "§6Gantry Carriage§7: §cnot on a gantry shaft".to_string(),
    })
}

/// The sides of a carriage at `k` facing `f` that have no shaft (`closed`): its shaft runs
/// along the axis that is neither its facing's nor that of the gantry shaft line behind it
/// (`cycleAxisIfNecessary`), or the first other axis when it sits on none.
pub fn carriage_closed(c: &Create, k: Key, f: Dir) -> u8 {
    let behind = (k.0, k.1.offset(f.opposite()));
    let line = c.parts.get(&behind).and_then(|e| match (e.part.kind, e.part.orient) {
        (Kind::GantryShaft, Orient::Facing(d)) if d.axis() != f.axis() => Some(d.axis()),
        _ => None,
    });
    let others: Vec<_> = crate::kinetics::Axis::ALL.into_iter().filter(|a| *a != f.axis()).collect();
    let shaft = match line {
        Some(l) => others.iter().copied().find(|a| *a != l).unwrap_or(others[0]),
        None => others[0],
    };
    Dir::ALL.into_iter().filter(|d| d.axis() != f.axis() && d.axis() != shaft).fold(0, |m, d| m | d.bit())
}

/// Sets the carriages around `k` (a gantry shaft or a carriage that changed) to the shaft
/// lines behind them.
pub fn refit_carriages(c: &mut Create, k: Key) {
    for q in std::iter::once(k.1).chain(Dir::ALL.into_iter().map(|d| k.1.offset(d))) {
        let q = (k.0, q);
        let Some(e) = c.parts.get(&q) else { continue };
        let (Kind::GantryCarriage, Orient::Facing(f)) = (e.part.kind, e.part.orient) else { continue };
        let closed = carriage_closed(c, q, f);
        let e = c.parts.get_mut(&q).unwrap();
        if e.st.closed != closed {
            e.st.closed = closed;
            state::save(&q, e.part, &e.st);
            c.dirty.insert(q);
        }
    }
}

/// `GantryShaftBlock`'s POWERED: a redstone signal on any shaft of a line powers the whole
/// line. A powered line carries no carriage; instead its carriages turn with it.
pub fn power_line(c: &mut Create, k: Key) {
    let Some(Orient::Facing(d)) = c.parts.get(&k).filter(|e| e.part.kind == Kind::GantryShaft).map(|e| e.part.orient) else { return };
    let mut line = vec![k];
    for dir in [d, d.opposite()] {
        let mut q = k;
        loop {
            q = (q.0, q.1.offset(dir));
            if line.len() > 512 || !is_shaft(c, &q, d) {
                break;
            }
            line.push(q);
        }
    }
    let on = line.iter().any(world::powered);
    for q in line {
        let e = c.parts.get_mut(&q).unwrap();
        if e.st.powered != on {
            e.st.powered = on;
            state::save(&q, e.part, &e.st);
            c.dirty.insert(q);
        }
    }
}
