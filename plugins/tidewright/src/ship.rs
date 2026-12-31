//! A ship at sea: a moving structure of Flint, and what Tidewright knows about it.
//!
//! The sea does not make way for a ship: her rooms are full of the world's water as far as
//! the server goes. Players see and feel none of it, because they are shown air wherever a
//! dry room is (`veil`), and they are given breath while they are in one.

use crate::blocks::{self, id};
use crate::hull::{self, Cell, Hull};
use crate::known::{Kind, Known, Marks, QuickBuild, Way, World};
use crate::power::{self, Power};
use crate::sea::{self, Drive, Helm, Lie, Motion, Rig, Trim};
use crate::store::{self, Saved};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Marks the models of a ship, so ones left over from a crash can be found.
pub const TAG: &str = "tidewright";
/// Ticks a model takes to glide to where it is told to go. It is told that far ahead.
const GLIDE: f64 = 4.0;
/// How many ticks ahead Flint tells players where a moving structure will be.
const LEAD: u64 = 5;
/// How far in front of the middle of its housing, just clear of it, the blades of a screw turn.
const BLADES_OUT: f64 = 0.62;
/// Who is this near sees the inside of a ship dry.
const SEEN_FROM: f64 = 48.0;
/// Nobody this near: she lies still.
const AWAKE: f64 = 100.0;
/// How long a place stays dry to the eye after the ship has left it, for clients that lag.
const LINGER: u64 = 3;
/// How far above a rider's feet a seat with no height is.
const SEAT_UP: f64 = 0.6;
/// Places a tick the sea fills, and a pump clears by hand and by engine.
const POUR: f64 = 0.25;
const PUMP: [f64; 2] = [0.1, 0.3];
/// What the one at the wheel bails out of a ship without a pump.
const BAIL: f64 = 0.03;
/// Water a tick through one hole that was shot in her, and how many holes let in all that can come.
const HOLE_POUR: f64 = 0.009;
/// Ticks until the timbers of a ship that is full through her holes have soaked up what takes her down.
const SOAKS: f64 = 400.0;
/// What stands in the place of a block that was shot away: nothing one sees or bumps into. (Air would have every other
/// block of her sent again to all who see her.)
const HOLE: &str = "minecraft:light[level=0]";
/// How long what a crew does at the wheel counts, in ticks.
const ORDERS: u64 = 60;
/// Ships with a crew sail on this far from the next player.
const CREW_AWAKE: f64 = 190.0;
/// Ticks a ship has to settle in the water after casting off before it can lap over her sides.
const SETTLE: u32 = 100;

struct Blades {
    at: Cell,
    way: Direction,
    entity: i32,
    /// Which way they turn to push her ahead.
    sign: f64,
    spin: f32,
}

pub struct Ship {
    pub id: i32,
    pub uuid: String,
    pub dimension: Dimension,
    pub name: String,
    pub m: Motion,
    pub hull: Hull,
    pub rig: Rig,
    pub trim: Trim,
    pub power: Power,
    pub helm_at: Cell,
    pub pilot: Option<i32>,
    seat: Option<Seat>,
    helm: Helm,
    /// What a crew that another plugin keeps does at the wheel, and until when it counts.
    orders: Option<(Helm, u64)>,
    /// What was shot away, and which blocks were there.
    pub holes: HashMap<Cell, String>,
    /// The places inside her while she was whole, and how many of them, by their height, the sea has for itself since
    /// she was shot to pieces.
    whole: Vec<Cell>,
    lost: Vec<(i32, usize)>,
    /// How many of those have filled so far.
    spilled: f64,
    /// Water in her timbers, which only comes once she has filled through a hole.
    soaked: f64,
    blades: Vec<Blades>,
    pub awake: bool,
    /// Being put down: she is left alone meanwhile.
    pub docking: bool,
    pub surface: Option<f64>,
    /// How far the waves of Groundswell lift her, if it is installed.
    pub heave: f64,
    swell: sea::Swell,
    columns: HashMap<(i32, i32), Option<f64>, QuickBuild>,
    sent: Option<(Vec3, f64, u64)>,
    /// Places in the world that are shown dry, and when they last had to be.
    veil: HashMap<Cell, u64, QuickBuild>,
    needed: Marks,
    /// `Known::news` when she last looked at the sea's top, and at her dry rooms.
    news: [u64; 2],
    veiled_at: Option<Motion>,
    dry: HashSet<Cell, QuickBuild>,
    /// The same places by their columns.
    dry_columns: Vec<([i32; 2], [i32; 2])>,
    viewers: HashSet<i32>,
    /// Water a tick that comes through blocks that are too deep.
    leak: f64,
    pub worst: Option<Cell>,
    pub stores: Vec<Cell>,
    /// Hatches somebody else may have opened or shut.
    pub recheck: Vec<Cell>,
    pub unsaved: bool,
    settle: u32,
    /// Blocks sailed with this pilot, and the deepest dive, since quests were last told.
    log: (f64, f64),
}

/// The blocks of one dimension.
struct Here(Dimension);

impl World for Here {
    fn block(&self, [x, y, z]: Cell) -> String {
        server::get_block(BlockPos::in_dimension(self.0, x, y, z))
    }

    fn there(&self, [x, y, z]: Cell) -> bool {
        server::is_loaded(BlockPos::in_dimension(self.0, x, y, z))
    }
}

fn kind(known: &mut Known, dimension: Dimension, at: Cell) -> Kind {
    known.at(dims::code(dimension), at, &Here(dimension))
}

/// Where the one at the wheel sits: they go with her whatever she runs into, and do not walk.
struct Seat {
    who: i32,
    entity: i32,
    /// Where their feet are on her.
    at: [f64; 3],
}

/// The hull of one ship as others run into it.
pub struct Obstacle {
    id: i32,
    dimension: Dimension,
    m: Motion,
    reach: f64,
    lo: Cell,
    hi: Cell,
    cells: Arc<HashSet<Cell, QuickBuild>>,
}

fn reach(h: &Hull) -> f64 {
    (0..3).map(|i| h.lo[i].abs().max(h.hi[i].abs()) as f64 + 1.0).map(|v| v * v).sum::<f64>().sqrt()
}

pub fn is_store(state: &str) -> bool {
    let i = id(state);
    matches!(i, "minecraft:chest" | "minecraft:trapped_chest" | "minecraft:barrel") || i.ends_with("shulker_box") || (i.starts_with("minecraft:") && i.ends_with("copper_chest"))
}

/// Blocks of a ship that do something when they are used at sea.
fn takes_clicks(state: &str) -> bool {
    let i = id(state);
    i == blocks::HELM
        || blocks::is_hatch(state)
        || i.ends_with("_gate")
        || is_store(state)
        || station(state).is_some()
        || blocks::is_burner(state)
        || is_gun(i)
        || matches!(i, "create:contraption_controls" | "create:contraption_controls_off")
}

/// How many of these places are not inside any more, by their height.
fn missing(whole: &[Cell], now: &Hull) -> Vec<(i32, usize)> {
    let now: HashSet<Cell, QuickBuild> = now.places().into_iter().collect();
    let mut all: Vec<(i32, usize)> = Vec::new();
    for c in whole.iter().filter(|c| !now.contains(*c)) {
        match all.iter_mut().find(|l| l.0 == c[1]) {
            Some(l) => l.1 += 1,
            None => all.push((c[1], 1)),
        }
    }
    all
}

fn is_hole(state: &str) -> bool {
    id(state) == "minecraft:light"
}

/// What closes a hole when nobody knows any more what was there.
const PATCH: &str = "minecraft:oak_planks";

/// Powderkeg's guns, which that plugin loads and fires itself when it hears of the click.
fn is_gun(id: &str) -> bool {
    matches!(id, "powderkeg:cannon" | "powderkeg:mortar" | "powderkeg:swivel_gun" | "powderkeg:rocket_rack")
}

pub fn station(state: &str) -> Option<Workstation> {
    Some(match id(state) {
        "minecraft:crafting_table" => Workstation::CraftingTable,
        "minecraft:loom" => Workstation::Loom,
        "minecraft:grindstone" => Workstation::Grindstone,
        "minecraft:stonecutter" => Workstation::Stonecutter,
        "minecraft:cartography_table" => Workstation::CartographyTable,
        "minecraft:smithing_table" => Workstation::SmithingTable,
        _ => return None,
    })
}

/// Where a ship is, from Flint's own account of it.
fn pose(id: i32) -> Option<(Dimension, [f64; 3], f64)> {
    let s = server::get_structure(id)?;
    let v = s.turn.apply(Vec3::new(1.0, 0.0, 0.0));
    Some((s.at.dimension, [s.at.x, s.at.y, s.at.z], v.z.atan2(v.x).to_degrees()))
}

impl Ship {
    /// Takes a structure on as a ship. None: it is not one, or not there.
    pub fn take_on(entity: i32, known: Option<Saved>) -> Option<Ship> {
        let list = server::structure_blocks(entity);
        let helm_at = list.iter().find(|b| id(&b.block) == blocks::HELM).map(|b| [b.x, b.y, b.z])?;
        let uuid = server::get_entity(entity)?.uuid;
        let (dimension, pos, yaw) = pose(entity)?;
        let mut hull = Hull::of(list.into_iter().map(|b| ([b.x, b.y, b.z], b.block)));
        // Screws give their place to a housing with blades that turn.
        let screws: Vec<(Cell, String)> = hull.blocks.iter().filter(|(_, s)| id(s) == blocks::SCREW).map(|(c, s)| (*c, s.clone())).collect();
        for (c, s) in &screws {
            let housing = blocks::renamed(s, blocks::SCREW_HOUSING);
            if let Err(e) = StructurePos::new(entity, c[0], c[1], c[2]).set_block(&housing) {
                warn!("a screw cannot be made ready: {e}");
            }
            hull.blocks.insert(*c, housing);
        }
        let s = known.or_else(|| store::load(&uuid)).unwrap_or_else(|| Saved { name: "Unnamed Ship".into(), ..Saved::default() });
        hull.flood(&s.wet);
        if let Err(e) = server::set_structure_solid(entity, true) {
            warn!("{} is not all she should be: {e}", s.name);
        }
        let holes: HashMap<Cell, String> = hull.blocks.iter().filter(|(_, s)| is_hole(s)).map(|(c, _)| (*c, PATCH.to_string())).collect();
        let whole = if holes.is_empty() {
            hull.places()
        } else {
            let mut mended = hull.clone();
            mended.blocks.extend(holes.clone());
            mended.reshaped();
            mended.places()
        };
        let mut stores: Vec<Cell> = hull.blocks.iter().filter(|(_, s)| is_store(s) || id(s) == "create:item_vault").map(|(c, _)| *c).collect();
        stores.sort_unstable();
        let lost = missing(&whole, &hull);
        let ship = Ship {
            id: entity,
            uuid,
            dimension,
            name: s.name,
            m: Motion { pos, yaw, ..Motion::default() },
            rig: Rig::of(&hull),
            dry: hull.dry().into_iter().collect(),
            dry_columns: hull::columns(&hull.dry()),
            hull,
            trim: s.trim,
            power: s.power,
            helm_at,
            pilot: None,
            seat: None,
            helm: Helm::default(),
            orders: None,
            holes,
            whole,
            lost,
            spilled: 0.0,
            soaked: 0.0,
            blades: Vec::new(),
            awake: false,
            docking: false,
            surface: None,
            heave: 0.0,
            swell: sea::Swell::default(),
            columns: HashMap::default(),
            sent: None,
            veil: HashMap::default(),
            needed: Marks::default(),
            news: [0; 2],
            veiled_at: None,
            viewers: HashSet::new(),
            leak: 0.0,
            worst: None,
            stores,
            recheck: Vec::new(),
            unsaved: true,
            settle: 0,
            log: (0.0, 0.0),
        };
        ship.listen();
        Some(ship)
    }

    /// Which of her blocks hear of clicks: those that do something, and those round a hole, to mend it.
    fn listen(&self) {
        let beside = |c: &Cell| self.holes.keys().any(|h| (0..3).all(|i| (h[i] - c[i]).abs() <= 1));
        let clicks = self.hull.blocks.iter().filter(|(c, s)| takes_clicks(s) || (!is_hole(s) && beside(c))).map(|(c, _)| self.pos(*c)).collect();
        if let Err(e) = server::set_structure_clicks(self.id, &StructureClicks::These(clicks)) {
            warn!("{} is not all she should be: {e}", self.name);
        }
    }

    // ---------- what guns do to her ----------

    /// Something strong hit her: breaks the block there, and more with more power (1: a round shot).
    pub fn struck(&mut self, at: Cell, power: f64, tick: u64) {
        if self.docking {
            return;
        }
        // (Dice that need no seed.)
        let mut dice = tick.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ ((at[0] as u64) << 20 ^ (at[1] as u64) << 10 ^ at[2] as u64);
        let mut roll = move || {
            dice = (dice ^ dice >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            dice = (dice ^ dice >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
            dice ^= dice >> 31;
            (dice % 1000) as f64 / 1000.0
        };
        let spared = |s: &str| id(s) == blocks::HELM || is_store(s) || id(s) == "create:item_vault" || is_gun(id(s)) || is_hole(s);
        // Iron holds what planks do not.
        let breaks = |s: &str| !spared(s) && blocks::rated(s) < 70.0 * power;
        let mut gone: Vec<Cell> = Vec::new();
        if self.hull.blocks.get(&at).is_some_and(|s| breaks(s)) {
            gone.push(at);
        }
        for d in hull::SIDES.iter().chain(&[[1, 1, 0], [-1, 1, 0], [0, 1, 1], [0, 1, -1], [1, -1, 0], [-1, -1, 0], [0, -1, 1], [0, -1, -1]]) {
            let c = hull::add(at, *d);
            let straight = d.iter().map(|v| v.abs()).sum::<i32>() == 1;
            let chance = if straight { 0.22 * power } else { 0.25 * (power - 1.0) };
            if roll() < chance && self.hull.blocks.get(&c).is_some_and(|s| breaks(s)) {
                gone.push(c);
            }
        }
        // What hangs on to her no more falls into the sea.
        let mut held = HashSet::from([self.helm_at]);
        let mut next = vec![self.helm_at];
        while let Some(c) = next.pop() {
            for d in hull::SIDES {
                let n = hull::add(c, d);
                if self.hull.blocks.get(&n).is_some_and(|s| !is_hole(s)) && !gone.contains(&n) && held.insert(n) {
                    next.push(n);
                }
            }
        }
        gone.extend(self.hull.blocks.iter().filter(|(c, s)| !held.contains(*c) && !spared(s)).map(|(c, _)| *c).collect::<Vec<_>>());
        gone.sort_unstable();
        gone.dedup();
        gone.retain(|c| match self.pos(*c).set_block(HOLE) {
            Ok(()) => true,
            Err(e) => {
                warn!("a hole in {} does not show: {e}", self.name);
                false
            }
        });
        if gone.is_empty() {
            return;
        }
        for c in gone {
            if let Some(was) = self.hull.blocks.insert(c, HOLE.to_string()) {
                self.holes.insert(c, was);
            }
            let _ = server::spawn_particle("minecraft:poof", self.spot(c.map(|v| v as f64)), 2, Vec3::new(0.3, 0.3, 0.3), 0.03, None);
        }
        self.reshaped();
    }

    fn reshaped(&mut self) {
        self.hull.reshaped();
        if self.holes.is_empty() {
            self.whole = self.hull.places();
        }
        self.lost = missing(&self.whole, &self.hull);
        self.rig = Rig::of(&self.hull);
        self.listen();
        self.wetted();
        self.hide_blades();
        if self.awake {
            self.show_blades();
        }
    }

    /// Closes the hole nearest to a place, with this block or the one that was there. False: there is none within reach.
    pub fn mend(&mut self, near: Cell, reach: i32, with: Option<&str>) -> bool {
        let far = |c: &Cell| (0..3).map(|i| (c[i] - near[i]).abs()).max().unwrap_or(0);
        let Some((c, was)) = self.holes.iter().filter(|(c, _)| far(c) <= reach).min_by_key(|(c, _)| (far(c), **c)).map(|(c, s)| (*c, s.clone())) else { return false };
        let block = with.unwrap_or(&was);
        if let Err(e) = self.pos(c).set_block(block) {
            warn!("a hole in {} stays open: {e}", self.name);
            return false;
        }
        self.holes.remove(&c);
        self.hull.blocks.insert(c, block.to_string());
        server::play_sound("minecraft:block.wood.place", self.spot(c.map(|v| v as f64)), 1.0, 0.8, None);
        self.reshaped();
        true
    }

    /// Before she becomes blocks again: a hole is nothing then.
    pub fn clear_holes(&mut self) {
        for (c, _) in self.holes.drain() {
            if let Err(e) = StructurePos::new(self.id, c[0], c[1], c[2]).set_block("minecraft:air") {
                warn!("a hole stays in {}: {e}", self.name);
            }
            self.hull.blocks.remove(&c);
        }
    }

    // ---------- a crew of another plugin ----------

    /// The crew that another plugin keeps does this at the wheel, for the next moments.
    pub fn ordered(&mut self, throttle: f64, turn: f64, tick: u64) {
        self.orders = Some((Helm { throttle: throttle.clamp(-1.0, 1.0), turn: turn.clamp(-1.0, 1.0), climb: 0.0, manned: true }, tick + ORDERS));
    }

    pub fn has_crew(&self, tick: u64) -> bool {
        self.orders.is_some_and(|(_, until)| until > tick)
    }

    /// How full of water she is, of 1.
    fn full(&self) -> f64 {
        (self.hull.water() + self.spilled) / self.whole.len().max(1) as f64
    }

    /// What lies open to the sea fills as far as the sea stands, bit by bit.
    fn spill(&mut self, line: i32, rate: f64) {
        if self.lost.is_empty() && self.spilled == 0.0 {
            return;
        }
        let lost = |line: i32| self.lost.iter().filter(|l| l.0 <= line).map(|l| l.1).sum::<usize>() as f64;
        let (open, all) = (lost(line), lost(i32::MAX));
        if self.spilled > all {
            // Holes were closed: what came in is in her rooms again.
            self.hull.pump(all - self.spilled);
            self.spilled = all;
        }
        self.spilled += (open - self.spilled).clamp(-rate, rate);
    }

    /// How she is, for other plugins: a line of JSON.
    pub fn told(&self) -> String {
        format!(
            "{{\"name\":\"{}\",\"water\":{:.3},\"holes\":{},\"sunk\":{:.2},\"pilot\":{},\"awake\":{}}}",
            self.name.replace('\\', "").replace('"', "'"),
            self.full(),
            self.holes.len(),
            self.sunk(),
            self.pilot.map_or("null".to_string(), |p| p.to_string()),
            self.awake
        )
    }

    pub fn save(&mut self) {
        let s = Saved { name: self.name.clone(), trim: self.trim, power: self.power.clone(), wet: self.hull.wet().into_iter().collect() };
        store::save(&self.uuid, &s);
        self.unsaved = false;
    }

    pub fn pos(&self, c: Cell) -> StructurePos {
        StructurePos::new(self.id, c[0], c[1], c[2])
    }

    pub fn location(&self) -> Location {
        self.spot([0.0; 3])
    }

    /// Where a point of the ship is in the world.
    pub fn spot(&self, p: [f64; 3]) -> Location {
        let [x, y, z] = sea::place(&self.m, p);
        Location { yaw: self.m.yaw as f32, ..Location::in_dimension(self.dimension, x, y, z) }
    }

    /// Where somebody is on her, if they are.
    pub fn aboard(&self, l: &Location) -> Option<[f64; 3]> {
        if l.dimension != self.dimension {
            return None;
        }
        let p = sea::aboard(&self.m, [l.x, l.y, l.z]);
        let (lo, hi) = (self.hull.lo, self.hull.hi);
        let within = p[0] > lo[0] as f64 - 1.0
            && p[0] < hi[0] as f64 + 1.0
            && p[2] > lo[2] as f64 - 1.0
            && p[2] < hi[2] as f64 + 1.0
            && p[1] > lo[1] as f64 - 0.6
            && p[1] < hi[1] as f64 + 3.0;
        within.then_some(p)
    }

    pub fn is_dry(&self, l: &Location) -> bool {
        l.dimension == self.dimension && self.dry.contains(&sea::cell(sea::aboard(&self.m, [l.x, l.y, l.z])))
    }

    pub fn depth(&self) -> Option<f64> {
        self.surface.map(|s| s - (self.m.pos[1] + self.hull.lo[1] as f64 - 0.5))
    }

    /// The top of the sea as she feels it: that of the wave she rides on. (In a trough the still
    /// sea stands higher than her rim, and does not run in.)
    fn waterline(&self) -> Option<f64> {
        self.surface.map(|s| s + self.swell.up)
    }

    /// How far her highest block is under water.
    fn sunk(&self) -> f64 {
        self.waterline().map_or(0.0, |s| s - (self.m.pos[1] + self.hull.hi[1] as f64 + 0.5)).max(0.0)
    }

    /// Whole blocks sailed and dived with this pilot since this was last asked.
    pub fn logged(&mut self) -> (u32, u32) {
        let (far, deep) = (self.log.0.floor(), self.log.1.floor());
        self.log = (self.log.0 - far, 0.0);
        (far as u32, deep as u32)
    }

    /// The bottom of the sea below her keel, in blocks.
    pub fn below(&self) -> Option<i32> {
        let [x, y, z] = [self.m.pos[0], self.m.pos[1] + self.hull.lo[1] as f64 - 1.0, self.m.pos[2]].map(|v| v.floor() as i32);
        (0..128).find(|d| !blocks::is_open(&server::get_block(BlockPos::in_dimension(self.dimension, x, y - d, z))))
    }

    pub fn obstacle(&self) -> Obstacle {
        Obstacle { id: self.id, dimension: self.dimension, m: self.m, reach: reach(&self.hull), lo: self.hull.lo, hi: self.hull.hi, cells: self.hull.shell.clone() }
    }

    // ---------- waking and resting ----------

    pub fn look_round(&mut self, players: &[Player], tick: u64) {
        let reaches = if self.has_crew(tick) { CREW_AWAKE } else { AWAKE };
        let here = self.location();
        let far = |p: &Player| if p.location.dimension == self.dimension { p.location.distance(&here) - reach(&self.hull) } else { f64::MAX };
        let awake = players.iter().any(|p| far(p) < reaches);
        let near: HashSet<i32> = players.iter().filter(|p| far(p) < SEEN_FROM).map(|p| p.id).collect();
        if awake && !self.awake {
            self.awake = true;
            self.sent = None;
            self.show_blades();
        } else if !awake && self.awake {
            self.rest();
        }
        let gone: Vec<i32> = self.viewers.difference(&near).copied().collect();
        for who in gone {
            self.viewers.remove(&who);
            if players.iter().any(|p| p.id == who) {
                self.tell(who, self.veil.keys(), None);
            }
        }
        for who in near {
            if self.viewers.insert(who) {
                self.tell(who, self.veil.keys(), Some("minecraft:air"));
            }
        }
    }

    /// She stops, and nothing of her but the structure is left in the world.
    pub fn rest(&mut self) {
        self.awake = false;
        self.m.vel = [0.0; 3];
        self.m.spin = 0.0;
        let still = StructureMotion { velocity: Vec3::new(0.0, 0.0, 0.0), axis: Vec3::new(0.0, 1.0, 0.0), degrees: 0.0 };
        let _ = server::drive_structure(self.id, still);
        self.let_go();
        self.hide_blades();
        self.lift_veil();
        if self.unsaved {
            self.save();
        }
    }

    pub fn show_blades(&mut self) {
        self.hide_blades();
        for (c, s) in self.hull.blocks.iter().filter(|(_, s)| id(s) == blocks::SCREW_HOUSING) {
            let way = Direction::facing(s).unwrap_or(Direction::North);
            let at = self.blades_at(*c, way, &self.m);
            match server::spawn_model("tidewright:screw_blades", at, ModelPose::facing(way)) {
                Ok(entity) => {
                    let _ = server::merge_entity_data(entity, &format!("{{Tags:[\"{TAG}\"],teleport_duration:{}}}", GLIDE as i32));
                    server::teleport(entity, at);
                    let astern = self.rig.screws.iter().find(|s| s.0 == *c).is_some_and(|s| s.1);
                    self.blades.push(Blades { at: *c, way, entity, sign: if astern { 1.0 } else { -1.0 }, spin: 0.0 });
                }
                Err(e) => warn!("a screw of {} cannot be shown: {e}", self.name),
            }
        }
    }

    pub fn hide_blades(&mut self) {
        for b in self.blades.drain(..) {
            server::remove_entity(b.entity);
        }
    }

    pub fn owns(&self, entity: i32) -> bool {
        self.blades.iter().any(|b| b.entity == entity) || self.seat.as_ref().is_some_and(|s| s.entity == entity)
    }

    fn blades_at(&self, c: Cell, way: Direction, m: &Motion) -> Location {
        let (dx, dy, dz) = way.step();
        let p = [c[0] as f64 + dx as f64 * BLADES_OUT, c[1] as f64 + dy as f64 * BLADES_OUT, c[2] as f64 + dz as f64 * BLADES_OUT];
        let [x, y, z] = sea::place(m, p);
        Location { yaw: m.yaw as f32, ..Location::in_dimension(self.dimension, x, y, z) }
    }

    /// Where she will be when what is sent now has glided there.
    fn ahead(&self) -> Motion {
        Motion {
            pos: std::array::from_fn(|i| self.m.pos[i] + self.m.vel[i] * GLIDE),
            yaw: self.m.yaw + self.m.spin * GLIDE,
            ..self.m
        }
    }

    fn turn_blades(&mut self, moved: bool) {
        let ahead = self.ahead();
        let throttle = self.helm.throttle;
        for i in 0..self.blades.len() {
            let b = &self.blades[i];
            if moved {
                server::teleport(b.entity, self.blades_at(b.at, b.way, &ahead));
            }
            // In steps, so that a changing load does not send a packet each tick.
            let spin = ((self.power.rpm(&b.at).abs().min(128.0) * throttle * b.sign * 6.0 / 20.0) / 3.0).round() as f32 * 3.0;
            if spin != b.spin {
                if let Err(e) = server::spin_model(b.entity, ModelAxis::Z, spin) {
                    warn!("a screw of {} does not turn: {e}", self.name);
                }
                self.blades[i].spin = spin;
            }
        }
    }

    // ---------- the helm ----------

    /// She has just cast off.
    pub fn launched(&mut self) {
        self.settle = SETTLE;
    }

    pub fn take_helm(&mut self, p: &Player) {
        self.let_go();
        self.pilot = Some(p.id);
        let at = self.aboard(&p.location).unwrap_or_else(|| {
            let [x, y, z] = self.helm_at.map(|v| v as f64);
            [x, y + 0.5, z]
        });
        // On Bedrock an empty text display is a stand at no size, which people can sit on.
        let data = format!("{{Tags:[\"{TAG}\"],teleport_duration:{},background:0,text:\"\"}}", GLIDE as i32);
        let sits = server::spawn_entity("minecraft:text_display", self.seat_at(at, &self.m), Some(&data)).and_then(|entity| {
            self.seat = Some(Seat { who: p.id, entity, at });
            server::mount(p.id, entity)
        });
        if let Err(e) = sits {
            warn!("{} has to stand at the wheel of {}: {e}", p.name, self.name);
            self.leave_seat();
            p.hold_still(true);
        }
    }

    fn seat_at(&self, at: [f64; 3], m: &Motion) -> Location {
        let [x, y, z] = sea::place(m, [at[0], at[1] + SEAT_UP, at[2]]);
        Location::in_dimension(self.dimension, x, y, z)
    }

    /// Where on her somebody stands or sits, if they are aboard.
    pub fn place_of(&self, p: &Player) -> Option<[f64; 3]> {
        match &self.seat {
            Some(s) if s.who == p.id => Some(s.at),
            _ => self.aboard(&p.location),
        }
    }

    /// The seat goes, and whoever sat on it stands on the deck.
    fn leave_seat(&mut self) {
        let Some(s) = self.seat.take() else { return };
        let to = self.spot(s.at);
        server::dismount(s.who);
        server::remove_entity(s.entity);
        // Not somebody who died, or whom something took away.
        if let Some(p) = server::get_player(s.who) {
            if p.health > 0.0 && p.location.dimension == to.dimension && p.location.distance(&to) < 6.0 {
                server::teleport(p.id, Location { y: to.y + 0.08, yaw: p.location.yaw, pitch: p.location.pitch, ..to });
            }
        }
    }

    pub fn let_go(&mut self) {
        if let Some(who) = self.pilot.take() {
            server::hold_still(who, false);
        }
        self.leave_seat();
        self.helm = Helm::default();
    }

    /// What the pilot's keys ask for. False: nobody is at the helm any more.
    fn hear_pilot(&mut self, players: &[Player], tick: u64) -> bool {
        let Some(who) = self.pilot else {
            if let Some((h, until)) = self.orders {
                self.helm = if until > tick { h } else { Helm::default() };
                self.orders = self.orders.filter(|o| o.1 > tick);
            }
            return false;
        };
        let at = self.spot(self.helm_at.map(|v| v as f64));
        let there = players
            .iter()
            .find(|p| p.id == who)
            .filter(|p| !p.sneaking && p.health > 0.0 && p.location.dimension == self.dimension && p.location.distance(&at) < 6.0)
            .filter(|_| self.seat.as_ref().is_none_or(|s| server::vehicle(who) == Some(s.entity)));
        let (Some(_), Some(k)) = (there, server::held_keys(who)) else {
            self.let_go();
            return false;
        };
        let way = |a: bool, b: bool| a as i32 as f64 - b as i32 as f64;
        self.helm = Helm { throttle: way(k.forward, k.backward), turn: way(k.right, k.left), climb: way(k.jump, k.sprint), manned: true };
        true
    }

    // ---------- the sea ----------

    /// The height of the sea's top in a column of the world, looked for from height `y`.
    fn column(known: &mut Known, dimension: Dimension, x: i32, y: i32, z: i32, down: i32) -> Option<f64> {
        let mut wet = |y: i32| kind(known, dimension, [x, y, z]).wet;
        if wet(y) {
            let mut top = y;
            while top < y + 320 && wet(top + 1) {
                top += 1;
            }
            return Some(top as f64 + 0.89);
        }
        (1..=down).map(|d| y - d).find(|y| wet(*y)).map(|y| y as f64 + 0.89)
    }

    fn find_surface(&mut self, known: &mut Known) {
        let (lo, hi) = (self.hull.lo, self.hull.hi);
        let mid = [(lo[0] + hi[0]) / 2, (lo[2] + hi[2]) / 2];
        let y = self.m.pos[1].floor() as i32;
        // (On top of a wave the still sea is so much farther below her.)
        let down = -lo[1] + 2 + self.swell.up.ceil().max(0.0) as i32;
        let lie = Lie::of(&self.m);
        let mut tops = Vec::new();
        for [x, z] in [mid, [lo[0], lo[2]], [lo[0], hi[2]], [hi[0], lo[2]], [hi[0], hi[2]]] {
            let p = lie.place([x as f64, 0.0, z as f64]);
            let (x, z) = (p[0].floor() as i32, p[2].floor() as i32);
            let d = self.dimension;
            tops.extend(*self.columns.entry((x, z)).or_insert_with(|| Ship::column(known, d, x, y, z, down)));
        }
        tops.sort_by(f64::total_cmp);
        self.surface = tops.get(tops.len() / 2).copied();
    }

    /// The box of the world in which the whole of her is, wherever she lies of these.
    fn span(&self, lies: &[Lie]) -> (Cell, Cell) {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for (lie, n) in lies.iter().flat_map(|l| (0..8).map(move |n| (l, n))) {
            let p = lie.place(std::array::from_fn(|i| if n >> i & 1 == 0 { self.hull.lo[i] as f64 - 0.5 } else { self.hull.hi[i] as f64 + 0.5 }));
            (lo, hi) = (std::array::from_fn(|i| lo[i].min(p[i])), std::array::from_fn(|i| hi[i].max(p[i])));
        }
        (lo.map(|v| v.floor() as i32), hi.map(|v| v.floor() as i32))
    }

    /// How many places her hull has in common with the world, or with other ships.
    fn bumps(&self, known: &mut Known, others: &[Obstacle], m: &Motion) -> usize {
        let near = self.beside(others, m);
        let lie = Lie::of(m);
        let mut n = 0;
        for c in &self.hull.skin {
            let p = lie.place(c.map(|v| v as f64));
            let rim = |v: f64, r: f64| [(v - r).floor() as i32, (v + r).floor() as i32];
            let (xs, ys, zs) = (rim(p[0], 0.4), rim(p[1], 0.45), rim(p[2], 0.4));
            let ends = |v: [i32; 2]| if v[0] == v[1] { 1 } else { 2 };
            for x in &xs[..ends(xs)] {
                for y in &ys[..ends(ys)] {
                    for z in &zs[..ends(zs)] {
                        n += (kind(known, self.dimension, [*x, *y, *z]).way == Way::Blocked) as usize;
                    }
                }
            }
            n += near.iter().filter(|(lie, o)| o.cells.contains(&sea::cell(lie.aboard(p)))).count();
        }
        n
    }

    /// The ships whose box hers is in.
    fn beside<'a>(&self, others: &'a [Obstacle], m: &Motion) -> Vec<(Lie, &'a Obstacle)> {
        let (mine, lie) = (reach(&self.hull), Lie::of(m));
        let corners: [[f64; 3]; 8] = std::array::from_fn(|n| lie.place(std::array::from_fn(|i| if n >> i & 1 == 0 { self.hull.lo[i] } else { self.hull.hi[i] } as f64)));
        let meets = |o: &Obstacle, theirs: &Lie| {
            let at = corners.map(|p| theirs.aboard(p));
            (0..3).all(|i| at.iter().any(|p| p[i] > o.lo[i] as f64 - 1.0) && at.iter().any(|p| p[i] < o.hi[i] as f64 + 1.0))
        };
        others.iter().filter(|o| self.near(o, m, mine)).map(|o| (Lie::of(&o.m), o)).filter(|(theirs, o)| meets(o, theirs)).collect()
    }

    /// Whether some block of her is in one of another ship.
    fn touches(&self, others: &[Obstacle], m: &Motion) -> bool {
        let (near, lie) = (self.beside(others, m), Lie::of(m));
        !near.is_empty()
            && self.hull.skin.iter().any(|c| {
                let p = lie.place(c.map(|v| v as f64));
                near.iter().any(|(lie, o)| o.cells.contains(&sea::cell(lie.aboard(p))))
            })
    }

    /// Whether there is nothing at all in the places where `brush_aside` would look. Those where she
    /// could bump into the world are among them.
    fn all_open(&self, known: &mut Known, m: &Motion) -> bool {
        let (lie, d) = (Lie::of(m), self.dimension);
        self.hull.columns.iter().all(|([x, z], [lo, hi])| {
            let [x, y, z] = lie.place([*x as f64, 0.0, *z as f64]);
            let rim = |v: f64| [(v - 0.5).floor() as i32, (v + 0.5).floor() as i32];
            let (xs, zs) = (rim(x), rim(z));
            let (lo, hi) = ((y + *lo as f64 - 0.5).floor() as i32, (y + *hi as f64 + 1.4).floor() as i32);
            xs.iter().all(|x| zs.iter().all(|z| known.all_open(dims::code(d), [*x, *z], lo, hi, &Here(d))))
        })
    }

    /// Whether another ship is so near that they could touch.
    fn has_company(&self, others: &[Obstacle], m: &Motion) -> bool {
        let mine = reach(&self.hull);
        others.iter().any(|o| self.near(o, m, mine))
    }

    fn near(&self, o: &Obstacle, m: &Motion, mine: f64) -> bool {
        o.id != self.id && o.dimension == self.dimension && (0..3).map(|i| (o.m.pos[i] - m.pos[i]).powi(2)).sum::<f64>().sqrt() < o.reach + mine
    }

    /// Takes from this tick's motion what the world does not allow. True: she is alone and goes through open
    /// water and air only. The second is true when there is nothing for `brush_aside` to do.
    fn give_way(&mut self, known: &mut Known, others: &[Obstacle]) -> (bool, bool) {
        let to = |m: &Motion, axes: [bool; 3], turn: bool| Motion {
            pos: std::array::from_fn(|i| m.pos[i] + if axes[i] { m.vel[i] } else { 0.0 }),
            yaw: m.yaw + if turn { m.spin } else { 0.0 },
            ..*m
        };
        if self.m.vel.iter().all(|v| v.abs() < 1e-3) && self.m.spin == 0.0 {
            return (false, false);
        }
        let ahead = to(&self.m, [true; 3], true);
        if self.all_open(known, &ahead) {
            if !self.has_company(others, &ahead) {
                return (true, true);
            }
            if !self.touches(others, &ahead) {
                return (false, true);
            }
        }
        let (lo, hi) = self.span(&[Lie::of(&self.m), Lie::of(&ahead)]);
        known.open_window(dims::code(self.dimension), lo.map(|v| v - 1), hi.map(|v| v + 2));
        let next = self.bumps(known, others, &ahead);
        if next == 0 {
            return (false, false);
        }
        let now = self.bumps(known, others, &self.m);
        // A ship that is stuck may always get out.
        if next <= now && now > 0 && next < now {
            return (false, false);
        }
        for (i, axes) in [(1, [false, true, false]), (0, [true, false, false]), (2, [false, false, true])] {
            if self.m.vel[i] != 0.0 && self.bumps(known, others, &to(&self.m, axes, false)) > now {
                let hard = self.m.vel[i].abs() > 0.2;
                self.m.vel[i] = 0.0;
                if i == 1 && self.trim.hold.is_some() {
                    self.trim.hold = Some(self.m.pos[1]);
                }
                if hard {
                    server::play_sound("minecraft:block.wood.hit", self.location(), 1.5, 0.5, None);
                }
            }
        }
        if self.bumps(known, others, &to(&self.m, [true; 3], true)) > now {
            self.m.spin = 0.0;
            if self.bumps(known, others, &to(&self.m, [true; 3], false)) > now {
                self.m.vel = [0.0; 3];
            }
        }
        (false, false)
    }

    /// Breaks the lily pads and the like that she goes over, also those just over her deck.
    fn brush_aside(&self, known: &mut Known) {
        let next = Lie::of(&Motion { pos: std::array::from_fn(|i| self.m.pos[i] + self.m.vel[i]), yaw: self.m.yaw + self.m.spin, ..self.m });
        for c in &self.hull.skin {
            let [x, y, z] = next.place(c.map(|v| v as f64));
            let (x, z) = ([(x - 0.5).floor() as i32, (x + 0.5).floor() as i32], [(z - 0.5).floor() as i32, (z + 0.5).floor() as i32]);
            for y in (y - 0.5).floor() as i32..=(y + 1.4).floor() as i32 {
                for (x, z) in [(x[0], z[0]), (x[0], z[1]), (x[1], z[0]), (x[1], z[1])] {
                    if kind(known, self.dimension, [x, y, z]).way == Way::Brittle {
                        server::break_block(BlockPos::in_dimension(self.dimension, x, y, z), true);
                        let left = known.kind(&Here(self.dimension).block([x, y, z]));
                        known.set(dims::code(self.dimension), [x, y, z], Kind { way: Way::Open, ..left });
                    }
                }
            }
        }
    }

    /// Doors that somebody else moved.
    fn check_hatches(&mut self) {
        for c in std::mem::take(&mut self.recheck) {
            if let Some(s) = self.pos(c).block() {
                if self.hull.blocks.get(&c) != Some(&s) {
                    self.hatch(c, &s);
                }
            }
        }
    }

    /// A door or trapdoor is another way now.
    pub fn hatch(&mut self, c: Cell, state: &str) {
        self.hull.set(c, state);
        self.wetted();
    }

    fn wetted(&mut self) {
        let dry = self.hull.dry();
        self.dry_columns = hull::columns(&dry);
        self.dry = dry.into_iter().collect();
        self.veiled_at = None;
        self.unsaved = true;
    }

    /// One tick at sea. False: she is gone from the loaded world.
    pub fn sail(&mut self, tick: u64, players: &[Player], known: &mut Known, others: &[Obstacle], wind: [f64; 2]) -> bool {
        let Some((dimension, pos, yaw)) = pose(self.id) else { return false };
        self.dimension = dimension;
        (self.m.pos, self.m.yaw) = (pos, yaw);
        self.hear_pilot(players, tick);
        self.check_hatches();
        if tick % 20 == self.id as u64 % 20 || self.news[0] != known.news {
            self.news[0] = known.news;
            self.columns.clear();
        }
        self.find_surface(known);
        let up = self.waterline().map_or(-1e6, |s| s - self.m.pos[1]);
        // Water in and out.
        self.settle = self.settle.saturating_sub(1);
        let pours = if self.holes.is_empty() { POUR } else { (HOLE_POUR * self.holes.len() as f64).min(POUR) };
        let mut changed = self.settle == 0 && self.hull.seep(sea::line(up), pours);
        self.spill(sea::line(up), pours);
        if tick % 20 == 0 {
            (_, self.worst, self.leak) = sea::strain(&self.hull, up);
        }
        let was = self.hull.water().round();
        let pumps = self.rig.pumps as f64 * PUMP[self.power.turns() as usize];
        let pumps = if self.pilot.is_some() || self.has_crew(tick) { pumps.max(BAIL) } else { pumps };
        let bilge = pumps > 0.0 && self.hull.water() > 0.0 && !self.hull.open(sea::line(up));
        if self.leak > 0.0 || bilge {
            self.hull.pump(if bilge { pumps } else { 0.0 } - self.leak);
            changed |= was != self.hull.water().round();
        }
        if changed {
            self.wetted();
        }
        // Her engine.
        let throttle = self.helm.throttle.abs();
        if throttle > 0.0 && self.power.turns() && !self.rig.screws.is_empty() {
            self.power.burn(throttle);
            self.unsaved = true;
        }
        if tick % 20 == 0 {
            self.stoke();
        }
        let drive = Drive { rpm: self.rig.screws.iter().map(|(c, _)| self.power.rpm(c)).collect(), wind };
        // Planks would float for ever. A ship that has filled through a hole goes down all the same.
        let most = self.rig.most_lift();
        let full = self.full();
        if !self.holes.is_empty() && full > 0.75 {
            self.soaked = (self.soaked + most / SOAKS).min(most * 0.5);
        } else if self.soaked > 0.0 && full < 0.5 {
            self.soaked = (self.soaked - most / SOAKS).max(0.0);
        }
        let flooded = self.hull.water() + self.soaked;
        // (Waves pass over one that has dived.)
        let heave = if self.sunk() > 0.0 { 0.0 } else { self.heave };
        let (rig, trim, helm, surface) = (&self.rig, &mut self.trim, self.helm, self.surface);
        self.swell.carry(&mut self.m, heave, |m| sea::steer(rig, m, trim, helm, &drive, surface, flooded));
        for v in self.m.vel.iter_mut().filter(|v| v.abs() < 0.0008) {
            *v = 0.0;
        }
        let (open, clear) = self.give_way(known, others);
        let v = self.m.vel;
        let go = (Vec3::new(v[0], v[1], v[2]), self.m.spin);
        let mut same = self.sent.is_some_and(|(s, d, _)| (s.x, s.y, s.z, d) == (go.0.x, go.0.y, go.0.z, go.1));
        // Each time she is told, everybody who sees her is sent every block of hers anew, so what makes no odds waits
        // until that glide is over.
        if let Some((s, d, since)) = self.sent {
            let stops = v == [0.0; 3] && self.m.spin == 0.0;
            let little = (s.x - v[0]).abs() < 0.012 && (s.y - v[1]).abs() < 0.02 && (s.z - v[2]).abs() < 0.012 && (d - self.m.spin).abs() < 0.06;
            same |= little && !stops && open && (since..since + LEAD).contains(&tick);
        }
        if !same {
            // Flint turns things anticlockwise.
            if let Err(e) = server::drive_structure(self.id, StructureMotion { velocity: go.0, axis: Vec3::new(0.0, 1.0, 0.0), degrees: -go.1 }) {
                warn!("{} does not move: {e}", self.name);
            }
            self.sent = Some((go.0, go.1, tick));
            self.unsaved = true;
        }
        if self.pilot.is_some() && self.surface.is_some() {
            self.log.0 += v[0].hypot(v[2]);
            self.log.1 = self.log.1.max(self.sunk());
        }
        let moving = v != [0.0; 3] || self.m.spin != 0.0;
        if moving && !clear {
            self.brush_aside(known);
        }
        if let Some(seat) = self.seat.as_ref().filter(|_| moving || !same) {
            server::teleport(seat.entity, self.seat_at(seat.at, &self.ahead()));
        }
        self.turn_blades(moving || !same);
        self.draw_veil(tick, known);
        true
    }

    /// The crew feeds the fires from the chests aboard.
    fn stoke(&mut self) {
        if !self.power.needs_fuel() || self.power.fuel > power::LOW_FUEL * self.power.burners as f64 {
            return;
        }
        for c in &self.stores {
            let at = self.pos(*c);
            for item in at.items().unwrap_or_default().into_iter().flatten() {
                let Some(ticks) = power::fuel(&item.id) else { continue };
                // Planks and logs in a hold are cargo.
                if ticks >= 1000.0 && matches!(at.extract(Some(&item.id), 1), Ok(Some(_))) {
                    self.power.stoke(ticks);
                    self.unsaved = true;
                    return;
                }
            }
        }
    }

    // ---------- dry rooms ----------

    fn tell<'a>(&self, who: i32, places: impl Iterator<Item = &'a Cell>, block: Option<&str>) {
        self.show(who, &self.shown(places, block));
    }

    fn shown<'a>(&self, places: impl Iterator<Item = &'a Cell>, block: Option<&str>) -> Vec<ShownBlock> {
        places.map(|c| ShownBlock { pos: BlockPos::in_dimension(self.dimension, c[0], c[1], c[2]), block: block.map(Into::into) }).collect()
    }

    /// False: the server would not.
    fn show(&self, who: i32, list: &[ShownBlock]) -> bool {
        if list.is_empty() {
            return true;
        }
        // (They may have left in this very moment.)
        server::show_blocks(who, list).map_err(|e| if server::get_player(who).is_some() { warn!("the inside of {} does not look dry: {e}", self.name) }).is_ok()
    }

    /// Shows air wherever a dry room is now or will be in a moment.
    pub fn draw_veil(&mut self, tick: u64, known: &mut Known) {
        if self.dry.is_empty() && self.veil.is_empty() {
            return;
        }
        let still = self.veiled_at.is_some_and(|w| {
            (0..3).all(|i| (w.pos[i] - self.m.pos[i]).abs() < 0.02) && (w.yaw - self.m.yaw).abs() < 0.05
        });
        let mut new = Vec::new();
        // Once a second she looks at every place anew, each ship in a tick of her own.
        let anew = tick % 20 == self.id as u64 % 20 || self.news[1] != known.news;
        let looks = !still || anew;
        if looks {
            self.veiled_at = Some(self.m);
            self.news[1] = known.news;
            let top = self.surface.map_or(-1e6, |s| s + 0.2);
            let soon = |t: f64| Motion { pos: std::array::from_fn(|i| self.m.pos[i] + self.m.vel[i] * t), yaw: self.m.yaw + self.m.spin * t, ..self.m };
            let poses = [self.m, soon(2.5), soon(5.0)];
            let poses = if self.m.vel == [0.0; 3] && self.m.spin == 0.0 { &poses[..1] } else { &poses[..] };
            let poses: Vec<Lie> = poses.iter().map(Lie::of).collect();
            let (lo, hi) = self.span(&poses);
            self.needed.reset(lo, hi);
            for lie in &poses {
                for ([x, z], [lo, hi]) in &self.dry_columns {
                    // (What stands out of the sea has no water to hide.)
                    let Some(hi) = (*lo..=*hi).rev().find(|y| lie.pos[1] + *y as f64 - 0.5 <= top) else { continue };
                    let ys = [(lie.pos[1] + (*lo as f64 - 0.48)).floor() as i32, (lie.pos[1] + (hi as f64 + 0.48)).floor() as i32];
                    for (ex, ez) in [(-0.48, -0.48), (0.48, -0.48), (-0.48, 0.48), (0.48, 0.48)] {
                        let p = lie.place([*x as f64 + ex, 0.0, *z as f64 + ez]);
                        self.needed.mark_column([p[0].floor() as i32, p[2].floor() as i32], ys);
                    }
                }
            }
        }
        let mut old = Vec::new();
        self.veil.retain(|c, last| {
            if self.needed.meet(c) {
                *last = tick;
            } else if tick > *last + LINGER {
                old.push(*c);
                return false;
            }
            true
        });
        if looks {
            for c in self.needed.strange() {
                let s = kind(known, self.dimension, *c);
                if !s.air && s.way != Way::Blocked {
                    new.push(*c);
                }
            }
        }
        for c in &new {
            self.veil.insert(*c, tick);
        }
        // Groundswell shows water at the same places, and the real one again when a wave has gone by.
        let again = self.heave != 0.0 && tick % 3 == 0;
        if new.is_empty() && old.is_empty() && !again {
            return;
        }
        let mut list = if again { self.shown(self.veil.keys(), Some("minecraft:air")) } else { self.shown(new.iter(), Some("minecraft:air")) };
        let airs = list.len();
        list.extend(self.shown(old.iter(), None));
        for who in &self.viewers {
            // (A player who is shown all that they can be must still get the old places back.)
            if !self.show(*who, &list) && airs > 0 {
                self.show(*who, &list[airs..]);
            }
        }
    }

    pub fn lift_veil(&mut self) {
        for who in &self.viewers {
            self.tell(*who, self.veil.keys(), None);
        }
        self.veil.clear();
        self.needed.reset([0; 3], [-1; 3]);
        self.viewers.clear();
        self.veiled_at = None;
    }

    /// Breath and sight for who is in her, and word of what goes wrong.
    pub fn care(&self, tick: u64, players: &[Player]) {
        let deep = self.depth().is_some_and(|d| d > 0.0);
        if !deep {
            return;
        }
        let gives = |who: i32, id: &str, ticks: i32, least: i32| {
            if !server::effects(who).iter().any(|e| e.id == id && (e.duration < 0 || e.duration > least)) {
                server::add_effect(who, &Effect { id: id.into(), amplifier: 0, duration: ticks, particles: false });
            }
        };
        let under = self.surface.is_some_and(|s| s > self.m.pos[1] + self.hull.hi[1] as f64);
        for p in players.iter().filter(|p| self.viewers.contains(&p.id)) {
            let Some(eyes) = server::eye_location(p.id) else { continue };
            if !self.is_dry(&eyes) {
                continue;
            }
            gives(p.id, "minecraft:water_breathing", 60, 30);
            if self.rig.lamps > 0 && under {
                gives(p.id, "minecraft:night_vision", 400, 240);
            }
            if tick % 40 == 0 && self.pilot != Some(p.id) {
                if let Some(w) = self.trouble() {
                    p.send_action_bar(&w);
                }
            }
        }
        if tick % 40 == 0 {
            for who in server::structure_standing(self.id) {
                if !players.iter().any(|p| p.id == who) {
                    gives(who, "minecraft:water_breathing", 120, 60);
                }
            }
            if self.leak > 0.0 {
                server::play_sound("minecraft:block.copper.break", self.location(), 1.2, 0.5, None);
            }
        }
    }

    pub fn trouble(&self) -> Option<String> {
        if let (true, Some(c)) = (self.leak > 0.0, self.worst) {
            return Some(format!("§cToo deep! {} is failing under pressure", blocks::name(&self.hull.blocks[&c])));
        }
        let full = self.full();
        let wet = full * self.whole.len() as f64 >= 1.0;
        if !wet && !self.holes.is_empty() {
            let n = self.holes.len();
            return Some(format!("§6{n} hull {} — right-click beside a breach with planks to repair", if n == 1 { "breach" } else { "breaches" }));
        }
        wet.then(|| format!("§6Flooding: {:.0}%", (full * 100.0).clamp(1.0, 100.0)))
    }

    /// Creatures round a ship with an echo sounder begin to glow.
    pub fn sound(&self, players: &[Player]) -> usize {
        let mut n = 0;
        for e in server::entities_near(self.location(), 40.0) {
            if e.max_health <= 0.0 || players.iter().any(|p| p.id == e.id) || self.aboard(&e.location).is_some() {
                continue;
            }
            n += 1;
            server::add_effect(e.id, &Effect { id: "minecraft:glowing".into(), amplifier: 0, duration: 60, particles: false });
        }
        n
    }

    /// The line her pilot reads.
    pub fn gauges(&self, wind: [f64; 2], contacts: usize) -> String {
        let v = self.m.vel;
        let ahead = sea::turned(self.rig.ahead, self.m.yaw);
        let mut s = format!("§e{} §7{:.1} m/s {}", self.name, v[0].hypot(v[2]) * 20.0, sea::compass(ahead));
        if self.sunk() > 0.5 {
            s += &format!(" §bDepth: {:.0}m", self.sunk());
        }
        if self.rig.sounders > 0 {
            s += &match self.below() {
                Some(d) => format!(" §3Floor: {d}m"),
                None => " §3Floor: --".to_string(),
            };
            if contacts > 0 {
                s += &format!(", {contacts} nearby");
            }
        }
        if self.power.needs_fuel() {
            let left = (self.power.fuel / 20.0) as u64;
            s += &format!(" {}Fuel {}:{:02}", if left < 60 { "§c" } else { "§6" }, left / 60, left % 60);
        } else if self.power.strained() {
            s += " §6Overstressed";
        }
        if !self.rig.canvas.is_empty() {
            s += &format!(" §fWind: {}", sea::compass(wind));
        }
        if let Some(t) = self.trouble() {
            s += &format!(" {t}");
        }
        s
    }
}
