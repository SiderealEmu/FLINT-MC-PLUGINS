//! The blocks of both sides of a gate. Whole chunks are read, a few in a tick, and kept while somebody looks.

use crate::gate::Cell;
use crate::view::{AIR, State};
use flint_plugin::{TemplateMirror, TemplateTurn, prelude::*};
use std::collections::HashMap;
use std::rc::Rc;

/// Four by four chunks of two dimensions.
const LAST: usize = 32;
/// So many chunks are kept at most.
const KEPT: usize = 320;
/// Those nobody asked for in so many ticks go.
const FORGOTTEN: u64 = 600;

/// Block states by number, the same for all worlds.
#[derive(Default)]
pub struct Names {
    names: Vec<String>,
    numbers: HashMap<String, State>,
    clear: Vec<bool>,
    turned: Vec<Option<State>>,
}

/// Blocks that fill their space and can still be seen through.
const GLASSY: [&str; 14] =
    ["glass", "leaves", "ice", "slime_block", "honey_block", "spawner", "barrier", "water", "copper_grate", "beacon", "vault", "nether_portal", "bubble_column", "light"];

fn id(state: &str) -> &str {
    state.split('[').next().unwrap_or(state)
}

fn is_clear(state: &str) -> bool {
    let name = id(state).trim_start_matches("minecraft:");
    if matches!(name, "packed_ice" | "blue_ice") {
        return false;
    }
    GLASSY.iter().any(|g| name.ends_with(g)) || server::get_block_info(state).is_none_or(|i| !i.full_cube)
}

impl Names {
    pub fn number(&mut self, name: &str) -> State {
        if self.names.is_empty() {
            self.add("minecraft:air", true);
        }
        // (All kinds of air are the same here.)
        if matches!(name, "minecraft:cave_air" | "minecraft:void_air") {
            return AIR;
        }
        if let Some(n) = self.numbers.get(name) {
            return *n;
        }
        self.add(name, is_clear(name))
    }

    fn add(&mut self, name: &str, clear: bool) -> State {
        let Ok(n) = State::try_from(self.names.len()) else { return AIR };
        self.names.push(name.to_string());
        self.numbers.insert(name.to_string(), n);
        self.clear.push(clear);
        n
    }

    pub fn name(&self, n: State) -> &str {
        self.names.get(usize::from(n)).map_or("minecraft:air", String::as_str)
    }

    pub fn clear(&self, n: State) -> bool {
        self.clear.get(usize::from(n)).copied().unwrap_or(true)
    }

    pub fn turned(&mut self, n: State, quarters: u8) -> State {
        let turn = match quarters % 4 {
            1 => TemplateTurn::Right,
            2 => TemplateTurn::Around,
            3 => TemplateTurn::Left,
            _ => return n,
        };
        let at = usize::from(n) * 4 + usize::from(quarters % 4);
        if let Some(Some(t)) = self.turned.get(at) {
            return *t;
        }
        // (Without properties there is nothing to turn.)
        if !self.name(n).contains('[') {
            self.keep_turned(at, n);
            return n;
        }
        let name = server::turned_block(self.name(n), turn, TemplateMirror::None).unwrap_or_else(|_| self.name(n).to_string());
        let t = self.number(&name);
        self.keep_turned(at, t);
        t
    }

    fn keep_turned(&mut self, at: usize, t: State) {
        if self.turned.len() <= at {
            self.turned.resize(at + 1, None);
        }
        self.turned[at] = Some(t);
    }
}

struct Chunk {
    min_y: i32,
    blocks: Vec<State>,
    light: Vec<u8>,
    /// When somebody last looked at it.
    used: std::cell::Cell<u64>,
}

type Key = (u8, i32, i32);

#[derive(Default)]
pub struct Land {
    pub names: Names,
    chunks: HashMap<Key, Option<Rc<Chunk>>>,
    /// The chunks looked at last, each in a place of its own: one looks at many blocks of the same few, one after the other.
    /// Empty after any change of `chunks`.
    last: [Option<(Key, Rc<Chunk>)>; LAST],
    /// Chunks somebody wants to see that have not been read.
    wanted: Vec<Key>,
    since: HashMap<u8, u64>,
    pub now: u64,
    /// Goes up when something changed that is kept here.
    pub edition: u64,
}

fn key(dim: u8, c: Cell) -> Key {
    (dim, c[0] >> 4, c[2] >> 4)
}

impl Land {
    fn chunk(&mut self, k: Key) -> Option<&Chunk> {
        let slot = (k.1 & 3 | (k.2 & 3) << 2 | i32::from(k.0 & 1) << 4) as usize;
        if self.last[slot].as_ref().is_none_or(|l| l.0 != k) {
            match self.chunks.get(&k) {
                Some(c) => {
                    let c = c.as_ref()?;
                    c.used.set(self.now);
                    self.last[slot] = Some((k, c.clone()));
                }
                None => {
                    if !self.wanted.contains(&k) {
                        self.wanted.push(k);
                    }
                    return None;
                }
            }
        }
        self.last[slot].as_ref().map(|l| &*l.1)
    }

    fn index(c: &Chunk, at: Cell) -> usize {
        ((at[0] & 15) | (at[2] & 15) << 4) as usize + (at[1] - c.min_y) as usize * 256
    }

    /// The block at a place. None: not read yet, or outside the world.
    pub fn at(&mut self, dim: u8, at: Cell) -> Option<State> {
        let c = self.chunk(key(dim, at))?;
        if at[1] < c.min_y {
            return None;
        }
        Some(c.blocks.get(Self::index(c, at)).copied().unwrap_or(AIR))
    }

    /// The light at a place: of blocks, of the sky.
    pub fn light(&mut self, dim: u8, at: Cell) -> (u8, u8) {
        let Some(c) = self.chunk(key(dim, at)) else { return (0, 0) };
        if at[1] < c.min_y {
            return (0, 0);
        }
        c.light.get(Self::index(c, at)).map_or((0, 15), |l| (l & 15, l >> 4))
    }

    fn read(&mut self, k: Key) {
        let chunk = server::read_chunk(ChunkPos { dimension: dims::from_code(k.0), x: k.1, z: k.2 }).map(|c| {
            let palette: Vec<State> = c.palette.iter().map(|n| self.names.number(n)).collect();
            Chunk { min_y: c.min_y, blocks: c.blocks.iter().map(|b| palette.get(usize::from(*b)).copied().unwrap_or(AIR)).collect(), light: c.light, used: std::cell::Cell::new(self.now) }
        });
        self.last = Default::default();
        self.chunks.insert(k, chunk.map(Rc::new));
        self.edition += 1;
    }

    /// Reads some of the chunks that are wanted.
    pub fn read_some(&mut self, most: usize) {
        for _ in 0..most.min(self.wanted.len()) {
            let k = self.wanted.remove(0);
            if !self.chunks.contains_key(&k) {
                self.read(k);
            }
        }
    }

    /// The block at a place, read at once if need be: for the few that are asked about by themselves.
    pub fn at_once(&mut self, dim: u8, at: Cell) -> State {
        let k = key(dim, at);
        if !matches!(self.chunks.get(&k), Some(Some(_))) {
            self.read(k);
        }
        self.at(dim, at).unwrap_or(AIR)
    }

    /// Reads again what has changed, and forgets what nobody looks at.
    pub fn keep_up(&mut self) {
        let mut dims: Vec<u8> = self.chunks.keys().map(|k| k.0).collect();
        dims.sort_unstable();
        dims.dedup();
        self.since.retain(|d, _| dims.contains(d));
        for d in dims {
            let news = server::changed_chunks(dims::from_code(d), self.since.get(&d).copied().unwrap_or(0));
            self.since.insert(d, news.upto);
            for c in news.chunks {
                let k = (d, c.x, c.z);
                if self.chunks.contains_key(&k) && !self.wanted.contains(&k) {
                    // (The old one is seen until the new one is there.)
                    self.read(k);
                }
            }
        }
        let now = self.now;
        // (So that all that is looked at is seen to be: this comes twice a second.)
        self.last = Default::default();
        self.chunks.retain(|_, c| c.as_ref().is_some_and(|c| now < c.used.get() + FORGOTTEN));
        if self.chunks.len() > KEPT {
            let mut old: Vec<(u64, Key)> = self.chunks.iter().map(|(k, c)| (c.as_ref().map_or(0, |c| c.used.get()), *k)).collect();
            old.sort_unstable();
            for (_, k) in old.iter().take(self.chunks.len() - KEPT) {
                self.chunks.remove(k);
            }
        }
    }
}
