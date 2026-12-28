//! Create's processing machines (phase 3): crushing wheels, the basin with its mixer and
//! press, and the blaze burner that heats it.
//!
//! Basins and burners are plain blocks; what they hold lives here, as a block entity
//! would in Create, and is kept in the plugin's database.

use crate::data;
use crate::kinetics::{Axis, Dir, Kind, Pos};
use crate::machines::{STACK, drop_stacks, inside, item_entities, replace_item};
use crate::plugin::Create;
use crate::recipes::{self, Basin as Recipe, Craft, Heat};
use crate::state::{self, Key, KeyMap, Stack};
use crate::store::{self, Table};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::OnceLock;

/// A basin's tanks hold 1000 mB each (`SmartFluidTankBehaviour`, two in, two out).
pub const TANK: u32 = 1000;
const SLOTS: usize = 9;

pub const BASIN: &str = "create:basin";
pub const BURNER: &str = "create:blaze_burner";
pub const BURNER_KINDLED: &str = "create:blaze_burner_kindled";
pub const BURNER_SEETHING: &str = "create:blaze_burner_seething";
pub const EMPTY_BURNER: &str = "create:empty_blaze_burner";
pub const LIT_BURNER: &str = "create:lit_blaze_burner";
pub const LIT_SOUL_BURNER: &str = "create:lit_blaze_burner_soul";

/// What a basin holds (`BasinBlockEntity`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Basin {
    pub inputs: Vec<Stack>,
    pub outputs: Vec<Stack>,
    pub fluids_in: Vec<(String, u32)>,
    pub fluids_out: Vec<(String, u32)>,
}

/// A blaze burner's fuel (`BlazeBurnerBlockEntity`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Burner {
    /// 0 none, 1 normal fuel, 2 special (blaze cake), 3 creative (the creative blaze cake:
    /// `burn` then holds the heat it keeps, 0 smouldering, 1 kindled, 2 seething).
    pub fuel: u8,
    pub burn: i32,
}

/// The block between two crushing wheels (`CrushingWheelControllerBlockEntity`).
#[derive(Clone, Debug, Default)]
pub struct Crusher {
    pub input: Option<Stack>,
    pub outputs: Vec<Stack>,
    pub remaining: f32,
    pub applied: bool,
    /// Items it threw out, which fall through without being crushed again.
    pub bypass: HashSet<i32>,
}

pub const CREATIVE_CAKE: &str = "create:creative_blaze_cake";

// `BlazeBurnerBlockEntity` constants.
const MAX_HEAT_CAPACITY: i32 = 10000;
const INSERTION_THRESHOLD: i32 = 500;

/// How hot a block makes a basin above it (`BlazeBurnerBlock.HeatLevel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeatLevel {
    None,
    Smouldering,
    Fading,
    Kindled,
    Seething,
}

/// `HeatCondition.testBlazeBurner`.
pub fn heat_ok(need: Heat, have: HeatLevel) -> bool {
    match need {
        Heat::Superheated => have == HeatLevel::Seething,
        Heat::Heated => have >= HeatLevel::Fading,
        Heat::None => true,
    }
}

/// A burner that stays at one heat for good, as with creative blaze cakes (rig.rs).
pub fn keep_hot(c: &mut Create, k: Key, heat: i32) -> bool {
    let Some(b) = c.burners.get_mut(&k) else { return false };
    *b = Burner { fuel: 3, burn: heat };
    show_burner(c, k);
    true
}

impl Burner {
    /// `BlazeBurnerBlockEntity.getHeatLevel`.
    pub fn heat(&self) -> HeatLevel {
        match self.fuel {
            3 => [HeatLevel::Smouldering, HeatLevel::Kindled, HeatLevel::Seething][self.burn.clamp(0, 2) as usize],
            2 => HeatLevel::Seething,
            1 if (self.burn as f64) / (MAX_HEAT_CAPACITY as f64) < 0.0125 => HeatLevel::Fading,
            1 => HeatLevel::Kindled,
            _ => HeatLevel::Smouldering,
        }
    }

    /// The block that shows this heat.
    fn block(&self) -> &'static str {
        match self.heat() {
            HeatLevel::Seething => BURNER_SEETHING,
            HeatLevel::Kindled | HeatLevel::Fading => BURNER_KINDLED,
            _ => BURNER,
        }
    }

    /// `tryUpdateFuel` for a player's item: whether it was taken.
    pub fn add_fuel(&mut self, item: &str) -> bool {
        // `BlazeBurnerBlockEntity.applyCreativeFuel`: the creative cake keeps it burning for
        // good, each one going on to the next heat.
        if item == CREATIVE_CAKE {
            if self.fuel == 3 {
                self.burn = (self.burn + 1) % 3;
            } else {
                self.fuel = 3;
                self.burn = 1;
            }
            return true;
        }
        if self.fuel == 3 {
            return false;
        }
        let Some((fuel, mut time)) = fuel_of(item) else { return false };
        if fuel < self.fuel {
            return false;
        }
        if fuel == self.fuel {
            if self.burn <= INSERTION_THRESHOLD {
                time += self.burn;
            } else {
                return false;
            }
        }
        self.fuel = fuel;
        self.burn = time;
        true
    }

    /// One tick of burning (`BlazeBurnerBlockEntity.tick`).
    fn tick(&mut self) {
        if self.fuel == 3 {
            return;
        }
        if self.burn > 0 {
            self.burn -= 1;
        }
        if self.burn > 0 {
            return;
        }
        if self.fuel == 2 {
            self.fuel = 1;
            self.burn = MAX_HEAT_CAPACITY / 2;
        } else {
            self.fuel = 0;
        }
    }
}

/// A burner's fuel: (1 normal or 2 special, burn ticks). Normal fuel is anything a furnace
/// burns, for as long as a furnace burns it.
pub fn fuel_of(item: &str) -> Option<(u8, i32)> {
    if item == "create:blaze_cake" {
        return Some((2, 3200));
    }
    let id = item.trim_start_matches("minecraft:");
    if !item.starts_with("minecraft:") {
        return None;
    }
    let t = match id {
        "lava_bucket" => 20000,
        "coal_block" => 16000,
        "dried_kelp_block" => 4001,
        "blaze_rod" => 2400,
        "coal" | "charcoal" => 1600,
        "boat" => 1200,
        "bamboo_mosaic" | "scaffolding" => 50,
        "stick" | "bamboo" => 100,
        _ if id.ends_with("_log") || id.ends_with("_wood") || id.ends_with("_stem") || id.ends_with("_hyphae") || id.ends_with("_planks") => 300,
        _ if id.ends_with("_boat") || id.ends_with("_raft") => 1200,
        _ if id.ends_with("_slab") && !id.contains("stone") && !id.contains("brick") => 150,
        _ if id.ends_with("_stairs") || id.ends_with("_fence") || id.ends_with("_fence_gate") || id.ends_with("_trapdoor") || id.ends_with("_pressure_plate") => 300,
        _ if id.ends_with("_door") && !id.starts_with("iron") && !id.contains("copper") => 200,
        _ if id.ends_with("_sapling") || id.ends_with("_button") || id.ends_with("_carpet") || id.ends_with("_wool") => 100,
        "crafting_table" | "bookshelf" | "chest" | "trapped_chest" | "barrel" | "lectern" | "composter" | "note_block" | "jukebox" | "loom" | "cartography_table" | "fletching_table" | "smithing_table" | "daylight_detector" => 300,
        "bow" | "crossbow" | "fishing_rod" | "ladder" => 300,
        _ => return None,
    };
    Some((1, t))
}

// ---------------------------------------------------------------- what is stored

fn stacks(v: &[Stack]) -> String {
    listed(v.iter().map(|s| (s.id.as_str(), s.count)))
}
/// `id*count,id*count`. (Put together by hand: a basin is written out several times a second, and
/// `format!` takes many times as long.)
fn listed<'a>(v: impl Iterator<Item = (&'a str, u32)>) -> String {
    let mut out = String::with_capacity(64);
    for (id, n) in v {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(id);
        out.push('*');
        out.push_str(&n.to_string());
    }
    out
}
fn parse_stacks(s: &str) -> Vec<Stack> {
    s.split(',')
        .filter_map(|x| {
            let (id, n) = x.rsplit_once('*')?;
            Some(Stack { id: id.to_string(), count: n.parse().ok()? })
        })
        .collect()
}
fn fluids(v: &[(String, u32)]) -> String {
    listed(v.iter().map(|(f, a)| (f.as_str(), *a)))
}
fn parse_fluids(s: &str) -> Vec<(String, u32)> {
    parse_stacks(s).into_iter().map(|s| (s.id, s.count)).collect()
}

impl Basin {
    pub fn encode(&self) -> String {
        [stacks(&self.inputs), stacks(&self.outputs), fluids(&self.fluids_in), fluids(&self.fluids_out)].join("|")
    }
    pub fn decode(s: &str) -> Basin {
        let mut p = s.split('|');
        let mut next = || p.next().unwrap_or("");
        Basin { inputs: parse_stacks(next()), outputs: parse_stacks(next()), fluids_in: parse_fluids(next()), fluids_out: parse_fluids(next()) }
    }
    pub fn is_empty(&self) -> bool {
        self.inputs.is_empty() && self.outputs.is_empty() && self.fluids_in.is_empty() && self.fluids_out.is_empty()
    }
}

pub fn init() -> Result<(), String> {
    db::batch(
        "CREATE TABLE IF NOT EXISTS things (
            dim INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL,
            kind TEXT NOT NULL, data TEXT NOT NULL DEFAULT '',
            PRIMARY KEY (dim, x, y, z)
        )",
    )
}

fn save(k: &Key, kind: &str, data: String) {
    store::put(Table::Things, k, kind.to_string(), data);
}

fn delete(k: &Key) {
    store::delete(Table::Things, k);
}

pub(crate) fn save_thing(k: &Key, kind: &str, data: String) {
    save(k, kind, data);
}
pub(crate) fn delete_thing(k: &Key) {
    delete(k);
}

pub fn save_basin(k: &Key, b: &Basin) {
    save(k, "basin", b.encode());
}
fn save_burner(k: &Key, b: &Burner) {
    save(k, "burner", format!("{}|{}", b.fuel, b.burn));
}

/// Loads basins and burners into the plugin.
pub fn load(c: &mut Create) -> Result<(), String> {
    let rows = db::query("SELECT dim, x, y, z, kind, data FROM things", &[])?;
    for r in &rows.rows {
        let n = |i: usize| r[i].as_i64().unwrap_or(0) as i32;
        let k = (n(0) as u8, Pos::new(n(1), n(2), n(3)));
        if let Some(kind) = r[4].as_str() {
            load_one(c, k, kind, r[5].as_str().unwrap_or(""));
        }
    }
    Ok(())
}

/// The saved row of one place.
pub fn saved(k: &Key) -> Option<(String, String)> {
    if let Some(row) = store::waiting(Table::Things, k) {
        return Some(row);
    }
    let r = db::query(
        "SELECT kind, data FROM things WHERE dim = ? AND x = ? AND y = ? AND z = ?",
        &[(k.0 as i64).into(), (k.1.x as i64).into(), (k.1.y as i64).into(), (k.1.z as i64).into()],
    )
    .ok()?;
    let r = r.rows.first()?;
    Some((r[0].as_str()?.to_string(), r[1].as_str().unwrap_or("").to_string()))
}

/// Takes one saved row into the plugin.
pub fn load_one(c: &mut Create, k: Key, kind: &str, data: &str) {
    match kind {
        "basin" => {
            c.basins.insert(k, Basin::decode(data));
        }
        "deployer" => {
            c.deployers.insert(k, crate::deployer::load_deployer(data));
        }
        "ejector" => {
            c.ejectors.insert((k.0.wrapping_sub(100), k.1), crate::ejector::load_ejector(data));
        }
        "funnel" => {
            c.funnels.insert(k, crate::funnel::load_funnel(data));
        }
        "chute" => {
            c.chutes.insert(k, crate::chute::load_chute(data));
        }
        "belt" => {
            if let Some(b) = crate::belt::load_belt(data) {
                crate::belt::insert(c, k, b);
            }
        }
        "tunnel" => {
            c.tunnels.insert(k, crate::tunnel::load(data));
        }
        "arm" => crate::arm::load(c, k, data),
        "vault" => {
            if let Some(v) = crate::vault::load_vault(data) {
                crate::vault::insert(c, k, v);
            }
        }
        "depot" => {
            c.depots.insert(k, crate::deployer::load_depot(data));
        }
        kind @ ("pipe" | "tank" | "spout" | "drain" | "valve" | "hose") => crate::fluids::load(c, k, kind, data),
        "engine" => crate::steam::load(c, k),
        "sequencer" => crate::sequencer::load(c, k, data),
        "crafter" => crate::crafter::load(c, k, data),
        "gadget" => crate::redstone::load(c, k, data),
        "whistle" => crate::whistle::load(c, k, data),
        "piston" => crate::piston::load(c, k, data),
        "bearing" => crate::bearing::load(c, k, data),
        "pulley" => crate::pulley::load(c, k, data),
        "glue" => crate::contraption::load_glue(c, k, data),
        "controls" => crate::contraption::load_controls_filter(k, data),
        kind @ ("ccrate" | "ctank") => crate::creative::load(c, k, kind, data),
        "lectern" => crate::controller::load_lectern(k, data),
        "chassis" => crate::contraption::load_chassis(c, k, data),
        "nixie" => crate::nixie::load(c, k, data),
        "seat" => crate::seat::load(c, k),
        "placard" => crate::gadgets::load_placard(c, k, data),
        "packager" => crate::packages::load(c, k, data),
        "linked" => crate::logistics::load(c, k, data),
        "conveyor" => crate::chainconv::load_conveyor(c, k, data),
        "frogport" => crate::chainconv::load_frog(c, k, data),
        "interface" => crate::interfaces::load(c, k, data),
        "diode" => crate::diodes::load(c, k, data),
        "shop" => crate::shops::load(c, k, data),
        "copper" => crate::copper::load(c, k),
        "hatch" => crate::gadgets::load_hatch(c, k, data),
        "toolbox" => crate::toolbox::load(c, k),
        "schematicannon" => crate::schematic::load(c, k, data),
        "elevator" => crate::elevator::load(c, k, data),
        "backtank" => crate::diving::load(c, k, data),
        "contact" => crate::elevator::load_contact(c, k),
        "cart_assembler" => crate::cart::load(c, k, data),
        "display_link" => crate::display::load_link(c, k, data),
        "board" => crate::display::load_board(c, k, data),
        "station" => crate::train::load_station(c, k, data),
        "portal" => crate::portal::load(k, data),
        "signal" => crate::train::load_signal(c, k),
        "track_observer" => crate::train::load_observer(c, k),
        "burner" => {
            let (f, b) = data.split_once('|').unwrap_or(("0", "0"));
            c.burners.insert(k, Burner { fuel: f.parse().unwrap_or(0), burn: b.parse().unwrap_or(0) });
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- blocks coming and going

pub fn is_burner(id: &str) -> bool {
    matches!(id, BURNER | BURNER_KINDLED | BURNER_SEETHING)
}

/// A block changed: keep basins and burners in step with the world.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (old, new) = (world::id(old), world::id(new));
    if old == BASIN && new != BASIN {
        if let Some(b) = c.basins.remove(&k) {
            let mut all = b.inputs;
            all.extend(b.outputs);
            drop_stacks(&all.iter().map(|s| (s.id.clone(), s.count)).collect::<Vec<_>>(), pos.center());
        }
        delete(&k);
    }
    if new == BASIN && !c.basins.contains_key(&k) {
        c.basins.insert(k, Basin::default());
        save_basin(&k, &Basin::default());
    }
    if is_burner(old) && !is_burner(new) {
        c.burners.remove(&k);
        delete(&k);
    }
    if is_burner(new) && !c.burners.contains_key(&k) {
        let b = match new {
            BURNER_SEETHING => Burner { fuel: 2, burn: 3200 },
            BURNER_KINDLED => Burner { fuel: 1, burn: 1600 },
            _ => Burner::default(),
        };
        c.burners.insert(k, b);
        save_burner(&k, &b);
    }
}

/// How hot the block under a basin makes it (`BasinBlockEntity.getHeatLevelOf`).
pub fn heat_under(c: &Create, basin: &Key) -> HeatLevel {
    let below = (basin.0, basin.1.add(0, -1, 0));
    if let Some(b) = c.burners.get(&below) {
        return b.heat();
    }
    let s = server::get_block(state::block_pos(&below));
    let id = world::id(&s);
    let lit = world::prop(&s, "lit") != Some("false");
    // `AllBlockTags.PASSIVE_BOILER_HEATERS`.
    match id {
        "minecraft:fire" | "minecraft:soul_fire" | "minecraft:lava" | "minecraft:magma_block" | LIT_BURNER | LIT_SOUL_BURNER => HeatLevel::Smouldering,
        "minecraft:campfire" | "minecraft:soul_campfire" if lit => HeatLevel::Smouldering,
        _ => HeatLevel::None,
    }
}

// ---------------------------------------------------------------- players

/// The fluid a bucket item holds, and the bucket it is made from.
fn bucket_fluid(item: &str) -> Option<&'static str> {
    match item {
        "minecraft:water_bucket" => Some("minecraft:water"),
        "minecraft:lava_bucket" => Some("minecraft:lava"),
        "minecraft:milk_bucket" => Some("create:milk"),
        _ => None,
    }
}
fn fluid_bucket(fluid: &str) -> Option<&'static str> {
    match fluid {
        "minecraft:water" => Some("minecraft:water_bucket"),
        "minecraft:lava" => Some("minecraft:lava_bucket"),
        "create:milk" => Some("minecraft:milk_bucket"),
        _ => None,
    }
}

/// Puts fluid into two tanks of `TANK` each; returns what did not fit.
pub fn fill(tanks: &mut Vec<(String, u32)>, fluid: &str, mut amount: u32) -> u32 {
    for t in tanks.iter_mut().filter(|t| t.0 == fluid) {
        let put = (TANK - t.1.min(TANK)).min(amount);
        t.1 += put;
        amount -= put;
    }
    while amount > 0 && tanks.len() < 2 {
        let put = amount.min(TANK);
        tanks.push((fluid.to_string(), put));
        amount -= put;
    }
    amount
}

fn give(player: &Player, id: &str, mut n: u32) {
    while n > 0 {
        let c = n.min(STACK);
        if player.give(id, c as u8).is_err() {
            let _ = server::drop_item(&crate::assembly::stack(id, c as u8), player.location);
        }
        n -= c;
    }
}

/// Swaps one of the held item for another (a bucket filled or emptied).
fn swap_held(player: &Player, from: &str, to: &str) {
    if player.game_mode == GameMode::Creative {
        return;
    }
    server::take_item(player.id, from, 1);
    give(player, to, 1);
}

/// `BasinBlock.useItemOn`: buckets fill or empty its tanks; an empty hand takes what it holds.
pub fn use_basin(c: &mut Create, player: &Player, k: Key, held: &str) -> bool {
    let Some(b) = c.basins.get_mut(&k) else { return false };
    let at = state::block_pos(&k).center();
    if let Some(fluid) = bucket_fluid(held) {
        let mut tanks = b.fluids_in.clone();
        if fill(&mut tanks, fluid, TANK) != 0 {
            return true;
        }
        b.fluids_in = tanks;
        swap_held(player, held, "minecraft:bucket");
        server::play_sound(if fluid == "minecraft:lava" { "minecraft:item.bucket.empty_lava" } else { "minecraft:item.bucket.empty" }, at, 1.0, 1.0, None);
    } else if held == "minecraft:bucket" {
        // Outputs first, then inputs: a full bucket's worth of a fluid a bucket can hold.
        let take = |tanks: &mut Vec<(String, u32)>| -> Option<&'static str> {
            let i = tanks.iter().position(|t| t.1 >= TANK && fluid_bucket(&t.0).is_some())?;
            let filled = fluid_bucket(&tanks[i].0);
            tanks[i].1 -= TANK;
            if tanks[i].1 == 0 {
                tanks.remove(i);
            }
            filled
        };
        let filled = take(&mut b.fluids_out).or_else(|| take(&mut b.fluids_in));
        let Some(filled) = filled else { return true };
        swap_held(player, held, filled);
        server::play_sound("minecraft:item.bucket.fill", at, 1.0, 1.0, None);
    } else if held.is_empty() {
        let mut taken = std::mem::take(&mut b.outputs);
        taken.extend(std::mem::take(&mut b.inputs));
        for s in &taken {
            give(player, &s.id, s.count);
        }
        if !taken.is_empty() {
            server::play_sound("minecraft:entity.item.pickup", player.location, 0.2, 1.0, Some(player.id));
        }
    } else {
        return false;
    }
    let b = c.basins[&k].clone();
    save_basin(&k, &b);
    true
}

/// Fuel into a blaze burner (`BlazeBurnerBlock.useItemOn`).
pub fn use_burner(c: &mut Create, player: &Player, k: Key, held: &str) -> bool {
    let Some(b) = c.burners.get_mut(&k) else { return false };
    if held.is_empty() || !b.add_fuel(held) {
        return false;
    }
    let b = *b;
    if player.game_mode != GameMode::Creative && held != CREATIVE_CAKE {
        if held == "minecraft:lava_bucket" {
            swap_held(player, held, "minecraft:bucket");
        } else {
            server::take_item(player.id, held, 1);
        }
    }
    let pos = state::block_pos(&k);
    server::play_sound(if b.fuel == 2 { "minecraft:entity.blaze.shoot" } else { "minecraft:entity.blaze.ambient" }, pos.center(), 0.5, 1.0, None);
    show_burner(c, k);
    true
}

/// Lighting and putting out an empty blaze burner (`BlazeBurnerBlock.useItemOn` with flint
/// and steel, `LitBlazeBurnerBlock.useItemOn`): flint and steel lights it, soul sand or soil
/// turns the flame blue, a shovel puts it out. True when it was one of these. (Flint gives
/// plugins no way to wear a held tool, so the flint and steel or shovel takes no damage.)
pub fn use_lit_burner(pos: BlockPos, held: &str, here: &str) -> bool {
    let id = world::id(here);
    let at = pos.center();
    match (id, held) {
        (EMPTY_BURNER, "minecraft:flint_and_steel") => {
            let _ = server::set_block(pos, LIT_BURNER);
            server::play_sound("minecraft:item.flintandsteel.use", at, 1.0, 1.0, None);
            true
        }
        (LIT_BURNER, "minecraft:soul_sand" | "minecraft:soul_soil") => {
            let _ = server::set_block(pos, LIT_SOUL_BURNER);
            server::play_sound("minecraft:block.soul_sand.place", at, 1.0, 1.0, None);
            true
        }
        (LIT_BURNER | LIT_SOUL_BURNER, h) if h.ends_with("_shovel") => {
            let _ = server::set_block(pos, EMPTY_BURNER);
            server::play_sound("minecraft:block.fire.extinguish", at, 0.5, 2.0, None);
            true
        }
        _ => false,
    }
}

/// An empty blaze burner used on a blaze catches it (`BlazeBurnerBlockItem.interactLivingEntity`).
pub fn catch_blaze(player: &Player, entity: &Entity, held: &str) -> bool {
    if held != EMPTY_BURNER || entity.kind != "minecraft:blaze" {
        return false;
    }
    if !server::remove_entity(entity.id) {
        return false;
    }
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, EMPTY_BURNER, 1);
    }
    give(player, BURNER, 1);
    server::play_sound("minecraft:entity.blaze.hurt", entity.location, 1.0, 1.0, None);
    true
}

/// A burner's fuel changed: keep it, and show its heat.
pub fn burner_changed(c: &mut Create, k: Key) {
    show_burner(c, k);
}

/// Puts the block that shows a burner's heat in place.
fn show_burner(c: &mut Create, k: Key) {
    let Some(b) = c.burners.get(&k).copied() else { return };
    save_burner(&k, &b);
    let pos = state::block_pos(&k);
    let now = server::get_block(pos);
    if world::id(&now) != b.block() {
        let _ = server::set_block(pos, b.block());
    }
}

// ---------------------------------------------------------------- each tick

pub fn tick(c: &mut Create) {
    // Burners burn.
    let keys: Vec<Key> = c.burners.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let b = c.burners.get_mut(&k).unwrap();
        if b.fuel == 0 {
            continue;
        }
        let before = b.block();
        b.tick();
        let after = b.block();
        if before != after || c.tick % 100 == 0 {
            show_burner(c, k);
        }
    }
    // Items thrown into basins (`BasinBlock.updateEntityAfterFallOn`), and outputs into a
    // container below.
    // (Each basin every fourth tick, and not all of them in the same.)
    let keys: Vec<Key> = c.basins.keys().filter(|k| c.tick.wrapping_add(crate::plugin::hash(k)) % 4 == 0).copied().collect();
    for k in keys {
        if world::loaded(&k) {
            basin_items(c, k);
        }
    }
    crushers(c);
}

fn insert(slots: &mut Vec<Stack>, id: &str, mut n: u32) -> u32 {
    for s in slots.iter_mut().filter(|s| s.id == id) {
        let put = (STACK - s.count.min(STACK)).min(n);
        s.count += put;
        n -= put;
    }
    while n > 0 && slots.len() < SLOTS {
        let put = n.min(STACK);
        slots.push(Stack { id: id.to_string(), count: put });
        n -= put;
    }
    n
}

fn basin_items(c: &mut Create, k: Key) {
    let pos = state::block_pos(&k);
    let above = pos.offset(0, 1, 0);
    let mut changed = false;
    let b = c.basins.get_mut(&k).unwrap();
    for it in item_entities(above.center(), 1.2) {
        if !inside(&it.at, &above, -0.01) {
            continue;
        }
        let mut copy = b.inputs.clone();
        let left = insert(&mut copy, &it.item, it.count);
        if left == it.count {
            continue;
        }
        b.inputs = copy;
        replace_item(&it, left, &[]);
        changed = true;
    }
    // A container right below takes the outputs, as a hopper pulling would.
    let below = pos.offset(0, -1, 0);
    if let Some(first) = b.outputs.first().cloned() {
        if let Some(slots) = server::container(below) {
            let target = slots
                .iter()
                .position(|s| s.as_ref().is_some_and(|s| s.id == first.id && (s.count as u32) < STACK))
                .or_else(|| slots.iter().position(|s| s.is_none()));
            if let Some(slot) = target {
                let count = slots[slot].as_ref().map(|s| s.count).unwrap_or(0) + 1;
                if server::set_container_slot(below, slot as u32, Some(&crate::assembly::stack(&first.id, count))).is_ok() {
                    let out = &mut b.outputs[0];
                    out.count -= 1;
                    if out.count == 0 {
                        b.outputs.remove(0);
                    }
                    changed = true;
                }
            }
        }
    }
    if changed {
        save_basin(&k, b);
    }
}

// ---------------------------------------------------------------- basin recipes

/// What a basin machine makes: the mixer mixes (and makes shapeless crafting recipes), the
/// press compacts (and packs full crafting grids).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mode {
    Mixing,
    Compacting,
}

/// Create's own crafting recipes that fill a grid with one item (9 zinc ingots into a block).
fn create_packing() -> &'static [Recipe] {
    static P: OnceLock<Vec<Recipe>> = OnceLock::new();
    P.get_or_init(|| {
        let mut out = Vec::new();
        for r in data::CRAFTING {
            let Craft::Shaped { name, pattern, keys, result, count } = r else { continue };
            let n = pattern.len();
            if !(n == 2 || n == 3) || pattern.iter().any(|row| row.len() != n) {
                continue;
            }
            let cells: HashSet<char> = pattern.iter().flat_map(|r| r.chars()).collect();
            if cells.len() != 1 || cells.contains(&' ') || keys.len() != 1 || keys[0].1.starts_with('#') {
                continue;
            }
            let item: &'static [&'static str] = Box::leak(Box::new([keys[0].1]));
            let items: &'static [(&'static [&'static str], u8)] = Box::leak(Box::new([(item, (n * n) as u8)]));
            let results: &'static [recipes::Out] = Box::leak(Box::new([recipes::Out { item: result, count: *count, chance: 1.0 }]));
            out.push(Recipe { name, items, fluids: &[], heat: Heat::None, results, fluid_results: &[] });
        }
        out
    })
}

fn candidates(mode: Mode) -> impl Iterator<Item = &'static Recipe> {
    let (a, b, cc): (&'static [Recipe], &'static [Recipe], &'static [Recipe]) = match mode {
        Mode::Mixing => (data::MIXING, data::SHAPELESS, &[]),
        Mode::Compacting => (data::COMPACTING, data::PACKING, create_packing()),
    };
    a.iter().chain(b.iter()).chain(cc.iter())
}

/// Takes a recipe's ingredients out of a basin's contents (or only checks, on a copy).
fn take(b: &mut Basin, r: &Recipe) -> bool {
    for &(accepted, n) in r.items {
        let mut need = n as u32;
        for s in b.inputs.iter_mut().filter(|s| accepted.contains(&s.id.as_str())) {
            let t = s.count.min(need);
            s.count -= t;
            need -= t;
        }
        if need > 0 {
            return false;
        }
        b.inputs.retain(|s| s.count > 0);
    }
    for &(fluid, amount) in r.fluids {
        let mut need = amount;
        for t in b.fluids_in.iter_mut().filter(|t| t.0 == fluid) {
            let d = t.1.min(need);
            t.1 -= d;
            need -= d;
        }
        if need > 0 {
            return false;
        }
        b.fluids_in.retain(|t| t.1 > 0);
    }
    true
}

/// `BasinRecipe.apply`: a recipe whose ingredients and heat are there and whose results
/// fit; the most ingredients first (`getMatchingRecipes` sorts so).
pub fn find(c: &Create, basin: &Key, mode: Mode) -> Option<&'static Recipe> {
    let b = c.basins.get(basin)?;
    if b.inputs.is_empty() && b.fluids_in.is_empty() {
        return None;
    }
    let heat = heat_under(c, basin);
    // The same things in it at the same heat make the same recipe. Machines ask for as long as
    // they work or wait, and trying every recipe takes a while.
    let known = c.basin_recipes.borrow().get(&(*basin, mode)).filter(|k| k.0 == *b && k.1 == heat).map(|k| k.2);
    if let Some(r) = known {
        return r;
    }
    let mut found: Vec<&'static Recipe> = candidates(mode)
        .filter(|r| heat_ok(r.heat, heat))
        .filter(|r| {
            let mut copy = b.clone();
            take(&mut copy, r) && fits(&copy, r)
        })
        .collect();
    found.sort_by_key(|r| std::cmp::Reverse(r.items.iter().map(|i| i.1 as usize).sum::<usize>() + r.fluids.len()));
    let found = found.first().copied();
    let mut known = c.basin_recipes.borrow_mut();
    if known.len() > 4096 {
        known.clear();
    }
    known.insert((*basin, mode), (b.clone(), heat, found));
    found
}

/// Whether every result would fit in the outputs (`acceptOutputs` simulated).
fn fits(b: &Basin, r: &Recipe) -> bool {
    let mut out = b.outputs.clone();
    let mut tanks = b.fluids_out.clone();
    r.results.iter().all(|o| insert(&mut out, o.item, o.count as u32) == 0) && r.fluid_results.iter().all(|&(f, a)| fill(&mut tanks, f, a) == 0)
}

/// Makes the recipe once in the basin: true when it did.
pub fn apply(c: &mut Create, basin: &Key, r: &'static Recipe) -> bool {
    let heat = heat_under(c, basin);
    if !heat_ok(r.heat, heat) {
        return false;
    }
    let mut rolled = Vec::new();
    for o in r.results {
        if o.chance >= 1.0 || c.random() < o.chance {
            rolled.push((o.item, o.count as u32));
        }
    }
    let Some(b) = c.basins.get_mut(basin) else { return false };
    let mut next = b.clone();
    if !take(&mut next, r) || !fits(&next, r) {
        return false;
    }
    for (item, n) in rolled {
        insert(&mut next.outputs, item, n);
    }
    for &(f, a) in r.fluid_results {
        fill(&mut next.fluids_out, f, a);
    }
    *b = next.clone();
    save_basin(basin, &next);
    true
}

// ---------------------------------------------------------------- mixer

/// `MechanicalMixerBlockEntity.tick`. The basin is two blocks below; the mixer needs medium
/// speed (30 RPM, `SpeedLevel.MEDIUM`).
pub fn mixer(c: &mut Create, k: Key, speed: f32) {
    let basin = (k.0, k.1.add(0, -2, 0));
    let speed = speed.abs();
    let fast_enough = speed >= 30.0;
    let has_basin = c.basins.contains_key(&basin);
    let e = c.parts.get_mut(&k).unwrap();
    let st = &mut e.st;
    if st.running && st.run_ticks >= 40 {
        st.running = false;
        st.run_ticks = 0;
    }
    if !st.running {
        // `updateBasin`, now and then.
        if !fast_enough || !has_basin || (c.tick + k.1.x as u64) % 4 != 0 {
            return;
        }
        if find(c, &basin, Mode::Mixing).is_none() {
            return;
        }
        let st = &mut c.parts.get_mut(&k).unwrap().st;
        st.running = true;
        st.run_ticks = 0;
        st.progress = -1;
        return;
    }
    if !has_basin {
        st.run_ticks = 40;
        return;
    }
    if speed == 0.0 || !fast_enough {
        if st.run_ticks < 20 {
            st.run_ticks = 40 - st.run_ticks;
        } else if st.run_ticks == 20 {
            st.run_ticks += 1;
        }
    }
    if st.run_ticks == 20 && fast_enough {
        if st.progress < 0 {
            let Some(r) = find(c, &basin, Mode::Mixing) else {
                c.parts.get_mut(&k).unwrap().st.run_ticks = 21;
                return;
            };
            let t = recipe_time(r);
            let recipe_speed = if t != 0 { t as f32 / 100.0 } else { 1.0 };
            // `Mth.log2` of an int is the floor of its base-2 logarithm.
            let log = ((512.0 / speed) as i32).max(1).ilog2() as i32;
            let ticks = (log * (recipe_speed * 15.0).ceil() as i32 + 1).max(1);
            let pos = state::block_pos(&k);
            if !c.basins[&basin].fluids_in.is_empty() {
                server::play_sound("minecraft:block.bubble_column.whirlpool_ambient", pos.center(), 0.75, if speed < 65.0 { 0.75 } else { 1.5 }, None);
            }
            c.parts.get_mut(&k).unwrap().st.progress = ticks;
        } else {
            let st = &mut c.parts.get_mut(&k).unwrap().st;
            st.progress -= 1;
            if st.progress == 0 {
                st.run_ticks += 1;
                st.progress = -1;
                if let Some(r) = find(c, &basin, Mode::Mixing) {
                    if apply(c, &basin, r) {
                        crate::advancements::note(&k, "mechanical_mixer");
                        spill(c, &basin);
                        // Continue mixing (`continueWithPreviousRecipe`).
                        if find(c, &basin, Mode::Mixing).is_some_and(|n| std::ptr::eq(n, r)) {
                            c.parts.get_mut(&k).unwrap().st.run_ticks = 20;
                        }
                    }
                }
            }
        }
    }
    let st = &mut c.parts.get_mut(&k).unwrap().st;
    if st.run_ticks != 20 {
        st.run_ticks += 1;
    }
    if st.run_ticks == 20 && c.tick % 5 == 0 {
        spill(c, &basin);
    }
}

/// The processing time a basin recipe asks for: none of the generated ones set it.
fn recipe_time(_r: &Recipe) -> u32 {
    0
}

fn spill(c: &Create, basin: &Key) {
    let Some(b) = c.basins.get(basin) else { return };
    let at = state::block_pos(basin).center().offset(0.0, 0.4, 0.0);
    if let Some(s) = b.inputs.first().or(b.outputs.first()) {
        let _ = server::spawn_particle(&format!("minecraft:item{{item:\"{}\"}}", s.id), at, 2, Vec3::new(0.2, 0.05, 0.2), 0.02, None);
    }
}

// ---------------------------------------------------------------- crushing wheels

/// Where two wheels a block apart turn against each other: the block between them and
/// the way it throws items out (`CrushingWheelBlock.updateControllers`).
fn controllers(c: &Create) -> KeyMap<(Dir, f32)> {
    let mut out = KeyMap::default();
    for k in c.parts.of(&[Kind::CrushingWheel]) {
        let axis = c.parts[&k].part.rotation_axis();
        let speed = c.speed_at(&k);
        if speed == 0.0 {
            continue;
        }
        for side in Dir::ALL {
            if side.axis() == axis {
                continue;
            }
            let other = (k.0, k.1.offset(side).offset(side));
            let Some(o) = c.parts.get(&other) else { continue };
            if o.part.kind != Kind::CrushingWheel || o.part.rotation_axis() != axis {
                continue;
            }
            let os = c.speed_at(&other);
            if os == 0.0 || (speed > 0.0) == (os > 0.0) {
                continue;
            }
            // The cross product of the wheel's axis and the side's, signed by the spin.
            let a = axis_vec(axis);
            let b = axis_vec(side.axis());
            let cross = (a.1 * b.2 - a.2 * b.1, a.2 * b.0 - a.0 * b.2, a.0 * b.1 - a.1 * b.0);
            let n = side.normal();
            let sign = speed.signum() as i32 * (n.0 + n.1 + n.2);
            let v = (cross.0 * sign, cross.1 * sign, cross.2 * sign);
            let facing = Dir::ALL.into_iter().find(|d| d.normal() == v).unwrap_or(Dir::Down);
            out.insert((k.0, k.1.offset(side)), (facing, (speed / 50.0).abs()));
        }
    }
    out
}

fn axis_vec(a: Axis) -> (i32, i32, i32) {
    match a {
        Axis::X => (1, 0, 0),
        Axis::Y => (0, 1, 0),
        Axis::Z => (0, 0, 1),
    }
}

/// `CrushingWheelControllerBlockEntity.tick` for every pair of wheels.
fn crushers(c: &mut Create) {
    // (Where wheels meet changes only with the parts and their speeds.)
    let now = (c.parts.version(), c.speed.version());
    if c.crusher_pairs.0 != Some(now) {
        c.crusher_pairs = (Some(now), Rc::new(controllers(c)));
    }
    let found = c.crusher_pairs.1.clone();
    // Gone: what was inside falls out.
    let gone: Vec<Key> = c.crushers.keys().filter(|k| !found.contains_key(k)).copied().collect();
    for k in gone {
        let cr = c.crushers.remove(&k).unwrap();
        let mut all: Vec<(String, u32)> = cr.outputs.iter().map(|s| (s.id.clone(), s.count)).collect();
        if let Some(i) = cr.input {
            all.push((i.id, i.count));
        }
        drop_stacks(&all, state::block_pos(&k).center());
    }
    for (&k, &(facing, crushing_speed)) in found.iter() {
        if !world::loaded(&k) {
            continue;
        }
        let pos = state::block_pos(&k);
        // (With nothing in it or near it there is nothing to do, whatever block is there.)
        let empty = c.crushers.get(&k).is_some_and(|cr| cr.input.is_none() && cr.outputs.is_empty());
        let near = empty.then(|| server::entities_near(pos.center(), REACH));
        if near.as_ref().is_some_and(|n| n.is_empty()) && c.crushers[&k].bypass.is_empty() && !at_most(crushing_speed) {
            continue;
        }
        if !world::is_passable(&server::get_block(pos)) {
            continue;
        }
        c.crushers.entry(k).or_default();
        crusher(c, k, pos, facing, crushing_speed, near);
    }
}

/// How far around the middle between two wheels they look for things to crush.
const REACH: f64 = 1.2;

/// Whether the wheels turn as fast as anything can.
fn at_most(crushing_speed: f32) -> bool {
    crushing_speed * 50.0 > crate::kinetics::MAX_SPEED - 1.0
}

/// `near` is what is within `REACH` of its middle, if that was asked already.
fn crusher(c: &mut Create, k: Key, pos: BlockPos, facing: Dir, crushing_speed: f32, near: Option<Vec<Entity>>) {
    if at_most(crushing_speed) {
        crate::advancements::note(&k, "crusher_maxed_0000");
    }
    let speed = crushing_speed * 4.0;
    let center = pos.center();
    let (fx, fy, fz) = facing.normal();
    let out_pos = center.offset(0.55 * fx as f64, 0.55 * fy as f64, 0.55 * fz as f64);
    let out_speed = Vec3::new(0.25 * fx as f64, if fy == 1 { 0.5 } else { 0.0 }, 0.25 * fz as f64);
    let busy = c.crushers[&k].input.is_some() || !c.crushers[&k].outputs.is_empty();

    if !busy {
        // Pull items in (`checkEntityForProcessing`, then `intakeItem` once they are past the
        // middle); living things get hurt.
        let cr = c.crushers.get_mut(&k).unwrap();
        for e in near.unwrap_or_else(|| server::entities_near(center, REACH)) {
            if !inside(&e.location, &pos, -0.5) || cr.bypass.contains(&e.id) {
                continue;
            }
            if e.kind != "minecraft:item" {
                if e.kind != "minecraft:player" || server::get_player(e.id).is_some_and(|p| p.game_mode != GameMode::Creative) {
                    if c.tick % 10 == 0 {
                        let _ = server::damage(e.id, 4.0, None);
                    }
                }
                continue;
            }
            let Some(stack) = e.item.clone() else { continue };
            let past = match facing.axis() {
                Axis::Y => (e.location.y + 0.125) * -(fy as f64) < (center.y - 0.25) * -(fy as f64),
                Axis::X => e.location.x * -(fx as f64) < (center.x - 0.25) * -(fx as f64),
                Axis::Z => e.location.z * -(fz as f64) < (center.z - 0.25) * -(fz as f64),
            };
            // Draw it towards the middle and through.
            let mv = (-speed / 4.0).max(-0.5) as f64 * -(1.0);
            let v = Vec3::new(
                if facing.axis() == Axis::X { mv * fx as f64 } else { (center.x - e.location.x) / 2.0 },
                if facing.axis() == Axis::Y { mv * fy as f64 } else { 0.0 },
                if facing.axis() == Axis::Z { mv * fz as f64 } else { (center.z - e.location.z) / 2.0 },
            );
            server::set_velocity(e.id, v);
            if past || facing.axis() == Axis::Y {
                if server::remove_entity(e.id) {
                    let time = recipes::crushing(&stack.id).map(|r| r.time).unwrap_or(100);
                    cr.input = Some(Stack { id: crate::assembly::id_of(&stack), count: stack.count as u32 });
                    cr.remaining = if time == 0 { 100.0 } else { time as f32 };
                    cr.applied = false;
                }
                break;
            }
        }
        cr.bypass.retain(|id| server::get_entity(*id).is_some());
        return;
    }

    // What falls in from above meanwhile waits on top of the wheels: for all but what is inside or
    // came out, the controller is a solid block (`CrushingWheelControllerBlock.getCollisionShape`).
    if facing.axis() == Axis::Y {
        let bypass = &c.crushers[&k].bypass;
        for e in server::entities_near(center, REACH) {
            if e.kind == "minecraft:item" && !bypass.contains(&e.id) && inside(&e.location, &pos, -0.5) && e.location.y > center.y - 0.1 {
                // (As much as it falls in a tick.)
                server::set_velocity(e.id, Vec3::new(0.0, 0.04, 0.0));
            }
        }
    }

    // `processingSpeed`: slower for bigger stacks until the recipe is applied.
    let cr = c.crushers.get_mut(&k).unwrap();
    let count = cr.input.as_ref().map(|i| i.count).unwrap_or(1) as f32;
    let div = if cr.applied { 1.0 } else { count.log2() };
    let processing = if div == 0.0 { 20.0 } else { (speed / div).clamp(0.25, 20.0) };
    cr.remaining -= processing;
    if c.tick % 4 == 0 {
        if let Some(i) = &cr.input {
            let _ = server::spawn_particle(&format!("minecraft:item{{item:\"{}\"}}", i.id), center, 4, Vec3::new(0.3, 0.3, 0.3), 0.05, None);
        }
    }
    if cr.remaining < 20.0 && !cr.applied {
        let input = cr.input.take();
        cr.applied = true;
        if let Some(input) = input {
            if let Some(r) = recipes::crushing(&input.id) {
                let mut made: Vec<Stack> = Vec::new();
                for _ in 0..input.count {
                    for (item, n) in recipes::roll_results(r, &mut || c.random()) {
                        match made.iter_mut().find(|s| s.id == item) {
                            Some(s) => s.count += n as u32,
                            None => made.push(Stack { id: item.to_string(), count: n as u32 }),
                        }
                    }
                }
                c.crushers.get_mut(&k).unwrap().outputs = made;
            }
        }
        return;
    }
    if cr.remaining > 0.0 {
        return;
    }
    cr.remaining = 0.0;
    // Out it comes, falling through the bottom (`facing` down) or thrown out the side.
    let outputs = std::mem::take(&mut cr.outputs);
    for s in outputs {
        let mut n = s.count;
        while n > 0 {
            let put = n.min(STACK);
            if let Ok(id) = server::drop_item(&crate::assembly::stack(&s.id, put as u8), out_pos) {
                server::set_velocity(id, out_speed);
                c.crushers.get_mut(&k).unwrap().bypass.insert(id);
            }
            n -= put;
        }
    }
    let cr = c.crushers.get_mut(&k).unwrap();
    cr.applied = false;
}
