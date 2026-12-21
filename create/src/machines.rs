//! The machines: what each kinetic part does with its rotation, each tick.
//!
//! Each follows its Create block entity: the millstone (`MillstoneBlockEntity`), the
//! press (`PressingBehaviour`, pressing items lying under it), the fan (`AirCurrent` and
//! `FanProcessing`), the drill and saw (`BlockBreakingKineticBlockEntity`, the saw felling
//! whole trees like `TreeCutter` and cutting items dropped on it).

use crate::kinetics::{Dir, Kind, Orient, Pos, convert_to_direction};
use crate::plugin::{Create, Entry};
use crate::recipes::{self, FanKind};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::{HashSet, VecDeque};

const STACK: u32 = 64;

/// An item entity lying in the world.
pub struct ItemEnt {
    pub id: i32,
    pub item: String,
    pub count: u32,
    pub on_ground: bool,
    pub at: Location,
}

/// Reads an item entity's stack from its data. Plugin items are vanilla carriers with a
/// mark naming them; the API does not hand over an item entity's stack directly yet.
pub fn parse_item_entity(nbt: &str) -> Option<(String, u32, bool)> {
    let start = nbt.find("Item:{")?;
    let item = &nbt[start..];
    let quoted = |s: &str, key: &str| -> Option<String> {
        let i = s.find(key)? + key.len();
        let rest = &s[i..];
        let q = rest.chars().next()?;
        if q != '"' && q != '\'' {
            return None;
        }
        let end = rest[1..].find(q)?;
        Some(rest[1..1 + end].to_string())
    };
    let mut id = quoted(item, "id:")?;
    if let Some(mark) = quoted(item, "\"flint:item\":") {
        id = mark;
    }
    let count = item.find("count:").and_then(|i| {
        let digits: String = item[i + 6..].chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().ok()
    });
    let on_ground = nbt.contains("OnGround:1b");
    Some((id, count.unwrap_or(1), on_ground))
}

pub fn item_entities(center: Location, radius: f64) -> Vec<ItemEnt> {
    server::entities_near(center, radius)
        .into_iter()
        .filter(|e| e.kind == "minecraft:item")
        .filter_map(|e| {
            let (item, count, on_ground) = parse_item_entity(&server::entity_data(e.id)?)?;
            Some(ItemEnt { id: e.id, item, count, on_ground, at: e.location })
        })
        .collect()
}

/// Whether a dropped item (its 0.25 box standing on `at`) touches a block's space shrunk
/// by `inset` on every side, as `getEntitiesOfClass(ItemEntity, new AABB(pos).deflate(inset))`
/// finds it. An item lying on the floor of the block counts.
fn inside(at: &Location, b: &BlockPos, inset: f64) -> bool {
    const HALF: f64 = 0.125;
    let overlaps = |lo: f64, hi: f64, block: i32| lo < block as f64 + 1.0 - inset && hi > block as f64 + inset;
    overlaps(at.x - HALF, at.x + HALF, b.x) && overlaps(at.y, at.y + 2.0 * HALF, b.y) && overlaps(at.z - HALF, at.z + HALF, b.z)
}

fn drop_stacks(stacks: &[(String, u32)], at: Location) {
    for (id, mut n) in stacks.iter().cloned() {
        while n > 0 {
            let c = n.min(STACK);
            let _ = server::drop_item(&ItemStack::new(&id, c as u8), at);
            n -= c;
        }
    }
}

/// Replaces an item entity's stack: what is left of it, and what came out.
fn replace_item(e: &ItemEnt, left: u32, made: &[(String, u32)]) {
    server::remove_entity(e.id);
    if left > 0 {
        drop_stacks(&[(e.item.clone(), left)], e.at);
    }
    drop_stacks(made, e.at);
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
    let keys: Vec<Key> = c.parts.iter().filter(|(_, e)| matches!(e.part.kind, Kind::Millstone | Kind::Press | Kind::Fan | Kind::Drill | Kind::Saw)).map(|(k, _)| *k).collect();
    let mut fanned: HashSet<i32> = HashSet::new();
    for k in keys {
        let speed = c.speed_at(&k);
        let kind = c.parts[&k].part.kind;
        let running_press = kind == Kind::Press && c.parts[&k].st.running;
        if speed == 0.0 && !running_press && !(kind == Kind::Millstone && c.tick % 4 == 0) {
            continue;
        }
        if !world::loaded(&k) {
            continue;
        }
        match kind {
            Kind::Millstone => millstone(c, k, speed),
            Kind::Press => press(c, k, speed),
            Kind::Fan => fan(c, k, speed, &mut fanned),
            Kind::Drill | Kind::Saw => breaker(c, k, speed),
            _ => {}
        }
    }
    c.fan_items.retain(|id, _| fanned.contains(id));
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

fn millstone(c: &mut Create, k: Key, speed: f32) {
    let pos = state::block_pos(&k);
    // Items thrown on top go in (`MillstoneBlock.updateEntityAfterFallOn`), and a hopper
    // above feeds it; the output goes into a container below, as a hopper pulling would.
    if c.tick % 4 == 0 {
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
                    if server::set_container_slot(below, slot as u32, Some(&ItemStack::new(&first.id, count))).is_ok() {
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
            if player.give(&s.id, c as u8).is_err() {
                let _ = server::drop_item(&ItemStack::new(&s.id, c as u8), player.location);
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
const CYCLE: i32 = 240;

fn press(c: &mut Create, k: Key, speed: f32) {
    let pos = state::block_pos(&k);
    let below = pos.offset(0, -1, 0);
    let pressable = |it: &ItemEnt| it.on_ground && inside(&it.at, &below, 0.125) && recipes::pressing(&it.item).is_some();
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

fn fan(c: &mut Create, k: Key, speed: f32, fanned: &mut HashSet<i32>) {
    let Orient::Facing(facing) = c.parts[&k].part.orient else { return };
    // `getMaxDistance`: 3 blocks, up to 20 at 256 RPM.
    let max = 3.0 + (speed.abs() / 256.0).min(1.0) * (20.0 - 3.0);
    {
        let st = &mut c.parts.get_mut(&k).unwrap().st;
        st.fan_check -= 1;
        if st.fan_check <= 0 || (st.fan_reach - max).abs() > 0.01 && st.fan_path.is_empty() {
            let (reach, path) = fan_rebuild(k, facing, max);
            st.fan_reach = reach;
            st.fan_path = path;
            st.fan_check = 30; // `fanBlockCheckRate`
        }
    }
    let (reach, path) = {
        let st = &c.parts[&k].st;
        (st.fan_reach, st.fan_path.clone())
    };
    if reach <= 0.0 {
        return;
    }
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

    let online: Vec<Player> = server::online_players();
    for ent in server::entities_near(mid, reach as f64 / 2.0 + 1.5) {
        // Inside the air current's box: the fan's column, from its face to the reach.
        let rel = (ent.location.x - center.x, ent.location.y + 0.25 - center.y, ent.location.z - center.z);
        let along = rel.0 * nx + rel.1 * ny + rel.2 * nz;
        let across = (rel.0 - along * nx, rel.1 - along * ny, rel.2 - along * nz);
        if along < 0.5 || along > 0.5 + reach as f64 || across.0.abs() > 0.6 || across.1.abs() > 0.9 || across.2.abs() > 0.6 {
            continue;
        }
        let player = online.iter().find(|p| p.id == ent.id);
        if player.is_some_and(|p| matches!(p.game_mode, GameMode::Creative | GameMode::Spectator)) {
            continue;
        }
        // `tickAffectedEntities`: push along the flow, harder near the fan.
        let sneak = if player.is_some_and(|p| p.sneaking) { 4096.0 } else { 512.0 };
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
            fan_item(c, ent.id, kind);
        } else if c.tick % 20 == 0 {
            // `affectEntity`: fire and lava burn, water puts out.
            match kind {
                FanKind::Blasting => {
                    server::damage(ent.id, 4.0, None);
                }
                FanKind::Smoking => {
                    server::damage(ent.id, 2.0, None);
                }
                FanKind::Splashing if matches!(ent.kind.as_str(), "minecraft:enderman" | "minecraft:snow_golem" | "minecraft:blaze") => {
                    server::damage(ent.id, 2.0, None);
                }
                _ => {}
            }
        }
    }
}

/// `FanProcessing.applyProcessing` on one item entity: it takes `fanProcessingTime`
/// (150 ticks) per 16 items, then the whole stack turns.
fn fan_item(c: &mut Create, id: i32, kind: FanKind) {
    let Some(nbt) = server::entity_data(id) else { return };
    let Some((item, count, _)) = parse_item_entity(&nbt) else { return };
    let entry = c.fan_items.entry(id).or_insert((kind, -2));
    if entry.0 != kind || entry.1 == -2 {
        let mut none = || 1.0;
        if recipes::fan_process(kind, &item, &mut none).is_none() {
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
            if let Some(e) = server::get_entity(id) {
                let particle = match kind {
                    FanKind::Splashing => "minecraft:splash",
                    FanKind::Smoking => "minecraft:smoke",
                    FanKind::Blasting => "minecraft:large_smoke",
                    FanKind::Haunting => "minecraft:soul_fire_flame",
                };
                let _ = server::spawn_particle(particle, e.location, 2, Vec3::new(0.1, 0.1, 0.1), 0.01, None);
            }
        }
        return;
    }
    c.fan_items.remove(&id);
    let Some(e) = server::get_entity(id) else { return };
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
    let it = ItemEnt { id, item, count, on_ground: false, at: e.location };
    replace_item(&it, 0, &made);
}

// ---------------------------------------------------------------- drill and saw

/// Vanilla block hardness for the blocks a drill or saw meets most. The plugin API has no
/// way to ask a block's hardness yet, so this table stands in (unknown blocks count as
/// stone, 1.5).
pub fn hardness(state: &str) -> f32 {
    let id = world::id(state).trim_start_matches("minecraft:");
    if world::is_air(state) || world::fluid(state).is_some_and(|_| !state.contains("waterlogged")) {
        return -2.0;
    }
    const UNBREAKABLE: &[&str] = &["bedrock", "barrier", "end_portal", "end_portal_frame", "end_gateway", "command_block", "structure_block", "jigsaw", "light", "reinforced_deepslate", "moving_piston", "nether_portal"];
    if UNBREAKABLE.contains(&id) || id.ends_with("command_block") {
        return -1.0;
    }
    let has = |w: &str| id.contains(w);
    match () {
        _ if id == "obsidian" || id == "crying_obsidian" || id == "respawn_anchor" => 50.0,
        _ if id == "ancient_debris" || id == "netherite_block" => 50.0,
        _ if has("deepslate") && has("ore") => 4.5,
        _ if has("ore") => 3.0,
        _ if has("deepslate") => 3.0,
        _ if id == "iron_block" || id == "diamond_block" || id == "emerald_block" || id == "copper_block" => 5.0,
        _ if id.ends_with("_block") && (has("gold") || has("lapis") || has("redstone")) => 3.0,
        _ if id == "end_stone" || id.starts_with("end_stone") => 3.0,
        _ if has("log") || has("wood") || has("stem") || has("hyphae") || has("planks") || has("fence") || has("door") || has("chest") || has("barrel") => 2.0,
        _ if has("cobblestone") || has("bricks") || id == "stone" || has("andesite") || has("diorite") || has("granite") || has("blackstone") || has("basalt") || has("tuff") || has("calcite") => 1.5,
        _ if has("leaves") || has("glass") || has("glowstone") => 0.3,
        _ if id == "netherrack" || has("nylium") => 0.4,
        _ if has("sandstone") => 0.8,
        _ if has("dirt") || has("sand") || has("gravel") || has("grass_block") || has("farmland") || has("mud") || has("clay") || has("snow_block") || has("soul") || id == "podzol" || id == "mycelium" => 0.5,
        _ if has("wool") => 0.8,
        _ if has("ice") => 0.5,
        _ if world::is_passable(state) => 0.0,
        _ => 1.5,
    }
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
    let can = h >= 0.0 && (part.kind != Kind::Saw || saw_can_break(&s));
    if !can {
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

fn hit_sound(s: &str) -> &'static str {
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
    for p in logs.iter().chain(leaves.iter()) {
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
            server::play_sound("minecraft:ui.stonecutter.take_result", above.center(), 0.4, 1.0, None);
        }
        break;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_item_entities() {
        let nbt = r#"{Air:300s,Item:{count:3,id:"minecraft:gravel"},OnGround:1b,PickupDelay:0s}"#;
        assert_eq!(parse_item_entity(nbt), Some(("minecraft:gravel".into(), 3, true)));
        let plug = r#"{Item:{components:{"minecraft:custom_data":{"flint:item":"create:iron_sheet"}},count:2,id:"minecraft:recovery_compass"},OnGround:0b}"#;
        assert_eq!(parse_item_entity(plug), Some(("create:iron_sheet".into(), 2, false)));
    }

    #[test]
    fn millstone_outputs_stack() {
        let mut out = Vec::new();
        assert_eq!(insert(&mut out, "a", 70), 0);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].count, 64);
        assert_eq!(insert(&mut out, "a", 60), 0);
        assert_eq!(out[1].count, 64);
    }

    #[test]
    fn hardness_table() {
        assert_eq!(hardness("minecraft:stone"), 1.5);
        assert_eq!(hardness("minecraft:bedrock"), -1.0);
        assert_eq!(hardness("minecraft:deepslate_iron_ore"), 4.5);
        assert_eq!(hardness("minecraft:oak_log[axis=y]"), 2.0);
        assert!(hardness("minecraft:air") < 0.0);
    }
}
