//! Brass tunnels (`BrassTunnelBlockEntity`): on a belt, a brass tunnel takes each stack
//! that comes in and hands it out over its outputs: on along the belt, and to the belts,
//! depots, chutes, basins and funnels beside it. Brass tunnels side by side on parallel
//! belts link up and share their outputs. How a stack is shared is the tunnel's selection
//! mode (split, forced split, round robin, forced round robin, prefer nearest, randomize,
//! synchronize). Each side can have a filter: use an item on the tunnel to set the filter
//! of the side facing you, sneak with an empty hand to clear it, and use an empty hand to
//! pick the mode.

use crate::belt;
use crate::kinetics::{Axis, Dir};
use crate::machines::STACK;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const BRASS_TUNNEL: &str = "create:brass_tunnel";
/// `brassTunnelTimer`.
const TIMER: i32 = 10;
const HORIZONTAL: [Dir; 4] = [Dir::North, Dir::East, Dir::South, Dir::West];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Split,
    ForcedSplit,
    RoundRobin,
    ForcedRoundRobin,
    PreferNearest,
    Randomize,
    Synchronize,
}

pub const MODES: [&str; 7] = ["Split", "Forced Split", "Round Robin", "Forced Round Robin", "Prefer Nearest", "Randomize", "Synchronize"];
const ALL_MODES: [Mode; 7] = [Mode::Split, Mode::ForcedSplit, Mode::RoundRobin, Mode::ForcedRoundRobin, Mode::PreferNearest, Mode::Randomize, Mode::Synchronize];

#[derive(Clone, Debug)]
pub struct Tunnel {
    pub stack: Option<Stack>,
    pub entered_from: Option<Dir>,
    /// `distributionProgress`: -1 when it has to look for outputs again.
    pub progress: i32,
    pub new_arrived: bool,
    pub prev_index: usize,
    pub mode: Mode,
    pub synced_active: bool,
    /// Filters of the north, east, south and west sides.
    pub filters: [Option<String>; 4],
    /// Where it can hand the stack, those with a filter apart (`distributionTargets`).
    pub targets: Vec<(Key, Dir)>,
    pub targets_filtered: Vec<(Key, Dir)>,
}

impl Default for Tunnel {
    fn default() -> Self {
        Tunnel { stack: None, entered_from: None, progress: -1, new_arrived: false, prev_index: 0, mode: Mode::Split, synced_active: false, filters: Default::default(), targets: Vec::new(), targets_filtered: Vec::new() }
    }
}

fn side_index(d: Dir) -> usize {
    match d {
        Dir::North => 0,
        Dir::East => 1,
        Dir::South => 2,
        _ => 3,
    }
}

// ---------------------------------------------------------------- storage

pub fn save(k: &Key, t: &Tunnel) {
    let mode = ALL_MODES.iter().position(|m| *m == t.mode).unwrap_or(0);
    let stack = t.stack.as_ref().map(|s| format!("{}*{}", s.id, s.count)).unwrap_or_default();
    let filters: Vec<&str> = t.filters.iter().map(|f| f.as_deref().unwrap_or("")).collect();
    save_thing(k, "tunnel", format!("{mode}|{stack}|{}", filters.join(",")));
}

pub fn load(data: &str) -> Tunnel {
    let f: Vec<&str> = data.splitn(3, '|').collect();
    let mut t = Tunnel { mode: ALL_MODES[f.first().and_then(|m| m.parse::<usize>().ok()).unwrap_or(0).min(6)], ..Default::default() };
    t.stack = f.get(1).and_then(|s| s.split_once('*')).and_then(|(id, n)| Some(Stack { id: id.to_string(), count: n.parse().ok()? })).filter(|s| s.count > 0);
    if let Some(fs) = f.get(2) {
        for (i, x) in fs.split(',').take(4).enumerate() {
            t.filters[i] = (!x.is_empty()).then(|| x.to_string());
        }
    }
    t
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new));
    if old == BRASS_TUNNEL && new != BRASS_TUNNEL {
        if let Some(t) = c.tunnels.remove(&k) {
            if let Some(s) = t.stack {
                let _ = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(STACK) as u8), pos.center());
            }
        }
        delete_thing(&k);
    }
    if new == BRASS_TUNNEL && !c.tunnels.contains_key(&k) {
        let t = Tunnel::default();
        save(&k, &t);
        c.tunnels.insert(k, t);
    }
}

// ---------------------------------------------------------------- shape

/// `sides`: the ways it has openings: along its belt, and across where there is an output.
fn sides(c: &Create, k: &Key) -> Vec<Dir> {
    let Some(axis) = belt::axis_under(c, k) else { return Vec::new() };
    let below = k.1.add(0, -1, 0);
    HORIZONTAL.iter().copied().filter(|d| d.axis() == axis || belt::has_side_output(c, &(k.0, below.offset(*d)), *d)).collect()
}

/// `flaps`: the openings not closed by another tunnel beside it.
fn flaps(c: &Create, k: &Key) -> Vec<Dir> {
    sides(c, k).into_iter().filter(|d| !belt::is_tunnel(c, &(k.0, k.1.offset(*d)))).collect()
}

/// `getAdjacent`: the brass tunnel beside it on a parallel belt.
fn adjacent(c: &Create, k: &Key, left: bool) -> Option<Key> {
    let axis = belt::axis_under(c, k)?;
    let base = if axis == Axis::X { Dir::East } else { Dir::South };
    let d = if left { base.ccw() } else { base.cw() };
    let n = (k.0, k.1.offset(d));
    (c.tunnels.contains_key(&n) && belt::axis_under(c, &n) == Some(axis)).then_some(n)
}

fn connected(c: &Create, k: &Key, left: bool) -> bool {
    !flaps(c, k).is_empty() && adjacent(c, k, left).is_some_and(|n| !flaps(c, &n).is_empty())
}

/// The tunnels linked with this one, itself first, then outwards left and right.
fn group(c: &Create, k: &Key) -> Vec<Key> {
    let mut g = vec![*k];
    for left in [true, false] {
        let mut at = *k;
        while connected(c, &at, left) {
            let Some(n) = adjacent(c, &at, left) else { break };
            if g.contains(&n) {
                break;
            }
            g.push(n);
            at = n;
        }
    }
    g
}

/// `hasDistributionBehaviour`.
fn distributes(c: &Create, k: &Key) -> bool {
    let f = flaps(c, k);
    if f.is_empty() {
        return false;
    }
    if connected(c, k, true) || connected(c, k, false) {
        return true;
    }
    let Some(axis) = belt::axis_under(c, k) else { return false };
    f.iter().any(|d| d.axis() != axis)
}

// ---------------------------------------------------------------- filters

fn filter_ok(c: &Create, k: &Key, side: Dir, id: &str) -> bool {
    match &c.tunnels.get(k).and_then(|t| t.filters[side_index(side)].clone()) {
        Some(f) => crate::filter::matches(f, id),
        None => true,
    }
}

fn filter_empty(c: &Create, k: &Key, side: Dir) -> bool {
    c.tunnels.get(k).map_or(true, |t| t.filters[side_index(side)].is_none())
}

// ---------------------------------------------------------------- items coming in

/// A stack coming under the tunnel from `from` (`stuckAtTunnel`, then
/// `setStackToDistribute`): None lets it pass, Some(true) means the tunnel took it,
/// Some(false) that it has to wait.
pub fn accept(c: &mut Create, k: &Key, from: Dir, id: &str, count: u32) -> Option<bool> {
    if !filter_ok(c, k, from, id) {
        return Some(false);
    }
    if !distributes(c, k) {
        return None;
    }
    let t = c.tunnels.get_mut(k)?;
    // `canTakeItems`.
    if t.stack.is_some() || (t.mode == Mode::Synchronize && t.synced_active) {
        return Some(false);
    }
    t.stack = Some(Stack { id: id.to_string(), count });
    t.entered_from = Some(from);
    t.progress = -1;
    t.new_arrived = true;
    let t = t.clone();
    save(k, &t);
    Some(true)
}

// ---------------------------------------------------------------- handing out

/// `insertIntoTunnel`: None when that side cannot take it, else what does not fit.
fn insert_into(c: &mut Create, tk: &Key, side: Dir, id: &str, count: u32, simulate: bool) -> Option<u32> {
    if count == 0 {
        return Some(0);
    }
    if !filter_ok(c, tk, side, id) {
        return None;
    }
    let (_, mf, _) = belt::under(c, tk)?;
    let out = (tk.0, tk.1.add(0, -1, 0).offset(side));
    if let Some(left) = belt::direct_insert(c, &out, side, id, count, simulate) {
        return Some(left);
    }
    // Off the end of the belt, if nothing solid is in the way.
    if side == mf && world::is_passable(&server::get_block(state::block_pos(&out))) {
        if !simulate {
            let (nx, _, nz) = side.normal();
            let at = state::block_pos(&(tk.0, tk.1.add(0, -1, 0))).center().offset(nx as f64 * 0.6, 0.45, nz as f64 * 0.6);
            let mut n = count;
            while n > 0 {
                let put = n.min(STACK);
                if let Ok(e) = server::drop_item(&crate::assembly::stack(id, put as u8), at) {
                    server::set_velocity(e, Vec3::new(nx as f64 * 0.125, 0.125, nz as f64 * 0.125));
                }
                n -= put;
            }
        }
        return Some(0);
    }
    None
}

/// `addValidOutputsOf`: the ways a tunnel of the group can hand items out; its own sides
/// first for the tunnel that holds the stack.
fn outputs_of(c: &Create, tk: &Key, own: bool, out: &mut Vec<(Key, Dir)>) {
    let Some((seg, mf, rpm)) = belt::under(c, tk) else { return };
    let sides = sides(c, tk);
    for side_pass in [true, false] {
        if !own && side_pass {
            continue;
        }
        for d in HORIZONTAL {
            if d == mf && rpm == 0.0 {
                continue;
            }
            if own && side_pass == (d.axis() == mf.axis()) {
                continue;
            }
            if d == mf.opposite() || !sides.contains(&d) {
                continue;
            }
            let o = (seg.0, seg.1.offset(d));
            // A funnel on the next belt facing back would take it straight in again.
            let above = (o.0, o.1.add(0, 1, 0));
            if c.funnels.get(&above).is_some_and(|f| !f.extracting) && crate::funnel::facing_of(&above) == d && belt::under(c, &above).is_some() {
                continue;
            }
            let has_input = c.belt_of.contains_key(&o) || c.funnels.contains_key(&o) || c.depots.contains_key(&o) || c.chutes.contains_key(&o) || c.basins.contains_key(&o);
            if !has_input {
                if d == mf && world::is_passable(&server::get_block(state::block_pos(&o))) {
                    out.push((*tk, d));
                }
                continue;
            }
            out.push((*tk, d));
        }
    }
}

/// `BrassTunnelBlockEntity.tick` for every brass tunnel.
pub fn tick(c: &mut Create) {
    let keys: Vec<Key> = c.tunnels.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        tick_one(c, k);
    }
}

fn tick_one(c: &mut Create, k: Key) {
    if c.tunnels[&k].progress > 0 {
        c.tunnels.get_mut(&k).unwrap().progress -= 1;
    }
    let Some((_, _, rpm)) = belt::under(c, &k) else { return };
    if rpm == 0.0 {
        return;
    }
    let t = c.tunnels[&k].clone();
    if t.stack.is_none() && !t.synced_active {
        return;
    }
    if t.progress == -1 {
        let g = group(c, &k);
        let mut outs = Vec::new();
        for (i, tk) in g.iter().enumerate() {
            outputs_of(c, tk, i == 0, &mut outs);
        }
        if t.mode == Mode::Synchronize {
            let all_full = g.iter().all(|x| c.tunnels.get(x).is_some_and(|t| t.stack.is_some()));
            let all_empty = g.iter().all(|x| c.tunnels.get(x).is_none_or(|t| t.stack.is_none()));
            if all_full || all_empty {
                for x in &g {
                    if let Some(t) = c.tunnels.get_mut(x) {
                        t.synced_active = !all_empty;
                    }
                }
            }
            if !c.tunnels[&k].synced_active {
                return;
            }
        }
        let Some(s) = t.stack.clone() else { return };
        let mut filtered = Vec::new();
        let mut plain = Vec::new();
        for (tk, d) in outs {
            if insert_into(c, &tk, d, &s.id, s.count, true).is_none() {
                continue;
            }
            if filter_empty(c, &tk, d) {
                plain.push((tk, d));
            } else {
                filtered.push((tk, d));
            }
        }
        if filtered.is_empty() && plain.is_empty() {
            return;
        }
        let tm = c.tunnels.get_mut(&k).unwrap();
        tm.targets_filtered = filtered;
        tm.targets = plain;
        if tm.new_arrived {
            tm.new_arrived = false;
            tm.progress = 2;
        } else if tm.mode != Mode::Synchronize || tm.synced_active {
            tm.progress = TIMER;
        }
        return;
    }
    if t.progress != 0 {
        return;
    }
    for filtered in [true, false] {
        let list = {
            let tm = &c.tunnels[&k];
            if tm.stack.is_none() {
                break;
            }
            if filtered { tm.targets_filtered.clone() } else { tm.targets.clone() }
        };
        let entered = c.tunnels[&k].entered_from;
        let valid: Vec<(Key, Dir)> = list.into_iter().filter(|(tk, d)| !(*tk == k && Some(*d) == entered) && c.tunnels.contains_key(tk)).collect();
        distribute(c, k, &valid);
        c.tunnels.get_mut(&k).unwrap().progress = -1;
    }
    let t = c.tunnels[&k].clone();
    save(&k, &t);
}

/// `distribute`: shares the stack over the targets by the tunnel's mode.
fn distribute(c: &mut Create, k: Key, targets: &[(Key, Dir)]) {
    let n = targets.len();
    if n == 0 {
        return;
    }
    let t = c.tunnels[&k].clone();
    let Some(stack) = t.stack.clone() else { return };
    let mode = t.mode;
    let force = matches!(mode, Mode::ForcedRoundRobin | Mode::ForcedSplit);
    let split = matches!(mode, Mode::ForcedSplit | Mode::Split);
    let robin = matches!(mode, Mode::ForcedRoundRobin | Mode::RoundRobin);
    let start = match mode {
        Mode::Randomize => ((c.random() * n as f32) as usize).min(n - 1),
        Mode::PreferNearest | Mode::Synchronize => 0,
        _ => t.prev_index % n,
    };
    let mut distributed: Vec<((Key, Dir), u32)> = Vec::new();
    let mut full: HashSet<(Key, Dir)> = HashSet::new();
    let mut to_distribute = stack.count;
    let id = stack.id.clone();

    'again: for distribute_again in [true, false] {
        let mut this_cycle = to_distribute;
        let mut remaining = n;
        let mut leftovers = 0;
        for simulate in [true, false] {
            if remaining == 0 {
                break;
            }
            leftovers = 0;
            let mut index = start;
            let size = to_distribute;
            let split_size = size / remaining as u32;
            let mut split_rest = size % remaining as u32;
            let mut visited = 0;
            this_cycle = to_distribute;
            if !(force || split) && simulate {
                continue;
            }
            while visited < n {
                let pair = targets[index];
                index = (index + 1) % n;
                visited += 1;
                if full.contains(&pair) {
                    if split && simulate {
                        remaining -= 1;
                    }
                    continue;
                }
                let count = if split { split_size + (split_rest > 0) as u32 } else { size };
                let already = distributed.iter().find(|(p, _)| *p == pair).map(|(_, x)| *x);
                let mut out = count;
                if let Some(a) = already {
                    out += a;
                }
                let rem = insert_into(c, &pair.0, pair.1, &id, out, true);
                if rem.is_none() || rem == Some(if already.is_some() { count + 1 } else { count }) {
                    if force {
                        return;
                    }
                    if split && simulate {
                        remaining -= 1;
                    }
                    if !simulate {
                        full.insert(pair);
                    }
                    if robin {
                        break;
                    }
                    continue;
                }
                let rem = rem.unwrap();
                if rem > 0 && !simulate {
                    full.insert(pair);
                }
                if !simulate {
                    let put = out - rem;
                    match distributed.iter_mut().find(|(p, _)| *p == pair) {
                        Some((_, x)) => *x = put,
                        None => distributed.push((pair, put)),
                    }
                }
                leftovers += rem;
                this_cycle = this_cycle.saturating_sub(count);
                if this_cycle == 0 {
                    break;
                }
                split_rest = split_rest.saturating_sub(1);
                if !split {
                    break;
                }
            }
        }
        to_distribute = this_cycle + leftovers;
        if leftovers == 0 && distribute_again {
            break 'again;
        }
        if !split {
            break;
        }
    }

    let mut failed = 0;
    for (pair, x) in &distributed {
        failed += insert_into(c, &pair.0, pair.1, &id, *x, false).unwrap_or(*x);
    }
    let tm = c.tunnels.get_mut(&k).unwrap();
    let left = to_distribute + failed;
    tm.stack = (left > 0).then(|| Stack { id: id.clone(), count: left });
    if tm.stack.is_none() {
        tm.entered_from = None;
    }
    tm.prev_index = (tm.prev_index + 1) % n;
    if !distributed.is_empty() {
        server::play_sound("minecraft:block.wooden_trapdoor.open", state::block_pos(&k).center(), 0.2, 1.8, None);
    }
}

// ---------------------------------------------------------------- using it

/// The side of the tunnel that faces the player.
fn side_facing(player: &Player, k: &Key) -> Dir {
    let c = state::block_pos(k).center();
    let (dx, dz) = (player.location.x - c.x, player.location.z - c.z);
    if dx.abs() > dz.abs() {
        if dx > 0.0 { Dir::East } else { Dir::West }
    } else if dz > 0.0 {
        Dir::South
    } else {
        Dir::North
    }
}

/// An item sets the filter of the side facing the player; sneaking with an empty hand
/// clears it. Returns false for a plain empty hand (the mode form).
pub fn use_tunnel(c: &mut Create, player: &Player, k: Key, held: Option<&str>) -> bool {
    if held.is_none() && !player.sneaking {
        return false;
    }
    let side = side_facing(player, &k);
    let Some(t) = c.tunnels.get_mut(&k) else { return true };
    t.filters[side_index(side)] = held.map(|s| s.to_string());
    let t = t.clone();
    save(&k, &t);
    let what = held.map(crate::filter::show).unwrap_or_else(|| "anything".into());
    server::send_action_bar(player.id, &format!("§6Brass Tunnel§7, {} side: lets through §f{what}", side.name()));
    true
}

pub fn form(player: &Player, t: &Tunnel) -> Result<u32, String> {
    let initial = ALL_MODES.iter().position(|m| *m == t.mode).unwrap_or(0) as u32;
    let form = Form::input("Brass Tunnel").label("How it shares items between its outputs.").dropdown("Distribution mode", &MODES, initial).submit("Set");
    panels::show_form(player, &form)
}

/// The mode applies to every tunnel linked with it.
pub fn set_mode(c: &mut Create, k: Key, choice: u32) {
    let mode = ALL_MODES[(choice as usize).min(6)];
    for tk in group(c, &k) {
        if let Some(t) = c.tunnels.get_mut(&tk) {
            t.mode = mode;
            let t = t.clone();
            save(&tk, &t);
        }
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let t = c.tunnels.get(k)?;
    let mode = MODES[ALL_MODES.iter().position(|m| *m == t.mode).unwrap_or(0)];
    let held = t.stack.as_ref().map(|s| format!("§f{} x{}", s.id, s.count)).unwrap_or_else(|| "§fnothing".into());
    let filters: Vec<String> = HORIZONTAL.iter().filter_map(|d| t.filters[side_index(*d)].as_ref().map(|f| format!("{} {f}", d.name()))).collect();
    let f = if filters.is_empty() { String::new() } else { format!(" §7| filters §f{}", filters.join(", ")) };
    Some(format!("§6Brass Tunnel§7: {mode} §7| linked {} §7| holds {held}{f}", group(c, k).len()))
}
