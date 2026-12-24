//! Small blocks and items: the vertical gearbox, the tree fertilizer, the desk bell, the
//! peculiar and haunted bells, the cuckoo clock, the placard and the item hatch.

use std::collections::HashMap;

use flint_plugin::prelude::*;

use crate::kinetics::{Axis, Dir, Kind, Orient, Part};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

pub const VERTICAL_GEARBOX: &str = "create:vertical_gearbox";
pub const TREE_FERTILIZER: &str = "create:tree_fertilizer";
pub const DESK_BELL: &str = "create:desk_bell";
pub const PECULIAR_BELL: &str = "create:peculiar_bell";
pub const HAUNTED_BELL: &str = "create:haunted_bell";
pub const PLACARD: &str = "create:placard";
pub const ITEM_HATCH: &str = "create:item_hatch";

/// `HauntedBellBlockEntity`: the pulse reaches 10 blocks and the bell rings again after
/// 65 ticks; held in hand it shows spots 3 blocks around every 8 ticks.
const HAUNTED_DISTANCE: i32 = 10;
const HAUNTED_RECHARGE: u64 = 65;
const HELD_DISTANCE: i32 = 3;

/// A placard's item and the display that shows it.
#[derive(Clone, Debug, Default)]
pub struct Placard {
    pub item: Option<ItemStack>,
    pub display: Option<i32>,
}

/// A cuckoo clock's show: which, and how far into it (`CuckooClockBlockEntity.Animation`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Show {
    Pig,
    Creeper,
    Surprise,
}

/// The gadgets' state, kept on the plugin.
#[derive(Default)]
pub struct Gadgets {
    /// Desk bells and placards giving a pulse: ticks left.
    pub pulses: HashMap<Key, u32>,
    pub placards: HashMap<Key, Placard>,
    /// Haunted bells: the tick each last rang.
    pub rang: HashMap<Key, u64>,
    /// Soul spots being shown: where, and ticks left.
    pub souls: Vec<(Dimension, Vec<(i32, i32, i32)>, u32)>,
    pub clocks: HashMap<Key, (Show, u32)>,
    /// Peculiar bells to look at next tick: Flint writes a placed block only after telling
    /// of it, so a bell put over soul fire turns haunted a tick later.
    pub to_haunt: Vec<BlockPos>,
    /// Item hatches' filters (`ItemHatchBlockEntity.filtering`).
    pub hatch_filters: HashMap<Key, String>,
}

fn sound(pos: BlockPos, name: &str, volume: f32, pitch: f32) {
    server::play_sound(name, pos.center(), volume, pitch, None);
}

/// The vertical gearbox's item puts down a gearbox lying on its side
/// (`VerticalGearboxItem`): across a shaft beside it, else across the way the player looks.
fn place_vertical_gearbox(c: &mut Create, player: &Player, pos: BlockPos, face: Direction) -> bool {
    let Some(d) = Dir::from_name(crate::contraption::direction_name(face)) else { return false };
    let k = state::key(&pos);
    let at = (k.0, k.1.offset(d));
    let bp = state::block_pos(&at);
    let here = server::get_block(bp);
    if !(world::is_air(&here) || server::get_block_info(&here).is_some_and(|i| i.replaceable)) {
        return false;
    }
    let mut preferred: Option<Axis> = None;
    let mut clash = false;
    for side in [Dir::North, Dir::South, Dir::East, Dir::West] {
        if let Some(n) = c.parts.get(&(at.0, at.1.offset(side))) {
            if n.part.has_shaft_towards(side.opposite()) && n.st.closed & side.opposite().bit() == 0 {
                match preferred {
                    Some(a) if a != side.axis() => clash = true,
                    _ => preferred = Some(side.axis()),
                }
            }
        }
    }
    let axis = match preferred.filter(|_| !clash) {
        Some(Axis::X) => Axis::Z,
        Some(_) => Axis::X,
        // `player.getDirection().getClockWise().getAxis()`
        None => match crate::blocks::look_dir(player.location.yaw, 0.0).axis() {
            Axis::X => Axis::Z,
            _ => Axis::X,
        },
    };
    let part = Part::new(Kind::Gearbox, Orient::Axis(axis));
    let id = crate::blocks::block_id(part);
    if server::set_block(bp, &id).is_err() {
        return false;
    }
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, VERTICAL_GEARBOX, 1);
    }
    c.changed(bp, &here, &id);
    sound(bp, "minecraft:block.wood.place", 1.0, 0.8);
    true
}

/// The tree a sapling grows into (`TreeFertilizerItem`: a whole tree at once, a big one
/// where the sapling's kind has one).
fn tree_of(sapling: &str) -> Option<&'static str> {
    Some(match world::id(sapling) {
        "minecraft:oak_sapling" => "minecraft:fancy_oak",
        "minecraft:spruce_sapling" => "minecraft:mega_spruce",
        "minecraft:birch_sapling" => "minecraft:birch",
        "minecraft:jungle_sapling" => "minecraft:mega_jungle_tree",
        "minecraft:acacia_sapling" => "minecraft:acacia",
        "minecraft:dark_oak_sapling" => "minecraft:dark_oak",
        "minecraft:cherry_sapling" => "minecraft:cherry",
        "minecraft:mangrove_propagule" => "minecraft:mangrove",
        "minecraft:pale_oak_sapling" => "minecraft:pale_oak",
        _ => return None,
    })
}

fn fertilize(player: &Player, pos: BlockPos) -> bool {
    let here = server::get_block(pos);
    let Some(tree) = tree_of(&here) else { return false };
    let _ = server::set_block(pos, "minecraft:air");
    let out = server::run_command(&format!("execute in {} run place feature {tree} {} {} {}", pos.dimension.id(), pos.x, pos.y, pos.z));
    let grew = !world::is_air(&server::get_block(pos)) || out.iter().any(|l| l.contains("Placed"));
    if !grew {
        let _ = server::set_block(pos, &here);
        player.send_action_bar("§6Tree Fertilizer§7: the tree has no room to grow");
        return true;
    }
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, TREE_FERTILIZER, 1);
    }
    let _ = server::spawn_particle("minecraft:happy_villager", pos.center(), 15, Vec3 { x: 0.5, y: 0.5, z: 0.5 }, 0.0, None);
    sound(pos, "minecraft:item.bone_meal.use", 1.0, 1.0);
    true
}

/// A player's use of a gadget. True when it was one.
pub fn interact(c: &mut Create, player: &Player, hand: Hand, item: Option<&ItemStack>, block: Option<BlockPos>) -> bool {
    if hand != Hand::MainHand {
        return false;
    }
    let held = item.map(|i| i.id.as_str()).unwrap_or("");
    let here = block.map(server::get_block).unwrap_or_default();
    let hid = world::id(&here);
    let face = || server::clicked().map(|c| c.face).or_else(|| player.target_block(8.0).map(|t| t.face)).unwrap_or(Direction::Up);
    match (hid, block) {
        (DESK_BELL, Some(b)) if !player.sneaking => {
            if c.first_use(player.id) {
                ring_desk_bell(c, b);
            }
            return true;
        }
        (PECULIAR_BELL | HAUNTED_BELL, Some(b)) if !player.sneaking => {
            if c.first_use(player.id) {
                ring_bell(c, b, hid == HAUNTED_BELL);
            }
            return true;
        }
        (PLACARD, Some(b)) if !player.sneaking => {
            if c.first_use(player.id) {
                use_placard(c, player, item, b);
            }
            return true;
        }
        (ITEM_HATCH, Some(b)) => {
            if c.first_use(player.id) {
                let k = state::key(&b);
                match item {
                    // A filter (or, sneaking, any item) in hand sets what the hatch lets in;
                    // an empty hand clears it.
                    Some(h) if h.id == crate::filter::FILTER || h.id == crate::attrfilter::ATTRIBUTE_FILTER => {
                        set_hatch_filter(c, player, k, crate::filter::filter_string(Some(h)));
                    }
                    None if !player.sneaking => set_hatch_filter(c, player, k, None),
                    _ => use_hatch(player, b, c.small.hatch_filters.get(&k).cloned()),
                }
            }
            return true;
        }
        _ => {}
    }
    if held == VERTICAL_GEARBOX {
        if let Some(b) = block {
            if c.first_use(player.id) {
                place_vertical_gearbox(c, player, b, face());
            }
            return true;
        }
    }
    if held == TREE_FERTILIZER {
        if let Some(b) = block {
            if tree_of(&here).is_some() {
                if c.first_use(player.id) {
                    fertilize(player, b);
                }
                return true;
            }
        }
    }
    false
}

/// `DeskBellBlock.useWithoutItem`: a ding, and 15 from the bell for a moment.
fn ring_desk_bell(c: &mut Create, b: BlockPos) {
    sound(b, "minecraft:block.note_block.bell", 1.0, 1.6);
    let _ = server::set_redstone_output(b, 15);
    c.small.pulses.insert(state::key(&b), 20);
}

/// A bell rung by hand: a haunted one sends out its soul pulse unless still ringing.
fn ring_bell(c: &mut Create, b: BlockPos, haunted: bool) {
    let k = state::key(&b);
    if haunted {
        crate::advancements::note(&k, "haunted_bell");
        let now = server::current_tick();
        if c.small.rang.get(&k).is_some_and(|t| now < t + HAUNTED_RECHARGE) {
            return;
        }
        c.small.rang.insert(k, now);
        sound(b, "minecraft:block.bell.use", 2.0, 0.6);
        sound(b, "minecraft:particle.soul_escape", 2.0, 1.0);
        pulse(c, b, HAUNTED_DISTANCE, 20);
    } else {
        sound(b, "minecraft:block.bell.use", 2.0, 1.4);
    }
}

/// `SoulPulseEffect`: spots within `distance` where a mob could spawn in the dark are shown
/// with soul particles for a while. Block light is worked out from the lights around,
/// as far as they reach, without walls in between.
fn pulse(c: &mut Create, at: BlockPos, distance: i32, ticks: u32) {
    let mut info: HashMap<String, (u8, bool, bool)> = HashMap::new();
    let mut look = |p: BlockPos| -> (u8, bool, bool, bool) {
        let s = server::get_block(p);
        let free = world::is_passable(&s) && world::fluid(&s).is_none();
        let e = info.entry(s.clone()).or_insert_with(|| match server::get_block_info(&s) {
            Some(i) => (i.light, i.solid, i.full_cube),
            None => (0, false, false),
        });
        (e.0, e.1, e.2, free)
    };
    let reach = distance + 14;
    let mut lights: Vec<(i32, i32, i32, i32)> = Vec::new();
    for x in -reach..=reach {
        for y in -reach.min(12)..=reach.min(12) {
            for z in -reach..=reach {
                let p = BlockPos::in_dimension(at.dimension, at.x + x, at.y + y, at.z + z);
                let (light, _, _, _) = look(p);
                if light > 0 {
                    lights.push((p.x, p.y, p.z, light as i32));
                }
            }
        }
    }
    let lit = |x: i32, y: i32, z: i32| lights.iter().any(|&(lx, ly, lz, l)| l - ((lx - x).abs() + (ly - y).abs() + (lz - z).abs()) > 0);
    let mut spots = Vec::new();
    for x in -distance..=distance {
        for y in -distance..=distance {
            for z in -distance..=distance {
                if x * x + y * y + z * z > distance * distance {
                    continue;
                }
                let (px, py, pz) = (at.x + x, at.y + y, at.z + z);
                let p = BlockPos::in_dimension(at.dimension, px, py, pz);
                let (_, _, _, free) = look(p);
                if !free {
                    continue;
                }
                let (_, solid, full, _) = look(BlockPos::in_dimension(at.dimension, px, py - 1, pz));
                if !(solid && full) {
                    continue;
                }
                let (_, _, _, free_up) = look(BlockPos::in_dimension(at.dimension, px, py + 1, pz));
                if !free_up || lit(px, py, pz) {
                    continue;
                }
                spots.push((px, py, pz));
            }
        }
    }
    if !spots.is_empty() {
        c.small.souls.push((at.dimension, spots, ticks));
    }
}

/// How many spots a haunted bell last showed, for the info line.
pub fn soul_spots(c: &Create) -> usize {
    c.small.souls.iter().map(|s| s.1.len()).sum()
}

fn use_placard(c: &mut Create, player: &Player, item: Option<&ItemStack>, b: BlockPos) {
    let k = state::key(&b);
    let pl = c.small.placards.entry(k).or_default();
    match (&pl.item, item) {
        (None, Some(it)) => {
            let mut one = it.clone();
            one.count = 1;
            pl.item = Some(one.clone());
            if player.game_mode != GameMode::Creative {
                server::take_item(player.id, &it.id, 1);
            }
            sound(b, "minecraft:entity.item_frame.add_item", 1.0, 1.0);
            show_placard(c, k);
            save_placard(c, &k);
        }
        (Some(want), Some(it)) => {
            if c.small.pulses.contains_key(&k) {
                return;
            }
            // `PlacardBlock.useItemOn`: the same item (a list filter tests by its list).
            let ok = if want.id == crate::filter::FILTER { crate::filter::filter_string(Some(want)).is_some_and(|f| crate::filter::matches(&f, &it.id)) } else { want.id == it.id && want.components == it.components };
            if ok {
                sound(b, "minecraft:block.note_block.bell", 0.6, 2.0);
                let _ = server::set_redstone_output(b, 15);
                c.small.pulses.insert(k, 19);
            } else {
                sound(b, "minecraft:block.note_block.bass", 1.0, 0.6);
            }
        }
        _ => {}
    }
}

/// Hitting a placard (sneak-using it here) takes its item back.
pub fn take_placard(c: &mut Create, player: &Player, b: BlockPos) -> bool {
    let k = state::key(&b);
    let Some(pl) = c.small.placards.get_mut(&k) else { return false };
    let Some(it) = pl.item.take() else { return false };
    let _ = server::give_item(player.id, &it);
    sound(b, "minecraft:entity.item_frame.remove_item", 1.0, 1.0);
    show_placard(c, k);
    save_placard(c, &k);
    true
}

fn show_placard(c: &mut Create, k: Key) {
    let Some(pl) = c.small.placards.get_mut(&k) else { return };
    if let Some(id) = pl.display.take() {
        server::remove_entity(id);
    }
    if let Some(it) = &pl.item {
        let at = state::block_pos(&k).center();
        let comp = it.components.clone().unwrap_or_default();
        let comp = if comp.is_empty() { String::new() } else { format!(",components:{comp}") };
        let data = format!("{{Tags:[\"create_placard\"],item:{{id:\"{}\",count:1{comp}}},transformation:{{scale:[0.6f,0.6f,0.6f],translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f]}},billboard:\"vertical\"}}", it.id);
        pl.display = server::spawn_entity("minecraft:item_display", at, Some(&data)).ok();
    }
}

fn save_placard(c: &Create, k: &Key) {
    let Some(pl) = c.small.placards.get(k) else { return };
    let data = match &pl.item {
        Some(it) => format!("{}\u{1f}{}", it.id, it.components.clone().unwrap_or_default()),
        None => String::new(),
    };
    save_thing(k, "placard", data);
}

pub fn load_placard(c: &mut Create, k: Key, data: &str) {
    let item = data.split_once('\u{1f}').filter(|(id, _)| !id.is_empty()).map(|(id, comp)| {
        let s = ItemStack::new(id, 1);
        if comp.is_empty() { s } else { s.components(comp) }
    });
    // A display left from before the restart is found and dropped first.
    let at = state::block_pos(&k).center();
    for e in server::entities_near(at, 0.6) {
        if e.kind == "minecraft:item_display" && server::entity_data(e.id).is_some_and(|d| d.contains("create_placard")) {
            server::remove_entity(e.id);
        }
    }
    c.small.placards.insert(k, Placard { item, display: None });
    show_placard(c, k);
}

/// `ItemHatchBlock.useItemOn`: the held stack goes into the container behind the hatch;
/// sneaking, everything outside the hotbar does.
fn set_hatch_filter(c: &mut Create, player: &Player, k: Key, f: Option<String>) {
    match f {
        Some(f) => {
            player.send_action_bar(&format!("§6Item Hatch§7: lets in §f{}", crate::filter::show(&f)));
            save_thing(&k, "hatch", f.clone());
            c.small.hatch_filters.insert(k, f);
        }
        None => {
            if c.small.hatch_filters.remove(&k).is_some() {
                delete_thing(&k);
                player.send_action_bar("§6Item Hatch§7: lets in anything");
            }
        }
    }
}

pub fn load_hatch(c: &mut Create, k: Key, data: &str) {
    c.small.hatch_filters.insert(k, data.to_string());
}

fn use_hatch(player: &Player, b: BlockPos, filter: Option<String>) {
    let Some(target) = [Dir::Down, Dir::Up, Dir::North, Dir::South, Dir::West, Dir::East]
        .iter()
        .map(|d| {
            let (x, y, z) = d.normal();
            BlockPos::in_dimension(b.dimension, b.x + x, b.y + y, b.z + z)
        })
        .find(|p| server::container(*p).is_some())
    else {
        player.send_action_bar("§6Item Hatch§7: no container behind it");
        return;
    };
    let inv = server::inventory(player.id);
    let held = player.held_item.as_ref();
    let selected = (0..9).find(|&i| match (inv.get(i).cloned().flatten(), held) {
        (Some(s), Some(h)) => s.id == h.id && s.components == h.components,
        _ => false,
    });
    let slots: Vec<usize> = if player.sneaking { (9..36).collect() } else { selected.into_iter().collect() };
    let mut any = false;
    for i in slots {
        let Some(Some(s)) = inv.get(i).cloned() else { continue };
        if filter.as_ref().is_some_and(|f| !crate::filter::matches(f, &crate::assembly::id_of(&s))) {
            continue;
        }
        if let Ok(left) = server::insert_item(target, &s, None) {
            let put = s.count - left.as_ref().map(|l| l.count).unwrap_or(0);
            if put > 0 {
                any = true;
                let rest = left.filter(|l| l.count > 0);
                let _ = server::set_slot(player.id, i as u8, rest.as_ref());
            }
        }
    }
    if any {
        sound(b, "minecraft:block.barrel.open", 0.6, 1.4);
    }
}

/// A placard or bell went: its pulse, display and item go too. Peculiar bells over soul
/// fire become haunted (`PeculiarBellBlock.tryConvert`).
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    if world::id(old) == PLACARD && world::id(new) != PLACARD {
        if let Some(pl) = c.small.placards.remove(&k) {
            if let Some(id) = pl.display {
                server::remove_entity(id);
            }
            if let Some(it) = pl.item {
                let _ = server::drop_item(&it, pos.center());
            }
        }
        delete_thing(&k);
    }
    if world::id(new) != world::id(old) {
        c.small.pulses.remove(&k);
        c.small.rang.remove(&k);
        c.small.clocks.remove(&k);
        if world::id(old) == ITEM_HATCH && c.small.hatch_filters.remove(&k).is_some() {
            delete_thing(&k);
        }
    }
    let soul = is_soul_fire;
    if world::id(new) == PECULIAR_BELL {
        c.small.to_haunt.push(pos);
    }
    if soul(new) {
        c.small.to_haunt.push(BlockPos::in_dimension(pos.dimension, pos.x, pos.y + 1, pos.z));
    }
}

fn is_soul_fire(s: &str) -> bool {
    world::id(s) == "minecraft:soul_fire" || (world::id(s) == "minecraft:soul_campfire" && world::prop(s, "lit") != Some("false"))
}

fn haunt(pos: BlockPos) {
    if server::set_block(pos, HAUNTED_BELL).is_ok() {
        sound(pos, "minecraft:particle.soul_escape", 1.0, 0.6);
        let _ = server::spawn_particle("minecraft:soul_fire_flame", pos.center(), 20, Vec3 { x: 0.3, y: 0.3, z: 0.3 }, 0.02, None);
    }
}

/// Pulses end, soul spots glow, players holding a haunted bell see the spots near them,
/// and cuckoo clocks keep time.
pub fn tick(c: &mut Create) {
    let tick = c.tick;
    for pos in std::mem::take(&mut c.small.to_haunt) {
        let below = BlockPos::in_dimension(pos.dimension, pos.x, pos.y - 1, pos.z);
        if world::id(&server::get_block(pos)) == PECULIAR_BELL && is_soul_fire(&server::get_block(below)) {
            haunt(pos);
        }
    }
    let ended: Vec<Key> = c
        .small
        .pulses
        .iter_mut()
        .filter_map(|(k, t)| {
            *t = t.saturating_sub(1);
            (*t == 0).then_some(*k)
        })
        .collect();
    for k in ended {
        c.small.pulses.remove(&k);
        let _ = server::set_redstone_output(state::block_pos(&k), 0);
    }
    if tick % 4 == 0 {
        for (dim, spots, left) in &mut c.small.souls {
            for &(x, y, z) in spots.iter() {
                let at = Location { dimension: *dim, x: x as f64 + 0.5, y: y as f64 + 0.1, z: z as f64 + 0.5, yaw: 0.0, pitch: 0.0 };
                let _ = server::spawn_particle("minecraft:soul", at, 1, Vec3 { x: 0.1, y: 0.0, z: 0.1 }, 0.0, None);
            }
            *left = left.saturating_sub(4);
        }
        c.small.souls.retain(|s| s.2 > 0);
    }
    if tick % 8 == 0 {
        for p in crate::world::players().iter() {
            if p.held_item.as_ref().is_some_and(|i| i.id == HAUNTED_BELL) {
                let l = p.location;
                let at = BlockPos::in_dimension(l.dimension, l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32);
                pulse(c, at, HELD_DISTANCE, 8);
            }
        }
    }
    clocks(c);
}

/// The time on a clock in the overworld, as hours and minutes (`CuckooClockBlockEntity`).
fn clock_time() -> (u32, u32) {
    let day = (server::time_of_day() % 24000) as u32;
    ((day / 1000 + 6) % 24, (day % 1000) * 60 / 1000)
}

pub fn describe_clock(c: &Create, k: &Key) -> Option<String> {
    let e = c.parts.get(k)?;
    if !matches!(e.part.kind, Kind::CuckooClock | Kind::MysteriousCuckooClock) {
        return None;
    }
    if c.speed.get(k).copied().unwrap_or(0.0) == 0.0 {
        return Some("§7stopped".into());
    }
    if k.0 != 0 {
        return Some("§7the hands spin wildly".into());
    }
    let (h, m) = clock_time();
    Some(format!("§f{h:02}:{m:02}"))
}

/// `CuckooClockBlockEntity.tick`: turning clocks in the overworld put on a show at noon
/// (a pig) and at dusk (a creeper); a mysterious clock's show is a surprise that blows it up.
fn clocks(c: &mut Create) {
    let keys: Vec<(Key, bool)> = c
        .parts
        .iter()
        .filter(|(k, e)| matches!(e.part.kind, Kind::CuckooClock | Kind::MysteriousCuckooClock) && k.0 == 0)
        .map(|(k, e)| (*k, e.part.kind == Kind::MysteriousCuckooClock))
        .collect();
    if keys.is_empty() {
        return;
    }
    let (h, m) = clock_time();
    for (k, mysterious) in keys {
        if c.speed.get(&k).copied().unwrap_or(0.0) == 0.0 || !world::loaded(&k) {
            continue;
        }
        let pos = state::block_pos(&k);
        let Some((show, progress)) = c.small.clocks.get(&k).copied() else {
            let start = if h == 12 && m < 5 {
                Some(Show::Pig)
            } else if h == 18 && m > 31 && m < 36 {
                Some(Show::Creeper)
            } else {
                None
            };
            if let Some(s) = start {
                c.small.clocks.insert(k, (if mysterious { Show::Surprise } else { s }, 0));
            } else if c.tick % 32 == 0 {
                sound(pos, "minecraft:block.note_block.hat", 1.0 / 16.0, 2.0);
            } else if c.tick % 16 == 0 {
                sound(pos, "minecraft:block.note_block.hat", 1.0 / 16.0, 1.5);
            }
            continue;
        };
        let v = progress + 1;
        if v > 100 {
            // The show stays over until its hour has passed.
            if !(h == 12 && m < 5) && !(h == 18 && m > 31 && m < 36) {
                c.small.clocks.remove(&k);
            }
            continue;
        }
        c.small.clocks.insert(k, (show, v));
        let surprise = show == Show::Surprise;
        if v == 1 && show == Show::Creeper {
            // `CuckooClockBlockEntity`: the bedtime show.
            crate::advancements::note(&k, "cuckoo_clock");
        }
        if v == 1 {
            sound(pos, "minecraft:block.note_block.chime", 2.0, 0.5);
        }
        if v == 21 {
            sound(pos, "minecraft:block.note_block.chime", 2.0, 0.793701);
        }
        if surprise && v > 30 {
            let _ = server::spawn_particle("minecraft:large_smoke", pos.center(), 1, Vec3 { x: 0.3, y: 0.3, z: 0.3 }, 0.0, None);
        }
        if surprise && v == 40 {
            sound(pos, "minecraft:entity.tnt.primed", 1.0, 1.0);
        }
        let step = if surprise { 3 } else { 15 };
        let mut phase = 30;
        while phase <= 60 {
            if v == phase - step / 3 {
                sound(pos, "minecraft:block.chest.open", 1.0 / 16.0, 2.0);
            }
            if v == phase {
                if show == Show::Pig {
                    sound(pos, "minecraft:entity.pig.ambient", 0.25, 1.0);
                } else {
                    sound(pos, "minecraft:entity.creeper.hurt", 0.25, 3.0);
                }
            }
            if v == phase + step / 3 {
                sound(pos, "minecraft:block.chest.close", 1.0 / 16.0, 2.0);
            }
            phase += step;
        }
        if surprise && v == 50 {
            let _ = server::set_block(pos, "minecraft:air");
            c.remove_part(k);
            c.small.clocks.remove(&k);
            server::explode(pos.center(), 3.0, false, true);
        }
    }
}

/// Starts a clock's show now, for operators and tests.
pub fn start_show(c: &mut Create, k: Key) -> bool {
    let Some(e) = c.parts.get(&k) else { return false };
    let show = match e.part.kind {
        Kind::MysteriousCuckooClock => Show::Surprise,
        Kind::CuckooClock => Show::Pig,
        _ => return false,
    };
    c.small.clocks.insert(k, (show, 0));
    true
}
