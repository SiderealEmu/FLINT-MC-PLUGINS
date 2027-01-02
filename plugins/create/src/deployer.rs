//! The deployer and the depot (`DeployerBlockEntity`, `DeployerHandler`,
//! `BeltDeployerCallbacks`, `DepotBehaviour`).
//!
//! A deployer holds one stack and, while it turns, reaches two blocks ahead and uses it
//! there like a player would: right-click (place blocks, apply items, buckets, bone meal,
//! shears, tools) or, in punch mode, left-click (hit mobs, mine blocks). Facing down at a
//! depot it runs deploying recipes, and sand paper polishes, on the depot's item.

use crate::data;
use crate::kinetics::{Dir, Orient, Pos};
use crate::machines::{inside, item_entities, on_ground};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::recipes::{self, Out};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;

pub const DEPOT: &str = "create:depot";

/// Where the arm is in its cycle (`DeployerBlockEntity.State`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Waiting,
    Expanding,
    Retracting,
}

pub const DEPLOYER: &str = "create:deployer";

/// A deployer's own state.
#[derive(Clone, Debug, Default)]
pub struct Deployer {
    pub held: Option<ItemStack>,
    pub punch: bool,
    pub phase: Phase,
    pub timer: i32,
    /// The block it is mining in punch mode, and how far along (`blockBreakingProgress`).
    pub breaking: Option<(Pos, f32)>,
    /// What it picked up and cannot hold (`overflowItems`): it stops until they are taken.
    pub overflow: Vec<Stack>,
    /// Reaching out to meet a punching deployer facing it (`fistBump`).
    pub bump: bool,
}

/// A depot's contents (`DepotBehaviour`): the item on it, what processing made besides,
/// and the item entity that shows the item.
#[derive(Clone, Debug, Default)]
pub struct Depot {
    pub held: Option<Stack>,
    pub outputs: Vec<Stack>,
    pub shown: Option<i32>,
}

// ---------------------------------------------------------------- storage

const SEP: char = '\u{1f}';

pub fn encode_stack(s: &ItemStack) -> String {
    let ench: Vec<String> = s.enchantments.iter().map(|e| format!("{}={}", e.id, e.level)).collect();
    [s.id.clone(), s.count.to_string(), s.damage.to_string(), ench.join(";"), s.components.clone().unwrap_or_default()].join(&SEP.to_string())
}

pub fn decode_stack(s: &str) -> Option<ItemStack> {
    let p: Vec<&str> = s.split(SEP).collect();
    if p.len() < 3 || p[0].is_empty() {
        return None;
    }
    let mut it = crate::assembly::stack(p[0], p[1].parse().unwrap_or(1));
    it.damage = p[2].parse().unwrap_or(0);
    if let Some(e) = p.get(3) {
        for x in e.split(';').filter(|x| !x.is_empty()) {
            if let Some((id, lvl)) = x.split_once('=') {
                it = it.enchant(id, lvl.parse().unwrap_or(1));
            }
        }
    }
    if let Some(c) = p.get(4).filter(|c| !c.is_empty()) {
        it.components = Some(c.to_string());
    }
    Some(it)
}

fn stacks(v: &[Stack]) -> String {
    v.iter().map(|s| format!("{}*{}", s.id, s.count)).collect::<Vec<_>>().join(",")
}

fn parse_stacks(s: &str) -> Vec<Stack> {
    s.split(',')
        .filter_map(|x| {
            let (id, n) = x.rsplit_once('*')?;
            Some(Stack { id: id.to_string(), count: n.parse().ok()? })
        })
        .collect()
}

pub fn save_deployer(k: &Key, d: &Deployer) {
    let phase = match d.phase {
        Phase::Waiting => 0,
        Phase::Expanding => 1,
        Phase::Retracting => 2,
    };
    let held = d.held.as_ref().map(encode_stack).unwrap_or_default();
    save_thing(k, "deployer", format!("{}|{}|{}|{}|{}", d.punch as u8, phase, d.timer, stacks(&d.overflow), held));
}

pub fn load_deployer(data: &str) -> Deployer {
    let mut p = data.splitn(5, '|');
    let mut next = || p.next().unwrap_or("");
    let punch = next() == "1";
    let phase = match next() {
        "1" => Phase::Expanding,
        "2" => Phase::Retracting,
        _ => Phase::Waiting,
    };
    let timer = next().parse().unwrap_or(0);
    let overflow = parse_stacks(next());
    let held = decode_stack(next());
    Deployer { held, punch, phase, timer, breaking: None, overflow, bump: false }
}

pub fn save_depot(k: &Key, d: &Depot) {
    let held = d.held.as_ref().map(|s| format!("{}*{}", s.id, s.count)).unwrap_or_default();
    save_thing(k, "depot", format!("{held}|{}", stacks(&d.outputs)));
}

pub fn load_depot(data: &str) -> Depot {
    let (h, o) = data.split_once('|').unwrap_or((data, ""));
    Depot { held: parse_stacks(h).into_iter().next(), outputs: parse_stacks(o), shown: None }
}

// ---------------------------------------------------------------- blocks coming and going

/// A block changed: depots come and go with their contents; a deployer that goes drops
/// what it held.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new));
    if old == DEPOT && new != DEPOT {
        drop_depot(c, &k);
    }
    if new == DEPOT && !c.depots.contains_key(&k) {
        c.depots.insert(k, Depot::default());
        save_depot(&k, &Depot::default());
    }
}

/// A depot (or an item drain) went away: what was on it drops.
pub fn drop_depot(c: &mut Create, k: &Key) {
    if let Some(d) = c.depots.remove(k) {
        if let Some(id) = d.shown {
            server::remove_entity(id);
        }
        let mut all: Vec<Stack> = d.held.into_iter().collect();
        all.extend(d.outputs);
        for s in all {
            let _ = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(64) as u8), state::block_pos(k).center());
        }
    }
    delete_thing(k);
}

/// A deployer part went away.
pub fn removed(c: &mut Create, k: &Key) {
    if let Some(d) = c.deployers.remove(k) {
        let at = state::block_pos(k).center();
        if let Some(h) = d.held {
            let _ = server::drop_item(&h, at);
        }
        for s in d.overflow {
            let _ = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(64) as u8), at);
        }
        delete_thing(k);
    }
}

// ---------------------------------------------------------------- players

fn take_from_player(player: &Player, item: &ItemStack) {
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, &item.id, item.count as u32);
    }
}

/// Right-click on a deployer (`DeployerBlock.onUse`): the player's item and the
/// deployer's swap hands. Sneaking with an empty hand switches between use and punch
/// (Create's mode setting).
pub fn use_deployer(c: &mut Create, player: &Player, k: Key, item: Option<ItemStack>) {
    let d = c.deployers.entry(k).or_default();
    if item.is_none() && player.sneaking {
        d.punch = !d.punch;
        let mode = if d.punch { "§cPunch" } else { "§aUse" };
        server::send_action_bar(player.id, &format!("§6Deployer mode: {mode}"));
        save_deployer(&k, d);
        return;
    }
    if item.is_none() && d.held.is_none() && d.overflow.is_empty() {
        return;
    }
    if let Some(it) = &item {
        take_from_player(player, it);
    }
    if let Some(h) = d.held.take() {
        let _ = player.give_stack(&h);
    }
    for s in std::mem::take(&mut d.overflow) {
        let _ = player.give_stack(&crate::assembly::stack(&s.id, s.count.min(64) as u8));
    }
    d.held = item;
    server::play_sound("minecraft:entity.item.pickup", player.location, 0.2, 1.0, Some(player.id));
    save_deployer(&k, d);
}

/// Right-click on a depot (`SharedDepotBlockMethods.onUse`): an empty hand takes what is
/// on it; an item goes on it when it is empty.
pub fn use_depot(c: &mut Create, player: &Player, k: Key, item: Option<ItemStack>) -> bool {
    let Some(d) = c.depots.get_mut(&k) else { return false };
    match item {
        None => {
            let mut all: Vec<Stack> = d.held.take().into_iter().collect();
            all.extend(std::mem::take(&mut d.outputs));
            if all.is_empty() {
                return false;
            }
            for s in all {
                let _ = player.give_stack(&crate::assembly::stack(&s.id, s.count.min(64) as u8));
            }
            server::play_sound("minecraft:entity.item.pickup", player.location, 0.2, 1.0, Some(player.id));
        }
        Some(it) => {
            if d.held.is_some() {
                return false;
            }
            take_from_player(player, &it);
            d.held = Some(Stack { id: crate::assembly::id_of(&it), count: it.count as u32 });
            server::play_sound("minecraft:entity.item_frame.add_item", state::block_pos(&k).center(), 0.5, 1.0, None);
        }
    }
    let d = c.depots[&k].clone();
    save_depot(&k, &d);
    show(c, &k);
    true
}

// ---------------------------------------------------------------- depots

/// Shows a depot's item as a still item entity resting on it, that nothing picks up.
pub fn refresh(c: &mut Create, k: &Key) {
    show(c, k);
}

fn show(c: &mut Create, k: &Key) {
    let Some(d) = c.depots.get_mut(k) else { return };
    if let Some(id) = d.shown.take() {
        server::remove_entity(id);
        SHOWN.with(|s| s.borrow_mut().remove(&id));
    }
    let top = state::block_pos(k).center().offset(0.0, 0.5, 0.0);
    // One left behind by a restart.
    for e in server::entities_near(top, 0.6) {
        if e.kind == "minecraft:item" && !is_shown(e.id) && server::entity_data(e.id).is_some_and(|x| x.contains("create_depot")) {
            server::remove_entity(e.id);
        }
    }
    let Some(d) = c.depots.get_mut(k) else { return };
    let Some(s) = &d.held else { return };
    if let Ok(id) = server::drop_item(&crate::assembly::stack(&s.id, 1), top) {
        let _ = server::merge_entity_data(id, "{NoGravity:1b,PickupDelay:32767s,Age:-32768s,Invulnerable:1b,Tags:[\"create_depot\"]}");
        server::set_velocity(id, Vec3::new(0.0, 0.0, 0.0));
        d.shown = Some(id);
        SHOWN.with(|s| s.borrow_mut().insert(id));
    }
}

/// Items dropped on a depot land on it (`DepotBehaviour`, through
/// `SharedDepotBlockMethods.onLanded`).
fn depot_items(c: &mut Create) {
    let keys: Vec<Key> = c.depots.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        if !crate::ejector::accepts(c, &k) {
            continue;
        }
        let d = &c.depots[&k];
        let shown = d.shown;
        // The shown item can vanish (a /kill); show it again.
        if d.held.is_some() && shown.map_or(true, |id| server::get_entity(id).is_none()) {
            if !world::in_play(&state::block_pos(&k).center()) {
                continue;
            }
            show(c, &k);
            continue;
        }
        let above = state::at(&k, k.1.add(0, 1, 0));
        let mut changed = false;
        for it in item_entities(above.center(), 1.0) {
            if Some(it.id) == shown || !inside(&it.at, &above, 0.0) || !on_ground(it.id) {
                continue;
            }
            let d = c.depots.get_mut(&k).unwrap();
            match &mut d.held {
                None => {
                    d.held = Some(Stack { id: it.item.clone(), count: it.count });
                    server::remove_entity(it.id);
                    changed = true;
                }
                Some(h) if h.id == it.item && h.count < 64 => {
                    let room = (64 - h.count).min(it.count);
                    h.count += room;
                    if room == it.count {
                        server::remove_entity(it.id);
                    } else {
                        let _ = server::set_item_entity(it.id, &crate::assembly::stack(&it.item, (it.count - room) as u8));
                    }
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            let d = c.depots[&k].clone();
            save_depot(&k, &d);
            show(c, &k);
        }
    }
}

/// A deploying recipe (or sand paper polishing) for an item, with what the deployer holds.
fn depot_recipe(item: &str, held: &ItemStack) -> Option<(&'static [Out], bool)> {
    if let Some(r) = crate::assembly::deploying(item, &held.id) {
        return Some((r, false));
    }
    if matches!(held.id.as_str(), "create:sand_paper" | "create:red_sand_paper") {
        if let Some(r) = data::POLISHING.iter().find(|r| r.inputs.contains(&item)) {
            return Some((r.results, false));
        }
    }
    data::DEPLOYING.iter().find(|r| r.1.contains(&item) && r.2.contains(&held.id.as_str())).map(|r| (r.3, r.4))
}

/// `BeltDeployerCallbacks.activate` on a depot.
fn deploy_on_depot(c: &mut Create, k: &Key, depot: Key) -> bool {
    let Some(held) = c.deployers[k].held.clone() else { return false };
    let Some(on) = c.depots.get(&depot).and_then(|d| d.held.clone()) else { return false };
    let Some((results, keep)) = depot_recipe(&on.id, &held) else { return false };
    process_depot(c, &depot, results);
    if !keep {
        use_up(c, k, 1);
    }
    let at = state::block_pos(&depot).center().offset(0.0, 0.5, 0.0);
    let _ = server::spawn_particle("minecraft:crit", at, 4, Vec3::new(0.2, 0.1, 0.2), 0.05, None);
    server::play_sound("minecraft:block.anvil.use", at, 0.25, 1.4, None);
    true
}

/// `BeltDeployerCallbacks.activate` on the item a belt holds under the deployer.
fn deploy_on_belt(c: &mut Create, k: &Key, seg: Key) -> bool {
    let Some(held) = c.deployers[k].held.clone() else { return false };
    let Some(on) = crate::belt::held_item(c, &seg) else { return false };
    let Some((results, keep)) = depot_recipe(&on, &held) else { return false };
    let mut made = Vec::new();
    for o in results {
        if o.chance >= 1.0 || c.random() < o.chance {
            made.push((o.item.to_string(), o.count as u32));
        }
    }
    crate::belt::process_held(c, &seg, made);
    if !keep {
        use_up(c, k, 1);
    }
    let at = state::block_pos(&seg).center().offset(0.0, 0.5, 0.0);
    let _ = server::spawn_particle("minecraft:crit", at, 4, Vec3::new(0.2, 0.1, 0.2), 0.05, None);
    server::play_sound("minecraft:block.anvil.use", at, 0.25, 1.4, None);
    true
}

/// Puts items on a depot (`DepotItemHandler`): only when it holds nothing or the same.
pub fn depot_insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let Some(d) = c.depots.get_mut(k) else { return count };
    let max = crate::inv::max_stack(id);
    let put = match &d.held {
        None => count.min(max),
        Some(h) if h.id == id => max.saturating_sub(h.count).min(count),
        Some(_) => 0,
    };
    if !simulate && put > 0 {
        match &mut d.held {
            Some(h) => h.count += put,
            None => d.held = Some(Stack { id: id.to_string(), count: put }),
        }
        let dd = d.clone();
        save_depot(k, &dd);
        show(c, k);
    }
    count - put
}

/// `DeployerItemHandler.insertItem`: into the deployer's hand, if empty or the same item.
pub fn deployer_insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let d = c.deployers.entry(*k).or_default();
    let max = crate::inv::max_stack(id);
    let put = match &d.held {
        None => count.min(max),
        Some(h) if h.id == id && plain(h) => max.saturating_sub(h.count as u32).min(count),
        Some(_) => 0,
    };
    if !simulate && put > 0 {
        match &mut d.held {
            Some(h) => h.count += put as u8,
            None => d.held = Some(crate::assembly::stack(id, put as u8)),
        }
        let dd = d.clone();
        save_deployer(k, &dd);
    }
    count - put
}

fn plain(s: &ItemStack) -> bool {
    s.name.is_none() && s.enchantments.is_empty() && s.components.is_none()
}

/// `DeployerItemHandler.extractItem`: what it could not hold first, then its hand.
pub fn deployer_extract(c: &mut Create, k: &Key, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    let d = c.deployers.get_mut(k)?;
    let taken = if let Some(i) = d.overflow.iter().position(|s| accept(&s.id)) {
        let n = d.overflow[i].count.min(max);
        let id = d.overflow[i].id.clone();
        if !simulate {
            d.overflow[i].count -= n;
            d.overflow.retain(|s| s.count > 0);
        }
        Stack { id, count: n }
    } else {
        // Tools with damage or names stay: the arm only moves plain items.
        let h = d.held.as_mut().filter(|h| accept(&h.id) && plain(h))?;
        let n = (h.count as u32).min(max);
        let id = h.id.clone();
        if !simulate {
            h.count -= n as u8;
            if h.count == 0 {
                d.held = None;
            }
        }
        Stack { id, count: n }
    };
    if !simulate {
        let dd = c.deployers[k].clone();
        save_deployer(k, &dd);
    }
    Some(taken)
}

/// Takes items off a depot: what processing made first, then the item on it.
pub fn depot_extract(c: &mut Create, k: &Key, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    let d = c.depots.get_mut(k)?;
    let taken = if let Some(i) = d.outputs.iter().position(|s| accept(&s.id)) {
        let n = d.outputs[i].count.min(max);
        let id = d.outputs[i].id.clone();
        if !simulate {
            d.outputs[i].count -= n;
            d.outputs.retain(|s| s.count > 0);
        }
        Stack { id, count: n }
    } else {
        let h = d.held.as_mut().filter(|h| accept(&h.id))?;
        let n = h.count.min(max);
        let id = h.id.clone();
        if !simulate {
            h.count -= n;
            if h.count == 0 {
                d.held = None;
            }
        }
        Stack { id, count: n }
    };
    if !simulate {
        let dd = c.depots[k].clone();
        save_depot(k, &dd);
        show(c, k);
    }
    Some(taken)
}

/// The item on a depot, if any.
pub fn depot_item(c: &Create, depot: &Key) -> Option<String> {
    c.depots.get(depot)?.held.as_ref().map(|s| s.id.clone())
}

/// Turns one of a depot's items into a recipe's results (rolled), as processing on a belt
/// or depot does (`TransportedResult.convertToAndLeaveHeld`).
pub fn process_depot(c: &mut Create, depot: &Key, results: &[Out]) {
    let Some(on) = c.depots.get(depot).and_then(|d| d.held.clone()) else { return };
    let mut made: Vec<Stack> = Vec::new();
    for o in results {
        if o.chance >= 1.0 || c.random() < o.chance {
            made.push(Stack { id: o.item.to_string(), count: o.count as u32 });
        }
    }
    let depot = *depot;
    let d = c.depots.get_mut(&depot).unwrap();
    // `TransportedResult.convertToAndLeaveHeld`: what is left stays; the rest goes out.
    if on.count > 1 {
        d.held.as_mut().unwrap().count -= 1;
        for m in made {
            add(&mut d.outputs, m);
        }
    } else {
        let mut it = made.into_iter();
        d.held = it.next();
        for m in it {
            add(&mut d.outputs, m);
        }
    }
    let dd = d.clone();
    save_depot(&depot, &dd);
    show(c, &depot);
}

fn add(v: &mut Vec<Stack>, s: Stack) {
    if let Some(x) = v.iter_mut().find(|x| x.id == s.id && x.count + s.count <= 64) {
        x.count += s.count;
    } else {
        v.push(s);
    }
}

// ---------------------------------------------------------------- the deployer's cycle

/// `getTimerSpeed`.
fn timer_speed(speed: f32) -> i32 {
    if speed == 0.0 { 0 } else { (speed.abs() * 2.0).clamp(8.0, 512.0) as i32 }
}

fn facing(c: &Create, k: &Key) -> Dir {
    match c.parts[k].part.orient {
        Orient::Facing(d) => d,
        _ => Dir::North,
    }
}

/// `DeployerBlockEntity.tick`.
pub fn tick(c: &mut Create, k: Key, speed: f32) {
    if speed == 0.0 {
        return;
    }
    let ts = timer_speed(speed);
    let d = c.deployers.entry(k).or_default();
    if d.timer > 0 {
        d.timer -= ts;
        return;
    }
    let f = facing(c, &k);
    let target = k.1.offset(f).offset(f);
    let tkey = (k.0, target);
    match c.deployers[&k].phase {
        Phase::Waiting => {
            let d = &c.deployers[&k];
            if !d.overflow.is_empty() {
                c.deployers.get_mut(&k).unwrap().timer = ts * 10;
                return;
            }
            let punch = d.punch;
            // Over a depot or belt, the deployer waits for an item it has a recipe for.
            if f == Dir::Down && crate::belt::is_belt(c, &tkey) {
                let ready = !punch && d.held.as_ref().is_some_and(|h| crate::belt::held_item(c, &tkey).is_some_and(|on| depot_recipe(&on, h).is_some()));
                if !ready {
                    c.deployers.get_mut(&k).unwrap().timer = ts * 10;
                    return;
                }
            } else if f == Dir::Down && c.depots.contains_key(&tkey) {
                let ready = !punch
                    && d.held.as_ref().is_some_and(|h| c.depots[&tkey].held.as_ref().is_some_and(|on| depot_recipe(&on.id, h).is_some()));
                if !ready {
                    c.deployers.get_mut(&k).unwrap().timer = ts * 10;
                    return;
                }
            } else if !punch && !should_activate(d.held.as_ref(), &state::at(&k, target)) {
                c.deployers.get_mut(&k).unwrap().timer = ts * 10;
                return;
            }
            // `startFistBump`: two punching deployers facing each other two to four blocks
            // apart meet in the middle instead of punching.
            if punch && !c.deployers[&k].bump {
                let partner = (2..5).map(|i| { let (x, y, z) = f.normal(); (k.0, k.1.add(x * i, y * i, z * i)) }).find(|p| c.parts.get(p).is_some_and(|e| e.part.kind == crate::kinetics::Kind::Deployer));
                if let Some(p) = partner {
                    if facing(c, &p) == f.opposite() && c.deployers.get(&p).is_some_and(|d| d.punch) && c.speed_at(&p) != 0.0 {
                        for q in [k, p] {
                            let d = c.deployers.entry(q).or_default();
                            d.bump = true;
                            d.phase = Phase::Expanding;
                            d.timer = 1000;
                        }
                        return;
                    }
                }
            }
            if world::powered(&k) {
                return;
            }
            let d = c.deployers.get_mut(&k).unwrap();
            d.phase = Phase::Expanding;
            d.timer = 1000;
            server::play_sound("minecraft:block.piston.extend", state::block_pos(&k).center(), 0.15, 1.6, None);
        }
        Phase::Expanding if c.deployers[&k].bump => {
            // `triggerFistBump`: the fists meet.
            c.deployers.get_mut(&k).unwrap().bump = false;
            server::play_sound("minecraft:entity.player.attack.knockback", state::block_pos(&k).center(), 0.4, 1.4, None);
            crate::advancements::note(&k, "fist_bump");
            let d = c.deployers.get_mut(&k).unwrap();
            d.phase = Phase::Retracting;
            d.timer = 1000;
        }
        Phase::Expanding => {
            if f == Dir::Down && crate::belt::is_belt(c, &tkey) {
                deploy_on_belt(c, &k, tkey);
            } else if f == Dir::Down && c.depots.contains_key(&tkey) {
                deploy_on_depot(c, &k, tkey);
            } else {
                activate(c, &k, f, target);
            }
            let d = c.deployers.get_mut(&k).unwrap();
            d.phase = Phase::Retracting;
            d.timer = 1000;
            let dd = d.clone();
            save_deployer(&k, &dd);
        }
        Phase::Retracting => {
            let d = c.deployers.get_mut(&k).unwrap();
            d.phase = Phase::Waiting;
            d.timer = 500;
        }
    }
}

/// `DeployerHandler.shouldActivate`: not when it would only place the block already there,
/// or pour the fluid already there.
fn should_activate(held: Option<&ItemStack>, target: &BlockPos) -> bool {
    let Some(h) = held else { return true };
    let s = server::get_block(*target);
    if let Some(b) = block_for(&h.id) {
        if world::id(&s) == b {
            return false;
        }
    }
    match h.id.as_str() {
        "minecraft:water_bucket" => !world::fluid(&s).is_some_and(|f| !f.lava),
        "minecraft:lava_bucket" => !world::fluid(&s).is_some_and(|f| f.lava),
        _ => true,
    }
}

// ---------------------------------------------------------------- using the held item

/// The block an item places, if it is a block item.
fn block_for(item: &str) -> Option<String> {
    let mapped = match item {
        "minecraft:redstone" => "minecraft:redstone_wire",
        "minecraft:string" => "minecraft:tripwire",
        "minecraft:wheat_seeds" => "minecraft:wheat",
        "minecraft:carrot" => "minecraft:carrots",
        "minecraft:potato" => "minecraft:potatoes",
        "minecraft:beetroot_seeds" => "minecraft:beetroots",
        "minecraft:melon_seeds" => "minecraft:melon_stem",
        "minecraft:pumpkin_seeds" => "minecraft:pumpkin_stem",
        "minecraft:torchflower_seeds" => "minecraft:torchflower_crop",
        "minecraft:pitcher_pod" => "minecraft:pitcher_crop",
        "minecraft:sweet_berries" => "minecraft:sweet_berry_bush",
        "minecraft:cocoa_beans" => "minecraft:cocoa",
        "minecraft:glow_berries" => "minecraft:cave_vines",
        _ => item,
    };
    if item.starts_with("create:") {
        // The port's own blocks: kinetic parts and plain blocks.
        return server::block_hardness(mapped).map(|_| mapped.to_string());
    }
    server::block_hardness(mapped).map(|_| mapped.to_string())
}

/// What a crop needs under it.
fn soil_ok(block: &str, below: &str) -> bool {
    let below = world::id(below);
    match block {
        "minecraft:wheat" | "minecraft:carrots" | "minecraft:potatoes" | "minecraft:beetroots" | "minecraft:melon_stem" | "minecraft:pumpkin_stem"
        | "minecraft:torchflower_crop" | "minecraft:pitcher_crop" => below == "minecraft:farmland",
        "minecraft:nether_wart" => below == "minecraft:soul_sand",
        _ if block.starts_with("homegrown:") && block.ends_with("_seeds") => below == "minecraft:farmland",
        _ => true,
    }
}

fn replaceable(s: &str) -> bool {
    let id = world::id(s);
    world::is_air(s)
        || world::fluid(s).is_some_and(|_| !s.contains("waterlogged=true"))
        || matches!(id, "minecraft:short_grass" | "minecraft:tall_grass" | "minecraft:fern" | "minecraft:large_fern" | "minecraft:dead_bush" | "minecraft:vine" | "minecraft:snow" | "minecraft:seagrass" | "minecraft:fire")
}

/// Uses up some of the held item: tools lose durability, other things their count.
fn use_up(c: &mut Create, k: &Key, n: u32) {
    let Some(d) = c.deployers.get_mut(k) else { return };
    let Some(h) = d.held.as_mut() else { return };
    if let Some(max) = durability(&h.id) {
        h.damage += n;
        if h.damage >= max {
            d.held = None;
            server::play_sound("minecraft:entity.item.break", state::block_pos(k).center(), 0.8, 1.0, None);
        }
        return;
    }
    if (h.count as u32) <= n {
        d.held = None;
    } else {
        h.count -= n as u8;
    }
}

/// Durability of the damageable items a deployer is likely to hold.
fn durability(item: &str) -> Option<u32> {
    let id = item.trim_start_matches("minecraft:");
    let tier = |t: &str| id.starts_with(t);
    if matches!(item, "create:sand_paper" | "create:red_sand_paper") {
        return Some(8);
    }
    let tool = ["_sword", "_pickaxe", "_axe", "_shovel", "_hoe"].iter().any(|s| id.ends_with(s));
    if tool {
        return Some(if tier("wooden") {
            59
        } else if tier("stone") {
            131
        } else if tier("copper") {
            190
        } else if tier("iron") {
            250
        } else if tier("golden") {
            32
        } else if tier("diamond") {
            1561
        } else {
            2031
        });
    }
    match id {
        "shears" => Some(238),
        "flint_and_steel" => Some(64),
        "fishing_rod" => Some(64),
        _ => None,
    }
}

/// `DeployerHandler.activateInner`.
fn activate(c: &mut Create, k: &Key, f: Dir, target: Pos) {
    let tpos = state::at(k, target);
    if !claims::machine(state::block_pos(k), tpos) {
        return;
    }
    let punch = c.deployers[k].punch;
    let held = c.deployers[k].held.clone();

    // Entities in the target block first.
    let mobs: Vec<Entity> = server::entities_near(tpos.center(), 1.5)
        .into_iter()
        .filter(|e| e.kind != "minecraft:item" && inside(&e.location.offset(0.0, 0.1, 0.0), &tpos, 0.0))
        .filter(|e| c.depots.values().all(|d| d.shown != Some(e.id)))
        .collect();
    if !mobs.is_empty() {
        let e = &mobs[(c.random() * mobs.len() as f32) as usize % mobs.len()];
        if punch {
            let dmg = attack_damage(held.as_ref().map(|h| h.id.as_str()).unwrap_or(""));
            server::damage(e.id, dmg, None);
            if held.as_ref().is_some_and(|h| durability(&h.id).is_some()) {
                let sword = held.as_ref().is_some_and(|h| h.id.ends_with("_sword"));
                use_up(c, k, if sword { 1 } else { 2 });
            }
            return;
        }
        if held.as_ref().is_some_and(|h| h.id == "minecraft:shears") && shear(c, e) {
            use_up(c, k, 1);
            return;
        }
    }

    let s = server::get_block(tpos);
    if punch {
        mine(c, k, target, &s);
        return;
    }
    let Some(h) = held else { return };
    let id = world::id(&s).to_string();

    // Item application on the block (andesite alloy on a stripped log...).
    if let Some(result) = recipes::item_application(&id, &h.id) {
        if server::set_block(tpos, result).is_ok() {
            use_up(c, k, 1);
            server::play_sound("minecraft:block.wood.place", tpos.center(), 1.0, 1.0, None);
        }
        return;
    }
    // Tools used on blocks: an axe strips, a hoe tills, a shovel makes a path.
    if let Some(new) = tool_use(&h.id, &s) {
        if server::set_block(tpos, &new).is_ok() {
            use_up(c, k, 1);
            let sound = if h.id.ends_with("_axe") { "minecraft:item.axe.strip" } else if h.id.ends_with("_hoe") { "minecraft:item.hoe.till" } else { "minecraft:item.shovel.flatten" };
            server::play_sound(sound, tpos.center(), 1.0, 1.0, None);
        }
        return;
    }
    // Bone meal grows crops.
    if h.id == "minecraft:bone_meal" {
        if let Some(grown) = bone_meal(c, &s) {
            if server::set_block(tpos, &grown).is_ok() {
                use_up(c, k, 1);
                let _ = server::spawn_particle("minecraft:happy_villager", tpos.center(), 8, Vec3::new(0.3, 0.3, 0.3), 0.0, None);
            }
        }
        return;
    }
    // Buckets.
    match h.id.as_str() {
        "minecraft:bucket" => {
            if let Some(fl) = world::fluid(&s).filter(|fl| fl.amount == 8 && !fl.falling && !s.contains("waterlogged")) {
                if server::set_block(tpos, "minecraft:air").is_ok() {
                    let full = if fl.lava { "minecraft:lava_bucket" } else { "minecraft:water_bucket" };
                    swap_held(c, k, full);
                    server::play_sound(if fl.lava { "minecraft:item.bucket.fill_lava" } else { "minecraft:item.bucket.fill" }, tpos.center(), 1.0, 1.0, None);
                }
            }
            return;
        }
        "minecraft:water_bucket" | "minecraft:lava_bucket" => {
            let lava = h.id == "minecraft:lava_bucket";
            let at = if replaceable(&s) { tpos } else { state::at(k, k.1.offset(f)) };
            if replaceable(&server::get_block(at)) && server::set_block(at, if lava { "minecraft:lava" } else { "minecraft:water" }).is_ok() {
                swap_held(c, k, "minecraft:bucket");
                server::play_sound(if lava { "minecraft:item.bucket.empty_lava" } else { "minecraft:item.bucket.empty" }, at.center(), 1.0, 1.0, None);
            }
            return;
        }
        _ => {}
    }
    // Placing a block: in the target if it can be replaced, else against it, in the gap.
    if let Some(block) = block_for(&h.id) {
        let at = if replaceable(&s) { tpos } else { state::at(k, k.1.offset(f)) };
        let here = server::get_block(at);
        let below = server::get_block(state::at(k, state::key(&at).1.add(0, -1, 0)));
        if replaceable(&here) && soil_ok(&block, &below) && server::set_block(at, &block).is_ok() {
            use_up(c, k, 1);
            server::play_sound("minecraft:block.stone.place", at.center(), 1.0, 0.8, None);
        }
    }
}

/// Whether an item sets a block down (and so a moving deployer places it as it goes).
pub fn block_item(item: &str) -> bool {
    block_for(item).is_some() || item.ends_with("rail")
}

/// A deployer on a moving structure using its held item on the block ahead, as a standing
/// one would: what it holds afterwards. Punching breaks the block outright (it passes each
/// place once). What it picks up and cannot hold drops where it is.
pub fn activate_moving(c: &mut Create, here: BlockPos, f: Dir, ahead: BlockPos, held: Option<ItemStack>, punch: bool) -> Option<ItemStack> {
    let k = state::key(&here);
    let before = c.deployers.insert(k, Deployer { held, punch, ..Default::default() });
    let target = state::key(&ahead).1;
    // A punch hits what stands there, or digs; digging goes on until the block is broken.
    activate(c, &k, f, target);
    for _ in 0..64 {
        if !punch || c.deployers[&k].breaking.is_none() {
            break;
        }
        let s = server::get_block(ahead);
        mine(c, &k, target, &s);
    }
    let d = c.deployers.remove(&k).unwrap_or_default();
    if let Some(b) = before {
        c.deployers.insert(k, b);
    }
    for s in d.overflow {
        let _ = server::drop_item(&crate::assembly::stack(&s.id, s.count.min(64) as u8), here.center());
    }
    d.held
}

fn swap_held(c: &mut Create, k: &Key, item: &str) {
    if let Some(d) = c.deployers.get_mut(k) {
        let rest = d.held.as_ref().map(|h| h.count).unwrap_or(1);
        if rest > 1 {
            d.held.as_mut().unwrap().count -= 1;
            d.overflow.push(Stack { id: item.to_string(), count: 1 });
        } else {
            d.held = Some(crate::assembly::stack(item, 1));
        }
    }
}

/// Shears on a sheep: wool, and the sheep is shorn.
fn shear(c: &mut Create, e: &Entity) -> bool {
    if e.kind != "minecraft:sheep" {
        return false;
    }
    let data = server::entity_data(e.id).unwrap_or_default();
    if data.contains("Sheared:1b") {
        return false;
    }
    let color = data.split("Color:").nth(1).and_then(|r| r.split(|ch: char| !ch.is_ascii_digit()).next()).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    const COLORS: [&str; 16] = ["white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black"];
    let n = 1 + (c.random() * 3.0) as u8;
    let _ = server::merge_entity_data(e.id, "{Sheared:1b}");
    let _ = server::drop_item(&ItemStack::new(&format!("minecraft:{}_wool", COLORS[color.min(15)]), n), e.location.offset(0.0, 1.0, 0.0));
    server::play_sound("minecraft:entity.sheep.shear", e.location, 1.0, 1.0, None);
    true
}

/// Attack damage of what a deployer holds (vanilla's attack damage, fist 1).
fn attack_damage(item: &str) -> f32 {
    let id = item.trim_start_matches("minecraft:");
    let tier = |t: &str| id.starts_with(t);
    let base = if tier("wooden") || tier("golden") {
        0.0
    } else if tier("stone") || tier("copper") {
        1.0
    } else if tier("iron") {
        2.0
    } else if tier("diamond") {
        3.0
    } else if tier("netherite") {
        4.0
    } else {
        0.0
    };
    if id.ends_with("_sword") {
        4.0 + base
    } else if id.ends_with("_axe") {
        match id {
            "wooden_axe" | "golden_axe" => 7.0,
            "stone_axe" | "copper_axe" | "iron_axe" | "diamond_axe" => 9.0,
            _ => 10.0,
        }
    } else if id.ends_with("_pickaxe") {
        2.0 + base
    } else if id.ends_with("_shovel") {
        2.5 + base
    } else if id == "trident" {
        9.0
    } else if id == "mace" {
        6.0
    } else {
        1.0
    }
}

/// What using a tool on a block makes it: an axe strips logs, a hoe tills, a shovel flattens.
fn tool_use(item: &str, s: &str) -> Option<String> {
    let id = world::id(s);
    let rest = &s[id.len()..];
    let name = id.strip_prefix("minecraft:")?;
    if item.ends_with("_axe") {
        let stripped = ["_log", "_wood", "_stem", "_hyphae"].iter().any(|t| name.ends_with(t)) && !name.starts_with("stripped_");
        if stripped || name == "bamboo_block" {
            return Some(format!("minecraft:stripped_{name}{rest}"));
        }
        return None;
    }
    if item.ends_with("_hoe") && matches!(name, "dirt" | "grass_block" | "dirt_path") {
        return Some("minecraft:farmland".into());
    }
    if item.ends_with("_shovel") && matches!(name, "grass_block" | "dirt" | "podzol" | "mycelium" | "coarse_dirt" | "rooted_dirt") {
        return Some("minecraft:dirt_path".into());
    }
    None
}

/// Bone meal on a crop: 2 to 5 stages (`CropBlock.getBonemealAgeIncrease`).
fn bone_meal(c: &mut Create, s: &str) -> Option<String> {
    let id = world::id(s);
    let max = match id {
        "minecraft:wheat" | "minecraft:carrots" | "minecraft:potatoes" | "minecraft:melon_stem" | "minecraft:pumpkin_stem" => 7,
        "minecraft:beetroots" | "minecraft:sweet_berry_bush" | "minecraft:nether_wart" => 3,
        "minecraft:torchflower_crop" => 1,
        _ => return None,
    };
    let age: u32 = world::prop(s, "age")?.parse().ok()?;
    if age >= max {
        return None;
    }
    let grow = if max == 7 { 2 + (c.random() * 4.0) as u32 } else { 1 };
    Some(s.replacen(&format!("age={age}"), &format!("age={}", (age + grow).min(max)), 1))
}

// ---------------------------------------------------------------- punching blocks

fn in_tag(tag: &[&str], id: &str) -> bool {
    tag.binary_search(&id).is_ok()
}

/// How fast a held tool digs a block, and whether it can harvest it
/// (`BlockState.getDestroyProgress` with the tool's speed and tier).
fn dig(item: &str, block: &str) -> (f32, bool) {
    let id = item.trim_start_matches("minecraft:");
    let fits = (id.ends_with("_pickaxe") && in_tag(data::MINEABLE_PICKAXE, block))
        || (id.ends_with("_axe") && in_tag(data::MINEABLE_AXE, block))
        || (id.ends_with("_shovel") && in_tag(data::MINEABLE_SHOVEL, block))
        || (id.ends_with("_hoe") && in_tag(data::MINEABLE_HOE, block));
    let tier = if id.starts_with("wooden") || id.starts_with("golden") {
        0
    } else if id.starts_with("stone") || id.starts_with("copper") {
        1
    } else if id.starts_with("iron") {
        2
    } else if id.starts_with("diamond") {
        3
    } else if id.starts_with("netherite") {
        4
    } else {
        -1
    };
    let speed = if fits {
        match tier {
            0 if id.starts_with("golden") => 12.0,
            0 => 2.0,
            1 if id.starts_with("copper") => 5.0,
            1 => 4.0,
            2 => 6.0,
            3 => 8.0,
            _ => 9.0,
        }
    } else if id == "shears" && (block.ends_with("_leaves") || block == "minecraft:cobweb" || block.ends_with("_wool")) {
        if block == "minecraft:cobweb" { 15.0 } else { 5.0 }
    } else {
        1.0
    };
    let needs = if in_tag(data::NEEDS_DIAMOND, block) {
        3
    } else if in_tag(data::NEEDS_IRON, block) {
        2
    } else if in_tag(data::NEEDS_STONE, block) {
        1
    } else {
        0
    };
    // Blocks a pickaxe digs need one to drop anything (`requiresCorrectToolForDrops`).
    let requires = in_tag(data::MINEABLE_PICKAXE, block) || block == "minecraft:cobweb";
    let harvest = !requires || (fits && tier >= needs) || (block == "minecraft:cobweb" && id == "shears");
    (speed, harvest)
}

fn mine(c: &mut Create, k: &Key, target: Pos, s: &str) {
    let tpos = state::at(k, target);
    let held = c.deployers[k].held.clone();
    if world::is_air(s) || world::fluid(s).is_some_and(|_| !s.contains("waterlogged")) {
        c.deployers.get_mut(k).unwrap().breaking = None;
        return;
    }
    // A fist puts out fire, and does nothing else (`BlockHelper.extinguishFire`).
    if world::id(s) == "minecraft:fire" {
        let _ = server::set_block(tpos, "minecraft:air");
        return;
    }
    let Some(h) = held else { return };
    let hardness = server::block_hardness(s).unwrap_or(-1.0);
    if hardness < 0.0 {
        return;
    }
    let (speed, harvest) = dig(&h.id, world::id(s));
    let per = if hardness == 0.0 { 1.0 } else { speed / hardness / if harvest { 30.0 } else { 100.0 } };
    let d = c.deployers.get_mut(k).unwrap();
    let before = match d.breaking {
        Some((p, v)) if p == target => v,
        _ => 0.0,
    };
    let progress = per * 16.0 + before;
    server::play_sound(crate::machines::hit_sound(s), tpos.center(), 0.25, 1.0, None);
    if progress >= 1.0 {
        d.breaking = None;
        server::break_block(tpos, harvest);
        if durability(&h.id).is_some() && hardness > 0.0 {
            let n = if h.id.ends_with("_sword") { 2 } else { 1 };
            use_up(c, k, n);
        }
        return;
    }
    d.breaking = Some((target, progress));
    let _ = server::show_cracks(tpos, Some(progress as f32));
}

// ---------------------------------------------------------------- every tick

pub fn tick_all(c: &mut Create) {
    if c.tick % 4 == 0 {
        depot_items(c);
    }
}

/// What goggles show on a deployer or depot.
pub fn describe_deployer(d: &Deployer) -> String {
    let mode = if d.punch { "§cPunch" } else { "§aUse" };
    let held = d.held.as_ref().map(|h| format!("{} x{}", h.id, h.count)).unwrap_or_else(|| "nothing".into());
    format!(" §7| mode {mode} §7| holds §f{held}")
}

pub fn describe_depot(d: &Depot) -> String {
    let mut parts: Vec<String> = d.held.iter().chain(d.outputs.iter()).map(|s| format!("{} x{}", s.id, s.count)).collect();
    if parts.is_empty() {
        parts.push("empty".into());
    }
    format!("§6Depot§7: §f{}", parts.join(", "))
}

thread_local! {
    /// Item entities that only show what is on a depot: machines leave them alone.
    static SHOWN: std::cell::RefCell<std::collections::HashSet<i32>> = Default::default();
}

/// Removes items shown by belts, depots and arms that stand in a chunk but are no longer shown.
pub fn clear_stale_shown(chunk: &ChunkPos) {
    let (x0, z0) = (chunk.x * 16, chunk.z * 16);
    let center = Location { dimension: chunk.dimension, x: x0 as f64 + 8.0, y: 128.0, z: z0 as f64 + 8.0, yaw: 0.0, pitch: 0.0 };
    for e in server::entities_near(center, 200.0) {
        let (ex, ez) = (e.location.x.floor() as i32, e.location.z.floor() as i32);
        if e.kind != "minecraft:item" || ex >> 4 != chunk.x || ez >> 4 != chunk.z || is_shown(e.id) {
            continue;
        }
        if server::entity_data(e.id).is_some_and(|d| d.contains("create_depot") || d.contains("create_belt") || d.contains("create_arm")) {
            server::remove_entity(e.id);
        }
    }
}

pub fn is_shown(id: i32) -> bool {
    SHOWN.with(|s| s.borrow().contains(&id))
}

/// Marks an item entity as only showing something (a belt's items), or not.
pub fn set_shown(id: i32, shown: bool) {
    SHOWN.with(|s| {
        if shown {
            s.borrow_mut().insert(id);
        } else {
            s.borrow_mut().remove(&id);
        }
    });
}

/// Whether a deployer facing down over a belt would work on `item` there
/// (`BeltDeployerCallbacks.onItemReceived`).
pub fn wants_on_belt(c: &Create, k: &Key, item: &str) -> bool {
    c.deployers.get(k).is_some_and(|d| !d.punch && d.held.as_ref().is_some_and(|h| depot_recipe(item, h).is_some()))
}

// ---------------------------------------------------------------- funnels and chutes

/// Items put into a deployer by a funnel, chute or arm (`DeployerItemHandler.insertItem`):
/// they go into its hand, which takes one kind of item, up to a stack. What does not fit.
pub fn hand_insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let d = c.deployers.entry(*k).or_default();
    if !d.overflow.is_empty() {
        return count;
    }
    let max = crate::inv::max_stack(id);
    let have = match &d.held {
        None => 0,
        Some(h) if crate::assembly::id_of(h) == id && h.name.is_none() && h.enchantments.is_empty() && h.damage == 0 => h.count as u32,
        Some(_) => return count,
    };
    let put = max.saturating_sub(have).min(count);
    if put > 0 && !simulate {
        d.held = Some(crate::assembly::stack(id, (have + put) as u8));
        let d = d.clone();
        save_deployer(k, &d);
    }
    count - put
}

/// What a funnel or chute takes out of a deployer (`DeployerItemHandler.extractItem`): what
/// it picked up and cannot hold. Create also gives up a held item that its filter says
/// it is not meant to hold. This port takes only the overflow: a held item stays.
pub fn hand_extract(c: &mut Create, k: &Key, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    let d = c.deployers.get_mut(k)?;
    let i = d.overflow.iter().position(|s| accept(&s.id))?;
    let n = d.overflow[i].count.min(max);
    let id = d.overflow[i].id.clone();
    if !simulate {
        d.overflow[i].count -= n;
        d.overflow.retain(|s| s.count > 0);
        let d = d.clone();
        save_deployer(k, &d);
    }
    Some(Stack { id, count: n })
}
