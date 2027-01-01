//! The plugin: launching ships out of blocks, flying them, and putting them back down.
//!
//! A ship in the air is no longer blocks. Each block of it that can be seen is a block
//! display, moved every couple of ticks, with clickable boxes over the helm, the benches
//! and whatever takes fuel. The ship itself (its blocks, what its chests hold, its fuel)
//! lives here and in the database, so it can always be put down again.

use crate::advancements;
use crate::air::Air;
use crate::blocks::{self, id};
use crate::content;
use crate::course::{self, Course};
use crate::deck::{self, Pose};
use crate::flight::{self, Helm, Motion, Placing, Rig, Used};
use crate::hull::{self, Block, Cell, Trouble};
use crate::near;
use crate::orders;
use crate::store::{self, Berth, Spot};
use crate::world;
use flint_plugin::prelude::*;
use flint_plugin::{info, storage, warn};
use std::collections::{HashMap, HashSet};

const GIVE: &str = "skywright.give";
const FLY: &str = "skywright.fly";
/// Marks every entity of a ship, so ones left over from a crash can be found.
const TAG: &str = "skywright";
/// A furnace tick of coal shown as time: a box at full heat uses a quarter each tick.
const FUEL_PER_SECOND: f64 = 5.0;
const FUEL_FULL: f64 = 64_000.0;
/// Blocks of a ship that are taken out of the world in one tick.
const LIFTED_AT_ONCE: usize = 150;
/// Ticks until the world has surely been saved since a ship cast off or docked (Flint saves
/// it every five minutes).
const WORLD_SAVED: u64 = 11 * 60 * 20;
/// How far in front of the middle of its housing an airscrew's blades turn, as on the block's
/// own model.
const BLADES_OUT: f64 = 10.5 / 16.0;
/// How far wheels lift a ship in a tick as they climb a step.
const STEP: f64 = 0.25;

/// A ship to fly around, which the plugin Test Bench builds.
const LOOK: &str = include_str!("../testbench/airship.toml");

/// The most of a ship's plain blocks that are one structure: Flint glides those of up to 600 blocks for Bedrock
/// players, whose games draw a larger one in steps on older Flints.
const IN_ONE: usize = 560;

struct Shown {
    entity: i32,
    at: Cell,
    part: Part,
}

/// What an entity of a ship shows of its cell.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Block,
    /// A helm or a bench, which its rider sits on.
    Seat,
    /// A clickable box over it.
    Click,
    /// The blades of an airscrew, in front of its housing (which way that is, as the ship was
    /// launched).
    Blades(Direction),
    /// A road wheel, facing the way it did as the ship was launched.
    Wheel,
}

struct Ship {
    id: i64,
    name: String,
    dimension: Dimension,
    motion: Motion,
    hull: Vec<Block>,
    /// Which blocks of the hull do something while she flies: boxes, engines, springs,
    /// telegraphs and weatherglasses.
    works: Vec<usize>,
    rig: Rig,
    /// Where its visible blocks are: what bumps into things.
    skin: Vec<Cell>,
    /// Its entities, while it is in loaded chunks (none: asleep).
    shown: Vec<Shown>,
    /// All of her other blocks, as structures of Flint's that turn round the helm. (Clients have far less to do
    /// with these than with a display for each block, and Bedrock's draw whole pieces of them.)
    bodies: Vec<i32>,
    /// Whether those are on their way.
    under_way: bool,
    /// Helm first, then benches: the cell and the entity its rider sits on.
    seats: Vec<(Cell, i32)>,
    /// Who sat where when last looked.
    crew: HashMap<i32, Cell>,
    /// The motion the clients were last sent.
    sent: Option<Pose>,
    /// The one before, which they glide from, and when that began.
    sent_from: Pose,
    sent_at: u64,
    /// Her blocks that carry people, and how low each ends.
    solid: HashMap<Cell, f64>,
    /// The corners of the box around those.
    solid_box: [Cell; 2],
    /// The unseen solid structures that go where those blocks are shown, while somebody on
    /// foot is near: how low the blocks of each end, and its entity.
    decks: Vec<(f64, i32)>,
    /// Who has them, and until when they stay.
    decked: Vec<String>,
    decked_until: u64,
    /// Who walks about on her, and where.
    walkers: HashMap<i32, [f64; 3]>,
    /// How fast the airscrews were last told to turn.
    spin: f32,
    /// How fast each road wheel was last told to turn, by its entity.
    rolling: HashMap<i32, f32>,
    landed: bool,
    /// While her wheels climb a step: the height it takes her to.
    step: Option<f64>,
    /// Where she cast off, until she is well away from there.
    leaving: Option<[f64; 3]>,
    used: Used,
    /// Where the saved world may still show her, and the tick when it no longer can.
    berths: Vec<Berth>,
    berths_until: u64,
    /// She is from before a restart, and it is not yet known if the world still has her.
    doubt: Option<Doubt>,
    /// The round she flies by herself.
    course: Option<Course>,
    /// Blocks of hers that are still in the world: a big ship is lifted out of it in a few
    /// ticks, so that the server does not stand still for her. She waits until it is done.
    lifting: Vec<BlockPos>,
}

/// What the database says of a ship that a crash may have made wrong.
struct Doubt {
    docked: Option<Berth>,
}

/// A docked ship, kept until the world with her blocks in it has been saved.
struct Moored {
    id: i64,
    dimension: Dimension,
    at: Berth,
    berths: Vec<Berth>,
    until: u64,
}

impl Ship {
    fn new(id: i64, name: String, dimension: Dimension, motion: Motion, hull: Vec<Block>) -> Ship {
        let rig = Rig::of(&hull);
        let works = (0..hull.len()).filter(|&i| store::holds_charge(&hull[i].state) || blocks::id(&hull[i].state) == blocks::TELEGRAPH).collect();
        let skin: Vec<Cell> = hull::visible(&hull).into_iter().map(|i| hull[i].at).collect();
        let mut solid = deck::solid(&hull);
        let seen: HashSet<Cell> = skin.iter().copied().collect();
        solid.retain(|c, _| seen.contains(c));
        let solid_box = deck::corners(&solid);
        Ship {
            id,
            name,
            dimension,
            motion,
            hull,
            works,
            rig,
            skin,
            shown: Vec::new(),
            bodies: Vec::new(),
            under_way: false,
            seats: Vec::new(),
            crew: HashMap::new(),
            sent: None,
            sent_from: (motion.pos, motion.yaw),
            sent_at: 0,
            solid,
            solid_box,
            decks: Vec::new(),
            decked: Vec::new(),
            decked_until: 0,
            walkers: HashMap::new(),
            spin: 0.0,
            rolling: HashMap::new(),
            landed: false,
            step: None,
            leaving: None,
            used: Used::default(),
            berths: Vec::new(),
            berths_until: 0,
            doubt: None,
            course: None,
            lifting: Vec::new(),
        }
    }

    fn awake(&self) -> bool {
        !self.shown.is_empty() || !self.bodies.is_empty()
    }

    /// Ticks between two moves sent to the clients, which glide in between: every block
    /// shown is a packet to everyone near, so big ships send fewer.
    fn stride(&self) -> u64 {
        match self.skin.len() {
            0..=150 => 2,
            151..=500 => 3,
            _ => 4,
        }
    }

    fn state(&self, c: Cell) -> &str {
        self.hull.iter().find(|b| b.at == c).map_or("minecraft:air", |b| b.state.as_str())
    }

    /// Where the entity for a cell stands: blocks by their middle, seats by their top (so
    /// riders sit on them), clickable boxes by their underside, blades in front.
    fn stand(&self, at: Cell, part: Part) -> Location {
        self.stand_at(&Placing::of(&self.motion), at, part)
    }

    /// The same for many cells, with the placing worked out once.
    fn stand_at(&self, placing: &Placing, at: Cell, part: Part) -> Location {
        let [mut x, y, mut z] = placing.place(at);
        let up = match part {
            Part::Click => -0.52,
            Part::Seat => 0.5,
            Part::Block | Part::Wheel => 0.0,
            Part::Blades(to) => {
                let (dx, dy, dz) = to.step();
                let [ox, oz] = placing.turn([dx as f64 * BLADES_OUT, dz as f64 * BLADES_OUT]);
                (x, z) = (x + ox, z + oz);
                dy as f64 * BLADES_OUT
            }
        };
        Location { yaw: self.motion.yaw as f32, ..Location::in_dimension(self.dimension, x, y + up, z) }
    }

    fn show(&mut self) {
        let glide = self.stride();
        let mut shown = Vec::new();
        let mut seats = Vec::new();
        let mut plain = Vec::new();
        for &at in &self.skin {
            let state = self.state(at).to_string();
            if is_plain(&state) {
                plain.push(StructureBlock::new(at[0], at[1], at[2], &state));
                if works(&state) {
                    shown.extend(self.clickable(at));
                }
                continue;
            }
            if id(&state) == blocks::AIRSCREW {
                let to = Direction::facing(&state).unwrap_or(Direction::North);
                for (model, part) in [("skywright:airscrew_body", Part::Block), ("skywright:airscrew_blades", Part::Blades(to))] {
                    match self.show_model(model, to, self.stand(at, part), glide) {
                        Ok(entity) => shown.push(Shown { entity, at, part }),
                        Err(e) => warn!("an airscrew of {} cannot be shown: {e}", self.name),
                    }
                }
                continue;
            }
            if id(&state) == blocks::WHEEL {
                let to = Direction::facing(&state).unwrap_or(Direction::North);
                match self.show_model("skywright:road_wheel", to, self.stand(at, Part::Wheel), glide) {
                    Ok(entity) => shown.push(Shown { entity, at, part: Part::Wheel }),
                    Err(e) => warn!("a wheel of {} cannot be shown: {e}", self.name),
                }
                continue;
            }
            let (sink, part) = if is_seat(&state) { ("-1.0f", Part::Seat) } else { ("-0.5f", Part::Block) };
            let data = format!(
                "{{Tags:[\"{TAG}\"],teleport_duration:{glide},block_state:{},transformation:{{translation:[-0.5f,{sink},-0.5f],left_rotation:[0f,0f,0f,1f],scale:[1f,1f,1f],right_rotation:[0f,0f,0f,1f]}}}}",
                world::state_snbt(&state)
            );
            match server::spawn_entity("minecraft:block_display", self.stand(at, part), Some(&data)) {
                Ok(entity) => {
                    shown.push(Shown { entity, at, part });
                    if is_seat(&state) {
                        seats.push((at, entity));
                    }
                }
                Err(e) => warn!("a block of {} cannot be shown: {e}", self.name),
            }
            if works(&state) {
                shown.extend(self.clickable(at));
            }
        }
        for blocks in in_bodies(plain) {
            match self.build_body(&blocks) {
                Ok(entity) => self.bodies.push(entity),
                Err(e) => warn!("{} blocks of {} cannot be shown: {e}", blocks.len(), self.name),
            }
        }
        self.under_way = false;
        seats.sort_by_key(|(c, _)| (*c != [0; 3], *c));
        (self.shown, self.seats) = (shown, seats);
        self.sent_from = (self.motion.pos, self.motion.yaw);
        self.sent = Some(self.sent_from);
        self.spin = 0.0;
        self.rolling.clear();
    }

    /// The box over a block that players can click on.
    fn clickable(&self, at: Cell) -> Option<Shown> {
        let data = format!("{{Tags:[\"{TAG}\"],width:1.04f,height:1.04f,response:1b}}");
        let entity = server::spawn_entity("minecraft:interaction", self.stand(at, Part::Click), Some(&data)).ok()?;
        Some(Shown { entity, at, part: Part::Click })
    }

    /// Makes a structure of these blocks, where she is.
    fn build_body(&self, blocks: &[StructureBlock]) -> Result<i32, String> {
        let (at, turn) = self.deck_at((self.motion.pos, self.motion.yaw), 0.0);
        let entity = server::spawn_structure(blocks, at)?;
        // (She is kept in the plugin's own storage.)
        server::set_saved(entity, false)?;
        server::move_structure(entity, at.into(), turn, 0)?;
        Ok(entity)
    }

    /// Sends the structures of her blocks on to where she is now, there when the next move comes. They go on by
    /// themselves until then, so Java's game can be told ahead and shows them moving evenly.
    fn move_bodies(&mut self, now: Pose) {
        let (at, turn) = self.deck_at(now, 0.0);
        let mut lost = false;
        for &e in &self.bodies {
            let Some(s) = server::get_structure(e) else {
                lost = true;
                continue;
            };
            let from = ([s.at.x, s.at.y, s.at.z], deck::heading(&s.turn));
            // (One that waited for the land ahead has to catch up at once.)
            let sent = match deck::drive(from, now, self.stride()) {
                Some(motion) => server::drive_structure(e, motion),
                None => server::move_structure(e, at.into(), turn, 0),
            };
            lost |= sent.is_err();
        }
        self.under_way = !lost;
    }

    /// She does not move any more, so neither do they.
    fn stop_bodies(&mut self, now: Pose) {
        if std::mem::take(&mut self.under_way) {
            let (at, turn) = self.deck_at(now, 0.0);
            for &e in &self.bodies {
                let _ = server::move_structure(e, at.into(), turn, 0);
            }
        }
    }

    /// Puts a model there that turns and glides with the ship, facing `to` as she was launched.
    fn show_model(&self, model: &str, to: Direction, at: Location, glide: u64) -> Result<i32, String> {
        let entity = server::spawn_model(model, at, ModelPose::facing(to))?;
        if let Err(e) = server::merge_entity_data(entity, &format!("{{Tags:[\"{TAG}\"],teleport_duration:{glide}}}")) {
            server::remove_entity(entity);
            return Err(e);
        }
        // A new model always looks south; the ship may be turned.
        server::teleport(entity, at);
        Ok(entity)
    }

    /// Turns the airscrews' blades this fast from now on.
    fn spin_screws(&mut self, degrees: f32) {
        if self.spin == degrees {
            return;
        }
        for s in self.shown.iter().filter(|s| matches!(s.part, Part::Blades(_))) {
            // One that is out of everybody's sight is shown afresh when somebody comes.
            if let Err(e) = server::spin_model(s.entity, ModelAxis::Z, degrees)
                && server::get_entity(s.entity).is_some()
            {
                warn!("an airscrew of {} does not turn: {e}", self.name);
            }
        }
        self.spin = degrees;
    }

    /// Turns the wheels as fast as the ground goes by under them.
    fn roll_wheels(&mut self) {
        let grounded = self.landed || self.step.is_some();
        for s in self.shown.iter().filter(|s| s.part == Part::Wheel) {
            let facing = blocks::prop(self.state(s.at), "facing").unwrap_or("north");
            let degrees = if grounded { flight::wheel_spin(&self.rig, &self.motion, s.at, facing) } else { 0.0 };
            if self.rolling.get(&s.entity).copied().unwrap_or(0.0) == degrees {
                continue;
            }
            if let Err(e) = server::spin_model(s.entity, ModelAxis::Z, degrees) {
                warn!("a wheel of {} does not turn: {e}", self.name);
            }
            self.rolling.insert(s.entity, degrees);
        }
    }

    /// While nobody is near she is not in the world, but still keeps time: whoever waits at
    /// one of her stops sees her come back.
    fn keep_to_course(&mut self) {
        if self.doubt.is_none()
            && let Some(course) = &mut self.course
        {
            self.motion = course.step(&self.motion, self.rig.ahead);
        }
    }

    /// How far the nearest player is from the end of her that is farthest from them.
    fn far(&self, players: &[Location]) -> Option<f64> {
        let [x, _, z] = self.motion.pos;
        let long = self.skin.iter().map(|c| c[0].abs().max(c[2].abs())).max().unwrap_or(0) as f64;
        players.iter().filter(|p| p.dimension == self.dimension).map(|p| (p.x - x).abs().max((p.z - z).abs()) + long).reduce(f64::min)
    }

    /// Whether the server still has all of her: a look at some of her entities, which are in
    /// every chunk she reaches into.
    fn whole(&self) -> bool {
        self.shown.iter().step_by(self.shown.len() / 40 + 1).map(|s| s.entity).chain(self.bodies.iter().copied()).all(|e| server::get_entity(e).is_some())
    }

    /// Takes up to so many of her blocks out of the world that are still in it.
    fn lift(&mut self, most: usize) {
        for at in self.lifting.drain(..most.min(self.lifting.len())) {
            if let Err(e) = server::set_block(at, "minecraft:air") {
                warn!("could not lift a block of {}: {e}", self.name);
            }
        }
    }

    fn hide(&mut self) {
        for s in self.shown.drain(..) {
            server::remove_entity(s.entity);
        }
        for e in self.bodies.drain(..) {
            server::remove_entity(e);
        }
        self.strike_decks();
        self.walkers.clear();
        self.seats.clear();
        self.crew.clear();
        self.sent = None;
    }

    /// How clients show her at a tick, and how far she then moves in each: not at all once
    /// the last glide is over.
    fn glide(&self, tick: u64) -> (Pose, bool) {
        let to = self.sent.unwrap_or(self.sent_from);
        let gone = (tick - self.sent_at + 1) as f64 / self.stride() as f64;
        (deck::between(self.sent_from, to, gone.min(1.0)), gone <= 1.0 && to != self.sent_from)
    }

    /// Where the solid structure of the blocks that end so low goes for a pose, and its turn.
    fn deck_at(&self, pose: Pose, low: f64) -> (Location, Turn) {
        let [x, y, z] = pose.0;
        (Location::in_dimension(self.dimension, x, y - low, z), Turn::about(Direction::Up, -pose.1))
    }

    fn strike_decks(&mut self) {
        for (_, e) in self.decks.drain(..) {
            server::remove_entity(e);
        }
        self.decked.clear();
    }

    /// Gives these players, by their UUIDs, something solid where her blocks are shown.
    fn lay_decks(&mut self, tick: u64, who: Vec<String>) {
        if who.is_empty() {
            if !self.decks.is_empty() && tick > self.decked_until {
                self.strike_decks();
            }
            return;
        }
        self.decked_until = tick + 40;
        if self.decks.is_empty() {
            self.decked = who;
            if let Err(e) = self.build_decks(tick) {
                warn!("{} gets no solid deck: {e}", self.name);
            }
        } else if self.decked != who {
            for (_, e) in &self.decks {
                let _ = server::set_seen_by(*e, Some(&who));
            }
            self.decked = who;
        }
    }

    fn build_decks(&mut self, tick: u64) -> Result<(), String> {
        let (now, moves) = self.glide(tick);
        // A slab's top is lower than a block's: they get a structure of their own.
        for low in [0.0, 0.5] {
            let blocks: Vec<StructureBlock> =
                self.solid.iter().filter(|(_, l)| **l == low).map(|(c, _)| StructureBlock::new(c[0], c[1], c[2], "minecraft:barrier")).collect();
            if blocks.is_empty() {
                continue;
            }
            let (at, turn) = self.deck_at(now, low);
            let e = server::spawn_structure(&blocks, at)?;
            self.decks.push((low, e));
            server::set_saved(e, false)?;
            server::set_seen_by(e, Some(&self.decked))?;
            server::move_structure(e, at.into(), turn, 0)?;
            server::set_structure_solid(e, true)?;
            if moves && let Some(to) = self.sent {
                let (at, turn) = self.deck_at(to, low);
                server::move_structure(e, at.into(), turn, (self.sent_at + self.stride()).saturating_sub(tick + 1) as u32)?;
            }
        }
        Ok(())
    }

    fn move_entities(&mut self, tick: u64) {
        let now = (self.motion.pos, self.motion.yaw);
        if self.sent == Some(now) {
            self.stop_bodies(now);
            return;
        }
        self.move_bodies(now);
        let placing = Placing::of(&self.motion);
        for s in &self.shown {
            server::teleport(s.entity, self.stand_at(&placing, s.at, s.part));
        }
        self.sent_from = self.glide(tick.saturating_sub(1).max(self.sent_at)).0;
        self.sent = Some(now);
        self.sent_at = tick;
        let moved = self.decks.iter().all(|(low, e)| {
            let (at, turn) = self.deck_at(now, *low);
            server::move_structure(*e, at.into(), turn, self.stride() as u32).is_ok()
        });
        if !moved {
            // The server put one away: whoever is near gets new ones.
            self.strike_decks();
        }
    }

    fn save(&self) {
        store::save_ship(self.id, &self.name, &self.motion, &self.hull);
    }

    /// Fuel left in one kind of block, in all.
    fn charge(&self, kind: &str) -> f64 {
        self.working().filter(|b| id(&b.state) == kind).map(|b| b.charge).sum()
    }

    /// Her blocks that do something, in the hull's order.
    fn working(&self) -> impl Iterator<Item = &Block> + Clone {
        self.works.iter().map(|&i| &self.hull[i])
    }
}

/// The height at which a ship stands on whole blocks, at or just below this one.
fn rest(y: f64) -> f64 {
    (y - 0.5 + 1e-6).floor() + 0.5
}

/// Gives somebody back the weight that older versions took from them on a climbing deck.
fn weigh(who: i32) {
    let Some(e) = server::get_entity(who) else { return };
    server::run_command(&format!("attribute {} minecraft:gravity modifier remove skywright:deck", e.uuid));
}

/// Whether nothing of a block changes or moves by itself while she flies, and nobody sits on it.
fn is_plain(state: &str) -> bool {
    !is_seat(state) && !matches!(id(state), blocks::AIRSCREW | blocks::WHEEL | blocks::TELEGRAPH)
}

/// Whether players can click on it aboard.
fn works(state: &str) -> bool {
    is_seat(state) || store::holds_charge(state) || id(state) == blocks::TELEGRAPH || blocks::is_gun(state)
}

/// Her blocks in as few structures as they need, each a slice of her from bow to stern.
fn in_bodies(mut blocks: Vec<StructureBlock>) -> Vec<Vec<StructureBlock>> {
    blocks.sort_unstable_by_key(|b| (b.z, b.y, b.x));
    let each = blocks.len().div_ceil(blocks.len().div_ceil(IN_ONE).max(1)).max(1);
    blocks.chunks(each).map(<[StructureBlock]>::to_vec).collect()
}

fn is_seat(state: &str) -> bool {
    matches!(id(state), blocks::HELM | blocks::BENCH)
}

/// What a form was about.
enum Asked {
    Launch(BlockPos),
    Aboard(i64),
    Rename(i64),
    /// The height a weatherglass should hold: one in the world, or one aboard.
    Height(BlockPos),
    HeightAboard(i64, Cell),
}

#[derive(Default)]
pub struct Skywright {
    ships: Vec<Ship>,
    moored: Vec<Moored>,
    /// Fuel and winding of blocks that stand in the world.
    charges: HashMap<Spot, f64>,
    /// Charges that changed since they were last written.
    unsaved: HashSet<Spot>,
    /// Helms (with their ships' names), lookouts, bells and telegraphs that stand in the world.
    marks: HashMap<Spot, String>,
    /// Where Skywright's own parts stand in the land that is in play, as the server tells.
    parts: HashSet<Spot>,
    /// The signal each lookout was last told to give, and each bell and telegraph last heard.
    signals: HashMap<Spot, u8>,
    /// Everybody near a ship who could be walking on her, as of this tick.
    afoot: Vec<Player>,
    forms: HashMap<u32, Asked>,
    last_use: HashMap<i32, u64>,
    /// Where whoever is aboard was a second ago, and how far they flew since it was last told.
    flown: HashMap<i32, (Location, f64)>,
    /// Which places around each ship (by its number) hulls can pass. Once a second she hears
    /// which chunks changed.
    open: HashMap<i64, Air>,
    /// The last change of chunks heard of in each dimension.
    changes: HashMap<Dimension, u64>,
    /// How near somebody must be for a ship to be shown.
    reach: near::Reach,
    /// Where the server put a ship's entities away before she could be taken out of the
    /// world: they come back there with their chunk, and belong to no ship any more.
    lost: Vec<Location>,
    /// The wind of the plugin Tempest, if it is there.
    winds: winds::Winds,
    /// Whether the server tells of placed blocks just now.
    hears_places: bool,
    /// Whether it tells of every block that is broken, and not only of Skywright's.
    hears_all_breaks: bool,
    tick: u64,
}

fn time(fuel: f64) -> String {
    let s = (fuel / FUEL_PER_SECOND) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn bar(share: f64) -> String {
    let n = (share.clamp(0.0, 1.0) * 5.0).ceil() as usize;
    format!("§6{}§8{}", "|".repeat(n), "|".repeat(5 - n))
}

/// What a ship can do, in a few lines.
fn report(rig: &Rig, hull: &[Block]) -> String {
    let (hot, drives) = flight::supplies(hull.iter());
    let mut s = format!("Blocks: {}\nWeight: {:.0}\nMax lift: {:.0}", hull.len(), rig.weight, rig.most_lift());
    if rig.hot_lift > 0.0 {
        s += &format!(" (hot air: {:.0})", rig.hot_lift);
    }
    if rig.wheels > 0.0 {
        s += &format!("\nWheels: {:.0} (capacity: {:.0})", rig.wheels, rig.wheels * flight::WHEEL_CARRY);
    }
    if rig.idle_wheels > 0.0 {
        s += &format!("\n§6{:.0} wheels can't roll.§r Place Road Wheels on the bottom edge facing outward.", rig.idle_wheels);
    }
    if rig.wheels > 0.0 && !rig.can_fly() {
        s += if rig.weight > rig.wheels * flight::WHEEL_CARRY {
            "\n\n§6Too heavy for its wheels.§r Movement will be slow; add more Road Wheels."
        } else {
            "\n\nToo heavy to fly — will drive on Road Wheels."
        };
    } else if !rig.can_fly() {
        s += "\n\n§cToo heavy to fly.§r Add a larger Sailcloth envelope above an Ember Box, Buoystones, or vertical Airscrews — or add Road Wheels to drive.";
    } else if rig.hot_lift > 0.0 && hot == 0.0 && rig.stone_lift < rig.weight {
        s += "\n\n§6Ember Boxes are unlit.§r Fuel them with coal before launching.";
    }
    if rig.screws() == 0.0 && rig.wheels == 0.0 {
        s += "\n\nNo Airscrews: can climb, descend, and turn slightly, but cannot cruise.";
    } else if drives == 0.0 {
        s += "\n\n§6No propulsion.§r Fuel a Clatter Engine or wind a Mainspring.";
    }
    s
}

impl Skywright {
    fn first_use(&mut self, player: i32) -> bool {
        let now = server::current_tick();
        self.last_use.insert(player, now) != Some(now)
    }

    // ---------- launching ----------

    fn survey(&self, helm: BlockPos) -> Result<Vec<Block>, String> {
        let found = hull::gather(|c| server::get_block(world::block_at(helm, c))).map_err(|t| match t {
            Trouble::TooBig => format!("Too many connected blocks (limit: {}). Place Chocks to separate the craft from the dock.", hull::MAX_BLOCKS),
            Trouble::TooWide => format!("Craft extends more than {} blocks from the Helm. Place Chocks to separate it from the dock.", hull::REACH),
            Trouble::TwoHelms => "This craft has more than one Helm. Remove the extra one.".to_string(),
        })?;
        Ok(found
            .into_iter()
            .map(|(at, state)| {
                let charge = self.charges.get(&store::spot(&world::block_at(helm, at))).copied().unwrap_or(0.0);
                Block { at, state, data: None, charge }
            })
            .collect())
    }

    fn ask_launch(&mut self, p: &Player, helm: BlockPos) {
        if !p.has_permission(FLY) {
            p.send_message("§cYou don't have permission to fly airships (requires skywright.fly).");
            return;
        }
        let hull = match self.survey(helm) {
            Ok(h) => h,
            Err(e) => return p.send_message(&format!("§c{e}")),
        };
        if hull.len() < 2 {
            p.send_message("§7This Helm isn't attached to a craft yet. Build an airship around it.");
            return;
        }
        let rig = Rig::of(&hull);
        let form = Form::menu("Ready to launch?", &report(&rig, &hull)).button("Launch").button("Cancel");
        if let Ok(f) = panels::show_form(p, &form) {
            self.forms.insert(f, Asked::Launch(helm));
        }
    }

    /// Casts a ship off, by a player at her helm or (`by`: none) by a harbour bell.
    fn launch(&mut self, by: Option<&Player>, helm: BlockPos) -> Result<(), String> {
        if id(&server::get_block(helm)) != blocks::HELM {
            return Err("The Helm is missing.".into());
        }
        let mut hull = self.survey(helm)?;
        if hull.iter().any(|b| !server::is_loaded(world::block_at(helm, b.at))) {
            return Err("Part of the craft is in unloaded chunks.".into());
        }
        // (By a bell: whose land the helm is on.)
        let who = by.map_or(By::Bell(helm), |p| By::Player(&p.uuid));
        if !hull.iter().all(|b| who.may(world::block_at(helm, b.at))) {
            return Err("Part of this craft is on someone else's claimed land. You need build permission from the owner.".into());
        }
        if by.is_none() && (hull.len() < 2 || !Rig::of(&hull).can_go()) {
            return Err("This craft can neither fly nor roll.".into());
        }
        for b in &mut hull {
            // (Turned on the ground, one of Powderkeg's guns shows only a speck where its models stand.)
            if blocks::is_gun(&b.state) {
                b.state = b.state.replace("bare=true", "bare=false");
            }
            if !blocks::spills(&b.state) {
                b.data = server::block_data(world::block_at(helm, b.at));
            }
        }
        let c = helm.center();
        let motion = Motion { pos: [c.x, c.y, c.z], yaw: 0.0, vel: [0.0; 3], spin: 0.0 };
        let berth = store::spot(&helm);
        let name = match (self.marks.get(&berth).filter(|n| !n.is_empty()), by) {
            (Some(name), _) => name.clone(),
            (None, Some(p)) => format!("{}'s Airship", p.name),
            (None, None) => "Unnamed Airship".to_string(),
        };
        // Written down first: whatever happens next, the blocks are not lost.
        let mut berths = vec![Berth { helm: [helm.x, helm.y, helm.z], quarters: 0 }];
        let was = self.moored.iter().position(|m| m.dimension == helm.dimension && m.at.helm == berths[0].helm).map(|n| self.moored.remove(n));
        if let Some(m) = &was {
            berths.extend(m.berths.iter().map(|b| b.seen_from(m.at.quarters)));
        }
        let number = store::add_ship(&name, helm.dimension, &motion, &hull, &berths, was.map(|m| m.id))?;
        self.unmark(berth);
        let mut order: Vec<&Block> = hull.iter().collect();
        order.sort_by_key(|b| (blocks::lift_order(&b.state), b.at[1]));
        // What leans on something and what holds something go at once, the plain rest later.
        let (rest, now): (Vec<&Block>, Vec<&Block>) = order.into_iter().partition(|b| b.data.is_none() && blocks::is_full(&b.state) && !store::holds_charge(&b.state));
        for b in now {
            let at = world::block_at(helm, b.at);
            if let Err(e) = server::set_block(at, "minecraft:air") {
                warn!("could not lift a block of {name}: {e}");
            }
            let s = store::spot(&at);
            if self.charges.remove(&s).is_some() {
                self.unsaved.remove(&s);
                store::drop_charge(s);
            }
        }
        let rest: Vec<BlockPos> = rest.into_iter().map(|b| world::block_at(helm, b.at)).collect();
        let mut ship = Ship::new(number, name, helm.dimension, motion, hull);
        ship.landed = true;
        ship.leaving = Some(ship.motion.pos);
        ship.berths = berths;
        ship.berths_until = self.tick + WORLD_SAVED;
        ship.lifting = rest;
        let deck: HashSet<Cell> = ship.hull.iter().map(|b| b.at).collect();
        let on_deck = |o: &Player| {
            let l = &o.location;
            let feet = world::cell_of([l.x, l.y - 0.2, l.z]);
            l.dimension == helm.dimension && o.game_mode != GameMode::Spectator && deck.contains(&[feet[0] - helm.x, feet[1] - helm.y, feet[2] - helm.z])
        };
        let others: Vec<Player> = server::online_players().into_iter().filter(|o| by.is_none_or(|p| o.id != p.id) && on_deck(o)).collect();
        // With nobody to seat, a big ship can wait for the next tick.
        if by.is_some() || !others.is_empty() || ship.lifting.len() <= LIFTED_AT_ONCE {
            ship.lift(LIFTED_AT_ONCE);
            ship.show();
        }
        // The one who cast off takes the helm; whoever stands on deck gets a bench.
        let mut free: Vec<(Cell, i32)> = ship.seats.clone();
        let mut board = |who: &Player| match free.first().copied() {
            Some((_, seat)) if server::mount(who.id, seat).is_ok() => {
                free.remove(0);
            }
            _ => who.send_message("§6You're aboard. §7No free Crew Bench available — watch your step near the edge."),
        };
        if let Some(p) = by {
            board(p);
        }
        for o in &others {
            board(o);
        }
        server::play_sound("minecraft:item.armor.equip_leather", c, 1.0, 0.6, None);
        if let Some(p) = by {
            server::publish("saga:did", &format!("{} skywright:launched 1", p.uuid));
            advancements::give(p, "launched");
            if ship.hull.len() >= 500 {
                advancements::give(p, "big");
            }
            if ship.rig.wheels > 0.0 {
                advancements::give(p, "cart");
            }
            let rises = if ship.rig.can_fly() { ", Jump to climb, Sprint to descend" } else { "" };
            p.send_message(&format!("§6Launched! §7Move forward/back for throttle, left/right to steer{rises}. Right-click the Helm or run /ship dock to land; sneak to leave the Helm."));
        }
        self.ships.push(ship);
        self.open.clear();
        self.listen_for_breaks();
        Ok(())
    }

    // ---------- ships to try out ----------

    /// Makes the ship on a helm ready to go (`/ship ready`): a name, and full fires.
    fn ready(&mut self, helm: BlockPos, name: &str) -> Result<String, String> {
        if id(&server::get_block(helm)) != blocks::HELM {
            return Err("No Helm found at that position.".into());
        }
        let mut hull = self.survey(helm)?;
        for b in hull.iter_mut().filter(|b| matches!(id(&b.state), blocks::EMBER_BOX | blocks::CLATTER_ENGINE)) {
            b.charge = FUEL_FULL;
            let s = store::spot(&world::block_at(helm, b.at));
            self.charges.insert(s, b.charge);
            store::set_charge(s, b.charge);
        }
        self.mark(store::spot(&helm), name);
        Ok(report(&Rig::of(&hull), &hull))
    }

    /// Takes all ships of a name away for good (`/ship scrap`), in the air or docked, with what is in
    /// them. How many there were, and how many docked ones are too far away.
    fn scrap(&mut self, name: &str) -> (usize, usize) {
        let (mut gone, mut far) = (0, 0);
        while let Some(i) = self.ships.iter().position(|s| s.name == name) {
            let mut ship = self.ships.remove(i);
            ship.lift(usize::MAX);
            let aboard: Vec<i32> = ship.crew.keys().chain(ship.walkers.keys()).copied().collect();
            for p in aboard.into_iter().filter_map(server::get_player) {
                server::dismount(p.id);
                p.add_effect("slow_falling", 30, 0);
            }
            ship.hide();
            if let Err(e) = store::delete_ship(ship.id) {
                warn!("ship {} is not deleted: {e}", ship.id);
            }
            gone += 1;
        }
        let docked: Vec<Spot> = self.marks.iter().filter(|(_, n)| *n == name).map(|(s, _)| *s).collect();
        for s in docked {
            let helm = BlockPos::in_dimension(world::dimension(s.0), s.1, s.2, s.3);
            if !server::is_loaded(helm) {
                far += 1;
                continue;
            }
            if id(&server::get_block(helm)) == blocks::HELM
                && let Ok(mut hull) = self.survey(helm)
            {
                hull.sort_by_key(|b| (blocks::lift_order(&b.state), b.at[1]));
                for b in &hull {
                    let at = world::block_at(helm, b.at);
                    let _ = server::set_block(at, "minecraft:air");
                    let s = store::spot(&at);
                    if self.charges.remove(&s).is_some() {
                        self.unsaved.remove(&s);
                        store::drop_charge(s);
                    }
                    self.unmark(s);
                }
                gone += 1;
            }
            self.unmark(s);
            // (Else she would come back after a crash.)
            let same = |m: &Moored| store::spot(&BlockPos::in_dimension(m.dimension, m.at.helm[0], m.at.helm[1], m.at.helm[2])) == s;
            while let Some(n) = self.moored.iter().position(same) {
                let _ = store::delete_ship(self.moored.remove(n).id);
            }
        }
        self.open.clear();
        (gone, far)
    }

    /// What `/ship scrap <name>` answers.
    fn scrapped(&mut self, name: &str) -> String {
        match self.scrap(name) {
            (n, 0) => format!("§7Removed {n} airship(s) named {name}."),
            (n, far) => format!("§7Removed {n} airship(s) named {name} ({far} docked in unloaded chunks)."),
        }
    }

    // ---------- docking ----------

    /// Puts a ship back into the world as blocks, square to it, at the nearest place she fits.
    fn dock(&mut self, i: usize, by: By) -> Result<(), String> {
        self.ships[i].lift(usize::MAX);
        let ship = &self.ships[i];
        if !ship.awake() {
            return Err("The airship is in unloaded chunks.".into());
        }
        let quarters = (ship.motion.yaw / 90.0).round() as i32;
        let square = quarters as f64 * 90.0;
        let base = world::cell_of(ship.motion.pos);
        // Half a block of slack each way in height: she may hang just over or in the ground.
        let near = (ship.motion.pos[1] - 0.5).round() as i32;
        let spots = |y: i32| -> Vec<BlockPos> {
            let at = Motion { pos: [base[0] as f64 + 0.5, y as f64 + 0.5, base[2] as f64 + 0.5], yaw: square, vel: [0.0; 3], spin: 0.0 };
            ship.hull
                .iter()
                .map(|b| {
                    let c = world::cell_of(flight::place(&at, b.at));
                    BlockPos::in_dimension(ship.dimension, c[0], c[1], c[2])
                })
                .collect()
        };
        let fits = |ps: &Vec<BlockPos>| ps.iter().all(|p| server::is_loaded(*p) && in_world(p) && blocks::is_open(&server::get_block(*p)));
        let places = [near, near + 1, near - 1]
            .into_iter()
            .map(spots)
            .find(fits)
            .ok_or("Not enough room to dock here. Docking aligns the craft to the block grid, so make sure there is clear space around it.")?;

        if !places.iter().all(|p| by.may(*p)) {
            return Err("This area is claimed by someone else. You need build permission from the owner.".into());
        }

        let mut ship = self.ships.remove(i);
        // The helm is cell 0 of the hull, wherever it is in the list.
        let helm_at = ship.hull.iter().position(|b| b.at == [0; 3]).map_or(base, |n| [places[n].x, places[n].y, places[n].z]);
        let crew: Vec<i32> = ship.seats.iter().flat_map(|(_, e)| server::passengers(*e)).collect();
        let decks: Vec<(i32, BlockPos)> = crew
            .iter()
            .filter_map(|who| {
                let seat = ship.seats.iter().find(|(_, e)| server::vehicle(*who) == Some(*e))?.0;
                ship.hull.iter().position(|b| b.at == seat).map(|n| (*who, places[n]))
            })
            .collect();
        // Whole blocks first, then what leans on them, from the bottom up.
        let mut order: Vec<usize> = (0..ship.hull.len()).collect();
        order.sort_by_key(|&n| (std::cmp::Reverse(blocks::lift_order(&ship.hull[n].state)), ship.hull[n].at[1]));
        let mut lost = Vec::new();
        for n in order {
            let (b, at) = (&ship.hull[n], places[n]);
            if let Err(e) = server::set_block(at, &blocks::turn(&b.state, quarters)) {
                warn!("could not put down {} of {}: {e}", b.state, ship.name);
                lost.push(id(&b.state).to_string());
                continue;
            }
            if let Some(data) = &b.data {
                if let Err(e) = server::merge_block_data(at, data) {
                    warn!("could not give {} of {} its contents back: {e}", b.state, ship.name);
                }
            }
            if store::holds_charge(&b.state) {
                let s = store::spot(&at);
                self.charges.insert(s, b.charge);
                store::set_charge(s, b.charge);
            }
            if store::is_marked(&b.state) {
                self.mark(store::spot(&at), "");
            }
        }
        for block in lost {
            let l = Location::in_dimension(ship.dimension, ship.motion.pos[0], ship.motion.pos[1] + 1.0, ship.motion.pos[2]);
            let _ = server::drop_item(&ItemStack::new(&block, 1), l);
        }
        self.mark((world::dim_id(ship.dimension), helm_at[0], helm_at[1], helm_at[2]), &ship.name);
        // Her entry is kept until the world is saved with her in it.
        let at = Berth { helm: helm_at, quarters: quarters.rem_euclid(4) };
        ship.motion = Motion { pos: at.helm.map(|v| v as f64 + 0.5), yaw: square, vel: [0.0; 3], spin: 0.0 };
        ship.save();
        if let Err(e) = store::set_berths(ship.id, &ship.berths, Some(at)) {
            warn!("could not note where ship {} docked: {e}", ship.id);
        }
        self.moored.push(Moored { id: ship.id, dimension: ship.dimension, at, berths: std::mem::take(&mut ship.berths), until: self.tick + WORLD_SAVED });
        for who in &crew {
            server::dismount(*who);
        }
        // Whoever walks about stays where they are on her, which is square to the world now.
        let square = (ship.motion.pos, ship.motion.yaw);
        for (&who, w) in &ship.walkers {
            let Some(e) = server::get_entity(who) else { continue };
            let [x, y, z] = deck::ashore(square, *w);
            server::teleport(who, Location { x, y: y + 0.05, z, ..e.location });
        }
        ship.hide();
        for (who, seat) in decks {
            let look = server::get_entity(who).map(|e| (e.location.yaw, e.location.pitch)).unwrap_or_default();
            let c = seat.center();
            server::teleport(who, Location { x: c.x, y: seat.y as f64 + 1.05, z: c.z, yaw: look.0, pitch: look.1, dimension: ship.dimension });
        }
        server::play_sound(
            "minecraft:block.wood.place",
            Location::in_dimension(ship.dimension, ship.motion.pos[0], ship.motion.pos[1], ship.motion.pos[2]),
            1.0,
            0.7,
            None,
        );
        self.open.clear();
        Ok(())
    }

    // ---------- what the server tells of ----------

    /// Everybody puts down blocks all the time, and only Skywright's are of interest here. Such a block is placed by a
    /// click with it, which is told just before: from there to the next tick placed blocks are heard of.
    fn listen_for_places(&mut self, on: bool) {
        if self.hears_places != on && server::hear("on_block_place", on).is_ok() {
            self.hears_places = on;
        }
    }

    /// Of blocks that are broken only Skywright's matter, but while a ship is lifted out of the world all of hers do.
    fn listen_for_breaks(&mut self) {
        let all = self.ships.iter().any(|s| !s.lifting.is_empty());
        if self.hears_all_breaks != all && server::hear_on("on_block_break", if all { &[] } else { &store::KEPT }).is_ok() {
            self.hears_all_breaks = all;
        }
    }

    // ---------- flying ----------

    /// Forgets the places around a ship whose chunks have changed.
    fn refresh_air(&mut self, i: usize) {
        let ship = &self.ships[i];
        if !ship.awake() {
            self.open.remove(&ship.id);
        } else if let Some(air) = self.open.get_mut(&ship.id) {
            let news = server::changed_chunks(ship.dimension, air.since);
            air.forget(&news.chunks.iter().map(|c| [c.x, c.z]).collect(), news.upto);
            self.changes.insert(ship.dimension, news.upto);
        }
    }

    /// Whether anything stands in the way of a ship at `m`.
    fn blocked(open: &mut Air, ship: &Ship, m: &Motion) -> bool {
        let placing = Placing::of(m);
        open.new_turn();
        ship.skin.iter().any(|&c| {
            let [x, y, z] = placing.place(c);
            let rim = |v: f64, r: f64| [(v - r).floor() as i32, (v + r).floor() as i32];
            let (xs, ys, zs) = (rim(x, 0.35), rim(y, 0.45), rim(z, 0.35));
            if open.all_open([xs[0], ys[0], zs[0]], [xs[1], ys[1], zs[1]]) {
                return false;
            }
            let ends = |v: [i32; 2]| if v[0] == v[1] { 1 } else { 2 };
            (0..ends(xs)).any(|i| {
                (0..ends(ys)).any(|j| {
                    (0..ends(zs)).any(|k| {
                        let at = [xs[i], ys[j], zs[k]];
                        let pos = BlockPos::in_dimension(ship.dimension, at[0], at[1], at[2]);
                        !open.is_open(at, || server::is_loaded(pos), || blocks::is_open(&server::get_block(pos)))
                    })
                })
            })
        })
    }

    fn fly(&mut self, i: usize) {
        let ship = &mut self.ships[i];
        let mut crew = HashMap::new();
        let mut pilot = None;
        for (n, (cell, seat)) in ship.seats.iter().enumerate() {
            for who in server::passengers(*seat) {
                crew.insert(who, *cell);
                if n == 0 && *cell == [0; 3] {
                    pilot = Some(who);
                }
            }
        }
        ship.crew = crew;
        if ship.leaving.is_some_and(|from| (0..3).map(|a| (ship.motion.pos[a] - from[a]).powi(2)).sum::<f64>() > orders::AWAY.powi(2)) {
            ship.leaving = None;
        }
        let axis = |plus: bool, minus: bool| plus as i32 as f64 - minus as i32 as f64;
        let helm = pilot.and_then(server::held_keys).map_or(Helm::default(), |k| Helm {
            throttle: axis(k.forward, k.backward),
            turn: axis(k.right, k.left),
            climb: axis(k.jump, k.sprint),
        });
        if ship.course.is_some() {
            if helm == Helm::default() {
                return self.tour(i);
            }
            // Whoever takes her helm has her.
            ship.course = None;
            store::set_course(ship.id, None);
            if let Some(who) = pilot {
                server::send_message(who, &format!("§6Taking manual control of {}. §7Right-click the Helm or run /ship dock to land.", ship.name));
            }
        }
        let helm = orders::follow(ship.working(), ship.motion.pos[1], helm);

        let (hot, drives) = flight::supplies(ship.working());
        let was = ship.motion;
        let mut m = was;
        let mut used = flight::steer(&ship.rig, &mut m, helm, hot, drives);
        let piloted = pilot.is_some() && !ship.landed && ship.step.is_none();
        if (helm.throttle != 0.0 || piloted) && ship.dimension == Dimension::Overworld && let Some(wind) = self.winds.at(was.pos[0], was.pos[2], self.tick) {
            flight::blow(&ship.rig, &mut m, helm, drives, wind);
            if piloted {
                flight::shove(&ship.rig, &mut m, wind);
            }
        }
        let on_wheels = ship.rig.wheels > 0.0 && (ship.landed || ship.step.is_some());
        if (ship.landed || ship.step.is_some()) && (helm.climb <= 0.0 || m.vel[1] <= 0.0) {
            // On the ground with nobody asking to climb: the fires are banked.
            m.vel[1] = 0.0;
            used.heat = 0.0;
            if ship.rig.wheels > 0.0 {
                used.drive = used.drive.max(flight::roll(&ship.rig, &mut m, helm, drives));
            } else {
                m.vel = [m.vel[0] * 0.7, 0.0, m.vel[2] * 0.7];
            }
        }
        flight::burn(&mut ship.hull, &ship.works, used);
        ship.used = used;
        for v in &mut m.vel {
            if v.abs() < 1e-4 {
                *v = 0.0;
            }
        }

        // Wheels climb a step one block high, a bit each tick, and go on once they are up.
        let stepping = ship.step.is_some();
        if let Some(top) = ship.step {
            m.vel[1] = (top - m.pos[1]).clamp(0.0, STEP);
        }

        // Move all at once if nothing is in the way, else each way that is still free.
        let open = self.open.entry(ship.id).or_insert_with(|| Air::after(self.changes.get(&ship.dimension).copied().unwrap_or(0)));
        let mut to = Motion { yaw: m.yaw + m.spin, ..m };
        for a in 0..3 {
            to.pos[a] += m.vel[a];
        }
        let moving = to.pos != was.pos || to.yaw != was.yaw;
        if moving && Self::blocked(open, ship, &to) && !Self::blocked(open, ship, &was) {
            to = m;
            let speed = (m.vel[0], m.vel[2]);
            for a in [1, 0, 2] {
                let mut t = to;
                t.pos[a] += m.vel[a];
                if m.vel[a] != 0.0 && Self::blocked(open, ship, &t) {
                    to.vel[a] = 0.0;
                } else {
                    to.pos[a] = t.pos[a];
                }
            }
            let t = Motion { yaw: to.yaw + m.spin, ..to };
            if m.spin != 0.0 && Self::blocked(open, ship, &t) {
                to.spin = 0.0;
            } else {
                to.yaw = t.yaw;
            }
            let stopped = (to.vel[0], to.vel[2]) != speed;
            if on_wheels && stopped && ship.step.is_none() && to.vel[1] <= 0.0 {
                let top = rest(was.pos[1]) + 1.0;
                let up = Motion { pos: [was.pos[0], top, was.pos[2]], ..was };
                let over = Motion { pos: [was.pos[0] + speed.0, top, was.pos[2] + speed.1], ..was };
                if !Self::blocked(open, ship, &up) && !Self::blocked(open, ship, &over) {
                    ship.step = Some(top);
                }
            }
            if ship.step.is_some() && speed != (0.0, 0.0) {
                // She keeps pushing against the step while she climbs it.
                (to.vel[0], to.vel[2]) = speed;
            }
        }
        if let Some(top) = ship.step {
            to.vel[1] = 0.0;
            // Up, or something came in the way above her since.
            if to.pos[1] >= top - 1e-6 || (stepping && to.pos[1] <= was.pos[1]) {
                ship.step = None;
            }
        }
        to.yaw = to.yaw.rem_euclid(360.0);
        ship.motion = to;
        if on_wheels || self.tick % 5 == 0 || to.vel[1] < 0.0 {
            let mut under = to;
            under.pos[1] -= 0.12;
            ship.landed = Self::blocked(open, ship, &under);
            // Wheels stand on the ground, not a little above it.
            let ground = Motion { pos: [to.pos[0], rest(to.pos[1]), to.pos[2]], ..to };
            if ship.landed && ship.rig.wheels > 0.0 && ship.step.is_none() && to.vel[1] <= 0.0 && ground.pos[1] < to.pos[1] && !Self::blocked(open, ship, &ground) {
                ship.motion.pos[1] = ground.pos[1];
            }
        }

        self.show_flight(i, helm, drives);
    }

    /// What everyone sees and hears of a ship that has just moved.
    fn show_flight(&mut self, i: usize, helm: Helm, drives: f64) {
        let ship = &mut self.ships[i];
        // Each in her turn, so that not all ships move in one tick.
        if (self.tick + ship.id as u64) % ship.stride() == 0 {
            ship.move_entities(self.tick);
        }
        Self::carry(ship, self.tick, &self.afoot);
        if self.tick % 5 == 0 {
            ship.spin_screws(flight::screw_spin(ship.used, helm, drives));
            ship.roll_wheels();
        }
        if self.tick % 10 == 0 {
            Self::signs_of_life(ship, helm);
        }
        if self.tick % 200 == 0 {
            ship.save();
        }
    }

    /// A tick on the course she flies by herself.
    fn tour(&mut self, i: usize) {
        let ship = &mut self.ships[i];
        let Some(mut course) = ship.course.take() else { return };
        let (was, from) = (ship.motion, course.next);
        let to = course.step(&was, ship.rig.ahead);
        let open = self.open.entry(ship.id).or_insert_with(|| Air::after(self.changes.get(&ship.dimension).copied().unwrap_or(0)));
        let still = to.pos == was.pos && to.yaw == was.yaw;
        if still || !Self::blocked(open, ship, &to) || Self::blocked(open, ship, &was) {
            course.moved();
            ship.motion = to;
        } else {
            let over = course.over(&was).filter(|m| !Self::blocked(open, ship, m));
            ship.motion = over.unwrap_or(Motion { vel: [0.0; 3], spin: 0.0, ..was });
        }
        ship.landed = false;
        ship.used = course.used();
        if course.next != from {
            store::set_course(ship.id, Some(&course));
        }
        let helm = Helm { throttle: ship.used.drive, ..Helm::default() };
        ship.course = Some(course);
        self.show_flight(i, helm, 1.0);
    }

    /// Another plugin has a ship standing somewhere, and wants her in the air.
    fn cast_off(&mut self, o: course::Order) -> Result<(), String> {
        let dimension = course::dimension(&o);
        let helm = BlockPos::in_dimension(dimension, o.helm[0], o.helm[1], o.helm[2]);
        // Asked again after a crash: the world went back to before she left, so the one that
        // left is gone.
        let left = |s: &Ship| s.dimension == dimension && s.berths.iter().any(|b| b.helm == o.helm);
        while let Some(i) = self.ships.iter().position(left) {
            let mut old = self.ships.remove(i);
            old.hide();
            store::delete_ship(old.id)?;
        }
        let was = self.ships.len();
        self.mark(store::spot(&helm), &o.name);
        self.launch(None, helm)?;
        let Some(ship) = self.ships.get_mut(was) else { return Ok(()) };
        for b in ship.hull.iter_mut().filter(|b| matches!(id(&b.state), blocks::EMBER_BOX | blocks::CLATTER_ENGINE)) {
            b.charge = o.fuel.min(FUEL_FULL);
        }
        ship.course = o.course;
        if ship.course.is_some() {
            store::set_course(ship.id, ship.course.as_ref());
        }
        ship.save();
        Ok(())
    }

    /// Makes her solid for those on foot near her, and keeps in mind who walks about on her.
    fn carry(ship: &mut Ship, tick: u64, afoot: &[Player]) {
        let (now, _) = ship.glide(tick);
        ship.walkers.clear();
        let mut near = Vec::new();
        for p in afoot.iter().filter(|p| p.location.dimension == ship.dimension && !ship.crew.contains_key(&p.id)) {
            let l = p.location;
            let far = (0..3).map(|a| ([l.x, l.y, l.z][a] - now.0[a]).abs()).fold(0.0, f64::max);
            if far > hull::REACH as f64 + deck::NEAR as f64 {
                continue;
            }
            let on = deck::aboard(now, [l.x, l.y, l.z]);
            if deck::is_near(&ship.solid, ship.solid_box, on) {
                near.push(p.uuid.clone());
            }
            if deck::under(&ship.solid, on).is_some() {
                ship.walkers.insert(p.id, on);
            }
        }
        near.sort_unstable();
        ship.lay_decks(tick, near);
    }

    /// The crew's instruments, smoke and noise.
    fn signs_of_life(ship: &Ship, helm: Helm) {
        let v = ship.motion.vel;
        let speed = (v[0] * v[0] + v[2] * v[2]).sqrt() * 20.0;
        let mut line = format!("§e{} §7| height §f{:.0} §7| §f{:.1} §7blocks/s", ship.name, ship.motion.pos[1], speed);
        if ship.rig.hot_lift > 0.0 {
            line += &format!(" §7| heat {} §f{}", bar(ship.used.heat), time(ship.charge(blocks::EMBER_BOX)));
        }
        if ship.rig.screws() + ship.rig.wheels > 0.0 {
            let engine = ship.charge(blocks::CLATTER_ENGINE);
            let spring = ship.charge(blocks::MAINSPRING);
            line += &match (engine > 0.0, spring > 0.0) {
                (true, _) => format!(" §7| engine §f{}", time(engine)),
                (_, true) => format!(" §7| spring §f{:.0}s", spring / 20.0),
                _ => " §7| §cno drive".to_string(),
            };
        }
        for who in ship.crew.keys() {
            server::send_action_bar(*who, &line);
        }
        for b in ship.working() {
            let smoke = match id(&b.state) {
                blocks::EMBER_BOX if b.charge > 0.0 && ship.used.heat > 0.05 => ("minecraft:flame", ship.used.heat > 0.6),
                blocks::CLATTER_ENGINE if b.charge > 0.0 && ship.used.drive > 0.05 => ("minecraft:smoke", true),
                _ => continue,
            };
            let [x, y, z] = flight::place(&ship.motion, b.at);
            let at = Location::in_dimension(ship.dimension, x, y + 0.7, z);
            let _ = server::spawn_particle(smoke.0, at, if smoke.1 { 4 } else { 1 }, Vec3::new(0.2, 0.1, 0.2), 0.01, None);
        }
        let at = Location::in_dimension(ship.dimension, ship.motion.pos[0], ship.motion.pos[1], ship.motion.pos[2]);
        if helm.climb > 0.0 && ship.used.heat > 0.05 {
            server::play_sound("minecraft:block.blastfurnace.fire_crackle", at, 1.0, 0.7, None);
        }
        if ship.used.drive > 0.05 {
            server::play_sound("minecraft:entity.minecart.riding", at, 0.15, 1.4, None);
        }
    }

    /// Ships in chunks that are not loaded rest; they come back when someone comes near.
    /// After a restart: finds out whether the world still holds a ship as blocks where the
    /// database has her flying, or lost her where the database has her docked. Only a crash
    /// between two world saves does that.
    fn settle_doubts(&mut self) {
        let mut i = 0;
        while i < self.ships.len() {
            let ship = &self.ships[i];
            let Some(doubt) = &ship.doubt else {
                i += 1;
                continue;
            };
            let block = |c: Cell| BlockPos::in_dimension(ship.dimension, c[0], c[1], c[2]);
            // Looking loads the chunk, unless nobody has opened that dimension yet.
            let near = block(doubt.docked.or(ship.berths.first().copied()).map_or([0; 3], |b| b.helm));
            server::get_block(near);
            if !server::is_loaded(near) {
                i += 1;
                continue;
            }
            let found = |b: &Berth| ship.hull.iter().filter(|h| id(&server::get_block(block(b.cell(h.at)))) == id(&h.state)).count();
            let docked = doubt.docked;
            // Where she docked, one block is enough: her crew may have taken her apart since.
            let stands = docked.filter(|b| found(b) > 0).or_else(|| ship.berths.iter().copied().find(|b| found(b) * 2 > ship.hull.len()));
            if let Some(b) = stands {
                let ship = self.ships.remove(i);
                self.mark((world::dim_id(ship.dimension), b.helm[0], b.helm[1], b.helm[2]), &ship.name);
                if docked != Some(b) {
                    info!("{} is back where she cast off: the world was not saved since", ship.name);
                    for h in ship.hull.iter().filter(|h| store::holds_charge(&h.state)) {
                        let c = b.cell(h.at);
                        let s = store::spot(&BlockPos::in_dimension(ship.dimension, c[0], c[1], c[2]));
                        self.charges.insert(s, h.charge);
                        store::set_charge(s, h.charge);
                    }
                }
                if let Err(e) = store::delete_ship(ship.id) {
                    warn!("could not forget ship {}: {e}", ship.id);
                }
                continue;
            }
            if let Some(b) = docked {
                info!("{} had docked, but the world was not saved since: she is in the air again", ship.name);
                for h in ship.hull.iter().filter(|h| store::holds_charge(&h.state)) {
                    let s = store::spot(&block(b.cell(h.at)));
                    self.charges.remove(&s);
                    store::drop_charge(s);
                }
            }
            let ship = &mut self.ships[i];
            ship.doubt = None;
            ship.berths.clear();
            if let Err(e) = store::set_berths(ship.id, &[], None) {
                warn!("could not save ship {}: {e}", ship.id);
            }
            i += 1;
        }
    }

    /// Forgets old berths once the world has been saved (`all`: the server is stopping, which
    /// saves it).
    fn forget_berths(&mut self, all: bool) {
        let now = self.tick;
        self.moored.retain(|m| {
            let keep = !all && now < m.until;
            if !keep {
                if let Err(e) = store::delete_ship(m.id) {
                    warn!("could not forget ship {}: {e}", m.id);
                }
            }
            keep
        });
        for s in &mut self.ships {
            if s.doubt.is_none() && !s.berths.is_empty() && (all || now >= s.berths_until) {
                s.berths.clear();
                if let Err(e) = store::set_berths(s.id, &[], None) {
                    warn!("could not save ship {}: {e}", s.id);
                }
            }
        }
    }

    fn wake_and_rest(&mut self) {
        let players: Vec<Location> = server::online_players().into_iter().map(|p| p.location).collect();
        for i in 0..self.ships.len() {
            let s = &self.ships[i];
            if s.doubt.is_some() {
                continue;
            }
            let [x, y, z] = s.motion.pos;
            let c = world::cell_of([x, y, z]);
            let far = s.far(&players);
            let mut there = server::is_loaded(BlockPos::in_dimension(s.dimension, c[0], c[1], c[2])) && self.reach.shows(far, s.awake());
            if s.awake() && !s.whole() {
                self.reach.lost_at(far.unwrap_or(f64::INFINITY));
                self.lost.push(Location::in_dimension(s.dimension, x, y, z));
                there = false;
            }
            let s = &self.ships[i];
            if there && !s.awake() {
                self.sweep(Location::in_dimension(s.dimension, x, y, z));
                let s = &mut self.ships[i];
                s.show();
                if s.course.is_some() {
                    s.save();
                    store::set_course(s.id, s.course.as_ref());
                }
                self.seat_returning(i);
            } else if !there && s.awake() {
                let s = &mut self.ships[i];
                if s.course.is_none() {
                    s.motion.vel = [0.0; 3];
                    s.motion.spin = 0.0;
                }
                s.save();
                s.hide();
            }
        }
        let back = |l: &Location| players.iter().any(|p| p.dimension == l.dimension && (p.x - l.x).abs().max((p.z - l.z).abs()) < near::LEAST);
        let (now, later) = std::mem::take(&mut self.lost).into_iter().partition(back);
        self.lost = later;
        let now: Vec<Location> = now;
        for l in now {
            self.sweep(l);
        }
    }

    /// Takes away ships' entities that belong to no ship any more (the server stopped
    /// before it could).
    fn sweep(&self, near: Location) {
        let ours: HashSet<i32> = self.ships.iter().flat_map(|s| s.shown.iter().map(|e| e.entity).chain(s.decks.iter().map(|d| d.1)).chain(s.bodies.iter().copied())).collect();
        for e in server::entities_near(near, hull::REACH as f64 * 2.0) {
            let kind = matches!(e.kind.as_str(), "minecraft:block_display" | "minecraft:item_display" | "minecraft:interaction" | "minecraft:shulker");
            if kind && !ours.contains(&e.id) && server::entity_data(e.id).is_some_and(|d| d.contains(&format!("\"{TAG}\""))) {
                server::remove_entity(e.id);
            }
        }
    }

    // ---------- crew who leave the game and come back ----------

    fn remember(&self, p: &Player) {
        for s in &self.ships {
            if let Some(c) = s.crew.get(&p.id) {
                let _ = storage::set(&format!("crew:{}", p.uuid), format!("{} {} {} {}", s.id, c[0], c[1], c[2]));
            }
        }
    }

    fn seat_returning(&mut self, i: usize) {
        for p in server::online_players() {
            self.reseat(&p, Some(i));
        }
    }

    fn reseat(&self, p: &Player, only: Option<usize>) {
        let key = format!("crew:{}", p.uuid);
        let Some(v) = storage::get(&key) else { return };
        let n: Vec<i64> = v.split(' ').filter_map(|x| x.parse().ok()).collect();
        let [ship, x, y, z] = n[..] else { return storage::delete(&key) };
        let Some(i) = self.ships.iter().position(|s| s.id == ship) else { return storage::delete(&key) };
        if only.is_some_and(|o| o != i) || !self.ships[i].awake() {
            return;
        }
        let cell = [x as i32, y as i32, z as i32];
        if let Some((_, seat)) = self.ships[i].seats.iter().find(|(c, e)| *c == cell && server::passengers(*e).is_empty()) {
            // Beside the seat first: she may have flown on.
            server::teleport(p.id, Location { yaw: p.location.yaw, pitch: p.location.pitch, ..self.ships[i].stand(cell, Part::Seat) });
            let _ = server::mount(p.id, *seat);
        }
        storage::delete(&key);
    }

    // ---------- fuel ----------

    /// Feeds what the player holds to an ember box or engine with `have` in it. Answers what
    /// it holds now, if that changed.
    fn stoke(p: &Player, state: &str, have: f64) -> Option<f64> {
        let kind = id(state);
        if kind == blocks::MAINSPRING {
            p.send_action_bar(&format!("§7Mainspring: wound §f{:.0}%", have / flight::SPRING_FULL * 100.0));
            return None;
        }
        let name = if kind == blocks::EMBER_BOX { "Ember box" } else { "Clatter engine" };
        let item = p.held_item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
        let Some(worth) = blocks::fuel(item) else {
            p.send_action_bar(&format!("§7{name}: §f{} §7at full burn", time(have)));
            return None;
        };
        if have + worth > FUEL_FULL {
            p.send_action_bar(&format!("§7{name}: full, §f{}", time(have)));
            return None;
        }
        if p.game_mode != GameMode::Creative {
            if server::take_item(p.id, item, 1) == 0 {
                return None;
            }
            if item == "minecraft:lava_bucket" {
                let _ = p.give("minecraft:bucket", 1);
            }
        }
        server::play_sound("minecraft:item.firecharge.use", p.location, 0.5, 1.3, None);
        p.send_action_bar(&format!("§7{name}: §f{} §7at full burn", time(have + worth)));
        Some(have + worth)
    }

    // ---------- standing orders and harbours ----------

    fn mark(&mut self, s: Spot, name: &str) {
        if self.marks.get(&s).is_none_or(|n| n != name) {
            self.marks.insert(s, name.to_string());
            store::set_mark(s, name);
        }
    }

    fn unmark(&mut self, s: Spot) {
        self.signals.remove(&s);
        if self.marks.remove(&s).is_some() {
            store::drop_mark(s);
        }
    }

    /// Asks which height the weatherglass a player used should hold.
    fn ask_height(&mut self, p: &Player, held: f64, here: f64, about: Asked) {
        let (low, high) = match p.location.dimension {
            Dimension::Overworld => (-60.0, 319.0),
            d => {
                let (low, high) = dims::heights(d, (-64, 319));
                (low as f64 + 1.0, high as f64)
            }
        };
        let held = orders::height(held);
        let at = held.unwrap_or(here).round().clamp(low, high);
        let form = Form::input("Weatherglass").toggle("Hold a height", held.is_some()).slider("Height", low as f32, high as f32, 1.0, at as f32).submit("Set it");
        if let Ok(f) = panels::show_form(p, &form) {
            self.forms.insert(f, about);
        }
    }

    /// Sets the telegraph of a ship in the air, and shows it.
    fn give_order(&mut self, i: usize, at: Cell, order: &str) {
        let ship = &mut self.ships[i];
        let Some(b) = ship.hull.iter_mut().find(|b| b.at == at) else { return };
        b.state = format!("{}[order={order}]", blocks::TELEGRAPH);
        let look = format!("{{block_state:{}}}", world::state_snbt(&b.state));
        if let Some(s) = ship.shown.iter().find(|s| s.at == at && s.part == Part::Block) {
            if let Err(e) = server::merge_entity_data(s.entity, &look) {
                warn!("the telegraph of {} does not show its order: {e}", ship.name);
            }
        }
        ship.save();
    }

    /// Lookouts give a signal while a ship in the air is near; bells and telegraphs listen.
    fn keep_watch(&mut self) {
        let posts: Vec<Spot> = self.marks.keys().copied().collect();
        let mut listeners = Vec::new();
        for s in posts {
            let at = BlockPos::in_dimension(world::dimension(s.0), s.1, s.2, s.3);
            if !server::is_loaded(at) {
                self.signals.remove(&s);
                continue;
            }
            let state = server::get_block(at);
            if !store::is_marked(&state) {
                self.unmark(s);
                continue;
            }
            if matches!(id(&state), blocks::BELL | blocks::TELEGRAPH) {
                listeners.push((s, at, state));
                continue;
            }
            if id(&state) != blocks::LOOKOUT {
                continue;
            }
            let seen = self.ships.iter().filter(|v| v.awake() && v.leaving.is_none() && world::dim_id(v.dimension) == s.0);
            let nearest = seen.map(|v| orders::off([s.1, s.2, s.3], v.motion.pos)).min_by(f64::total_cmp);
            let signal = orders::sighting(nearest);
            if self.signals.get(&s) != Some(&signal) {
                match server::set_redstone_output(at, signal) {
                    Ok(()) => {
                        self.signals.insert(s, signal);
                    }
                    Err(e) => warn!("a harbour lookout gives no signal: {e}"),
                }
            }
        }
        // Flint does not tell a plugin what its own calls lead to, so a lookout's signal
        // reaches a bell or a telegraph without `on_redstone`: they are asked here.
        for (s, at, state) in listeners {
            let power = server::redstone_power(at);
            let was = self.signals.get(&s).copied().unwrap_or(power);
            self.hear(at, &state, power, was);
        }
    }

    /// A bell or a telegraph gets `power` where it got `was`. Each change counts once,
    /// whether Flint tells of it or the watch finds it.
    fn hear(&mut self, pos: BlockPos, block: &str, power: u8, was: u8) {
        let was = self.signals.insert(store::spot(&pos), power).unwrap_or(was);
        if power == was {
            return;
        }
        match id(block) {
            blocks::TELEGRAPH => {
                if let Some(order) = orders::order_of_signal(power).filter(|o| *o != orders::order(block)) {
                    if let Err(e) = server::set_block_property(pos, "order", order) {
                        warn!("a telegraph does not take its order: {e}");
                    }
                }
            }
            blocks::BELL if was == 0 => {
                // Nobody is there to be told why not.
                let _ = self.ring(pos);
            }
            _ => {}
        }
    }

    /// A harbour bell: the nearest ship in the air docks, or else the nearest docked one casts
    /// off.
    fn ring(&mut self, bell: BlockPos) -> Result<String, String> {
        server::play_sound("minecraft:block.bell.use", bell.center(), 2.0, 0.8, None);
        let (d, from) = (world::dim_id(bell.dimension), [bell.x, bell.y, bell.z]);
        let near = |pos: [f64; 3]| Some(orders::off(from, pos)).filter(|d| *d <= orders::EARSHOT);
        let flying = self.ships.iter().enumerate().filter(|(_, s)| s.awake() && s.doubt.is_none() && s.dimension == bell.dimension);
        let ship = flying.filter_map(|(i, s)| near(s.motion.pos).map(|d| (i, d))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = ship {
            let name = self.ships[i].name.clone();
            return self.dock(i, By::Bell(bell)).map(|()| format!("§6{name} docks."));
        }
        let mut helms: Vec<(Spot, f64)> =
            self.marks.keys().filter(|s| s.0 == d).filter_map(|s| near([s.1, s.2, s.3].map(|v| v as f64 + 0.5)).map(|d| (*s, d))).collect();
        helms.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (s, _) in helms {
            let at = BlockPos::in_dimension(bell.dimension, s.1, s.2, s.3);
            if server::is_loaded(at) && id(&server::get_block(at)) == blocks::HELM {
                self.launch(None, at)?;
                return Ok(format!("§6{} casts off.", self.ships.last().map_or("", |s| &s.name)));
            }
        }
        Err("No ship is within earshot.".into())
    }

    // ---------- mainsprings and Create's shafts ----------

    /// Asks the Create plugin how fast the parts beside each docked mainspring turn; the
    /// answers come back as messages.
    fn ask_shafts(&self) {
        const ASK: [(Cell, &str); 6] =
            [([0, -1, 0], "up"), ([0, 1, 0], "down"), ([0, 0, -1], "south"), ([0, 0, 1], "north"), ([-1, 0, 0], "east"), ([1, 0, 0], "west")];
        for (&(d, x, y, z), &charge) in &self.charges {
            let at = BlockPos::in_dimension(world::dimension(d), x, y, z);
            if charge >= flight::SPRING_FULL || !server::is_loaded(at) || id(&server::get_block(at)) != blocks::MAINSPRING {
                continue;
            }
            for (c, side) in ASK {
                if server::get_block(world::block_at(at, c)).starts_with("create:") {
                    server::publish("create:speed?", &format!("{d} {} {} {} {side}", x + c[0], y + c[1], z + c[2]));
                }
            }
        }
    }

    fn shaft_turns(&mut self, payload: &str) {
        let w: Vec<&str> = payload.split(' ').collect();
        let [d, x, y, z, side, rpm] = w[..] else { return };
        let (Ok(d), Ok(x), Ok(y), Ok(z), Ok(rpm)) = (d.parse::<i64>(), x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>(), rpm.parse::<f64>()) else { return };
        let o = match side {
            "up" => [0, 1, 0],
            "down" => [0, -1, 0],
            "north" => [0, 0, -1],
            "south" => [0, 0, 1],
            "west" => [-1, 0, 0],
            "east" => [1, 0, 0],
            _ => return,
        };
        let s = (d, x + o[0], y + o[1], z + o[2]);
        if rpm == 0.0 || !rpm.is_finite() {
            return;
        }
        let at = BlockPos::in_dimension(world::dimension(d), s.1, s.2, s.3);
        if let Some(c) = self.charges.get_mut(&s).filter(|_| id(&server::get_block(at)) == blocks::MAINSPRING) {
            // One second of winding: 64 RPM fills a spring in two and a half minutes.
            *c = (*c + rpm.abs().min(256.0) * 1.25).min(flight::SPRING_FULL);
            self.unsaved.insert(s);
        }
    }

    // ---------- people ----------

    /// Tells other plugins how far players fly (`saga:did` with `<uuid> skywright:flew <blocks>`).
    fn log_flights(&mut self) {
        if self.ships.is_empty() {
            return self.flown.clear();
        }
        for p in server::online_players() {
            let Some(ship) = self.aboard(p.id).map(|i| &self.ships[i]).filter(|s| !s.landed) else {
                self.flown.remove(&p.id);
                continue;
            };
            // (Being a guest on a ship that flies her round is no feat.)
            if ship.course.is_none() {
                let under_way = ship.motion.vel[0].hypot(ship.motion.vel[2]) > 0.02;
                advancements::aloft(&p, ship.crew.len(), under_way && !ship.crew.values().any(|c| *c == [0; 3]));
            }
            let (was, far) = self.flown.entry(p.id).or_insert((p.location, 0.0));
            if was.dimension == p.location.dimension {
                *far += was.distance(&p.location);
            }
            *was = p.location;
            if *far >= 20.0 {
                server::publish("saga:did", &format!("{} skywright:flew {}", p.uuid, *far as u32));
                feats::add(&p, "flown", *far as u32, &advancements::FLOWN);
                *far = 0.0;
            }
        }
    }

    fn aboard(&self, player: i32) -> Option<usize> {
        let v = server::vehicle(player)?;
        self.ships.iter().position(|s| s.seats.iter().any(|(_, e)| *e == v))
    }

    /// Loads or fires one of Powderkeg's guns aboard: that plugin does it, told where the gun is now, and answers what
    /// the block holds from now on.
    fn serve_gun(&mut self, p: &Player, i: usize, at: [i32; 3], state: &str) {
        let s = &self.ships[i];
        let Some(n) = s.hull.iter().position(|b| b.at == at) else { return };
        let placing = Placing::of(&s.motion);
        let (dx, _, dz) = Direction::facing(state).unwrap_or(Direction::North).step();
        let crew: Vec<i32> = s.seats.iter().flat_map(|(_, seat)| server::passengers(*seat)).collect();
        let details = serde_json::json!({
            "player": p.id,
            "block": state,
            "at": placing.place(at),
            "front": placing.turn([dx as f64, dz as f64]),
            "crew": crew,
            "data": s.hull[n].data,
        });
        match server::ask("powderkeg", "gun", &details.to_string()) {
            Ok(Some(data)) if !data.is_empty() => {
                self.ships[i].hull[n].data = Some(data);
                self.ships[i].save();
            }
            Ok(_) => {}
            Err(e) => warn!("a gun of {} does not work: {e}", self.ships[i].name),
        }
    }

    fn ask_aboard(&mut self, p: &Player, i: usize) {
        let s = &self.ships[i];
        let form = Form::menu(&s.name, &report(&s.rig, &s.hull)).button("Dock here").button("Rename her").button("Carry on");
        if let Ok(f) = panels::show_form(p, &form) {
            self.forms.insert(f, Asked::Aboard(s.id));
        }
    }

    fn try_dock(&mut self, p: &Player, i: usize) {
        match self.dock(i, By::Player(&p.uuid)) {
            Ok(()) => {
                advancements::give(p, "docked");
                p.send_message("§6Docked. §7Use the helm to cast off again.");
            }
            Err(e) => p.send_message(&format!("§c{e}")),
        }
    }
}

/// Who has a ship put down or taken up, for whose land it is.
enum By<'a> {
    Player(&'a str),
    Bell(BlockPos),
}

impl By<'_> {
    fn may(&self, at: BlockPos) -> bool {
        match self {
            By::Player(uuid) => claims::player(uuid, at),
            By::Bell(bell) => claims::machine(*bell, at),
        }
    }
}

fn tell_order(p: &Player, order: &str) {
    let what = match order {
        "slow" => "Slow ahead",
        "half" => "Half ahead",
        "full" => "Full ahead",
        "astern" => "Full astern",
        _ => "Stop engines",
    };
    server::play_sound("minecraft:block.note_block.bell", p.location, 0.6, 1.4, None);
    p.send_action_bar(&format!("§7Telegraph: §f{what}"));
}

/// The charge a weatherglass gets from the answer to its form.
fn height_of(answer: &[FormValue]) -> Option<f64> {
    match answer {
        [FormValue::Toggle(on), FormValue::Number(h)] if h.is_finite() => Some(orders::charge(on.then_some(h.round() as f64))),
        _ => None,
    }
}

fn tell_height(p: &Player, held: f64) {
    p.send_action_bar(&match orders::height(held) {
        Some(h) => format!("§7Weatherglass: holding §f{h:.0}"),
        None => "§7Weatherglass: holding no height".to_string(),
    });
}

fn in_world(p: &BlockPos) -> bool {
    let (low, high) = dims::heights(p.dimension, (-64, 319));
    (low..=high).contains(&p.y)
}

impl Plugin for Skywright {
    fn content() -> Content {
        feats::content(content::content(), "skywright", "minecraft:block/white_wool", &advancements::all())
    }

    fn enable() -> Result<Self, String> {
        worlds::storage(&["crew:"]);
        worlds::tables(&["ships", "ship_blocks", "charges", "marks", "courses"])?;
        store::init()?;
        let mut me = Skywright { charges: store::charges()?, marks: store::marks()?, ..Skywright::default() };
        for s in store::ships()? {
            if s.hull.is_empty() {
                continue;
            }
            let mut ship = Ship::new(s.id, s.name, s.dimension, s.motion, s.hull);
            ship.course = s.course;
            if s.docked.is_some() || !s.berths.is_empty() {
                ship.doubt = Some(Doubt { docked: s.docked });
                ship.berths = s.berths;
            }
            me.ships.push(ship);
        }
        permission::declare(FLY, "Cast off, steer and dock ships", 0)?;
        permission::declare(GIVE, "Get Skywright's parts with /ship give", 2)?;
        Command::new("ship")
            .description("Skywright: dock the ship you are on, or see how she is doing")
            .usage("/ship [info|dock|name <name>|list|give]")
            .register()?;
        // Of all the changes of blocks only these parts' matter.
        // (Asked about before they happen, which is rare enough: the world does not change them by itself.)
        server::publish(winds::ASK, "");
        server::hear_changes(&[ChangeRule::before(store::KEPT).with_turns(), ChangeRule::after(store::KEPT).with_turns()])?;
        server::follow_blocks(&store::KEPT, false)?;
        // Clicks on them, or with them in the hand (see `listen_for_places`).
        server::hear_on("on_interact", &store::KEPT)?;
        server::hear_with("on_interact", &store::KEPT)?;
        server::hear_on("on_block_break", &store::KEPT)?;
        server::hear("on_block_place", false)?;
        server::schedule(1, 1);
        server::publish("testbench:test", LOOK);
        info!("Skywright is ready: {} ships in the air", me.ships.len());
        Ok(me)
    }

    fn disable(&mut self) {
        for p in server::online_players() {
            self.remember(&p);
        }
        self.forget_berths(true);
        for s in &mut self.ships {
            s.lift(usize::MAX);
            if s.awake() {
                s.save();
                s.hide();
            } else if s.course.is_some() && s.doubt.is_none() {
                s.save();
                store::set_course(s.id, s.course.as_ref());
            }
        }
        for s in self.unsaved.drain() {
            store::set_charge(s, self.charges.get(&s).copied().unwrap_or(0.0));
        }
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick += 1;
        self.listen_for_places(false);
        if self.tick % 20 == 1 {
            self.settle_doubts();
            self.forget_berths(false);
            self.wake_and_rest();
            self.ask_shafts();
        }
        if self.tick % 20 == 11 {
            self.log_flights();
        }
        if self.tick % 10 == 0 {
            self.keep_watch();
        }
        self.afoot.clear();
        if self.ships.iter().any(Ship::awake) {
            let ships = &self.ships;
            // (With some room to spare, since the clients show her where she was a few ticks ago.)
            let near = |l: &Location| {
                let far = |s: &Ship| (0..3).map(|a| ([l.x, l.y, l.z][a] - s.motion.pos[a]).abs()).fold(0.0, f64::max);
                ships.iter().any(|s| s.awake() && s.dimension == l.dimension && far(s) <= (hull::REACH + deck::NEAR) as f64 + 16.0)
            };
            self.afoot = server::online_players().into_iter().filter(|p| p.game_mode != GameMode::Spectator && near(&p.location) && server::vehicle(p.id).is_none()).collect();
        }
        for i in 0..self.ships.len() {
            // Not all in one tick, and not in the one with the work above.
            if (self.tick + self.ships[i].id as u64 * 7) % 20 == 5 {
                self.refresh_air(i);
            }
            if !self.ships[i].lifting.is_empty() {
                if self.ships[i].awake() {
                    self.ships[i].lift(LIFTED_AT_ONCE);
                } else {
                    self.ships[i].show();
                }
            } else if self.ships[i].awake() {
                self.fly(i);
            } else {
                self.ships[i].keep_to_course();
            }
        }
        self.listen_for_breaks();
        if self.tick % 200 == 0 {
            for s in self.unsaved.drain() {
                store::set_charge(s, self.charges.get(&s).copied().unwrap_or(0.0));
            }
        }
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        match topic.as_str() {
            "create:speed" => self.shaft_turns(&payload),
            winds::TOPIC if from == "tempest" => {
                if let Err(e) = self.winds.hear(&payload, self.tick) {
                    warn!("{topic}: {e}");
                }
            }
            "testbench:tests?" => server::publish("testbench:test", LOOK),
            "skywright:cast_off" => match course::order(&payload) {
                Some(o) => {
                    if let Err(e) = self.cast_off(o) {
                        warn!("{from} has a ship that cannot cast off: {e}");
                    }
                }
                None => warn!("{from} sent skywright:cast_off with something else than a ship"),
            },
            _ => {}
        }
        Outcome::Allow
    }

    fn on_block_place(&mut self, player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        // A bell flies ships for whoever wires it up.
        if id(&block) == blocks::BELL && !player.has_permission(FLY) {
            player.send_message("§cYou may not fly ships here (that takes the permission skywright.fly).");
            return Outcome::Cancel;
        }
        if store::is_marked(&block) {
            self.mark(store::spot(&pos), "");
        }
        if store::holds_charge(&block) {
            let s = store::spot(&pos);
            self.charges.insert(s, 0.0);
            self.unsaved.insert(s);
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, _player: Player, pos: BlockPos, block: String) -> Outcome {
        if self.ships.iter().any(|s| s.lifting.contains(&pos)) {
            return Outcome::Cancel;
        }
        if store::holds_charge(&block) {
            let s = store::spot(&pos);
            self.charges.remove(&s);
            self.unsaved.remove(&s);
            store::drop_charge(s);
        }
        if store::is_marked(&block) {
            self.unmark(store::spot(&pos));
        }
        Outcome::Allow
    }

    fn on_redstone(&mut self, pos: BlockPos, block: String, power: u8, was: u8) -> Outcome {
        if !matches!(id(&block), blocks::BELL | blocks::TELEGRAPH) {
            return Outcome::Unhandled;
        }
        self.hear(pos, &block, power, was);
        Outcome::Allow
    }

    fn on_block_change(&mut self, pos: BlockPos, old: String, new: String, _cause: BlockCause) -> Outcome {
        let s = store::spot(&pos);
        if store::is_marked(&new) && !self.marks.contains_key(&s) {
            self.mark(s, "");
        } else if store::is_marked(&old) && id(&old) != id(&new) {
            self.unmark(s);
        }
        if store::holds_charge(&old) && id(&old) != id(&new) && self.charges.remove(&s).is_some() {
            self.unsaved.remove(&s);
            store::drop_charge(s);
        }
        if store::holds_charge(&new) && !self.charges.contains_key(&s) {
            self.charges.insert(s, 0.0);
            self.unsaved.insert(s);
        }
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        for b in blocks {
            match b.news {
                BlockNews::Here | BlockNews::Turned => self.parts.insert(store::spot(&b.pos)),
                BlockNews::Gone | BlockNews::Away => self.parts.remove(&store::spot(&b.pos)),
            };
        }
        Outcome::Allow
    }

    /// Fuel stays with its block, which a piston would push away from it.
    fn on_piston(&mut self, _pos: BlockPos, _direction: Direction, _extending: bool, moved: Vec<BlockPos>) -> Outcome {
        if moved.iter().any(|b| self.charges.contains_key(&store::spot(b))) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if item.is_some_and(|i| store::KEPT.contains(&i.id.as_str())) {
            self.listen_for_places(true);
        }
        let Some(pos) = block else { return Outcome::Allow };
        // Sneaking builds onto a part instead of using it.
        if hand != Hand::MainHand || player.sneaking {
            return Outcome::Allow;
        }
        // (Most clicks are on blocks of others: those need no look at the world.)
        let s = store::spot(&pos);
        if !self.parts.contains(&s) && !self.marks.contains_key(&s) && !self.charges.contains_key(&s) {
            return Outcome::Allow;
        }
        let state = server::get_block(pos);
        match id(&state) {
            blocks::HELM => {
                if self.first_use(player.id) {
                    // Helms from before there were bells are noted when they are used.
                    if !self.marks.contains_key(&store::spot(&pos)) {
                        self.mark(store::spot(&pos), "");
                    }
                    self.ask_launch(&player, pos);
                }
                Outcome::Cancel
            }
            blocks::TELEGRAPH => {
                if self.first_use(player.id) {
                    let order = orders::next_order(orders::order(&state));
                    match server::set_block_property(pos, "order", order) {
                        Ok(()) => tell_order(&player, order),
                        Err(e) => warn!("a telegraph does not take its order: {e}"),
                    }
                }
                Outcome::Cancel
            }
            blocks::WEATHERGLASS => {
                if self.first_use(player.id) {
                    let held = self.charges.get(&store::spot(&pos)).copied().unwrap_or(0.0);
                    self.ask_height(&player, held, pos.y as f64, Asked::Height(pos));
                }
                Outcome::Cancel
            }
            blocks::BELL => {
                if self.first_use(player.id) {
                    if player.has_permission(FLY) {
                        match self.ring(pos) {
                            Ok(said) => {
                                advancements::give(&player, "bell");
                                player.send_message(&said);
                            }
                            Err(e) => player.send_message(&format!("§c{e}")),
                        }
                    } else {
                        player.send_message("§cYou may not fly ships here (that takes the permission skywright.fly).");
                    }
                }
                Outcome::Cancel
            }
            _ if store::holds_charge(&state) => {
                if self.first_use(player.id) {
                    let s = store::spot(&pos);
                    let have = self.charges.get(&s).copied().unwrap_or(0.0);
                    if let Some(now) = Self::stoke(&player, &state, have) {
                        self.charges.insert(s, now);
                        store::set_charge(s, now);
                    }
                }
                Outcome::Cancel
            }
            _ => Outcome::Allow,
        }
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        let hit = self.ships.iter().enumerate().find_map(|(i, s)| s.shown.iter().find(|e| e.entity == entity.id).map(|e| (i, e.at)));
        let Some((i, at)) = hit else { return Outcome::Allow };
        if hand != Hand::MainHand || !self.first_use(player.id) {
            return Outcome::Cancel;
        }
        let on = self.aboard(player.id);
        let state = self.ships[i].state(at).to_string();
        if matches!(id(&state), blocks::TELEGRAPH | blocks::WEATHERGLASS) {
            if on != Some(i) {
                player.send_action_bar("§7Only her crew can set that.");
            } else if id(&state) == blocks::TELEGRAPH {
                let order = orders::next_order(orders::order(&state));
                self.give_order(i, at, order);
                tell_order(&player, order);
            } else {
                let s = &self.ships[i];
                let held = s.hull.iter().find(|b| b.at == at).map_or(0.0, |b| b.charge);
                let (here, ship) = (s.motion.pos[1], s.id);
                self.ask_height(&player, held, here, Asked::HeightAboard(ship, at));
            }
            return Outcome::Cancel;
        }
        if store::holds_charge(&state) {
            let Some(b) = self.ships[i].hull.iter_mut().find(|b| b.at == at) else { return Outcome::Cancel };
            if let Some(now) = Self::stoke(&player, &state, b.charge) {
                b.charge = now;
                self.ships[i].save();
            }
            return Outcome::Cancel;
        }
        if blocks::is_gun(&state) {
            if on == Some(i) {
                self.serve_gun(&player, i, at, &state);
            } else {
                player.send_action_bar("§7Only her crew can work her guns.");
            }
            return Outcome::Cancel;
        }
        if id(&state) == blocks::HELM && self.ships[i].crew.get(&player.id) == Some(&at) && on == Some(i) {
            self.ask_aboard(&player, i);
            return Outcome::Cancel;
        }
        if id(&state) == blocks::HELM && !player.has_permission(FLY) {
            player.send_message("§cYou may not fly ships here (that takes the permission skywright.fly).");
            return Outcome::Cancel;
        }
        if let Some((_, seat)) = self.ships[i].seats.iter().find(|(c, _)| *c == at) {
            if server::passengers(*seat).is_empty() {
                if let Err(e) = server::mount(player.id, *seat) {
                    warn!("{} could not board: {e}", player.name);
                }
            } else {
                player.send_action_bar("§7Someone sits there already.");
            }
        }
        Outcome::Cancel
    }

    /// The swap-hands key at the helm opens the ship's menu.
    fn on_swap_hands(&mut self, player: Player) -> Outcome {
        match self.aboard(player.id) {
            Some(i) if self.ships[i].crew.get(&player.id) == Some(&[0; 3]) => {
                self.ask_aboard(&player, i);
                Outcome::Cancel
            }
            _ => Outcome::Allow,
        }
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        let Some((form, response)) = panels::filled(&player, form, response) else { return Outcome::Allow };
        let Some(asked) = self.forms.remove(&form) else { return Outcome::Allow };
        // Only whoever is at the helm gives orders; they may have let go of it meanwhile.
        let steers = |me: &Self, ship: i64| {
            let i = me.ships.iter().position(|s| s.id == ship)?;
            (me.aboard(player.id) == Some(i) && me.ships[i].crew.get(&player.id) == Some(&[0; 3])).then_some(i)
        };
        match (asked, response) {
            (Asked::Launch(helm), FormResponse::Button(0)) => {
                let c = helm.center();
                if player.location.dimension != helm.dimension || player.location.distance(&c) > 10.0 {
                    player.send_message("§cYou are too far from the helm.");
                } else if let Err(e) = self.launch(Some(&player), helm) {
                    player.send_message(&format!("§c{e}"));
                }
            }
            (Asked::Aboard(ship), FormResponse::Button(0)) => {
                if let Some(i) = steers(self, ship) {
                    self.try_dock(&player, i);
                }
            }
            (Asked::Aboard(ship), FormResponse::Button(1)) => {
                if let Some(i) = steers(self, ship) {
                    let f = Form::input("Name the ship").text("Name", "The Slow Heron", &self.ships[i].name).submit("Paint it on");
                    if let Ok(f) = panels::show_form(&player, &f) {
                        self.forms.insert(f, Asked::Rename(ship));
                    }
                }
            }
            (Asked::Rename(ship), FormResponse::Values(v)) => {
                if let (Some(i), Some(FormValue::Text(name))) = (steers(self, ship), v.into_iter().next()) {
                    self.rename(i, &name);
                }
            }
            (Asked::Height(pos), FormResponse::Values(v)) => {
                let near = player.location.dimension == pos.dimension && player.location.distance(&pos.center()) <= 10.0;
                if let Some(held) = height_of(&v).filter(|_| near && id(&server::get_block(pos)) == blocks::WEATHERGLASS) {
                    let s = store::spot(&pos);
                    self.charges.insert(s, held);
                    store::set_charge(s, held);
                    tell_height(&player, held);
                }
            }
            (Asked::HeightAboard(ship, at), FormResponse::Values(v)) => {
                let on = self.aboard(player.id).filter(|i| self.ships[*i].id == ship);
                if let (Some(i), Some(held)) = (on, height_of(&v)) {
                    if let Some(b) = self.ships[i].hull.iter_mut().find(|b| b.at == at) {
                        b.charge = held;
                        self.ships[i].save();
                        tell_height(&player, held);
                    }
                }
            }
            _ => {}
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let list = |me: &Self| {
            for s in &me.ships {
                let p = s.motion.pos;
                server::reply(&format!(
                    "§e{}§7: {} blocks at {:.0} {:.0} {:.0}, heading {:.0}{}",
                    s.name,
                    s.hull.len(),
                    p[0],
                    p[1],
                    p[2],
                    s.motion.yaw,
                    if s.awake() { "" } else { " (nobody near)" }
                ));
            }
            server::reply(&format!("§7{} ships in the air", me.ships.len()));
        };
        let CommandSender::Player(p) = sender else {
            if args.len() > 1 && args[0] == "scrap" {
                let said = self.scrapped(&args[1..].join(" "));
                server::reply(&said);
                return Outcome::Allow;
            }
            list(self);
            return Outcome::Allow;
        };
        let on = self.aboard(p.id);
        let steering = on.filter(|i| self.ships[*i].crew.get(&p.id) == Some(&[0; 3]));
        match args.first().map(String::as_str) {
            None | Some("info") => match on {
                Some(i) => {
                    let s = &self.ships[i];
                    server::reply(&format!("§e{}\n§r{}", s.name, report(&s.rig, &s.hull)));
                }
                None => server::reply("§7You are not on a ship. Build one onto a helm and use it."),
            },
            Some("dock") => match steering {
                Some(i) => self.try_dock(&p, i),
                None => server::reply("§cOnly whoever is at the helm can dock a ship."),
            },
            Some("name") if args.len() > 1 => match steering {
                Some(i) => self.rename(i, &args[1..].join(" ")),
                None => server::reply("§cOnly whoever is at the helm can name a ship."),
            },
            Some("list") if p.op_level >= 2 => list(self),
            Some("scrap") if p.op_level >= 2 && args.len() > 1 => {
                let said = self.scrapped(&args[1..].join(" "));
                server::reply(&said);
            }
            // `/ship ready <x> <y> <z> <name>`, where `~2` counts from the block the player is in.
            Some("ready") if p.op_level >= 2 && args.len() > 4 => {
                let l = &p.location;
                let at: Vec<i32> = args[1..4]
                    .iter()
                    .zip([l.x, l.y, l.z])
                    .filter_map(|(w, from)| match w.strip_prefix('~') {
                        Some(n) => Some(from.floor() as i32 + if n.is_empty() { 0 } else { n.parse::<i32>().ok()? }),
                        None => w.parse().ok(),
                    })
                    .collect();
                let &[x, y, z] = &at[..] else { return Outcome::Cancel };
                match self.ready(BlockPos::in_dimension(l.dimension, x, y, z), &args[4..].join(" ")) {
                    Ok(how) => server::reply(&how),
                    Err(e) => server::reply(&format!("§c{e}")),
                }
            }
            Some("give") => {
                if !p.has_permission(GIVE) {
                    server::reply("§cYou may not hand out parts (that takes the permission skywright.give).");
                    return Outcome::Allow;
                }
                let kit = [
                    ("helm", 1),
                    ("bench", 2),
                    ("ember_box", 2),
                    ("clatter_engine", 1),
                    ("airscrew", 4),
                    ("road_wheel", 8),
                    ("mainspring", 1),
                    ("fin", 4),
                    ("buoystone", 8),
                    ("chock", 8),
                    ("telegraph", 1),
                    ("weatherglass", 1),
                    ("sailcloth", 64),
                    ("sailcloth", 64),
                    ("sailcloth", 64),
                ];
                for (item, n) in kit {
                    let _ = p.give(&format!("skywright:{item}"), n);
                }
                let _ = p.give("minecraft:coal", 32);
                server::reply("§6Everything for a first ship. §7Put the helm on a deck, an ember box under an envelope of sailcloth, and use the helm.");
            }
            Some(_) => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let last = args.last().map(String::as_str).unwrap_or("");
        (args.len() <= 1).then(|| ["info", "dock", "name", "list", "give"].iter().filter(|o| o.starts_with(last)).map(|o| o.to_string()).collect())
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        weigh(player.id);
        self.reseat(&player, None);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.remember(&player);
        self.last_use.remove(&player.id);
        self.flown.remove(&player.id);
        Outcome::Allow
    }
}

impl Skywright {
    fn rename(&mut self, i: usize, name: &str) {
        let name: String = name.chars().filter(|c| *c != '§' && !c.is_control()).take(32).collect();
        if !name.trim().is_empty() {
            self.ships[i].name = name.trim().to_string();
            self.ships[i].save();
        }
    }
}
