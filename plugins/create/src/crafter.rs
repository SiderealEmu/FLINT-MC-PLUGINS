//! The mechanical crafter (`content/kinetics/crafter`).
//!
//! Crafters standing side by side, facing the same way, pass their items along the way each
//! points (up, down, left or right as seen from the front) to the one at the end of the
//! chain, which crafts the grid the items form and puts the result into the block it points
//! at (or drops it). They start when every crafter of the chain holds an item or a slot
//! cover, or on a redstone signal with what they hold.

use crate::kinetics::{Dir, Kind, Orient, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::recipes::Grid;
use crate::state::{self, Key, Stack};
use crate::{data, inv, world};
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const COVER: &str = "create:crafter_slot_cover";

/// `MechanicalCrafterBlockEntity.Phase`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Accepting,
    Assembling,
    Exporting,
    Waiting,
    Crafting,
    Inserting,
}

const PHASES: [Phase; 7] = [Phase::Idle, Phase::Accepting, Phase::Assembling, Phase::Exporting, Phase::Waiting, Phase::Crafting, Phase::Inserting];

/// `Pointing`: where a crafter passes its items, as seen from its front.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pointing {
    #[default]
    Up,
    Right,
    Down,
    Left,
}

const POINTINGS: [Pointing; 4] = [Pointing::Up, Pointing::Right, Pointing::Down, Pointing::Left];

impl Pointing {
    fn name(self) -> &'static str {
        match self {
            Pointing::Up => "up",
            Pointing::Right => "right",
            Pointing::Down => "down",
            Pointing::Left => "left",
        }
    }
}

/// One cell of the items a crafter carries (`GroupedItems`): where it sits in the grid (x to
/// the right, y up) and what it is (count 0: an empty, covered slot).
pub type Cell = (i32, i32, Stack);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crafter {
    pub pointing: Pointing,
    pub slot: Option<Stack>,
    pub covered: bool,
    pub phase: Phase,
    pub countdown: i32,
    pub grid: Vec<Cell>,
    pub powered: bool,
    /// Sides joined to the crafter there (`ConnectedInputHandler`): items put into one go
    /// to the first free slot of the group. A bit per `Dir::ALL` index.
    pub links: u8,
}

fn encode(c: &Crafter) -> String {
    let slot = c.slot.as_ref().map(|s| format!("{}*{}", s.id, s.count)).unwrap_or_default();
    let grid: Vec<String> = c.grid.iter().map(|(x, y, s)| format!("{x},{y},{}*{}", s.id, s.count)).collect();
    let phase = PHASES.iter().position(|p| *p == c.phase).unwrap_or(0);
    let point = POINTINGS.iter().position(|p| *p == c.pointing).unwrap_or(0);
    format!("{point}|{slot}|{}|{phase}|{}|{}|{}|{}", c.covered as u8, c.countdown, c.powered as u8, grid.join(";"), c.links)
}

fn stack_of(s: &str) -> Option<Stack> {
    let (id, n) = s.rsplit_once('*')?;
    Some(Stack { id: id.to_string(), count: n.parse().ok()? })
}

fn decode(s: &str) -> Crafter {
    let p: Vec<&str> = s.split('|').collect();
    let n = |i: usize| p.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let grid = p.get(6).map_or(Vec::new(), |g| {
        g.split(';')
            .filter_map(|c| {
                let mut it = c.splitn(3, ',');
                let x = it.next()?.parse().ok()?;
                let y = it.next()?.parse().ok()?;
                Some((x, y, stack_of(it.next()?)?))
            })
            .collect()
    });
    Crafter {
        pointing: POINTINGS[(n(0) as usize).min(3)],
        slot: p.get(1).and_then(|v| stack_of(v)),
        covered: n(2) == 1,
        phase: PHASES[(n(3) as usize).min(6)],
        countdown: n(4),
        powered: n(5) == 1,
        grid,
        links: n(7) as u8,
    }
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    c.crafters.insert(k, decode(data));
}

fn save(c: &Create, k: &Key) {
    if let Some(cr) = c.crafters.get(k) {
        save_thing(k, "crafter", encode(cr));
    }
}

fn facing(c: &Create, k: &Key) -> Option<Dir> {
    match c.parts.get(k) {
        Some(e) if e.part.kind == Kind::Crafter => match e.part.orient {
            Orient::Facing(d) => Some(d),
            _ => None,
        },
        _ => None,
    }
}

/// `MechanicalCrafterBlock.getTargetDirection`: right and left as a player facing the front
/// sees them.
pub fn target_dir(facing: Dir, p: Pointing) -> Dir {
    match p {
        Pointing::Up => Dir::Up,
        Pointing::Down => Dir::Down,
        Pointing::Right => facing.ccw(),
        Pointing::Left => facing.cw(),
    }
}

fn dir_of(c: &Create, k: &Key) -> Option<Dir> {
    Some(target_dir(facing(c, k)?, c.crafters.get(k)?.pointing))
}

/// `RecipeGridHandler.getTargetingCrafter`.
fn target(c: &Create, k: &Key) -> Option<Key> {
    let f = facing(c, k)?;
    let t = (k.0, k.1.offset(dir_of(c, k)?));
    (facing(c, &t) == Some(f) && c.crafters.contains_key(&t)).then_some(t)
}

/// `RecipeGridHandler.getPrecedingCrafters`.
fn preceding(c: &Create, k: &Key) -> Vec<Key> {
    let (Some(f), Some(to)) = (facing(c, k), dir_of(c, k)) else { return Vec::new() };
    let mut out = Vec::new();
    for d in [Dir::Down, Dir::Up, Dir::North, Dir::South, Dir::West, Dir::East] {
        if d.axis() == f.axis() || d == to {
            continue;
        }
        let n = (k.0, k.1.offset(d));
        if facing(c, &n) == Some(f) && dir_of(c, &n) == Some(d.opposite()) {
            out.push(n);
        }
    }
    out
}

/// `getAllCraftersOfChainIf`: the crafters joined to `root`, or None when one fails `test`
/// (unless started by redstone), none passes it, or the chain loops.
fn chain_if(c: &Create, root: Key, test: &dyn Fn(&Crafter) -> bool, powered: bool) -> Option<Vec<Key>> {
    let mut crafters = Vec::new();
    let mut frontier: Vec<(Key, Option<Key>)> = vec![(root, None)];
    let mut visited = HashSet::new();
    let (mut empty, mut all_empty) = (false, true);
    while !frontier.is_empty() {
        let (cur, last) = frontier.remove(0);
        if !visited.insert(cur) {
            return None;
        }
        if c.crafters.get(&cur).is_some_and(|cr| test(cr)) {
            all_empty = false;
        } else {
            empty = true;
        }
        crafters.push(cur);
        if let Some(t) = target(c, &cur).filter(|t| Some(*t) != last) {
            frontier.push((t, Some(cur)));
        }
        for p in preceding(c, &cur) {
            if Some(p) != last {
                frontier.push((p, Some(cur)));
            }
        }
    }
    if (empty && !powered) || all_empty {
        None
    } else {
        Some(crafters)
    }
}

/// `getCountDownSpeed`.
fn countdown_speed(c: &Create, k: &Key) -> i32 {
    let s = c.speed_at(k);
    if s == 0.0 {
        0
    } else {
        (s.abs() as i32).clamp(4, 250)
    }
}

/// `checkCompletedRecipe`.
fn check(c: &mut Create, k: Key, powered: bool) {
    if c.speed_at(&k) == 0.0 {
        return;
    }
    let test: &dyn Fn(&Crafter) -> bool = if powered { &|cr| cr.slot.is_some() } else { &|cr| cr.slot.is_some() || cr.covered };
    let Some(chain) = chain_if(c, k, test, powered) else { return };
    for m in &chain {
        // `begin`.
        let first = preceding(c, m).is_empty();
        let cr = c.crafters.get_mut(m).unwrap();
        cr.phase = Phase::Accepting;
        let item = cr.slot.take().unwrap_or(Stack { id: String::new(), count: 0 });
        cr.grid = vec![(0, 0, item)];
        if first {
            cr.phase = Phase::Assembling;
            cr.countdown = 1;
        }
    }
    for m in &chain {
        save(c, m);
    }
}

/// `continueIfAllPrecedingFinished`.
fn continue_if_ready(c: &mut Create, k: &Key) {
    if preceding(c, k).iter().all(|p| c.crafters.get(p).is_some_and(|cr| cr.phase == Phase::Waiting)) {
        let cr = c.crafters.get_mut(k).unwrap();
        cr.phase = Phase::Assembling;
        cr.countdown = 1;
    }
}

/// `GroupedItems.mergeOnto`.
fn merge(from: Vec<Cell>, onto: &mut Vec<Cell>, p: Pointing) {
    let dx = match p {
        Pointing::Left => 1,
        Pointing::Right => -1,
        _ => 0,
    };
    let dy = match p {
        Pointing::Down => 1,
        Pointing::Up => -1,
        _ => 0,
    };
    for (x, y, s) in from {
        onto.retain(|c| (c.0, c.1) != (x + dx, y + dy));
        onto.push((x + dx, y + dy, s));
    }
}

/// `MechanicalCraftingInput.of`: the grid's items, trimmed to what is not empty, as rows from
/// the top.
fn input(grid: &[Cell]) -> (usize, usize, Vec<Option<String>>) {
    let full: Vec<&Cell> = grid.iter().filter(|c| c.2.count > 0).collect();
    if full.is_empty() {
        return (0, 0, Vec::new());
    }
    let (min_x, max_x) = (full.iter().map(|c| c.0).min().unwrap(), full.iter().map(|c| c.0).max().unwrap());
    let (min_y, max_y) = (full.iter().map(|c| c.1).min().unwrap(), full.iter().map(|c| c.1).max().unwrap());
    let (w, h) = ((max_x - min_x + 1) as usize, (max_y - min_y + 1) as usize);
    let mut out = vec![None; w * h];
    for c in full {
        out[(max_y - c.1) as usize * w + (c.0 - min_x) as usize] = Some(c.2.id.clone());
    }
    (w, h, out)
}

fn accepts(ing: u16, item: &str) -> bool {
    data::GRID_INGREDIENTS[ing as usize - 1].contains(&item)
}

/// The crafting recipe the items make, if any: what it makes and how many.
pub fn find(w: usize, h: usize, cells: &[Option<String>]) -> Option<(&'static str, u8)> {
    let items: Vec<&str> = cells.iter().flatten().map(|s| s.as_str()).collect();
    for r in data::GRID {
        match r {
            Grid::Shaped { width, height, cells: want, mirrored, result, count, .. } => {
                if *width as usize != w || *height as usize != h {
                    continue;
                }
                let fits = |flip: bool| {
                    (0..h).all(|y| {
                        (0..w).all(|x| {
                            let wx = if flip { w - 1 - x } else { x };
                            match (want[y * w + wx], &cells[y * w + x]) {
                                (0, None) => true,
                                (i, Some(item)) if i > 0 => accepts(i, item),
                                _ => false,
                            }
                        })
                    })
                };
                if fits(false) || (*mirrored && fits(true)) {
                    return Some((result, *count));
                }
            }
            Grid::Shapeless { ingredients, result, count, .. } => {
                if ingredients.len() != items.len() {
                    continue;
                }
                if matches_all(ingredients, &items, &mut vec![false; items.len()]) {
                    return Some((result, *count));
                }
            }
        }
    }
    None
}

fn matches_all(ings: &[u16], items: &[&str], used: &mut Vec<bool>) -> bool {
    let Some((first, rest)) = ings.split_first() else { return true };
    for i in 0..items.len() {
        if !used[i] && accepts(*first, items[i]) {
            used[i] = true;
            if matches_all(rest, items, used) {
                return true;
            }
            used[i] = false;
        }
    }
    false
}

/// `Item.getCraftingRemainingItem` for the items with one.
fn remainder(id: &str) -> Option<&'static str> {
    match id {
        "minecraft:milk_bucket" | "minecraft:water_bucket" | "minecraft:lava_bucket" | "minecraft:powder_snow_bucket" => Some("minecraft:bucket"),
        "minecraft:honey_bottle" | "minecraft:dragon_breath" => Some("minecraft:glass_bottle"),
        _ => None,
    }
}

fn front(c: &Create, k: &Key) -> Location {
    let f = facing(c, k).unwrap_or(Dir::North);
    let o = Pos::new(0, 0, 0).offset(f);
    state::block_pos(k).center().offset(o.x as f64 * 0.75, o.y as f64 * 0.75, o.z as f64 * 0.75)
}

/// `eject`: drops what one crafter holds out of its front.
fn eject(c: &mut Create, k: &Key) {
    let at = front(c, k);
    let Some(cr) = c.crafters.get_mut(k) else { return };
    let mut drops: Vec<(String, u32)> = cr.grid.drain(..).filter(|c| c.2.count > 0).map(|c| (c.2.id, c.2.count)).collect();
    if let Some(s) = cr.slot.take() {
        drops.push((s.id, s.count));
    }
    cr.phase = Phase::Idle;
    cr.countdown = 0;
    for (id, n) in drops {
        let _ = server::drop_item(&crate::assembly::stack(&id, n as u8), at);
    }
    save(c, k);
}

/// `ejectWholeGrid`.
pub fn eject_all(c: &mut Create, k: &Key) {
    let always: &dyn Fn(&Crafter) -> bool = &|_| true;
    if let Some(chain) = chain_if(c, *k, always, false) {
        for m in chain {
            eject(c, &m);
        }
    }
}

/// `tryInsert`: the result goes into what the crafter points at, or drops.
fn try_insert(c: &mut Create, k: &Key) {
    let Some(d) = dir_of(c, k) else { return };
    let out = (k.0, k.1.offset(d));
    if !inv::has_inventory(c, &out) || c.crafters.contains_key(&out) {
        eject_all(c, k);
        return;
    }
    let grid = std::mem::take(&mut c.crafters.get_mut(k).unwrap().grid);
    let mut left = Vec::new();
    for (x, y, s) in grid {
        if s.count == 0 {
            continue;
        }
        let n = if crate::belt::is_belt(c, &out) {
            crate::belt::insert_at(c, &out, Some(d.opposite()), &s.id, s.count, false)
        } else {
            inv::insert(c, &out, &s.id, s.count, false)
        };
        if n > 0 {
            left.push((x, y, Stack { id: s.id, count: n }));
        }
    }
    let empty = left.is_empty();
    let cr = c.crafters.get_mut(k).unwrap();
    cr.grid = left;
    if empty {
        eject_all(c, k);
    } else {
        cr.phase = Phase::Inserting;
        save(c, k);
    }
}

pub fn tick(c: &mut Create) {
    let lazy = c.tick % 20 == 0;
    let keys: Vec<Key> = c.crafters.keys().copied().collect();
    for k in keys {
        if !c.crafters.contains_key(&k) || !world::loaded(&k) {
            continue;
        }
        let speed = countdown_speed(c, &k);
        let rpm = c.speed_at(&k).abs();
        if lazy && rpm > 0.0 && rpm < 5.0 {
            crate::advancements::note(&k, "crafter_lazy_000");
        }
        let pos = state::block_pos(&k);
        let phase = c.crafters[&k].phase;
        match phase {
            Phase::Assembling => {
                let cr = c.crafters.get_mut(&k).unwrap();
                cr.countdown -= speed;
                if cr.countdown >= 0 {
                    continue;
                }
                cr.countdown = 0;
                if target(c, &k).is_some() {
                    let cr = c.crafters.get_mut(&k).unwrap();
                    cr.phase = Phase::Exporting;
                    cr.countdown = if cr.grid.iter().all(|c| c.2.count == 0) { 0 } else { 1000 };
                    save(c, &k);
                    continue;
                }
                let grid = c.crafters[&k].grid.clone();
                let (w, h, cells) = input(&grid);
                match find(w, h, &cells) {
                    Some((result, n)) => {
                        let mut made = vec![(0, 0, Stack { id: result.to_string(), count: n as u32 })];
                        let left: Vec<&'static str> = grid.iter().filter(|c| c.2.count > 0).filter_map(|c| remainder(&c.2.id)).collect();
                        for (i, r) in left.into_iter().enumerate() {
                            merge(vec![(i as i32, 0, Stack { id: r.to_string(), count: 1 })], &mut made, Pointing::Left);
                        }
                        let cr = c.crafters.get_mut(&k).unwrap();
                        cr.grid = made;
                        cr.phase = Phase::Crafting;
                        cr.countdown = 2000;
                        save(c, &k);
                    }
                    None => eject_all(c, &k),
                }
            }
            Phase::Exporting => {
                let cr = c.crafters.get_mut(&k).unwrap();
                cr.countdown -= speed;
                if cr.countdown >= 0 {
                    continue;
                }
                cr.countdown = 0;
                let Some(t) = target(c, &k) else {
                    eject_all(c, &k);
                    continue;
                };
                let cr = c.crafters.get_mut(&k).unwrap();
                let grid = std::mem::take(&mut cr.grid);
                let p = cr.pointing;
                let empty = grid.iter().all(|c| c.2.count == 0);
                cr.phase = Phase::Waiting;
                let tc = c.crafters.get_mut(&t).unwrap();
                merge(grid, &mut tc.grid, p);
                let pitch = tc.grid.len() as f32 / 16.0 + 0.5;
                if !empty {
                    server::play_sound("minecraft:block.wooden_button.click_on", pos.center(), 1.0, pitch, None);
                }
                continue_if_ready(c, &t);
                save(c, &k);
                save(c, &t);
            }
            Phase::Crafting => {
                let cr = c.crafters.get_mut(&k).unwrap();
                let prev = cr.countdown;
                cr.countdown -= speed;
                if cr.countdown < 1000 && prev >= 1000 {
                    server::play_sound("minecraft:block.wooden_button.click_on", pos.center(), 1.0, 2.0, None);
                    server::play_sound("minecraft:block.smithing_table.use", pos.center(), 0.4, 1.2, None);
                    let at = front(c, &k);
                    let _ = server::spawn_particle("minecraft:crit", at, 8, Vec3::new(0.2, 0.2, 0.2), 0.1, None);
                }
                if c.crafters[&k].countdown < 0 {
                    c.crafters.get_mut(&k).unwrap().countdown = 0;
                    try_insert(c, &k);
                }
            }
            Phase::Inserting => {
                let to = dir_of(c, &k).map(|d| (k.0, k.1.offset(d)));
                if lazy || to.is_some_and(|t| crate::belt::is_belt(c, &t)) {
                    try_insert(c, &k);
                }
            }
            Phase::Idle if lazy && c.crafters[&k].slot.is_some() => check(c, k, false),
            _ => {}
        }
    }
}

/// `neighborChanged`: a rising redstone signal starts the chain with what it holds.
pub fn redstone(c: &mut Create, k: Key, powered: bool) {
    let Some(cr) = c.crafters.get_mut(&k) else { return };
    let rising = powered && !cr.powered;
    cr.powered = powered;
    save(c, &k);
    if rising && c.crafters[&k].phase != Phase::Accepting {
        check(c, k, true);
    }
}

fn bit(d: Dir) -> u8 {
    1 << Dir::ALL.iter().position(|x| *x == d).unwrap_or(0)
}

/// Whether two neighbouring crafters are joined: both say so, and face the same way.
fn joined(c: &Create, k: &Key, d: Dir) -> bool {
    let n = (k.0, k.1.offset(d));
    facing(c, k).is_some()
        && facing(c, k) == facing(c, &n)
        && c.crafters.get(k).is_some_and(|cr| cr.links & bit(d) != 0)
        && c.crafters.get(&n).is_some_and(|cr| cr.links & bit(d.opposite()) != 0)
}

/// The crafters joined to `k`, top row first, each row from its left as the front is seen
/// (`ConnectedInput.data`, in a steady order).
pub fn group(c: &Create, k: &Key) -> Vec<Key> {
    let mut out = vec![*k];
    let mut i = 0;
    while i < out.len() && out.len() < 64 {
        let at = out[i];
        for d in Dir::ALL {
            let n = (at.0, at.1.offset(d));
            if !out.contains(&n) && joined(c, &at, d) {
                out.push(n);
            }
        }
        i += 1;
    }
    if let Some(f) = facing(c, k) {
        let right = f.ccw();
        let (rx, _, rz) = right.normal();
        out.sort_by_key(|q| (-q.1.y, q.1.x * rx + q.1.z * rz));
    }
    out
}

/// Automation puts items into a crafter's group: each goes to the first free slot.
pub fn insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let mut left = count;
    let mut taken: Vec<Key> = Vec::new();
    for m in group(c, k) {
        if left == 0 {
            break;
        }
        let free = c.crafters.get(&m).is_some_and(|cr| cr.phase == Phase::Idle && !cr.covered && cr.slot.is_none());
        if free && !taken.contains(&m) {
            left = insert_one(c, &m, id, left, simulate);
            taken.push(m);
        }
    }
    left
}

/// Puts items into a crafter's slot (`Inventory.insertItem`: one item, only while idle and
/// uncovered): what does not fit.
pub fn insert_one(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let Some(cr) = c.crafters.get_mut(k) else { return count };
    if count == 0 || cr.phase != Phase::Idle || cr.covered || cr.slot.is_some() {
        return count;
    }
    if !simulate {
        cr.slot = Some(Stack { id: id.to_string(), count: 1 });
        server::play_sound("minecraft:entity.item_frame.add_item", state::block_pos(k).center(), 0.25, 0.5, None);
        save(c, k);
        check(c, *k, false);
    }
    count - 1
}

/// `MechanicalCrafterBlock.useItemOn`: on the front only (the other faces do nothing).
pub fn interact(c: &mut Create, player: &Player, k: Key, item: Option<&ItemStack>) {
    let Some(cr) = c.crafters.get(&k) else { return };
    if let (Some(face), Some(f)) = (crate::contraption::clicked_face(player, &k), facing(c, &k)) {
        if face != f {
            return;
        }
    }
    if cr.phase != Phase::Idle {
        eject_all(c, &k);
        return;
    }
    match item {
        Some(it) if it.id == COVER => {
            let cr = c.crafters.get_mut(&k).unwrap();
            if cr.covered || cr.slot.is_some() {
                return;
            }
            cr.covered = true;
            if player.game_mode != GameMode::Creative {
                server::take_item(player.id, COVER, 1);
            }
            save(c, &k);
            check(c, k, false);
        }
        Some(it) => {
            let id = crate::assembly::id_of(it);
            if insert_one(c, &k, &id, 1, false) == 0 && player.game_mode != GameMode::Creative {
                server::take_item(player.id, &it.id, 1);
            }
        }
        None => {
            let cr = c.crafters.get_mut(&k).unwrap();
            if let Some(s) = cr.slot.take() {
                let _ = player.give_stack(&crate::assembly::stack(&s.id, s.count as u8));
            } else if cr.covered {
                cr.covered = false;
                if player.game_mode != GameMode::Creative {
                    let _ = player.give(COVER, 1);
                }
            }
            save(c, &k);
        }
    }
}

/// `onWrenched`: on the front the crafter points the next way round; on a side with a
/// crafter beside it facing the same way, the two join their inputs, or part
/// (`ConnectedInputHandler.toggleConnection`).
pub fn wrench(c: &mut Create, player: &Player, k: Key) {
    let f = facing(c, &k);
    if let (Some(face), Some(f)) = (crate::contraption::clicked_face(player, &k), f) {
        // `EdgeInteractionHandler`: a click near the edge of an open side (not the front)
        // joins with the crafter beyond that edge. The side between two crafters can't be
        // seen, so this is how players reach it.
        let edge = edge_of(c, &k, face, f);
        if edge.is_some() || face.axis() != f.axis() {
            let face = edge.unwrap_or(face);
            let n = (k.0, k.1.offset(face));
            if facing(c, &n) != Some(f) || !c.crafters.contains_key(&n) {
                return;
            }
            let on = !joined(c, &k, face);
            for (at, d) in [(k, face), (n, face.opposite())] {
                if let Some(cr) = c.crafters.get_mut(&at) {
                    if on {
                        cr.links |= bit(d);
                    } else {
                        cr.links &= !bit(d);
                    }
                }
                save(c, &at);
            }
            let word = if on { "inputs joined" } else { "inputs parted" };
            server::send_action_bar(player.id, &format!("§6Mechanical Crafter§7: §f{word} §7({} in the group)", group(c, &k).len()));
            server::play_sound("minecraft:block.copper.place", state::block_pos(&k).center(), 0.6, 1.2, None);
            return;
        }
    }
    let Some(cr) = c.crafters.get_mut(&k) else { return };
    let i = POINTINGS.iter().position(|p| *p == cr.pointing).unwrap_or(0);
    cr.pointing = POINTINGS[(i + 1) % 4];
    server::send_action_bar(player.id, &format!("§6Mechanical Crafter§7: points §f{}", cr.pointing.name()));
    save(c, &k);
}

/// `EdgeInteractionHandler.getActivatedDirection` with `ConnectedInputHandler.shouldConnect`:
/// the way to the crafter whose edge strip (the outer 3/16 of the clicked side, towards it)
/// the click landed on. The clicked side and the neighbour's same side must be open.
fn edge_of(c: &Create, k: &Key, face: Dir, f: Dir) -> Option<Dir> {
    if face == f {
        return None;
    }
    let click = server::clicked().filter(|b| state::key(&b.pos) == *k)?;
    let open = |p: Pos| world::is_passable(&crate::contraption::block(k.0, p));
    if !open(k.1.offset(face)) {
        return None;
    }
    let at = [click.at.x, click.at.y, click.at.z];
    Dir::ALL.into_iter().find(|d| {
        if d.axis() == face.axis() || d.axis() == f.axis() {
            return false;
        }
        let n = k.1.offset(*d);
        if facing(c, &(k.0, n)) != Some(f) || !c.crafters.contains_key(&(k.0, n)) || !open(n.offset(face)) {
            return false;
        }
        let i = match d.axis() {
            crate::kinetics::Axis::X => 0,
            crate::kinetics::Axis::Y => 1,
            crate::kinetics::Axis::Z => 2,
        };
        if d.positive() { at[i] >= 13.0 / 16.0 } else { at[i] <= 3.0 / 16.0 }
    })
}

/// A block changed: crafters come and go. A new one beside a crafter facing the same way
/// takes that one as its target (`getStateForPlacement` on a crafter's side); one under
/// another points up into it.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let is = |s: &str| crate::blocks::parse(s).is_some_and(|p| p.kind == Kind::Crafter);
    if is(old) && !is(new) {
        if let Some(cr) = c.crafters.get(&k) {
            let at = state::block_pos(&k).center();
            let mut drops: Vec<(String, u32)> = cr.grid.iter().filter(|c| c.2.count > 0).map(|c| (c.2.id.clone(), c.2.count)).collect();
            if let Some(s) = &cr.slot {
                drops.push((s.id.clone(), s.count));
            }
            if cr.covered {
                drops.push((COVER.to_string(), 1));
            }
            crate::machines::drop_stacks(&drops, at);
        }
        c.crafters.remove(&k);
        delete_thing(&k);
    }
    if is(new) && !c.crafters.contains_key(&k) {
        let mut cr = Crafter { powered: world::powered(&k), ..Crafter::default() };
        if let Some(f) = crate::blocks::parse(new).and_then(|p| match p.orient {
            Orient::Facing(d) => Some(d),
            _ => None,
        }) {
            // Point at a neighbouring crafter facing the same way, below first.
            for p in [Pointing::Down, Pointing::Left, Pointing::Right, Pointing::Up] {
                let n = (k.0, k.1.offset(target_dir(f, p)));
                if facing(c, &n) == Some(f) && dir_of(c, &n).map(|d| n.1.offset(d)) != Some(k.1) {
                    cr.pointing = p;
                    break;
                }
            }
        }
        c.crafters.insert(k, cr);
        save(c, &k);
    }
}

pub fn describe(c: &Create, k: &Key) -> String {
    let Some(cr) = c.crafters.get(k) else { return String::new() };
    let slot = match (&cr.slot, cr.covered) {
        (Some(s), _) => s.id.clone(),
        (None, true) => "slot cover".into(),
        _ => "empty".into(),
    };
    let grid: Vec<String> = cr.grid.iter().filter(|c| c.2.count > 0).map(|c| format!("{} x{}", c.2.id, c.2.count)).collect();
    let mut s = format!(" §7| points §f{} §7| slot §f{slot} §7| {:?}", cr.pointing.name(), cr.phase);
    let n = group(c, k).len();
    if n > 1 {
        s += &format!(" §7| inputs joined with §f{}", n - 1);
    }
    if !grid.is_empty() {
        s += &format!(" §7| holds §f{}", grid.join(", "));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(rows: &[&[&str]]) -> (usize, usize, Vec<Option<String>>) {
        let w = rows[0].len();
        let v = rows.iter().flat_map(|r| r.iter().map(|s| (!s.is_empty()).then(|| s.to_string()))).collect();
        (w, rows.len(), v)
    }

    #[test]
    fn recipes() {
        let (w, h, g) = cells(&[&["minecraft:oak_planks", "minecraft:oak_planks"], &["minecraft:oak_planks", "minecraft:oak_planks"]]);
        assert_eq!(find(w, h, &g), Some(("minecraft:crafting_table", 1)));
        let (w, h, g) = cells(&[&["minecraft:oak_planks"], &["minecraft:oak_planks"]]);
        assert_eq!(find(w, h, &g), Some(("minecraft:stick", 4)));
        let (w, h, g) = cells(&[&["minecraft:stick", "minecraft:oak_planks"]]);
        assert_eq!(find(w, h, &g), None);
        // Shapeless, in any order.
        let (w, h, g) = cells(&[&["minecraft:sugar", "minecraft:egg", "minecraft:pumpkin"]]);
        assert_eq!(find(w, h, &g), Some(("minecraft:pumpkin_pie", 1)));
        // A mechanical crafting recipe, bigger than the table's grid.
        let a = "create:andesite_alloy";
        let p = "minecraft:oak_planks";
        let st = "minecraft:stone";
        let (w, h, g) = cells(&[&["", a, a, a, ""], &[a, a, p, a, a], &[a, p, st, p, a], &[a, a, p, a, a], &["", a, a, a, ""]]);
        assert_eq!(find(w, h, &g), Some(("create:crushing_wheel", 2)));
    }

    #[test]
    fn grid_and_saving() {
        // Items from crafters to the right of and above the target land right and up of it.
        let mut onto = vec![(0, 0, Stack { id: "a".into(), count: 1 })];
        merge(vec![(0, 0, Stack { id: "b".into(), count: 1 })], &mut onto, Pointing::Left);
        merge(vec![(0, 0, Stack { id: "c".into(), count: 1 })], &mut onto, Pointing::Down);
        let (w, h, cells) = input(&onto);
        assert_eq!((w, h), (2, 2));
        assert_eq!(cells, vec![Some("c".to_string()), None, Some("a".to_string()), Some("b".to_string())]);
        let cr = Crafter { pointing: Pointing::Left, slot: Some(Stack { id: "minecraft:stick".into(), count: 1 }), covered: false, phase: Phase::Exporting, countdown: 400, grid: onto, powered: true, links: 0 };
        assert_eq!(decode(&encode(&cr)), cr);
        assert_eq!(target_dir(Dir::South, Pointing::Right), Dir::East);
    }
}
