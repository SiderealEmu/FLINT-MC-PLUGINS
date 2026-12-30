//! Fluids: pipes, the mechanical pump, fluid tanks, the spout and the item drain
//! (`content/fluids`).
//!
//! A pump turning pulls on its back side and pushes out of its front (`PumpBlockEntity`):
//! along the pipes on each side, up to 16 blocks (`mechanicalPumpRange`), it finds what
//! fluid can come from (tanks, basins, drains, spouts, and open pipe ends over a source
//! block) and where it can go (the same, and open pipe ends with room in front). Each tick
//! it moves `max(1, |speed| / 2)` millibuckets (`FluidNetwork.transferSpeed`) from the first
//! source that has any to the targets that take it. Open pipe ends (`OpenEndedPipe`) take a
//! source block away (1000 mB) and put one down once they have a bucket's worth.
//!
//! Create lets fluid travel down the pipes before it arrives and splits the pump's
//! pressure over parallel branches; here it arrives at once, which only changes how
//! long a new pipe takes to start.

use crate::deployer;
use crate::kinetics::{Axis, Dir, Kind, Orient, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::recipes::Out;
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};

pub const PIPE: &str = "create:fluid_pipe";
pub const TANK: &str = "create:fluid_tank";
pub const SPOUT: &str = "create:spout";
pub const DRAIN: &str = "create:item_drain";
pub const ENCASED_PIPE: &str = "create:encased_fluid_pipe";
/// A straight pipe the wrench has given a window (`GlassFluidPipeBlock`): a pipe like any other.
pub const GLASS_PIPE: &str = "create:glass_fluid_pipe";
pub const SMART_PIPE: &str = "create:smart_fluid_pipe";
pub const VALVE: &str = "create:fluid_valve";
pub const HOSE: &str = "create:hose_pulley";
pub const COPPER_CASING: &str = "create:copper_casing";

/// `mechanicalPumpRange`.
const RANGE: usize = 16;
/// `fluidTankCapacity`: mB per tank block.
pub const PER_TANK: u32 = 8000;
const MAX_WIDTH: i32 = 3;
/// `fluidTankMaxHeight`.
const MAX_HEIGHT: i32 = 32;
const SPOUT_CAPACITY: u32 = 1000;
const DRAIN_CAPACITY: u32 = 1500;
/// `SpoutBlockEntity.FILLING_TIME`, `ItemDrainBlockEntity.FILLING_TIME`.
const FILLING_TIME: i32 = 20;
const BUCKET: u32 = 1000;

/// A fluid and how much of it, in millibuckets.
pub type Amount = (String, u32);

/// A fluid tank: a square up to 3 wide and up to 32 high, from its lowest corner
/// (`FluidTankBlockEntity`, joined by `ConnectivityHandler`).
#[derive(Clone, Debug)]
pub struct Tank {
    pub width: i32,
    pub height: i32,
    pub fluid: Option<Amount>,
}

impl Tank {
    pub fn capacity(&self) -> u32 {
        (self.width * self.width * self.height) as u32 * PER_TANK
    }
    fn blocks(&self, at: crate::kinetics::Pos) -> Vec<crate::kinetics::Pos> {
        let mut v = Vec::new();
        for y in 0..self.height {
            for a in 0..self.width {
                for b in 0..self.width {
                    v.push(at.add(a, y, b));
                }
            }
        }
        v
    }
}

/// A pipe block: a plain fluid pipe (joined to what is beside it), one in copper casing
/// (open on the faces in its mask, `EncasedPipeBlock`), or a smart pipe (straight along the
/// way it faces, letting through only the fluid it is set to, `SmartFluidPipeBlockEntity`).
#[derive(Clone, Debug, PartialEq)]
pub enum Pipe {
    Plain,
    Encased(u8),
    Smart { facing: Dir, filter: Option<String> },
}

/// A fluid valve's handle (`FluidValveBlockEntity.pointer`): it moves towards open while
/// the shaft turns forwards and towards shut while it turns back, and the valve opens or
/// shuts only when the handle gets all the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Valve {
    pub pointer: f32,
    pub open: bool,
}

/// A hose pulley (`HosePulleyBlockEntity`): how far its hose hangs, its 1500 mB tank, and
/// the fluid body under the hose it found (source blocks to take, highest and furthest
/// last in the list; or a body big enough to never run dry).
#[derive(Clone, Debug, Default)]
pub struct Hose {
    pub offset: f32,
    pub tank: Option<Amount>,
    pub sources: Vec<Pos>,
    pub infinite: bool,
    pub searched: Option<u64>,
}

/// A spout's or a drain's own tank, and how far along its work is.
#[derive(Clone, Debug, Default)]
pub struct Small {
    pub fluid: Option<Amount>,
    pub timer: i32,
    /// Foods a spout has made (Balanced Diet): glazed berries, honeyed apple, sweet roll.
    pub foods: u8,
}

/// The fluid moving through the open end of a pipe (`OpenEndFluidHandler`: a bucket's worth
/// at most).
#[derive(Clone, Debug, Default)]
pub struct OpenEnd {
    pub fluid: Option<Amount>,
}

// ---------------------------------------------------------------- saving

fn amount_str(a: &Option<Amount>) -> String {
    a.as_ref().map(|(f, n)| format!("{f}*{n}")).unwrap_or_default()
}

fn parse_amount(s: &str) -> Option<Amount> {
    let (f, n) = s.rsplit_once('*')?;
    Some((f.to_string(), n.parse().ok()?))
}

pub fn load(c: &mut Create, k: Key, kind: &str, data: &str) {
    match kind {
        "pipe" => {
            c.pipes.insert(k, decode_pipe(data));
        }
        "valve" => {
            let (p, o) = data.split_once('|').unwrap_or(("0", "0"));
            c.valves.insert(k, Valve { pointer: p.parse().unwrap_or(0.0), open: o == "1" });
        }
        "hose" => {
            let (o, t) = data.split_once('|').unwrap_or(("0", ""));
            c.hoses.insert(k, Hose { offset: o.parse().unwrap_or(0.0), tank: parse_amount(t), ..Hose::default() });
        }
        "tank" => {
            let p: Vec<&str> = data.split('|').collect();
            let (Some(w), Some(h)) = (p.first().and_then(|x| x.parse().ok()), p.get(1).and_then(|x| x.parse().ok())) else { return };
            insert_tank(c, k, Tank { width: w, height: h, fluid: p.get(2).and_then(|x| parse_amount(x)) });
        }
        "spout" => {
            c.spouts.insert(k, Small { fluid: parse_amount(data), ..Default::default() });
        }
        "drain" => {
            c.drains.insert((k.0.wrapping_add(DRAIN_ROW), k.1), Small { fluid: parse_amount(data), ..Default::default() });
            c.depots.entry((k.0.wrapping_add(DRAIN_ROW), k.1)).or_default();
        }
        _ => {}
    }
}

fn encode_pipe(p: &Pipe) -> String {
    match p {
        Pipe::Plain => String::new(),
        Pipe::Encased(mask) => format!("e{mask}"),
        Pipe::Smart { facing, filter } => format!("s{}|{}", facing.name(), filter.clone().unwrap_or_default()),
    }
}

fn decode_pipe(s: &str) -> Pipe {
    if let Some(m) = s.strip_prefix('e') {
        return Pipe::Encased(m.parse().unwrap_or(0));
    }
    if let Some(rest) = s.strip_prefix('s') {
        let (f, filter) = rest.split_once('|').unwrap_or((rest, ""));
        return Pipe::Smart { facing: Dir::from_name(f).unwrap_or(Dir::North), filter: (!filter.is_empty()).then(|| filter.to_string()) };
    }
    Pipe::Plain
}

fn save_pipe(c: &Create, k: &Key) {
    if let Some(p) = c.pipes.get(k) {
        save_thing(k, "pipe", encode_pipe(p));
    }
}

fn save_valve(c: &Create, k: &Key) {
    if let Some(v) = c.valves.get(k) {
        save_thing(k, "valve", format!("{}|{}", v.pointer, if v.open { 1 } else { 0 }));
    }
}

fn save_hose(c: &Create, k: &Key) {
    if let Some(h) = c.hoses.get(k) {
        save_thing(k, "hose", format!("{}|{}", h.offset, amount_str(&h.tank)));
    }
}

fn save_tank(c: &Create, k: &Key) {
    if let Some(t) = c.tanks.get(k) {
        save_thing(k, "tank", format!("{}|{}|{}", t.width, t.height, amount_str(&t.fluid)));
    }
}

/// A drain's items are saved as a depot's, in the drain's own row; its tank goes in a row
/// of its own, under a dimension number moved by this much (as ejectors' are).
const DRAIN_ROW: u8 = 50;

fn drain_row(k: &Key) -> Key {
    (k.0.wrapping_sub(DRAIN_ROW), k.1)
}

fn save_small(c: &Create, k: &Key) {
    if let Some(s) = c.spouts.get(k) {
        save_thing(k, "spout", amount_str(&s.fluid));
    } else if let Some(s) = c.drains.get(k) {
        save_thing(&drain_row(k), "drain", amount_str(&s.fluid));
    }
}

fn insert_tank(c: &mut Create, k: Key, t: Tank) {
    for p in t.blocks(k.1) {
        c.tank_of.insert((k.0, p), k);
    }
    c.tanks.insert(k, t);
}

// ---------------------------------------------------------------- blocks coming and going

/// A block changed: pipes, tanks, spouts and drains come and go.
pub fn tank_blocks(t: &Tank, at: crate::kinetics::Pos) -> Vec<crate::kinetics::Pos> {
    t.blocks(at)
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new_state: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new_state));
    if old == new {
        return;
    }
    match old {
        PIPE | GLASS_PIPE | ENCASED_PIPE | SMART_PIPE => {
            c.pipes.remove(&k);
            delete_thing(&k);
        }
        VALVE => {
            c.valves.remove(&k);
            delete_thing(&k);
        }
        HOSE => {
            c.hoses.remove(&k);
            delete_thing(&k);
        }
        SPOUT => {
            c.spouts.remove(&k);
            delete_thing(&k);
        }
        DRAIN => {
            c.drains.remove(&k);
            delete_thing(&drain_row(&k));
            deployer::drop_depot(c, &k);
        }
        _ => {}
    }
    c.open_ends.retain(|(p, _), _| *p != k);
    match new {
        PIPE | GLASS_PIPE => {
            c.pipes.insert(k, Pipe::Plain);
            save_pipe(c, &k);
        }
        ENCASED_PIPE => {
            // Placed by hand or by a command: open on every face.
            c.pipes.insert(k, Pipe::Encased(0b11_1111));
            save_pipe(c, &k);
        }
        SMART_PIPE => {
            let facing = world::prop(new_state, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
            c.pipes.insert(k, Pipe::Smart { facing, filter: None });
            save_pipe(c, &k);
        }
        VALVE => {
            c.valves.insert(k, Valve::default());
            save_valve(c, &k);
        }
        HOSE => {
            c.hoses.insert(k, Hose::default());
            save_hose(c, &k);
        }
        SPOUT => {
            c.spouts.insert(k, Small::default());
            save_small(c, &k);
        }
        DRAIN => {
            c.drains.insert(k, Small::default());
            save_small(c, &k);
            c.depots.insert(k, deployer::Depot::default());
            deployer::save_depot(&k, &deployer::Depot::default());
        }
        _ => {}
    }
    if old == TANK || new == TANK {
        regroup(c, k, new == TANK);
    }
}

/// Works out the tanks of the tank blocks joined to `k` again (`ConnectivityHandler`):
/// the largest squares first, from the lowest corner. Their fluid is shared out again; a
/// second fluid that does not match the first is lost, as is what no longer fits.
fn regroup(c: &mut Create, k: Key, here: bool) {
    let dim = k.0;
    let is_tank = |q: &Key| if *q == k { here } else { world::id(&world::block_at(q, q.1)) == TANK };
    let mut todo: Vec<crate::kinetics::Pos> = std::iter::once(k.1).chain(Dir::ALL.iter().map(|&d| k.1.offset(d))).collect();
    let mut found = HashSet::new();
    let mut seen = HashSet::new();
    while let Some(p) = todo.pop() {
        if !seen.insert(p) || seen.len() > 2048 {
            continue;
        }
        if !is_tank(&(dim, p)) {
            continue;
        }
        found.insert(p);
        for d in Dir::ALL {
            todo.push(p.offset(d));
        }
    }
    let mut old: Vec<Key> = Vec::new();
    for p in found.iter().copied().chain(std::iter::once(k.1)) {
        if let Some(ck) = c.tank_of.get(&(dim, p)) {
            if !old.contains(ck) {
                old.push(*ck);
            }
        }
    }
    let mut fluid: Option<Amount> = None;
    for ck in &old {
        if let Some(t) = c.tanks.remove(ck) {
            for p in t.blocks(ck.1) {
                c.tank_of.remove(&(dim, p));
            }
            delete_thing(ck);
            if let Some((f, n)) = t.fluid {
                match &mut fluid {
                    None => fluid = Some((f, n)),
                    Some((g, m)) if *g == f => *m += n,
                    _ => {}
                }
            }
        }
    }
    let mut left: Vec<crate::kinetics::Pos> = found.into_iter().collect();
    left.sort_by_key(|p| (p.y, p.x, p.z));
    let mut taken = HashSet::new();
    let mut made = Vec::new();
    for &p in &left {
        if taken.contains(&p) {
            continue;
        }
        let fits = |y: i32, w: i32, taken: &HashSet<crate::kinetics::Pos>| {
            (0..w).all(|a| (0..w).all(|b| {
                let q = p.add(a, y, b);
                !taken.contains(&q) && is_tank(&(dim, q))
            }))
        };
        let mut best = (1, 1);
        for w in (1..=MAX_WIDTH).rev() {
            let mut h = 0;
            while h < MAX_HEIGHT && fits(h, w, &taken) {
                h += 1;
            }
            if h > 0 && w * w * h > best.0 * best.0 * best.1 {
                best = (w, h);
            }
        }
        let t = Tank { width: best.0, height: best.1, fluid: None };
        for q in t.blocks(p) {
            taken.insert(q);
        }
        insert_tank(c, (dim, p), t);
        made.push((dim, p));
    }
    if let Some((f, mut n)) = fluid {
        for ck in &made {
            let t = c.tanks.get_mut(ck).unwrap();
            let put = n.min(t.capacity());
            if put > 0 {
                t.fluid = Some((f.clone(), put));
                n -= put;
            }
        }
    }
    for ck in &made {
        save_tank(c, ck);
    }
}

// ---------------------------------------------------------------- what holds fluid

/// Whether something at `k` holds fluid that pipes can reach (`Capabilities.FluidHandler`).
pub fn is_handler(c: &Create, k: &Key) -> bool {
    crate::creative::is_tank(k) || c.tank_of.contains_key(k) || c.basins.contains_key(k) || c.spouts.contains_key(k) || c.drains.contains_key(k) || c.hoses.contains_key(k) || crate::interfaces::is_fluid_interface(c, k)
}

/// Whether a holder at `k` can be reached from its side `face`: a hose pulley only takes
/// pipes on one side (`HosePulleyBlock.hasPipeTowards`).
fn handler_from(c: &Create, k: &Key, face: Dir) -> bool {
    if c.hoses.contains_key(k) {
        return hose_facing(c, k).is_some_and(|f| f.ccw() == face);
    }
    is_handler(c, k)
}

fn fill_one(slot: &mut Option<Amount>, cap: u32, fluid: &str, amount: u32, simulate: bool) -> u32 {
    let have = match slot {
        Some((f, n)) if f == fluid => *n,
        Some(_) => return 0,
        None => 0,
    };
    let put = cap.saturating_sub(have).min(amount);
    if !simulate && put > 0 {
        *slot = Some((fluid.to_string(), have + put));
    }
    put
}

fn drain_one(slot: &mut Option<Amount>, fluid: Option<&str>, max: u32, simulate: bool) -> Option<Amount> {
    let (f, n) = slot.clone()?;
    if fluid.is_some_and(|x| x != f) || n == 0 {
        return None;
    }
    let take = n.min(max);
    if !simulate {
        *slot = (n > take).then(|| (f.clone(), n - take));
    }
    Some((f, take))
}

/// Puts fluid in: how much went in.
pub fn fill(c: &mut Create, k: &Key, fluid: &str, amount: u32, simulate: bool) -> u32 {
    if let Some(put) = crate::creative::fill(k, amount) {
        return put;
    }
    if crate::interfaces::is_fluid_interface(c, k) {
        return crate::interfaces::fill(c, k, fluid, amount, simulate);
    }
    if let Some(ck) = c.tank_of.get(k).copied() {
        if crate::steam::is_boiler(c, &ck) {
            return crate::steam::boiler_fill(c, &ck, fluid, amount, simulate);
        }
        let t = c.tanks.get_mut(&ck).unwrap();
        let cap = t.capacity();
        let put = fill_one(&mut t.fluid, cap, fluid, amount, simulate);
        if !simulate && put > 0 {
            save_tank(c, &ck);
        }
        return put;
    }
    if let Some(b) = c.basins.get_mut(k) {
        // Into the basin's input tanks (`BasinBlockEntity.inputTank`).
        let mut tanks = b.fluids_in.clone();
        let left = crate::processing::fill(&mut tanks, fluid, amount);
        if !simulate && left < amount {
            b.fluids_in = tanks;
            let b = b.clone();
            crate::processing::save_basin(k, &b);
        }
        return amount - left;
    }
    if let Some(s) = c.spouts.get_mut(k) {
        let put = fill_one(&mut s.fluid, SPOUT_CAPACITY, fluid, amount, simulate);
        if !simulate && put > 0 {
            save_small(c, k);
        }
        return put;
    }
    if c.hoses.contains_key(k) {
        return hose_fill(c, k, fluid, amount, simulate);
    }
    // Drains only fill themselves from the items on them (`internalTank.forbidInsertion`).
    0
}

/// Takes fluid out (of the one fluid given, or whichever it has).
pub fn drain(c: &mut Create, k: &Key, fluid: Option<&str>, max: u32, simulate: bool) -> Option<Amount> {
    if let Some(got) = crate::creative::drain(k, fluid, max) {
        return got;
    }
    if crate::interfaces::is_fluid_interface(c, k) {
        return crate::interfaces::drain(c, k, fluid, max, simulate);
    }
    if let Some(ck) = c.tank_of.get(k).copied() {
        if crate::steam::is_boiler(c, &ck) {
            return None;
        }
        let got = drain_one(&mut c.tanks.get_mut(&ck).unwrap().fluid, fluid, max, simulate);
        if !simulate && got.is_some() {
            save_tank(c, &ck);
        }
        return got;
    }
    if let Some(b) = c.basins.get_mut(k) {
        // Out of the basin's output tanks only.
        let i = b.fluids_out.iter().position(|(f, n)| *n > 0 && fluid.is_none_or(|x| x == f))?;
        let (f, n) = b.fluids_out[i].clone();
        let take = n.min(max);
        if !simulate {
            b.fluids_out[i].1 -= take;
            b.fluids_out.retain(|t| t.1 > 0);
            let b = b.clone();
            crate::processing::save_basin(k, &b);
        }
        return Some((f, take));
    }
    if c.hoses.contains_key(k) {
        return hose_drain(c, k, fluid, max, simulate);
    }
    let small = if c.spouts.contains_key(k) { c.spouts.get_mut(k) } else { c.drains.get_mut(k) };
    let got = drain_one(&mut small?.fluid, fluid, max, simulate);
    if !simulate && got.is_some() {
        save_small(c, k);
    }
    got
}

/// The fluid a tank, spout, item drain or basin holds, without taking any.
pub fn peek(c: &Create, k: &Key) -> Option<Amount> {
    if let Some(ck) = c.tank_of.get(k) {
        return c.tanks.get(ck)?.fluid.clone();
    }
    if let Some(b) = c.basins.get(k) {
        return b.fluids_out.first().or(b.fluids_in.first()).cloned();
    }
    c.spouts.get(k).or(c.drains.get(k))?.fluid.clone()
}

// ---------------------------------------------------------------- pipes and pumps

fn pump_facing(c: &Create, k: &Key) -> Option<Dir> {
    let e = c.parts.get(k)?;
    match (e.part.kind, e.part.orient) {
        (Kind::Pump, Orient::Facing(d)) => Some(d),
        _ => None,
    }
}

fn hose_facing(c: &Create, k: &Key) -> Option<Dir> {
    let e = c.parts.get(k)?;
    match (e.part.kind, e.part.orient) {
        (Kind::HosePulley, Orient::Facing(d)) => Some(d),
        _ => None,
    }
}

/// The axis a valve's pipe runs along: one of the two axes across its shaft, which its
/// facing's sign picks (Create's `AXIS_ALONG_FIRST_COORDINATE`).
pub fn valve_pipe_axis(facing: Dir) -> Axis {
    let others: Vec<Axis> = Axis::ALL.into_iter().filter(|&a| a != facing.axis()).collect();
    if facing.positive() { others[0] } else { others[1] }
}

fn valve_axis(c: &Create, k: &Key) -> Option<Axis> {
    let e = c.parts.get(k)?;
    match (e.part.kind, e.part.orient) {
        (Kind::Valve, Orient::Facing(d)) => Some(valve_pipe_axis(d)),
        _ => None,
    }
}

/// Pipes, and valves (which are straight pipes with a shaft through them).
fn is_pipe(c: &Create, k: &Key) -> bool {
    c.pipes.contains_key(k) || valve_axis(c, k).is_some()
}

/// Whether a plain pipe at `k` joins whatever is on side `d` (`FluidPipeBlock.canConnectTo`):
/// another pipe open towards it, an aligned pump or valve, or a fluid holder.
fn joins(c: &Create, k: &Key, d: Dir) -> bool {
    let n = (k.0, k.1.offset(d));
    match c.pipes.get(&n) {
        Some(Pipe::Plain) => return true,
        Some(Pipe::Encased(mask)) => return mask & bit(d.opposite()) != 0,
        Some(Pipe::Smart { facing, .. }) => return facing.axis() == d.axis(),
        None => {}
    }
    if valve_axis(c, &n).is_some_and(|a| a == d.axis()) {
        return true;
    }
    if handler_from(c, &n, d.opposite()) {
        return true;
    }
    pump_facing(c, &n).is_some_and(|f| f.axis() == d.axis())
}

pub fn bit(d: Dir) -> u8 {
    1 << Dir::ALL.iter().position(|&x| x == d).unwrap()
}

/// The sides a pipe is open to. A plain pipe: those it joins, and if it joins one only,
/// the far end too (an open end, as Create's straight pipe has). An encased pipe: the faces
/// left open. A smart pipe or a valve: both ends of its straight run, a valve only when open.
fn pipe_sides(c: &Create, k: &Key) -> Vec<Dir> {
    if let Some(a) = valve_axis(c, k) {
        if !c.valves.get(k).is_some_and(|v| v.open) {
            return Vec::new();
        }
        return Dir::ALL.into_iter().filter(|d| d.axis() == a).collect();
    }
    match c.pipes.get(k) {
        Some(Pipe::Encased(mask)) => Dir::ALL.into_iter().filter(|&d| mask & bit(d) != 0).collect(),
        Some(Pipe::Smart { facing, .. }) => vec![*facing, facing.opposite()],
        _ => {
            let mut v: Vec<Dir> = Dir::ALL.into_iter().filter(|&d| joins(c, k, d)).collect();
            if v.len() == 1 {
                v.push(v[0].opposite());
            }
            v
        }
    }
}

/// Where fluid comes from or goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    Holder(Key),
    /// The open side of a pipe (or pump): fluid in the world in front of it.
    Open(Key, Dir),
}

/// What a pump's side reaches through the pipes (`distributePressureTo`'s search), each
/// with the one fluid the smart pipes on the way let through, if any.
fn endpoints(c: &Create, pump: &Key, side: Dir) -> Vec<(End, Option<String>)> {
    let mut out: Vec<(End, Option<String>)> = Vec::new();
    let mut seen = HashSet::new();
    // From the pump, along the one side; then through each pipe's open sides.
    let mut queue: VecDeque<(Key, Vec<Dir>, usize, Option<String>)> = VecDeque::from([(*pump, vec![side], 0usize, None)]);
    while let Some((p, sides, dist, filter)) = queue.pop_front() {
        for d in sides {
            let n = (p.0, p.1.offset(d));
            if n == *pump || pump_facing(c, &n).is_some() {
                continue;
            }
            if is_pipe(c, &n) {
                let back = pipe_sides(c, &n);
                // A pipe that does not open this way (a shut valve, a smart pipe across, an
                // encased pipe's closed face) stops the flow.
                if !back.contains(&d.opposite()) || dist >= RANGE || !seen.insert(n) {
                    continue;
                }
                let mut f = filter.clone();
                if let Some(Pipe::Smart { filter: Some(want), .. }) = c.pipes.get(&n) {
                    if f.as_ref().is_some_and(|g| g != want) {
                        continue;
                    }
                    f = Some(want.clone());
                }
                let next: Vec<Dir> = back.into_iter().filter(|&x| x != d.opposite()).collect();
                queue.push_back((n, next, dist + 1, f));
                continue;
            }
            if handler_from(c, &n, d.opposite()) {
                if !out.iter().any(|(e, _)| *e == End::Holder(n)) {
                    out.push((End::Holder(n), filter.clone()));
                }
                continue;
            }
            if is_handler(c, &n) {
                continue;
            }
            out.push((End::Open(p, d), filter.clone()));
        }
    }
    out
}

// ---------------------------------------------------------------- open ends

/// Fluid in a block: a source of water or lava, or a waterlogged block.
fn source_in(s: &str) -> Option<&'static str> {
    if world::prop(s, "waterlogged") == Some("true") {
        return Some("minecraft:water");
    }
    let f = world::fluid(s)?;
    if world::prop(s, "level").unwrap_or("0") != "0" {
        return None;
    }
    let _ = f;
    match world::id(s) {
        "minecraft:water" => Some("minecraft:water"),
        "minecraft:lava" => Some("minecraft:lava"),
        _ => None,
    }
}

/// `VanillaFluidTargets.drainBlock`: blocks pipes draw from directly. A full beehive or bee
/// nest gives 250 mB of honey, a lava cauldron or a full water cauldron a bucket's worth.
/// The fluid, how much, and what the block becomes.
fn vanilla_target(s: &str) -> Option<(&'static str, u32, String)> {
    match world::id(s) {
        "minecraft:beehive" | "minecraft:bee_nest" if world::prop(s, "honey_level") == Some("5") => {
            Some(("create:honey", 250, s.replace("honey_level=5", "honey_level=0")))
        }
        "minecraft:lava_cauldron" => Some(("minecraft:lava", BUCKET, "minecraft:cauldron".into())),
        "minecraft:water_cauldron" if world::prop(s, "level") == Some("3") => Some(("minecraft:water", BUCKET, "minecraft:cauldron".into())),
        _ => None,
    }
}

/// `removeFluidFromSpace`: a source block in front of the open end goes into it.
fn take_from_world(c: &mut Create, end: (Key, Dir)) {
    let at = (end.0 .0, end.0 .1.offset(end.1));
    let pos = state::block_pos(&at);
    if !world::loaded(&at) || !claims::machine(state::block_pos(&end.0), pos) {
        return;
    }
    let s = server::get_block(pos);
    if let Some((f, n, after)) = vanilla_target(&s) {
        let _ = server::set_block(pos, &after);
        if f == "create:honey" {
            crate::advancements::note(&end.0, "honey_drain");
        }
        c.open_ends.insert(end, OpenEnd { fluid: Some((f.to_string(), n)) });
        return;
    }
    let Some(f) = source_in(&s) else { return };
    if f == "minecraft:water" {
        crate::advancements::note(&end.0, "water_supply");
    }
    if world::prop(&s, "waterlogged") == Some("true") {
        let _ = server::set_block(pos, &s.replace("waterlogged=true", "waterlogged=false"));
    } else {
        // Flowing away (`LEVEL 14`): in a pool, the water around fills it in again.
        let _ = server::set_block(pos, &format!("{f}[level=14]"));
    }
    c.open_ends.insert(end, OpenEnd { fluid: Some((f.to_string(), BUCKET)) });
}

/// Whether an open end could put `fluid` down in front of it (`provideFluidToSpace`).
fn room_in_world(c: &Create, end: (Key, Dir), fluid: &str) -> bool {
    if !matches!(fluid, "minecraft:water" | "minecraft:lava") {
        return false;
    }
    let at = (end.0 .0, end.0 .1.offset(end.1));
    if !world::loaded(&at) || !claims::machine(state::block_pos(&end.0), state::block_pos(&at)) {
        return false;
    }
    let s = world::block_at(&at, at.1);
    if c.parts.contains_key(&at) || is_handler(c, &at) || c.pipes.contains_key(&at) {
        return false;
    }
    if let Some(f) = world::fluid(&s) {
        let same = (fluid == "minecraft:lava") == f.lava;
        // A different fluid there takes it too, and the two make a block (`spill`).
        return !same || source_in(&s).is_none();
    }
    world::is_passable(&s)
}

fn open_fill(c: &mut Create, end: (Key, Dir), fluid: &str, amount: u32, simulate: bool) -> u32 {
    if !room_in_world(c, end, fluid) {
        return 0;
    }
    let o = c.open_ends.entry(end).or_default();
    let put = fill_one(&mut o.fluid, BUCKET, fluid, amount, simulate);
    if !simulate && o.fluid.as_ref().is_some_and(|(_, n)| *n >= BUCKET) {
        o.fluid = None;
        let at = state::at(&end.0, end.0 .1.offset(end.1));
        let here = server::get_block(at);
        let _ = server::set_block(at, spill(fluid, &here).unwrap_or(fluid));
    }
    put
}

/// `FluidReactions.handlePipeSpillCollision`: water poured onto lava makes obsidian (onto
/// flowing lava, cobblestone); lava poured onto water makes stone (onto flowing water,
/// cobblestone).
fn spill(fluid: &str, world: &str) -> Option<&'static str> {
    let f = world::fluid(world)?;
    let source = source_in(world).is_some();
    match (fluid == "minecraft:lava", f.lava) {
        (false, true) => Some(if source { "minecraft:obsidian" } else { "minecraft:cobblestone" }),
        (true, false) => Some(if source { "minecraft:stone" } else { "minecraft:cobblestone" }),
        _ => None,
    }
}

fn open_drain(c: &mut Create, end: (Key, Dir), fluid: Option<&str>, max: u32, simulate: bool) -> Option<Amount> {
    if c.open_ends.get(&end).is_none_or(|o| o.fluid.is_none()) {
        if simulate {
            // What it would draw from the world.
            let at = (end.0 .0, end.0 .1.offset(end.1));
            let s = world::block_at(&at, at.1);
            let (f, n) = match vanilla_target(&s) {
                Some((f, n, _)) => (f, n),
                None => (source_in(&s)?, BUCKET),
            };
            return (fluid.is_none_or(|x| x == f)).then(|| (f.to_string(), max.min(n)));
        }
        take_from_world(c, end);
    }
    let o = c.open_ends.get_mut(&end)?;
    drain_one(&mut o.fluid, fluid, max, simulate)
}

fn end_fill(c: &mut Create, e: End, fluid: &str, amount: u32, simulate: bool) -> u32 {
    match e {
        End::Holder(k) => fill(c, &k, fluid, amount, simulate),
        End::Open(k, d) => open_fill(c, (k, d), fluid, amount, simulate),
    }
}

fn end_drain(c: &mut Create, e: End, fluid: Option<&str>, max: u32, simulate: bool) -> Option<Amount> {
    match e {
        End::Holder(k) => drain(c, &k, fluid, max, simulate),
        End::Open(k, d) => open_drain(c, (k, d), fluid, max, simulate),
    }
}

/// One pump's tick: fluid from what its back reaches to what its front reaches.
fn pump_tick(c: &mut Create, k: Key) {
    let speed = c.speed_at(&k);
    let Some(front) = pump_facing(c, &k) else { return };
    if speed == 0.0 {
        return;
    }
    let rate = ((speed.abs() / 2.0) as u32).max(1);
    let sources = endpoints(c, &k, front.opposite());
    let targets = endpoints(c, &k, front);
    // What it pushes meets what other pumps push (`collisions`), even with nowhere to go.
    if let Some(fluid) = sources.iter().find_map(|(s, sf)| end_drain(c, *s, sf.as_deref(), rate, true).map(|f| f.0)) {
        PUSHING.with(|x| x.borrow_mut().push((k, front, fluid)));
    }
    if sources.is_empty() || targets.is_empty() {
        return;
    }
    for (s, sf) in sources {
        let Some((fluid, have)) = end_drain(c, s, sf.as_deref(), rate, true) else { continue };
        // Share among the targets that take it, starting from a different one each tick.
        let open: Vec<End> = targets.iter().filter(|(t, tf)| *t != s && tf.as_ref().is_none_or(|f| *f == fluid)).map(|(t, _)| *t).collect();
        let n = open.len();
        if n == 0 {
            continue;
        }
        let start = (c.tick as usize) % n;
        let mut left = have;
        let mut moved = 0;
        for i in 0..n {
            if left == 0 {
                break;
            }
            let t = open[(start + i) % n];
            let share = left.div_ceil((n - i) as u32).max(1);
            let took = end_fill(c, t, &fluid, share.min(left), true);
            if took > 0 {
                let got = end_drain(c, s, Some(&fluid), took, false).map(|a| a.1).unwrap_or(0);
                let put = end_fill(c, t, &fluid, got, false);
                left -= got;
                moved += put;
            }
        }
        if moved > 0 {
            return;
        }
    }
}

thread_local! {
    /// Pumps pushing this tick: the pump, the side it pushes out of, and the fluid.
    static PUSHING: std::cell::RefCell<Vec<(Key, Dir, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The pipes a pump's side reaches, each with how far it is.
fn pipes_from(c: &Create, pump: &Key, side: Dir) -> HashMap<Key, usize> {
    let mut out = HashMap::new();
    let mut queue: VecDeque<(Key, Vec<Dir>, usize)> = VecDeque::from([(*pump, vec![side], 0usize)]);
    while let Some((p, sides, dist)) = queue.pop_front() {
        for d in sides {
            let n = (p.0, p.1.offset(d));
            if n == *pump || !is_pipe(c, &n) || dist >= RANGE || out.contains_key(&n) {
                continue;
            }
            let back = pipe_sides(c, &n);
            if !back.contains(&d.opposite()) {
                continue;
            }
            out.insert(n, dist + 1);
            queue.push_back((n, back.into_iter().filter(|&x| x != d.opposite()).collect(), dist + 1));
        }
    }
    out
}

/// What two fluids leave where they meet (`FluidReactions.handlePipeFlowCollision`):
/// cobblestone for water and lava, Create's lava interactions for honey and chocolate.
fn meeting(a: &str, b: &str) -> &'static str {
    let lava = |x: &str| x == "minecraft:lava";
    let other = if lava(a) { b } else if lava(b) { a } else { return "minecraft:air" };
    match other {
        "minecraft:water" => "minecraft:cobblestone",
        "create:honey" => "create:limestone",
        "create:chocolate" => "create:scoria",
        _ => "minecraft:air",
    }
}

/// Pumps pushing different fluids into the same pipes: where the two flows meet (the pipe
/// as far from one pump as from the other), the pipe breaks, and what the fluids make of
/// each other takes its place; `cross_streams`.
fn collisions(c: &mut Create) {
    let pushes = PUSHING.with(|x| std::mem::take(&mut *x.borrow_mut()));
    if pushes.len() < 2 || pushes.iter().all(|p| p.2 == pushes[0].2) {
        return;
    }
    let reach: Vec<(String, HashMap<Key, usize>)> = pushes.iter().map(|(k, d, f)| (f.clone(), pipes_from(c, k, *d))).collect();
    for i in 0..reach.len() {
        for j in i + 1..reach.len() {
            if reach[i].0 == reach[j].0 {
                continue;
            }
            let meet = reach[i]
                .1
                .iter()
                .filter_map(|(p, di)| reach[j].1.get(p).map(|dj| (*p, (*di as i64 - *dj as i64).abs())))
                .min_by_key(|(p, gap)| (*gap, p.1.x, p.1.y, p.1.z));
            let Some((at, _)) = meet else { continue };
            let pos = state::block_pos(&at);
            let old = server::get_block(pos);
            let into = meeting(&reach[i].0, &reach[j].0);
            let _ = server::break_block(pos, true);
            let _ = server::set_block(pos, into);
            c.changed(pos, &old, into);
            server::play_sound("minecraft:block.fire.extinguish", pos.center(), 0.6, 1.0, None);
            crate::advancements::note(&at, "cross_streams");
            return;
        }
    }
}

// ---------------------------------------------------------------- valves

/// `FluidValveBlockEntity.tick`: the handle chases open (turning forwards) or shut
/// (backwards) at `|speed| / 320` a tick, and stays put while the shaft stands still.
fn valve_tick(c: &mut Create, k: Key) {
    let speed = c.speed_at(&k);
    let Some(v) = c.valves.get_mut(&k) else { return };
    let step = (speed.abs() / 16.0 / 20.0).clamp(0.0, 1.0);
    let target = if speed > 0.0 { 1.0 } else { 0.0 };
    let was = *v;
    if v.pointer < target {
        v.pointer = (v.pointer + step).min(target);
    } else if v.pointer > target {
        v.pointer = (v.pointer - step).max(target);
    }
    if v.open && v.pointer == 0.0 {
        v.open = false;
    } else if !v.open && v.pointer == 1.0 {
        v.open = true;
    }
    let now = *v;
    if was.open != now.open {
        save_valve(c, &k);
        server::play_sound("minecraft:block.iron_trapdoor.open", state::block_pos(&k).center(), 0.4, if now.open { 1.4 } else { 1.0 }, None);
    } else if was.pointer != now.pointer && (now.pointer == 0.0 || now.pointer == 1.0) {
        save_valve(c, &k);
    }
}

// ---------------------------------------------------------------- the hose pulley

/// `hosePulleyRange`, and `hosePulleyBlockThreshold`: a body of water this big never runs dry.
const HOSE_RANGE: i32 = 128;
const HOSE_THRESHOLD: usize = 10000;
const HOSE_TANK: u32 = 1500;
/// Fewest ticks between two searches of the fluid under a hose (`revalidateIn`).
const HOSE_SEARCH_EVERY: u64 = 40;

fn hose_root(c: &Create, k: &Key) -> Pos {
    k.1.add(0, -(c.hoses[k].offset.ceil() as i32), 0)
}

/// Whether a hose end can move into a block (`canBeReplaced`).
fn replaceable(s: &str) -> bool {
    world::is_passable(s)
}

/// `HosePulleyBlockEntity.tick`: the hose goes down as the pulley turns forwards (and up
/// turning back) at `speed / 512` blocks a tick, stopping at anything solid.
fn hose_tick(c: &mut Create, k: Key) {
    let speed = c.speed_at(&k);
    if speed == 0.0 {
        return;
    }
    let old = c.hoses[&k].offset;
    let mut new = (old + speed / 512.0).max(0.0);
    let below = k.1.add(0, -(new.ceil() as i32), 0);
    if new > 0.0 && !replaceable(&world::block_at(&k, below)) {
        new = new.floor();
    }
    if new == old {
        return;
    }
    let h = c.hoses.get_mut(&k).unwrap();
    h.offset = new;
    if new.ceil() != old.ceil() {
        h.sources.clear();
        h.infinite = false;
        h.searched = None;
        save_hose(c, &k);
    }
}

/// Whether the hose is still on its way (`isMoving`): it takes or gives fluid only at rest.
fn moving(c: &Create, k: &Key) -> bool {
    let speed = c.speed_at(k);
    if speed == 0.0 {
        return false;
    }
    let h = &c.hoses[k];
    let new = (h.offset + speed / 512.0).max(0.0);
    if new == h.offset {
        return false;
    }
    let below = k.1.add(0, -(new.ceil() as i32), 0);
    new < h.offset || replaceable(&world::block_at(k, below))
}

/// `FluidDrainingBehaviour.search`: the fluid body the hose hangs in, its source blocks
/// ordered to take the highest and furthest first, and whether it is big enough to be
/// endless (water only, `canDrainInfinitely`).
fn hose_search(c: &mut Create, k: &Key) {
    let root = hose_root(c, k);
    let dim = k.0;
    let tick = c.tick;
    let Some(rf) = world::fluid(&world::block_at(k, root)) else {
        let h = c.hoses.get_mut(k).unwrap();
        h.sources.clear();
        h.infinite = false;
        h.searched = Some(tick);
        return;
    };
    let mut seen = HashSet::from([root]);
    let mut queue = VecDeque::from([root]);
    let mut sources = Vec::new();
    while let Some(p) = queue.pop_front() {
        if source_in(&world::block_at(&(dim, p), p)).is_some() && claims::machine(state::block_pos(k), state::block_pos(&(dim, p))) {
            sources.push(p);
        }
        if seen.len() >= HOSE_THRESHOLD {
            continue;
        }
        for d in Dir::ALL {
            let n = p.offset(d);
            let far = (n.x - root.x).abs().max((n.z - root.z).abs()).max((n.y - root.y).abs());
            if far > HOSE_RANGE || seen.contains(&n) || !world::loaded(&(dim, n)) {
                continue;
            }
            if world::fluid(&world::block_at(&(dim, n), n)).is_some_and(|f| f.lava == rf.lava) {
                seen.insert(n);
                queue.push_back(n);
            }
        }
    }
    // `bottomlessFluidMode` ALLOW_BY_TAG: water and lava (`create:bottomless/allow`).
    let infinite = seen.len() >= HOSE_THRESHOLD;
    let d2 = |p: &Pos| (p.x - root.x).pow(2) + (p.z - root.z).pow(2);
    // Taken from the end of the list: the highest, then the furthest.
    sources.sort_by_key(|p| (p.y, d2(p)));
    let h = c.hoses.get_mut(k).unwrap();
    h.sources = sources;
    h.infinite = infinite;
    h.searched = Some(tick);
}

/// `FluidDrainingBehaviour.pullNext`: takes one source block from under the hose.
fn hose_pull(c: &mut Create, k: &Key, simulate: bool) -> Option<String> {
    if moving(c, k) {
        return None;
    }
    let h = &c.hoses[k];
    let stale = h.searched.is_none_or(|t| c.tick >= t + HOSE_SEARCH_EVERY);
    if h.sources.is_empty() && !h.infinite && stale {
        hose_search(c, k);
    }
    let dim = k.0;
    if !simulate {
        crate::advancements::note(k, "hose_pulley");
    }
    if c.hoses[k].infinite {
        let s = world::block_at(k, hose_root(c, k));
        let f = world::fluid(&s)?;
        if f.lava {
            crate::advancements::note(k, "hose_pulley_lava");
            return Some("minecraft:lava".to_string());
        }
        return Some("minecraft:water".to_string());
    }
    loop {
        let p = *c.hoses[k].sources.last()?;
        let s = world::block_at(&(dim, p), p);
        let Some(f) = source_in(&s) else {
            c.hoses.get_mut(k).unwrap().sources.pop();
            continue;
        };
        if simulate {
            return Some(f.to_string());
        }
        c.hoses.get_mut(k).unwrap().sources.pop();
        let at = state::at(k, p);
        if world::prop(&s, "waterlogged") == Some("true") {
            let _ = server::set_block(at, &s.replace("waterlogged=true", "waterlogged=false"));
        } else {
            let _ = server::set_block(at, "minecraft:air");
        }
        return Some(f.to_string());
    }
}

/// `FluidFillingBehaviour.tryDeposit`: puts a source block of `fluid` in the lowest free
/// space joined to the hose's end. A body of water big enough to drain endlessly takes
/// water without end, as Create's does.
fn hose_deposit(c: &mut Create, k: &Key, fluid: &str, simulate: bool) -> bool {
    if moving(c, k) || !matches!(fluid, "minecraft:water" | "minecraft:lava") {
        return false;
    }
    let lava = fluid == "minecraft:lava";
    let dim = k.0;
    let root = hose_root(c, k);
    if c.hoses[k].searched.is_none() {
        hose_search(c, k);
    }
    if c.hoses[k].infinite && world::fluid(&world::block_at(k, root)).is_some_and(|f| f.lava == lava) {
        return true;
    }
    let ok = |s: &str| replaceable(s) && world::fluid(s).is_none_or(|f| f.lava == lava);
    if root == k.1 || !ok(&world::block_at(k, root)) {
        return false;
    }
    let mut seen = HashSet::from([root]);
    let mut queue = VecDeque::from([root]);
    let mut best: Option<Pos> = None;
    let d2 = |p: &Pos| (p.x - root.x).pow(2) + (p.z - root.z).pow(2);
    while let Some(p) = queue.pop_front() {
        let s = world::block_at(&(dim, p), p);
        if source_in(&s).is_none() && best.is_none_or(|b| (p.y, d2(&p)) < (b.y, d2(&b))) && claims::machine(state::block_pos(k), state::block_pos(&(dim, p))) {
            best = Some(p);
        }
        if seen.len() >= 4096 {
            continue;
        }
        for d in Dir::ALL {
            let n = p.offset(d);
            if n.y > root.y || (n.x - root.x).abs().max((n.z - root.z).abs()) > HOSE_RANGE || seen.contains(&n) || !world::loaded(&(dim, n)) {
                continue;
            }
            if ok(&world::block_at(&(dim, n), n)) {
                seen.insert(n);
                queue.push_back(n);
            }
        }
    }
    let Some(p) = best else { return false };
    if !simulate {
        let _ = server::set_block(state::at(k, p), fluid);
        let h = c.hoses.get_mut(k).unwrap();
        h.sources.clear();
        h.searched = None;
    }
    true
}

/// `HosePulleyFluidHandler.fill`.
fn hose_fill(c: &mut Create, k: &Key, fluid: &str, amount: u32, simulate: bool) -> u32 {
    let h = &c.hoses[k];
    if h.tank.as_ref().is_some_and(|(f, _)| f != fluid) || !matches!(fluid, "minecraft:water" | "minecraft:lava") {
        return 0;
    }
    let have = h.tank.as_ref().map(|t| t.1).unwrap_or(0);
    let mut room = HOSE_TANK - have.min(HOSE_TANK);
    if have + amount >= BUCKET && hose_deposit(c, k, fluid, true) {
        room += BUCKET;
    }
    let put = amount.min(room);
    if simulate || put == 0 {
        return put;
    }
    let mut total = have + put;
    if total >= BUCKET && hose_deposit(c, k, fluid, false) {
        total -= BUCKET;
    }
    c.hoses.get_mut(k).unwrap().tank = (total > 0).then(|| (fluid.to_string(), total.min(HOSE_TANK)));
    save_hose(c, k);
    put
}

/// `HosePulleyFluidHandler.drainInternal`.
fn hose_drain(c: &mut Create, k: &Key, fluid: Option<&str>, max: u32, simulate: bool) -> Option<Amount> {
    let have = c.hoses[k].tank.clone();
    let from_tank = |c: &mut Create| {
        let got = drain_one(&mut c.hoses.get_mut(k).unwrap().tank, fluid, max, simulate);
        if !simulate && got.is_some() {
            save_hose(c, k);
        }
        got
    };
    if have.as_ref().is_some_and(|(_, n)| *n >= BUCKET) {
        return from_tank(c);
    }
    let pulled = hose_pull(c, k, true).filter(|f| fluid.is_none_or(|x| x == f) && have.as_ref().is_none_or(|(g, _)| g == f));
    let Some(f) = pulled else { return from_tank(c) };
    let available = BUCKET + have.map(|t| t.1).unwrap_or(0);
    let take = max.min(available);
    if !simulate {
        hose_pull(c, k, false);
        c.hoses.get_mut(k).unwrap().tank = (available > take).then(|| (f.clone(), available - take));
        save_hose(c, k);
    }
    Some((f, take))
}

// ---------------------------------------------------------------- filling and emptying items

/// `GenericItemFilling` and filling recipes: what an item becomes with fluid, and how much
/// it takes.
pub fn filling(item: &str, fluid: &str) -> Option<(u32, &'static [Out], Option<&'static str>)> {
    if let Some((n, r)) = crate::assembly::filling(item, fluid) {
        return Some((n, r, None));
    }
    if let Some(r) = crate::data::FILLING.iter().find(|r| r.items.first().is_some_and(|(a, _)| a.contains(&item)) && r.fluids.first().is_some_and(|f| f.0 == fluid)) {
        return Some((r.fluids[0].1, r.results, None));
    }
    // `GenericItemFilling`: a glass bottle takes a bottle's worth of water, or of a potion
    // (`PotionFluidHandler`: the fluid keeps the potion and its bottle).
    if item == "minecraft:glass_bottle" && fluid == "minecraft:water" {
        return Some((250, &[], Some("minecraft:potion")));
    }
    if item == "minecraft:glass_bottle" {
        if let Some(bottled) = fluid.strip_prefix("create:").filter(|f| f.contains("potion#")) {
            return Some((250, &[], Some(intern(format!("minecraft:{bottled}")))));
        }
    }
    if item == "minecraft:bucket" {
        let full = match fluid {
            "minecraft:water" => "minecraft:water_bucket",
            "minecraft:lava" => "minecraft:lava_bucket",
            "create:milk" => "minecraft:milk_bucket",
            _ => return None,
        };
        return Some((BUCKET, &[], Some(full)));
    }
    None
}

/// `GenericItemEmptying` and emptying recipes: the fluid an item holds, and what is left.
pub fn emptying(item: &str) -> Option<(Amount, &'static str)> {
    if let Some(r) = crate::data::EMPTYING.iter().find(|r| r.items.first().is_some_and(|(a, _)| a.contains(&item))) {
        let left = r.results.first().map(|o| o.item).unwrap_or("minecraft:air");
        let (f, n) = r.fluid_results.first()?;
        return Some(((f.to_string(), *n), left));
    }
    // A potion empties into a potion fluid of its kind and bottle; a water bottle into water.
    if item == "minecraft:potion" {
        return Some((("minecraft:water".to_string(), 250), "minecraft:glass_bottle"));
    }
    if let Some(bottle) = crate::assembly::POTIONS.iter().find(|b| item == **b || item.strip_prefix(**b).is_some_and(|r| r.starts_with('#'))) {
        let kind = item.split_once('#').map(|x| x.1).unwrap_or("water");
        let name = bottle.trim_start_matches("minecraft:");
        return Some(((format!("create:{name}#{kind}"), 250), "minecraft:glass_bottle"));
    }
    let f = match item {
        "minecraft:water_bucket" => "minecraft:water",
        "minecraft:lava_bucket" => "minecraft:lava",
        "minecraft:milk_bucket" => "create:milk",
        _ => return None,
    };
    Some(((f.to_string(), BUCKET), "minecraft:bucket"))
}

thread_local! {
    static NAMES: std::cell::RefCell<std::collections::HashMap<String, &'static str>> = Default::default();
}

/// A lasting copy of an item id made on the way (potions by kind): each one is made once.
fn intern(s: String) -> &'static str {
    NAMES.with(|n| *n.borrow_mut().entry(s.clone()).or_insert_with(|| Box::leak(s.into_boxed_str())))
}

fn made(results: &'static [Out], whole: Option<&'static str>) -> Vec<Out> {
    match whole {
        Some(item) => vec![Out { item, count: 1, chance: 1.0 }],
        None => results.to_vec(),
    }
}

/// `SpoutBlockEntity.tick`: fills the item two blocks under it, on a depot or a belt.
fn spout_tick(c: &mut Create, k: Key) {
    let under = (k.0, k.1.add(0, -2, 0));
    let Some((fluid, have)) = c.spouts.get(&k).and_then(|s| s.fluid.clone()) else { return };
    let item = if c.depots.contains_key(&under) {
        deployer::depot_item(c, &under)
    } else {
        crate::belt::held_item(c, &under)
    };
    let Some(item) = item else {
        c.spouts.get_mut(&k).unwrap().timer = 0;
        return;
    };
    let Some((need, results, whole)) = filling(&item, &fluid) else { return };
    if have < need {
        return;
    }
    let s = c.spouts.get_mut(&k).unwrap();
    s.timer += 1;
    if s.timer < FILLING_TIME {
        return;
    }
    s.timer = 0;
    drain(c, &k, Some(&fluid), need, false);
    crate::advancements::note(&k, "spout");
    let outs = made(results, whole);
    let food = outs.iter().fold(0u8, |m, o| {
        m | match o.item {
            "create:chocolate_glazed_berries" => 1,
            "create:honeyed_apple" => 2,
            "create:sweet_roll" => 4,
            _ => 0,
        }
    });
    if food != 0 {
        let s = c.spouts.get_mut(&k).unwrap();
        s.foods |= food;
        if s.foods == 7 {
            crate::advancements::note(&k, "foods");
        }
    }
    if c.depots.contains_key(&under) {
        deployer::process_depot(c, &under, &outs);
    } else {
        let made: Vec<(String, u32)> = outs.iter().filter(|o| o.chance >= 1.0 || c.random() < o.chance).map(|o| (o.item.to_string(), o.count as u32)).collect();
        crate::belt::process_held(c, &under, made);
    }
    server::play_sound("minecraft:block.bubble_column.upwards_inside", state::block_pos(&under).center(), 0.75, 0.9, None);
}

/// Whether a spout above a belt segment wants to hold the item there (`BeltProcessingBehaviour`).
pub fn spout_wants(c: &Create, spout: &Key, item: &str) -> bool {
    let Some((fluid, have)) = c.spouts.get(spout).and_then(|s| s.fluid.clone()) else { return false };
    filling(item, &fluid).is_some_and(|(need, _, _)| have >= need)
}

thread_local! {
    /// Items crossing a drain (`ItemDrainBlockEntity.heldItem.insertedFrom`): the way each
    /// goes, and the ticks it has been on its way.
    static CROSSING: std::cell::RefCell<HashMap<Key, (Dir, u32)>> = std::cell::RefCell::new(HashMap::new());
}

/// Ticks an item takes to cross a drain.
const CROSS_TIME: u32 = 10;

/// An item came into a drain from the side, going `d`: it goes on through, and out the
/// far side once drained.
pub fn entered_drain(c: &Create, k: &Key, d: Dir) {
    if c.drains.contains_key(k) && d.axis() != Axis::Y {
        CROSSING.with(|x| x.borrow_mut().insert(*k, (d, 0)));
    }
}

/// An item that is drained (or has nothing to give) goes on out of the far side: into the
/// next drain, onto a belt or depot, or out into the world.
fn cross(c: &mut Create, k: Key, held: &crate::state::Stack) -> bool {
    let Some((d, t)) = CROSSING.with(|x| x.borrow().get(&k).copied()) else { return false };
    if t < CROSS_TIME {
        CROSSING.with(|x| x.borrow_mut().insert(k, (d, t + 1)));
        return true;
    }
    let out: Key = (k.0, k.1.offset(d));
    let left = match crate::belt::direct_insert(c, &out, d, &held.id, held.count, false) {
        Some(left) => left,
        None => {
            let at = state::block_pos(&out);
            if !world::is_air(&server::get_block(at)) {
                return true;
            }
            let mut l = at.center();
            l.y -= 0.4;
            let _ = server::drop_item(&crate::assembly::stack(&held.id, held.count.min(64) as u8), l);
            0
        }
    };
    if left == held.count {
        return true;
    }
    if c.drains.contains_key(&out) {
        crate::advancements::note(&k, "chained_drain");
    }
    let d2 = c.depots.get_mut(&k).unwrap();
    d2.held = if left == 0 { None } else { Some(crate::state::Stack { id: held.id.clone(), count: left }) };
    let dd = d2.clone();
    deployer::save_depot(&k, &dd);
    deployer::refresh(c, &k);
    if left == 0 {
        CROSSING.with(|x| x.borrow_mut().remove(&k));
    }
    true
}

/// `ItemDrainBlockEntity.tick`: empties the items on it one at a time into its tank.
fn drain_tick(c: &mut Create, k: Key) {
    let Some(held) = c.depots.get(&k).and_then(|d| d.held.clone()) else {
        c.drains.get_mut(&k).unwrap().timer = 0;
        CROSSING.with(|x| x.borrow_mut().remove(&k));
        return;
    };
    let Some(((fluid, n), left)) = emptying(&held.id) else {
        cross(c, k, &held);
        return;
    };
    let s = c.drains.get_mut(&k).unwrap();
    if fill_one(&mut s.fluid.clone(), DRAIN_CAPACITY, &fluid, n, true) < n {
        return;
    }
    s.timer += 1;
    if s.timer < FILLING_TIME {
        return;
    }
    s.timer = 0;
    fill_one(&mut s.fluid, DRAIN_CAPACITY, &fluid, n, false);
    crate::advancements::note(&k, "drain");
    save_small(c, &k);
    deployer::process_depot(c, &k, &[Out { item: left, count: 1, chance: 1.0 }]);
    server::play_sound("minecraft:item.bucket.empty", state::block_pos(&k).center(), 0.5, 1.2, None);
}

/// Every pump, spout and drain.
pub fn tick(c: &mut Create) {
    let valves: Vec<Key> = c.valves.keys().copied().collect();
    for k in valves {
        valve_tick(c, k);
    }
    let hoses: Vec<Key> = c.hoses.keys().copied().collect();
    for k in hoses {
        if world::loaded(&k) {
            hose_tick(c, k);
        }
    }
    let pumps: Vec<Key> = c.parts.of(&[Kind::Pump]).collect();
    for k in pumps {
        if world::loaded(&k) {
            pump_tick(c, k);
        }
    }
    collisions(c);
    let spouts: Vec<Key> = c.spouts.keys().copied().collect();
    for k in spouts {
        spout_tick(c, k);
    }
    let drains: Vec<Key> = c.drains.keys().copied().collect();
    for k in drains {
        if c.drains.contains_key(&k) {
            drain_tick(c, k);
        }
    }
}

// ---------------------------------------------------------------- players

/// `FluidHelper.tryEmptyItemIntoBE` / `tryFillItemFromBE`: a bucket (or other fluid item)
/// used on a tank, spout or drain empties into it, an empty bucket fills from it.
pub fn use_holder(c: &mut Create, player: &Player, k: Key, held: &str) -> bool {
    if !(c.tank_of.contains_key(&k) || c.spouts.contains_key(&k) || c.drains.contains_key(&k)) {
        return false;
    }
    let at = state::block_pos(&k).center();
    if let Some(((fluid, n), left)) = emptying(held) {
        // Drains take items poured in by hand too (`internalTank.allowInsertion`).
        let put = if c.drains.contains_key(&k) {
            let s = c.drains.get_mut(&k).unwrap();
            let ok = fill_one(&mut s.fluid, DRAIN_CAPACITY, &fluid, n, true) == n;
            if ok {
                fill_one(&mut s.fluid, DRAIN_CAPACITY, &fluid, n, false);
                save_small(c, &k);
            }
            ok
        } else if fill(c, &k, &fluid, n, true) == n {
            fill(c, &k, &fluid, n, false);
            true
        } else {
            false
        };
        if put {
            swap_held(player, held, left);
            server::play_sound(if fluid == "minecraft:lava" { "minecraft:item.bucket.empty_lava" } else { "minecraft:item.bucket.empty" }, at, 1.0, 1.0, None);
        }
        return true;
    }
    if held == "minecraft:bucket" {
        let Some((fluid, n)) = drain(c, &k, None, BUCKET, true) else { return true };
        if n < BUCKET {
            return true;
        }
        let Some((_, _, Some(full))) = filling(held, &fluid) else { return true };
        drain(c, &k, Some(&fluid), BUCKET, false);
        swap_held(player, held, full);
        server::play_sound(if fluid == "minecraft:lava" { "minecraft:item.bucket.fill_lava" } else { "minecraft:item.bucket.fill" }, at, 1.0, 1.0, None);
        return true;
    }
    // A glass bottle takes a bottle's worth of what fills a bottle: water, honey, potions.
    if held == "minecraft:glass_bottle" {
        let Some((fluid, _)) = drain(c, &k, None, 250, true) else { return true };
        let Some((need, results, whole)) = filling(held, &fluid) else { return true };
        if drain(c, &k, Some(&fluid), need, true).is_none_or(|(_, n)| n < need) {
            return true;
        }
        let Some(full) = whole.or_else(|| results.first().map(|o| o.item)) else { return true };
        drain(c, &k, Some(&fluid), need, false);
        swap_held(player, held, full);
        server::play_sound("minecraft:item.bottle.fill", at, 1.0, 1.0, None);
        return true;
    }
    false
}

fn swap_held(player: &Player, from: &str, to: &str) {
    if player.game_mode == GameMode::Creative {
        return;
    }
    server::take_item(player.id, from.split('#').next().unwrap_or(from), 1);
    if to != "minecraft:air" && player.give_stack(&crate::assembly::stack(to, 1)).is_err() {
        let _ = server::drop_item(&crate::assembly::stack(to, 1), player.location);
    }
}

/// The side of a block that faces a player most (the face they are likely using).
fn side_towards(k: &Key, player: &Player) -> Dir {
    let c = state::block_pos(k).center();
    let (dx, dy, dz) = (player.location.x - c.x, player.location.y + 1.62 - c.y, player.location.z - c.z);
    let m = dx.abs().max(dy.abs()).max(dz.abs());
    if m == dx.abs() {
        if dx > 0.0 { Dir::East } else { Dir::West }
    } else if m == dy.abs() {
        if dy > 0.0 { Dir::Up } else { Dir::Down }
    } else if dz > 0.0 {
        Dir::South
    } else {
        Dir::North
    }
}

/// A player uses an item on a pipe: copper casing encases a plain pipe (open where it was
/// joined, `EncasedPipeBlock.transferSixWayProperties`); the wrench opens or shuts an encased
/// pipe's face towards them; a smart pipe takes the fluid of the item as its filter (an
/// empty hand clears it).
pub fn use_pipe(c: &mut Create, player: &Player, k: Key, held: &str) -> bool {
    let at = state::block_pos(&k);
    match c.pipes.get(&k).cloned() {
        Some(Pipe::Plain) if held == COPPER_CASING => {
            let mask = pipe_sides(c, &k).into_iter().fold(0u8, |m, d| m | bit(d));
            if server::set_block(at, ENCASED_PIPE).is_err() {
                return false;
            }
            c.pipes.insert(k, Pipe::Encased(mask));
            save_pipe(c, &k);
            if player.game_mode != GameMode::Creative {
                server::take_item(player.id, COPPER_CASING, 1);
            }
            server::play_sound("minecraft:block.copper.place", at.center(), 1.0, 1.0, None);
            true
        }
        // `FluidPipeBlock.onWrenched`: a straight pipe gets a window, and loses it again.
        Some(Pipe::Plain) if held == crate::plugin::WRENCH => {
            let glass = world::id(&server::get_block(at)) == GLASS_PIPE;
            let sides = pipe_sides(c, &k);
            let to = if glass {
                PIPE.to_string()
            } else if sides.len() == 2 && sides[0] == sides[1].opposite() {
                format!("{GLASS_PIPE}[axis={}]", match sides[0].axis() {
                    crate::kinetics::Axis::X => "x",
                    crate::kinetics::Axis::Y => "y",
                    crate::kinetics::Axis::Z => "z",
                })
            } else {
                return false;
            };
            if server::set_block(at, &to).is_err() {
                return false;
            }
            server::play_sound("minecraft:block.glass.place", at.center(), 0.8, 1.2, None);
            if !glass {
                crate::advancements::award(c, &player.name, "glass_pipe");
            }
            true
        }
        Some(Pipe::Encased(mask)) if held == crate::plugin::WRENCH => {
            let d = side_towards(&k, player);
            c.pipes.insert(k, Pipe::Encased(mask ^ bit(d)));
            save_pipe(c, &k);
            server::play_sound("minecraft:block.copper.hit", at.center(), 1.0, if mask & bit(d) != 0 { 0.8 } else { 1.2 }, None);
            true
        }
        Some(Pipe::Smart { facing, .. }) if held != crate::plugin::WRENCH => {
            let filter = if held.is_empty() {
                None
            } else if let Some(((f, _), _)) = emptying(held) {
                Some(f)
            } else {
                return false;
            };
            let msg = format!("§6Smart Fluid Pipe§7: lets through §f{}", filter.as_deref().unwrap_or("any fluid"));
            c.pipes.insert(k, Pipe::Smart { facing, filter });
            save_pipe(c, &k);
            player.send_action_bar(&msg);
            true
        }
        _ => false,
    }
}

/// What goggles add on a valve or a hose pulley.
pub fn describe_part(c: &Create, k: &Key) -> Option<String> {
    if let Some(v) = c.valves.get(k) {
        return Some(format!(" §7| {}", if v.open { "§aopen" } else { "§cshut" }));
    }
    if let Some(h) = c.hoses.get(k) {
        let tank = h.tank.as_ref().map(|(f, n)| format!("{f} {n} mB")).unwrap_or_else(|| "empty".into());
        let body = if h.infinite { ", endless" } else { "" };
        return Some(format!(" §7| hose {:.1} blocks down{body} §7| §f{tank}", h.offset));
    }
    None
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let show = |name: &str, f: &Option<Amount>, cap: u32| {
        let what = f.as_ref().map(|(f, n)| format!("{f} {n} / {cap} mB")).unwrap_or_else(|| format!("empty / {cap} mB"));
        format!("§6{name}§7: §f{what}")
    };
    if let Some(ck) = c.tank_of.get(k) {
        let t = &c.tanks[ck];
        let boiler = crate::steam::describe_boiler(c, ck).map(|b| format!(" §7| {b}")).unwrap_or_default();
        return Some(show("Fluid Tank", &t.fluid, t.capacity()) + &format!(" §7| {}x{}x{}", t.width, t.height, t.width) + &boiler);
    }
    if let Some(s) = c.spouts.get(k) {
        return Some(show("Spout", &s.fluid, SPOUT_CAPACITY));
    }
    if let Some(s) = c.drains.get(k) {
        let on = c.depots.get(k).map(deployer::describe_depot).unwrap_or_default();
        return Some(show("Item Drain", &s.fluid, DRAIN_CAPACITY) + " §7| " + &on);
    }
    if let Some(p) = c.pipes.get(k) {
        let sides: Vec<&str> = pipe_sides(c, k).into_iter().map(|d| d.name()).collect();
        let name = match p {
            Pipe::Plain => "Fluid Pipe".to_string(),
            Pipe::Encased(_) => "Encased Fluid Pipe".to_string(),
            Pipe::Smart { filter, .. } => format!("Smart Fluid Pipe ({})", filter.as_deref().unwrap_or("any fluid")),
        };
        let open = if sides.is_empty() { "nowhere".to_string() } else { sides.join(", ") };
        return Some(format!("§6{name}§7: §fopen {open}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_fill_and_empty() {
        assert_eq!(emptying("minecraft:water_bucket"), Some((("minecraft:water".to_string(), 1000), "minecraft:bucket")));
        let (n, _, whole) = filling("minecraft:bucket", "minecraft:lava").unwrap();
        assert_eq!((n, whole), (1000, Some("minecraft:lava_bucket")));
        // Create's own recipes: honey into a glass bottle, and back.
        let (n, outs, _) = filling("minecraft:glass_bottle", "create:honey").unwrap();
        assert_eq!((n, outs[0].item), (250, "minecraft:honey_bottle"));
        assert_eq!(emptying("minecraft:honey_bottle").map(|e| e.1), Some("minecraft:glass_bottle"));
        assert!(filling("minecraft:stone", "minecraft:water").is_none());
        assert_eq!(emptying("minecraft:potion#swiftness"), Some((("create:potion#swiftness".to_string(), 250), "minecraft:glass_bottle")));
        assert_eq!(filling("minecraft:glass_bottle", "create:potion#swiftness").unwrap().2, Some("minecraft:potion#swiftness"));
        assert_eq!(filling("minecraft:glass_bottle", "create:splash_potion#healing").unwrap().2, Some("minecraft:splash_potion#healing"));
    }

    #[test]
    fn valves_and_pipes() {
        // Six facings give each shaft axis with each of the two pipe axes across it.
        assert_eq!(valve_pipe_axis(Dir::Up), Axis::X);
        assert_eq!(valve_pipe_axis(Dir::Down), Axis::Z);
        assert_eq!(valve_pipe_axis(Dir::East), Axis::Y);
        assert_eq!(valve_pipe_axis(Dir::West), Axis::Z);
        assert_eq!(valve_pipe_axis(Dir::South), Axis::X);
        assert_eq!(valve_pipe_axis(Dir::North), Axis::Y);
        for p in [Pipe::Plain, Pipe::Encased(0b10_0101), Pipe::Smart { facing: Dir::East, filter: Some("minecraft:lava".into()) }, Pipe::Smart { facing: Dir::Up, filter: None }] {
            assert_eq!(decode_pipe(&encode_pipe(&p)), p);
        }
    }

    #[test]
    fn small_tanks() {
        let mut slot = None;
        assert_eq!(fill_one(&mut slot, 1000, "minecraft:water", 600, false), 600);
        assert_eq!(fill_one(&mut slot, 1000, "minecraft:water", 600, false), 400);
        assert_eq!(fill_one(&mut slot, 1000, "minecraft:lava", 10, true), 0);
        assert_eq!(drain_one(&mut slot, None, 250, false), Some(("minecraft:water".to_string(), 250)));
        assert_eq!(slot, Some(("minecraft:water".to_string(), 750)));
    }
}
