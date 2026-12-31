//! Chain conveyors and frogports (`ChainConveyorBlockEntity`, `FrogportBlockEntity`).
//!
//! Chains join chain conveyors up to 32 blocks apart, four chains to a conveyor; a chain
//! costs one chain item per 2.5 blocks. Conveyors on one set of chains turn together.
//! Packages ride the chains at the conveyors' speed (RPM / 360 blocks a tick), and at
//! each conveyor take the way toward a frogport whose address they match; one with
//! nowhere to go keeps going round. A frogport serves the nearest chain conveyor within
//! three blocks: it catches the packages addressed to it (into the container under it,
//! or keeps them for a funnel to take) and sends the packages put into it onto the chain.

use std::collections::{HashMap, HashSet, VecDeque};

use flint_plugin::prelude::*;

use crate::kinetics::{Kind, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

pub const FROGPORT: &str = "create:package_frogport";
/// How near a station a postbox must be to serve its trains.
const POST_RANGE: i32 = 4;

/// Postboxes (`PostboxBlockEntity`), one for each dye colour: package ports for trains.
pub fn is_postbox(id: &str) -> bool {
    id.starts_with("create:") && id.ends_with("_postbox")
}

fn is_port(id: &str) -> bool {
    id == FROGPORT || is_postbox(id)
}
/// `maxChainConveyorLength` and `maxChainConveyorConnections`.
const MAX_LENGTH: f64 = 32.0;
const MAX_CHAINS: usize = 4;
const FROG_RANGE: i32 = 3;

#[derive(Clone, Debug, Default)]
pub struct Conveyor {
    pub links: Vec<Pos>,
    /// Which set of joined conveyors it belongs to.
    pub group: Option<u32>,
}

/// A package riding a chain from one conveyor to the next.
#[derive(Clone, Debug)]
pub struct Ride {
    pub dim: u8,
    pub from: Pos,
    pub to: Pos,
    pub along: f64,
    pub package: u32,
    pub display: Option<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct Frogport {
    pub address: String,
    /// Packages put in, waiting to go onto the chain.
    pub outgoing: Vec<u32>,
    /// Packages caught with nowhere under the frogport to put them.
    pub received: Vec<u32>,
    pub cooldown: u32,
}

/// `ChainConveyorBlockEntity.getChainCost`
pub fn chain_cost(a: Pos, b: Pos) -> u32 {
    (length(a, b) / 2.5).round().max(1.0) as u32
}

fn length(a: Pos, b: Pos) -> f64 {
    (((a.x - b.x).pow(2) + (a.y - b.y).pow(2) + (a.z - b.z).pow(2)) as f64).sqrt()
}

fn save_conveyor(c: &Create, k: &Key) {
    let Some(cv) = c.conveyors.get(k) else { return };
    let links: Vec<String> = cv.links.iter().map(|p| format!("{},{},{}", p.x, p.y, p.z)).collect();
    // Conveyors are kinetic parts, saved in `parts`; their chains go in `things`.
    save_thing(k, "conveyor", links.join(";"));
}

pub fn load_conveyor(c: &mut Create, k: Key, data: &str) {
    let links = data
        .split(';')
        .filter_map(|t| {
            let n: Vec<i32> = t.split(',').filter_map(|v| v.parse().ok()).collect();
            (n.len() == 3).then(|| Pos::new(n[0], n[1], n[2]))
        })
        .collect();
    c.conveyors.insert(k, Conveyor { links, group: None });
    regroup(c);
}

/// Gives each set of joined conveyors its own group number.
fn regroup(c: &mut Create) {
    let keys: Vec<Key> = c.conveyors.keys().copied().collect();
    let mut seen: HashSet<Key> = HashSet::new();
    let mut next = 1u32;
    for start in keys {
        if seen.contains(&start) {
            continue;
        }
        let mut queue = VecDeque::from([start]);
        seen.insert(start);
        let mut members = vec![start];
        while let Some(k) = queue.pop_front() {
            for p in c.conveyors.get(&k).map(|cv| cv.links.clone()).unwrap_or_default() {
                let n = (k.0, p);
                if c.conveyors.contains_key(&n) && seen.insert(n) {
                    members.push(n);
                    queue.push_back(n);
                }
            }
        }
        let g = if members.len() > 1 { Some(next) } else { None };
        next += 1;
        for m in members {
            if let Some(cv) = c.conveyors.get_mut(&m) {
                cv.group = g;
            }
        }
    }
}

/// Joins two conveyors with a chain: an error to show, if it can't be done.
pub fn connect(c: &mut Create, a: Key, b: Key) -> Result<u32, &'static str> {
    if a == b || a.0 != b.0 {
        return Err("select a different chain conveyor");
    }
    for k in [a, b] {
        if !c.parts.get(&k).is_some_and(|e| e.part.kind == Kind::ChainConveyor) {
            return Err("both ends must be chain conveyors");
        }
    }
    if length(a.1, b.1) > MAX_LENGTH {
        return Err("too far apart (max 32 blocks)");
    }
    let la = c.conveyors.entry(a).or_default().links.clone();
    let lb = c.conveyors.entry(b).or_default().links.clone();
    if la.contains(&b.1) {
        return Err("already connected");
    }
    if la.len() >= MAX_CHAINS || lb.len() >= MAX_CHAINS {
        return Err("a chain conveyor can only hold 4 chains");
    }
    c.conveyors.get_mut(&a).unwrap().links.push(b.1);
    c.conveyors.get_mut(&b).unwrap().links.push(a.1);
    regroup(c);
    save_conveyor(c, &a);
    save_conveyor(c, &b);
    c.dirty.insert(a);
    c.dirty.insert(b);
    Ok(chain_cost(a.1, b.1))
}

/// Using chains on a conveyor: the first marks it, the second joins the two (and takes the
/// chains). Sneaking takes its chains off, giving them back.
pub fn use_chain(c: &mut Create, player: &Player, k: Key) -> bool {
    if !c.parts.get(&k).is_some_and(|e| e.part.kind == Kind::ChainConveyor) {
        return false;
    }
    if player.sneaking {
        let refund = disconnect_all(c, k);
        if refund > 0 && player.game_mode != GameMode::Creative {
            let _ = server::give_item(player.id, &ItemStack::new("minecraft:chain", refund as u8));
        }
        player.send_action_bar("§6Chain Conveyor§7: chains disconnected");
        return true;
    }
    match c.chain_first.remove(&player.id) {
        Some(first) if first != k => {
            let cost = chain_cost(first.1, k.1);
            if player.game_mode != GameMode::Creative {
                let have: u32 = server::inventory(player.id).iter().flatten().filter(|s| s.id == "minecraft:chain").map(|s| s.count as u32).sum();
                if have < cost {
                    player.send_action_bar(&format!("§6Chain Conveyor§7: §cneeds {cost} chains"));
                    return true;
                }
            }
            match connect(c, first, k) {
                Ok(cost) => {
                    if player.game_mode != GameMode::Creative {
                        server::take_item(player.id, "minecraft:chain", cost);
                    }
                    server::play_sound("minecraft:block.chain.place", state::block_pos(&k).center(), 1.0, 1.0, None);
                    player.send_action_bar(&format!("§6Chain Conveyor§7: connected ({cost} chains)"));
                }
                Err(e) => player.send_action_bar(&format!("§6Chain Conveyor§7: §c{e}")),
            }
        }
        _ => {
            c.chain_first.insert(player.id, k);
            player.send_action_bar("§6Chain Conveyor§7: click another chain conveyor to connect");
        }
    }
    true
}

/// Takes every chain off a conveyor: how many chain items they cost.
fn disconnect_all(c: &mut Create, k: Key) -> u32 {
    let links = c.conveyors.get(&k).map(|cv| cv.links.clone()).unwrap_or_default();
    let mut refund = 0;
    for p in links {
        let other = (k.0, p);
        refund += chain_cost(k.1, p);
        if let Some(cv) = c.conveyors.get_mut(&other) {
            cv.links.retain(|q| *q != k.1);
        }
        save_conveyor(c, &other);
        c.dirty.insert(other);
    }
    if let Some(cv) = c.conveyors.get_mut(&k) {
        cv.links.clear();
    }
    save_conveyor(c, &k);
    c.dirty.insert(k);
    // Packages riding those chains drop.
    let drop: Vec<Ride> = c.rides.iter().filter(|r| r.dim == k.0 && (r.from == k.1 || r.to == k.1)).cloned().collect();
    c.rides.retain(|r| !(r.dim == k.0 && (r.from == k.1 || r.to == k.1)));
    for r in drop {
        if let Some(d) = r.display {
            server::remove_entity(d);
        }
        let _ = server::drop_item(&crate::packages::stack(r.package), state::block_pos(&(r.dim, r.from)).center());
    }
    regroup(c);
    refund
}

/// A conveyor or frogport went.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    if world::id(old) == "create:chain_conveyor" && world::id(new) != "create:chain_conveyor" && c.conveyors.contains_key(&k) {
        let refund = disconnect_all(c, k);
        c.conveyors.remove(&k);
        delete_thing(&k);
        if refund > 0 {
            let _ = server::drop_item(&ItemStack::new("minecraft:chain", refund.min(64) as u8), pos.center());
        }
    }
    let (was, is) = (is_port(world::id(old)), is_port(world::id(new)));
    if is && !was {
        c.frogports.entry(k).or_default();
        save_frog(c, &k);
    } else if was && !is {
        if let Some(f) = c.frogports.remove(&k) {
            for n in f.outgoing.into_iter().chain(f.received) {
                let _ = server::drop_item(&crate::packages::stack(n), pos.center());
            }
        }
        delete_thing(&k);
    }
}

fn save_frog(c: &Create, k: &Key) {
    let Some(f) = c.frogports.get(k) else { return };
    let j = |v: &Vec<u32>| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
    save_thing(k, "frogport", format!("{}|{}|{}", f.address.replace('|', ""), j(&f.outgoing), j(&f.received)));
}

pub fn load_frog(c: &mut Create, k: Key, data: &str) {
    let f: Vec<&str> = data.splitn(3, '|').collect();
    let nums = |s: Option<&&str>| s.map(|s| s.split(',').filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
    c.frogports.insert(k, Frogport { address: f.first().unwrap_or(&"").to_string(), outgoing: nums(f.get(1)), received: nums(f.get(2)), cooldown: 0 });
}

pub fn set_address(c: &mut Create, k: &Key, address: &str) -> bool {
    let Some(f) = c.frogports.get_mut(k) else { return false };
    f.address = address.to_string();
    save_frog(c, k);
    true
}

/// A frogport's address: a sign on it, else the one an operator gave it.
fn frog_address(c: &Create, k: &Key) -> String {
    for d in crate::kinetics::Dir::ALL {
        let p = state::block_pos(&(k.0, k.1.offset(d)));
        if !world::id(&server::get_block(p)).ends_with("_sign") {
            continue;
        }
        if let Some(t) = server::block_data(p).map(|d| crate::packages::sign_text(&d)).filter(|t| !t.trim().is_empty()) {
            return t.trim().to_string();
        }
    }
    c.frogports.get(k).map(|f| f.address.clone()).unwrap_or_default()
}

/// The chain conveyor a frogport serves: the nearest within three blocks.
fn conveyor_of(c: &Create, frog: &Key) -> Option<Key> {
    c.conveyors
        .keys()
        .filter(|k| k.0 == frog.0)
        .filter(|k| (k.1.x - frog.1.x).abs() <= FROG_RANGE && (k.1.y - frog.1.y).abs() <= FROG_RANGE && (k.1.z - frog.1.z).abs() <= FROG_RANGE)
        .min_by_key(|k| (k.1.x - frog.1.x).pow(2) + (k.1.y - frog.1.y).pow(2) + (k.1.z - frog.1.z).pow(2))
        .copied()
}

fn near(a: &Key, b: &Key, r: i32) -> bool {
    a.0 == b.0 && (a.1.x - b.1.x).abs() <= r && (a.1.y - b.1.y).abs() <= r && (a.1.z - b.1.z).abs() <= r
}

fn postboxes_at(c: &Create, station: &Key) -> Vec<Key> {
    c.frogports.keys().filter(|k| near(k, station, POST_RANGE) && is_postbox(world::id(&server::get_block(state::block_pos(k))))).copied().collect()
}

/// A train stopped at a station (`ScheduleRuntime` with postboxes): it drops the packages
/// it carries that a postbox there is addressed for, and takes on what the postboxes there
/// are sending.
pub fn train_stop(c: &mut Create, train: i32, station: Key) {
    let boxes = postboxes_at(c, &station);
    if boxes.is_empty() {
        return;
    }
    let cargo = c.cargo.remove(&train).unwrap_or_default();
    let mut keep = Vec::new();
    for n in cargo {
        let address = crate::packages::get(n).map(|p| p.address).unwrap_or_default();
        match boxes.iter().find(|b| {
            let a = frog_address(c, b);
            !a.is_empty() && crate::packages::match_address(&address, &a)
        }) {
            Some(b) => catch(c, *b, n),
            None => keep.push(n),
        }
    }
    for b in &boxes {
        if let Some(f) = c.frogports.get_mut(b) {
            if !f.outgoing.is_empty() {
                keep.append(&mut f.outgoing);
                save_frog(c, b);
            }
        }
    }
    if !keep.is_empty() {
        c.cargo.insert(train, keep);
    }
}

/// A train taken apart drops the packages it carried.
pub fn train_gone(c: &mut Create, train: i32, at: BlockPos) {
    for n in c.cargo.remove(&train).unwrap_or_default() {
        let _ = server::drop_item(&crate::packages::stack(n), at.center());
    }
}

/// The frogports at a conveyor whose address a package matches.
fn catcher(c: &Create, at: Key, address: &str) -> Option<Key> {
    let frogs: Vec<Key> = c.frogports.keys().copied().collect();
    frogs.into_iter().find(|f| conveyor_of(c, f) == Some(at) && world::id(&server::get_block(state::block_pos(f))) == FROGPORT && {
        let a = frog_address(c, f);
        !a.is_empty() && crate::packages::match_address(address, &a)
    })
}

/// The next conveyor toward one with a frogport for `address` (`ChainConveyorRoutingTable`),
/// or, with nowhere to go, the next chain round.
fn next_hop(c: &Create, at: Key, address: &str, came_from: Option<Pos>) -> Option<Pos> {
    let mut prev: HashMap<Pos, Pos> = HashMap::new();
    let mut queue = VecDeque::from([at.1]);
    let mut seen = HashSet::from([at.1]);
    while let Some(p) = queue.pop_front() {
        if p != at.1 && catcher(c, (at.0, p), address).is_some() {
            let mut step = p;
            while prev.get(&step) != Some(&at.1) {
                step = prev[&step];
            }
            return Some(step);
        }
        for n in c.conveyors.get(&(at.0, p)).map(|cv| cv.links.clone()).unwrap_or_default() {
            if seen.insert(n) {
                prev.insert(n, p);
                queue.push_back(n);
            }
        }
    }
    let links = c.conveyors.get(&at)?.links.clone();
    if links.is_empty() {
        return None;
    }
    // Round the loop: the chain after the one it came in on.
    let i = came_from.and_then(|f| links.iter().position(|l| *l == f)).map(|i| (i + 1) % links.len()).unwrap_or(0);
    Some(links[i])
}

fn speed_at(c: &Create, k: &Key) -> f64 {
    c.speed.get(k).copied().unwrap_or(0.0).abs() as f64 / 360.0
}

fn point(r: &Ride) -> Location {
    let len = length(r.from, r.to).max(0.01);
    let t = (r.along / len).clamp(0.0, 1.0);
    let lerp = |a: i32, b: i32| a as f64 + 0.5 + (b - a) as f64 * t;
    Location { dimension: state::block_pos(&(r.dim, r.from)).dimension, x: lerp(r.from.x, r.to.x), y: lerp(r.from.y, r.to.y) - 0.6, z: lerp(r.from.z, r.to.z), yaw: 0.0, pitch: 0.0 }
}

/// Puts a package onto the chains at a conveyor.
fn launch(c: &mut Create, at: Key, package: u32, came_from: Option<Pos>) -> bool {
    let address = crate::packages::get(package).map(|p| p.address).unwrap_or_default();
    let Some(to) = next_hop(c, at, &address, came_from) else { return false };
    let mut r = Ride { dim: at.0, from: at.1, to, along: 0.0, package, display: None };
    let data = format!("{{Tags:[\"create_chain_box\"],item:{{id:\"minecraft:barrel\",count:1}},teleport_duration:2,transformation:{{scale:[0.5f,0.5f,0.5f],translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f]}}}}");
    r.display = server::spawn_entity("minecraft:item_display", point(&r), Some(&data)).ok();
    c.rides.push(r);
    true
}

/// Packages move along; frogports catch and send.
pub fn tick(c: &mut Create) {
    if c.tick % 20 == 0 {
        // Displays left from before a restart.
        if c.rides.is_empty() && c.tick % 200 == 0 {
            // What a display is does not change, so each is asked for its data only once:
            // writing that out takes long, and every other plugin's displays are here too.
            // (Create's own turning models are known not to be boxes.)
            let mut seen: HashSet<i32> = HashSet::new();
            let models = crate::visuals::shown();
            let players: Vec<Location> = world::players().iter().map(|p| p.location).collect();
            for (middle, spread) in crowd::groups(&players, 32.0) {
                for e in server::entities_near(middle, 64.0 + spread) {
                    if e.kind != "minecraft:item_display" || !seen.insert(e.id) || c.not_boxes.contains(&e.id) || models.contains(&e.id) || crate::limbs::is_limb(e.id) {
                        continue;
                    }
                    if server::entity_data(e.id).is_some_and(|d| d.contains("create_chain_box")) {
                        server::remove_entity(e.id);
                    }
                }
            }
            c.not_boxes = seen;
        }
    }
    let mut arrived: Vec<Ride> = Vec::new();
    let tick = c.tick;
    let speeds: Vec<f64> = c.rides.iter().map(|r| speed_at(c, &(r.dim, r.from))).collect();
    for (r, v) in c.rides.iter_mut().zip(speeds) {
        r.along += v;
        if r.along >= length(r.from, r.to) {
            arrived.push(r.clone());
        } else if tick % 2 == 0 {
            if let Some(d) = r.display {
                server::teleport(d, point(r));
            }
        }
    }
    c.rides.retain(|r| r.along < length(r.from, r.to));
    for r in arrived {
        if let Some(d) = r.display {
            server::remove_entity(d);
        }
        let at = (r.dim, r.to);
        let address = crate::packages::get(r.package).map(|p| p.address).unwrap_or_default();
        if let Some(f) = catcher(c, at, &address) {
            catch(c, f, r.package);
            continue;
        }
        if !c.conveyors.contains_key(&at) || !launch(c, at, r.package, Some(r.from)) {
            let _ = server::drop_item(&crate::packages::stack(r.package), state::block_pos(&at).center());
        }
    }
    // Frogports send what was put in them.
    let frogs: Vec<Key> = c.frogports.keys().copied().collect();
    for f in frogs {
        let Some(fp) = c.frogports.get_mut(&f) else { continue };
        fp.cooldown = fp.cooldown.saturating_sub(1);
        if fp.cooldown > 0 || fp.outgoing.is_empty() {
            continue;
        }
        let Some(cv) = conveyor_of(c, &f) else { continue };
        if world::id(&server::get_block(state::block_pos(&f))) != FROGPORT {
            continue;
        }
        if speed_at(c, &cv) == 0.0 {
            continue;
        }
        let n = c.frogports.get(&f).unwrap().outgoing[0];
        if launch(c, cv, n, None) {
            let fp = c.frogports.get_mut(&f).unwrap();
            fp.outgoing.remove(0);
            fp.cooldown = 10;
            save_frog(c, &f);
            server::play_sound("minecraft:entity.frog.tongue", state::block_pos(&f).center(), 1.0, 1.0, None);
        }
    }
}

/// A frogport catches a package: into the container under it, else kept.
fn catch(c: &mut Create, f: Key, n: u32) {
    crate::advancements::note(&f, "frogport");
    let below = state::block_pos(&(f.0, f.1.add(0, -1, 0)));
    let stack = crate::packages::stack(n);
    let put = server::container(below).is_some() && server::insert_item(below, &stack, None).is_ok_and(|left| left.is_none_or(|l| l.count == 0));
    if !put {
        if let Some(fp) = c.frogports.get_mut(&f) {
            fp.received.push(n);
        }
    }
    save_frog(c, &f);
    server::play_sound("minecraft:entity.frog.eat", state::block_pos(&f).center(), 1.0, 1.0, None);
}

/// For `inv`: a frogport takes packages to send (or, addressed to it, to keep) and gives
/// what it caught.
pub fn insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let Some(n) = crate::packages::number_of_id(id) else { return count };
    if count == 0 {
        return count;
    }
    if !simulate {
        let address = crate::packages::get(n).map(|p| p.address).unwrap_or_default();
        let own = frog_address(c, k);
        let Some(f) = c.frogports.get_mut(k) else { return count };
        if !own.is_empty() && crate::packages::match_address(&address, &own) {
            f.received.push(n);
        } else {
            f.outgoing.push(n);
        }
        save_frog(c, k);
    }
    count - 1
}

pub fn extract(c: &mut Create, k: &Key, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<crate::state::Stack> {
    let n = *c.frogports.get(k)?.received.first()?;
    let id = crate::packages::id_for(n);
    if !accept(&id) {
        return None;
    }
    if !simulate {
        c.frogports.get_mut(k)?.received.remove(0);
        save_frog(c, k);
    }
    Some(crate::state::Stack { id, count: 1 })
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    if let Some(f) = c.frogports.get(k).filter(|_| is_postbox(world::id(&server::get_block(state::block_pos(k))))) {
        let a = frog_address(c, k);
        let st = c.stations.keys().any(|s| near(s, k, POST_RANGE));
        return Some(format!(
            "§6Postbox§7: address §f{} §7| {} §7| sending §f{}§7, holding §f{}",
            if a.is_empty() { "none".to_string() } else { a },
            if st { "§aat a station" } else { "§cno station near" },
            f.outgoing.len(),
            f.received.len()
        ));
    }
    if let Some(f) = c.frogports.get(k) {
        let cv = conveyor_of(c, k);
        return Some(format!(
            "§6Package Frogport§7: address §f{} §7| {} §7| sending §f{}§7, holding §f{}",
            {
                let a = frog_address(c, k);
                if a.is_empty() { "none".to_string() } else { a }
            },
            if cv.is_some() { "§aon a chain conveyor" } else { "§cno chain conveyor near" },
            f.outgoing.len(),
            f.received.len()
        ));
    }
    let cv = c.conveyors.get(k)?;
    let riding = c.rides.iter().filter(|r| r.dim == k.0 && (r.from == k.1 || r.to == k.1)).count();
    Some(format!("§7chains §f{} §7| packages riding §f{riding}", cv.links.len()))
}

/// Using a package in hand on a frogport puts it in (to send it).
pub fn give_package(c: &mut Create, player: &Player, k: &Key, held: &ItemStack) -> bool {
    let Some(n) = crate::packages::number(held) else { return false };
    if !c.frogports.contains_key(k) {
        return false;
    }
    let inv = server::inventory(player.id);
    let Some(slot) = (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| crate::packages::number(s) == Some(n))) else { return false };
    let _ = server::set_slot(player.id, slot, None);
    let id = crate::packages::id_for(n);
    insert(c, k, &id, 1, false);
    true
}
