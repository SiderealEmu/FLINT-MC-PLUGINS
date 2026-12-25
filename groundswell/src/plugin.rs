//! Showing players the sea as high as its waves are, and carrying what floats there.

use crate::coast::{self, ACROSS, Land, Region, Sea, Window};
use crate::config::{self, Config};
use crate::ride;
use crate::swell::{GRID, Moment, STEP};
use crate::water;
use flint_plugin::prelude::*;
use flint_plugin::{info, storage, warn};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

type ChunkAt = (i32, i32);

/// Mixes the two numbers of a place: a player's surroundings are looked up thousands of times a
/// second.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_i32(*b as i32));
    }

    fn write_i32(&mut self, v: i32) {
        self.0 = (self.0.rotate_left(29) ^ v as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}

type Places<T> = HashMap<ChunkAt, T, BuildHasherDefault<Quick>>;

/// Told to other plugins: `<structure id> <blocks>`, how far the waves lift a moving structure.
pub const LIFT: &str = "groundswell:lift";
/// Chunks looked at for a player at once, and how many are looked for. That is done every so many
/// ticks.
const LOOKS: usize = 12;
const TRIES: usize = 64;
const SURVEY: u64 = 5;
/// After how many ticks one in which something changed is looked at again. Where that was nothing
/// to the sea (kelp grows all the time), it is twice as long each time, up to this. And one that was
/// not in play.
const STALE: u64 = 400;
const STALEST: u64 = 3200;
const ABSENT: u64 = 60;
/// After how many ticks the sea is worked out again while more and more land comes into play.
const RESOUND: u64 = 60;
/// How near Bedrock's players have it all, next to Java's.
const BEDROCK: f64 = 0.62;
/// Over so many blocks the sea grows calm where it is shown no farther.
const RIM: f64 = 32.0;
/// The job that looks at the sea far away, how many run at once, after how many ticks a region is
/// looked at again, and after how many if that failed.
const AFAR: &str = "afar";
const JOBS: usize = 2;
const OLD: u64 = 24000;
const AGAIN: u64 = 1200;
/// Far away the sea moves so much slower: it takes too much to tell of all of it often.
const SLOW: f64 = 8.0;
/// It goes over to that from here on, over so many blocks.
const SLOWS: (f64, f64) = (0.65, 48.0);
/// How much of its height the sea has near the shore.
const RIPPLE: f64 = 0.18;
/// Blocks a tick by which its height changes with the weather.
const TURNS: f64 = 0.01;
/// The waves rise from here: what is lower is a trough.
const MEAN: f64 = 0.42;
/// Layers of water that are looked at for the deepest trough, and of air for the highest wave.
const WET: usize = 8;
const DRY: usize = 9;
/// After how many ticks the sea is shown anew, by how far away it is.
const BEATS: [(f64, u64); 3] = [(40.0, 4), (72.0, 8), (NEAR, 16)];
const TOGETHER: f64 = 72.0;
/// Farther than this a chunk's turn to be looked at comes every so many ticks, and it is shown anew
/// at every so many of its turns.
const NEAR: f64 = 128.0;
const TURN: u64 = 20;
const TURNS_FAR: [(f64, u64); 4] = [(176.0, 4), (256.0, 8), (384.0, 15), (f64::MAX, 25)];
/// Nearer than this it rises by half blocks.
const HALF: f64 = 96.0;
/// Players higher or deeper than this over the sea have no waves made for them.
const UP: f64 = 100.0;
const DOWN: f64 = 30.0;
/// How deep a boat lies in the water.
const DRAUGHT: f64 = 0.366;
/// The sea is so high round a ship at most, as a share, for her deck to stay dry.
const TAMED: f64 = 0.7;

/// A player at sea. Everything round one on Bedrock is so much nearer as `near` is under 1:
/// phones and consoles draw less of it.
struct Eye {
    x: f64,
    z: f64,
    near: f64,
}

/// The waves at one moment, near players and far away.
struct Time {
    near: Moment,
    far: Moment,
}

impl Time {
    fn at(tick: f64) -> Time {
        Time { near: Moment::at(tick), far: Moment::at(tick / SLOW) }
    }
}

/// A moving structure on the sea.
struct Hull {
    x: f64,
    z: f64,
    reach: f64,
    lift: f64,
    told: f64,
}

/// What a moving structure covers, as it was before any turn, and how far it reaches.
struct Shape {
    blocks: u32,
    reach: f64,
    columns: Vec<(f64, f64)>,
}

/// A chunk's surface.
#[derive(Default)]
struct Looked {
    /// None: it is not in play and never was.
    land: Option<Land>,
    /// When that was seen, or tried.
    at: u64,
    changed: bool,
    /// How long to wait when something changed.
    wait: u64,
}

/// The sea of a chunk while nobody builds in it.
struct Bed {
    /// How much of its height the sea has every fourth block and at the far edges.
    share: [f32; GRID * GRID],
    /// How deep the water is in each square (0: there is land), and in each column where that is
    /// known.
    squares: [u8; ACROSS * ACROSS],
    columns: Option<Box<[u8; 256]>>,
}

pub struct Groundswell {
    config: Config,
    land: Places<Looked>,
    seas: Places<[Sea; ACROSS * ACROSS]>,
    /// What the waves of a chunk go by, once somebody wanted to know. None: there is no sea.
    beds: Places<Option<Box<Bed>>>,
    /// How many chunks round a player are in play.
    view: i32,
    /// Up to where the server was asked which chunks changed.
    heard: u64,
    /// Round which chunk `seas` was worked out for each player and when, and whether the land there
    /// is still the same.
    sounded: HashMap<i32, (ChunkAt, u64, bool)>,
    /// The sea far away by region, or none if it could not be looked at, and when that was.
    afar: Places<(Option<Region>, u64)>,
    /// The regions that jobs are looking at.
    jobs: HashMap<u32, ChunkAt>,
    /// Whether that ever worked: it does not in a flat world.
    sees_far: bool,
    /// The chunks round a player, the nearest first, with how far away they are.
    round: Vec<(ChunkAt, f64)>,
    /// How high the sea is by now, from the lowest trough to the highest crest.
    high: f64,
    /// How high each place is shown to each player, by chunk (index: x + 16 z), in half blocks.
    shown: HashMap<i32, Places<Box<[i8; 256]>>>,
    now: u64,
    /// Where the players at sea are.
    eyes: Vec<Eye>,
    hulls: HashMap<i32, Hull>,
    shapes: HashMap<i32, Shape>,
    /// The places that ships cover, and which ship does.
    covered: Places<i32>,
    /// The chunks they are in.
    wet: HashSet<ChunkAt>,
    /// Those whose surroundings were looked at again.
    new_hulls: HashSet<i32>,
    boats: HashSet<i32>,
    /// Where those that ride were last.
    last: HashMap<i32, (Location, u64)>,
    off: HashSet<String>,
}

fn chunk_of(x: f64, z: f64) -> ChunkAt {
    ((x.floor() as i32) >> 4, (z.floor() as i32) >> 4)
}

fn chunks_round(at: ChunkAt, r: i32) -> impl Iterator<Item = ChunkAt> {
    (-r..=r).flat_map(move |x| (-r..=r).map(move |z| (at.0 + x, at.1 + z)))
}

/// The chunks no farther than this from the one in the middle.
fn round(reach: f64) -> Vec<(ChunkAt, f64)> {
    let far = |c: &ChunkAt| (c.0 as f64).hypot(c.1 as f64) * 16.0;
    let mut all: Vec<_> = chunks_round((0, 0), (reach / 16.0).ceil() as i32 + 1).map(|c| (c, far(&c))).filter(|c| c.1 <= reach + 12.0).collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all
}

/// How deep the water is in a column whose blocks from `WET` under the still sea's surface to `DRY`
/// over it are these. 0: something else is at the top of the sea or over it.
fn deep(is: impl Fn(usize) -> (bool, bool)) -> u8 {
    let open = (WET..WET + DRY).all(|l| is(l).1);
    if open { (0..WET).rev().take_while(|l| is(*l).0).count() as u8 } else { 0 }
}

fn away(l: &Location, x: f64, z: f64) -> f64 {
    (l.x - x).hypot(l.z - z)
}

fn is_boat(kind: &str) -> bool {
    kind.ends_with("_boat") || kind.ends_with("_raft")
}

fn is_water(block: &str) -> bool {
    match block.split('[').next().unwrap_or(block) {
        "minecraft:water" => !block.contains('[') || block.contains("level=0"),
        "minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:seagrass" | "minecraft:tall_seagrass" | "minecraft:bubble_column" => true,
        _ => false,
    }
}

fn is_air(block: &str) -> bool {
    matches!(block, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

fn off_key(uuid: &str) -> String {
    format!("off/{uuid}")
}

impl Groundswell {
    fn at_sea(&self, p: &Player) -> bool {
        let up = p.location.y - self.config.sea_level as f64;
        p.location.dimension == Dimension::Overworld && (-DOWN..UP).contains(&up) && !self.off.contains(&p.uuid)
    }

    fn still(&self) -> f64 {
        self.config.sea_level as f64 + 8.0 / 9.0
    }

    // ---------- the coast ----------

    fn look(&self, (cx, cz): ChunkAt) -> Option<Land> {
        let from = BlockPos::in_dimension(Dimension::Overworld, cx * 16, self.config.sea_level + 1 - WET as i32, cz * 16);
        if !server::is_loaded(from) {
            return None;
        }
        let area = server::read_blocks(from, from.offset(15, (WET + DRY) as i32 - 1, 15)).ok()?;
        let good: Vec<(bool, bool)> = area.palette.iter().map(|b| (is_water(b), is_air(b))).collect();
        let is = |i: usize| area.blocks.get(i).and_then(|b| good.get(*b as usize)).copied().unwrap_or_default();
        Some(Land::new(std::array::from_fn(|i| deep(|l| is(i + l * 256)))))
    }

    /// In a job: looks at the sea of a region and round it, made from the world's seed where nobody
    /// has been.
    fn look_afar((x, z): ChunkAt, config: &Config) -> Result<Region, String> {
        let n = coast::ALL_TILES;
        let at = |i: i32| ChunkPos { dimension: Dimension::Overworld, x: x * coast::TILES - coast::ROUND + i % n, z: z * coast::TILES - coast::ROUND + i / n };
        let tiles = server::look_from_farther(&(0..n * n).map(at).collect::<Vec<_>>(), coast::SQUARE as u32)?;
        let depths: Vec<[u8; 256]> = tiles
            .iter()
            .map(|t| {
                let good: Vec<(bool, bool)> = t.palette.iter().map(|b| (is_water(b), is_air(b))).collect();
                let low = (config.sea_level + 1 - WET as i32 - t.min_y) as usize * 256;
                // (Over the last of them is air.)
                let is = |i: usize| t.blocks.get(low + i).map_or((false, true), |b| good.get(*b as usize).copied().unwrap_or_default());
                std::array::from_fn(|i| deep(|l| is(i + l * 256)))
            })
            .collect();
        Ok(Region::new(config.begin, config.full, |x, z| depths[x / 16 + z / 16 * n as usize][x % 16 + z % 16 * 16]))
    }

    /// Has jobs look at the sea far away, the nearest first.
    fn explore(&mut self, now: u64, players: &[Player]) {
        let far = self.round.last().map_or(0.0, |r| r.1);
        if far <= self.config.reach + 16.0 {
            return;
        }
        let side = coast::CHUNKS as f64 * 16.0;
        // How far a region's nearest place is from a player.
        let away = |r: &ChunkAt, l: &Location| {
            let past = |at: f64, r: i32| (r as f64 * side - at).max(at - (r + 1) as f64 * side).max(0.0);
            past(l.x, r.0).hypot(past(l.z, r.1))
        };
        self.afar.retain(|r, _| players.iter().any(|p| away(r, &p.location) < far + side));
        let mut wanted: Vec<(f64, ChunkAt)> = Vec::new();
        for l in players.iter().map(|p| &p.location) {
            let mid = ((l.x / side).floor() as i32, (l.z / side).floor() as i32);
            for r in chunks_round(mid, (far / side).ceil() as i32) {
                let due = self.afar.get(&r).is_none_or(|(what, at)| now - at > if what.is_some() { OLD } else { AGAIN });
                if due && away(&r, l) < far && !self.jobs.values().any(|j| *j == r) {
                    wanted.push((away(&r, l), r));
                }
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        wanted.dedup();
        for (_, r) in wanted.into_iter().take(JOBS.saturating_sub(self.jobs.len())) {
            match server::start_job(AFAR, format!("{} {}", r.0, r.1).as_bytes()) {
                Ok(job) => {
                    self.jobs.insert(job, r);
                }
                Err(_) => {
                    self.afar.entry(r).or_insert((None, now)).1 = now;
                }
            }
        }
    }

    /// What a job saw of the square that has this place in it. None: nobody has looked.
    fn seen_afar(&self, x: f64, z: f64) -> Option<Option<(u8, Sea)>> {
        let (cx, cz) = chunk_of(x, z);
        let r = self.afar.get(&(cx.div_euclid(coast::CHUNKS), cz.div_euclid(coast::CHUNKS)))?.0.as_ref()?;
        Some(r.at((x.floor() as i32).div_euclid(coast::SQUARE), (z.floor() as i32).div_euclid(coast::SQUARE)))
    }

    /// Hears which chunks changed.
    fn hear(&mut self) {
        let news = server::changed_chunks(Dimension::Overworld, self.heard);
        self.heard = news.upto;
        for c in news.chunks {
            if let Some(l) = self.land.get_mut(&(c.x, c.z)) {
                l.changed = true;
            }
        }
    }

    /// Looks at the chunks round a player, the nearest first.
    fn survey(&mut self, now: u64, p: &Player) {
        let mid = chunk_of(p.location.x, p.location.z);
        let mut looks = 0;
        let mut tries = 0;
        for i in 0..self.round.len() {
            let ((x, z), far) = self.round[i];
            if far > self.config.reach + self.config.full || x.abs().max(z.abs()) > self.view || looks == LOOKS || tries == TRIES {
                break;
            }
            let c = (mid.0 + x, mid.1 + z);
            let due = match self.land.get(&c) {
                None => true,
                Some(l) if l.land.is_none() => now >= l.at + ABSENT,
                Some(l) => l.changed && now >= l.at + l.wait,
            };
            if !due {
                continue;
            }
            tries += 1;
            let seen = self.look(c);
            looks += seen.is_some() as usize;
            let of = self.land.entry(c).or_default();
            of.at = now;
            // What was there stays known when the chunk goes out of play.
            if let Some(seen) = seen {
                of.changed = false;
                of.wait = if of.land.as_ref() == Some(&seen) { (of.wait * 2).clamp(STALE, STALEST) } else { STALE };
                let old = of.land.replace(seen).map(|l| l.squares);
                // (What was seen of it from afar counts too.)
                let old = old.unwrap_or_else(|| self.squares_afar(c));
                let same = self.land[&c].land.as_ref().is_some_and(|l| l.squares == old);
                self.beds.remove(&c);
                if !same {
                    let r = self.window();
                    self.unsound(|m| (m.0 - c.0).abs().max((m.1 - c.1).abs()) <= r);
                }
            }
        }
    }

    /// There is another coast near these places than there was.
    fn unsound(&mut self, near: impl Fn(&ChunkAt) -> bool) {
        self.sounded.values_mut().filter(|s| near(&s.0)).for_each(|s| s.2 = false);
    }

    /// How many chunks round a player the coast is worked out for, and how many are looked at for that.
    fn near(&self) -> i32 {
        (self.config.reach / 16.0).ceil() as i32 + 2
    }

    fn window(&self) -> i32 {
        self.near() + (self.config.full / 16.0).ceil() as i32
    }

    /// Which squares of a chunk have land in them, as it looks from afar.
    fn squares_afar(&self, c: ChunkAt) -> [bool; ACROSS * ACROSS] {
        let place = |v: i32, i: usize| (v * 16 + i as i32 * coast::SQUARE) as f64;
        std::array::from_fn(|i| self.seen_afar(place(c.0, i % ACROSS), place(c.1, i / ACROSS)) == Some(None))
    }

    /// Works out how high the sea may run round one player.
    fn sound(&mut self, now: u64, p: &Player) {
        let mid = chunk_of(p.location.x, p.location.z);
        // (Not over and over while the land round a new player is only just coming.)
        let far = |m: &ChunkAt| (m.0 - mid.0).abs().max((m.1 - mid.1).abs());
        if self.sounded.get(&p.id).is_some_and(|(m, at, good)| if *good { far(m) < 2 } else { far(m) < 2 && now < at + RESOUND }) {
            return;
        }
        self.sounded.insert(p.id, (mid, now, true));
        let (near, r) = (self.near(), self.window());
        let across = ACROSS as i32;
        let w = Window { corner: [(mid.0 - r) * across, (mid.1 - r) * across], size: (2 * r + 1) as usize * ACROSS };
        let mut land = vec![false; w.size * w.size];
        for c in chunks_round(mid, r) {
            let near = self.land.get(&c).and_then(|l| l.land.as_ref());
            // (What is not in play is as it looks from afar.)
            for (i, s) in near.map_or_else(|| self.squares_afar(c), |l| l.squares).into_iter().enumerate() {
                let x = (c.0 * across - w.corner[0]) as usize + i % ACROSS;
                let z = (c.1 * across - w.corner[1]) as usize + i / ACROSS;
                land[x + z * w.size] = s;
            }
        }
        let seas = w.seas(self.config.begin, self.config.full, |x, z| land[(x - w.corner[0]) as usize + (z - w.corner[1]) as usize * w.size]);
        for c in chunks_round(mid, near) {
            let of = std::array::from_fn(|i| {
                let x = (c.0 * across - w.corner[0]) as usize + i % ACROSS;
                let z = (c.1 * across - w.corner[1]) as usize + i / ACROSS;
                seas[x + z * w.size]
            });
            self.seas.insert(c, of);
        }
        for c in chunks_round(mid, near + 1) {
            self.beds.remove(&c);
        }
    }

    /// What the waves of a chunk go by.
    fn bed(&self, (cx, cz): ChunkAt) -> Option<Box<Bed>> {
        let place = |i: usize| ((cx * 16 + (i % ACROSS) as i32 * 4 + 1) as f64, (cz * 16 + (i / ACROSS) as i32 * 4 + 1) as f64);
        let squares = std::array::from_fn(|i| {
            let (x, z) = place(i);
            if self.sea_at(x, z).is_some() { self.deep(x, z).max(1.0) as u8 } else { 0 }
        });
        if squares == [0; ACROSS * ACROSS] {
            return None;
        }
        let share = std::array::from_fn(|i| self.share((cx * 16 + (i % GRID) as i32 * STEP) as f64, (cz * 16 + (i / GRID) as i32 * STEP) as f64) as f32);
        let columns = self.land.get(&(cx, cz)).and_then(|l| l.land.as_ref()).map(|l| Box::new(l.deep));
        share.iter().any(|s| *s >= 0.01).then(|| Box::new(Bed { share, squares, columns }))
    }

    /// The sea at a place. None: it is not all open water there, or nobody has looked yet.
    fn sea_at(&self, x: f64, z: f64) -> Option<Sea> {
        let c = chunk_of(x, z);
        let i = ((x.floor() as i32 & 15) / 4 + (z.floor() as i32 & 15) / 4 * ACROSS as i32) as usize;
        let near = self.land.get(&c).and_then(|l| l.land.as_ref());
        if near.is_some_and(|l| l.squares[i]) {
            return None;
        }
        let afar = || self.seen_afar(x, z).flatten().map(|s| s.1);
        // (Near a player, where the coast is known best.)
        self.seas.get(&c).filter(|_| near.is_some()).map(|s| s[i]).or_else(afar)
    }

    /// How deep the water is at a place, as far down as anybody looked.
    fn deep(&self, x: f64, z: f64) -> f64 {
        let i = (x.floor() as i32 & 15) + (z.floor() as i32 & 15) * 16;
        let near = self.land.get(&chunk_of(x, z)).and_then(|l| l.land.as_ref()).map(|l| l.deep[i as usize]);
        near.or_else(|| self.seen_afar(x, z).flatten().map(|s| s.0)).unwrap_or_default() as f64
    }

    fn weather(&self) -> f64 {
        match server::get_weather() {
            Weather::Clear => self.config.clear,
            Weather::Rain => self.config.rain,
            Weather::Thunder => self.config.thunder,
        }
    }

    /// How far a place is from the nearest player.
    fn far(&self, x: f64, z: f64) -> f64 {
        self.eyes.iter().map(|e| (e.x - x).hypot(e.z - z) / e.near).fold(f64::MAX, f64::min)
    }

    /// How much of its height the sea may have at a place, from 0 to 1.
    fn share(&self, x: f64, z: f64) -> f64 {
        // Evenly from the middle of one square to the next.
        let (u, v) = (x / 4.0 - 0.5, z / 4.0 - 0.5);
        let (a, b) = (u - u.floor(), v - v.floor());
        let at = |i: f64, j: f64| {
            let s = self.sea_at((u.floor() + i) * 4.0 + 2.0, (v.floor() + j) * 4.0 + 2.0).unwrap_or_default();
            s.big + (1.0 - s.big) * s.small * RIPPLE
        };
        (at(0.0, 0.0) * (1.0 - a) + at(1.0, 0.0) * a) * (1.0 - b) + (at(0.0, 1.0) * (1.0 - a) + at(1.0, 1.0) * a) * b
    }

    /// How much of that it has, as ships calm it.
    fn calm_at(&self, x: f64, z: f64) -> f64 {
        self.hulls.values().map(|h| 1.0 - (1.0 - TAMED) * (2.0 - ((h.x - x).hypot(h.z - z) / h.reach)).clamp(0.0, 1.0)).fold(1.0, f64::min)
    }

    /// How far waves are shown on Java. On Bedrock it is as far, unless only the near ones are.
    fn end(&self) -> f64 {
        if self.sees_far { self.config.far } else { self.config.reach }
    }

    /// Blocks the sea stands over the still one at a place near players.
    fn height(&self, m: &Time, x: f64, z: f64) -> f64 {
        let share = self.share(x, z);
        if share < 0.01 {
            return 0.0;
        }
        let far = self.far(x, z);
        let slow = self.slow(far);
        let of = |m: &Moment, part: f64| if part > 0.0 { m.height(x, z) * part } else { 0.0 };
        share * ((self.end() - far) / RIM).clamp(0.0, 1.0) * self.calm_at(x, z) * self.high * (of(&m.near, 1.0 - slow) + of(&m.far, slow) - MEAN)
    }

    /// How much of the sea is the slow one so far away.
    fn slow(&self, far: f64) -> f64 {
        ((far - self.config.reach * SLOWS.0) / SLOWS.1).clamp(0.0, 1.0)
    }

    /// How high each place of a chunk is to be for one player (index: x + 16 z).
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    fn rises(&self, m: &Time, (cx, cz): ChunkAt, bed: &Bed, eye: &Eye) -> [f32; 256] {
        let mid = (eye.x - (cx * 16 + 8) as f64).hypot(eye.z - (cz * 16 + 8) as f64);
        let edge = 12.0;
        let near = self.slow((mid - edge) / eye.near) < 1.0;
        let far = self.slow((mid + edge) / eye.near) > 0.0;
        let (near, far) = (near.then(|| m.near.grid(cx * 16, cz * 16)), far.then(|| m.far.grid(cx * 16, cz * 16)));
        let end = if self.sees_far { self.config.far } else { self.config.reach * eye.near };
        // (Only a few chunks have ships in them.)
        let ships = self.hulls.values().any(|h| (h.x - (cx * 16 + 8) as f64).hypot(h.z - (cz * 16 + 8) as f64) < 2.0 * h.reach + edge);
        let at: [f32; GRID * GRID] = std::array::from_fn(|i| {
            let (x, z) = ((cx * 16 + (i % GRID) as i32 * STEP) as f64, (cz * 16 + (i / GRID) as i32 * STEP) as f64);
            let mut share = bed.share[i];
            let high = match (&near, &far) {
                (Some(near), None) => near[i],
                (None, Some(far)) => far[i],
                (Some(near), Some(far)) => {
                    let slow = self.slow((eye.x - x).hypot(eye.z - z) / eye.near) as f32;
                    near[i] * (1.0 - slow) + far[i] * slow
                }
                (None, None) => MEAN as f32,
            };
            if mid + edge > end - RIM {
                share *= ((end - (eye.x - x).hypot(eye.z - z)) / RIM).clamp(0.0, 1.0) as f32;
            }
            if ships {
                share *= self.calm_at(x, z) as f32;
            }
            share * self.high as f32 * (high - MEAN as f32)
        });
        let mut out = [0.0; 256];
        for (sq, deep) in bed.squares.iter().enumerate().filter(|(_, deep)| **deep > 0) {
            let (i, j) = (sq % ACROSS, sq / ACROSS);
            let corner = |i: usize, j: usize| at[i + j * GRID];
            let (nw, ne, sw, se) = (corner(i, j), corner(i + 1, j), corner(i, j + 1), corner(i + 1, j + 1));
            for z in 0..4 {
                let b = z as f32 / 4.0 + 0.125;
                let (west, east) = (nw + (sw - nw) * b, ne + (se - ne) * b);
                for x in 0..4 {
                    let k = i * 4 + x + (j * 4 + z) * 16;
                    let deep = bed.columns.as_ref().map_or(*deep, |c| c[k]);
                    // Over a sandbank some water is left in the deepest trough.
                    out[k] = (west + (east - west) * (x as f32 / 4.0 + 0.125)).max(1.0 - deep as f32);
                }
            }
        }
        out
    }

    /// Shows every player the sea as high as it is now.
    fn wash(&mut self, now: u64, players: &[Player]) {
        self.eyes = players.iter().map(|p| Eye { x: p.location.x, z: p.location.z, near: if p.edition == Edition::Bedrock { BEDROCK } else { 1.0 } }).collect();
        self.high += (self.weather() - self.high).clamp(-TURNS, TURNS);
        let m = Time::at(now as f64);
        let mut shown = std::mem::take(&mut self.shown);
        let mut beds = std::mem::take(&mut self.beds);
        let turn = TURN as usize;
        let near = self.round.partition_point(|r| r.1 < NEAR);
        for (p, eye) in players.iter().zip(&self.eyes) {
            let of = shown.entry(p.id).or_default();
            let mid = chunk_of(p.location.x, p.location.z);
            let mut seas = Vec::new();
            if (now + p.id as u64).is_multiple_of(TURN) {
                // What lies behind them now is as it is.
                let end = self.config.far + 48.0;
                of.retain(|c, _| {
                    let near = ((c.0 - mid.0) as f64).hypot((c.1 - mid.1) as f64) * 16.0 <= end;
                    if !near {
                        seas.push(self.sea_of(*c, None));
                    }
                    near
                });
            }
            // The near ones all, and of the far ones those whose turn it is.
            let first = near + (now as usize + near) % turn;
            for (from, far) in self.round[..near].iter().chain(self.round.get(first..).unwrap_or_default().iter().step_by(turn)) {
                let c = (mid.0 + from.0, mid.1 + from.1);
                let far = far / eye.near;
                let when = now + (c.0 * 5 + c.1 * 3).rem_euclid(1200) as u64;
                let due = match BEATS.iter().find(|b| far < b.0) {
                    // Those next to a player all at once, or there are steps where chunks meet.
                    Some(b) if far < TOGETHER => (now + p.id as u64).is_multiple_of(b.1),
                    Some(b) => when.is_multiple_of(b.1),
                    // (On Bedrock some of the near ones count as far.)
                    None if far * eye.near < NEAR && !when.is_multiple_of(TURN) => false,
                    None => {
                        let every = TURNS_FAR.iter().find(|b| far < b.0).map_or(1, |b| b.1);
                        (when / TURN).is_multiple_of(every) || !of.contains_key(&c)
                    }
                };
                if !due {
                    continue;
                }
                let Some(bed) = beds.entry(c).or_insert_with(|| self.bed(c)) else {
                    if of.remove(&c).is_some() {
                        seas.push(self.sea_of(c, None));
                    }
                    continue;
                };
                let rises = self.rises(&m, c, bed, eye);
                let was = of.entry(c).or_insert_with(|| Box::new([0; 256]));
                let mut new: [i8; 256] = water::steps(&rises, was, far > HALF);
                if self.wet.contains(&c) {
                    // No wave stands in a ship: the water under her goes no higher than she does.
                    for (k, high) in new.iter_mut().enumerate() {
                        if let Some(ship) = self.covered.get(&(c.0 * 16 + (k as i32 & 15), c.1 * 16 + (k as i32 >> 4))) {
                            *high = (*high).min((water::HALVES * water::under(self.hulls.get(ship).map_or(0.0, |h| h.lift))) as i8);
                        }
                    }
                }
                if **was != new {
                    **was = new;
                    seas.push(self.sea_of(c, Some(was)));
                }
            }
            if !seas.is_empty() {
                // (Who left the server is shown nothing any more.)
                let _ = server::show_sea(p.id, &seas);
            }
        }
        self.shown = shown;
        self.beds = beds;
    }

    /// The sea of a chunk for a player to see, or the real one again.
    fn sea_of(&self, (x, z): ChunkAt, high: Option<&[i8; 256]>) -> ShownSea {
        let heights = high.map_or(Vec::new(), |h| h.iter().map(|h| h * water::EIGHTHS as i8).collect());
        ShownSea { chunk: ChunkPos { dimension: Dimension::Overworld, x, z }, y: self.config.sea_level, heights }
    }

    // ---------- what is on the sea ----------

    fn find_hulls(&mut self, players: &[Player]) {
        let ids = server::structures();
        self.shapes.retain(|id, _| ids.contains(id));
        self.hulls.retain(|id, _| ids.contains(id));
        self.new_hulls.retain(|id| ids.contains(id));
        self.covered.clear();
        for id in ids {
            let Some(s) = server::get_structure(id) else { continue };
            let near = players.iter().any(|p| away(&p.location, s.at.x, s.at.z) < 128.0);
            if self.shapes.get(&id).is_none_or(|shape| shape.blocks != s.blocks) {
                let columns: HashSet<(i32, i32)> = server::structure_blocks(id).iter().map(|b| (b.x, b.z)).collect();
                let columns: Vec<(f64, f64)> = columns.into_iter().map(|(x, z)| (x as f64, z as f64)).collect();
                let reach = columns.iter().map(|(x, z)| x.hypot(*z)).fold(0.0, f64::max) + 1.0;
                self.shapes.insert(id, Shape { blocks: s.blocks, reach, columns });
            }
            // Where she cast off is open water now.
            if near && !self.hulls.contains_key(&id) && self.new_hulls.insert(id) {
                for c in chunks_round(chunk_of(s.at.x, s.at.z), 1) {
                    self.land.remove(&c);
                }
            }
            let up = s.at.y - self.still();
            // (Not one that flies, nor one that has dived.)
            if s.at.dimension != Dimension::Overworld || !near || !(-10.0..24.0).contains(&up) || self.sea_at(s.at.x, s.at.z).is_none() {
                self.hulls.remove(&id);
                continue;
            }
            let shape = &self.shapes[&id];
            let reach = shape.reach;
            let (sin, cos) = (s.at.yaw as f64).to_radians().sin_cos();
            for (x, z) in &shape.columns {
                for (a, b) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] {
                    let (x, z) = (x + a, z + b);
                    self.covered.insert(((s.at.x + x * cos - z * sin).floor() as i32, (s.at.z + x * sin + z * cos).floor() as i32), id);
                }
            }
            let h = self.hulls.entry(id).or_insert(Hull { x: 0.0, z: 0.0, reach, lift: 0.0, told: 0.0 });
            (h.x, h.z, h.reach) = (s.at.x, s.at.z, reach);
        }
        self.wet = self.covered.keys().map(|c| (c.0 >> 4, c.1 >> 4)).collect();
    }

    /// Ships rise and fall with the waves that come to them.
    fn heave(&mut self, now: u64) {
        let m = Time::at(now as f64 + 2.0);
        let mut hulls = std::mem::take(&mut self.hulls);
        for (id, h) in &mut hulls {
            // As high as the sea is on average under her.
            let r = h.reach * 0.6;
            let under = [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)];
            let deep = under.iter().map(|(x, z)| self.deep(h.x + x, h.z + z)).fold(f64::MAX, f64::min);
            let goal = under.iter().map(|(x, z)| self.height(&m, h.x + x, h.z + z) * TAMED).sum::<f64>() / under.len() as f64;
            // She does not go aground in a trough.
            let goal = goal.max(-(deep - WET as f64 * 0.5).max(0.0));
            h.lift += (goal - h.lift).clamp(-0.12, 0.12);
            if (h.lift - h.told).abs() > 0.02 || h.lift == 0.0 && h.told != 0.0 {
                h.told = h.lift;
                server::publish(LIFT, &format!("{id} {:.3}", h.lift));
            }
        }
        self.hulls = hulls;
    }

    /// How many blocks over the still sea a player sees the water at a place, now or at `m`.
    fn stands(&self, m: &Time, x: f64, z: f64) -> i32 {
        let k = ((z.floor() as i32 & 15) as usize) << 4 | (x.floor() as i32 & 15) as usize;
        let was = self.shown.values().find_map(|of| of.get(&chunk_of(x, z))).map_or(0, |c| c[k]);
        let rise = self.height(m, x, z).max(1.0 - self.deep(x, z).max(1.0));
        was.max(water::step(rise as f32, was, false)) as i32
    }

    /// Throws one that floats at `l` so that it stays on the waves.
    fn carry(&mut self, now: u64, id: i32, l: Location, lies: f64, weight: f64) {
        let last = self.last.insert(id, (l, now));
        let Some((was, then)) = last.filter(|(_, t)| *t < now && now <= *t + ride::EVERY) else { return };
        let took = (now - then) as f64;
        let (vx, vz) = ((l.x - was.x) / took, (l.z - was.z) / took);
        if vx.hypot(vz) > 2.0 {
            return;
        }
        let ahead = ride::EVERY as f64 + 1.0;
        let (x, z) = (l.x + vx * ahead, l.z + vz * ahead);
        // It lies on the highest of the water there is to be seen under it, now or in a moment: none
        // washes over it.
        let soon = Time::at(now as f64 + ahead);
        let under = [(0.0, 0.0), (0.7, 0.0), (-0.7, 0.0), (0.0, 0.7), (0.0, -0.7)];
        let up = under.iter().map(|(a, b)| self.stands(&soon, x + a, z + b)).max().unwrap_or_default() as f64 / water::HALVES as f64;
        let over = l.y - (self.still() - lies);
        if up.abs() < 0.02 && over.abs() < 0.3 {
            return;
        }
        let v = Vec3::new(vx, ride::push(up - over, ahead, weight), vz);
        server::set_velocity(id, v);
    }

    fn ride(&mut self, now: u64, players: &[Player]) {
        if now.is_multiple_of(12) {
            self.boats.clear();
            for p in players {
                self.boats.extend(server::entities_near(p.location, 64.0).into_iter().filter(|e| is_boat(&e.kind)).map(|e| e.id));
            }
            self.last.retain(|_, (_, t)| now < *t + 40);
        }
        if !now.is_multiple_of(ride::EVERY) {
            return;
        }
        let high = self.high;
        let floats = |y: f64, still: f64| (still - high * MEAN - 2.5..still + high + 3.0).contains(&y);
        if self.config.boats {
            for id in self.boats.clone() {
                let Some(e) = server::get_entity(id) else { continue };
                if floats(e.location.y, self.still()) && server::vehicle(id).is_none() && self.sea_at(e.location.x, e.location.z).is_some() {
                    self.carry(now, id, e.location, DRAUGHT, 0.04);
                }
            }
        }
    }

    // ---------- the rest ----------

    /// Those who are no longer at sea, or want no waves, see everything as it is again.
    fn calm(&mut self, players: &[Player]) {
        let gone: Vec<i32> = self.shown.keys().copied().filter(|id| !players.iter().any(|p| p.id == *id)).collect();
        for id in gone {
            self.flatten(id);
        }
    }

    fn flatten(&mut self, id: i32) {
        let Some(of) = self.shown.remove(&id) else { return };
        let seas: Vec<ShownSea> = of.keys().map(|c| self.sea_of(*c, None)).collect();
        // (Who left the server is shown nothing any more.)
        let _ = server::show_sea(id, &seas);
    }

    /// Somebody changed a block at the sea: it is looked at again soon.
    fn changed(&mut self, pos: BlockPos) {
        if pos.dimension == Dimension::Overworld && (-1..6).contains(&(pos.y - self.config.sea_level)) {
            if let Some(l) = self.land.get_mut(&(pos.x >> 4, pos.z >> 4)) {
                (l.changed, l.wait) = (true, 0);
            }
        }
    }
}

impl Plugin for Groundswell {
    fn content() -> Content {
        Content::new()
    }

    fn enable() -> Result<Self, String> {
        let config = config::read(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("waves").description("See the sea move, or don't").usage("/waves [on|off]").register()?;
        server::schedule(1, 1);
        info!("Groundswell is ready");
        Ok(Groundswell {
            land: Places::default(),
            seas: Places::default(),
            beds: Places::default(),
            view: server::get_server_info().view_distance as i32 + 1,
            heard: server::changed_chunks(Dimension::Overworld, 0).upto,
            sounded: HashMap::new(),
            high: config.clear,
            afar: Places::default(),
            jobs: HashMap::new(),
            sees_far: false,
            round: round(config.far),
            shown: HashMap::new(),
            now: server::current_tick(),
            eyes: Vec::new(),
            hulls: HashMap::new(),
            shapes: HashMap::new(),
            covered: Places::default(),
            wet: HashSet::new(),
            new_hulls: HashSet::new(),
            boats: HashSet::new(),
            last: HashMap::new(),
            off: server::online_players().into_iter().map(|p| p.uuid).filter(|u| storage::get(&off_key(u)).is_some()).collect(),
            config,
        })
    }

    fn disable(&mut self) {
        self.calm(&[]);
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        // (Of its own, by one each time: the server's own runs on when a tick takes long.)
        self.now += 1;
        let now = self.now;
        let mut players = server::online_players();
        players.retain(|p| self.at_sea(p));
        if now.is_multiple_of(SURVEY) {
            self.hear();
        }
        for (i, p) in players.iter().enumerate() {
            if (now + i as u64).is_multiple_of(SURVEY) {
                self.survey(now, p);
            }
            if (now + i as u64 * 7).is_multiple_of(20) {
                self.sound(now, p);
            }
        }
        if now.is_multiple_of(200) {
            // The squares of 16 by 16 chunks that anybody is near to.
            let round = |r: i32| -> HashSet<ChunkAt> {
                let of = |p: &Player| chunk_of(p.location.x, p.location.z);
                let r = r / 16 + 1;
                players.iter().map(of).flat_map(|m| chunks_round((m.0 >> 4, m.1 >> 4), r)).collect()
            };
            let near = round(self.window());
            self.land.retain(|c, _| near.contains(&(c.0 >> 4, c.1 >> 4)));
            self.seas.retain(|c, _| near.contains(&(c.0 >> 4, c.1 >> 4)));
            // (There are thousands for each player.)
            if now.is_multiple_of(1200) {
                let far = round((self.config.far / 16.0) as i32 + 8);
                self.beds.retain(|c, _| far.contains(&(c.0 >> 4, c.1 >> 4)));
            }
            self.sounded.retain(|id, _| players.iter().any(|p| p.id == *id));
        }
        if now.is_multiple_of(10) {
            self.explore(now, &players);
        }
        if now.is_multiple_of(4) {
            self.find_hulls(&players);
        }
        self.calm(&players);
        self.wash(now, &players);
        if now.is_multiple_of(2) {
            self.heave(now);
        }
        self.ride(now, &players);
        Outcome::Allow
    }

    fn run_job(_name: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        let config = config::read(&flint_plugin::config_text(config::DEFAULT))?;
        let mut at = std::str::from_utf8(&input).unwrap_or_default().split(' ').filter_map(|n| n.parse().ok());
        let region = at.next().zip(at.next()).ok_or("which region?")?;
        Ok(Self::look_afar(region, &config)?.bytes())
    }

    fn on_job_done(&mut self, job: u32, _name: String, end: Result<Vec<u8>, String>) -> Outcome {
        let Some(region) = self.jobs.remove(&job) else { return Outcome::Allow };
        if let Err(e) = &end
            && !self.sees_far
            && self.afar.is_empty()
        {
            info!("the waves end {:.0} blocks from a player, as the sea far away cannot be looked at: {e}", self.config.reach);
        }
        let seen = end.ok().and_then(|bytes| Region::read(&bytes));
        self.sees_far |= seen.is_some();
        let old = self.afar.remove(&region).and_then(|r| r.0);
        if seen != old {
            // (Those round it look at its edge.)
            let along = |r: i32| r * coast::CHUNKS - 1..=(r + 1) * coast::CHUNKS;
            for x in along(region.0) {
                for z in along(region.1) {
                    self.beds.remove(&(x, z));
                }
            }
            let r = self.window();
            let away = |m: i32, r: i32| (r * coast::CHUNKS - m).max(m - (r + 1) * coast::CHUNKS + 1);
            self.unsound(|m| away(m.0, region.0).max(away(m.1, region.1)) <= r);
        }
        self.afar.insert(region, (seen.or(old), self.now));
        Outcome::Allow
    }

    fn on_block_place(&mut self, _player: Player, pos: BlockPos, _block: String, _face: Direction) -> Outcome {
        self.changed(pos);
        Outcome::Allow
    }

    fn on_block_break(&mut self, _player: Player, pos: BlockPos, _block: String) -> Outcome {
        self.changed(pos);
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        if storage::get(&off_key(&player.uuid)).is_some() {
            self.off.insert(player.uuid);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.off.remove(&player.uuid);
        self.last.remove(&player.id);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let CommandSender::Player(p) = sender else {
            server::reply("Only players see waves.");
            return Outcome::Allow;
        };
        let on = match args.first().map(String::as_str) {
            Some("on") => true,
            Some("off") => false,
            None => self.off.contains(&p.uuid),
            _ => {
                server::reply("§c/waves [on|off]");
                return Outcome::Allow;
            }
        };
        if on {
            self.off.remove(&p.uuid);
            storage::delete(&off_key(&p.uuid));
            server::reply("You see waves on the sea.");
        } else {
            if let Err(e) = storage::set(&off_key(&p.uuid), "1") {
                warn!("{} has the waves off only until they leave: {e}", p.name);
            }
            self.off.insert(p.uuid);
            server::reply("The sea is flat for you. /waves on brings the waves back.");
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        (args.len() <= 1).then(|| vec!["on".into(), "off".into()])
    }
}
