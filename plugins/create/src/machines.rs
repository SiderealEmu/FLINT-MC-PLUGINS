//! The machines: what each kinetic part does with its rotation, each tick.
//!
//! Each follows its Create block entity: the millstone (`MillstoneBlockEntity`), the
//! press (`PressingBehaviour`, pressing items lying under it), the fan (`AirCurrent` and
//! `FanProcessing`), the drill and saw (`BlockBreakingKineticBlockEntity`, the saw felling
//! whole trees like `TreeCutter` and cutting items dropped on it).

use crate::kinetics::{Axis, Dir, Kind, Orient, Pos, convert_to_direction};
use crate::plugin::{Create, Entry};
use crate::recipes::{self, FanKind};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};

pub const STACK: u32 = 64;

/// An item entity lying in the world.
pub struct ItemEnt {
    pub id: i32,
    pub item: String,
    pub count: u32,
    pub at: Location,
}

pub fn item_entities(center: Location, radius: f64) -> Vec<ItemEnt> {
    server::entities_near(center, radius)
        .into_iter()
        .filter(|e| e.kind == "minecraft:item" && !crate::deployer::is_shown(e.id))
        .filter_map(|e| {
            let item = e.item?;
            Some(ItemEnt { id: e.id, item: crate::assembly::id_of(&item), count: item.count as u32, at: e.location })
        })
        .collect()
}

/// Whether a dropped item (its 0.25 box standing on `at`) touches a block's space shrunk
/// by `inset` on every side, as `getEntitiesOfClass(ItemEntity, new AABB(pos).deflate(inset))`
/// finds it. An item lying on the floor of the block counts.
pub fn inside(at: &Location, b: &BlockPos, inset: f64) -> bool {
    const HALF: f64 = 0.125;
    let overlaps = |lo: f64, hi: f64, block: i32| lo < block as f64 + 1.0 - inset && hi > block as f64 + inset;
    overlaps(at.x - HALF, at.x + HALF, b.x) && overlaps(at.y, at.y + 2.0 * HALF, b.y) && overlaps(at.z - HALF, at.z + HALF, b.z)
}

pub fn drop_stacks(stacks: &[(String, u32)], at: Location) {
    for (id, mut n) in stacks.iter().cloned() {
        while n > 0 {
            let c = n.min(STACK);
            let _ = server::drop_item(&crate::assembly::stack(&id, c as u8), at);
            n -= c;
        }
    }
}

/// Whether an item entity rests on the ground (the API's entity has no flag for it).
pub fn on_ground(id: i32) -> bool {
    server::entity_data(id).is_some_and(|d| d.contains("OnGround:1b"))
}

/// Changes an item entity's stack in place to what is left of it, and drops what came
/// out beside it. With nothing left, the entity becomes the first result (keeping its
/// motion, as Create's in-world processing does) and the rest drop.
pub fn replace_item(e: &ItemEnt, left: u32, made: &[(String, u32)]) {
    let mut rest: &[(String, u32)] = made;
    let kept = if left > 0 {
        Some((e.item.clone(), left))
    } else if let Some((first, more)) = made.split_first().filter(|(f, _)| f.1 > 0 && f.1 <= STACK) {
        rest = more;
        Some(first.clone())
    } else {
        None
    };
    let changed = match kept {
        Some((id, n)) => server::set_item_entity(e.id, &crate::assembly::stack(&id, n as u8)).is_ok(),
        None => server::remove_entity(e.id),
    };
    if !changed {
        // The entity went away meanwhile: the results still come out.
        rest = made;
    }
    drop_stacks(rest, e.at);
}

/// A part's machine items drop when it goes (`destroy` dropping the inventories).
pub fn drop_contents(k: Key, e: &Entry) {
    let mut stacks: Vec<(String, u32)> = e.st.outputs.iter().map(|s| (s.id.clone(), s.count)).collect();
    if let Some(i) = &e.st.input {
        stacks.push((i.id.clone(), i.count));
    }
    if !stacks.is_empty() {
        drop_stacks(&stacks, state::block_pos(&k).center());
    }
}

pub fn on_speed_changed(_k: Key, e: &mut Entry, _before: f32, _after: f32) {
    match e.part.kind {
        // `BlockBreakingKineticBlockEntity.onSpeedChanged`: start at once.
        Kind::Drill | Kind::Saw if e.st.progress == -1 || e.st.next_progress <= 0 => e.st.next_progress = 1,
        Kind::Fan => e.st.fan_check = 0,
        _ => {}
    }
}

pub fn tick(c: &mut Create) {
    let keys: Vec<Key> = c.parts.of(&[Kind::Millstone, Kind::Press, Kind::Fan, Kind::Drill, Kind::Saw, Kind::Mixer, Kind::Deployer, Kind::Ejector, Kind::Arm]).collect();
    let mut fanned: HashSet<i32> = HashSet::new();
    for k in keys {
        let speed = c.speed_at(&k);
        let kind = c.parts[&k].part.kind;
        let running = matches!(kind, Kind::Press | Kind::Mixer) && c.parts[&k].st.running;
        if speed == 0.0 && !running && !matches!(kind, Kind::Ejector | Kind::Arm) && !(kind == Kind::Millstone && feeds(c, &k)) {
            continue;
        }
        if !world::loaded(&k) {
            continue;
        }
        match kind {
            Kind::Millstone => millstone(c, k, speed),
            Kind::Press => press(c, k, speed),
            Kind::Mixer => crate::processing::mixer(c, k, speed),
            Kind::Deployer => crate::deployer::tick(c, k, speed),
            Kind::Ejector => crate::ejector::tick(c, k, speed),
            Kind::Arm => crate::arm::tick(c, k, speed),
            Kind::Fan => fan(c, k, speed, &mut fanned),
            Kind::Drill | Kind::Saw => breaker(c, k, speed),
            _ => {}
        }
    }
    c.fan_items.retain(|id, _| fanned.contains(id));
    crate::processing::tick(c);
    crate::deployer::tick_all(c);
    crate::chute::tick(c);
    crate::funnel::tick(c);
    crate::ejector::tick_flights(c);
    crate::arm::tick_all(c);
    crate::tunnel::tick(c);
    crate::arm::belt_locks(c);
    crate::belt::tick(c);
}

// ---------------------------------------------------------------- millstone

fn insert(outputs: &mut Vec<Stack>, id: &str, mut n: u32) -> u32 {
    for s in outputs.iter_mut().filter(|s| s.id == id) {
        let room = STACK - s.count.min(STACK);
        let put = room.min(n);
        s.count += put;
        n -= put;
    }
    while n > 0 && outputs.len() < 9 {
        let put = n.min(STACK);
        outputs.push(Stack { id: id.to_string(), count: put });
        n -= put;
    }
    n
}

/// Every fourth tick a millstone looks for something to take in, not all of them in the same.
fn feeds(c: &Create, k: &Key) -> bool {
    c.tick.wrapping_add(crate::plugin::hash(k)) % 4 == 0
}

fn millstone(c: &mut Create, k: Key, speed: f32) {
    let pos = state::block_pos(&k);
    // Items thrown on top go in (`MillstoneBlock.updateEntityAfterFallOn`), and a hopper
    // above feeds it; the output goes into a container below, as a hopper pulling would.
    if feeds(c, &k) {
        millstone_feed(c, k, pos);
    }
    if speed == 0.0 {
        return;
    }
    let roll = c.random();
    let e = c.parts.get_mut(&k).unwrap();
    let st = &mut e.st;
    if st.outputs.iter().any(|s| s.count >= STACK) {
        return;
    }
    // `getProcessingSpeed`.
    let processing = ((speed / 16.0).abs() as i32).clamp(1, 512);
    if st.timer > 0 {
        st.timer -= processing;
        if c.tick % 5 == 0 {
            let _ = server::spawn_particle("minecraft:white_ash", pos.center().offset(0.0, 0.6, 0.0), 4, Vec3::new(0.25, 0.05, 0.25), 0.02, None);
        }
        if c.tick % 20 == 0 {
            server::play_sound("minecraft:block.grindstone.use", pos.center(), 0.25, 0.7 + speed.abs() / 512.0, None);
        }
        if st.timer <= 0 {
            millstone_process(c, k, roll);
        }
        return;
    }
    let Some(input) = &st.input else { return };
    st.timer = match recipes::milling(&input.id) {
        Some(r) => r.time as i32,
        None => 100,
    };
}

fn millstone_process(c: &mut Create, k: Key, _roll: f32) {
    let Some(input) = c.parts[&k].st.input.clone() else { return };
    let Some(r) = recipes::milling(&input.id) else { return };
    let results = recipes::roll_results(r, &mut || c.random());
    crate::advancements::note(&k, "millstone");
    let e = c.parts.get_mut(&k).unwrap();
    let st = &mut e.st;
    let mut inp = input;
    inp.count -= 1;
    st.input = (inp.count > 0).then_some(inp);
    for (item, n) in results {
        insert(&mut st.outputs, item, n as u32);
    }
    state::save(&k, e.part, &e.st);
}

fn millstone_feed(c: &mut Create, k: Key, pos: BlockPos) {
    let above = pos.offset(0, 1, 0);
    let mut changed = false;
    {
        let e = c.parts.get_mut(&k).unwrap();
        let accepts = |st: &state::State, id: &str| {
            recipes::milling(id).is_some() && st.input.as_ref().is_none_or(|i| i.id == id && i.count < STACK)
        };
        // (A full one takes nothing, whatever lies there.)
        if e.st.input.as_ref().is_none_or(|i| i.count < STACK) {
            for it in item_entities(above.center(), 1.2) {
                if !inside(&it.at, &above, -0.01) || !accepts(&e.st, &it.item) {
                    continue;
                }
                let have = e.st.input.as_ref().map(|i| i.count).unwrap_or(0);
                let put = (STACK - have).min(it.count);
                e.st.input = Some(Stack { id: it.item.clone(), count: have + put });
                replace_item(&it, it.count - put, &[]);
                changed = true;
            }
            // A hopper pointing down into the millstone.
            let hopper = server::get_block(above);
            if world::id(&hopper) == "minecraft:hopper" && world::prop(&hopper, "facing") == Some("down") {
                if let Some(slots) = server::container(above) {
                    for (i, s) in slots.iter().enumerate() {
                        let Some(s) = s else { continue };
                        if !accepts(&e.st, &s.id) {
                            continue;
                        }
                        let have = e.st.input.as_ref().map(|i| i.count).unwrap_or(0);
                        e.st.input = Some(Stack { id: s.id.clone(), count: have + 1 });
                        let mut rest = s.clone();
                        rest.count -= 1;
                        let _ = server::set_container_slot(above, i as u32, if rest.count == 0 { None } else { Some(&rest) });
                        changed = true;
                        break;
                    }
                }
            }
        }
        // Outputs into a container below.
        let below = pos.offset(0, -1, 0);
        if let Some(first) = e.st.outputs.first().cloned() {
            if let Some(slots) = server::container(below) {
                let target = slots
                    .iter()
                    .position(|s| s.as_ref().is_some_and(|s| s.id == first.id && (s.count as u32) < STACK))
                    .or_else(|| slots.iter().position(|s| s.is_none()));
                if let Some(slot) = target {
                    let count = slots[slot].as_ref().map(|s| s.count).unwrap_or(0) + 1;
                    if server::set_container_slot(below, slot as u32, Some(&crate::assembly::stack(&first.id, count))).is_ok() {
                        let out = &mut e.st.outputs[0];
                        out.count -= 1;
                        if out.count == 0 {
                            e.st.outputs.remove(0);
                        }
                        changed = true;
                    }
                }
            }
        }
        if changed {
            state::save(&k, e.part, &e.st);
        }
    }
}

/// Right-clicking a millstone with an empty hand takes its outputs (or its input when it
/// has none), as in Create.
pub fn millstone_take(c: &mut Create, player: &Player, k: Key) {
    let e = c.parts.get_mut(&k).unwrap();
    let mut taken: Vec<Stack> = std::mem::take(&mut e.st.outputs);
    if taken.is_empty() {
        if let Some(i) = e.st.input.take() {
            taken.push(i);
            e.st.timer = 0;
        }
    }
    for s in &taken {
        let mut n = s.count;
        while n > 0 {
            let c = n.min(STACK);
            if player.give_stack(&crate::assembly::stack(&s.id, c as u8)).is_err() {
                let _ = server::drop_item(&crate::assembly::stack(&s.id, c as u8), player.location);
            }
            n -= c;
        }
    }
    if !taken.is_empty() {
        server::play_sound("minecraft:entity.item.pickup", player.location, 0.3, 1.0, Some(player.id));
    }
    state::save(&k, e.part, &e.st);
}

// ---------------------------------------------------------------- press

/// `PressingBehaviour.CYCLE`.
pub const CYCLE: i32 = 240;

fn press(c: &mut Create, k: Key, speed: f32) {
    let pos = state::block_pos(&k);
    let below = pos.offset(0, -1, 0);
    let pressable = |it: &ItemEnt| inside(&it.at, &below, 0.125) && recipes::pressing(&it.item).is_some() && on_ground(it.id);
    // Over a basin the press compacts and packs instead (`MechanicalPressBlockEntity` as a
    // `BasinOperatingBlockEntity`).
    let basin = (k.0, k.1.add(0, -2, 0));
    let on_belt = crate::belt::is_belt(c, &basin);
    let on_depot = c.depots.contains_key(&basin) || on_belt;
    if c.basins.contains_key(&basin) || on_depot {
        // Over a depot or a belt the press presses the item there (`BeltPressingCallbacks`).
        let pressing = if !on_depot || speed == 0.0 {
            None
        } else if on_belt {
            crate::belt::held_item(c, &basin).and_then(|i| recipes::pressing(&i))
        } else {
            crate::deployer::depot_item(c, &basin).and_then(|i| recipes::pressing(&i))
        };
        // (While the head moves nobody needs to know.)
        let asks = c.parts.get(&k).is_some_and(|e| !e.st.running || e.st.run_ticks == CYCLE / 2);
        let found = if on_depot || speed == 0.0 || !asks { None } else { crate::processing::find(c, &basin, crate::processing::Mode::Compacting) };
        let ready = found.is_some() || pressing.is_some();
        let e = c.parts.get_mut(&k).unwrap();
        let st = &mut e.st;
        if !st.running {
            if speed == 0.0 || !ready {
                return;
            }
            st.scan_cooldown -= 1;
            if st.scan_cooldown > 0 {
                return;
            }
            st.scan_cooldown = 10;
            st.running = true;
            st.run_ticks = 0;
            return;
        }
        if st.run_ticks == CYCLE / 2 && speed != 0.0 {
            if let Some(r) = pressing {
                crate::advancements::note(&k, "mechanical_press");
                tracks_pressed(&k, r);
                if on_belt {
                    let made = recipes::roll_results(r, &mut || 1.0).into_iter().map(|(i, n)| (i.to_string(), n as u32)).collect();
                    crate::belt::process_held(c, &basin, made);
                } else {
                    crate::deployer::process_depot(c, &basin, r.results);
                }
            }
            if let Some(r) = found {
                if crate::processing::apply(c, &basin, r) {
                    crate::advancements::note(&k, "compacting");
                }
                let _ = server::spawn_particle("minecraft:crit", pos.offset(0, -2, 0).center(), 6, Vec3::new(0.2, 0.2, 0.2), 0.05, None);
            }
            server::play_sound("minecraft:block.anvil.land", pos.center(), 0.25, 0.75 + speed.abs() / 1024.0, None);
        }
        let st = &mut c.parts.get_mut(&k).unwrap().st;
        if st.run_ticks > CYCLE {
            st.running = false;
            st.scan_cooldown = 0;
            return;
        }
        let prev = st.run_ticks;
        let step = if speed == 0.0 { 0 } else { (1.0 + (speed.abs() / 512.0).clamp(0.0, 1.0) * 59.0) as i32 };
        st.run_ticks += step;
        if prev < CYCLE / 2 && st.run_ticks >= CYCLE / 2 {
            st.run_ticks = CYCLE / 2;
        }
        return;
    }
    let e = c.parts.get_mut(&k).unwrap();
    let st = &mut e.st;
    if !st.running {
        if speed == 0.0 {
            return;
        }
        st.scan_cooldown -= 1;
        if st.scan_cooldown > 0 {
            return;
        }
        st.scan_cooldown = 10;
        if item_entities(below.center(), 1.0).iter().any(pressable) {
            st.running = true;
            st.run_ticks = 0;
        }
        return;
    }
    if st.run_ticks == CYCLE / 2 && speed != 0.0 {
        // The head comes down: press one item (`MechanicalPressBlockEntity.tryProcessInWorld`).
        if let Some(it) = item_entities(below.center(), 1.0).into_iter().find(|it| pressable(it)) {
            let r = recipes::pressing(&it.item).unwrap();
            let made: Vec<(String, u32)> = recipes::roll_results(r, &mut || 1.0).into_iter().map(|(i, n)| (i.to_string(), n as u32)).collect();
            replace_item(&it, it.count - 1, &made);
            crate::advancements::note(&k, "mechanical_press");
            tracks_pressed(&k, r);
            let _ = server::spawn_particle("minecraft:crit", below.center(), 6, Vec3::new(0.2, 0.05, 0.2), 0.05, None);
        }
        server::play_sound("minecraft:block.anvil.land", pos.center(), 0.25, 0.75 + speed.abs() / 1024.0, None);
    }
    if st.run_ticks > CYCLE {
        st.running = false;
        st.scan_cooldown = 0;
        return;
    }
    let prev = st.run_ticks;
    // `getRunningTickSpeed`.
    let step = if speed == 0.0 { 0 } else { (1.0 + (speed.abs() / 512.0).clamp(0.0, 1.0) * 59.0) as i32 };
    st.run_ticks += step;
    if prev < CYCLE / 2 && st.run_ticks >= CYCLE / 2 {
        st.run_ticks = CYCLE / 2;
    }
}

thread_local! {
    /// Train track each press has made (`MechanicalPressBlockEntity.tracksCreated`).
    static TRACKS: std::cell::RefCell<HashMap<Key, u32>> = std::cell::RefCell::new(HashMap::new());
}

/// Counts the track a press makes: past 1000 from one press is `track_crafting_factory`.
fn tracks_pressed(k: &Key, r: &recipes::Proc) {
    let n: u32 = r.results.iter().filter(|o| o.item.ends_with("track") && o.chance >= 1.0).map(|o| o.count as u32).sum();
    if n == 0 {
        return;
    }
    let total = TRACKS.with(|t| {
        let mut t = t.borrow_mut();
        let e = t.entry(*k).or_insert(0);
        *e += n;
        *e
    });
    if total >= 1000 {
        crate::advancements::note(k, "track_crafting_factory");
    }
}

// ---------------------------------------------------------------- fan

fn catalyst(s: &str) -> Option<FanKind> {
    let id = world::id(s);
    let lit = world::prop(s, "lit") != Some("false");
    if let Some(f) = world::fluid(s) {
        return Some(if f.lava { FanKind::Blasting } else { FanKind::Splashing });
    }
    match id {
        "minecraft:fire" => Some(FanKind::Smoking),
        "minecraft:campfire" if lit => Some(FanKind::Smoking),
        "minecraft:soul_fire" => Some(FanKind::Haunting),
        "minecraft:soul_campfire" if lit => Some(FanKind::Haunting),
        // Blaze burners: a lit one smokes (or haunts, with a soul flame), a smouldering one
        // smokes, a kindled or seething one blasts.
        crate::processing::LIT_BURNER | crate::processing::BURNER => Some(FanKind::Smoking),
        crate::processing::LIT_SOUL_BURNER => Some(FanKind::Haunting),
        crate::processing::BURNER_KINDLED | crate::processing::BURNER_SEETHING => Some(FanKind::Blasting),
        _ => None,
    }
}

/// `AirCurrent.rebuild`: how far the air goes before a block stops it, and what it passes.
fn fan_rebuild(k: Key, facing: Dir, reach: f32) -> (f32, Vec<Option<FanKind>>) {
    let mut path = Vec::new();
    let mut current = None;
    let blocks = reach.ceil() as i32;
    for i in 1..=blocks {
        let mut p = k.1;
        for _ in 0..i {
            p = p.offset(facing);
        }
        let s = world::block_at(&k, p);
        let cat = catalyst(&s);
        if cat.is_none() && !world::is_passable(&s) {
            return ((i - 1) as f32, path);
        }
        if cat.is_some() {
            current = cat;
        }
        path.push(current);
    }
    (reach, path)
}

/// The player an entity is (few are, so the others need no look through all players).
fn player_of(e: &Entity) -> Option<Player> {
    if e.kind != "minecraft:player" {
        return None;
    }
    world::players().iter().find(|p| p.id == e.id).cloned()
}

fn fan(c: &mut Create, k: Key, speed: f32, fanned: &mut HashSet<i32>) {
    let Orient::Facing(facing) = c.parts[&k].part.orient else { return };
    // `getMaxDistance`: 3 blocks, up to 20 at 256 RPM.
    let max = 3.0 + (speed.abs() / 256.0).min(1.0) * (20.0 - 3.0);
    // A nozzle on the fan's front spreads its air all round instead.
    let front = k.1.offset(facing);
    // (Where there was none it looks again when one goes up somewhere, and with the rest of its way.)
    let nozzles = world::nozzles_placed();
    let st = &c.parts[&k].st;
    if (st.fan_check <= 1 || st.fan_bare != Some(nozzles)) && world::id(&world::block_at(&k, front)) == world::NOZZLE {
        nozzle(c, (k.0, front), max, convert_to_direction(speed, facing) > 0.0);
        return;
    }
    {
        let st = &mut c.parts.get_mut(&k).unwrap().st;
        st.fan_bare = Some(nozzles);
        st.fan_check -= 1;
        if st.fan_check <= 0 || (st.fan_reach - max).abs() > 0.01 && st.fan_path.is_empty() {
            let (reach, path) = fan_rebuild(k, facing, max);
            st.fan_reach = reach;
            st.fan_path = path;
            st.fan_check = 30; // `fanBlockCheckRate`
        }
    }
    let st = &mut c.parts.get_mut(&k).unwrap().st;
    let reach = st.fan_reach;
    if reach <= 0.0 {
        return;
    }
    // (Lent for what follows, and put back at the end.)
    let path = std::mem::take(&mut st.fan_path);
    // `getAirFlowDirection`: positive speed blows out of the front.
    let pushing = convert_to_direction(speed, facing) > 0.0;
    let (nx, ny, nz) = facing.normal();
    let (nx, ny, nz) = (nx as f64, ny as f64, nz as f64);
    let center = state::block_pos(&k).center();
    let mid = center.offset(nx * (0.5 + reach as f64 / 2.0), ny * (0.5 + reach as f64 / 2.0), nz * (0.5 + reach as f64 / 2.0));
    let flow = if pushing { (nx, ny, nz) } else { (-nx, -ny, -nz) };

    if c.tick % 4 == 0 {
        let d = 0.5 + (c.random() as f64) * reach as f64;
        let _ = server::spawn_particle("minecraft:cloud", center.offset(nx * d, ny * d, nz * d), 1, Vec3::new(0.2, 0.2, 0.2), 0.0, None);
    }

    // Belts in the air (or just under it) have their items worked on.
    let (fx, fy, fz) = facing.normal();
    for i in 1..=(reach.ceil() as i32) {
        let Some(kind) = path.get((i - 1) as usize).copied().flatten() else { continue };
        let p = k.1.add(fx * i, fy * i, fz * i);
        for below in [0, 1] {
            let bk = (k.0, p.add(0, -below, 0));
            if crate::belt::is_belt(c, &bk) {
                crate::belt::fan_over(c, &bk, kind);
            }
            if facing.axis() == Axis::Y {
                break;
            }
        }
    }

    // The ball round the air current's box (below): half its length, 0.6 to each side, and in height
    // up to 0.9 off the middle of things 0.5 high. A quarter more along it for a fan that blows up or down.
    let ball = ((reach as f64 / 2.0 + 0.25).powi(2) + 0.6 * 0.6 + 1.15 * 1.15).sqrt() + 0.01;
    for ent in server::entities_near(mid, ball) {
        if crate::deployer::is_shown(ent.id) {
            continue;
        }
        // Inside the air current's box: the fan's column, from its face to the reach.
        let rel = (ent.location.x - center.x, ent.location.y + 0.25 - center.y, ent.location.z - center.z);
        let along = rel.0 * nx + rel.1 * ny + rel.2 * nz;
        let across = (rel.0 - along * nx, rel.1 - along * ny, rel.2 - along * nz);
        if along < 0.5 || along > 0.5 + reach as f64 || across.0.abs() > 0.6 || across.1.abs() > 0.9 || across.2.abs() > 0.6 {
            continue;
        }
        let player = player_of(&ent);
        if player.as_ref().is_some_and(|p| matches!(p.game_mode, GameMode::Creative | GameMode::Spectator)) {
            continue;
        }
        // `tickAffectedEntities`: push along the flow, harder near the fan.
        let sneak = if player.as_ref().is_some_and(|p| p.sneaking) { 4096.0 } else { 512.0 };
        let dist = (rel.0 * rel.0 + rel.1 * rel.1 + rel.2 * rel.2).sqrt().max(0.01);
        let accel = speed.abs() as f64 / sneak / (dist / max as f64);
        if let Some(v) = server::velocity(ent.id) {
            let clamp = |x: f64| x.clamp(-5.0, 5.0);
            let nv = Vec3::new(
                v.x + clamp(flow.0 * accel - v.x) / 8.0,
                v.y + clamp(flow.1 * accel - v.y) / 8.0,
                v.z + clamp(flow.2 * accel - v.z) / 8.0,
            );
            server::set_velocity(ent.id, nv);
        }
        let seg = ((along - 0.5).floor() as usize).min(path.len().saturating_sub(1));
        let Some(kind) = path.get(seg).copied().flatten() else { continue };
        if ent.kind == "minecraft:item" {
            fanned.insert(ent.id);
            fan_item(c, ent, kind);
        } else if c.tick % 20 == 0 {
            // `affectEntity`: lava and fire burn and set alight, soul fire blinds and
            // slows, water hurts what water hurts and puts out what burns.
            match kind {
                FanKind::Blasting => {
                    server::set_on_fire(ent.id, 10 * 20);
                    server::damage(ent.id, 4.0, None);
                }
                FanKind::Smoking => {
                    server::set_on_fire(ent.id, 2 * 20);
                    server::damage(ent.id, 2.0, None);
                }
                FanKind::Haunting => {
                    let effect = |id: &str, amplifier: u8, duration: i32| Effect { id: id.into(), amplifier, duration, particles: false };
                    server::add_effect(ent.id, &effect("minecraft:blindness", 0, 30));
                    server::add_effect(ent.id, &effect("minecraft:slowness", 1, 20));
                }
                FanKind::Splashing => {
                    if matches!(ent.kind.as_str(), "minecraft:enderman" | "minecraft:snow_golem" | "minecraft:blaze") {
                        server::damage(ent.id, 2.0, None);
                    }
                    let burning = server::fire_ticks(ent.id) > 0;
                    server::set_on_fire(ent.id, 0);
                    if burning {
                        server::play_sound("minecraft:block.fire.extinguish", ent.location, 0.7, 1.6, None);
                    }
                }
            }
        }
    }
    if let Some(e) = c.parts.get_mut(&k) {
        e.st.fan_path = path;
    }
}

/// `NozzleBlockEntity.tick`: everything within the fan's reach of the nozzle (and in its
/// sight) is pushed away from it, or pulled in when the fan sucks.
fn nozzle(c: &mut Create, k: Key, range: f32, pushing: bool) {
    let center = state::block_pos(&k).center();
    let range = range as f64;
    if c.tick % 3 == 0 {
        let r = c.random() as f64;
        let start = center.offset((r - 0.5) * range, (c.random() as f64 - 0.5) * range / 2.0, (c.random() as f64 - 0.5) * range);
        let _ = server::spawn_particle("minecraft:poof", if pushing { center } else { start }, 1, Vec3::new(0.3, 0.3, 0.3), 0.02, None);
    }
    for ent in server::entities_near(center, range) {
        if crate::deployer::is_shown(ent.id) || ent.kind == "minecraft:item_display" || ent.kind == "minecraft:interaction" {
            continue;
        }
        let player = player_of(&ent);
        if player.as_ref().is_some_and(|p| p.sneaking || matches!(p.game_mode, GameMode::Creative | GameMode::Spectator)) {
            continue;
        }
        let d = (ent.location.x - center.x, ent.location.y - center.y, ent.location.z - center.z);
        let dist = (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt();
        if dist > range || dist < 0.01 || (!pushing && dist < 1.5) {
            continue;
        }
        let factor = if ent.kind == "minecraft:item" { 1.0 / 128.0 } else { 1.0 / 32.0 };
        let s = (range - dist) * if pushing { 1.0 } else { -1.0 } * factor / dist;
        if let Some(v) = server::velocity(ent.id) {
            server::set_velocity(ent.id, Vec3::new(v.x + d.0 * s, v.y + d.1 * s, v.z + d.2 * s));
        }
    }
}

/// `FanProcessing.applyProcessing` on one item entity: it takes `fanProcessingTime`
/// (150 ticks) per 16 items, then the whole stack turns.
fn fan_item(c: &mut Create, ent: Entity, kind: FanKind) {
    let (id, at) = (ent.id, ent.location);
    let Some(stack) = ent.item else { return };
    let count = stack.count as u32;
    let entry = c.fan_items.entry(id).or_insert((kind, -2));
    if entry.0 != kind || entry.1 == -2 {
        let mut none = || 1.0;
        if recipes::fan_process(kind, &crate::assembly::id_of(&stack), &mut none).is_none() {
            *entry = (kind, -1);
            return;
        }
        *entry = (kind, 150 * (((count as i32) - 1) / 16 + 1) + 1);
    }
    if entry.1 < 0 {
        return;
    }
    entry.1 -= 1;
    if entry.1 > 0 {
        if c.tick % 8 == 0 {
            let particle = match kind {
                FanKind::Splashing => "minecraft:splash",
                FanKind::Smoking => "minecraft:smoke",
                FanKind::Blasting => "minecraft:large_smoke",
                FanKind::Haunting => "minecraft:soul_fire_flame",
            };
            let _ = server::spawn_particle(particle, at, 2, Vec3::new(0.1, 0.1, 0.1), 0.01, None);
        }
        return;
    }
    c.fan_items.remove(&id);
    crate::advancements::note_at(at, "fan_processing");
    let item = crate::assembly::id_of(&stack);
    let mut made: Vec<(String, u32)> = Vec::new();
    for _ in 0..count {
        let out = recipes::fan_process(kind, &item, &mut || c.random()).unwrap_or_default();
        for (i, n) in out {
            match made.iter_mut().find(|(x, _)| x == i) {
                Some(m) => m.1 += n as u32,
                None => made.push((i.to_string(), n as u32)),
            }
        }
    }
    let it = ItemEnt { id, item, count, at };
    replace_item(&it, 0, &made);
}

// ---------------------------------------------------------------- drill and saw

/// A block's hardness as vanilla digs it (-1: cannot be dug; air and plain fluids, which
/// hold nothing to break, -2).
pub fn hardness(state: &str) -> f32 {
    if world::is_air(state) || world::fluid(state).is_some_and(|_| !state.contains("waterlogged")) {
        return -2.0;
    }
    server::block_hardness(state).unwrap_or(-1.0)
}

fn is_log(id: &str) -> bool {
    let id = id.trim_start_matches("minecraft:");
    id.ends_with("_log") || id.ends_with("_wood") || id.ends_with("_stem") || id.ends_with("_hyphae") || id == "mushroom_stem"
}

fn is_leaves(s: &str) -> bool {
    let id = world::id(s);
    (id.ends_with("_leaves") || id.ends_with("wart_block") || id == "minecraft:shroomlight") && world::prop(s, "persistent") != Some("true")
}

/// `SawBlockEntity.canBreak`: a saw only fells logs and cuts plants, and only lying down.
fn saw_can_break(s: &str) -> bool {
    let id = world::id(s);
    is_log(id)
        || matches!(
            id,
            "minecraft:bamboo" | "minecraft:cactus" | "minecraft:sugar_cane" | "minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:chorus_plant" | "minecraft:melon" | "minecraft:pumpkin"
        )
}

fn breaker(c: &mut Create, k: Key, speed: f32) {
    let part = c.parts[&k].part;
    let Orient::Facing(facing) = part.orient else { return };
    if part.kind == Kind::Saw && matches!(facing, Dir::Up) {
        saw_items(c, k, speed);
        return;
    }
    if part.kind == Kind::Saw && facing == Dir::Down {
        return;
    }
    let target = k.1.offset(facing);
    let tpos = state::at(&k, target);

    // The drill hurts what stands in front of it (`DrillBlock.entityInside`).
    if part.kind == Kind::Drill && c.tick % 10 == 0 {
        let dmg = (speed.abs() / 16.0 + 1.0).clamp(0.0, 20.0);
        for e in server::entities_near(tpos.center(), 1.0) {
            if e.kind != "minecraft:item" && inside(&e.location.offset(0.0, 0.1, 0.0), &tpos, -0.1) {
                server::damage(e.id, dmg, None);
            }
        }
    }

    let st_next = c.parts[&k].st.next_progress;
    if st_next < 0 {
        // Idle: look again now and then for something new in front.
        if c.tick % 10 != 0 {
            return;
        }
        let s = server::get_block(tpos);
        let h = hardness(&s);
        if h < 0.0 || (part.kind == Kind::Saw && !saw_can_break(&s)) {
            return;
        }
        c.parts.get_mut(&k).unwrap().st.next_progress = 1;
        return;
    }
    let e = c.parts.get_mut(&k).unwrap();
    if e.st.next_progress > 0 {
        e.st.next_progress -= 1;
        if e.st.next_progress > 0 {
            return;
        }
    }
    let s = server::get_block(tpos);
    let h = hardness(&s);
    let can = h >= 0.0 && (part.kind != Kind::Saw || saw_can_break(&s)) && claims::machine(state::block_pos(&k), tpos);
    if !can {
        if e.st.progress > 0 {
            let _ = server::show_cracks(tpos, None);
        }
        e.st.progress = 0;
        e.st.next_progress = -1;
        return;
    }
    if h == 0.0 {
        server::break_block(tpos, true);
        e.st.progress = 0;
        e.st.next_progress = 1;
        return;
    }
    // `BlockBreakingKineticBlockEntity.tick`.
    let break_speed = speed.abs() / 100.0;
    e.st.progress += ((break_speed / h) as i32).clamp(1, (10 - e.st.progress).max(1));
    server::play_sound(hit_sound(&s), tpos.center(), 0.25, 1.0, None);
    // `level.destroyBlockProgress`: the cracks everyone near sees.
    let _ = server::show_cracks(tpos, (e.st.progress < 10).then_some(e.st.progress as f32 / 10.0));
    if e.st.progress >= 10 {
        e.st.progress = 0;
        e.st.next_progress = -1;
        let _ = server::spawn_particle("minecraft:poof", tpos.center(), 3, Vec3::new(0.3, 0.3, 0.3), 0.01, None);
        if part.kind == Kind::Saw && is_log(world::id(&s)) {
            fell_tree(&k, target);
        } else {
            server::break_block(tpos, true);
        }
        return;
    }
    e.st.next_progress = ((h / break_speed) as i32).max(1);
}

pub fn hit_sound(s: &str) -> &'static str {
    let id = world::id(s);
    if is_log(id) || id.contains("planks") {
        "minecraft:block.wood.hit"
    } else if id.contains("dirt") || id.contains("grass") || id.contains("sand") || id.contains("gravel") {
        "minecraft:block.gravel.hit"
    } else {
        "minecraft:block.stone.hit"
    }
}

/// `TreeCutter.findTree` and its destruction: the log that was cut, every log joined to it
/// at or above it, and the leaves around them.
fn fell_tree(k: &Key, start: Pos) {
    let mut logs: Vec<Pos> = Vec::new();
    let mut seen: HashSet<Pos> = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if logs.len() >= 256 {
            break;
        }
        let s = world::block_at(k, p);
        if !is_log(world::id(&s)) {
            continue;
        }
        logs.push(p);
        for dx in -1..=1 {
            for dy in 0..=1 {
                for dz in -1..=1 {
                    let n = p.add(dx, dy, dz);
                    if n.y >= start.y && seen.insert(n) {
                        queue.push_back(n);
                    }
                }
            }
        }
    }
    let mut leaves: Vec<Pos> = Vec::new();
    let mut lseen: HashSet<Pos> = logs.iter().copied().collect();
    let mut lq: VecDeque<(Pos, u8)> = logs.iter().map(|&p| (p, 0)).collect();
    while let Some((p, d)) = lq.pop_front() {
        if d >= 6 || leaves.len() >= 512 {
            continue;
        }
        for dir in Dir::ALL {
            let n = p.offset(dir);
            if lseen.insert(n) && is_leaves(&world::block_at(k, n)) {
                leaves.push(n);
                lq.push_back((n, d + 1));
            }
        }
    }
    // From the top down, as Create's `Tree.destroyBlocks` orders them.
    logs.sort_by_key(|p| std::cmp::Reverse(p.y));
    for p in logs.iter().chain(leaves.iter()).filter(|p| claims::machine(state::block_pos(k), state::at(k, **p))) {
        server::break_block(state::at(k, *p), true);
    }
}

/// A saw facing up cuts the items dropped on it (`SawBlockEntity` processing): logs into
/// stripped logs and planks, stone the stonecutter's way.
fn saw_items(c: &mut Create, k: Key, speed: f32) {
    if speed == 0.0 || c.tick % 2 != 0 {
        return;
    }
    let pos = state::block_pos(&k);
    let above = pos.offset(0, 1, 0);
    let e = c.parts.get_mut(&k).unwrap();
    for it in item_entities(above.center(), 1.2) {
        if !inside(&it.at, &above, -0.01) {
            continue;
        }
        let Some(((result, n), time)) = recipes::cutting(&it.item) else { continue };
        // One item at a time, faster the faster the saw turns.
        let processing = ((speed / 24.0).abs() as i32).clamp(1, 128);
        if e.st.input.as_ref().is_none_or(|i| i.id != it.item) {
            e.st.input = Some(Stack { id: it.item.clone(), count: 1 });
            e.st.timer = time as i32;
        }
        e.st.timer -= processing * 2;
        if c.tick % 6 == 0 {
            let _ = server::spawn_particle("minecraft:crit", above.center(), 3, Vec3::new(0.2, 0.05, 0.2), 0.05, None);
        }
        if e.st.timer <= 0 {
            e.st.input = None;
            replace_item(&it, it.count - 1, &[(result, n as u32)]);
            crate::advancements::note(&k, "saw_processing");
            server::play_sound("minecraft:ui.stonecutter.take_result", above.center(), 0.4, 1.0, None);
        }
        break;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millstone_outputs_stack() {
        let mut out = Vec::new();
        assert_eq!(insert(&mut out, "a", 70), 0);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].count, 64);
        assert_eq!(insert(&mut out, "a", 60), 0);
        assert_eq!(out[1].count, 64);
    }

}
