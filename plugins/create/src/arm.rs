//! The mechanical arm (`ArmBlockEntity`, `ArmInteractionPoint`, `AllArmInteractionPointTypes`):
//! a small cog that turns on its base and carries items between the blocks it was told
//! about. Before it is placed, the arm item picks its points: a right-click on a block it
//! can work with makes it a place to take from, another click a place to put into
//! (`cycleMode`), and breaking it with the arm in hand forgets it. Placing the arm keeps
//! the points within 5 blocks (`mechanicalArmRange`).
//!
//! The arm looks for an input with something an output can take, swings to it, takes as
//! much as the outputs have room for, swings to an output that takes it, and puts it in.
//! How fast it swings goes with its speed (`tickMovementProgress`). Redstone stops it from
//! taking anything (`redstoneLocked`). With an empty hand the arm's selection mode can be
//! set: round robin, forced round robin, or the first target that will do.

use crate::inv::{self, max_stack};
use crate::kinetics::{Dir, Kind, Orient, Pos};
use crate::machines::{inside, item_entities, STACK};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;

/// The arm's item and block.
pub const ARM: &str = "create:mechanical_arm";
/// `mechanicalArmRange`.
pub const RANGE: i32 = 5;
/// Arm settings are kept under the dimension number plus 140 (one row per position).
const ROW: u8 = 140;

/// What an interaction point is (`ArmInteractionPointType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Point {
    Basin,
    Belt,
    Burner,
    Chute,
    Crusher,
    Deployer,
    /// A depot or a weighted ejector.
    Depot,
    Funnel,
    Millstone,
    Saw,
    Composter,
    Anchor,
    Crafter,
    /// `JukeboxPoint`: a disc goes in when it is empty, and is taken out again.
    Jukebox,
    /// `CampfirePoint`: food to cook goes into a free place on it.
    Campfire,
}

const POINTS: [(Point, &str); 15] = [
    (Point::Basin, "basin"),
    (Point::Belt, "belt"),
    (Point::Burner, "blaze_burner"),
    (Point::Chute, "chute"),
    (Point::Crusher, "crushing_wheels"),
    (Point::Deployer, "deployer"),
    (Point::Depot, "depot"),
    (Point::Funnel, "funnel"),
    (Point::Millstone, "millstone"),
    (Point::Crafter, "mechanical_crafter"),
    (Point::Saw, "saw"),
    (Point::Composter, "composter"),
    (Point::Anchor, "respawn_anchor"),
    (Point::Jukebox, "jukebox"),
    (Point::Campfire, "campfire"),
];

impl Point {
    pub fn name(self) -> &'static str {
        POINTS.iter().find(|p| p.0 == self).unwrap().1
    }
    fn from_name(s: &str) -> Option<Point> {
        POINTS.iter().find(|p| p.1 == s).map(|p| p.0)
    }
    /// `DepositOnlyArmInteractionPoint`: nothing is taken from these.
    pub fn deposit_only(self) -> bool {
        matches!(self, Point::Burner | Point::Funnel | Point::Crusher | Point::Saw | Point::Anchor | Point::Crafter | Point::Campfire)
    }
    fn display(self) -> &'static str {
        match self {
            Point::Basin => "Basin",
            Point::Belt => "Mechanical Belt",
            Point::Burner => "Blaze Burner",
            Point::Chute => "Chute",
            Point::Crusher => "Crushing Wheels",
            Point::Deployer => "Deployer",
            Point::Depot => "Depot",
            Point::Funnel => "Funnel",
            Point::Millstone => "Millstone",
            Point::Saw => "Mechanical Saw",
            Point::Composter => "Composter",
            Point::Anchor => "Respawn Anchor",
            Point::Crafter => "Mechanical Crafter",
            Point::Jukebox => "Jukebox",
            Point::Campfire => "Campfire",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target {
    pub pos: Pos,
    pub point: Point,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    #[default]
    SearchInputs,
    MoveToInput,
    SearchOutputs,
    MoveToOutput,
}

/// `SelectionMode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    RoundRobin,
    ForcedRoundRobin,
    PreferFirst,
}

pub const MODES: [&str; 3] = ["Round Robin", "Forced Round Robin", "Prefer First Target"];

#[derive(Clone, Debug)]
pub struct Arm {
    pub inputs: Vec<Target>,
    pub outputs: Vec<Target>,
    pub held: Option<Stack>,
    pub phase: Phase,
    /// The point it swings to (`chasedPointIndex`), and how far along (`chasedPointProgress`).
    pub chased: i32,
    pub progress: f32,
    pub last_in: i32,
    pub last_out: i32,
    pub mode: Mode,
    /// The item entity that shows what it carries.
    pub shown: Option<i32>,
    /// Whether item entities shown before a restart were cleared.
    pub cleaned: bool,
}

impl Default for Arm {
    fn default() -> Self {
        Arm { inputs: Vec::new(), outputs: Vec::new(), held: None, phase: Phase::SearchInputs, chased: -1, progress: 0.0, last_in: -1, last_out: -1, mode: Mode::RoundRobin, shown: None, cleaned: false }
    }
}

impl Arm {
    fn targeted(&self) -> Option<Target> {
        if self.chased < 0 {
            return None;
        }
        match self.phase {
            Phase::MoveToInput => self.inputs.get(self.chased as usize).copied(),
            Phase::MoveToOutput => self.outputs.get(self.chased as usize).copied(),
            _ => None,
        }
    }
    fn select(&mut self, input: bool, i: usize) {
        self.phase = if input { Phase::MoveToInput } else { Phase::MoveToOutput };
        self.chased = i as i32;
        self.progress = 0.0;
        if input {
            self.last_in = i as i32;
        } else {
            self.last_out = i as i32;
        }
    }
    fn rest(&mut self, phase: Phase) {
        self.phase = phase;
        self.progress = 0.0;
        self.chased = -1;
    }
}

// ---------------------------------------------------------------- storage

fn targets(v: &[Target]) -> String {
    v.iter().map(|t| format!("{},{},{},{}", t.pos.x, t.pos.y, t.pos.z, t.point.name())).collect::<Vec<_>>().join(";")
}

fn parse_targets(s: &str) -> Vec<Target> {
    s.split(';')
        .filter_map(|t| {
            let f: Vec<&str> = t.split(',').collect();
            if f.len() != 4 {
                return None;
            }
            Some(Target { pos: Pos::new(f[0].parse().ok()?, f[1].parse().ok()?, f[2].parse().ok()?), point: Point::from_name(f[3])? })
        })
        .collect()
}

pub fn encode(a: &Arm) -> String {
    let phase = match a.phase {
        Phase::SearchInputs => 0,
        Phase::MoveToInput => 1,
        Phase::SearchOutputs => 2,
        Phase::MoveToOutput => 3,
    };
    let mode = match a.mode {
        Mode::RoundRobin => 0,
        Mode::ForcedRoundRobin => 1,
        Mode::PreferFirst => 2,
    };
    let held = a.held.as_ref().map(|s| format!("{}*{}", s.id, s.count)).unwrap_or_default();
    format!("{mode}|{phase}|{}|{}|{}|{}|{held}|{}|{}", a.chased, a.progress, a.last_in, a.last_out, targets(&a.inputs), targets(&a.outputs))
}

pub fn decode(s: &str) -> Arm {
    let f: Vec<&str> = s.split('|').collect();
    let g = |i: usize| f.get(i).copied().unwrap_or("");
    let mut a = Arm {
        mode: match g(0) {
            "1" => Mode::ForcedRoundRobin,
            "2" => Mode::PreferFirst,
            _ => Mode::RoundRobin,
        },
        phase: match g(1) {
            "1" => Phase::MoveToInput,
            "2" => Phase::SearchOutputs,
            "3" => Phase::MoveToOutput,
            _ => Phase::SearchInputs,
        },
        chased: g(2).parse().unwrap_or(-1),
        progress: g(3).parse().unwrap_or(0.0),
        last_in: g(4).parse().unwrap_or(-1),
        last_out: g(5).parse().unwrap_or(-1),
        held: g(6).split_once('*').and_then(|(id, n)| Some(Stack { id: id.to_string(), count: n.parse().ok()? })),
        inputs: parse_targets(g(7)),
        outputs: parse_targets(g(8)),
        shown: None,
        cleaned: false,
    };
    if a.held.as_ref().is_some_and(|h| h.count == 0) {
        a.held = None;
    }
    a
}

pub fn save(k: &Key, a: &Arm) {
    save_thing(&(k.0 + ROW, k.1), "arm", encode(a));
}

pub fn load(c: &mut Create, row: Key, data: &str) {
    c.arms.insert((row.0.wrapping_sub(ROW), row.1), decode(data));
}

// ---------------------------------------------------------------- points

/// `ArmInteractionPoint.create`: what a block is to an arm, if it can work with it.
pub fn classify(c: &Create, k: &Key) -> Option<Point> {
    if c.basins.contains_key(k) {
        return Some(Point::Basin);
    }
    if crate::belt::is_belt(c, k) {
        return Some(Point::Belt);
    }
    if c.burners.contains_key(k) {
        return Some(Point::Burner);
    }
    if c.chutes.contains_key(k) {
        return Some(Point::Chute);
    }
    if c.crushers.contains_key(k) {
        return Some(Point::Crusher);
    }
    if let Some(e) = c.parts.get(k) {
        match (e.part.kind, e.part.orient) {
            (Kind::Deployer, _) => return Some(Point::Deployer),
            (Kind::Millstone, _) => return Some(Point::Millstone),
            (Kind::Crafter, _) => return Some(Point::Crafter),
            // `SawType`: only a saw facing up.
            (Kind::Saw, Orient::Facing(Dir::Up)) => return Some(Point::Saw),
            _ => {}
        }
    }
    if c.depots.contains_key(k) {
        return Some(Point::Depot);
    }
    // `FunnelType`: not one that extracts.
    if let Some(f) = c.funnels.get(k) {
        return (!f.extracting).then_some(Point::Funnel);
    }
    match world::id(&server::get_block(state::block_pos(k))) {
        "minecraft:composter" => Some(Point::Composter),
        "minecraft:respawn_anchor" => Some(Point::Anchor),
        "minecraft:jukebox" => Some(Point::Jukebox),
        "minecraft:campfire" | "minecraft:soul_campfire" => Some(Point::Campfire),
        _ => None,
    }
}

fn valid(c: &Create, dim: u8, t: &Target) -> bool {
    let k = (dim, t.pos);
    world::loaded(&k) && classify(c, &k) == Some(t.point)
}

/// `ArmInteractionPoint.insert`: what does not go in.
pub fn insert(c: &mut Create, k: &Key, point: Point, id: &str, count: u32, simulate: bool) -> u32 {
    match point {
        Point::Basin | Point::Belt | Point::Chute | Point::Depot | Point::Millstone => inv::insert(c, k, id, count, simulate),
        Point::Deployer => crate::deployer::deployer_insert(c, k, id, count, simulate),
        Point::Crafter => crate::crafter::insert(c, k, id, count, simulate),
        // `FunnelPoint.insert`: through the funnel into what it is on.
        Point::Funnel => {
            let Some(f) = c.funnels.get(k) else { return count };
            if f.extracting || !crate::funnel::passes(f, id) || world::powered(k) {
                return count;
            }
            let behind: Key = (k.0, k.1.offset(crate::funnel::facing_of(k).opposite()));
            inv::insert(c, &behind, id, count, simulate)
        }
        // `BlazeBurnerPoint`: one fuel item at a time.
        Point::Burner => {
            let Some(mut b) = c.burners.get(k).copied() else { return count };
            if !b.add_fuel(id) {
                return count;
            }
            if !simulate {
                c.burners.insert(*k, b);
                crate::processing::burner_changed(c, *k);
                if id == "minecraft:lava_bucket" {
                    let _ = server::drop_item(&ItemStack::new("minecraft:bucket", 1), state::block_pos(k).center());
                }
            }
            count - 1
        }
        // The crushing wheels' controller takes a whole stack when it is empty.
        Point::Crusher => {
            let Some(cr) = c.crushers.get_mut(k) else { return count };
            if cr.input.is_some() || !cr.outputs.is_empty() {
                return count;
            }
            let put = count.min(max_stack(id));
            if !simulate {
                let time = crate::recipes::crushing(id).map(|r| r.time).unwrap_or(100);
                cr.input = Some(Stack { id: id.to_string(), count: put });
                cr.remaining = if time == 0 { 100.0 } else { time as f32 };
                cr.applied = false;
            }
            count - put
        }
        // A saw facing up cuts one stack lying on it at a time.
        Point::Saw => {
            let above = state::block_pos(k).offset(0, 1, 0);
            if crate::recipes::cutting(id).is_none() || item_entities(above.center(), 1.2).iter().any(|it| inside(&it.at, &above, -0.01)) {
                return count;
            }
            let put = count.min(max_stack(id));
            if !simulate {
                if let Ok(e) = server::drop_item(&crate::assembly::stack(id, put as u8), above.center().offset(0.0, -0.45, 0.0)) {
                    server::set_velocity(e, Vec3::new(0.0, 0.0, 0.0));
                }
            }
            count - put
        }
        Point::Composter => compost(c, k, id, count, simulate),
        Point::Jukebox => {
            let pos = state::block_pos(k);
            let empty = server::container(pos).is_some_and(|s| s.first().is_some_and(|x| x.is_none()));
            if !id.starts_with("minecraft:music_disc_") || !empty {
                return count;
            }
            if !simulate && server::set_container_slot(pos, 0, Some(&ItemStack::new(id, 1))).is_err() {
                return count;
            }
            count - 1
        }
        Point::Campfire => {
            let pos = state::block_pos(k);
            let lit = world::prop(&server::get_block(pos), "lit") != Some("false");
            let free = server::container(pos).map(|s| s.iter().filter(|x| x.is_none()).count() as u32).unwrap_or(0);
            if !lit || free == 0 || !crate::recipes::campfire_cooks(id) {
                return count;
            }
            if simulate {
                return count - 1;
            }
            match server::insert_item(pos, &ItemStack::new(id, 1), None) {
                Ok(None) => count - 1,
                _ => count,
            }
        }
        // `RespawnAnchorPoint`: glowstone charges it.
        Point::Anchor => {
            let pos = state::block_pos(k);
            let s = server::get_block(pos);
            let charges: u32 = world::prop(&s, "charges").and_then(|v| v.parse().ok()).unwrap_or(0);
            if id != "minecraft:glowstone" || charges >= 4 {
                return count;
            }
            if !simulate {
                let _ = server::set_block(pos, &format!("minecraft:respawn_anchor[charges={}]", charges + 1));
                server::play_sound("minecraft:block.respawn_anchor.charge", pos.center(), 1.0, 1.0, None);
            }
            count - 1
        }
    }
}

/// `ArmInteractionPoint.extract`: up to `max` of one item `accept` wants.
pub fn extract(c: &mut Create, k: &Key, point: Point, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<Stack> {
    if point.deposit_only() {
        return None;
    }
    match point {
        Point::Deployer => crate::deployer::deployer_extract(c, k, max, accept, simulate),
        Point::Jukebox => {
            let pos = state::block_pos(k);
            let disc = server::container(pos)?.into_iter().next().flatten()?;
            if !accept(&disc.id) || max == 0 {
                return None;
            }
            if !simulate {
                let _ = server::set_container_slot(pos, 0, None);
            }
            Some(Stack { id: disc.id, count: 1 })
        }
        // `ComposterPoint`: the bone meal of a ripe composter, from below.
        Point::Composter => {
            let pos = state::block_pos(k);
            let s = server::get_block(pos);
            if world::prop(&s, "level") != Some("8") || !accept("minecraft:bone_meal") || max == 0 {
                return None;
            }
            if !simulate {
                let _ = server::set_block(pos, "minecraft:composter[level=0]");
                server::play_sound("minecraft:block.composter.empty", pos.center(), 1.0, 1.0, None);
            }
            Some(Stack { id: "minecraft:bone_meal".to_string(), count: 1 })
        }
        _ => inv::extract(c, k, max, accept, simulate),
    }
}

/// Every kind of item a point offers, as `extract` would give it (the arm's slots).
fn offers(c: &mut Create, k: &Key, point: Point) -> Vec<Stack> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    while seen.len() < 64 {
        let Some(s) = extract(c, k, point, STACK, &|id| !seen.iter().any(|x| x == id), true) else { break };
        seen.push(s.id.clone());
        if s.count > 0 {
            out.push(s);
        }
    }
    out
}

// ---------------------------------------------------------------- composters

/// Vanilla `ComposterBlock.COMPOSTABLES`: the chance in percent an item adds a layer.
const COMPOST: &[(u8, &[&str])] = &[
    (30, &[
        "acacia_leaves", "acacia_sapling", "azalea_leaves", "beetroot_seeds", "birch_leaves",
        "birch_sapling", "bush", "cactus_flower", "cherry_leaves", "cherry_sapling", "dark_oak_leaves",
        "dark_oak_sapling", "dried_kelp", "firefly_bush", "glow_berries", "hanging_roots", "jungle_leaves",
        "jungle_sapling", "kelp", "leaf_litter", "mangrove_leaves", "mangrove_propagule", "mangrove_roots",
        "melon_seeds", "moss_carpet", "oak_leaves", "oak_sapling", "orange_poplar_leaves",
        "pale_hanging_moss", "pale_moss_carpet", "pale_oak_leaves", "pale_oak_sapling", "pink_petals",
        "pitcher_pod", "poplar_sapling", "pumpkin_seeds", "red_poplar_leaves", "red_shrub", "seagrass",
        "short_dry_grass", "short_grass", "small_dripleaf", "spruce_leaves", "spruce_sapling",
        "sweet_berries", "tall_dry_grass", "torchflower_seeds", "wheat_seeds", "wildflowers",
        "yellow_poplar_leaves",
    ]),
    (50, &[
        "cactus", "dried_kelp_block", "flowering_azalea_leaves", "glow_lichen", "melon_slice",
        "nether_sprouts", "sugar_cane", "tall_grass", "twisting_vines", "vine", "weeping_vines",
    ]),
    (65, &[
        "allium", "apple", "azalea", "azure_bluet", "beetroot", "big_dripleaf", "blue_orchid",
        "brown_mushroom", "carrot", "carved_pumpkin", "closed_eyeblossom", "cocoa_beans", "cornflower",
        "crimson_fungus", "crimson_roots", "dandelion", "fern", "large_fern", "lilac", "lily_of_the_valley",
        "lily_pad", "melon", "moss_block", "mushroom_stem", "nether_wart", "open_eyeblossom", "orange_tulip",
        "oxeye_daisy", "pale_moss_block", "peony", "pink_tulip", "poppy", "potato", "pumpkin",
        "red_mushroom", "red_tulip", "rose_bush", "sea_pickle", "shelf_mushroom", "shroomlight",
        "spore_blossom", "sunflower", "warped_fungus", "warped_roots", "wheat", "white_tulip", "wither_rose",
    ]),
    (85, &[
        "baked_potato", "bread", "brown_mushroom_block", "cookie", "flowering_azalea", "hay_block",
        "nether_wart_block", "pitcher_plant", "red_mushroom_block", "straw_bed", "torchflower",
        "warped_wart_block",
    ]),
    (100, &[
        "cake", "pumpkin_pie",
    ]),
];

pub fn compost_chance(id: &str) -> u8 {
    let Some(name) = id.strip_prefix("minecraft:") else { return 0 };
    COMPOST.iter().find(|(_, v)| v.contains(&name)).map(|(c, _)| *c).unwrap_or(0)
}

/// `ComposterBlock.insertItem` through the top: one item at a time, a layer by chance.
fn compost(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let pos = state::block_pos(k);
    let s = server::get_block(pos);
    let level: u32 = world::prop(&s, "level").and_then(|v| v.parse().ok()).unwrap_or(0);
    let chance = compost_chance(id);
    if chance == 0 || level >= 7 || count == 0 {
        return count;
    }
    if !simulate {
        let added = level == 0 || (c.random() * 100.0) < chance as f32;
        if added {
            let to = level + 1;
            let _ = server::set_block(pos, &format!("minecraft:composter[level={to}]"));
            if to == 7 {
                // It ripens a second later (`ComposterBlock.tick`).
                c.ripening.push((*k, c.tick + 20));
            }
        }
        server::play_sound(if added { "minecraft:block.composter.fill_success" } else { "minecraft:block.composter.fill" }, pos.center(), 1.0, 1.0, None);
    }
    count - 1
}

fn ripen(c: &mut Create) {
    let now = c.tick;
    let due: Vec<Key> = c.ripening.iter().filter(|r| r.1 <= now).map(|r| r.0).collect();
    c.ripening.retain(|r| r.1 > now);
    for k in due {
        let pos = state::block_pos(&k);
        let s = server::get_block(pos);
        if world::id(&s) == "minecraft:composter" && world::prop(&s, "level") == Some("7") {
            let _ = server::set_block(pos, "minecraft:composter[level=8]");
            server::play_sound("minecraft:block.composter.ready", pos.center(), 1.0, 1.0, None);
        }
    }
}

// ---------------------------------------------------------------- picking points

/// The arm item used on a block: it becomes a point, or its point switches between taking
/// and putting (`ArmInteractionPointHandler.rightClickingBlocksSelectsThem`). Returns
/// whether the block was one the arm can work with.
pub fn select(c: &mut Create, player: &Player, k: Key) -> bool {
    // A crushing wheel stands for the wheels' controller beside it.
    let k = match c.parts.get(&k).map(|e| e.part.kind) {
        Some(Kind::CrushingWheel) => Dir::ALL.iter().map(|d| (k.0, k.1.offset(*d))).find(|n| c.crushers.contains_key(n)).unwrap_or(k),
        _ => k,
    };
    let Some(point) = classify(c, &k) else { return false };
    let list = c.arm_select.entry(player.id).or_default();
    // Picks in another dimension are forgotten.
    list.retain(|(q, _)| q.0 == k.0);
    let take = match list.iter_mut().find(|(q, _)| q.1 == k.1) {
        Some((_, t)) => {
            // `cycleMode`: deposit-only points stay outputs.
            if !t.1.deposit_only() {
                t.0 = !t.0;
            }
            t.0
        }
        None => {
            // A new point starts as an input (DEPOSIT, then the first cycle), unless it only takes.
            let take = !point.deposit_only();
            list.push((k, (take, point)));
            take
        }
    };
    let what = if take { "§bTake items from" } else { "§eDeposit items to" };
    server::send_action_bar(player.id, &format!("{what} §f{}", point.display()));
    server::play_sound("minecraft:ui.button.click", state::block_pos(&k).center(), 0.3, 1.4, None);
    true
}

/// Breaking a picked block with the arm in hand forgets it instead
/// (`leftClickingBlocksDeselectsThem`). Returns whether it did.
pub fn deselect(c: &mut Create, player: &Player, k: Key) -> bool {
    let Some(list) = c.arm_select.get_mut(&player.id) else { return false };
    let before = list.len();
    list.retain(|(q, _)| *q != k);
    if list.len() == before {
        return false;
    }
    server::send_action_bar(player.id, "§7Point removed");
    true
}

/// Whether an arm at `arm` reaches a block.
pub fn in_range(arm: Pos, p: Pos) -> bool {
    let d = p.add(-arm.x, -arm.y, -arm.z);
    d.x * d.x + d.y * d.y + d.z * d.z < RANGE * RANGE
}

/// Gives an arm its points without its item (rig.rs).
pub fn set_points(c: &mut Create, k: Key, inputs: Vec<Target>, outputs: Vec<Target>) {
    let a = Arm { inputs, outputs, ..Arm::default() };
    save(&k, &a);
    c.arms.insert(k, a);
}

/// A new arm takes the points its placer picked that are in range (`flushSettings`).
pub fn placed(c: &mut Create, player: &Player, k: Key) {
    let picks = c.arm_select.remove(&player.id).unwrap_or_default();
    let mut a = c.arms.remove(&k).unwrap_or_default();
    let mut removed = 0;
    for (q, (take, point)) in picks {
        if q.0 != k.0 || !in_range(k.1, q.1) {
            removed += 1;
            continue;
        }
        let t = Target { pos: q.1, point };
        if take {
            a.inputs.push(t);
        } else {
            a.outputs.push(t);
        }
    }
    if removed > 0 {
        server::send_message(player.id, &format!("§c{removed} selected Interaction Point(s) removed due to range limitations."));
    } else if !a.inputs.is_empty() || !a.outputs.is_empty() {
        server::send_message(player.id, &format!("§fArm has {} input(s) and {} output(s).", a.inputs.len(), a.outputs.len()));
    }
    save(&k, &a);
    c.arms.insert(k, a);
}

// ---------------------------------------------------------------- the arm part

pub fn added(c: &mut Create, k: Key) {
    if !c.arms.contains_key(&k) {
        let a = Arm::default();
        save(&k, &a);
        c.arms.insert(k, a);
    }
}

/// `ArmBlockEntity.destroy`: what it carries drops.
pub fn removed(c: &mut Create, k: &Key) {
    delete_thing(&(k.0 + ROW, k.1));
    HANDS.with(|h| h.borrow_mut().remove(k));
    let Some(a) = c.arms.remove(k) else { return };
    hide(a.shown);
    if let Some(h) = a.held {
        let _ = server::drop_item(&crate::assembly::stack(&h.id, h.count.min(STACK) as u8), state::block_pos(k).center());
    }
}

pub fn set_mode(c: &mut Create, k: Key, choice: u32) {
    if let Some(a) = c.arms.get_mut(&k) {
        a.mode = match choice {
            1 => Mode::ForcedRoundRobin,
            2 => Mode::PreferFirst,
            _ => Mode::RoundRobin,
        };
        let a = a.clone();
        save(&k, &a);
    }
}

pub fn form(player: &Player, a: &Arm) -> Result<u32, String> {
    let initial = match a.mode {
        Mode::RoundRobin => 0,
        Mode::ForcedRoundRobin => 1,
        Mode::PreferFirst => 2,
    };
    let form = Form::input("Mechanical Arm").label("How it picks between its targets.").dropdown("Selection mode", &MODES, initial).submit("Set");
    panels::show_form(player, &form)
}

pub fn describe(a: &Arm) -> String {
    let phase = match a.phase {
        Phase::SearchInputs => "looking for items",
        Phase::MoveToInput => "reaching for items",
        Phase::SearchOutputs => "looking for a place",
        Phase::MoveToOutput => "carrying",
    };
    let mode = MODES[match a.mode {
        Mode::RoundRobin => 0,
        Mode::ForcedRoundRobin => 1,
        Mode::PreferFirst => 2,
    }];
    let held = a.held.as_ref().map(|h| format!(" §7| holds §f{} x{}", h.id, h.count)).unwrap_or_default();
    format!(" §7| {} in, {} out §7| {mode} §7| {phase}{held}", a.inputs.len(), a.outputs.len())
}

// ---------------------------------------------------------------- working

/// `getDistributableAmount`: how much of a stack the outputs have room for.
fn distributable(c: &mut Create, dim: u8, outputs: &[Target], s: &Stack) -> u32 {
    let mut left = s.count;
    for t in outputs {
        if !valid(c, dim, t) {
            continue;
        }
        left = insert(c, &(dim, t.pos), t.point, &s.id, left, true);
        if left == 0 {
            break;
        }
    }
    s.count - left
}

/// `searchForItem`.
fn search_item(c: &mut Create, k: &Key, a: &mut Arm) {
    if world::powered(k) {
        return;
    }
    let n = a.inputs.len() as i32;
    let start = if a.mode == Mode::PreferFirst { 0 } else { a.last_in + 1 };
    let scan = if a.mode == Mode::ForcedRoundRobin { (a.last_in + 2).min(n) } else { n };
    let mut found = false;
    for i in start.max(0)..scan {
        let t = a.inputs[i as usize];
        if !valid(c, k.0, &t) {
            continue;
        }
        let outs = a.outputs.clone();
        if offers(c, &(k.0, t.pos), t.point).iter().any(|s| distributable(c, k.0, &outs, s) > 0) {
            a.select(true, i as usize);
            found = true;
            break;
        }
    }
    if !found && a.mode == Mode::RoundRobin {
        a.last_in = -1;
    }
    if a.last_in == n - 1 {
        a.last_in = -1;
    }
}

/// `searchForDestination`.
fn search_destination(c: &mut Create, k: &Key, a: &mut Arm) {
    let Some(held) = a.held.clone() else { return };
    let n = a.outputs.len() as i32;
    let start = if a.mode == Mode::PreferFirst { 0 } else { a.last_out + 1 };
    let scan = if a.mode == Mode::ForcedRoundRobin { (a.last_out + 2).min(n) } else { n };
    let mut found = false;
    for i in start.max(0)..scan {
        let t = a.outputs[i as usize];
        if !valid(c, k.0, &t) {
            continue;
        }
        if insert(c, &(k.0, t.pos), t.point, &held.id, held.count, true) == held.count {
            continue;
        }
        a.select(false, i as usize);
        found = true;
        break;
    }
    if !found && a.mode == Mode::RoundRobin {
        a.last_out = -1;
    }
    if a.last_out == n - 1 {
        a.last_out = -1;
    }
}

/// `collectItem`.
fn collect(c: &mut Create, k: &Key, a: &mut Arm) {
    if let Some(t) = a.targeted().filter(|t| valid(c, k.0, t)) {
        let tk = (k.0, t.pos);
        let outs = a.outputs.clone();
        for s in offers(c, &tk, t.point) {
            let amount = distributable(c, k.0, &outs, &s);
            if amount == 0 {
                continue;
            }
            let id = s.id.clone();
            if let Some(got) = extract(c, &tk, t.point, amount, &|x| x == id, false) {
                server::play_sound("minecraft:entity.item.pickup", state::block_pos(k).center(), 0.125, 0.5 + c.random() * 0.25, None);
                a.held = Some(got);
                a.rest(Phase::SearchOutputs);
                return;
            }
        }
    }
    a.rest(Phase::SearchInputs);
}

/// `depositItem`.
fn deposit(c: &mut Create, k: &Key, a: &mut Arm) {
    if let (Some(t), Some(h)) = (a.targeted().filter(|t| valid(c, k.0, t)), a.held.clone()) {
        let left = insert(c, &(k.0, t.pos), t.point, &h.id, h.count, false);
        if left < h.count {
            crate::advancements::note(k, "mechanical_arm");
            match t.point {
                Point::Burner => crate::advancements::note(k, "arm_blaze_burner"),
                Point::Jukebox => crate::advancements::note(k, "musical_arm"),
                _ => {}
            }
            if a.outputs.len() >= 10 {
                crate::advancements::note(k, "arm_many_targets");
            }
        }
        a.held = (left > 0).then(|| Stack { id: h.id, count: left });
    }
    a.rest(if a.held.is_none() { Phase::SearchInputs } else { Phase::SearchOutputs });
}

/// `ArmBlockEntity.tick` for one arm.
pub fn tick(c: &mut Create, k: Key, speed: f32) {
    let Some(mut a) = c.arms.get(&k).cloned() else {
        added(c, k);
        return;
    };
    let before = encode(&a);
    if !a.cleaned {
        clean(&k);
        a.cleaned = true;
    }
    // `tickMovementProgress`.
    let reached_before = a.progress >= 1.0;
    let was = a.progress;
    a.progress = (a.progress + speed.abs().min(256.0) / 1024.0).min(1.0);
    if a.progress > was {
        let now = hand(&k);
        let next = swing(now, goal(&k, &a, now), f64::from((a.progress - was) / (1.0 - was)));
        HANDS.with(|h| h.borrow_mut().insert(k, next));
    }
    let reached = !reached_before && a.progress >= 1.0;
    if a.progress >= 1.0 {
        match a.phase {
            Phase::MoveToInput => collect(c, &k, &mut a),
            Phase::MoveToOutput => deposit(c, &k, &mut a),
            Phase::SearchInputs => search_item(c, &k, &mut a),
            Phase::SearchOutputs => {}
        }
    }
    // `lazyTick`: every 10 ticks, and when it gets where it was going.
    if (reached || c.tick % 10 == 0) && a.progress >= 0.5 && a.phase == Phase::SearchOutputs {
        search_destination(c, &k, &mut a);
    }
    show(c, &k, &mut a);
    if encode(&a) != before {
        save(&k, &a);
    }
    c.arms.insert(k, a);
}

/// Belt segments arms are reaching for: their items wait there (`BeltPoint.keepAlive`).
pub fn belt_locks(c: &mut Create) {
    c.arm_locks.clear();
    let locks: Vec<Key> = c
        .arms
        .iter()
        .filter(|(_, a)| a.phase == Phase::MoveToInput)
        .filter_map(|(k, a)| a.targeted().filter(|t| t.point == Point::Belt).map(|t| (k.0, t.pos)))
        .collect();
    c.arm_locks.extend(locks);
}

pub fn tick_all(c: &mut Create) {
    ripen(c);
}

// ---------------------------------------------------------------- showing what it carries

fn hide(shown: Option<i32>) {
    if let Some(id) = shown {
        server::remove_entity(id);
        crate::deployer::set_shown(id, false);
    }
}

/// Where an arm's hand is, seen from its shoulder: the way it points (0 north, a quarter turn east),
/// how far out and how high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub yaw: f64,
    pub out: f64,
    pub up: f64,
}

/// At rest: folded up, a little in front of the arm.
const FOLDED: Hand = Hand { yaw: 0.0, out: 0.9, up: 0.5 };
/// How high the shoulder is over the middle of the arm's block.
pub const SHOULDER: f64 = 0.9;

thread_local! {
    static HANDS: std::cell::RefCell<state::KeyMap<Hand>> = std::cell::RefCell::default();
}

pub fn hand(k: &Key) -> Hand {
    HANDS.with(|h| h.borrow().get(k).copied()).unwrap_or(FOLDED)
}

/// A hand's place in the world.
pub fn place(k: &Key, h: Hand) -> Location {
    state::block_pos(k).center().offset(h.yaw.sin() * h.out, SHOULDER + h.up, -h.yaw.cos() * h.out)
}

/// Where the hand is to go: just over its target, or folded up.
fn goal(k: &Key, a: &Arm, now: Hand) -> Hand {
    let Some(t) = a.targeted() else { return Hand { yaw: now.yaw, ..FOLDED } };
    let (dx, dy, dz) = (f64::from(t.pos.x - k.1.x), f64::from(t.pos.y - k.1.y), f64::from(t.pos.z - k.1.z));
    let out = dx.hypot(dz);
    // (Straight above or below: the way it points already.)
    let yaw = if out < 0.1 { now.yaw } else { dx.atan2(-dz) };
    crate::limbs::within_reach(Hand { yaw, out, up: dy + 0.65 - SHOULDER })
}

/// Moves the hand on by a share of the way that is left.
fn swing(now: Hand, to: Hand, share: f64) -> Hand {
    let turn = (to.yaw - now.yaw + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    Hand { yaw: now.yaw + turn * share, out: now.out + (to.out - now.out) * share, up: now.up + (to.up - now.up) * share }
}

fn show(c: &mut Create, k: &Key, a: &mut Arm) {
    let _ = c;
    let Some(h) = a.held.clone() else {
        hide(a.shown.take());
        return;
    };
    let at = place(k, hand(k));
    match a.shown.and_then(server::get_entity) {
        Some(e) if e.item.as_ref().is_some_and(|s| crate::assembly::id_of(s) == h.id && s.count as u32 == h.count.min(STACK)) => {
            if e.location.distance(&at) > 0.01 {
                server::teleport(e.id, at);
                server::set_velocity(e.id, Vec3::new(0.0, 0.0, 0.0));
            }
        }
        _ if !crate::world::in_play(&at) => {}
        _ => {
            hide(a.shown.take());
            if let Ok(id) = server::drop_item(&crate::assembly::stack(&h.id, h.count.min(STACK) as u8), at) {
                let _ = server::merge_entity_data(id, "{NoGravity:1b,PickupDelay:32767s,Age:-32768s,Invulnerable:1b,Tags:[\"create_arm\"]}");
                server::set_velocity(id, Vec3::new(0.0, 0.0, 0.0));
                crate::deployer::set_shown(id, true);
                a.shown = Some(id);
            }
        }
    }
}

/// Item entities arms showed before a restart.
fn clean(k: &Key) {
    let top = state::block_pos(k).center();
    for e in server::entities_near(top, RANGE as f64 + 1.0) {
        if e.kind == "minecraft:item" && !crate::deployer::is_shown(e.id) && server::entity_data(e.id).is_some_and(|x| x.contains("create_arm")) {
            server::remove_entity(e.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_takes_the_short_way_round() {
        let (a, b) = (Hand { yaw: 3.0, ..FOLDED }, Hand { yaw: -3.0, ..FOLDED });
        assert!((swing(a, b, 0.5).yaw - std::f64::consts::PI).abs() < 1e-9);
        assert_eq!(swing(a, Hand { yaw: 3.0, out: 2.0, up: 1.0 }, 1.0), Hand { yaw: 3.0, out: 2.0, up: 1.0 });
    }

    #[test]
    fn arms_round_trip() {
        let mut a = Arm::default();
        a.inputs.push(Target { pos: Pos::new(1, 2, 3), point: Point::Depot });
        a.outputs.push(Target { pos: Pos::new(-4, 5, 6), point: Point::Funnel });
        a.held = Some(Stack { id: "minecraft:iron_ingot".into(), count: 12 });
        a.mode = Mode::PreferFirst;
        a.select(false, 0);
        let b = decode(&encode(&a));
        assert_eq!(b.inputs, a.inputs);
        assert_eq!(b.outputs, a.outputs);
        assert_eq!(b.held.unwrap().count, 12);
        assert_eq!(b.mode, Mode::PreferFirst);
        assert_eq!(b.phase, Phase::MoveToOutput);
        assert_eq!(b.chased, 0);
    }

    #[test]
    fn compost_chances_are_vanilla() {
        assert_eq!(compost_chance("minecraft:wheat_seeds"), 30);
        assert_eq!(compost_chance("minecraft:pumpkin_pie"), 100);
        assert_eq!(compost_chance("minecraft:stone"), 0);
    }
}
