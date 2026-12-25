//! Where parts are and what machines hold, kept in the plugin's database so they survive
//! restarts. The world keeps the blocks; this keeps what a block entity would in Create.

use crate::blocks;
use crate::kinetics::{Part, Pos};
use crate::store::{self, Table};
use flint_plugin::prelude::*;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A part's place: dimension and position.
pub type Key = (u8, Pos);

/// What is known of places. Every tick looks up hundreds of them, for which the standard
/// library's hash (made to withstand chosen keys) is slow.
pub type KeyMap<T> = HashMap<Key, T, QuickHash>;
pub type QuickHash = BuildHasherDefault<PlaceHasher>;

/// A quick hash for places: few small numbers.
#[derive(Default)]
pub struct PlaceHasher(u64);

impl Hasher for PlaceHasher {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(*b as u64));
    }
    fn write_u8(&mut self, n: u8) {
        self.write_u64(n as u64);
    }
    fn write_i32(&mut self, n: i32) {
        self.write_u64(n as u32 as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn finish(&self) -> u64 {
        // (Maps go by the lowest and the highest bits: both are to depend on every number.)
        self.0 ^ self.0 >> 32
    }
}

pub fn dim_id(d: Dimension) -> u8 {
    dims::code(d)
}

pub fn dimension(id: u8) -> Dimension {
    dims::from_code(id)
}

pub fn key(b: &BlockPos) -> Key {
    (dim_id(b.dimension), Pos::new(b.x, b.y, b.z))
}

pub fn block_pos(k: &Key) -> BlockPos {
    BlockPos::in_dimension(dimension(k.0), k.1.x, k.1.y, k.1.z)
}

pub fn at(k: &Key, p: Pos) -> BlockPos {
    block_pos(&(k.0, p))
}

/// Some items: an id and how many.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stack {
    pub id: String,
    pub count: u32,
}

/// What a part remembers besides its block.
#[derive(Clone, Debug, Default)]
pub struct State {
    // Hand crank (`HandCrankBlockEntity`): ticks left turning, and which way.
    pub in_use: u32,
    pub backwards: bool,
    /// Creative motor: its RPM setting.
    pub motor_speed: i32,
    /// Water wheel: `flowScore`.
    pub flow: i32,
    /// Clutch and gearshift: redstone power.
    pub powered: bool,
    /// Adjustable chain gearshift: the redstone signal's strength.
    pub signal: u8,
    /// Chain drives: the axis their chain runs along (`CONNECTED_ALONG_FIRST_COORDINATE`).
    pub chain: Option<crate::kinetics::Axis>,
    // Millstone (`MillstoneBlockEntity`): one input slot, nine output slots, a timer.
    pub input: Option<Stack>,
    pub outputs: Vec<Stack>,
    pub timer: i32,
    // Press (`PressingBehaviour`).
    pub running: bool,
    pub run_ticks: i32,
    pub scan_cooldown: i32,
    // Drill and saw (`BlockBreakingKineticBlockEntity`).
    pub progress: i32,
    pub next_progress: i32,
    pub breaking: Option<Pos>,
    // Fan (`AirCurrent`): how far the air reaches, and what it passes through on the way
    // (one entry per block from the fan's face).
    pub fan_reach: f32,
    pub fan_path: Vec<Option<crate::recipes::FanKind>>,
    pub fan_check: i32,
    /// `world::nozzles_placed` when it was seen that no nozzle is in front.
    pub fan_bare: Option<u32>,
    // A shaft a steam engine drives (`PoweredShaftBlockEntity`): the engine's efficiency and
    // which way it turns the shaft. Worked out again from the boiler, so not saved.
    pub engine: f32,
    pub engine_dir: i8,
    /// A sequenced gearshift's modifier for the step it runs (0 while idle); set from its
    /// program, which the plugin keeps (`crate::sequencer`).
    pub seq_mod: i8,
    /// An encased cogwheel's shaft ends the wrench took out, as `Dir::bit`s.
    pub closed: u8,
}

fn stack_str(s: &Stack) -> String {
    format!("{}*{}", s.id, s.count)
}

fn parse_stack(s: &str) -> Option<Stack> {
    let (id, n) = s.rsplit_once('*')?;
    Some(Stack { id: id.to_string(), count: n.parse().ok()? })
}

/// The lasting part of a state, as text.
pub fn encode(st: &State) -> String {
    let mut parts = Vec::new();
    if st.motor_speed != 0 {
        parts.push(format!("m={}", st.motor_speed));
    }
    if let Some(i) = &st.input {
        parts.push(format!("i={}", stack_str(i)));
    }
    if !st.outputs.is_empty() {
        parts.push(format!("o={}", st.outputs.iter().map(stack_str).collect::<Vec<_>>().join(",")));
    }
    if st.timer != 0 {
        parts.push(format!("t={}", st.timer));
    }
    if let Some(a) = st.chain {
        parts.push(format!("c={}", a.name()));
    }
    if st.closed != 0 {
        parts.push(format!("x={}", st.closed));
    }
    parts.join(";")
}

pub fn decode(s: &str) -> State {
    let mut st = State::default();
    for field in s.split(';').filter(|f| !f.is_empty()) {
        let Some((k, v)) = field.split_once('=') else { continue };
        match k {
            "m" => st.motor_speed = v.parse().unwrap_or(16),
            "i" => st.input = parse_stack(v),
            "o" => st.outputs = v.split(',').filter_map(parse_stack).collect(),
            "t" => st.timer = v.parse().unwrap_or(0),
            "x" => st.closed = v.parse().unwrap_or(0),
            "c" => st.chain = crate::kinetics::Axis::ALL.into_iter().find(|a| a.name() == v),
            _ => {}
        }
    }
    st
}

pub fn init() -> Result<(), String> {
    db::batch(
        "CREATE TABLE IF NOT EXISTS parts (
            dim INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL,
            block TEXT NOT NULL, data TEXT NOT NULL DEFAULT '',
            PRIMARY KEY (dim, x, y, z)
        )",
    )
}

pub fn save(k: &Key, part: Part, st: &State) {
    store::put(Table::Parts, k, blocks::block_id(part), encode(st));
}

pub fn delete(k: &Key) {
    store::delete(Table::Parts, k);
}

pub fn load() -> Result<Vec<(Key, Part, State)>, String> {
    let rows = db::query("SELECT dim, x, y, z, block, data FROM parts", &[])?;
    let mut out = Vec::new();
    for r in &rows.rows {
        let n = |i: usize| r[i].as_i64().unwrap_or(0) as i32;
        let Some(part) = r[4].as_str().and_then(blocks::parse) else { continue };
        let k = (n(0) as u8, Pos::new(n(1), n(2), n(3)));
        out.push((k, part, decode(r[5].as_str().unwrap_or(""))));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_round_trips() {
        let st = State {
            motor_speed: -32,
            input: Some(Stack { id: "minecraft:wheat".into(), count: 3 }),
            outputs: vec![Stack { id: "create:wheat_flour".into(), count: 5 }, Stack { id: "minecraft:wheat_seeds".into(), count: 1 }],
            timer: 40,
            ..State::default()
        };
        let back = decode(&encode(&st));
        assert_eq!(back.motor_speed, -32);
        assert_eq!(back.input, st.input);
        assert_eq!(back.outputs, st.outputs);
        assert_eq!(back.timer, 40);
    }

    #[test]
    fn places_side_by_side_hash_apart() {
        let hash = |k: Key| std::hash::BuildHasher::hash_one(&QuickHash::default(), k);
        let mut low = std::collections::HashSet::new();
        let mut all = std::collections::HashSet::new();
        for x in -8..8 {
            for y in -64..-48 {
                for z in 100..116 {
                    let h = hash((0, Pos::new(x, y, z)));
                    low.insert(h & 0xfff);
                    all.insert(h);
                }
            }
        }
        // 4096 places: all differ, and by chance about 63% of the lowest 4096 slots are taken.
        assert_eq!(all.len(), 4096);
        assert!(low.len() > 2300, "{}", low.len());
    }
}
