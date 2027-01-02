//! The plugin itself: it keeps track of every kinetic part in the world, works out their
//! speeds with `kinetics`, and runs the machines each tick.

use crate::blocks::{self, Style};
use crate::content;
use crate::kinetics::{self, Axis, Dir, Kind, Node, Orient, Part, Pos, convert_to_direction};
use crate::machines;
use crate::state::{self, Key, KeyMap, State};
use crate::world;
use flint_plugin::prelude::*;
use flint_plugin::{info, warn};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const WRENCH: &str = "create:wrench";
pub const GOGGLES: &str = "create:goggles";
const GIVE_PERMISSION: &str = "create.give";

pub struct Entry {
    pub part: Part,
    pub st: State,
}

/// Ticks in which a click again on the same block with the same item is the same click
/// (counted from the last one, so a button held down counts once).
const CLICK_REPEAT: u64 = 8;

type KnownRecipe = (crate::processing::Basin, crate::processing::HeatLevel, Option<&'static crate::recipes::Basin>);

/// A panel a player has open.
pub enum Open {
    Stock { ticker: Key, shown: Vec<ItemStack>, amount: usize },
    Attributes(crate::attrfilter::Screen),
}

#[derive(Default)]
pub struct Create {
    pub parts: crate::parts::Parts,
    /// The speed each part turns at (0 when overstressed).
    pub speed: crate::parts::Speeds,
    /// The speed it would turn at, overstressed or not.
    pub theory: KeyMap<f32>,
    /// Each turning part's network: SU capacity, SU used.
    pub stress: KeyMap<(f32, f32)>,
    /// Parts whose network must be worked out again.
    pub dirty: HashSet<Key>,
    pub tick: u64,
    pub rng: u64,
    /// The fan's work on item entities: entity id -> (what, ticks left).
    pub fan_items: HashMap<i32, (crate::recipes::FanKind, i32)>,
    /// The places between crushing wheels, and the versions of parts and speeds they go with.
    pub crusher_pairs: (Option<(u64, u64)>, Rc<KeyMap<(Dir, f32)>>),
    /// Where hoppers stand in the land in play, as Flint tells (`on_followed_blocks`).
    pub hoppers: HashSet<Key, state::QuickHash>,
    /// The last tick each player used something, so one click counts once.
    last_use: HashMap<i32, u64>,
    pub cannon_ready: HashMap<i32, u64>,
    pub mirroring: bool,
    pub quills: HashMap<i32, (Option<Key>, Option<Key>)>,
    pub quill_forms: HashMap<u32, ()>,
    pub table_forms: HashMap<u32, Vec<String>>,
    pub cannons: KeyMap<crate::schematic::Cannon>,
    pub toolboxes: std::collections::HashSet<Key>,
    /// Large water wheels waiting to put down their structure, and each structure block's
    /// wheel.
    pub wheels_pending: std::collections::HashSet<Key>,
    pub wheel_structs: KeyMap<Key>,
    pub small: crate::gadgets::Gadgets,
    pub packagers: KeyMap<crate::packages::Packager>,
    pub linked: KeyMap<crate::logistics::Linked>,
    pub conveyors: KeyMap<crate::chainconv::Conveyor>,
    pub rides: Vec<crate::chainconv::Ride>,
    pub frogports: KeyMap<crate::chainconv::Frogport>,
    pub chain_first: HashMap<i32, Key>,
    pub interfaces: KeyMap<bool>,
    pub cargo: HashMap<i32, Vec<u32>>,
    pub gauges: KeyMap<crate::logistics::Gauge>,
    pub shops: KeyMap<crate::shops::Shop>,
    pub coppers: std::collections::HashSet<Key>,
    pub heavy: Vec<i32>,
    /// Displays near players that are no packages on chains (`chainconv.rs`).
    pub not_boxes: HashSet<i32>,
    /// What each basin last held when a machine asked for its recipe, how hot it was, and the
    /// answer (`processing::find`).
    pub basin_recipes: std::cell::RefCell<HashMap<(Key, crate::processing::Mode), KnownRecipe>>,
    pub diodes: KeyMap<crate::diodes::Diode>,
    pub diodes_check: Vec<Key>,
    pub lamps: KeyMap<bool>,
    pub lamp_input: std::collections::HashSet<Key>,
    pub panels: panels::Panels,
    /// The panel each player has open.
    pub screens: HashMap<i32, Open>,
    pub toolbox_menus: HashMap<u32, Key>,
    pub clipboard_forms: HashMap<u32, ()>,
    pub blueprint_forms: HashMap<u32, i32>,
    pub reach: HashMap<i32, u8>,
    pub filter_menus: HashMap<u32, (i32, u8)>,
    pub remotes: HashMap<i32, crate::controller::Remote>,
    pub backtanks: KeyMap<crate::diving::Tank>,
    pub wand_forms: HashMap<u32, ()>,
    pub shots: HashMap<i32, crate::cannon::Shot>,
    /// Creative motor forms waiting for an answer: form id -> motor.
    motor_forms: HashMap<u32, Key>,
    /// What basins hold, blaze burners' fuel, and the blocks between crushing wheels.
    pub basins: KeyMap<crate::processing::Basin>,
    pub burners: KeyMap<crate::processing::Burner>,
    pub crushers: KeyMap<crate::processing::Crusher>,
    /// What deployers hold, and what is on depots.
    pub deployers: KeyMap<crate::deployer::Deployer>,
    pub depots: KeyMap<crate::deployer::Depot>,
    pub chutes: KeyMap<crate::chute::Chute>,
    pub funnels: KeyMap<crate::funnel::Funnel>,
    pub ejectors: KeyMap<crate::ejector::Ejector>,
    pub flights: Vec<crate::ejector::Flight>,
    ejector_forms: HashMap<u32, Key>,
    /// The block each player picked as the next ejector's target (sneak-click with one).
    pub ejector_aim: HashMap<i32, Key>,
    pub granted: crate::advancements::Granted,
    /// Belts by their first segment, each segment's belt, and the shaft a player picked
    /// first with the belt item.
    pub belts: KeyMap<crate::belt::Belt>,
    pub belt_of: KeyMap<Key>,
    pub belt_first: HashMap<i32, Key>,
    /// Item vaults by their lowest corner, and each vault block's vault.
    pub vaults: KeyMap<crate::vault::Vault>,
    pub vault_of: KeyMap<Key>,
    /// Mechanical arms, the points each player picked with the arm item (take, and what
    /// the point is), belt segments arms hold items on, arm forms, and composters ripening.
    pub arms: KeyMap<crate::arm::Arm>,
    pub arm_select: HashMap<i32, Vec<(Key, (bool, crate::arm::Point))>>,
    pub arm_locks: HashSet<Key>,
    arm_forms: HashMap<u32, Key>,
    pub ripening: Vec<(Key, u64)>,
    /// Brass tunnels, and their mode forms.
    pub tunnels: KeyMap<crate::tunnel::Tunnel>,
    tunnel_forms: HashMap<u32, Key>,
    /// Fluids: pipes, tanks by their lowest corner and each tank block's tank, spouts,
    /// item drains (whose items sit in `depots`), and what open pipe ends are moving.
    pub pipes: KeyMap<crate::fluids::Pipe>,
    pub valves: KeyMap<crate::fluids::Valve>,
    pub hoses: KeyMap<crate::fluids::Hose>,
    /// Steam engines, and the tanks they make boilers of (by the tank's lowest corner).
    pub engines: HashSet<Key>,
    pub boilers: KeyMap<crate::steam::Boiler>,
    /// Sequenced gearshifts' programs, and their forms waiting for an answer.
    pub sequencers: KeyMap<crate::sequencer::Sequencer>,
    pub crafters: KeyMap<crate::crafter::Crafter>,
    pub gadgets: KeyMap<crate::redstone::Thing>,
    pub whistles: KeyMap<crate::whistle::Whistle>,
    pub nixies: KeyMap<crate::nixie::Tube>,
    pub seats: KeyMap<crate::seat::Seat>,
    pub elevators: KeyMap<crate::elevator::Elevator>,
    /// (And the floor it was called to.)
    pub elevator_orphans: Vec<(Key, String, Option<i32>)>,
    pub columns: HashMap<crate::elevator::Column, Key>,
    pub contacts: std::collections::HashSet<Key>,
    pub contacts_dirty: std::collections::HashSet<Key>,
    pub pulses: KeyMap<u64>,
    pub assemblers: KeyMap<crate::cart::Assembler>,
    pub mounts: HashMap<i32, crate::cart::Mount>,
    pub links: KeyMap<crate::display::Link>,
    pub link_choice: HashMap<i32, Key>,
    pub link_forms: HashMap<u32, Key>,
    pub board_text: KeyMap<Vec<String>>,
    pub board_shown: KeyMap<Vec<i32>>,
    pub boards_dirty: std::collections::HashSet<Key>,
    pub stations: KeyMap<crate::train::Station>,
    pub station_forms: HashMap<u32, Key>,
    pub schedule_forms: HashSet<u32>,
    pub trains: HashMap<i32, crate::train::Train>,
    /// Further carriages' structures, and the train (its first carriage) they belong to.
    pub train_cars: HashMap<i32, i32>,
    pub signals: std::collections::HashSet<Key>,
    pub track_observers: std::collections::HashSet<Key>,
    /// Contraptions: mechanical pistons, structures left moving at a restart, super glue,
    /// the first corner each player glued, chassis and their range forms.
    pub pistons: KeyMap<crate::piston::Piston>,
    pub piston_orphans: Vec<crate::piston::Orphan>,
    pub glue: Vec<crate::contraption::Glue>,
    pub glue_first: HashMap<i32, Key>,
    /// The block each player last used glue on, and when: Bedrock sends a click again
    /// while the button is held, which must not count as the other corner.
    pub glue_last: HashMap<i32, (Key, u64)>,
    /// The block each player's last click that Create answered was on, with what item and
    /// when (see `on_interact`).
    pub click_last: HashMap<i32, (Key, String, u64)>,
    /// Where a player's run of track starts (sneak-using track).
    pub track_start: HashMap<i32, Key>,
    pub chassis: KeyMap<crate::contraption::Chassis>,
    pub chassis_forms: HashMap<u32, Key>,
    /// Chassis and glue riding on moving structures, by the structure's uuid.
    pub carried: HashMap<String, crate::carried::Carried>,
    /// The same of structures put down a short while ago, and what to look at after a crash.
    pub landed: Vec<crate::carried::Landed>,
    pub unsure: Vec<(String, crate::carried::Carried)>,
    /// After a crash: where machines were put down that the world may not have there.
    pub ghosts: Vec<Vec<(Key, String)>>,
    /// The rows of carts, trains and couplings as they are saved, those that wait for their entities, and until
    /// when to look for these (rides.rs).
    pub rolling: HashMap<String, String>,
    pub ride_orphans: Vec<crate::rides::Waiting>,
    pub ride_until: u64,
    /// The server was killed last time; until when to look for structures nobody knows of.
    pub killed: bool,
    pub look_until: u64,
    /// Structures nobody knows of, and since when they are here.
    pub strays: HashMap<i32, u64>,
    pub bearings: KeyMap<crate::bearing::Bearing>,
    /// The wind of the plugin Tempest, if it is there.
    pub winds: winds::Winds,
    pub bearing_orphans: Vec<(Key, String, u32)>,
    pub pulleys: KeyMap<crate::pulley::Pulley>,
    pub pulley_orphans: Vec<crate::pulley::Orphan>,
    pub carriages: KeyMap<crate::gantry::Carriage>,
    pub gantry_runs: Vec<crate::gantry::Run>,
    switch_forms: HashMap<u32, Key>,
    seq_forms: HashMap<u32, Key>,
    pub tanks: KeyMap<crate::fluids::Tank>,
    pub tank_of: KeyMap<Key>,
    pub spouts: KeyMap<crate::fluids::Small>,
    pub drains: KeyMap<crate::fluids::Small>,
    pub open_ends: HashMap<(Key, crate::kinetics::Dir), crate::fluids::OpenEnd>,
}

impl Create {
    pub fn random(&mut self) -> f32 {
        // xorshift64*: good enough for by-product chances.
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }

    /// The speed a source makes by itself right now.
    pub fn generated(e: &Entry) -> f32 {
        match (e.part.kind, e.part.orient) {
            // `HandCrankBlockEntity.getGeneratedSpeed`: 32 RPM while in use.
            (Kind::HandCrank | Kind::ValveHandle(_), Orient::Facing(f)) if e.st.in_use > 0 => {
                convert_to_direction(if e.st.backwards { -32.0 } else { 32.0 }, f)
            }
            (Kind::CreativeMotor, Orient::Facing(f)) => convert_to_direction(e.st.motor_speed as f32, f),
            // `WindmillBearingBlockEntity.getGeneratedSpeed`, set from its sails.
            (Kind::Windmill, Orient::Facing(f)) => convert_to_direction(e.st.motor_speed as f32, f),
            // `WaterWheelBlockEntity.getGeneratedSpeed`: 8 RPM for a small wheel.
            (Kind::WaterWheel, _) => e.st.flow.clamp(-1, 1) as f32 * 8.0,
            // A large one: 4 RPM.
            (Kind::LargeWaterWheel, _) => e.st.flow.clamp(-1, 1) as f32 * 4.0,
            // `PoweredShaftBlockEntity.getGeneratedSpeed`: 16 RPM times its engine's level.
            (Kind::PoweredShaft, _) if e.st.engine > 0.0 => e.st.engine_dir as f32 * 16.0 * crate::steam::speed_modifier(e.st.engine),
            _ => 0.0,
        }
    }

    /// The stress capacity a source adds per RPM: its kind's, or for a shaft a steam engine
    /// drives, the engine's 1024 SU shared by its efficiency over its speed
    /// (`PoweredShaftBlockEntity.calculateAddedStressCapacity`).
    pub fn capacity(e: &Entry) -> f32 {
        if e.part.kind == Kind::PoweredShaft {
            return e.st.engine * crate::steam::ENGINE_CAPACITY / crate::steam::speed_modifier(e.st.engine);
        }
        e.part.capacity()
    }

    pub fn speed_at(&self, k: &Key) -> f32 {
        self.speed.get(k).copied().unwrap_or(0.0)
    }

    pub fn add_part(&mut self, k: Key, part: Part, mut st: State) {
        if matches!(part.kind, Kind::Clutch | Kind::Gearshift | Kind::ChainGearshift) {
            // Later changes come as `on_redstone`.
            st.powered = world::powered(&k);
            st.signal = server::redstone_power(state::block_pos(&k));
        }
        if part.is_chain() && st.chain.is_none() {
            self.join_chain(k, part, &mut st);
        }
        if let (Kind::GantryCarriage, Orient::Facing(f)) = (part.kind, part.orient) {
            st.closed = crate::gantry::carriage_closed(self, k, f);
        }
        state::save(&k, part, &st);
        self.parts.insert(k, Entry { part, st });
        self.dirty.insert(k);
        if part.kind == Kind::GantryShaft {
            crate::gantry::power_line(self, k);
            crate::gantry::refit_carriages(self, k);
        }
        if part.kind == Kind::Ejector {
            crate::ejector::added(self, k);
        }
        if part.kind == Kind::Arm {
            crate::arm::added(self, k);
        }
        if part.kind == Kind::LargeWaterWheel {
            crate::wheels::added(self, k);
        }
    }

    /// Forgets a part that is gone from the world; its machine's items drop.
    /// `ChainDriveBlock.updateShape`: a chain drive put down joins the chain beside it, and
    /// lone drives beside it join its chain.
    fn join_chain(&mut self, k: Key, part: Part, st: &mut State) {
        let at = |p: Pos| self.parts.get(&(k.0, p)).map(|n| (n.part, n.st.chain));
        st.chain = crate::kinetics::chain_axis(k.1, part, at);
        let Some(axis) = st.chain else { return };
        for d in Dir::ALL.into_iter().filter(|d| d.axis() == axis) {
            let q = (k.0, k.1.offset(d));
            if let Some(n) = self.parts.get_mut(&q) {
                if n.part.is_chain() && n.st.chain.is_none() && n.part.rotation_axis() != axis {
                    n.st.chain = Some(axis);
                    state::save(&q, n.part, &n.st);
                    self.dirty.insert(q);
                }
            }
        }
    }

    /// A chain drive taken away: drives left with no chain neighbour fall off the chain.
    fn leave_chain(&mut self, k: Key, axis: Axis) {
        for d in Dir::ALL.into_iter().filter(|d| d.axis() == axis) {
            let q = (k.0, k.1.offset(d));
            let Some(n) = self.parts.get(&q) else { continue };
            if !n.part.is_chain() || n.st.chain != Some(axis) {
                continue;
            }
            let other = (q.0, q.1.offset(d));
            if self.parts.get(&other).is_some_and(|o| o.part.is_chain() && o.st.chain == Some(axis)) {
                continue;
            }
            let n = self.parts.get_mut(&q).unwrap();
            n.st.chain = None;
            state::save(&q, n.part, &n.st);
            self.dirty.insert(q);
        }
    }

    pub fn remove_part(&mut self, k: Key) {
        let Some(e) = self.parts.remove(&k) else { return };
        state::delete(&k);
        if let Some(axis) = e.st.chain {
            self.leave_chain(k, axis);
        }
        if e.part.kind == Kind::Deployer {
            crate::deployer::removed(self, &k);
        }
        if let (Kind::GantryShaft, Orient::Facing(d)) = (e.part.kind, e.part.orient) {
            crate::gantry::refit_carriages(self, k);
            for n in [k.1.offset(d), k.1.offset(d.opposite())] {
                crate::gantry::power_line(self, (k.0, n));
            }
        }
        if e.part.kind == Kind::Ejector {
            crate::ejector::removed(self, &k);
        }
        if e.part.kind == Kind::Arm {
            crate::arm::removed(self, &k);
        }
        if e.part.kind == Kind::LargeWaterWheel {
            crate::wheels::removed(self, k);
        }
        if e.part.is_belt() {
            crate::belt::removed(self, k, matches!(e.part.kind, Kind::BeltPulley | Kind::SideBeltPulley));
        }
        machines::drop_contents(k, &e);
        self.forget(k);
    }

    fn forget(&mut self, k: Key) {
        self.speed.remove(&k);
        self.theory.remove(&k);
        self.stress.remove(&k);
        // Its old network may have split: look again from every side.
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let n = (k.0, k.1.add(dx, dy, dz));
                    if n != k && self.parts.contains_key(&n) {
                        self.dirty.insert(n);
                    }
                }
            }
        }
    }

    /// Breaks a part's block (with drops) and forgets it.
    pub fn break_part(&mut self, k: Key) {
        server::break_block(state::block_pos(&k), true);
        self.remove_part(k);
    }

    /// Every part that hangs together with this one.
    pub fn component(&self, dim: u8, start: crate::kinetics::Pos) -> Vec<crate::kinetics::Pos> {
        kinetics::component(&View { parts: &self.parts, belt_of: &self.belt_of, conveyors: &self.conveyors, dim }, start)
    }

    /// Works out again the networks of the parts marked dirty.
    pub fn solve_dirty(&mut self) {
        let mut done: HashSet<Key> = HashSet::new();
        let mut rounds = 0;
        while let Some(&k) = self.dirty.iter().next() {
            self.dirty.remove(&k);
            rounds += 1;
            if rounds > 4096 {
                warn!("too many kinetic changes in one tick; the rest wait for the next");
                self.dirty.insert(k);
                break;
            }
            if done.contains(&k) {
                continue;
            }
            if !self.parts.contains_key(&k) {
                self.speed.remove(&k);
                continue;
            }
            let dim = k.0;
            let sol = {
                let view = View { parts: &self.parts, belt_of: &self.belt_of, conveyors: &self.conveyors, dim };
                kinetics::solve(&view, k.1)
            };
            if let Some(p) = sol.destroy {
                // Two sources fight, or something spins too fast: Create pops a part.
                let at = state::block_pos(&(dim, p));
                let _ = server::spawn_particle("minecraft:poof", at.center(), 8, Vec3::new(0.3, 0.3, 0.3), 0.02, None);
                self.break_part((dim, p));
                continue;
            }
            for (&p, &theory) in &sol.theoretical {
                let key = (dim, p);
                done.insert(key);
                let speed = sol.speed(p);
                let before = self.speed_at(&key);
                self.speed.insert(key, speed);
                self.theory.insert(key, theory);
                match sol.network(p) {
                    Some(n) => self.stress.insert(key, (n.capacity, n.stress)),
                    None => self.stress.remove(&key),
                };
                if before != speed {
                    if let Some(e) = self.parts.get_mut(&key) {
                        machines::on_speed_changed(key, e, before, speed);
                    }
                }
            }
        }
    }

    /// A block changed, by a player, the world, a command or a contraption: the parts and
    /// machines there follow.
    pub fn changed(&mut self, pos: BlockPos, old: &str, new: &str) {
        let k = state::key(&pos);
        shifting_gears(&k, pos, new);
        if world::id(new) == world::NOZZLE {
            world::nozzle_placed();
        }
        {
            use crate::contraption::{CONTROLS, CONTROLS_OFF};
            let kept = |s: &str| matches!(world::id(s), CONTROLS | CONTROLS_OFF | crate::contraption::ROLLER);
            if kept(old) && world::id(old) != world::id(new) && !(matches!(world::id(old), CONTROLS | CONTROLS_OFF) && matches!(world::id(new), CONTROLS | CONTROLS_OFF)) {
                crate::contraption::set_controls_filter(k, None);
            }
        }
        if self.parts.contains_key(&k) {
            match blocks::parse(new) {
                Some(p) if p == self.parts[&k].part => {}
                _ => self.remove_part(k),
            }
        }
        if !self.parts.contains_key(&k) {
            if let Some(p) = blocks::parse(new) {
                // Placed by a command (`/setblock`, `/fill`) or another plugin.
                let mut st = State::default();
                if matches!(p.kind, Kind::CreativeMotor | Kind::SpeedController) {
                    st.motor_speed = 16;
                }
                self.add_part(k, p, st);
            }
        }
        // (Of blocks that are not Create's, only these two care.)
        if ![old, new].iter().any(|s| s.starts_with("create:")) {
            crate::fluids::block_changed(self, pos, old, new);
            crate::gadgets::block_changed(self, pos, old, new);
            return;
        }
        crate::processing::block_changed(self, pos, old, new);
        crate::deployer::block_changed(self, pos, old, new);
        crate::chute::block_changed(self, pos, old, new);
        crate::funnel::block_changed(self, pos, old, new);
        crate::vault::block_changed(self, pos, old, new);
        crate::tunnel::block_changed(self, pos, old, new);
        crate::fluids::block_changed(self, pos, old, new);
        crate::steam::block_changed(self, pos, old, new);
        crate::sequencer::block_changed(self, pos, old, new);
        crate::crafter::block_changed(self, pos, old, new);
        crate::redstone::block_changed(self, pos, old, new);
        crate::whistle::block_changed(self, pos, old, new);
        crate::nixie::block_changed(self, pos, old, new);
        crate::seat::block_changed(self, pos, old, new);
        crate::toolbox::block_changed(self, pos, old, new);
        crate::gadgets::block_changed(self, pos, old, new);
        crate::creative::block_changed(pos, old, new);
        crate::controller::block_changed(self, pos, old, new);
        crate::packages::block_changed(self, pos, old, new);
        crate::wheels::block_changed(self, pos, old, new);
        crate::logistics::block_changed(self, pos, old, new);
        crate::chainconv::block_changed(self, pos, old, new);
        crate::interfaces::block_changed(self, pos, old, new);
        crate::diodes::block_changed(self, pos, old, new);
        crate::shops::block_changed(self, pos, old, new);
        crate::copper::block_changed(self, pos, old, new);
        crate::schematic::block_changed(self, pos, old, new);
        crate::elevator::block_changed(self, pos, old, new);
        crate::cart::block_changed(self, pos, old, new);
        crate::display::block_changed(self, pos, old, new);
        crate::train::block_changed(self, pos, old, new);
        crate::contraption::block_changed(self, pos, old, new);
        crate::piston::block_changed(self, pos, old, new);
        crate::bearing::block_changed(self, pos, old, new);
        crate::pulley::block_changed(self, pos, old, new);
        crate::gantry::block_changed(self, pos, old, new);
    }

    fn tick(&mut self) {
        self.tick += 1;
        let tick = self.tick;
        world::forget_players();
        world::tick_begins();
        crate::store::tick(tick);
        crate::advancements::tick(self);
        crate::cardboard::tick(self);
        crate::contraption::glue_tick(self);

        // Cranks run down; wheels and redstone are looked at now and then.
        for k in self.parts.of(&[Kind::HandCrank, Kind::ValveHandle(0), Kind::WaterWheel, Kind::LargeWaterWheel]).collect::<Vec<_>>() {
            let Some(e) = self.parts.get_mut(&k) else { continue };
            match e.part.kind {
                Kind::HandCrank | Kind::ValveHandle(_) if e.st.in_use > 0 => {
                    e.st.in_use -= 1;
                    if e.st.in_use == 0 {
                        self.dirty.insert(k);
                    }
                }
                // `lazyTick`: water can change its flow without telling neighbours.
                Kind::WaterWheel | Kind::LargeWaterWheel if (tick + hash(&k)) % 10 == 0 => {
                    if world::loaded(&k) {
                        let flow = if e.part.kind == Kind::LargeWaterWheel {
                            crate::wheels::flow(&k, e.part.rotation_axis())
                        } else {
                            world::water_wheel_flow(&k, e.part.rotation_axis())
                        };
                        if flow != e.st.flow {
                            e.st.flow = flow;
                            self.dirty.insert(k);
                        }
                    }
                }
                _ => {}
            }
        }

        crate::wheels::tick(self);
        crate::gadgets::tick(self);
        crate::packages::tick(self);
        crate::logistics::tick(self);
        crate::chainconv::tick(self);
        crate::diodes::tick(self);
        crate::inv::hoppers(self);
        crate::copper::tick(self);
        self.solve_dirty();
        machines::tick(self);
        crate::fluids::tick(self);
        crate::steam::tick(self);
        crate::sequencer::tick(self);
        crate::turntable::tick(self);
        crate::crafter::tick(self);
        crate::redstone::tick(self);
        crate::whistle::tick(self);
        crate::nixie::tick(self);
        crate::seat::tick(self);
        crate::away::tick(self);
        crate::carried::tick(self);
        crate::lost::tick(self);
        crate::rides::tick(self);
        crate::kept::tick(self.tick);
        crate::elevator::tick(self);
        crate::cart::tick(self);
        crate::display::tick(self);
        crate::interfaces::tick(self);
        crate::visuals::tick(self);
        crate::limbs::tick(self);
        crate::train::tick(self);
        if self.tick % crate::trainmap::EVERY == 7 {
            crate::trainmap::update(self);
        }
        crate::cannon::tick(self);
        crate::diving::tick(self);
        crate::controller::tick(self);
        crate::contraption::run_moving_uses(self);
        crate::extendo::tick(self);
        crate::schematic::tick(self);
        crate::piston::tick(self);
        crate::bearing::tick(self);
        crate::pulley::tick(self);
        crate::gantry::tick(self);
        if tick % 4 == 0 {
            self.show_goggles();
        }
        world::tick_ends();
    }

    /// Engineer's goggles (and any gauge) tell players what the part they look at does.
    fn show_goggles(&mut self) {
        for p in world::players().iter() {
            // (Most look at no part at all, and that much is known here.)
            if !world::looked_through(p, 6.0).iter().any(|b| self.parts.contains_key(&state::key(b))) {
                continue;
            }
            let Some(pos) = world::looked_at(p, 6.0) else { continue };
            let k = state::key(&pos);
            let Some(e) = self.parts.get(&k) else { continue };
            let gauge = matches!(e.part.kind, Kind::Speedometer | Kind::Stressometer);
            let wearing = server::inventory(p.id).get(39).and_then(|s| s.as_ref()).is_some_and(|s| s.id == GOGGLES);
            if !wearing && !gauge {
                continue;
            }
            let line = self.describe(&k, e, wearing);
            p.send_action_bar(&line);
            if e.part.kind == Kind::Stressometer {
                let (cap, used) = self.stress.get(&k).copied().unwrap_or((0.0, 0.0));
                if cap > 0.0 && used >= cap {
                    crate::advancements::award(self, &p.name, "stressometer_maxed");
                }
            }
        }
    }

    /// What goggles show on a basin or blaze burner (`BasinBlockEntity.addToGoggleTooltip`).
    fn describe_other(&self, k: &Key) -> String {
        if let Some(s) = crate::creative::describe(k) {
            return s;
        }
        if let Some(b) = self.basins.get(k) {
            let mut parts: Vec<String> = Vec::new();
            for s in b.inputs.iter().chain(b.outputs.iter()) {
                parts.push(format!("{} x{}", s.id, s.count));
            }
            for (f, a) in b.fluids_in.iter().chain(b.fluids_out.iter()) {
                parts.push(format!("{f} {a} mB"));
            }
            let heat = crate::processing::heat_under(self, k);
            return format!("§6Basin§7 ({heat:?}): §f{}", if parts.is_empty() { "empty".to_string() } else { parts.join(", ") });
        }
        if let Some(s) = crate::packages::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::logistics::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::interfaces::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::diodes::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::shops::describe(self, k) {
            return s;
        }
        if self.frogports.contains_key(k) {
            if let Some(s) = crate::chainconv::describe(self, k) {
                return s;
            }
        }
        if let Some(s) = crate::fluids::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::redstone::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::whistle::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::nixie::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::contraption::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::gantry::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::cart::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::display::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::train::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::steam::describe_engine(self, k) {
            return s;
        }
        if let Some(f) = self.funnels.get(k) {
            return crate::funnel::describe(f);
        }
        if let Some(s) = crate::schematic::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::tunnel::describe(self, k) {
            return s;
        }
        if let Some(s) = crate::vault::describe(self, k) {
            return s;
        }
        if let Some(ch) = self.chutes.get(k) {
            return crate::chute::describe(ch);
        }
        if let Some(d) = self.depots.get(k) {
            return crate::deployer::describe_depot(d);
        }
        if let Some(b) = self.burners.get(k) {
            return format!("§6Blaze Burner§7: §f{:?}", b.heat());
        }
        "§7That is not a kinetic part.".to_string()
    }

    fn describe(&self, k: &Key, e: &Entry, goggles: bool) -> String {
        let speed = self.speed_at(k);
        let theory = self.theory.get(k).copied().unwrap_or(0.0);
        let (cap, used) = self.stress.get(k).copied().unwrap_or((0.0, 0.0));
        let over = used > cap;
        let name = blocks::def(e.part.kind).display;
        let rpm = |s: f32| format!("{} RPM", fmt(s.abs()));
        match e.part.kind {
            Kind::Speedometer if !goggles => format!("§7Speedometer: §f{}", speed_word(speed)),
            Kind::Stressometer if !goggles => {
                if cap == 0.0 { "§7Stressometer: §8no network".into() } else { format!("§7Stressometer: {}", stress_word(used, cap)) }
            }
            _ => {
                let mut s = format!("§6{name}§7: ");
                if over {
                    s += &format!("§c{} (overstressed)", rpm(theory));
                } else {
                    s += &format!("§f{} §8{}", rpm(speed), speed_word(speed));
                }
                let impact = e.part.impact() * theory.abs();
                if impact > 0.0 {
                    s += &format!(" §7| uses §f{} SU", fmt(impact));
                }
                let made = Create::capacity(e) * Create::generated(e).abs();
                if made > 0.0 {
                    s += &format!(" §7| adds §f{} SU", fmt(made));
                }
                if cap > 0.0 {
                    s += &format!(" §7| network {}", stress_word(used, cap));
                }
                if e.part.is_belt() {
                    s += &crate::belt::describe(self, k);
                }
                if e.part.kind == Kind::Deployer {
                    s += &crate::deployer::describe_deployer(&self.deployers.get(k).cloned().unwrap_or_default());
                }
                if e.part.kind == Kind::Arm {
                    if let Some(a) = self.arms.get(k) {
                        s += &crate::arm::describe(a);
                    }
                }
                if e.part.kind == Kind::SequencedGearshift {
                    s += &crate::sequencer::describe(self, k);
                }
                if e.part.kind == Kind::Crafter {
                    s += &crate::crafter::describe(self, k);
                }
                if let Some(p) = crate::pulley::describe(self, k) {
                    s += &format!(" §7| {p}");
                }
                if let Some(p) = crate::elevator::describe(self, k) {
                    s += &format!(" §7| {p}");
                }
                if let Some(b) = crate::bearing::describe(self, k) {
                    s += &format!(" §7| {b}");
                }
                if let Some(p) = crate::piston::describe(self, k) {
                    s += &format!(" §7| {}", p.split_once("§7: ").map(|x| x.1).unwrap_or(&p));
                }
                if e.part.kind == Kind::SpeedController {
                    s += &format!(" §7| set to §f{} RPM", e.st.motor_speed);
                }
                if matches!(e.part.kind, Kind::ValveHandle(_)) {
                    s += &format!(" §7| turns §f{}°", valve_angle(&e.st));
                }
                if let Some(extra) = crate::fluids::describe_part(self, k) {
                    s += &extra;
                }
                if e.part.kind == Kind::Ejector {
                    if let Some(ej) = self.ejectors.get(k) {
                        s += &crate::ejector::describe(ej);
                    }
                    if let Some(d) = self.depots.get(k) {
                        s += &format!(" §7| {}", crate::deployer::describe_depot(d));
                    }
                }
                s
            }
        }
    }

    /// Puts a part in the world where a player placed its item, facing the way Create
    /// would face it.
    fn place(&mut self, player: &Player, pos: BlockPos, base: Part, face: Direction) -> Outcome {
        let k = state::key(&pos);
        let d = blocks::def(base.kind);
        let orient = if crate::cogs::is_cog(base.kind) {
            // Cogwheels follow Create's own rules (`cogs.rs`): where they may stand, which
            // way they lie, and the helpers that put them where they mesh.
            let large = base.kind == Kind::LargeCogwheel;
            let (on, side, at) = match server::clicked() {
                Some(b) => (state::key(&b.pos).1, Dir::from_name(crate::contraption::direction_name(b.face)), b.at),
                None => {
                    let f = Dir::from_name(crate::contraption::direction_name(face)).unwrap_or(Dir::Up);
                    (k.1.offset(f.opposite()), Some(f), Vec3::new(0.5, 0.5, 0.5))
                }
            };
            let side = side.unwrap_or(Dir::Up);
            let helped = if player.sneaking { None } else { crate::cogs::helper(self, k.0, large, on, at) };
            match helped {
                Some((p, a)) if p != k.1 => {
                    // The helper puts it elsewhere: this placement does not happen.
                    let part = Part::new(base.kind, Orient::Axis(a));
                    let there = state::block_pos(&(k.0, p));
                    if server::set_block(there, &blocks::block_id(part)).is_ok() {
                        if player.game_mode != GameMode::Creative {
                            server::take_item(player.id, &blocks::item_id(base.kind), 1);
                        }
                        server::play_sound(place_sound(base.kind), there.center(), 1.0, 0.8, None);
                        self.add_part((k.0, p), part, State::default());
                    }
                    return Outcome::Cancel;
                }
                Some((_, a)) => Orient::Axis(a),
                None => {
                    let a = crate::cogs::axis(self, player, k.0, k.1, large, on, side);
                    // `canSurvive`: a cog that could not turn there is not placed.
                    if !crate::cogs::valid(self, k.0, k.1, large, a) {
                        return Outcome::Cancel;
                    }
                    Orient::Axis(a)
                }
            }
        } else {
            self.placement(player, k, base.kind, d.style)
        };
        // `LargeWaterWheelBlockItem.place`: a large wheel that does not fit goes one block
        // further out from the side clicked (an upright wheel set on the ground stands a
        // block up), else is not placed, and the player sees the space it needs.
        if base.kind == Kind::LargeWaterWheel {
            let axis = Part::new(base.kind, orient).rotation_axis();
            if !crate::wheels::fits(k.0, k.1, axis) {
                let f = Dir::from_name(crate::contraption::direction_name(face)).unwrap_or(Dir::Up);
                let further = k.1.offset(f);
                if f.axis() != axis && crate::wheels::free(k.0, further) && crate::wheels::fits(k.0, further, axis) {
                    let part = Part::new(base.kind, orient);
                    let there = state::block_pos(&(k.0, further));
                    if server::set_block(there, &blocks::block_id(part)).is_ok() {
                        if player.game_mode != GameMode::Creative {
                            server::take_item(player.id, &blocks::item_id(base.kind), 1);
                        }
                        server::play_sound(place_sound(base.kind), there.center(), 1.0, 0.8, None);
                        self.add_part((k.0, further), part, State::default());
                    }
                } else {
                    crate::wheels::not_enough_space(player, k.0, k.1, axis);
                }
                return Outcome::Cancel;
            }
        }
        let part = Part::new(base.kind, orient);
        let mut st = State::default();
        if matches!(base.kind, Kind::CreativeMotor | Kind::SpeedController) {
            st.motor_speed = 16;
        }
        if orient == base.orient {
            self.add_part(k, part, st);
            return Outcome::Allow;
        }
        // Another orientation is another block: put that one there instead.
        if let Err(e) = server::set_block(pos, &blocks::block_id(part)) {
            warn!("could not place {}: {e}", blocks::block_id(part));
            return Outcome::Cancel;
        }
        if player.game_mode != GameMode::Creative {
            server::take_item(player.id, &blocks::item_id(base.kind), 1);
        }
        server::play_sound(place_sound(base.kind), pos.center(), 1.0, 0.8, None);
        self.add_part(k, part, st);
        Outcome::Cancel
    }

    /// `getStateForPlacement` of Create's blocks: follow a shaft that already points at
    /// the spot (`getPreferredAxis` / `getPreferredFacing`), else the way the player looks.
    /// Sneaking ignores neighbours.
    fn placement(&self, player: &Player, k: Key, kind: Kind, style: Style) -> Orient {
        let look = blocks::look_dir(player.location.yaw, player.location.pitch);
        // Sides where a neighbour offers a shaft.
        let mut offered: Vec<Dir> = Vec::new();
        if !player.sneaking {
            for d in Dir::ALL {
                if let Some(n) = self.parts.get(&(k.0, k.1.offset(d))) {
                    if n.part.has_shaft_towards(d.opposite()) && n.st.closed & d.opposite().bit() == 0 {
                        offered.push(d);
                    }
                }
            }
        }
        match style {
            Style::Fixed => Orient::Fixed,
            Style::Axis => {
                if kind == Kind::Gearbox {
                    // A gearbox stands upright unless placed sneaking.
                    return Orient::Axis(if player.sneaking { look.axis() } else { Axis::Y });
                }
                let axes: HashSet<Axis> = offered.iter().map(|d| d.axis()).collect();
                if axes.len() == 1 {
                    return Orient::Axis(*axes.iter().next().unwrap());
                }
                Orient::Axis(look.axis())
            }
            Style::Horizontal => {
                let axes: HashSet<Axis> = offered.iter().map(|d| d.axis()).filter(|a| *a != Axis::Y).collect();
                if axes.len() == 1 {
                    return Orient::Axis(*axes.iter().next().unwrap());
                }
                Orient::Axis(blocks::horizontal_look(player.location.yaw).axis())
            }
            // The ejector throws at the target picked for it, or the way the player looks.
            Style::HorizontalFacing => match self.ejector_aim.get(&player.id).and_then(|t| crate::ejector::aim(*t, k)).filter(|_| kind == Kind::Ejector) {
                Some((d, _, _)) => Orient::Facing(d),
                None => Orient::Facing(blocks::horizontal_look(player.location.yaw)),
            },
            Style::Facing => {
                if offered.len() == 1 {
                    let d = offered[0];
                    // Turn so the part's own shaft meets the one offered.
                    return Orient::Facing(if kind == Kind::CreativeMotor { d } else { d.opposite() });
                }
                // `DirectionalKineticBlock`: face the player, or away when sneaking.
                Orient::Facing(if player.sneaking { look } else { look.opposite() })
            }
        }
    }

    /// One use per player per tick: a click can arrive as two events.
    pub fn first_use(&mut self, player: i32) -> bool {
        let now = server::current_tick();
        if self.last_use.get(&player) == Some(&now) {
            return false;
        }
        self.last_use.insert(player, now);
        true
    }

    fn wrench(&mut self, player: &Player, k: Key) -> Outcome {
        let Some(e) = self.parts.get(&k) else { return Outcome::Allow };
        let part = e.part;
        let pos = state::block_pos(&k);
        if player.sneaking {
            // Sneak-wrench takes the casing off an encased part (`onSneakWrenched`).
            if let Some(inner) = blocks::encased_inner(part.kind) {
                let bare = Part::new(inner, part.orient);
                if server::set_block(pos, &blocks::block_id(bare)).is_ok() {
                    let st = std::mem::take(&mut self.parts.get_mut(&k).unwrap().st);
                    self.speed.remove(&k);
                    self.forget(k);
                    self.add_part(k, bare, st);
                    server::play_sound("minecraft:block.wood.break", pos.center(), 0.7, 1.0, None);
                }
                return Outcome::Cancel;
            }
            // Sneak-wrench picks a part up.
            server::break_block(pos, false);
            self.remove_part(k);
            if player.game_mode != GameMode::Creative {
                let _ = player.give(&blocks::item_id(part.kind), 1);
            }
            server::play_sound("minecraft:entity.item.pickup", pos.center(), 0.6, 1.0, None);
            return Outcome::Cancel;
        }
        // The wrench on an encased cogwheel's end takes that shaft out, or puts it back
        // (`EncasedCogwheelBlock.onWrenched`).
        if matches!(part.kind, Kind::AndesiteEncasedCogwheel | Kind::BrassEncasedCogwheel | Kind::AndesiteEncasedLargeCogwheel | Kind::BrassEncasedLargeCogwheel) {
            let face = server::clicked().filter(|c| state::key(&c.pos) == k).and_then(|c| Dir::from_name(crate::contraption::direction_name(c.face)));
            if let Some(face) = face.filter(|f| f.axis() == part.rotation_axis()) {
                let mut st = std::mem::take(&mut self.parts.get_mut(&k).unwrap().st);
                st.closed ^= face.bit();
                self.speed.remove(&k);
                self.forget(k);
                self.add_part(k, part, st);
                server::play_sound("minecraft:block.wood.hit", pos.center(), 0.7, 1.2, None);
                return Outcome::Cancel;
            }
        }
        let style = blocks::def(part.kind).style;
        let next = Part::new(part.kind, blocks::next_orient(style, part.orient));
        if next == part {
            return Outcome::Cancel;
        }
        if server::set_block(pos, &blocks::block_id(next)).is_ok() {
            let mut st = std::mem::take(&mut self.parts.get_mut(&k).unwrap().st);
            // A chain drive turned leaves its chain and looks for one again
            // (`updateAfterWrenched`).
            if let Some(axis) = st.chain.take() {
                self.leave_chain(k, axis);
            }
            self.speed.remove(&k);
            self.forget(k);
            self.add_part(k, next, st);
            server::play_sound("minecraft:block.wood.hit", pos.center(), 0.7, 1.2, None);
        }
        Outcome::Cancel
    }

    fn turn_crank(&mut self, player: &Player, k: Key) {
        let Some(e) = self.parts.get_mut(&k) else { return };
        // `HandCrankBlockEntity.turn`: ten ticks of turning per use, backwards when sneaking.
        let back = player.sneaking;
        let update = e.st.in_use == 0 || back != e.st.backwards;
        e.st.in_use = 10;
        e.st.backwards = back;
        if update {
            self.dirty.insert(k);
        }
        if self.tick % 10 == 0 {
            server::play_sound("minecraft:block.wooden_button.click_on", state::block_pos(&k).center(), 0.5, 0.75, None);
        }
        // `HandCrankBlock.useItemOn`: turning it tires the player (32 RPM × 0.01), unless
        // they turn it with an extendo grip.
        if player.held_item.as_ref().is_none_or(|s| s.id != crate::extendo::GRIP) {
            server::add_exhaustion(player.id, 0.32);
        }
        if player.food == 0 {
            crate::advancements::award(self, &player.name, "hand_crank_000");
        }
    }

    /// `ValveHandleBlockEntity.activate`: one use turns the handle by its set angle (45° to
    /// start with) at 32 RPM, backwards when sneaking. A handle turned by something else, or
    /// still turning, does nothing.
    fn turn_valve(&mut self, player: &Player, k: Key) {
        if self.theory.get(&k).is_some_and(|t| *t != 0.0) && self.parts.get(&k).is_some_and(|e| e.st.in_use == 0) {
            return;
        }
        let Some(e) = self.parts.get_mut(&k) else { return };
        if e.st.in_use > 0 {
            return;
        }
        let angle = valve_angle(&e.st);
        // 32 RPM is 9.6° a tick. Create overshoots and lets the sequence stop it at the angle;
        // without sequences here, it turns for as long as the angle takes.
        e.st.in_use = ((angle.unsigned_abs() as f32 / 9.6).round() as u32).max(1);
        e.st.backwards = (angle < 0) ^ player.sneaking;
        self.dirty.insert(k);
        server::play_sound("minecraft:block.copper.hit", state::block_pos(&k).center(), 0.7, 1.0, None);
    }

    fn motor_form(&mut self, player: &Player, k: Key) {
        let Some(e) = self.parts.get(&k) else { return };
        let (title, what) = if e.part.kind == Kind::SpeedController {
            ("Rotation Speed Controller", "The speed the large cogwheel on top turns at, in RPM.")
        } else {
            ("Creative Motor", "Rotation speed in RPM. Negative turns the other way.")
        };
        let form = Form::input(title)
            .label(what)
            .slider("Speed", -256.0, 256.0, 1.0, e.st.motor_speed as f32)
            .submit("Set");
        if let Ok(id) = panels::show_form(player, &form) {
            self.motor_forms.insert(id, k);
        }
    }
}

/// The parts of one dimension, as the solver sees them.
struct View<'a> {
    parts: &'a KeyMap<Entry>,
    belt_of: &'a KeyMap<Key>,
    conveyors: &'a KeyMap<crate::chainconv::Conveyor>,
    dim: u8,
}

impl kinetics::World for View<'_> {
    fn node(&self, pos: Pos) -> Option<Node> {
        self.parts.get(&(self.dim, pos)).map(|e| Node {
            part: e.part,
            generated: Create::generated(e),
            powered: e.st.powered,
            belt: self.belt_of.get(&(self.dim, pos)).map(|k| k.1),
            signal: e.st.signal,
            chain: e.st.chain,
            capacity: Create::capacity(e),
            target: match e.part.kind {
                Kind::SpeedController => e.st.motor_speed as f32,
                Kind::SequencedGearshift => e.st.seq_mod as f32,
                _ => 0.0,
            },
            group: self.conveyors.get(&(self.dim, pos)).and_then(|cv| cv.group),
            closed: e.st.closed,
        })
    }
    fn linked(&self, pos: Pos) -> Vec<Pos> {
        self.conveyors.get(&(self.dim, pos)).map(|cv| cv.links.clone()).unwrap_or_default()
    }
}

pub fn hash(k: &Key) -> u64 {
    (k.1.x as u64).wrapping_mul(31).wrapping_add((k.1.y as u64).wrapping_mul(17)).wrapping_add(k.1.z as u64)
}

fn fmt(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 { format!("{}", v.round() as i64) } else { format!("{v:.1}") }
}

/// The words Create's gauges use for a speed.
fn speed_word(s: f32) -> &'static str {
    match s.abs() {
        x if x == 0.0 => "§8(stopped)",
        x if x < 64.0 => "§a(slow)",
        x if x < 128.0 => "§e(moderate)",
        _ => "§c(fast)",
    }
}

fn stress_word(used: f32, cap: f32) -> String {
    let level = if cap == 0.0 { 1.0 } else { used / cap };
    let color = match level {
        l if l > 1.0 => "§4",
        l if l > 0.75 => "§c",
        l if l > 0.5 => "§e",
        _ => "§a",
    };
    format!("{color}{} / {} SU", fmt(used), fmt(cap))
}

fn place_sound(kind: Kind) -> &'static str {
    match kind {
        Kind::Shaft | Kind::Press | Kind::Drill | Kind::Saw | Kind::CreativeMotor => "minecraft:block.metal.place",
        Kind::Millstone | Kind::CrushingWheel => "minecraft:block.stone.place",
        Kind::Mixer => "minecraft:block.metal.place",
        Kind::Deployer | Kind::Ejector => "minecraft:block.wood.place",
        _ => "minecraft:block.wood.place",
    }
}

impl Plugin for Create {
    fn content() -> Content {
        content::content()
    }

    fn disable(&mut self) {
        crate::visuals::hide_all();
        crate::limbs::hide_all();
        let all = crate::gantry::land_all(self);
        crate::piston::hold_all(self);
        crate::pulley::hold_all(self);
        crate::cart::let_go();
        crate::rides::sync(self, true);
        crate::extendo::clear(self);
        crate::store::flush();
        crate::kept::flush();
        // (Otherwise they are looked for next time.)
        if all {
            crate::carried::stop();
        }
    }

    fn enable() -> Result<Self, String> {
        let mut me = Create { rng: 0x9E37_79B9_7F4A_7C15 ^ server::game_time(), ..Create::default() };
        // Schematics stay: they are what players drew, not what stands somewhere.
        worlds::storage(&["cargo/", "cargofluid/", "cargobelt/", "guest/"]);
        worlds::tables(&["parts", "things", "packages", "fragments", "carried", "rides", "kept"])?;
        state::init()?;
        crate::processing::init()?;
        crate::schematic::init()?;
        crate::packages::init()?;
        crate::processing::load(&mut me)?;
        crate::kept::load()?;
        crate::carried::load(&mut me)?;
        crate::contraption::load_hands();
        crate::rides::load(&mut me)?;
        crate::redstone::restore(&me);
        for (k, part, st) in state::load()? {
            if part.kind == Kind::GantryCarriage {
                me.carriages.insert(k, Default::default());
            }
            me.parts.insert(k, Entry { part, st });
            me.dirty.insert(k);
        }
        permission::declare(GIVE_PERMISSION, "Give Create parts and tools with /create give", 2)?;
        Command::new("create")
            .description("Inspect Create machines or spawn Create parts")
            .usage("/create [give|info [x y z]]")
            .register()?;
        server::hear_changes(&heard())?;
        // Of all clicks only those with a thing of Create's, on a block of Create's (one of the two is enough) or
        // with what makes a casing of a log do anything here, and only a placard is struck. The rest Flint need
        // not send.
        let with: Vec<&str> = std::iter::once("create:*").chain(crate::recipes::applied_items()).collect();
        server::hear_with("on_interact", &with)?;
        server::hear_on("on_interact", &["create:*"])?;
        server::hear_on("on_block_hit", &[crate::gadgets::PLACARD])?;
        server::follow_blocks(&[crate::inv::HOPPER], false)?;
        server::schedule(1, 1);
        server::publish(winds::ASK, "");
        crate::rig::tell_tests();
        info!("Create is ready: {} kinetic parts in the world", me.parts.len());
        Ok(me)
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick();
        Outcome::Allow
    }

    /// (Told before the timer of the tick after a block changed: a timer knows of every hopper there is.)
    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        for b in blocks {
            match b.news {
                BlockNews::Here | BlockNews::Turned => self.hoppers.insert(state::key(&b.pos)),
                BlockNews::Gone => self.hoppers.remove(&state::key(&b.pos)),
                // (Machines run on for a while in land that is no longer in play. Whoever goes by
                // this looks at the block itself, so a hopper that went meanwhile does no harm.)
                BlockNews::Away => false,
            };
        }
        Outcome::Allow
    }

    fn on_block_place(&mut self, player: Player, pos: BlockPos, block: String, face: Direction) -> Outcome {
        crate::symmetry::placed(self, &player, pos, &block);
        if let Some(part) = blocks::parse(&block) {
            let out = self.place(&player, pos, part, face);
            if part.kind == Kind::Arm {
                crate::arm::placed(self, &player, state::key(&pos));
            }
            let placed = match part.kind {
                Kind::Fan => Some("encased_fan"),
                Kind::Pump => Some("mechanical_pump_0"),
                Kind::Deployer => Some("deployer"),
                Kind::Crafter => Some("mechanical_crafter"),
                Kind::CrushingWheel => Some("crushing_wheel"),
                Kind::WaterWheel | Kind::LargeWaterWheel => Some("water_wheel"),
                Kind::SpeedController => Some("speed_controller"),
                _ => None,
            };
            if let Some(id) = placed {
                crate::advancements::award(self, &player.name, id);
            }
            if part.kind == Kind::Ejector {
                let k = state::key(&pos);
                if let Some((_, ahead, up)) = self.ejector_aim.remove(&player.id).and_then(|t| crate::ejector::aim(t, k)) {
                    crate::ejector::set_target(self, k, ahead, up);
                }
            }
            return out;
        }
        crate::logistics::placed(self, &player, pos, &block);
        if world::id(&block) == crate::display::LINK {
            let f = Dir::from_name(crate::contraption::direction_name(face)).unwrap_or(Dir::Up);
            crate::display::placed(self, &player, pos, f);
        }
        Outcome::Allow
    }

    fn on_block_hit(&mut self, player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        // `PlacardBlock.attack`: hitting a placard takes its item back.
        if world::id(&block) == crate::gadgets::PLACARD && crate::gadgets::take_placard(self, &player, pos) {
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, player: Player, pos: BlockPos, block: String) -> Outcome {
        if world::id(&block) == crate::gadgets::PLACARD && crate::gadgets::take_placard(self, &player, pos) {
            return Outcome::Cancel;
        }
        crate::symmetry::broken(self, &player, pos, &block);
        let k = state::key(&pos);
        // With the arm in hand, breaking a picked point forgets it instead.
        if player.held_item.as_ref().is_some_and(|i| i.id == crate::arm::ARM) && crate::arm::deselect(self, &player, k) {
            return Outcome::Cancel;
        }
        if let Some(kind) = self.parts.get(&k).map(|e| e.part.kind).filter(|kd| matches!(kd, Kind::Backtank | Kind::NetheriteBacktank)) {
            crate::diving::removed(self, k, kind, player.game_mode != GameMode::Creative);
        }
        if self.parts.contains_key(&k) {
            self.remove_part(k);
        }
        if self.wheel_structs.contains_key(&k) {
            crate::wheels::structure_broken(self, k, player.game_mode != GameMode::Creative);
        }
        Outcome::Allow
    }

    fn on_block_change(&mut self, pos: BlockPos, old: String, new: String, cause: BlockCause) -> Outcome {
        let k = state::key(&pos);
        if self.backtanks.contains_key(&k) && world::id(&new) != world::id(&old) {
            let kind = if world::id(&old) == "create:netherite_backtank_block" { Kind::NetheriteBacktank } else { Kind::Backtank };
            crate::diving::removed(self, k, kind, cause == BlockCause::Explosion);
        }
        self.changed(pos, &old, &new);
        Outcome::Allow
    }

    fn on_swap_hands(&mut self, player: Player) -> Outcome {
        if crate::toolbox::key(self, &player) {
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        if self.toolbox_menus.contains_key(&menu) {
            crate::toolbox::click(self, &player, menu, slot);
        }
        if self.filter_menus.contains_key(&menu) {
            crate::filter::click(self, &player, menu, slot);
        }
        Outcome::Allow
    }

    fn on_menu_close(&mut self, _player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        self.filter_menus.remove(&menu);
        self.toolbox_menus.remove(&menu);
        Outcome::Allow
    }

    /// Someone steps into a portal: train track learns where it leads (`portal.rs`).
    fn on_portal(&mut self, entity: Entity, _to: Dimension) -> Outcome {
        // Trains, and who rides them, go through portals only along portal track.
        let train = |id: i32| self.trains.contains_key(&id) || self.train_cars.contains_key(&id);
        if train(entity.id) || server::vehicle(entity.id).is_some_and(train) {
            return Outcome::Cancel;
        }
        crate::portal::entering(&entity);
        Outcome::Allow
    }

    fn on_change_dimension(&mut self, player: Player, _from: Dimension) -> Outcome {
        crate::portal::arrived(&player);
        Outcome::Allow
    }

    fn on_projectile_hit(&mut self, projectile: Entity, _shooter: Option<i32>, hit: ProjectileHit) -> Outcome {
        if crate::cannon::hit(self, &projectile, &hit) {
            server::remove_entity(projectile.id);
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    /// `CardboardSwordItem`: a hit with the cardboard sword hurts nothing, but sends what it
    /// hits flying back.
    fn on_entity_damage(&mut self, entity: Entity, _amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        // Allow, not Unhandled: Flint stops asking a plugin that answers Unhandled.
        let Some(p) = attacker.and_then(server::get_player) else { return DamageOutcome::Allow };
        if p.held_item.as_ref().map(|i| i.id.as_str()) != Some(crate::cardboard::SWORD) {
            return DamageOutcome::Allow;
        }
        let (dx, dz) = (entity.location.x - p.location.x, entity.location.z - p.location.z);
        let n = dx.hypot(dz).max(0.01);
        server::add_velocity(entity.id, Vec3::new(dx / n * 1.2, 0.45, dz / n * 1.2));
        server::play_sound("minecraft:entity.player.attack.knockback", entity.location, 1.0, 1.4, None);
        DamageOutcome::Cancel
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        let held = player.held_item.as_ref().map(|i| i.id.clone()).unwrap_or_default();
        if hand == Hand::MainHand && crate::processing::catch_blaze(&player, &entity, &held) {
            return Outcome::Cancel;
        }
        // Crafting blueprints: used, they craft; sneaking, the recipe is written.
        if hand == Hand::MainHand && crate::blueprint::is_blueprint(&entity) {
            if self.first_use(player.id) {
                if player.sneaking && held == WRENCH {
                    // Taken down again.
                    let _ = server::drop_item(&ItemStack::new(crate::blueprint::ITEM, 1), entity.location);
                    server::remove_entity(entity.id);
                } else if player.sneaking {
                    crate::blueprint::open(self, &player, entity.id);
                } else {
                    crate::blueprint::craft(&player, entity.id);
                }
            }
            return Outcome::Cancel;
        }
        // Couplings tie carts together; a wrench takes them off.
        if hand == Hand::MainHand && held == crate::coupling::ITEM {
            if self.first_use(player.id) {
                crate::coupling::used(self, &player, &entity);
            }
            return Outcome::Cancel;
        }
        if hand == Hand::MainHand && held == WRENCH && !player.sneaking && entity.kind.ends_with("minecart") && crate::coupling::undo(&entity) {
            return Outcome::Cancel;
        }
        // Sneaking with a wrench on a loaded cart picks it up with its load.
        if hand == Hand::MainHand && held == WRENCH && player.sneaking && self.mounts.contains_key(&entity.id) {
            if self.first_use(player.id) {
                crate::cart::pick_up(self, &player, &entity);
            }
            return Outcome::Cancel;
        }
        // A shopping list handed to a seated stock keeper.
        if hand == Hand::MainHand && held == crate::shops::LIST {
            if let Some(t) = crate::shops::keeper_ticker(self, entity.id) {
                crate::shops::checkout(self, &player, &t);
                return Outcome::Cancel;
            }
        }
        Outcome::Allow
    }

    /// Other plugins ask how fast a part turns: `create:speed?` with `<dim> <x> <y> <z>
    /// <side>` is answered on `create:speed` with the same and the signed RPM the part
    /// gives on that side (0 when it has no shaft there).
    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if topic == winds::TOPIC && from == "tempest" {
            if let Err(e) = self.winds.hear(&payload, self.tick) {
                flint_plugin::warn!("{topic}: {e}");
            }
            return Outcome::Allow;
        }
        if topic == "maps:ready" {
            crate::trainmap::maps_ready(self);
            return Outcome::Allow;
        }
        if topic == "testbench:tests?" {
            crate::rig::tell_tests();
            return Outcome::Allow;
        }
        if topic == "compendium:recipes?" {
            for m in crate::compendium::messages() {
                server::publish("compendium:recipes", &m);
            }
            return Outcome::Allow;
        }
        if topic == "create:adopt" {
            match crate::adopt::read(&payload) {
                Some((dim, lines)) => drop(crate::adopt::adopt(self, dim, &lines)),
                None => flint_plugin::warn!("{from} sent create:adopt with something else than a machine"),
            }
            return Outcome::Allow;
        }
        if topic == crate::adopt::MEND {
            match crate::adopt::read(&payload) {
                Some((dim, lines)) => crate::adopt::mend(self, dim, &lines),
                None => flint_plugin::warn!("{from} sent {topic} with something else than a bearing and its glue"),
            }
            return Outcome::Allow;
        }
        if crate::guest::message(self, &topic, &payload) {
            return Outcome::Allow;
        }
        if topic != "create:speed?" {
            return Outcome::Allow;
        }
        let w: Vec<&str> = payload.split_whitespace().collect();
        if w.len() != 5 {
            return Outcome::Allow;
        }
        let (Ok(d), Ok(x), Ok(y), Ok(z)) = (w[0].parse::<u8>(), w[1].parse::<i32>(), w[2].parse::<i32>(), w[3].parse::<i32>()) else {
            return Outcome::Allow;
        };
        let Some(side) = Dir::from_name(w[4]) else { return Outcome::Allow };
        let k = (d, Pos::new(x, y, z));
        let rpm = match self.parts.get(&k) {
            Some(e) if e.part.has_shaft_towards(side) && e.st.closed & side.bit() == 0 => self.speed_at(&k),
            _ => 0.0,
        };
        server::publish("create:speed", &format!("{d} {x} {y} {z} {} {}", w[4], fmt(rpm)));
        Outcome::Allow
    }

    /// A clutch or gearshift hears its redstone (`neighborChanged` in Create).
    fn on_redstone(&mut self, pos: BlockPos, block: String, power: u8, was: u8) -> Outcome {
        let k = state::key(&pos);
        if world::id(&block) == crate::contraption::STICKER {
            crate::contraption::sticker_power(pos, &block, power);
            return Outcome::Allow;
        }
        if world::id(&block) == crate::elevator::FLOOR {
            if power > 0 && was == 0 {
                crate::elevator::call(self, pos);
            }
            return Outcome::Allow;
        }
        if self.gadgets.contains_key(&k) {
            crate::redstone::redstone(self, k, power);
            return Outcome::Allow;
        }
        if self.whistles.contains_key(&k) {
            crate::whistle::redstone(self, k, power);
            return Outcome::Allow;
        }
        if self.nixies.contains_key(&k) {
            crate::nixie::redstone(self, k, power);
            return Outcome::Allow;
        }
        if let Some(e) = self.parts.get_mut(&k) {
            let powered = power > 0;
            if e.part.kind == Kind::ChainGearshift && e.st.signal != power {
                e.st.signal = power;
                e.st.powered = powered;
                self.dirty.insert(k);
            }
            if e.part.kind == Kind::SequencedGearshift {
                crate::sequencer::redstone(self, k, powered);
                return Outcome::Allow;
            }
            if e.part.kind == Kind::Crafter {
                crate::crafter::redstone(self, k, powered);
                return Outcome::Allow;
            }
            if e.part.kind == Kind::GantryShaft {
                crate::gantry::power_line(self, k);
                return Outcome::Allow;
            }
            if matches!(e.part.kind, Kind::Clutch | Kind::Gearshift) && e.st.powered != powered {
                e.st.powered = powered;
                state::save(&k, e.part, &e.st);
                self.dirty.insert(k);
            }
        }
        Outcome::Allow
    }

    fn on_piston(&mut self, pos: BlockPos, _direction: Direction, _extending: bool, moved: Vec<BlockPos>) -> Outcome {
        // Parts keep their machine state in the plugin, which a push would leave behind.
        if moved.iter().chain(std::iter::once(&pos)).any(|b| self.parts.contains_key(&state::key(b))) {
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        // Bedrock sends a click on a block again every few ticks while the button is held,
        // and a tap can come as two: a click on the block Create just answered, with the same
        // item, soon after, is that same click. Without this a slime ball held on a chassis
        // made every side sticky and glue took one block. Cranks and valve handles are meant
        // to be held.
        // (What the clicked block is, is asked once: whatever changes it here answers the click.)
        let there = block.map(server::get_block).unwrap_or_default();
        let clicked = block.map(|pos| (state::key(&pos), world::id(&there).to_string()));
        let held = item.as_ref().map(|i| i.id.clone()).unwrap_or_default();
        let held_on = clicked.as_ref().is_some_and(|(_, b)| b == "create:hand_crank" || b.ends_with("valve_handle"));
        let now = self.tick;
        if let (Some((k, _)), false) = (&clicked, held_on) {
            if let Some((last, item_then, at)) = self.click_last.get_mut(&player.id) {
                if last == k && *item_then == held && now.saturating_sub(*at) < CLICK_REPEAT {
                    // Still held: the button counts once however long it is held.
                    *at = now;
                    return Outcome::Cancel;
                }
            }
        }
        let id = player.id;
        let out = (|| -> Outcome {
        if crate::gadgets::interact(self, &player, hand, item.as_ref(), block, &there) {
            return Outcome::Cancel;
        }
        if let Some(b) = block.filter(|_| hand == Hand::MainHand && !player.sneaking) {
            let held = item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
            if crate::creative::interact(&player, held, b, &there) {
                return Outcome::Cancel;
            }
            if crate::processing::use_lit_burner(b, held, &there) {
                return Outcome::Cancel;
            }
        }
        // Sand paper: scrapes vanilla copper, and polishes only with something to polish.
        if let Some(i) = item.as_ref().filter(|i| crate::sandpaper::is_paper(&i.id)) {
            if let Some(b) = block {
                if crate::sandpaper::scrape(&player, hand, i, b) {
                    return Outcome::Cancel;
                }
            } else if !crate::sandpaper::can_polish(&player, hand) {
                return Outcome::Cancel;
            }
        }
        // Copper shingles and tiles: axes scrape, honeycomb waxes.
        if hand == Hand::MainHand {
            if let Some(b) = block {
                if world::id(&there).contains("copper_") && crate::copper::interact(self, &player, state::key(&b), item.as_ref()) {
                    return Outcome::Cancel;
                }
            }
        }
        // Table cloths: shop counters.
        if hand == Hand::MainHand {
            if let Some(b) = block {
                let k = state::key(&b);
                // A shopping list used on a stock ticker is checked out there.
                if item.as_ref().is_some_and(|i| i.id == crate::shops::LIST) && self.linked.get(&k).is_some_and(|l| l.what == crate::logistics::What::Ticker) {
                    if self.first_use(player.id) {
                        crate::shops::checkout(self, &player, &k);
                    }
                    return Outcome::Cancel;
                }
                if crate::shops::is_cloth(world::id(&there)) && (player.sneaking || self.shops.contains_key(&k)) {
                    if self.first_use(player.id) {
                        if !crate::shops::interact(self, &player, k, item.as_ref()) {
                            return Outcome::Allow;
                        }
                    }
                    return Outcome::Cancel;
                }
            }
        }
        // A roller's paving: a block item sets what it lays, an empty hand steps through its
        // modes, sneaking with an empty hand clears both (`RollerBlockEntity` filter and
        // `RollingMode` scroll value).
        if hand == Hand::MainHand {
            if let Some(b) = block {
                let held = item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
                let roller = world::id(&there) == crate::contraption::ROLLER;
                let block_item = roller && !held.is_empty() && !held.starts_with("create:") && server::get_block_info(held).is_some_and(|i| i.solid);
                if roller && (block_item || held.is_empty()) {
                    if self.first_use(player.id) {
                        use crate::contraption::{roller_setting, set_roller_setting, ROLLER_MODES};
                        let k = state::key(&b);
                        let (mut paving, mut mode) = roller_setting(&k);
                        if block_item {
                            paving = Some(held.to_string());
                        } else if player.sneaking {
                            paving = None;
                            mode = ROLLER_MODES[0];
                        } else {
                            let i = ROLLER_MODES.iter().position(|m| *m == mode).unwrap_or(0);
                            mode = ROLLER_MODES[(i + 1) % ROLLER_MODES.len()];
                        }
                        set_roller_setting(k, paving.as_deref(), mode);
                        let what = paving.as_deref().map_or("nothing (it only flattens)".to_string(), |p| p.trim_start_matches("minecraft:").replace('_', " "));
                        player.send_action_bar(&format!("§6Mechanical Roller§7: paves with §f{what} §7| §f{mode}"));
                    }
                    return Outcome::Cancel;
                }
            }
        }
        // Contraption controls switch the actors of the structure they go on.
        if hand == Hand::MainHand {
            if let Some(b) = block {
                let id = world::id(&there);
                let held_id = item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
                let actor = matches!(held_id, crate::contraption::DRILL | crate::contraption::SAW | crate::contraption::HARVESTER | crate::contraption::PLOUGH | crate::contraption::ROLLER);
                if (id == crate::contraption::CONTROLS || id == crate::contraption::CONTROLS_OFF) && (actor || (item.is_none() && player.sneaking)) {
                    // An actor's item sets which actors the controls stop; sneaking with an
                    // empty hand clears it (`ContraptionControlsBlockEntity.filtering`).
                    if self.first_use(player.id) {
                        let k = state::key(&b);
                        let held = item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
                        use crate::contraption::{DRILL, HARVESTER, PLOUGH, ROLLER, SAW};
                        if matches!(held, DRILL | SAW | HARVESTER | PLOUGH | ROLLER) {
                            crate::contraption::set_controls_filter(k, Some(held));
                            player.send_action_bar(&format!("§6Contraption Controls§7: switch §f{}", held.trim_start_matches("create:").replace('_', " ")));
                        } else {
                            crate::contraption::set_controls_filter(k, None);
                            player.send_action_bar("§6Contraption Controls§7: switch §fevery actor");
                        }
                    }
                    return Outcome::Cancel;
                }
                if id == crate::contraption::CONTROLS || id == crate::contraption::CONTROLS_OFF {
                    if self.first_use(player.id) {
                        let to = if id == crate::contraption::CONTROLS { crate::contraption::CONTROLS_OFF } else { crate::contraption::CONTROLS };
                        let f = world::prop(&there, "facing").unwrap_or("north");
                        let _ = server::set_block(b, &format!("{to}[facing={f}]"));
                        player.send_action_bar(if to == crate::contraption::CONTROLS { "§6Contraption Controls§7: actors §aon" } else { "§6Contraption Controls§7: actors §coff" });
                    }
                    return Outcome::Cancel;
                }
            }
        }
        // Diodes and latches are set by hand; lamps light by hand.
        if hand == Hand::MainHand {
            if let Some(b) = block {
                let k = state::key(&b);
                if (self.diodes.contains_key(&k) || self.lamps.contains_key(&k)) && item.as_ref().is_none_or(|i| i.id == "create:wrench" || !i.id.contains(':') || server::get_block_info(&i.id).is_none()) {
                    if self.first_use(player.id) {
                        crate::diodes::interact(self, &player, k);
                    }
                    return Outcome::Cancel;
                }
            }
        }
        // Chains join chain conveyors; packages go into frogports by hand.
        if hand == Hand::MainHand {
            if let (Some(b), Some(h)) = (block, item.as_ref()) {
                let k = state::key(&b);
                if h.id == "minecraft:chain" && self.parts.get(&k).is_some_and(|e| e.part.kind == Kind::ChainConveyor) {
                    if self.first_use(player.id) {
                        crate::chainconv::use_chain(self, &player, k);
                    }
                    return Outcome::Cancel;
                }
                if h.id == crate::packages::PACKAGE && self.frogports.contains_key(&k) {
                    if self.first_use(player.id) {
                        crate::chainconv::give_package(self, &player, &k, h);
                    }
                    return Outcome::Cancel;
                }
            }
        }
        // Stock links tune linked items; tickers list stock; requesters take orders.
        if hand == Hand::MainHand {
            if let Some(b) = block {
                let k = state::key(&b);
                if self.linked.contains_key(&k) {
                    if self.first_use(player.id) {
                        let tuned = item.as_ref().is_some_and(|h| crate::logistics::tune(self, &player, h, &k));
                        if !tuned {
                            crate::logistics::interact(self, &player, &k, item.as_ref());
                        }
                    }
                    if !(item.is_some() && self.linked.get(&k).is_some_and(|l| l.what == crate::logistics::What::Link) && !item.as_ref().is_some_and(|h| h.id.starts_with("create:stock") || h.id == crate::logistics::REQUESTER)) {
                        return Outcome::Cancel;
                    }
                }
            }
        }
        // Sneak-clicking a block with an ejector in hand picks it as the ejector's target
        // (`EjectorTargetHandler`).
        if hand == Hand::MainHand && player.sneaking && item.as_ref().is_some_and(|i| i.id == "create:weighted_ejector") {
            if let Some(b) = block {
                self.ejector_aim.insert(player.id, state::key(&b));
                player.send_action_bar("§6Ejector target set: place the ejector in line with it");
                return Outcome::Cancel;
            }
        }
        // A crafting blueprint hangs on the side it is used on.
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == crate::blueprint::ITEM) {
            if let (Some(b), Some(face)) = (block, server::clicked().map(|c| c.face)) {
                if self.first_use(player.id) {
                    crate::blueprint::hang(&player, b, face);
                }
                return Outcome::Cancel;
            }
        }
        // A picked-up minecart contraption goes back onto a rail.
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == crate::cart::ITEM) {
            if let Some(b) = block {
                if self.first_use(player.id) {
                    crate::cart::place(self, &player, b, item.as_ref().unwrap());
                }
            }
            return Outcome::Cancel;
        }
        // Sneak-using track lays a run between two clicked places.
        if hand == Hand::MainHand && player.sneaking && item.as_ref().is_some_and(|i| i.id == crate::train::TRACK) {
            if let Some(b) = block {
                if self.first_use(player.id) {
                    let face = server::clicked().map(|c| c.face);
                    crate::train::lay_track(self, &player, b, face);
                }
                return Outcome::Cancel;
            }
        }
        // Railway casing on a station's track makes a bogey; the wrench switches its size.
        if hand == Hand::MainHand {
            if let Some(b) = block {
                let id = item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
                let target = world::id(&there);
                let on_track = target == crate::train::TRACK || (id == WRENCH && matches!(target, crate::train::BOGEY | crate::train::LARGE_BOGEY));
                if matches!(id, crate::train::CASING | WRENCH) && on_track {
                    if self.first_use(player.id) && crate::train::track_clicked(self, &player, b, id) {
                        return Outcome::Cancel;
                    }
                    if id == crate::train::CASING {
                        return Outcome::Cancel;
                    }
                }
            }
        }
        // A schedule used in the air opens its editor; on a station, the train there takes it.
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == crate::train::SCHEDULE) {
            if self.first_use(player.id) {
                let held = item.as_ref().unwrap();
                match block {
                    Some(b) if world::id(&there) == crate::train::STATION => crate::train::hand_schedule(self, &player, state::key(&b), held),
                    Some(_) => return Outcome::Allow,
                    None => {
                        if let Some(id) = crate::train::schedule_form(&player, held) {
                            self.schedule_forms.insert(id);
                        }
                    }
                }
            }
            return Outcome::Cancel;
        }
        // A package used in the air opens when sneaking, and is thrown otherwise.
        if hand == Hand::MainHand && block.is_none() && item.as_ref().is_some_and(|i| i.id == crate::packages::PACKAGE) {
            if self.first_use(player.id) {
                if player.sneaking {
                    crate::packages::open(&player, item.as_ref().unwrap());
                } else {
                    crate::packages::throw(&player, item.as_ref().unwrap());
                }
            }
            return Outcome::Cancel;
        }
        // Schematics: the quill marks corners and saves, the table writes empty schematics,
        // a schematic is set down on a block, and the cannon takes schematics and gunpowder.
        if hand == Hand::MainHand {
            let hid = item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
            if world::id(&there) == crate::schematic::CANNON {
                let k = state::key(&block.unwrap());
                if self.first_use(player.id) && crate::schematic::use_cannon(self, &player, k) {
                    return Outcome::Cancel;
                }
            } else if world::id(&there) == crate::schematic::TABLE && hid == crate::schematic::EMPTY {
                if self.first_use(player.id) {
                    crate::schematic::table(self, &player);
                }
                return Outcome::Cancel;
            } else if hid == crate::schematic::QUILL {
                if self.first_use(player.id) {
                    match block {
                        Some(b) => crate::schematic::quill_on(self, &player, b),
                        None => crate::schematic::quill_air(self, &player),
                    }
                }
                return Outcome::Cancel;
            } else if hid == crate::schematic::SCHEMATIC {
                if let Some(b) = block {
                    let face = server::clicked().map(|c| c.face).or_else(|| player.target_block(8.0).map(|t| t.face)).unwrap_or(Direction::Up);
                    if self.first_use(player.id) {
                        crate::schematic::deploy(&player, b, face);
                    }
                    return Outcome::Cancel;
                }
            }
        }
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == crate::clipboard::CLIPBOARD) {
            if self.first_use(player.id) {
                let used = block.map(|b| state::key(&b)).is_some_and(|k| crate::clipboard::use_on(self, &player, &k));
                if !used && block.is_none() {
                    crate::clipboard::open(self, &player);
                }
            }
            return Outcome::Cancel;
        }
        if hand == Hand::MainHand && block.is_none() && item.as_ref().is_some_and(|i| i.id == crate::attrfilter::ATTRIBUTE_FILTER) {
            if self.first_use(player.id) {
                crate::attrfilter::open(self, &player);
            }
            return Outcome::Cancel;
        }
        if hand == Hand::MainHand && block.is_none() && item.as_ref().is_some_and(|i| i.id == crate::filter::FILTER) {
            if self.first_use(player.id) {
                crate::filter::open(self, &player);
            }
            return Outcome::Cancel;
        }
        if let Some(b) = block.filter(|_| hand == Hand::MainHand && world::id(&there) == crate::controller::LECTERN) {
            if self.first_use(player.id) {
                crate::controller::use_lectern(self, &player, b);
            }
            return Outcome::Cancel;
        }
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == crate::controller::CONTROLLER) {
            if let (Some(b), Some(st)) = (block, item.as_ref()) {
                if !player.sneaking && crate::controller::put_on_lectern(&player, st, b) {
                    return Outcome::Cancel;
                }
            }
            if self.first_use(player.id) {
                let on_link = block.map(|b| state::key(&b)).is_some_and(|k| crate::controller::use_on_link(self, &player, &k));
                if !on_link {
                    crate::controller::toggle(self, &player);
                }
            }
            return Outcome::Cancel;
        }
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| crate::diving::is_tank(&i.id)) {
            if let (Some(b), Some(st)) = (block, item.as_ref()) {
                let face = server::clicked().map(|c| c.face).or_else(|| player.target_block(8.0).map(|t| t.face)).unwrap_or(Direction::Up);
                if self.first_use(player.id) && crate::diving::set_down(self, &player, st, b, face) {
                    return Outcome::Cancel;
                }
            }
        }
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == crate::symmetry::WAND) {
            if self.first_use(player.id) {
                match (block, server::clicked()) {
                    (Some(b), Some(cl)) => crate::symmetry::use_on(&player, b, cl.face),
                    (Some(b), None) => match player.target_block(8.0) {
                        Some(t) => crate::symmetry::use_on(&player, b, t.face),
                        None => crate::symmetry::use_on(&player, b, Direction::Up),
                    },
                    (None, _) => crate::symmetry::use_air(self, &player),
                }
            }
            return Outcome::Cancel;
        }
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == crate::cannon::CANNON) {
            if self.first_use(player.id) {
                crate::cannon::fire(self, &player);
            }
            return Outcome::Cancel;
        }
        // Nuggets of experience (`ExperienceNuggetItem.use`): 3 experience each; sneaking
        // uses the whole stack.
        if hand == Hand::MainHand && item.as_ref().is_some_and(|i| i.id == "create:experience_nugget") {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            let n = if player.sneaking { item.as_ref().map(|i| i.count as u32).unwrap_or(1) } else { 1 };
            server::take_item(player.id, "create:experience_nugget", n);
            server::give_experience(player.id, 3 * n as i32);
            server::play_sound("minecraft:entity.experience_orb.pickup", player.location, 0.3, 1.0, None);
            return Outcome::Cancel;
        }
        let Some(pos) = block else { return Outcome::Allow };
        if hand != Hand::MainHand {
            return Outcome::Allow;
        }
        let k = state::key(&pos);
        let held = item.as_ref().map(|i| i.id.as_str()).unwrap_or("");
        // Super glue, and slime on chassis.
        let chassis = matches!(world::id(&there), crate::contraption::LINEAR | crate::contraption::SECONDARY | crate::contraption::RADIAL);
        if crate::bearing::is_bearing(world::id(&there)) && held.is_empty() && self.bearings.get(&k).is_some_and(|b| b.windmill || (b.clock && player.sneaking)) {
            if self.first_use(player.id) {
                crate::bearing::interact(self, &player, k, held);
            }
            return Outcome::Cancel;
        }
        if held == crate::display::LINK && !player.sneaking && crate::display::choose(self, &player, pos) {
            return Outcome::Cancel;
        }
        if held.is_empty() && !player.sneaking && world::id(&there) == crate::train::STATION {
            if self.first_use(player.id) {
                if let Some(id) = crate::train::form(self, &player, &k) {
                    self.station_forms.insert(id, k);
                }
            }
            return Outcome::Cancel;
        }
        if held.is_empty() && !player.sneaking && world::id(&there) == crate::display::LINK {
            if self.first_use(player.id) {
                if let Some(id) = crate::display::form(self, &player, &k) {
                    self.link_forms.insert(id, k);
                }
            }
            return Outcome::Cancel;
        }
        if held.is_empty() && !player.sneaking && world::id(&there) == crate::cart::ASSEMBLER {
            if self.first_use(player.id) {
                crate::cart::interact(self, &player, k);
            }
            return Outcome::Cancel;
        }
        if held.is_empty() && !player.sneaking && matches!(world::id(&there), crate::elevator::PULLEY | crate::elevator::FLOOR) {
            if self.first_use(player.id) {
                if world::id(&there) == crate::elevator::PULLEY {
                    crate::elevator::clicked(self, &player, k);
                } else if !crate::elevator::call(self, pos) {
                    server::send_action_bar(player.id, "§6Elevator Contact§7: §cno cabin runs along this wall");
                }
            }
            return Outcome::Cancel;
        }
        if (held.ends_with("_dye") || held == "minecraft:shears") && crate::bearing::dye_sail(&player, pos, &there, held) {
            return Outcome::Cancel;
        }
        if held == crate::contraption::GLUE || (chassis && (held.is_empty() || held == "minecraft:slime_ball")) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if crate::contraption::interact(self, &player, k, &there, held) {
                return Outcome::Cancel;
            }
        }

        // The arm item picks the points of the arm about to be placed.
        if held == crate::arm::ARM && !player.sneaking {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if crate::arm::select(self, &player, k) {
                return Outcome::Cancel;
            }
            self.last_use.remove(&player.id);
        }

        if self.parts.contains_key(&k) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            let kind = self.parts[&k].part.kind;
            if held == crate::belt::CONNECTOR && kind == Kind::Shaft {
                crate::belt::use_connector(self, &player, k);
                return Outcome::Cancel;
            }
            if Part::new(kind, Orient::Fixed).is_belt() {
                // A wrench does not turn a belt; sneaking with one takes it apart.
                if held == WRENCH {
                    if player.sneaking {
                        server::break_block(pos, true);
                        self.remove_part(k);
                    } else {
                        crate::belt::uncase(self, k);
                    }
                    return Outcome::Cancel;
                }
                if crate::belt::interact(self, &player, k, item.as_ref()) {
                    return Outcome::Cancel;
                }
                return Outcome::Allow;
            }
            if kind == Kind::Crafter && !player.sneaking {
                if held == WRENCH {
                    crate::crafter::wrench(self, &player, k);
                } else {
                    crate::crafter::interact(self, &player, k, item.as_ref());
                }
                return Outcome::Cancel;
            }
            if held == WRENCH {
                return self.wrench(&player, k);
            }
            match kind {
                Kind::HandCrank => {
                    self.turn_crank(&player, k);
                    return Outcome::Cancel;
                }
                Kind::ValveHandle(colour) => {
                    // `ValveHandleBlock.clicked`: a dye of another colour recolours it (the dye
                    // is kept), otherwise it turns.
                    let dyed = held.strip_suffix("_dye").and_then(|c| crate::kinetics::DYES.iter().position(|d| format!("minecraft:{d}") == c)).map(|i| i as u8 + 1);
                    if let Some(to) = dyed.filter(|to| *to != colour) {
                        let next = Part::new(Kind::ValveHandle(to), self.parts[&k].part.orient);
                        if server::set_block(state::block_pos(&k), &blocks::block_id(next)).is_ok() {
                            let st = std::mem::take(&mut self.parts.get_mut(&k).unwrap().st);
                            self.forget(k);
                            self.add_part(k, next, st);
                        }
                        return Outcome::Cancel;
                    }
                    self.turn_valve(&player, k);
                    return Outcome::Cancel;
                }
                Kind::CreativeMotor | Kind::SpeedController => {
                    self.motor_form(&player, k);
                    return Outcome::Cancel;
                }
                Kind::SequencedGearshift if item.is_none() => {
                    if let Some(s) = self.sequencers.get(&k) {
                        if let Ok(id) = crate::sequencer::form(&player, s) {
                            self.seq_forms.insert(id, k);
                        }
                    }
                    return Outcome::Cancel;
                }
                Kind::Deployer => {
                    crate::deployer::use_deployer(self, &player, k, item);
                    return Outcome::Cancel;
                }
                Kind::Ejector => {
                    let taken = crate::deployer::use_depot(self, &player, k, item.clone());
                    if !taken && item.is_none() {
                        let e = self.ejectors.get(&k).cloned().unwrap_or_default();
                        if let Ok(id) = crate::ejector::form(&player, &e) {
                            self.ejector_forms.insert(id, k);
                        }
                    }
                    return Outcome::Cancel;
                }
                Kind::Arm if item.is_none() => {
                    let a = self.arms.get(&k).cloned().unwrap_or_default();
                    if let Ok(id) = crate::arm::form(&player, &a) {
                        self.arm_forms.insert(id, k);
                    }
                    return Outcome::Cancel;
                }
                Kind::Millstone if item.is_none() => {
                    machines::millstone_take(self, &player, k);
                    return Outcome::Cancel;
                }
                // Casing on a bare shaft or cogwheel encases it (Create's `EncasingHandler`).
                k2 if blocks::encase(k2, held).is_some() && !(held == blocks::GIRDER && self.parts[&k].part.rotation_axis() == crate::kinetics::Axis::Y) => {
                    let part = self.parts[&k].part;
                    let encased = Part::new(blocks::encase(k2, held).unwrap(), part.orient);
                    if server::set_block(pos, &blocks::block_id(encased)).is_ok() {
                        if player.game_mode != GameMode::Creative {
                            server::take_item(player.id, held, 1);
                        }
                        self.parts.set_part(&k, encased);
                        state::save(&k, encased, &self.parts[&k].st);
                        server::play_sound("minecraft:block.wood.place", pos.center(), 1.0, 1.0, None);
                    }
                    return Outcome::Cancel;
                }
                _ => {}
            }
            return Outcome::Allow;
        }

        // Basins and blaze burners.
        let here_id = world::id(&there);
        if here_id == crate::tunnel::BRASS_TUNNEL {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if !crate::tunnel::use_tunnel(self, &player, k, crate::filter::filter_string(item.as_ref()).as_deref()) {
                if let Some(t) = self.tunnels.get(&k) {
                    if let Ok(id) = crate::tunnel::form(&player, t) {
                        self.tunnel_forms.insert(id, k);
                    }
                }
            }
            return Outcome::Cancel;
        }
        if matches!(here_id, crate::whistle::WHISTLE | crate::whistle::EXTENSION) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if crate::whistle::interact(self, &player, k, held, held == WRENCH) {
                return Outcome::Cancel;
            }
        }
        if crate::toolbox::is_toolbox(here_id) && held.ends_with("_dye") && self.first_use(player.id) && crate::toolbox::dye(self, &player, k, held) {
            return Outcome::Cancel;
        }
        if crate::seat::is_seat(here_id) && crate::seat::interact(self, &player, k, held) {
            return Outcome::Cancel;
        }
        if here_id == crate::nixie::NIXIE && crate::nixie::interact(self, &player, k, item.as_ref()) {
            return Outcome::Cancel;
        }
        if crate::redstone::is_gadget(here_id) && self.gadgets.contains_key(&k) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if held != WRENCH {
                let fheld = crate::filter::filter_string(item.as_ref()).unwrap_or_default();
                if crate::redstone::interact(self, &player, k, &fheld).is_some() {
                    if let Some(id) = crate::redstone::form(self, &player, &k) {
                        self.switch_forms.insert(id, k);
                    }
                }
                return Outcome::Cancel;
            }
        }
        if here_id == crate::chute::SMART_CHUTE {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if crate::chute::set_filter(self, &player, k, crate::filter::filter_string(item.as_ref()).as_deref()) {
                return Outcome::Cancel;
            }
        }
        if crate::funnel::is_funnel(here_id) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if held == WRENCH {
                crate::funnel::wrench(self, &player, k);
                return Outcome::Cancel;
            }
            if crate::funnel::set_filter(self, &player, k, crate::filter::filter_string(item.as_ref()).as_deref()) {
                return Outcome::Cancel;
            }
        }
        // Pipes: copper casing encases one, the wrench opens and shuts an encased pipe's face
        // towards the player, and a smart pipe takes the fluid of the item used on it.
        if matches!(here_id, crate::fluids::PIPE | crate::fluids::GLASS_PIPE | crate::fluids::ENCASED_PIPE | crate::fluids::SMART_PIPE) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if crate::fluids::use_pipe(self, &player, k, held) {
                return Outcome::Cancel;
            }
        }
        // Fluid tanks, spouts and item drains: buckets and bottles pour in or fill up.
        if matches!(here_id, crate::fluids::TANK | crate::fluids::SPOUT | crate::fluids::DRAIN) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            let full = item.as_ref().map(crate::assembly::id_of).unwrap_or_default();
            if crate::fluids::use_holder(self, &player, k, &full) {
                return Outcome::Cancel;
            }
            if here_id == crate::fluids::DRAIN && crate::deployer::use_depot(self, &player, k, item.clone()) {
                return Outcome::Cancel;
            }
        }
        if here_id == crate::deployer::DEPOT {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            if crate::deployer::use_depot(self, &player, k, item.clone()) {
                return Outcome::Cancel;
            }
        }
        if here_id == crate::processing::BASIN || crate::processing::is_burner(here_id) {
            if !self.first_use(player.id) {
                return Outcome::Cancel;
            }
            let used = if here_id == crate::processing::BASIN {
                crate::processing::use_basin(self, &player, k, held)
            } else {
                crate::processing::use_burner(self, &player, k, held)
            };
            if used {
                return Outcome::Cancel;
            }
        }
        // Item application: alloy on a stripped log makes andesite casing.
        if !held.is_empty() {
            if let Some(result) = crate::recipes::item_application(here_id, held) {
                if !self.first_use(player.id) {
                    return Outcome::Cancel;
                }
                if server::set_block(pos, result).is_ok() {
                    if player.game_mode != GameMode::Creative {
                        server::take_item(player.id, held, 1);
                    }
                    server::play_sound("minecraft:block.wood.place", pos.center(), 1.0, 1.0, None);
                    let _ = server::spawn_particle("minecraft:happy_villager", pos.center(), 6, Vec3::new(0.4, 0.4, 0.4), 0.0, None);
                }
                return Outcome::Cancel;
            }
        }
        Outcome::Allow
        })();
        if let (Some((k, _)), false, Outcome::Cancel, Hand::MainHand) = (clicked, held_on, out, hand) {
            self.click_last.insert(id, (k, held, now));
        }
        out
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        let Some((form, response)) = panels::filled(&player, form, response) else { return Outcome::Allow };
        if let Some(press) = self.panels.answered(&player, form, &response) {
            match self.screens.remove(&player.id) {
                _ if press == panels::Press::Closed => {}
                Some(Open::Stock { ticker, shown, amount }) => crate::logistics::stock_pressed(self, &player, ticker, &shown, amount, press),
                Some(Open::Attributes(s)) => crate::attrfilter::pressed(self, &player, s, press),
                None => {}
            }
            return Outcome::Allow;
        }
        if self.quill_forms.remove(&form).is_some() {
            if let FormResponse::Values(values) = response {
                if let Some(FormValue::Text(name)) = values.into_iter().next() {
                    match crate::schematic::save_selection(self, &player, &name) {
                        Ok(n) => player.send_message(&format!("§6Schematic saved§7: {n} blocks. Write it onto an empty schematic at a schematic table.")),
                        Err(e) => player.send_message(&format!("§c{e}")),
                    }
                }
            }
            return Outcome::Allow;
        }
        if let Some(list) = self.table_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                if let Some(FormValue::Choice(i)) = values.into_iter().next() {
                    if let Some(name) = list.get(i as usize) {
                        crate::schematic::write(&player, name);
                    }
                }
            }
            return Outcome::Allow;
        }
        if let Some(id) = self.blueprint_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                crate::blueprint::form(&player, id, values);
            }
            return Outcome::Allow;
        }
        if self.clipboard_forms.remove(&form).is_some() {
            if let FormResponse::Values(values) = response {
                crate::clipboard::form(&player, values);
            }
            return Outcome::Allow;
        }
        if self.wand_forms.remove(&form).is_some() {
            if let FormResponse::Values(values) = response {
                crate::symmetry::form(&player, values);
            }
            return Outcome::Allow;
        }
        if self.schedule_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                crate::train::write_schedule(&player, values);
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.station_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                crate::train::set_form(self, &player, k, values);
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.tunnel_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                if let Some(FormValue::Choice(i)) = values.into_iter().find(|v| matches!(v, FormValue::Choice(_))) {
                    crate::tunnel::set_mode(self, k, i);
                }
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.arm_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                if let Some(FormValue::Choice(i)) = values.into_iter().find(|v| matches!(v, FormValue::Choice(_))) {
                    crate::arm::set_mode(self, k, i);
                }
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.ejector_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                let n: Vec<f64> = values.into_iter().filter_map(|v| if let FormValue::Number(n) = v { Some(n as f64) } else { None }).collect();
                if n.len() == 2 {
                    crate::ejector::set_target(self, k, n[0].round() as i32, n[1].round() as i32);
                }
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.link_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                crate::display::set_form(self, k, values);
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.chassis_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                if let Some(FormValue::Number(n)) = values.first() {
                    crate::contraption::range_form(self, k, *n);
                }
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.switch_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                crate::redstone::set_form(self, k, values);
            }
            return Outcome::Allow;
        }
        if let Some(k) = self.seq_forms.remove(&form) {
            if let FormResponse::Values(values) = response {
                crate::sequencer::set_program(self, k, values);
            }
            return Outcome::Allow;
        }
        let Some(k) = self.motor_forms.remove(&form) else { return Outcome::Allow };
        if let FormResponse::Values(values) = response {
            for v in values {
                if let FormValue::Number(n) = v {
                    if let Some(e) = self.parts.get_mut(&k) {
                        e.st.motor_speed = (n.round() as i32).clamp(-256, 256);
                        state::save(&k, e.part, &e.st);
                        self.dirty.insert(k);
                    }
                }
            }
        }
        Outcome::Allow
    }

    fn on_item_release(&mut self, player: Player, item: ItemStack, hand: Hand, ticks: u32, finished: bool) -> Outcome {
        crate::sandpaper::release(&player, &item, hand, ticks, finished);
        Outcome::Allow
    }

    fn on_structure_click(&mut self, player: Player, click: StructureClick) -> Outcome {
        if crate::contraption::click_moving(&player, &click) {
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let CommandSender::Player(p) = sender else {
            // (The end of a look test comes from the console.)
            if let Some(said) = crate::rig::console(self, &args) {
                server::reply(&said);
                return Outcome::Allow;
            }
            server::reply(&format!("Create: {} kinetic parts, {} turning", self.parts.len(), self.speed.values().filter(|s| **s != 0.0).count()));
            return Outcome::Allow;
        };
        if p.has_permission(GIVE_PERMISSION)
            && let Some(said) = crate::rig::command(self, &p, &args)
        {
            server::reply(&said);
            return Outcome::Allow;
        }
        match args.first().map(String::as_str) {
            Some("valve") if args.len() == 2 => {
                // `/create valve <degrees>`: the angle the valve handle looked at turns per use
                // (its value box, -180 to 180; negative turns the other way).
                let angle = args[1].parse::<i32>().ok().filter(|a| *a != 0 && a.abs() <= 180);
                let at = world::looked_at(&p, 8.0).map(|b| state::key(&b));
                let ok = match (angle, at) {
                    (Some(a), Some(k)) if self.parts.get(&k).is_some_and(|e| matches!(e.part.kind, Kind::ValveHandle(_))) => {
                        let e = self.parts.get_mut(&k).unwrap();
                        e.st.motor_speed = a;
                        state::save(&k, e.part, &e.st);
                        true
                    }
                    _ => false,
                };
                server::reply(if ok { "Valve handle updated." } else { "§cLook at a valve handle and specify an angle between -180 and 180." });
                return Outcome::Allow;
            }
            Some("link") if args.len() >= 5 => {
                // `/create link <x> <y> <z> <text...>`: a display link's text (its form's text
                // field), which is also the objective a scoreboard source shows.
                let n = crate::rig::numbers(&p, &args[1..4]);
                let ok = n.len() == 3 && {
                    let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                    crate::display::set_text(self, k, &args[4..].join(" "))
                };
                server::reply(if ok { "Display link updated." } else { "§cNo display link found there." });
                return Outcome::Allow;
            }
            Some("controller") if args.len() == 6 && args[1] == "bind" => {
                // `/create controller bind <button 0-5> <x> <y> <z>`: binds a button of the
                // held controller to a link's frequency, for operators.
                let n: Vec<i32> = args[2..].iter().filter_map(|a| a.parse().ok()).collect();
                let k = state::key(&BlockPos::in_dimension(p.location.dimension, n.get(1).copied().unwrap_or(0), n.get(2).copied().unwrap_or(0), n.get(3).copied().unwrap_or(0)));
                let ok = n.len() == 4 && crate::redstone::frequency_of(self, &k).is_some_and(|f| crate::controller::bind(&p, n[0] as usize, f));
                server::reply(if ok { "Button bound." } else { "§cHold a linked controller and specify a button (0-5) and redstone link coordinates." });
                return Outcome::Allow;
            }
            Some("filter") if args.len() >= 2 && matches!(args[1].as_str(), "allow" | "deny") => {
                // `/create filter allow|deny <item>...`: the filter screen's list, for operators.
                let ok = crate::filter::set_list(&p, args[1] == "deny", &args[2..]);
                server::reply(if ok { "Filter updated." } else { "§cHold a filter." });
                return Outcome::Allow;
            }
            Some("attributes") if args.len() >= 2 => {
                // `/create attributes any|all|deny <attr>...`: the attribute filter's screen, for operators.
                let ok = crate::attrfilter::set(&p, &args[1], &args[2..]);
                server::reply(if ok { "Attribute filter updated." } else { "§cHold an attribute filter." });
                return Outcome::Allow;
            }
            Some("clipboard") if args.len() >= 2 => {
                // `/create clipboard <entry>;<entry>...` (a leading `+` ticks one): the
                // clipboard's form, for operators.
                let line = args[1..].join(" ");
                let entries = line.split(';').filter(|e| !e.trim().is_empty()).map(|e| (e.trim().starts_with('+'), e.trim().trim_start_matches('+').to_string())).collect();
                let ok = crate::clipboard::write(&p, entries);
                server::reply(if ok { "Clipboard updated." } else { "§cHold a clipboard." });
                return Outcome::Allow;
            }
            Some("schematic") if args.len() >= 3 && matches!(args[1].as_str(), "save" | "write") => {
                // `/create schematic save <name>` (the quill's form) and `write <name>` (the
                // table's), for operators.
                let name = args[2..].join(" ");
                let msg = if args[1] == "save" {
                    match crate::schematic::save_selection(self, &p, &name) {
                        Ok(n) => format!("Saved {n} blocks."),
                        Err(e) => format!("§c{e}"),
                    }
                } else if crate::schematic::write(&p, &name) {
                    "Schematic written.".to_string()
                } else {
                    "§cHold an empty schematic and specify a saved schematic name.".to_string()
                };
                server::reply(&msg);
                return Outcome::Allow;
            }
            Some("address") if args.len() >= 5 => {
                // `/create address <x> <y> <z> <address>`: a packager's address, where it has
                // no sign.
                let n = crate::rig::numbers(&p, &args[1..4]);
                let addr = args[4..].join(" ");
                let ok = p.has_permission(GIVE_PERMISSION) && n.len() == 3 && {
                    let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                    crate::packages::set_address(self, k, &addr) || crate::logistics::set_address(self, &k, &addr) || crate::chainconv::set_address(self, &k, &addr)
                };
                server::reply(if ok { "Address updated." } else { "§cNo packager, stock ticker, or requester found there." });
                return Outcome::Allow;
            }
            Some("cannon") if args.len() == 6 && args[4] == "replace" => {
                // `/create cannon <x> <y> <z> replace <none|solid|any|empty>`
                let n = crate::rig::numbers(&p, &args[1..4]);
                if !p.has_permission(GIVE_PERMISSION) || n.len() != 3 {
                    return Outcome::Allow;
                }
                let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                let ok = crate::schematic::set_replace(self, &k, &args[5]);
                server::reply(if ok { "Replace mode updated." } else { "§cNo schematicannon found there, or invalid replace mode." });
                return Outcome::Allow;
            }
            Some("shop") if args.len() == 6 => {
                // `/create shop <x> <y> <z> <item>*<n> <price>*<n>`
                let n = crate::rig::numbers(&p, &args[1..4]);
                if !p.has_permission(GIVE_PERMISSION) || n.len() != 3 {
                    return Outcome::Allow;
                }
                let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                let split = |s: &str| {
                    let (id, c) = s.rsplit_once('*').unwrap_or((s, "1"));
                    (id.to_string(), c.parse::<u32>().unwrap_or(1))
                };
                let ((item, count), (price, cost)) = (split(&args[4]), split(&args[5]));
                crate::shops::set(self, &k, &p.name, &item, count, &price, cost);
                server::reply("Shop updated.");
                return Outcome::Allow;
            }
            Some("gauge") if args.len() >= 5 => {
                // `/create gauge <x> <y> <z> <item>*<target> [per <n>] [recipe <item>*<n>,...]`
                let n = crate::rig::numbers(&p, &args[1..4]);
                if !p.has_permission(GIVE_PERMISSION) || n.len() != 3 {
                    return Outcome::Allow;
                }
                let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                let ok = crate::logistics::set_gauge(self, &k, &args[4..]);
                server::reply(if ok { "Factory gauge updated." } else { "§cNo factory gauge found there." });
                return Outcome::Allow;
            }
            Some("delay") if args.len() == 5 => {
                // `/create delay <x> <y> <z> <ticks>`: a brass diode's delay.
                let n = crate::rig::numbers(&p, &args[1..5]);
                if !p.has_permission(GIVE_PERMISSION) || n.len() != 4 {
                    return Outcome::Allow;
                }
                let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                let ok = crate::diodes::set_delay(self, &k, n[3].max(0) as u32);
                server::reply(if ok { "Delay updated." } else { "§cNo diode found there." });
                return Outcome::Allow;
            }
            Some("chain") if args.len() == 7 => {
                // `/create chain <x> <y> <z> <x> <y> <z>`: joins two chain conveyors.
                let n = crate::rig::numbers(&p, &args[1..7]);
                if !p.has_permission(GIVE_PERMISSION) || n.len() != 6 {
                    return Outcome::Allow;
                }
                let d = p.location.dimension;
                let a = state::key(&BlockPos::in_dimension(d, n[0], n[1], n[2]));
                let b = state::key(&BlockPos::in_dimension(d, n[3], n[4], n[5]));
                match crate::chainconv::connect(self, a, b) {
                    Ok(cost) => server::reply(&format!("Connected ({cost} chains).")),
                    Err(e) => server::reply(&format!("§c{e}")),
                }
                return Outcome::Allow;
            }
            Some(cmd @ ("network" | "requester")) if args.len() == 5 => {
                // `/create network <x> <y> <z> <net>` and `/create requester <x> <y> <z>
                // <item>*<count>,...`, for operators.
                let n = crate::rig::numbers(&p, &args[1..4]);
                let ok = p.has_permission(GIVE_PERMISSION) && n.len() == 3 && {
                    let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                    if cmd == "network" {
                        args[4].parse().is_ok_and(|net| crate::logistics::set_net(self, &k, net))
                    } else {
                        crate::logistics::set_order(self, &k, &args[4])
                    }
                };
                server::reply(if ok { "Updated." } else { "§cNo matching block found there." });
                return Outcome::Allow;
            }
            Some("blueprint") if args.len() >= 2 => {
                // `/create blueprint <9 items, comma-separated, - for empty>`: writes the
                // nearest crafting blueprint's recipe.
                let items: Vec<String> = args[1..].join(" ").split(',').map(|x| x.trim().to_string()).collect();
                let near = server::entities_near(p.location, 6.0).into_iter().find(crate::blueprint::is_blueprint);
                let r = near.map(|e| crate::blueprint::set(e.id, &items));
                server::reply(&match r {
                    Some(Some((r, n))) => format!("Blueprint set to {n} {r}."),
                    Some(None) => "§cNot a valid crafting recipe.".into(),
                    None => "§cNo crafting blueprint nearby.".into(),
                });
                return Outcome::Allow;
            }
            Some("writeschedule") if args.len() >= 3 => {
                // `/create writeschedule <wait> <station>,<station>...`: writes on the held schedule.
                let wait: u32 = args[1].parse().unwrap_or(5);
                let stops: Vec<String> = args[2..].join(" ").split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                server::reply(if crate::train::set_held_schedule(p.id, wait, &stops) { "Schedule updated." } else { "§cHold a train schedule." });
                return Outcome::Allow;
            }
            Some("packagefilter") if args.len() >= 2 => {
                // `/create packagefilter <address>`: the held package filter's address.
                let addr = args[1..].join(" ");
                let inv = server::inventory(p.id);
                let slot = (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == crate::packages::PACKAGE_FILTER));
                match slot {
                    Some(s) => {
                        let _ = server::set_slot(p.id, s, Some(&crate::packages::filter_stack(&addr)));
                        server::reply("Package filter updated.");
                    }
                    None => server::reply("§cHold a package filter."),
                }
                return Outcome::Allow;
            }
            Some("clock") if args.len() == 5 && args[1] == "show" => {
                // `/create clock show <x> <y> <z>`: a cuckoo clock puts on its show now.
                let n = crate::rig::numbers(&p, &args[2..]);
                let ok = p.has_permission(GIVE_PERMISSION)
                    && n.len() == 3
                    && crate::gadgets::start_show(self, state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2])));
                server::reply(if ok { "Cuckoo clock triggered." } else { "§cNo cuckoo clock found there." });
                return Outcome::Allow;
            }
            Some("mirror") if args.len() == 2 => {
                // `/create mirror <0-4>`: the wand form's choice of mirror, for operators.
                let ok = args[1].parse::<usize>().is_ok_and(|i| crate::symmetry::set_kind(&p, i));
                server::reply(if ok { "Mirror mode updated." } else { "§cHold a Wand of Symmetry with an active mirror and pass 0–4." });
                return Outcome::Allow;
            }
            Some("station") if args.len() >= 5 => {
                // `/create station <x> <y> <z> <what>`: what the station's form does, for
                // operators and command blocks.
                if !p.has_permission(GIVE_PERMISSION) {
                    server::reply("§cRequires the create.give permission.");
                    return Outcome::Allow;
                }
                let n = crate::rig::numbers(&p, &args[1..4]);
                if n.len() != 3 {
                    return Outcome::Cancel;
                }
                let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                server::reply(&crate::train::command(self, &p, k, &args[4..]));
            }
            Some("give") => {
                if !p.has_permission(GIVE_PERMISSION) {
                    server::reply("§cYou don't have permission to spawn Create items (requires create.give).");
                    return Outcome::Allow;
                }
                let kit: &[(&str, u8)] = &[
                    ("create:wrench", 1),
                    ("create:goggles", 1),
                    ("create:creative_motor", 2),
                    ("create:hand_crank", 2),
                    ("create:water_wheel", 4),
                    ("create:shaft", 32),
                    ("create:cogwheel", 16),
                    ("create:large_cogwheel", 8),
                    ("create:gearbox", 4),
                    ("create:clutch", 2),
                    ("create:gearshift", 2),
                    ("create:millstone", 2),
                    ("create:mechanical_press", 2),
                    ("create:encased_fan", 2),
                    ("create:mechanical_drill", 2),
                    ("create:mechanical_saw", 2),
                    ("create:speedometer", 1),
                    ("create:stressometer", 1),
                    ("create:andesite_casing", 16),
                    ("create:crushing_wheel", 2),
                    ("create:mechanical_mixer", 1),
                    ("create:basin", 2),
                    ("create:blaze_burner", 1),
                    ("create:blaze_cake", 4),
                    ("create:whisk", 1),
                    ("create:deployer", 2),
                    ("create:depot", 2),
                    ("create:sand_paper", 1),
                    ("create:chute", 8),
                    ("create:smart_chute", 2),
                    ("create:encased_chain_drive", 4),
                    ("create:adjustable_chain_gearshift", 1),
                    ("create:brass_casing", 4),
                    ("create:andesite_funnel", 4),
                    ("create:weighted_ejector", 2),
                    ("create:belt_connector", 8),
                    ("create:item_vault", 8),
                    ("create:brass_funnel", 4),
                    ("create:mechanical_arm", 2),
                    ("create:brass_casing", 8),
                    ("create:andesite_tunnel", 4),
                    ("create:brass_tunnel", 4),
                    ("create:fluid_pipe", 16),
                    ("create:mechanical_pump", 2),
                    ("create:fluid_tank", 8),
                    ("create:spout", 1),
                    ("create:item_drain", 1),
                    ("create:fluid_valve", 2),
                    ("create:smart_fluid_pipe", 2),
                    ("create:copper_casing", 4),
                    ("create:hose_pulley", 1),
                    ("create:steam_engine", 2),
                    ("create:rotation_speed_controller", 1),
                    ("create:sequenced_gearshift", 1),
                    ("create:turntable", 1),
                    ("create:mechanical_crafter", 9),
                    ("create:crafter_slot_cover", 4),
                ];
                for (item, n) in kit {
                    let _ = p.give(item, *n);
                }
                server::reply("§6Gave Create starter kit. Equip Engineer's Goggles to inspect speed and stress.");
            }
            Some("info") if args.len() == 4 => {
                let n = crate::rig::numbers(&p, &args[1..]);
                if n.len() != 3 {
                    return Outcome::Cancel;
                }
                let k = state::key(&BlockPos::in_dimension(p.location.dimension, n[0], n[1], n[2]));
                match self.parts.get(&k) {
                    Some(e) => {
                        let extra = crate::diving::describe(self, &k).or_else(|| crate::gadgets::describe_clock(self, &k)).or_else(|| crate::chainconv::describe(self, &k)).or_else(|| crate::interfaces::describe(self, &k)).map(|s| format!(" §7| {s}")).unwrap_or_default();
                        server::reply(&format!("{}{extra}", self.describe(&k, e, true)))
                    }
                    None => server::reply(&self.describe_other(&k)),
                }
            }
            Some("info") | None => match world::looked_at(&p, 8.0) {
                Some(pos) => {
                    let k = state::key(&pos);
                    match self.parts.get(&k) {
                        Some(e) => server::reply(&self.describe(&k, e, true)),
                        None => server::reply(&self.describe_other(&k)),
                    }
                }
                None => server::reply("§7Look at a Create block to inspect it."),
            },
            Some(_) => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let last = args.last().map(String::as_str).unwrap_or("");
        (args.len() <= 1).then(|| ["give", "info"].iter().filter(|o| o.starts_with(last)).map(|o| o.to_string()).collect())
    }

    /// A chunk's entities came back: items a belt, depot or arm showed before they were put
    /// away with it are shown afresh, so the old ones go.
    fn on_chunk_load(&mut self, chunk: ChunkPos, _new: bool) -> Outcome {
        let inside = |p: Pos| p.x >> 4 == chunk.x && p.z >> 4 == chunk.z;
        let ours = self.depots.keys().chain(self.arms.keys()).any(|k| inside(k.1))
            || self.belts.iter().any(|(k, b)| b.segs.iter().any(|s| inside(*s)) || inside(k.1));
        if ours {
            crate::deployer::clear_stale_shown(&chunk);
        }
        crate::visuals::clear_stale(self, &chunk);
        crate::lost::land_loaded(self);
        crate::rides::land_loaded(self);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.last_use.remove(&player.id);
        self.panels.forget(player.id);
        self.screens.remove(&player.id);
        Outcome::Allow
    }
}

/// The changes of blocks that `changed` does something with: those of Create's own blocks, and a soul fire that
/// appears under a peculiar bell. All others Flint need not send, and may work out on several cores at once.
/// Those of Create's are asked about before they happen: when a blast takes several blocks of one vault or tank,
/// each goes while the others are still there, and what it held moves on into them. The world rarely changes them
/// by itself, so hardly anything waits for that.
fn heard() -> [ChangeRule; 3] {
    [
        ChangeRule::before(["create:*"]).with_turns(),
        ChangeRule::after(["create:*"]).with_turns(),
        ChangeRule::after(["minecraft:soul_fire", "minecraft:soul_campfire"]).with_turns().afterwards(),
    ]
}

/// `shifting_gears`: a large cogwheel set diagonally next to a small one on the same axis,
/// or a small one next to a large one, so that they mesh.
fn shifting_gears(k: &Key, pos: BlockPos, new: &str) {
    const SMALL: &str = "create:cogwheel";
    const LARGE: &str = "create:large_cogwheel";
    let id = world::id(new);
    let other = match id {
        SMALL => LARGE,
        LARGE => SMALL,
        _ => return,
    };
    let Some(axis) = world::prop(new, "axis").map(str::to_string) else { return };
    let (a, b): ((i32, i32, i32), (i32, i32, i32)) = match axis.as_str() {
        "x" => ((0, 1, 0), (0, 0, 1)),
        "y" => ((1, 0, 0), (0, 0, 1)),
        _ => ((1, 0, 0), (0, 1, 0)),
    };
    for (s, t) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        let at = pos.offset(a.0 * s + b.0 * t, a.1 * s + b.1 * t, a.2 * s + b.2 * t);
        let st = server::get_block(at);
        if world::id(&st) == other && world::prop(&st, "axis") == Some(axis.as_str()) {
            crate::advancements::note(k, "shifting_gears");
            return;
        }
    }
}

/// A valve handle's angle in degrees (kept in `motor_speed`; 0 means the starting 45°),
/// negative turning the other way.
pub fn valve_angle(st: &State) -> i32 {
    if st.motor_speed == 0 { 45 } else { st.motor_speed.clamp(-180, 180) }
}
