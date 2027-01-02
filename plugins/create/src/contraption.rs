//! Contraptions (`content/contraptions`): blocks picked up from the world and moved as one.
//!
//! What a piston, bearing, pulley or gantry takes along is found the way Create's
//! `Contraption.searchMovedStructure` finds it: from the block in front of it, every block in
//! the way it moves, everything stuck to those by slime or honey, by super glue or by a
//! chassis, and what hangs on them (torches, ladders, buttons, rails...). Flint's moving
//! structures carry them; when they stop they are put back down as blocks.

use crate::kinetics::{Axis, Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};

pub const LINEAR: &str = "create:linear_chassis";
pub const SECONDARY: &str = "create:secondary_linear_chassis";
pub const RADIAL: &str = "create:radial_chassis";
pub const GLUE: &str = "create:super_glue";
pub const STICKER: &str = "create:sticker";
pub const DRILL: &str = "create:mechanical_drill";
pub const SAW: &str = "create:mechanical_saw";
pub const HARVESTER: &str = "create:mechanical_harvester";
pub const PLOUGH: &str = "create:mechanical_plough";
pub const ROLLER: &str = "create:mechanical_roller";
/// Contraption controls (`ContraptionControlsBlock`), and the same switched off: a
/// structure carrying switched-off controls has its drills, saws, harvesters, ploughs and
/// rollers stand idle.
pub const CONTROLS: &str = "create:contraption_controls";
pub const CONTROLS_OFF: &str = "create:contraption_controls_off";
/// Create's sliding doors and train trapdoors, which open and shut on a moving structure.
pub const DOORS: &[&str] = &[
    "create:andesite_door", "create:brass_door", "create:copper_door", "create:train_door", "create:framed_glass_door",
    "create:train_trapdoor", "create:framed_glass_trapdoor",
];

thread_local! {
    /// Where the structures were put together, by their UUID: whose machines they are, for the claims.
    static HOMES: std::cell::RefCell<HashMap<String, BlockPos>> = std::cell::RefCell::new(HashMap::new());
    /// Structures whose doors are locked: trains on the move.
    static LOCKED: std::cell::RefCell<HashSet<i32>> = std::cell::RefCell::new(HashSet::new());
}

pub fn lock(id: i32, locked: bool) {
    LOCKED.with(|l| {
        if locked {
            l.borrow_mut().insert(id);
        } else {
            l.borrow_mut().remove(&id);
        }
    });
}

/// A structure came back under another number.
pub fn relock(old: i32, new: i32) {
    if moving(old) {
        lock(old, false);
        lock(new, true);
    }
}

fn moving(id: i32) -> bool {
    LOCKED.with(|l| l.borrow().contains(&id))
}

pub fn is_door(state: &str) -> bool {
    DOORS.contains(&world::id(state))
}

/// Opens or shuts every sliding door of a structure (`SlidingDoorMovementBehaviour`): a
/// train's at the station it stops at. Says whether any door was there.
pub fn set_doors(id: i32, open: bool) -> bool {
    let v = if open { "true" } else { "false" };
    let mut any = false;
    for b in server::structure_blocks(id) {
        if !is_door(&b.block) {
            continue;
        }
        any = true;
        if world::prop(&b.block, "open") != Some(v) {
            let _ = StructurePos { structure: id, x: b.x, y: b.y, z: b.z }.set_block(&world::with_prop(&b.block, "open", v));
        }
    }
    if any {
        if let Some(st) = server::get_structure(id) {
            let sound = if open { "minecraft:block.copper_door.open" } else { "minecraft:block.copper_door.close" };
            server::play_sound(sound, st.at, 0.6, 1.2, None);
        }
    }
    any
}
/// `maxBlocksMoved`, and the most Flint moves in one structure.
pub const MAX_BLOCKS: usize = 2048;
/// `maxChassisRange`.
pub const MAX_CHASSIS_RANGE: u8 = 16;
/// How far apart the corners of one patch of glue can be (`SuperGlueSelectionHandler`).
pub const GLUE_RANGE: i32 = 24;
/// Ticks in which a second click on the same block is taken for the first one held down.
const GLUE_REPEAT: u64 = 10;

/// A patch of super glue (`SuperGlueEntity`): the blocks in the box stick to each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glue {
    pub dim: u8,
    pub min: Pos,
    pub max: Pos,
}

impl Glue {
    fn contains(&self, dim: u8, p: Pos) -> bool {
        dim == self.dim && (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y) && (self.min.z..=self.max.z).contains(&p.z)
    }
}

/// A chassis's sticky sides (one bit per `Dir::ALL` entry) and its range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chassis {
    pub sticky: u8,
    pub range: u8,
}

fn bit(d: Dir) -> u8 {
    1 << Dir::ALL.iter().position(|x| *x == d).unwrap()
}

/// Glue rows sit under the dimension's own (`things` keeps one row per place).
const GLUE_DIM: u8 = 150;

pub fn load_glue(c: &mut Create, k: Key, data: &str) {
    let n: Vec<i32> = data.split('|').filter_map(|s| s.parse().ok()).collect();
    if n.len() == 3 {
        c.glue.push(Glue { dim: k.0 - GLUE_DIM, min: k.1, max: Pos::new(n[0], n[1], n[2]) });
    }
}

pub fn load_chassis(c: &mut Create, k: Key, data: &str) {
    let n: Vec<u8> = data.split('|').filter_map(|s| s.parse().ok()).collect();
    if n.len() == 2 {
        c.chassis.insert(k, Chassis { sticky: n[0], range: n[1] });
    }
}

fn save_chassis(c: &Create, k: &Key) {
    if let Some(ch) = c.chassis.get(k) {
        save_thing(k, "chassis", format!("{}|{}", ch.sticky, ch.range));
    }
}

/// Gives a chassis these sides and this range, as it had them before.
pub fn set_chassis(c: &mut Create, k: Key, ch: Chassis) {
    c.chassis.insert(k, ch);
    save_chassis(c, &k);
    show_sticky(c, &k);
}

/// A chassis is not there any more.
pub fn forget_chassis(c: &mut Create, k: &Key) {
    if !is_chassis(world::id(&block(k.0, k.1))) && c.chassis.remove(k).is_some() {
        delete_thing(k);
    }
}

fn glue_key(g: &Glue) -> Key {
    (g.dim + GLUE_DIM, g.min)
}

/// Glues a box of blocks (another plugin's machine, see adopt.rs).
pub fn add_glue(c: &mut Create, dim: u8, min: Pos, max: Pos) {
    let g = Glue { dim, min, max };
    c.glue.retain(|o| o.dim != dim || o.min != min);
    c.glue.push(g);
    save_thing(&glue_key(&g), "glue", format!("{}|{}|{}", max.x, max.y, max.z));
}

/// A patch of glue is gone.
pub fn forget_glue(g: &Glue) {
    delete_thing(&glue_key(g));
}

pub fn is_glued(c: &Create, dim: u8, a: Pos, d: Dir) -> bool {
    let b = a.offset(d);
    c.glue.iter().any(|g| g.contains(dim, a) && g.contains(dim, b))
}

pub fn block(dim: u8, p: Pos) -> String {
    server::get_block(state::block_pos(&(dim, p)))
}

fn is_chassis(id: &str) -> bool {
    matches!(id, LINEAR | SECONDARY | RADIAL)
}

fn axis_of(s: &str) -> Axis {
    match world::prop(s, "axis") {
        Some("x") => Axis::X,
        Some("z") => Axis::Z,
        _ => Axis::Y,
    }
}

fn facing(s: &str) -> Option<Dir> {
    world::prop(s, "facing").and_then(Dir::from_name)
}

/// `BlockMovementChecks.isMovementNecessary`: air, fluids and what a block can be put into
/// stay where they are.
pub fn needs_moving(s: &str) -> bool {
    if world::is_air(s) || world::id(s) == "minecraft:water" || world::id(s) == "minecraft:lava" {
        return false;
    }
    !matches!(
        world::id(s),
        "minecraft:short_grass" | "minecraft:tall_grass" | "minecraft:fern" | "minecraft:large_fern" | "minecraft:dead_bush"
            | "minecraft:fire" | "minecraft:soul_fire" | "minecraft:vine" | "minecraft:seagrass" | "minecraft:tall_seagrass"
            | "minecraft:light" | "minecraft:structure_void" | "minecraft:bubble_column"
    ) && s != "minecraft:snow[layers=1]"
}

/// `BlockMovementChecks.isMovementAllowed`: what nothing moves.
pub fn movable(s: &str) -> bool {
    let id = world::id(s);
    if matches!(world::prop(s, "extended"), Some("true")) && matches!(id, "minecraft:piston" | "minecraft:sticky_piston") {
        return false;
    }
    !matches!(
        id,
        "minecraft:bedrock" | "minecraft:obsidian" | "minecraft:crying_obsidian" | "minecraft:respawn_anchor" | "minecraft:barrier"
            | "minecraft:end_portal_frame" | "minecraft:end_portal" | "minecraft:nether_portal" | "minecraft:end_gateway"
            | "minecraft:reinforced_deepslate" | "minecraft:command_block" | "minecraft:chain_command_block"
            | "minecraft:repeating_command_block" | "minecraft:structure_block" | "minecraft:jigsaw" | "minecraft:moving_piston"
            | "minecraft:piston_head" | "minecraft:test_block" | "minecraft:test_instance_block"
    )
}

/// Which way a block leans on its neighbour (`BlockMovementChecks.isBlockAttachedTowards`
/// for vanilla's hanging and standing blocks), if it does.
fn attached_to(s: &str) -> Vec<Dir> {
    let f = facing(s);
    if matches!(world::id(s), HARVESTER | PLOUGH | ROLLER) {
        return f.map(|f| vec![f.opposite()]).unwrap_or_default();
    }
    // Create's own sliding doors stand as vanilla's do.
    let id = world::id(s).strip_prefix("minecraft:").unwrap_or(if is_door(s) { world::id(s) } else { "" });
    if id.ends_with("wall_torch") || id == "ladder" || id.ends_with("_wall_sign") || id.ends_with("_wall_banner") || id == "tripwire_hook" || id.ends_with("_wall_hanging_sign") {
        return f.map(|f| vec![f.opposite()]).unwrap_or_default();
    }
    if id.ends_with("_button") || id == "lever" || id == "grindstone" {
        return match world::prop(s, "face") {
            Some("floor") => vec![Dir::Down],
            Some("ceiling") => vec![Dir::Up],
            _ => f.map(|f| vec![f.opposite()]).unwrap_or_default(),
        };
    }
    if id == "lantern" || id == "soul_lantern" || id.ends_with("copper_lantern") {
        return vec![if world::prop(s, "hanging") == Some("true") { Dir::Up } else { Dir::Down }];
    }
    if id.ends_with("_hanging_sign") {
        return vec![Dir::Up];
    }
    if id.ends_with("_door") {
        return if world::prop(s, "half") == Some("upper") { vec![Dir::Down] } else { vec![Dir::Down, Dir::Up] };
    }
    if id == "bell" {
        return match world::prop(s, "attachment") {
            Some("ceiling") => vec![Dir::Up],
            Some("floor") => vec![Dir::Down],
            _ => f.map(|f| vec![f, f.opposite()]).unwrap_or_default(),
        };
    }
    let below = id == "torch" || id == "redstone_torch" || id == "soul_torch" || id.contains("copper_torch") && !id.contains("wall")
        || id == "redstone_wire" || id.ends_with("rail") || id.ends_with("_carpet") || id.ends_with("pressure_plate")
        || id == "repeater" || id == "comparator" || id.ends_with("_sign") || id.ends_with("_banner") || id == "flower_pot"
        || id.starts_with("potted_") || id.ends_with("_sapling") || id == "cake" || id == "candle" || id.ends_with("_candle");
    if below {
        return vec![Dir::Down];
    }
    Vec::new()
}

/// `BlockMovementChecks.isBrittle`: blocks that hang on another and are not pushed along
/// a line by themselves.
pub fn brittle(s: &str) -> bool {
    // Harvesters and ploughs hang on the block behind them, but are no torch: a piston
    // pushes them (`BlockMovementChecks.isBrittle` leaves them out).
    !matches!(world::id(s), HARVESTER | PLOUGH | ROLLER) && !attached_to(s).is_empty()
}

/// `BlockMovementChecks.isNotSupportive`: the sides that push nothing on (a drill's bit,
/// a saw's blade, a bearing's or piston head's face).
fn not_supportive(s: &str, d: Dir) -> bool {
    let id = world::id(s);
    // (A harvester that pushed would shove a field ahead of it.)
    matches!(id, HARVESTER | PLOUGH | "create:mechanical_drill" | "create:mechanical_saw" | "create:mechanical_bearing" | "create:windmill_bearing" | "create:mechanical_piston_head")
        && facing(s) == Some(d)
}

/// An extended sticker holds the block its face is against (`StickerBlock`).
fn sticker_holds(s: &str, d: Dir) -> bool {
    world::id(s) == STICKER && world::prop(s, "extended") == Some("true") && facing(s) == Some(d)
}

/// Stickers stick out while powered (`StickerBlock.neighborChanged`).
pub fn sticker_power(pos: BlockPos, block: &str, power: u8) {
    let want = if power > 0 { "true" } else { "false" };
    if world::prop(block, "extended") != Some(want) {
        let _ = server::set_block_property(pos, "extended", want);
    }
}

/// Slime and honey (`IBlockStateExtension.canStickTo`): either sticks to anything but the
/// other.
fn sticks(a: &str, b: &str) -> bool {
    let (a, b) = (world::id(a), world::id(b));
    let sticky = |x: &str| x == "minecraft:slime_block" || x == "minecraft:honey_block";
    (sticky(a) || sticky(b)) && !(sticky(a) && sticky(b) && a != b)
}

/// A chassis's sticky side for a face, if that face can be sticky (`getGlueableSide`).
fn glueable(s: &str, face: Dir) -> bool {
    let axis = axis_of(s);
    match world::id(s) {
        LINEAR | SECONDARY => face.axis() == axis,
        RADIAL => face.axis() != axis,
        _ => false,
    }
}

fn chassis_of(c: &Create, dim: u8, p: Pos) -> Chassis {
    c.chassis.get(&(dim, p)).copied().unwrap_or(Chassis { sticky: 0, range: MAX_CHASSIS_RANGE / 2 })
}

/// `ChassisBlockEntity.addAttachedChasses` and `getIncludedBlockPositions`.
fn chassis_blocks(c: &Create, dim: u8, p: Pos, s: &str, forced: Option<Dir>) -> (Vec<Pos>, Vec<Pos>) {
    let id = world::id(s);
    let axis = axis_of(s);
    let ch = chassis_of(c, dim, p);
    let range = ch.range as i32;
    let mut more = Vec::new();
    let mut included = Vec::new();
    if id == RADIAL {
        for d in Dir::ALL.into_iter().filter(|d| d.axis() == axis) {
            let n = block(dim, p.offset(d));
            if world::id(&n) == RADIAL && axis_of(&n) == axis {
                more.push(p.offset(d));
            }
        }
        for face in Dir::ALL.into_iter().filter(|d| d.axis() != axis) {
            if ch.sticky & bit(face) == 0 {
                continue;
            }
            let mut frontier = VecDeque::from([p.offset(face)]);
            let mut seen = HashSet::new();
            while let Some(q) = frontier.pop_front() {
                if !seen.insert(q) {
                    continue;
                }
                let (dx, dy, dz) = ((q.x - p.x) as f32, (q.y - p.y) as f32, (q.z - p.z) as f32);
                if (dx * dx + dy * dy + dz * dz).sqrt() >= range as f32 + 0.5 {
                    continue;
                }
                let qs = block(dim, q);
                if !needs_moving(&qs) || brittle(&qs) {
                    continue;
                }
                included.push(q);
                for d in Dir::ALL.into_iter().filter(|d| d.axis() != axis) {
                    if !not_supportive(&qs, d) {
                        frontier.push_back(q.offset(d));
                    }
                }
            }
        }
        return (more, included);
    }
    for d in Dir::ALL {
        let n = block(dim, p.offset(d));
        if world::id(&n) == id && axis_of(&n) == axis {
            more.push(p.offset(d));
        }
    }
    for face in Dir::ALL.into_iter().filter(|d| d.axis() == axis) {
        let sticky = ch.sticky & bit(face) != 0;
        if forced != Some(face) && !sticky {
            continue;
        }
        for i in 1..=range {
            let q = Pos::new(p.x + face.normal().0 * i, p.y + face.normal().1 * i, p.z + face.normal().2 * i);
            let qs = block(dim, q);
            if !needs_moving(&qs) || brittle(&qs) {
                break;
            }
            included.push(q);
            if not_supportive(&qs, face) {
                break;
            }
        }
    }
    (more, included)
}

/// `Contraption.searchMovedStructure`: the blocks that go along, starting from `start`,
/// moving `forced` (pistons, pulleys and gantries) or turning (bearings). `anchors` stay.
pub fn gather(c: &Create, dim: u8, start: &[Pos], forced: Option<Dir>, anchors: &HashSet<Pos>) -> Result<Vec<Pos>, String> {
    let mut frontier: VecDeque<Pos> = start.iter().copied().collect();
    let mut visited = HashSet::new();
    let mut out = Vec::new();
    while let Some(p) = frontier.pop_front() {
        if !visited.insert(p) || anchors.contains(&p) {
            continue;
        }
        if !(-64..320).contains(&p.y) {
            continue;
        }
        let s = block(dim, p);
        if !needs_moving(&s) {
            continue;
        }
        if !movable(&s) {
            return Err(format!("{} at {} {} {} cannot be moved", world::id(&s), p.x, p.y, p.z));
        }
        if is_chassis(world::id(&s)) {
            let (more, included) = chassis_blocks(c, dim, p, &s, forced);
            frontier.extend(more.into_iter().chain(included).filter(|q| !visited.contains(q)));
        }
        for d in Dir::ALL {
            let q = p.offset(d);
            if visited.contains(&q) || anchors.contains(&q) {
                continue;
            }
            let qs = block(dim, q);
            if !needs_moving(&qs) {
                continue;
            }
            if !movable(&qs) {
                if Some(d) == forced {
                    return Err(format!("{} at {} {} {} is in the way", world::id(&qs), q.x, q.y, q.z));
                }
                continue;
            }
            let glued = is_glued(c, dim, p, d) || sticker_holds(&s, d) || sticker_holds(&qs, d.opposite());
            let hangs = attached_to(&qs).contains(&d.opposite());
            let stuck = !brittle(&qs) && sticks(&s, &qs) && !not_supportive(&s, d) && !not_supportive(&qs, d.opposite());
            let pushed = Some(d) == forced && !not_supportive(&s, d);
            if glued || hangs || stuck || pushed {
                frontier.push_back(q);
            }
        }
        out.push(p);
        if out.len() > MAX_BLOCKS {
            return Err(format!("more than {MAX_BLOCKS} blocks"));
        }
    }
    // Not over the border of somebody's land.
    let from = anchors.iter().next().or(start.first());
    if let Some(q) = from.and_then(|a| out.iter().find(|p| !claims::machine(state::block_pos(&(dim, *a)), state::block_pos(&(dim, **p))))) {
        return Err(format!("the block at {} {} {} is on somebody else's land", q.x, q.y, q.z));
    }
    if out.iter().any(|p| matches!(world::id(&block(dim, *p)), DRILL | SAW | HARVESTER | PLOUGH | ROLLER)) {
        if let Some(s) = start.first() {
            crate::advancements::note(&(dim, *s), "contraption_actors");
        }
    }
    Ok(out)
}

/// How far a set of blocks can go `d` (at most `most` blocks) before something that does
/// not make way is in front of one of them. `through` are places that count as free (the
/// block driving them, which its own poles pass through).
pub fn free_travel(dim: u8, moving: &HashSet<Pos>, d: Dir, most: i32, through: &HashSet<Pos>) -> i32 {
    let mut free = most;
    // Switched-off contraption controls keep the actors from breaking anything.
    let offs: Vec<Option<String>> = moving.iter().filter(|p| world::id(&block(dim, **p)) == CONTROLS_OFF).map(|p| controls_filter(&(dim, *p))).collect();
    for p in moving {
        if moving.contains(&p.offset(d)) {
            continue;
        }
        // A drill or saw leading the way breaks what is in front of it (only what nothing
        // breaks stops it).
        let here = block(dim, *p);
        let breaks = matches!(world::id(&here), DRILL | SAW | ROLLER) && !stops(&offs, world::id(&here)) && facing(&here) == Some(d);
        let mut q = *p;
        for step in 0..free {
            q = q.offset(d);
            if moving.contains(&q) {
                break;
            }
            if through.contains(&q) {
                continue;
            }
            // (Somebody's land is a wall to machines from outside.)
            if !claims::machine(state::block_pos(&(dim, *p)), state::block_pos(&(dim, q))) {
                free = step;
                break;
            }
            let s = block(dim, q);
            // Crops have nothing to bump into (no collision shape): a structure passes
            // through them, and its harvesters and ploughs work them on the way.
            if needs_moving(&s) && !passes_through(&s) && !(breaks && movable(&s)) {
                free = step;
                break;
            }
        }
    }
    free
}

fn rel(p: Pos, middle: Pos) -> Pos {
    Pos::new(p.x - middle.x, p.y - middle.y, p.z - middle.z)
}

/// Picks blocks up as a moving structure turning round `middle`; the port's own blocks
/// among them are forgotten (their machines stop) until they are put down again.
pub fn lift(c: &mut Create, dim: u8, blocks: &[Pos], middle: Pos) -> Result<i32, String> {
    crate::visuals::settle(dim, blocks);
    blocks.iter().filter(|p| c.belt_of.contains_key(&(dim, **p))).for_each(|p| crate::belt::set_moving(&(dim, *p), None));
    let states: Vec<(BlockPos, String)> = blocks.iter().map(|p| (state::block_pos(&(dim, *p)), block(dim, *p))).collect();
    let controls_at: Vec<Pos> = blocks.iter().zip(&states).filter(|(_, (_, s))| matches!(world::id(s), CONTROLS | CONTROLS_OFF) || is_door(s)).map(|(p, _)| rel(*p, middle)).collect();
    let id = server::lift_structure(&states.iter().map(|(b, _)| *b).collect::<Vec<_>>(), state::block_pos(&(dim, middle)))?;
    // Players and mobs stand on it, run into it and go along with it (`ContraptionCollider`).
    server::set_structure_solid(id, true)?;
    let set: HashSet<Pos> = blocks.iter().copied().collect();
    let mut carried = crate::carried::Carried::default();
    carried.from((dim, middle), &blocks.iter().zip(&states).map(|(p, (_, s))| (rel(*p, middle), s.clone())).collect::<Vec<_>>());
    for p in blocks {
        if let Some(ch) = c.chassis.get(&(dim, *p)) {
            carried.chassis.push((rel(*p, middle), *ch));
        }
    }
    let (going, staying): (Vec<Glue>, Vec<Glue>) = c.glue.iter().partition(|g| set.iter().any(|p| g.contains(dim, *p)));
    for g in &going {
        carried.glue.push((rel(g.min, middle), rel(g.max, middle)));
    }
    c.glue = staying;
    let key = uuid(id);
    // (Saved there before it is deleted here.)
    crate::carried::lifted(c, key.clone(), carried);
    going.iter().for_each(forget_glue);
    HOMES.with(|h| h.borrow_mut().insert(key.clone(), state::block_pos(&(dim, middle))));
    for p in blocks {
        // Deployers take what they hold along (`DeployerMovementBehaviour`).
        if let Some(d) = c.deployers.get_mut(&(dim, *p)) {
            if let Some(h) = d.held.take() {
                MOVING_HANDS.with(|m| m.borrow_mut().insert((key.clone(), rel(*p, middle)), (h, d.punch)));
            }
        }
        if let Some(f) = controls_filter(&(dim, *p)) {
            set_controls_filter((dim, *p), None);
            MOVING_FILTERS.with(|m| m.borrow_mut().insert((key.clone(), rel(*p, middle)), f));
        }
    }
    save_hands(&key);
    // Vaults go along with their items (`MountedStorageManager`), so taking their blocks
    // away does not spill them.
    let mut vaults: Vec<Key> = Vec::new();
    for p in blocks {
        if let Some(ck) = c.vault_of.get(&(dim, *p)).copied() {
            if !vaults.contains(&ck) {
                vaults.push(ck);
            }
        }
    }
    for ck in vaults {
        if let Some(v) = c.vaults.remove(&ck) {
            for p in v.blocks(ck.1) {
                c.vault_of.remove(&(dim, p));
            }
            delete_thing(&ck);
            crate::cargo::stash(&key, rel(ck.1, middle), v);
        }
    }
    // So do fluid tanks with their fluid.
    let mut tanks: Vec<Key> = Vec::new();
    for p in blocks {
        if let Some(ck) = c.tank_of.get(&(dim, *p)).copied() {
            if !tanks.contains(&ck) {
                tanks.push(ck);
            }
        }
    }
    for ck in tanks {
        if let Some(t) = c.tanks.remove(&ck) {
            for p in crate::fluids::tank_blocks(&t, ck.1) {
                c.tank_of.remove(&(dim, p));
            }
            delete_thing(&ck);
            crate::cargo::stash_tank(&key, rel(ck.1, middle), t.capacity(), t.fluid.clone());
        }
    }
    crate::belt::stash(c, dim, &set, middle, &key);
    for (b, s) in states {
        if s.starts_with("create:") {
            c.changed(b, &s, "minecraft:air");
        }
    }
    // Contraption controls can be switched while the structure moves, and doors opened.
    let controls: Vec<StructurePos> = controls_at.iter().map(|r| StructurePos { structure: id, x: r.x, y: r.y, z: r.z }).collect();
    if !controls.is_empty() {
        let _ = server::set_structure_clicks(id, &StructureClicks::These(controls));
    }
    Ok(id)
}

/// Where the blocks of a structure are now, rounded to the nearest block.
pub fn places(id: i32) -> Vec<BlockPos> {
    let Some(st) = server::get_structure(id) else { return Vec::new() };
    server::structure_blocks(id)
        .into_iter()
        .map(|b| {
            let v = st.turn.apply(Vec3::new(b.x as f64, b.y as f64, b.z as f64));
            let l = &st.at;
            BlockPos::in_dimension(l.dimension, (l.x + v.x).floor() as i32, (l.y + v.y).floor() as i32, (l.z + v.z).floor() as i32)
        })
        .collect()
}

thread_local! {
    /// Structures that have arrived with somebody on them, and for how many ticks they have stood still.
    static ARRIVED: std::cell::RefCell<HashMap<i32, u32>> = Default::default();
}

/// How long one stands still under its riders before it turns back into blocks, in ticks.
const SETTLES: u32 = 10;

/// Whether a structure that has just arrived at `to` has to wait there before it is put down. Who is carried up comes a little
/// after the floor: were it blocks at once, their feet would be in those, and they would fall through or be
/// pushed out at the side. (It glides the last bit, for who stands on it is not taken along by a jump.)
pub fn settles(id: i32, to: Vec3) -> bool {
    ARRIVED.with(|a| {
        let mut a = a.borrow_mut();
        let waited = a.get(&id).copied().unwrap_or(0);
        if waited >= SETTLES || waited == 0 && server::structure_standing(id).is_empty() {
            a.remove(&id);
            return false;
        }
        if waited == 0 {
            let _ = server::move_structure(id, to, Turn::NONE, 2);
        }
        a.insert(id, waited + 1);
        true
    })
}

/// Whether a structure may change a block: whether the place it was put together at may, by the claims. (After a
/// restart: the place it is seen at first.)
fn may(me: &str, pos: BlockPos) -> bool {
    HOMES.with(|h| {
        let mut h = h.borrow_mut();
        if h.len() > 4096 {
            h.clear();
        }
        claims::machine(*h.entry(me.to_string()).or_insert(pos), pos)
    })
}

/// Puts a structure's blocks down where it is; the port's own blocks among them start
/// working again there, and its chassis and glue come back where they landed. False when
/// something is in the way (it stays a structure).
pub fn land(c: &mut Create, id: i32) -> bool {
    let at = places(id);
    let Some(st) = server::get_structure(id) else { return false };
    let key = uuid(id);
    if !at.iter().all(|b| may(&key, *b)) {
        return false;
    }
    // What came in its way meanwhile makes way (`addBlocksToWorld`): a crop its harvester has just planted, gravel
    // that fell there. Only what nothing breaks stops it.
    for b in &at {
        let s = server::get_block(*b);
        if passes_through(&s) || needs_moving(&s) && movable(&s) && server::get_block_info(&s).is_some_and(|i| i.hardness >= 0.0) {
            server::break_block(*b, true);
        }
    }
    if server::land_structure(id).is_err() {
        return false;
    }
    let dim = state::dim_id(st.at.dimension);
    let place = |r: Pos| {
        let v = st.turn.apply(Vec3::new(r.x as f64, r.y as f64, r.z as f64));
        Pos::new((st.at.x + v.x).floor() as i32, (st.at.y + v.y).floor() as i32, (st.at.z + v.z).floor() as i32)
    };
    let carried = crate::carried::of(c, &key);
    let (mut put, mut set) = (Vec::new(), Vec::new());
    for (r, ch) in carried.chassis {
        // Sticky sides turn with the chassis.
        let mut sticky = 0;
        for d in Dir::ALL {
            if ch.sticky & bit(d) != 0 {
                let (x, y, z) = d.normal();
                let v = st.turn.apply(Vec3::new(x as f64, y as f64, z as f64));
                if let Some(nd) = Dir::ALL.into_iter().find(|n| {
                    let (a, b, cc) = n.normal();
                    (a as f64 - v.x).abs() < 0.5 && (b as f64 - v.y).abs() < 0.5 && (cc as f64 - v.z).abs() < 0.5
                }) {
                    sticky |= bit(nd);
                }
            }
        }
        let k = (dim, place(r));
        set_chassis(c, k, Chassis { sticky, range: ch.range });
        set.push(k);
    }
    for (a, b) in carried.glue {
        let (a, b) = (place(a), place(b));
        let g = Glue { dim, min: Pos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)), max: Pos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)) };
        add_glue(c, dim, g.min, g.max);
        put.push(g);
    }
    let laid = carried.own.iter().map(|(r, id)| ((dim, place(*r)), id.clone())).collect();
    crate::carried::landed(c, &key, put, set, laid);
    for b in at {
        let s = server::get_block(b);
        if s.starts_with("create:") {
            c.changed(b, "minecraft:air", &s);
        }
    }
    unpack(c, &key, dim, &place, &|_| true);
    true
}

/// What the machines of a structure held is theirs again where its blocks are now; only of those
/// that `mine` picks by their place in it.
pub fn unpack(c: &mut Create, key: &str, dim: u8, place: &dyn Fn(Pos) -> Pos, mine: &dyn Fn(Pos) -> bool) {
    for (r, f) in taken(&MOVING_FILTERS, key) {
        if mine(r) {
            set_controls_filter((dim, place(r)), Some(&f));
        }
    }
    for (r, (h, punch)) in taken(&MOVING_HANDS, key) {
        let k = (dim, place(r));
        if mine(r) && world::id(&block(dim, k.1)) == crate::deployer::DEPLOYER {
            let d = c.deployers.entry(k).or_default();
            d.held = Some(h);
            d.punch = punch;
            let dd = d.clone();
            crate::deployer::save_deployer(&k, &dd);
        }
    }
    crate::belt::land(c, dim, key, place);
    // The tanks it carried have their fluid again.
    for (r, _, fluid) in crate::cargo::take_tanks(key) {
        if !mine(r) {
            continue;
        }
        if let Some((f, n)) = fluid {
            crate::fluids::fill(c, &(dim, place(r)), &f, n, false);
        }
    }
    // The vaults it carried have their items again; what no longer fits drops.
    for (r, v) in crate::cargo::take_all(key) {
        if !mine(r) {
            continue;
        }
        let k = (dim, place(r));
        for st in v.stacks {
            let mut left = crate::inv::insert(c, &k, &st.id, st.count, false);
            while left > 0 {
                let n = left.min(64);
                let _ = server::drop_item(&crate::assembly::stack(&st.id, n as u8), state::block_pos(&k).center());
                left -= n;
            }
        }
    }
}

type Held<T> = std::thread::LocalKey<std::cell::RefCell<HashMap<(String, Pos), T>>>;

/// Takes out what belongs to one structure.
fn taken<T>(from: &'static Held<T>, key: &str) -> Vec<(Pos, T)> {
    from.with(|m| {
        let mut m = m.borrow_mut();
        let mine: Vec<(String, Pos)> = m.keys().filter(|(u, _)| u == key).cloned().collect();
        mine.into_iter().filter_map(|k| m.remove(&k).map(|v| (k.1, v))).collect()
    })
}

/// Between the saved things of a structure's machines, and within one.
const THINGS: char = '\u{1e}';
const PARTS: char = '\u{1d}';

fn hands_key(uuid: &str) -> String {
    format!("cargohand/{uuid}")
}

/// Saves what a structure's deployers hold and how its controls and rollers are set.
fn save_hands(uuid: &str) {
    let mut out: Vec<String> = Vec::new();
    let mut line = |what: &str, p: Pos, v: String| out.push([what.to_string(), format!("{},{},{}", p.x, p.y, p.z), v].join(&PARTS.to_string()));
    MOVING_HANDS.with(|m| m.borrow().iter().filter(|(k, _)| k.0 == uuid).for_each(|(k, (h, punch))| line(if *punch { "punch" } else { "use" }, k.1, crate::deployer::encode_stack(h))));
    MOVING_FILTERS.with(|m| m.borrow().iter().filter(|(k, _)| k.0 == uuid).for_each(|(k, f)| line("filter", k.1, f.clone())));
    if out.is_empty() {
        crate::kept::delete(&hands_key(uuid));
    } else {
        crate::kept::set(&hands_key(uuid), out.join(&THINGS.to_string()));
    }
}

/// Reads that again when the server starts.
pub fn load_hands() {
    for name in crate::kept::names("cargohand/") {
        let Some(uuid) = name.strip_prefix("cargohand/") else { continue };
        for line in crate::kept::get(&name).unwrap_or_default().split(THINGS) {
            let p: Vec<&str> = line.splitn(3, PARTS).collect();
            let [what, at, v] = p[..] else { continue };
            let n: Vec<i32> = at.split(',').filter_map(|x| x.parse().ok()).collect();
            let [x, y, z] = n[..] else { continue };
            let k = (uuid.to_string(), Pos::new(x, y, z));
            if what == "filter" {
                MOVING_FILTERS.with(|m| m.borrow_mut().insert(k, v.to_string()));
            } else if let Some(h) = crate::deployer::decode_stack(v) {
                MOVING_HANDS.with(|m| m.borrow_mut().insert(k, (h, what == "punch")));
            }
        }
    }
}

/// The saved copies of all that a structure's machines held go.
pub fn forget_cargo(uuid: &str) {
    crate::cargo::forget(uuid);
    crate::belt::forget_riding(uuid);
    crate::kept::delete(&hands_key(uuid));
    let _ = taken(&MOVING_HANDS, uuid);
    let _ = taken(&MOVING_FILTERS, uuid);
}

/// After a crash: machines that are noted where the world has none (they were put down there after the world
/// was last saved) are forgotten, with what they hold: that is where the world has them.
pub fn forget_ghosts(c: &mut Create, ghosts: &[(Key, String)]) {
    let all: HashSet<Key> = ghosts.iter().map(|g| g.0).collect();
    for (k, _) in ghosts {
        if let Some(ck) = c.vault_of.get(k).copied() {
            if c.vaults.get(&ck).is_some_and(|v| v.blocks(ck.1).iter().all(|p| all.contains(&(k.0, *p)))) {
                c.vaults.get_mut(&ck).into_iter().for_each(|v| v.stacks.clear());
            }
        }
        if let Some(d) = c.deployers.get_mut(k) {
            d.held = None;
        }
    }
    let dims: HashSet<u8> = ghosts.iter().map(|g| g.0.0).collect();
    for dim in dims {
        let set: HashSet<Pos> = all.iter().filter(|k| k.0 == dim).map(|k| k.1).collect();
        crate::belt::stash(c, dim, &set, Pos::new(0, 0, 0), "ghosts");
        crate::belt::forget_riding("ghosts");
    }
    for (k, id) in ghosts {
        c.changed(state::block_pos(k), id, "minecraft:air");
    }
}

/// Crops a harvester takes when ripe (`HarvesterMovementBehaviour`), with the age they
/// are ripe at; it plants them again.
fn ripe(s: &str) -> Option<bool> {
    let id = world::id(s);
    let age: i32 = world::prop(s, "age").and_then(|a| a.parse().ok()).unwrap_or(-1);
    match id {
        "minecraft:wheat" | "minecraft:carrots" | "minecraft:potatoes" => Some(age >= 7),
        "minecraft:beetroots" | "minecraft:nether_wart" => Some(age >= 3),
        "minecraft:cocoa" => Some(age >= 2),
        "minecraft:sweet_berry_bush" => Some(age >= 2),
        "minecraft:pumpkin" | "minecraft:melon" => Some(true),
        // The crops of our plugin Homegrown.
        _ if id.starts_with("homegrown:") && id.ends_with("_seeds") => Some(age >= 3),
        _ => None,
    }
}

/// Crops that a structure goes through.
fn passes_through(s: &str) -> bool {
    ripe(s).is_some() && !matches!(world::id(s), "minecraft:pumpkin" | "minecraft:melon" | "minecraft:cocoa")
}

thread_local! {
    /// Contraption controls' filters (`ContraptionControlsBlockEntity.filtering`): which
    /// kind of actor a switched-off controls block stops (all of them without one). Those
    /// standing in the world by place, those on moving structures by structure and place in
    /// it.
    static FILTERS: std::cell::RefCell<HashMap<Key, String>> = Default::default();
    static MOVING_FILTERS: std::cell::RefCell<HashMap<(String, Pos), String>> = Default::default();
    /// What moving deployers hold, and whether they punch.
    static MOVING_HANDS: std::cell::RefCell<HashMap<(String, Pos), (ItemStack, bool)>> = Default::default();
    /// Create's own blocks that drills and the like broke since the last tick.
    static DUG: std::cell::RefCell<Vec<(BlockPos, String)>> = Default::default();
    /// Moving deployers' uses waiting for the next tick (they need the machines' state):
    /// the hand's key, the deployer's block, the way it faces, and the block ahead.
    static MOVING_USES: std::cell::RefCell<Vec<((String, Pos), BlockPos, Dir, BlockPos)>> = Default::default();
    /// Set while a cart's structure acts.
    static ON_CART: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Sets (or with `None` clears) the filter of the controls at `k`.
pub fn set_controls_filter(k: Key, filter: Option<&str>) {
    FILTERS.with(|f| match filter {
        Some(x) => {
            f.borrow_mut().insert(k, x.to_string());
            save_thing(&k, "controls", x.to_string());
        }
        None => {
            if f.borrow_mut().remove(&k).is_some() {
                delete_thing(&k);
            }
        }
    });
}

pub fn load_controls_filter(k: Key, data: &str) {
    FILTERS.with(|f| f.borrow_mut().insert(k, data.to_string()));
}

pub fn controls_filter(k: &Key) -> Option<String> {
    FILTERS.with(|f| f.borrow().get(k).cloned())
}

/// Whether switched-off controls among `offs` stop an actor of kind `kind`: any without a
/// filter stops every actor, one with a filter only actors of that kind.
fn stops(offs: &[Option<String>], kind: &str) -> bool {
    offs.iter().any(|f| f.as_deref().is_none_or(|x| x == kind))
}

thread_local! {
    /// The block each actor of a moving structure last reached: entities are hurt and thrown
    /// once for each new block (`visitNewPosition`).
    static VISITED: std::cell::RefCell<HashMap<(i32, i32, i32, i32), Pos>> = Default::default();
    /// Where each actor of a moving structure was the last time, to tell which way it goes.
    static WERE: std::cell::RefCell<HashMap<(i32, i32, i32, i32), Vec3>> = Default::default();
    /// Moving structures without a machine on them, and how often `act` still passes them by before
    /// it looks at their blocks again (Create itself puts no machine on one that moves).
    static IDLE: std::cell::RefCell<HashMap<i32, u32>> = Default::default();
}

const LOOKS_SPARED: u32 = 9;

/// Whether something that faces `front` goes backwards, by how far it came (`isActive` of drills, saws,
/// ploughs and rollers: they rest then).
fn backwards(way: Vec3, front: Dir) -> bool {
    let (x, y, z) = front.normal();
    let long = (way.x * way.x + way.y * way.y + way.z * way.z).sqrt();
    long > 1e-3 && (way.x * f64::from(x) + way.y * f64::from(y) + way.z * f64::from(z)) / long < -0.72
}

/// How far along `d` a structure has come since it stood at `from`. (What drives it goes by this and not by a
/// count of its own: where the two part, a machine would run on into what stands behind its end.)
pub fn come(id: i32, from: &Location, d: Dir) -> Option<f32> {
    let at = server::get_structure(id)?.at;
    let (x, y, z) = d.normal();
    Some(((at.x - from.x) * f64::from(x) + (at.y - from.y) * f64::from(y) + (at.z - from.z) * f64::from(z)) as f32)
}

/// How far from its machine at `k` to put down what it had on its way at `n` along `d`: on the
/// nearest block between `least` and `most` where the machine's own end and its load (which begins
/// one block further) have room, and if there is none, on the nearest.
pub fn nearest_room(k: &Key, d: Dir, load: Option<i32>, n: f32, least: f32, most: f32) -> f32 {
    let cells: Vec<Pos> = load.map(server::structure_blocks).unwrap_or_default().iter().map(|b| Pos::new(b.x, b.y, b.z)).collect();
    let free = |p: Pos| {
        let s = block(k.0, p);
        !needs_moving(&s) || matches!(world::id(&s), crate::piston::HEAD | crate::piston::POLE | crate::pulley::ROPE | crate::pulley::MAGNET)
    };
    let nearest = n.round().clamp(least, most);
    let (least, most) = (least as i32, most as i32);
    let fits = |m: i32| {
        let first = k.1.offset_by(d, m + 1);
        (least..=most).contains(&m) && (m == 0 || free(k.1.offset_by(d, m))) && cells.iter().all(|q| free(first.add(q.x, q.y, q.z)))
    };
    let from = nearest as i32;
    (0..=(most - least).min(64)).flat_map(|i| [from - i, from + i]).find(|m| fits(*m)).map_or(nearest, |m| m as f32)
}

/// Puts a structure down on the nearest block.
pub fn put_down_near(c: &mut Create, id: i32) -> bool {
    let _ = server::drive_structure(id, StructureMotion::STILL);
    if let Some(at) = server::get_structure(id).map(|s| s.at) {
        let _ = server::move_structure(id, Vec3::new(at.x.floor() + 0.5, at.y.floor() + 0.5, at.z.floor() + 0.5), Turn::NONE, 0);
    }
    land(c, id)
}

/// What the actors on a moving structure do (`MovementBehaviour`s): drills break the block
/// in front of them, saws fell what they cut (a whole tree for a log), harvesters take ripe
/// crops and plant them again, ploughs break plants and turn dirt to farmland.
/// A structure riding a minecart acts (`self_deploying` is earned there).
pub fn act_on_cart(id: i32) {
    ON_CART.with(|c| c.set(true));
    act(id);
    ON_CART.with(|c| c.set(false));
}

/// `DeployerMovementBehaviour.visitNewPosition`: a moving deployer in use mode places the
/// block it holds where it comes to, if there is room; rails take the shape of the rail
/// behind them.
fn deploy(me: &str, rel_at: Pos, here: BlockPos, front: Dir, ahead: BlockPos, back: BlockPos) {
    let key = (me.to_string(), rel_at);
    let Some((h, punch)) = MOVING_HANDS.with(|m| m.borrow().get(&key).cloned()) else { return };
    if h.count == 0 || !may(me, ahead) {
        return;
    }
    let id = crate::assembly::id_of(&h);
    // Anything but setting a block down in the open goes the way a standing deployer works
    // (`DeployerMovementBehaviour.activate`): punching, tools, bone meal, buckets, shears.
    let placing = !punch && world::is_passable(&server::get_block(ahead)) && crate::deployer::block_item(&id);
    if !placing {
        MOVING_USES.with(|u| u.borrow_mut().push((key, here, front, ahead)));
        return;
    }
    let mut state = id.clone();
    if id.ends_with("rail") {
        let behind = server::get_block(back);
        if let Some(shape) = world::prop(&behind, "shape") {
            let shape = if shape.contains('_') && !shape.starts_with("ascending") && !matches!(shape, "north_south" | "east_west") { "north_south" } else { shape };
            state = format!("{id}[shape={shape}]");
        }
    }
    if server::set_block(ahead, &state).is_err() {
        return;
    }
    MOVING_HANDS.with(|m| {
        if let Some(e) = m.borrow_mut().get_mut(&key) {
            e.0.count -= 1;
        }
    });
    save_hands(me);
    if id.ends_with("rail") && ON_CART.with(|c| c.get()) {
        crate::advancements::note_at(ahead.center(), "self_deploying");
    }
}

/// The moving deployers' waiting uses, done with the machines' state at hand.
pub fn run_moving_uses(c: &mut Create) {
    for (pos, was) in DUG.with(|d| std::mem::take(&mut *d.borrow_mut())) {
        c.changed(pos, &was, &server::get_block(pos));
    }
    let uses = MOVING_USES.with(|u| std::mem::take(&mut *u.borrow_mut()));
    for (key, here, front, ahead) in uses {
        let Some((h, punch)) = MOVING_HANDS.with(|m| m.borrow().get(&key).cloned()) else { continue };
        let left = crate::deployer::activate_moving(c, here, front, ahead, (h.count > 0).then_some(h.clone()), punch);
        MOVING_HANDS.with(|m| {
            if let Some(e) = m.borrow_mut().get_mut(&key) {
                e.0 = left.unwrap_or(ItemStack { count: 0, ..h });
            }
        });
        save_hands(&key.0);
    }
}

/// A roller's paving (`RollerBlockEntity`): the block it lays, from its filter slot, and how
/// (`RollingMode`): `tunnel` lays only the ground under it, `straight` also fills the gap
/// beneath down to the ground, `wide` fills it widening by a block on each side at each step
/// down. Kept as "block|mode" with the controls' filters, so it travels the same way.
pub const ROLLER_MODES: [&str; 3] = ["tunnel", "straight", "wide"];

pub fn roller_setting(k: &Key) -> (Option<String>, &'static str) {
    let Some(s) = controls_filter(k) else { return (None, ROLLER_MODES[0]) };
    let (block, mode) = s.split_once('|').unwrap_or((s.as_str(), ROLLER_MODES[0]));
    let mode = ROLLER_MODES.into_iter().find(|m| *m == mode).unwrap_or(ROLLER_MODES[0]);
    ((!block.is_empty()).then(|| block.to_string()), mode)
}

pub fn set_roller_setting(k: Key, block: Option<&str>, mode: &str) {
    if block.is_none() && mode == ROLLER_MODES[0] {
        set_controls_filter(k, None);
    } else {
        set_controls_filter(k, Some(&format!("{}|{mode}", block.unwrap_or(""))));
    }
}

/// The structure's chests and barrels, looked for once.
fn stores_of(id: i32, stores: &mut Option<Vec<StructurePos>>) -> &[StructurePos] {
    stores.get_or_insert_with(|| {
        server::structure_blocks(id)
            .into_iter()
            .map(|b| StructurePos { structure: id, x: b.x, y: b.y, z: b.z })
            .filter(|p| p.items().is_some())
            .collect()
    })
}

/// Breaks a block for a machine on a structure. What it drops goes into the chests, barrels and
/// vaults that move along, and lies on the ground only if there are none or they are full
/// (`MovementBehaviour.collectOrDropItem`).
fn dig(id: i32, me: &str, pos: BlockPos, stores: &mut Option<Vec<StructurePos>>) {
    if !may(me, pos) {
        return;
    }
    let vaults = crate::cargo::has(me);
    // (The server tells a plugin nothing of the blocks it breaks itself.)
    let was = server::get_block(pos);
    if was.starts_with("create:") {
        DUG.with(|d| d.borrow_mut().push((pos, was)));
    }
    if stores_of(id, stores).is_empty() && !vaults {
        server::break_block(pos, true);
        return;
    }
    let there = |e: &Entity| e.kind == "minecraft:item";
    let before: HashSet<i32> = server::entities_near(pos.center(), 1.5).into_iter().filter(there).map(|e| e.id).collect();
    server::break_block(pos, true);
    for e in server::entities_near(pos.center(), 1.5).into_iter().filter(|e| there(e) && !before.contains(&e.id)) {
        let Some(mut left) = e.item.clone() else { continue };
        let whole = left.count;
        for p in stores_of(id, stores) {
            if left.count == 0 {
                break;
            }
            if let Ok(rest) = p.insert(&left) {
                left.count = rest.map_or(0, |r| r.count);
            }
        }
        if left.count > 0 && vaults {
            left.count = crate::cargo::insert(me, &crate::assembly::id_of(&left), left.count.into(), false) as u8;
        }
        if left.count < whole {
            server::remove_entity(e.id);
            if left.count > 0 {
                let _ = server::drop_item(&left, e.location);
            }
        }
    }
}

/// Takes one `block` from the structure's chests and barrels.
fn take_from_stores(id: i32, block: &str, stores: &mut Option<Vec<StructurePos>>) -> bool {
    stores_of(id, stores).iter().any(|p| p.extract(Some(block), 1).ok().flatten().is_some_and(|i| i.count > 0))
}

/// `RollerMovementBehaviour`'s paving where a roller comes to: the ground under it becomes
/// its block, and in the fill modes the air beneath down to solid ground (12 blocks at most).
fn pave(id: i32, setting: &str, here: Pos, front: Dir, at: &dyn Fn(Pos) -> BlockPos, stores: &mut Option<Vec<StructurePos>>) {
    let (block, mode) = setting.split_once('|').unwrap_or((setting, "tunnel"));
    if block.is_empty() || server::get_block_info(block).is_none() {
        return;
    }
    let side = if matches!(front, Dir::North | Dir::South) { Dir::East } else { Dir::South };
    let ground = here.offset(Dir::Down);
    let me = uuid(id);
    let mut lay = |p: Pos| -> bool {
        if !may(&me, at(p)) {
            return false;
        }
        let s = server::get_block(at(p));
        if world::id(&s) == block {
            return true;
        }
        let replaceable = world::is_passable(&s) || (movable(&s) && server::get_block_info(&s).is_some_and(|i| i.hardness >= 0.0 && i.hardness < 50.0));
        if !replaceable || !take_from_stores(id, block, stores) {
            return false;
        }
        if !world::is_air(&s) && !world::is_passable(&s) {
            server::break_block(at(p), false);
        }
        server::set_block(at(p), block).is_ok()
    };
    if !lay(ground) || mode == "tunnel" {
        return;
    }
    for depth in 1..=12 {
        let width = if mode == "wide" { depth } else { 0 };
        let mut any_air = false;
        for w in -width..=width {
            let (sx, _, sz) = side.normal();
            let p = Pos::new(ground.x + sx * w, ground.y - depth, ground.z + sz * w);
            if world::is_passable(&server::get_block(at(p))) {
                any_air = true;
                if !lay(p) {
                    return;
                }
            }
        }
        if !any_air {
            return;
        }
    }
}

/// A player uses contraption controls on a moving structure: they switch its actors on or
/// off (`ContraptionControlsMovement`).
pub fn click_moving(player: &Player, click: &StructureClick) -> bool {
    if click.attack {
        return false;
    }
    let pos = click.target.pos;
    let Some(s) = pos.block() else { return false };
    let id = world::id(&s);
    if is_door(&s) {
        // A train's doors stay shut while it moves (`SlidingDoorBlock.use`, `isLocked`).
        if moving(pos.structure) {
            player.send_action_bar("§7The doors are locked while the train moves");
            return true;
        }
        let open = world::prop(&s, "open") != Some("true");
        let v = if open { "true" } else { "false" };
        let _ = pos.set_block(&world::with_prop(&s, "open", v));
        // The other half of a door.
        let dy = match world::prop(&s, "half") {
            Some("lower") => 1,
            Some("upper") => -1,
            _ => 0,
        };
        if dy != 0 {
            let other = StructurePos { structure: pos.structure, x: pos.x, y: pos.y + dy, z: pos.z };
            if let Some(o) = other.block().filter(|o| world::id(o) == id) {
                let _ = other.set_block(&world::with_prop(&o, "open", v));
            }
        }
        if let Some(st) = server::get_structure(pos.structure) {
            server::play_sound(if open { "minecraft:block.copper_door.open" } else { "minecraft:block.copper_door.close" }, st.at, 0.6, 1.2, None);
        }
        return true;
    }
    if !matches!(id, CONTROLS | CONTROLS_OFF) {
        return false;
    }
    let to = if id == CONTROLS { CONTROLS_OFF } else { CONTROLS };
    let f = world::prop(&s, "facing").unwrap_or("north");
    if pos.set_block(&format!("{to}[facing={f}]")).is_ok() {
        player.send_action_bar(if to == CONTROLS { "§6Contraption Controls§7: actors §aon" } else { "§6Contraption Controls§7: actors §coff" });
    }
    true
}

/// What the drills and other machines on a moving structure do where they are now.
pub fn act(id: i32) {
    if IDLE.with(|i| i.borrow_mut().get_mut(&id).is_some_and(|left| std::mem::replace(left, left.saturating_sub(1)) > 0)) {
        return;
    }
    let blocks = server::structure_blocks(id);
    let acts = |kind: &str| matches!(kind, DRILL | SAW | HARVESTER | PLOUGH | ROLLER | crate::elevator::CONTACT | crate::deployer::DEPLOYER);
    // (No blocks at all: it is away, and may be back the next time.)
    if blocks.is_empty() {
        return;
    }
    if !blocks.iter().any(|b| acts(world::id(&b.block))) {
        IDLE.with(|i| {
            let mut i = i.borrow_mut();
            if i.len() > 4096 {
                i.clear();
            }
            i.insert(id, LOOKS_SPARED);
        });
        return;
    }
    let Some(st) = server::get_structure(id) else { return };
    let l = st.at;
    let me = uuid(id);
    let offs: Vec<Option<String>> = blocks
        .iter()
        .filter(|b| world::id(&b.block) == CONTROLS_OFF)
        .map(|b| MOVING_FILTERS.with(|f| f.borrow().get(&(me.clone(), Pos::new(b.x, b.y, b.z))).cloned()))
        .collect();
    // The structure's chests and barrels, found when a roller first needs paving blocks.
    let mut stores: Option<Vec<StructurePos>> = None;
    for b in blocks {
        let kind = world::id(&b.block);
        if !acts(kind) {
            continue;
        }
        if kind != crate::elevator::CONTACT && stops(&offs, kind) {
            continue;
        }
        let Some(f) = facing(&b.block) else { continue };
        let v = st.turn.apply(Vec3::new(b.x as f64, b.y as f64, b.z as f64));
        let (fx, fy, fz) = f.normal();
        let fv = st.turn.apply(Vec3::new(fx as f64, fy as f64, fz as f64));
        let Some(front) = Dir::ALL.into_iter().find(|n| {
            let (a, bb, cc) = n.normal();
            (a as f64 - fv.x).abs() < 0.5 && (bb as f64 - fv.y).abs() < 0.5 && (cc as f64 - fv.z).abs() < 0.5
        }) else {
            continue;
        };
        let here = Pos::new((l.x + v.x).floor() as i32, (l.y + v.y).floor() as i32, (l.z + v.z).floor() as i32);
        let ahead = here.offset(front);
        let at = |p: Pos| BlockPos::in_dimension(l.dimension, p.x, p.y, p.z);
        let s = server::get_block(at(ahead));
        let now = Vec3::new(l.x + v.x, l.y + v.y, l.z + v.z);
        let was = WERE.with(|w| {
            let mut w = w.borrow_mut();
            if w.len() > 4096 {
                w.clear();
            }
            w.insert((id, b.x, b.y, b.z), now)
        });
        // (Saws still fell trees and harvesters still reap on their way back, which harms nothing that was built.)
        let tree = kind == SAW && (world::id(&s).ends_with("_log") || world::id(&s).ends_with("_leaves"));
        if matches!(kind, DRILL | SAW | PLOUGH | ROLLER) && !tree && was.is_some_and(|w| backwards(Vec3::new(now.x - w.x, now.y - w.y, now.z - w.z), front)) {
            continue;
        }
        // `BlockBreakingMovementBehaviour.visitNewPosition`: drills and saws hurt what stands
        // where they go, and they and ploughs throw it ahead (`throwEntity`).
        let entered = VISITED.with(|v| {
            let mut v = v.borrow_mut();
            if v.len() > 4096 {
                v.clear();
            }
            v.insert((id, b.x, b.y, b.z), ahead) != Some(ahead)
        });
        if kind == crate::deployer::DEPLOYER {
            if entered {
                // The rail behind: towards the structure's middle along the way it is out.
                let (dx, dz) = if v.x.abs() >= v.z.abs() { (-(v.x.signum() as i32), 0) } else { (0, -(v.z.signum() as i32)) };
                let back = Pos::new(ahead.x + dx, ahead.y, ahead.z + dz);
                deploy(&me, Pos::new(b.x, b.y, b.z), at(here), front, at(ahead), at(back));
            }
            continue;
        }
        if entered && matches!(kind, DRILL | SAW | PLOUGH) {
            let (fx, fy, fz) = front.normal();
            let boost = Vec3::new(fx as f64 * 0.5, fy as f64 * 0.5 + 0.125, fz as f64 * 0.5);
            let b = at(ahead);
            for e in server::entities_near(b.center(), 1.0) {
                let inside = |v: f64, lo: i32| v >= lo as f64 - 0.3 && v < lo as f64 + 1.3;
                if e.kind == "minecraft:item" || e.kind.ends_with("_display") || !inside(e.location.x, b.x) || !inside(e.location.y, b.y - 1) || !inside(e.location.z, b.z) {
                    continue;
                }
                if server::vehicle(e.id) == Some(id) {
                    continue;
                }
                if kind != PLOUGH {
                    server::damage(e.id, 5.0, None);
                }
                server::add_velocity(e.id, boost);
                if kind == PLOUGH && e.kind == "minecraft:falling_block" {
                    crate::advancements::note_at(e.location, "anvil_plough");
                }
            }
        }
        match kind {
            crate::elevator::CONTACT => {
                if world::id(&s) == crate::elevator::CONTACT
                    && world::prop(&s, "facing").and_then(Dir::from_name) == Some(front.opposite())
                {
                    crate::elevator::touch(at(ahead));
                }
            }
            DRILL | SAW => {
                if !needs_moving(&s) || !movable(&s) || server::get_block_info(&s).is_some_and(|i| i.hardness < 0.0) {
                    continue;
                }
                if kind == SAW && world::id(&s).ends_with("_log") {
                    fell(l.dimension, ahead, &mut |b| dig(id, &me, b, &mut stores));
                } else {
                    dig(id, &me, at(ahead), &mut stores);
                }
            }
            ROLLER => {
                // `RollerMovementBehaviour` in tunnel mode: what stands in the two blocks
                // over the ground ahead is crushed (portals and tracks are left), and
                // what is there gets hurt.
                for p in [ahead, ahead.offset(Dir::Up)] {
                    let s = server::get_block(at(p));
                    let info = server::get_block_info(&s);
                    if world::is_air(&s) || !info.as_ref().is_some_and(|i| i.solid && i.hardness >= 0.0) || world::id(&s).contains("portal") || world::id(&s).contains("track") {
                        continue;
                    }
                    if movable(&s) {
                        dig(id, &me, at(p), &mut stores);
                    }
                }
                let mid = at(ahead).center();
                for e in server::entities_near(mid, 1.0) {
                    if e.kind != "minecraft:item" && !e.kind.ends_with("_display") {
                        server::damage(e.id, 2.0, None);
                    }
                }
                if entered {
                    let setting = MOVING_FILTERS.with(|f| f.borrow().get(&(me.clone(), Pos::new(b.x, b.y, b.z))).cloned());
                    if let Some(setting) = setting {
                        pave(id, &setting, here, front, &at, &mut stores);
                    }
                }
            }
            HARVESTER => {
                for p in [here, ahead].into_iter().filter(|p| may(&me, at(*p))) {
                    let s = server::get_block(at(p));
                    match ripe(&s) {
                        Some(true) => {
                            dig(id, &me, at(p), &mut stores);
                            let id = world::id(&s).to_string();
                            if !matches!(id.as_str(), "minecraft:pumpkin" | "minecraft:melon") {
                                let replant = match world::prop(&s, "facing") {
                                    Some(fc) => format!("{id}[facing={fc}]"),
                                    None => id,
                                };
                                let _ = server::set_block(at(p), &replant);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ if !may(&me, at(ahead)) => {}
            _ => {
                // Plough: plants make way; dirt and grass under its path become farmland.
                if needs_moving(&s) && brittle(&s) || !needs_moving(&s) && !world::is_air(&s) && world::fluid(&s).is_none() {
                    server::break_block(at(ahead), true);
                }
                let under = at(ahead.offset(Dir::Down));
                if matches!(world::id(&server::get_block(under)), "minecraft:dirt" | "minecraft:grass_block" | "minecraft:dirt_path") {
                    let _ = server::set_block(under, "minecraft:farmland");
                }
            }
        }
    }
}

/// `TreeCutter`: the logs joined to a cut log, and the leaves on them, come down.
fn fell(dim: Dimension, start: Pos, cut: &mut dyn FnMut(BlockPos)) {
    let mut frontier = VecDeque::from([start]);
    let mut seen = HashSet::new();
    let mut n = 0;
    while let Some(p) = frontier.pop_front() {
        if !seen.insert(p) || n > 256 {
            continue;
        }
        let b = BlockPos::in_dimension(dim, p.x, p.y, p.z);
        let s = server::get_block(b);
        let id = world::id(&s);
        let log = id.ends_with("_log") || id.ends_with("_stem");
        let leaves = id.ends_with("_leaves") && world::prop(&s, "persistent") != Some("true");
        if !(log || leaves) {
            continue;
        }
        cut(b);
        n += 1;
        for dx in -1..=1 {
            for dy in 0..=1 {
                for dz in -1..=1 {
                    if (dx, dy, dz) != (0, 0, 0) {
                        frontier.push_back(p.add(dx, dy, dz));
                    }
                }
            }
        }
    }
}

/// The entity id of a structure saved by its uuid (ids change with a restart).
pub fn find(uuid: &str) -> Option<i32> {
    server::structures().into_iter().find(|id| server::get_entity(*id).is_some_and(|e| e.uuid == uuid))
}

/// A structure that is now another one (a train carriage come through a portal): what
/// rides with it moves to the new one.
pub fn rekey(c: &mut Create, old: i32, new: i32) {
    let (ko, kn) = (uuid(old), uuid(new));
    HOMES.with(|h| {
        let mut h = h.borrow_mut();
        if let Some(home) = h.remove(&ko) {
            h.insert(kn.clone(), home);
        }
    });
    crate::carried::rename(c, &ko, &kn);
    crate::belt::moved(&ko, &kn);
    MOVING_FILTERS.with(|m| {
        let mut m = m.borrow_mut();
        let keys: Vec<(String, Pos)> = m.keys().filter(|(u, _)| *u == ko).cloned().collect();
        for k in keys {
            if let Some(v) = m.remove(&k) {
                m.insert((kn.clone(), k.1), v);
            }
        }
    });
    MOVING_HANDS.with(|m| {
        let mut m = m.borrow_mut();
        let keys: Vec<(String, Pos)> = m.keys().filter(|(u, _)| *u == ko).cloned().collect();
        for k in keys {
            if let Some(v) = m.remove(&k) {
                m.insert((kn.clone(), k.1), v);
            }
        }
    });
    save_hands(&kn);
    for (r, v) in crate::cargo::take_all(&ko) {
        crate::cargo::stash(&kn, r, v);
    }
    for (r, cap, fluid) in crate::cargo::take_tanks(&ko) {
        crate::cargo::stash_tank(&kn, r, cap, fluid);
    }
    lock(new, moving(old));
    lock(old, false);
    wake(new);
}

/// What a structure that came up as a new entity needs to be told again: that it is solid, and that its controls and
/// doors can be clicked.
pub fn wake(new: i32) {
    let _ = server::set_structure_solid(new, true);
    let clicks: Vec<StructurePos> = server::structure_blocks(new)
        .into_iter()
        .filter(|b| matches!(world::id(&b.block), CONTROLS | CONTROLS_OFF) || is_door(&b.block))
        .map(|b| StructurePos { structure: new, x: b.x, y: b.y, z: b.z })
        .collect();
    if !clicks.is_empty() {
        let _ = server::set_structure_clicks(new, &StructureClicks::These(clicks));
    }
}

pub fn uuid(id: i32) -> String {
    server::get_entity(id).map(|e| e.uuid).or_else(|| crate::away::name(id)).unwrap_or_default()
}

/// Sends a structure straight on at `v` blocks a tick.
pub fn drive(id: i32, d: Dir, v: f64) {
    let (x, y, z) = d.normal();
    let motion = StructureMotion { velocity: Vec3::new(x as f64 * v, y as f64 * v, z as f64 * v), ..StructureMotion::STILL };
    let _ = server::drive_structure(id, motion);
}

/// The end of a linear chassis's own picture that faces `d` (top or bottom), the chassis lying
/// along `axis`: the picture has its top up and is turned as a log is.
fn picture_side(axis: Axis, d: Dir) -> &'static str {
    use Dir::*;
    match (axis, d) {
        (Axis::Y, Up) | (Axis::Z, North) | (Axis::X, East) => "top",
        _ => "bottom",
    }
}

/// The chassis at `k` shows slime on its sticky sides.
pub fn show_sticky(c: &Create, k: &Key) {
    let pos = state::block_pos(k);
    let now = server::get_block(pos);
    if !is_chassis(world::id(&now)) {
        return;
    }
    let axis = axis_of(&now);
    let ch = chassis_of(c, k.0, k.1);
    let mut want = now.clone();
    let sides: Vec<Dir> = Dir::ALL.into_iter().filter(|d| glueable(&now, *d)).collect();
    if world::id(&now) == RADIAL {
        let n = sides.iter().filter(|d| ch.sticky & bit(**d) != 0).count();
        want = world::with_prop(&want, "sticky", if n == 0 { "none" } else if n == sides.len() { "all" } else { "some" });
    } else {
        for d in sides {
            let prop = format!("sticky_{}", picture_side(axis, d));
            want = world::with_prop(&want, &prop, if ch.sticky & bit(d) != 0 { "true" } else { "false" });
        }
    }
    if want != now {
        let _ = server::set_block(pos, &want);
    }
}

/// A chassis or glue block changed: chassis are remembered with their sticky sides.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    if is_chassis(world::id(old)) && !is_chassis(world::id(new)) {
        if c.chassis.remove(&k).is_some() {
            delete_thing(&k);
        }
    }
}

/// Use on a chassis: a slime ball (or super glue) makes the side clicked sticky, or every
/// side when that one already is; sneaking with an empty hand takes the slime off it; an
/// empty hand sets its range. Super glue elsewhere: two clicks glue the box between.
pub fn interact(c: &mut Create, player: &Player, k: Key, here: &str, held: &str) -> bool {
    if is_chassis(world::id(here)) {
        let face = clicked_face(player, &k);
        let slime = held == "minecraft:slime_ball" || held == GLUE;
        if slime || (held.is_empty() && player.sneaking) {
            let Some(face) = face.filter(|f| glueable(here, *f)) else { return slime };
            let mut ch = chassis_of(c, k.0, k.1);
            if slime && ch.sticky & bit(face) != 0 {
                for d in Dir::ALL.into_iter().filter(|d| glueable(here, *d)) {
                    ch.sticky |= bit(d);
                }
            } else if slime {
                ch.sticky |= bit(face);
            } else {
                ch.sticky &= !bit(face);
            }
            c.chassis.insert(k, ch);
            save_chassis(c, &k);
            show_sticky(c, &k);
            let sides: Vec<&str> = Dir::ALL.into_iter().filter(|d| ch.sticky & bit(*d) != 0).map(|d| d.name()).collect();
            server::send_action_bar(player.id, &format!("§6Chassis§7: sticky sides: §f{}", if sides.is_empty() { "none".to_string() } else { sides.join(", ") }));
            let sound = if slime { "minecraft:block.slime_block.place" } else { "minecraft:block.slime_block.break" };
            server::play_sound(sound, state::block_pos(&k).center(), 0.5, 1.0, None);
            return true;
        }
        if held.is_empty() {
            let ch = chassis_of(c, k.0, k.1);
            let form = Form::input("Chassis")
                .label("Number of blocks attached from each sticky face.")
                .slider("Range", 1.0, MAX_CHASSIS_RANGE as f32, 1.0, ch.range as f32)
                .submit("Save");
            if let Ok(id) = panels::show_form(player, &form) {
                c.chassis_forms.insert(id, k);
            }
            return true;
        }
        if held != GLUE {
            return false;
        }
    }
    if held != GLUE {
        return false;
    }
    // A click again on the block just clicked, soon after, is the button still held (Bedrock
    // repeats it every few ticks), not a second corner: the box would be one block.
    let now = c.tick;
    if let Some((last, at)) = c.glue_last.insert(player.id, (k, now)) {
        if last == k && now.saturating_sub(at) < GLUE_REPEAT {
            c.glue_last.insert(player.id, (k, at));
            return true;
        }
    }
    if player.sneaking {
        let before = c.glue.len();
        let gone: Vec<Glue> = c.glue.iter().filter(|g| g.contains(k.0, k.1)).copied().collect();
        c.glue.retain(|g| !g.contains(k.0, k.1));
        for g in &gone {
            delete_thing(&glue_key(g));
        }
        if c.glue.len() != before {
            server::play_sound("minecraft:block.slime_block.break", state::block_pos(&k).center(), 0.5, 1.0, None);
            server::send_action_bar(player.id, "§6Super Glue§7: removed");
        }
        return true;
    }
    match c.glue_first.remove(&player.id) {
        Some(first) if first.0 == k.0 => {
            let (a, b) = (first.1, k.1);
            if (a.x - b.x).abs() > GLUE_RANGE || (a.y - b.y).abs() > GLUE_RANGE || (a.z - b.z).abs() > GLUE_RANGE {
                server::send_action_bar(player.id, "§cToo far apart");
                return true;
            }
            let g = Glue { dim: k.0, min: Pos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)), max: Pos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)) };
            c.glue.retain(|o| o.dim != g.dim || o.min != g.min);
            c.glue.push(g);
            save_thing(&glue_key(&g), "glue", format!("{}|{}|{}", g.max.x, g.max.y, g.max.z));
            server::play_sound("minecraft:block.slime_block.place", state::block_pos(&k).center(), 0.5, 1.2, None);
            show_glue(&g);
            let n = (g.max.x - g.min.x + 1) * (g.max.y - g.min.y + 1) * (g.max.z - g.min.z + 1);
            server::send_action_bar(player.id, &format!("§6Super Glue§7: glued §f{n} §7blocks"));
            crate::advancements::award(c, &player.name, "super_glue");
        }
        _ => {
            c.glue_first.insert(player.id, k);
            server::send_action_bar(player.id, "§6Super Glue§7: now click the opposite corner");
        }
    }
    true
}

/// A form's answer: the chassis's range.
pub fn range_form(c: &mut Create, k: Key, range: f32) {
    let mut ch = chassis_of(c, k.0, k.1);
    ch.range = (range as u8).clamp(1, MAX_CHASSIS_RANGE);
    c.chassis.insert(k, ch);
    save_chassis(c, &k);
}

/// `SuperGlueSelectionHandler`: a player holding super glue sees green outlines, of the
/// box being picked (from the first corner to the block looked at) or, before a first
/// corner, of the glued boxes near them.
pub fn glue_tick(c: &mut Create) {
    if c.tick % 10 != 3 {
        return;
    }
    for p in world::players().iter() {
        if p.held_item.as_ref().is_none_or(|s| s.id != GLUE) {
            if c.glue_first.contains_key(&p.id) && p.held_item.is_some() {
                // Switched to something else: Create drops the half-made selection.
                c.glue_first.remove(&p.id);
            }
            continue;
        }
        let dim = state::key(&BlockPos::in_dimension(p.location.dimension, 0, 0, 0)).0;
        let looked = world::looked_at(p, 6.0).map(|b| state::key(&b)).filter(|k| k.0 == dim);
        if let Some(first) = c.glue_first.get(&p.id).copied().filter(|f| f.0 == dim) {
            let b = looked.map(|k| k.1).unwrap_or(first.1);
            let far = (first.1.x - b.x).abs() > GLUE_RANGE || (first.1.y - b.y).abs() > GLUE_RANGE || (first.1.z - b.z).abs() > GLUE_RANGE;
            let g = Glue { dim, min: Pos::new(first.1.x.min(b.x), first.1.y.min(b.y), first.1.z.min(b.z)), max: Pos::new(first.1.x.max(b.x), first.1.y.max(b.y), first.1.z.max(b.z)) };
            outline(&g, if far { "minecraft:angry_villager" } else { "minecraft:happy_villager" }, p.id);
            continue;
        }
        let (px, py, pz) = (p.location.x as i32, p.location.y as i32, p.location.z as i32);
        let mut near: Vec<Glue> = c
            .glue
            .iter()
            .filter(|g| g.dim == dim && g.min.x - 16 <= px && px <= g.max.x + 16 && g.min.y - 16 <= py && py <= g.max.y + 16 && g.min.z - 16 <= pz && pz <= g.max.z + 16)
            .copied()
            .collect();
        // The one looked at first; a few at most, since Bedrock is sent each particle alone.
        near.sort_by_key(|g| !looked.is_some_and(|k| g.contains(k.0, k.1)));
        for g in near.iter().take(3) {
            outline(g, "minecraft:happy_villager", p.id);
        }
    }
}

/// Particles along the twelve edges of a box of blocks, one a block, for one player.
fn outline(g: &Glue, particle: &str, player: i32) {
    let lo = [g.min.x as f64, g.min.y as f64, g.min.z as f64];
    let hi = [g.max.x as f64 + 1.0, g.max.y as f64 + 1.0, g.max.z as f64 + 1.0];
    let dimension = state::dimension(g.dim);
    // A big box gets its particles further apart: about 150 at most.
    let length: f64 = (0..3).map(|i| 4.0 * (hi[i] - lo[i])).sum();
    let step = (length / 150.0).ceil().max(1.0);
    for i in 0..3 {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let n = ((hi[i] - lo[i]) / step).ceil() as i32;
        for (a, b) in [(lo[j], lo[k]), (lo[j], hi[k]), (hi[j], lo[k]), (hi[j], hi[k])] {
            for t in 0..=n {
                let mut at = [0.0; 3];
                at[i] = (lo[i] + t as f64 * step).min(hi[i]);
                at[j] = a;
                at[k] = b;
                let loc = Location { dimension, x: at[0], y: at[1], z: at[2], yaw: 0.0, pitch: 0.0 };
                let _ = server::spawn_particle(particle, loc, 1, Vec3::new(0.0, 0.0, 0.0), 0.0, Some(player));
            }
        }
    }
}

/// Slime drips round the edges of a glued box, so it can be seen.
fn show_glue(g: &Glue) {
    let at = |x: i32, y: i32, z: i32| state::block_pos(&(g.dim, Pos::new(x, y, z))).center();
    for (x, y, z) in [(g.min.x, g.min.y, g.min.z), (g.max.x, g.max.y, g.max.z), (g.min.x, g.max.y, g.max.z), (g.max.x, g.min.y, g.min.z)] {
        let _ = server::spawn_particle("minecraft:item_slime", at(x, y, z), 12, Vec3::new(0.4, 0.4, 0.4), 0.0, None);
    }
}

/// Which side of the block at `k` the player is looking at.
pub fn clicked_face(player: &Player, k: &Key) -> Option<Dir> {
    // The click being handled says (API 0.29); otherwise, where they look.
    if let Some(b) = server::clicked().filter(|b| state::key(&b.pos) == *k) {
        return Dir::from_name(direction_name(b.face));
    }
    let b = player.target_block(8.0)?;
    (state::key(&b.pos) == *k).then(|| Dir::from_name(direction_name(b.face))).flatten()
}

pub fn direction_name(d: Direction) -> &'static str {
    match d {
        Direction::Up => "up",
        Direction::Down => "down",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let s = block(k.0, k.1);
    if !is_chassis(world::id(&s)) {
        return None;
    }
    let ch = chassis_of(c, k.0, k.1);
    let sticky: Vec<&str> = Dir::ALL.into_iter().filter(|d| ch.sticky & bit(*d) != 0).map(|d| d.name()).collect();
    Some(format!(
        "§6Chassis§7: range §f{} §7| sticky: §f{}",
        ch.range,
        if sticky.is_empty() { "none".to_string() } else { sticky.join(", ") }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drill_rests_on_its_way_back() {
        assert!(backwards(Vec3::new(0.0, 0.0, -0.1), Dir::South));
        assert!(!backwards(Vec3::new(0.0, 0.0, 0.1), Dir::South));
        assert!(!backwards(Vec3::new(0.0, 0.0, 0.0), Dir::South) && !backwards(Vec3::new(0.1, 0.0, 0.0), Dir::South));
    }

    #[test]
    fn rules() {
        assert!(sticks("minecraft:slime_block", "minecraft:stone"));
        assert!(!sticks("minecraft:slime_block", "minecraft:honey_block"));
        assert!(sticks("minecraft:slime_block", "minecraft:slime_block"));
        assert!(!sticks("minecraft:stone", "minecraft:dirt"));
        assert_eq!(attached_to("minecraft:wall_torch[facing=east]"), vec![Dir::West]);
        assert_eq!(attached_to("minecraft:torch"), vec![Dir::Down]);
        assert_eq!(attached_to("minecraft:stone_button[face=ceiling,facing=north,powered=false]"), vec![Dir::Up]);
        assert!(!needs_moving("minecraft:short_grass"));
        assert!(not_supportive("create:mechanical_harvester[facing=east]", Dir::East) && !not_supportive("create:mechanical_harvester[facing=east]", Dir::Up));
        assert!(ripe("homegrown:corn_seeds[age=3]") == Some(true) && ripe("homegrown:corn_seeds[age=1]") == Some(false) && ripe("homegrown:sprinkler").is_none());
        assert!(!movable("minecraft:obsidian"));
        let g = Glue { dim: 0, min: Pos::new(0, 0, 0), max: Pos::new(1, 0, 0) };
        assert!(g.contains(0, Pos::new(1, 0, 0)) && !g.contains(0, Pos::new(2, 0, 0)));
    }
}
