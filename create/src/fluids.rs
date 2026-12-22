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
use crate::kinetics::{Dir, Kind, Orient};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::recipes::Out;
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::{HashSet, VecDeque};

pub const PIPE: &str = "create:fluid_pipe";
pub const TANK: &str = "create:fluid_tank";
pub const SPOUT: &str = "create:spout";
pub const DRAIN: &str = "create:item_drain";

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

/// A spout's or a drain's own tank, and how far along its work is.
#[derive(Clone, Debug, Default)]
pub struct Small {
    pub fluid: Option<Amount>,
    pub timer: i32,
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
            c.pipes.insert(k);
        }
        "tank" => {
            let p: Vec<&str> = data.split('|').collect();
            let (Some(w), Some(h)) = (p.first().and_then(|x| x.parse().ok()), p.get(1).and_then(|x| x.parse().ok())) else { return };
            insert_tank(c, k, Tank { width: w, height: h, fluid: p.get(2).and_then(|x| parse_amount(x)) });
        }
        "spout" => {
            c.spouts.insert(k, Small { fluid: parse_amount(data), timer: 0 });
        }
        "drain" => {
            c.drains.insert((k.0.wrapping_add(DRAIN_ROW), k.1), Small { fluid: parse_amount(data), timer: 0 });
            c.depots.entry((k.0.wrapping_add(DRAIN_ROW), k.1)).or_default();
        }
        _ => {}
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
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new));
    if old == new {
        return;
    }
    match old {
        PIPE => {
            c.pipes.remove(&k);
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
        PIPE => {
            c.pipes.insert(k);
            save_thing(&k, "pipe", String::new());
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
    c.tank_of.contains_key(k) || c.basins.contains_key(k) || c.spouts.contains_key(k) || c.drains.contains_key(k)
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
    if let Some(ck) = c.tank_of.get(k).copied() {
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
    // Drains only fill themselves from the items on them (`internalTank.forbidInsertion`).
    0
}

/// Takes fluid out (of the one fluid given, or whichever it has).
pub fn drain(c: &mut Create, k: &Key, fluid: Option<&str>, max: u32, simulate: bool) -> Option<Amount> {
    if let Some(ck) = c.tank_of.get(k).copied() {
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
    let small = if c.spouts.contains_key(k) { c.spouts.get_mut(k) } else { c.drains.get_mut(k) };
    let got = drain_one(&mut small?.fluid, fluid, max, simulate);
    if !simulate && got.is_some() {
        save_small(c, k);
    }
    got
}

// ---------------------------------------------------------------- pipes and pumps

fn pump_facing(c: &Create, k: &Key) -> Option<Dir> {
    let e = c.parts.get(k)?;
    match (e.part.kind, e.part.orient) {
        (Kind::Pump, Orient::Facing(d)) => Some(d),
        _ => None,
    }
}

/// Whether a pipe at `k` joins whatever is on side `d` (`FluidPipeBlock.canConnectTo`).
fn joins(c: &Create, k: &Key, d: Dir) -> bool {
    let n = (k.0, k.1.offset(d));
    if c.pipes.contains(&n) || is_handler(c, &n) {
        return true;
    }
    pump_facing(c, &n).is_some_and(|f| f.axis() == d.axis())
}

/// The sides a pipe is open to: those it joins, and if it joins one only, the far end too
/// (an open end, as Create's straight pipe has).
fn pipe_sides(c: &Create, k: &Key) -> Vec<Dir> {
    let mut v: Vec<Dir> = Dir::ALL.into_iter().filter(|&d| joins(c, k, d)).collect();
    if v.len() == 1 {
        v.push(v[0].opposite());
    }
    v
}

/// Where fluid comes from or goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    Holder(Key),
    /// The open side of a pipe (or pump): fluid in the world in front of it.
    Open(Key, Dir),
}

/// What a pump's side reaches through the pipes (`distributePressureTo`'s search).
fn endpoints(c: &Create, pump: &Key, side: Dir) -> Vec<End> {
    let first = (pump.0, pump.1.offset(side));
    if is_handler(c, &first) {
        return vec![End::Holder(first)];
    }
    if !c.pipes.contains(&first) {
        if pump_facing(c, &first).is_some() {
            return Vec::new();
        }
        return vec![End::Open(*pump, side)];
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([(first, 1usize)]);
    while let Some((p, dist)) = queue.pop_front() {
        if !seen.insert(p) {
            continue;
        }
        for d in pipe_sides(c, &p) {
            let n = (p.0, p.1.offset(d));
            if n == *pump {
                continue;
            }
            if c.pipes.contains(&n) {
                if dist < RANGE {
                    queue.push_back((n, dist + 1));
                }
                continue;
            }
            if is_handler(c, &n) {
                let e = End::Holder(n);
                if !out.contains(&e) {
                    out.push(e);
                }
                continue;
            }
            if pump_facing(c, &n).is_some() {
                continue;
            }
            out.push(End::Open(p, d));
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

/// `removeFluidFromSpace`: a source block in front of the open end goes into it.
fn take_from_world(c: &mut Create, end: (Key, Dir)) {
    let at = (end.0 .0, end.0 .1.offset(end.1));
    let pos = state::block_pos(&at);
    if !world::loaded(&at) {
        return;
    }
    let s = server::get_block(pos);
    let Some(f) = source_in(&s) else { return };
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
    if !world::loaded(&at) {
        return false;
    }
    let s = world::block_at(&at, at.1);
    if c.parts.contains_key(&at) || is_handler(c, &at) || c.pipes.contains(&at) {
        return false;
    }
    if let Some(f) = world::fluid(&s) {
        let same = (fluid == "minecraft:lava") == f.lava;
        return same && source_in(&s).is_none();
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
        let _ = server::set_block(at, fluid);
    }
    put
}

fn open_drain(c: &mut Create, end: (Key, Dir), fluid: Option<&str>, max: u32, simulate: bool) -> Option<Amount> {
    if c.open_ends.get(&end).is_none_or(|o| o.fluid.is_none()) {
        if simulate {
            // What it would draw from the world.
            let at = (end.0 .0, end.0 .1.offset(end.1));
            let f = source_in(&world::block_at(&at, at.1))?;
            return (fluid.is_none_or(|x| x == f)).then(|| (f.to_string(), max.min(BUCKET)));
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
    if sources.is_empty() || targets.is_empty() {
        return;
    }
    for s in sources {
        let Some((fluid, have)) = end_drain(c, s, None, rate, true) else { continue };
        // Share among the targets that take it, starting from a different one each tick.
        let n = targets.len();
        let start = (c.tick as usize) % n;
        let mut left = have;
        let mut moved = 0;
        for i in 0..n {
            if left == 0 {
                break;
            }
            let t = targets[(start + i) % n];
            if t == s {
                continue;
            }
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

// ---------------------------------------------------------------- filling and emptying items

/// `GenericItemFilling` and filling recipes: what an item becomes with fluid, and how much
/// it takes.
pub fn filling(item: &str, fluid: &str) -> Option<(u32, &'static [Out], Option<&'static str>)> {
    if let Some(r) = crate::data::FILLING.iter().find(|r| r.items.first().is_some_and(|(a, _)| a.contains(&item)) && r.fluids.first().is_some_and(|f| f.0 == fluid)) {
        return Some((r.fluids[0].1, r.results, None));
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
    let f = match item {
        "minecraft:water_bucket" => "minecraft:water",
        "minecraft:lava_bucket" => "minecraft:lava",
        "minecraft:milk_bucket" => "create:milk",
        _ => return None,
    };
    Some(((f.to_string(), BUCKET), "minecraft:bucket"))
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
    let outs = made(results, whole);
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

/// `ItemDrainBlockEntity.tick`: empties the items on it one at a time into its tank.
fn drain_tick(c: &mut Create, k: Key) {
    let Some(held) = c.depots.get(&k).and_then(|d| d.held.clone()) else {
        c.drains.get_mut(&k).unwrap().timer = 0;
        return;
    };
    let Some(((fluid, n), left)) = emptying(&held.id) else { return };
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
    save_small(c, &k);
    deployer::process_depot(c, &k, &[Out { item: left, count: 1, chance: 1.0 }]);
    server::play_sound("minecraft:item.bucket.empty", state::block_pos(&k).center(), 0.5, 1.2, None);
}

/// Every pump, spout and drain.
pub fn tick(c: &mut Create) {
    let pumps: Vec<Key> = c.parts.iter().filter(|(_, e)| e.part.kind == Kind::Pump).map(|(k, _)| *k).collect();
    for k in pumps {
        if world::loaded(&k) {
            pump_tick(c, k);
        }
    }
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
    false
}

fn swap_held(player: &Player, from: &str, to: &str) {
    if player.game_mode == GameMode::Creative {
        return;
    }
    server::take_item(player.id, from, 1);
    if to != "minecraft:air" && player.give(to, 1).is_err() {
        let _ = server::drop_item(&ItemStack::new(to, 1), player.location);
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let show = |name: &str, f: &Option<Amount>, cap: u32| {
        let what = f.as_ref().map(|(f, n)| format!("{f} {n} / {cap} mB")).unwrap_or_else(|| format!("empty / {cap} mB"));
        format!("§6{name}§7: §f{what}")
    };
    if let Some(ck) = c.tank_of.get(k) {
        let t = &c.tanks[ck];
        return Some(show("Fluid Tank", &t.fluid, t.capacity()) + &format!(" §7| {}x{}x{}", t.width, t.height, t.width));
    }
    if let Some(s) = c.spouts.get(k) {
        return Some(show("Spout", &s.fluid, SPOUT_CAPACITY));
    }
    if let Some(s) = c.drains.get(k) {
        let on = c.depots.get(k).map(deployer::describe_depot).unwrap_or_default();
        return Some(show("Item Drain", &s.fluid, DRAIN_CAPACITY) + " §7| " + &on);
    }
    if c.pipes.contains(k) {
        let sides: Vec<&str> = pipe_sides(c, k).into_iter().map(|d| d.name()).collect();
        return Some(format!("§6Fluid Pipe§7: §f{}", sides.join(", ")));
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
