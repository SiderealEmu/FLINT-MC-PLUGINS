//! Showing players the sea as high as its waves are, and carrying what floats there.

use crate::coast::{self, ACROSS, Land, Region, Sea, Window};
use crate::config::{self, Config};
use crate::crowd;
use crate::foam::{self, Foam};
use crate::ride;
use crate::swell::{GRID, Moment, STEP, Spot};
use crate::water::{self, Heights};
use crate::wind::{self, Wind};
use flint_plugin::prelude::*;
use flint_plugin::{info, storage, warn};
use std::cell::{OnceCell, RefCell, RefMut};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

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
/// The waves rise from here: what is lower is a trough.
const MEAN: f64 = 0.42;
/// Layers of water that are looked at for the deepest trough, and of air for the highest wave.
const WET: usize = 9;
const DRY: usize = 13;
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
/// So many ticks ahead is looked for a boat.
const AHEAD: f64 = ride::EVERY as f64 + 1.0;
/// No tick.
const NEVER: u64 = u64::MAX;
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
    land: Option<Rc<Land>>,
    /// When that was seen, or tried.
    at: u64,
    changed: bool,
    /// How long to wait when something changed.
    wait: u64,
}

/// What lies under the waves of a chunk.
#[derive(PartialEq)]
struct Ground {
    /// How much of its height the sea has every fourth block and at the far edges.
    share: [f32; GRID * GRID],
    /// How deep the water is in each square (0: there is land), and in each column where that is
    /// known to be another.
    squares: [u8; ACROSS * ACROSS],
    columns: Option<Box<[u8; 256]>>,
}

/// What the open sea is like. Most chunks at sea are, and each of them has this instead of one of its own: a
/// plugin has only so much memory, and there are thousands of chunks round each player.
struct Open {
    land: Rc<Land>,
    seas: Rc<[Sea; ACROSS * ACROSS]>,
    ground: Rc<Ground>,
}

impl Default for Open {
    fn default() -> Open {
        let deep = WET as u8;
        Open {
            land: Rc::new(Land::new([deep; 256])),
            seas: Rc::new([Sea { big: 1.0, small: 1.0 }; ACROSS * ACROSS]),
            ground: Rc::new(Ground { share: [1.0; GRID * GRID], squares: [deep; ACROSS * ACROSS], columns: None }),
        }
    }
}

/// One of its own only for what is not as it is most often.
fn shared<T: PartialEq>(one: T, usual: &Rc<T>) -> Rc<T> {
    if one == **usual { usual.clone() } else { Rc::new(one) }
}

/// The sea of a chunk while nobody builds in it.
struct Bed {
    spot: Spot,
    ground: Rc<Ground>,
    /// Where foam likes to be, once there was a wave high enough for it.
    grain: OnceCell<Box<[f32; 256]>>,
    /// What the waves last were here, once a player came near.
    kept: RefCell<Option<Box<Kept>>>,
}

/// What was worked out for one player and is the same for whoever else sees the chunk in that tick.
struct Kept {
    /// The waves near players and those far away, and when that was.
    grids: [(u64, [f32; GRID * GRID]); 2],
    /// How high all its places were, if where the player is made no difference.
    rises: (u64, [f32; 256]),
}

impl Bed {
    fn kept(&self) -> RefMut<'_, Box<Kept>> {
        let none = || Box::new(Kept { grids: [(NEVER, [0.0; GRID * GRID]); 2], rises: (NEVER, [0.0; 256]) });
        RefMut::map(self.kept.borrow_mut(), |k| k.get_or_insert_with(none))
    }

    /// The waves of this tick, near players or far away.
    fn grid(&self, now: u64, far: bool, of: &Moment) -> [f32; GRID * GRID] {
        let kept = &mut self.kept().grids[far as usize];
        if kept.0 != now {
            *kept = (now, of.grid(&self.spot));
        }
        kept.1
    }
}

/// Some chunks, a bit for each of 16 by 16. Each one far away is asked for every second: this is small
/// enough to stay at hand, which what is known of so many chunks is not.
#[derive(Default)]
struct Chunks(Places<[u16; 16]>);

/// What was looked up for the chunk asked for before, which is often beside the next.
type Last = Option<(ChunkAt, [u16; 16])>;

impl Chunks {
    fn bit((x, z): ChunkAt) -> (ChunkAt, usize, u16) {
        ((x >> 4, z >> 4), z as usize & 15, 1 << (x & 15))
    }

    fn has(&self, c: ChunkAt, last: &mut Last) -> bool {
        let (of, row, bit) = Self::bit(c);
        let some = match last {
            Some((at, some)) if *at == of => some,
            _ => &last.insert((of, self.0.get(&of).copied().unwrap_or_default())).1,
        };
        some[row] & bit != 0
    }

    fn insert(&mut self, c: ChunkAt) {
        let (of, row, bit) = Self::bit(c);
        self.0.entry(of).or_default()[row] |= bit;
    }

    fn remove(&mut self, c: ChunkAt) {
        let (of, row, bit) = Self::bit(c);
        if let Some(some) = self.0.get_mut(&of) {
            some[row] &= !bit;
            // (Players leave many behind.)
            if *some == [0; 16] {
                self.0.remove(&of);
            }
        }
    }
}

/// The sea as a player sees it.
#[derive(Default)]
struct Shown {
    /// How high each place is, by chunk, in half blocks.
    high: Places<Heights>,
    /// Which chunks these are.
    at: Chunks,
}

/// The beds of all chunks that somebody asked for.
#[derive(Default)]
struct Beds {
    seas: Places<Box<Bed>>,
    /// Those without any sea, as most far away are.
    none: Chunks,
}

impl Beds {
    /// What there is where `none` has nothing, worked out now if it was not before.
    fn get(&mut self, c: ChunkAt, make: impl FnOnce() -> Option<Box<Bed>>) -> Option<&Bed> {
        match self.seas.entry(c) {
            Entry::Occupied(bed) => Some(bed.into_mut()),
            Entry::Vacant(to) => match make() {
                Some(bed) => Some(to.insert(bed)),
                None => {
                    self.none.insert(c);
                    None
                }
            },
        }
    }

    /// It is worked out anew when somebody asks again.
    fn forget(&mut self, c: ChunkAt) {
        self.seas.remove(&c);
        self.none.remove(c);
    }

    /// Only those of these squares of 16 by 16 chunks are kept.
    fn keep(&mut self, near: &HashSet<ChunkAt>) {
        self.seas.retain(|c, bed| {
            // (Players may have gone on from here.)
            *bed.kept.get_mut() = None;
            near.contains(&(c.0 >> 4, c.1 >> 4))
        });
        self.none.0.retain(|of, _| near.contains(of));
    }
}

/// All that is known of the sea in one chunk.
struct Known<'a> {
    at: ChunkAt,
    land: Option<&'a Land>,
    seas: Option<&'a [Sea; ACROSS * ACROSS]>,
    afar: Option<&'a Region>,
}

impl Known<'_> {
    /// What a job saw of a square. None: there is land.
    fn from_afar(&self, i: usize) -> Option<Option<(u8, Sea)>> {
        let across = ACROSS as i32;
        self.afar.map(|r| r.at(self.at.0 * across + i as i32 % across, self.at.1 * across + i as i32 / across))
    }

    /// The sea in a square. None: it is not all open water there, or nobody has looked yet.
    fn sea(&self, i: usize) -> Option<Sea> {
        if self.land.is_some_and(|l| l.squares[i]) {
            return None;
        }
        // (Near a player, where the coast is known best.)
        self.seas.filter(|_| self.land.is_some()).map(|s| s[i]).or_else(|| self.from_afar(i).flatten().map(|s| s.1))
    }
}

pub struct Groundswell {
    config: Config,
    land: Places<Looked>,
    seas: Places<Rc<[Sea; ACROSS * ACROSS]>>,
    open: Open,
    /// What the waves of a chunk go by, once somebody wanted to know.
    beds: Beds,
    /// How many chunks round a player are in play.
    view: i32,
    /// Up to where the server was asked which chunks changed.
    heard: u64,
    /// Round which chunk there is nothing to look at for each player, and until when.
    rests: HashMap<i32, (ChunkAt, u64)>,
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
    /// Those of them that are farther than `NEAR`, by the tick of `TURN` in which their turn is.
    turns: Vec<Vec<(ChunkAt, f64)>>,
    /// The nearer ones, by the tick of `BEATS[2]` in which theirs is.
    beats: Vec<Vec<(ChunkAt, f64)>>,
    wind: Wind,
    /// What each player sees.
    shown: HashMap<i32, Shown>,
    /// The foam each player sees, by chunk.
    white: HashMap<i32, Places<Foam>>,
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

/// Which of its chunk's squares a place is in.
fn square_of(x: f64, z: f64) -> usize {
    ((x.floor() as i32 & 15) / 4 + (z.floor() as i32 & 15) / 4 * ACROSS as i32) as usize
}

/// How much of its height the sea has in a square.
fn runs_at(sea: Option<Sea>) -> f64 {
    let s = sea.unwrap_or_default();
    s.big + (1.0 - s.big) * s.small * RIPPLE
}

/// Whether a chunk is less than so many blocks from the one a player is in. (`hypot` is slow in WASM.)
fn within(c: &ChunkAt, mid: ChunkAt, blocks: f64) -> bool {
    let (x, z) = (((c.0 - mid.0) * 16) as f64, ((c.1 - mid.1) * 16) as f64);
    x * x + z * z < blocks * blocks
}

/// How high the sea runs in the world's weather.
fn weather(config: &Config) -> f64 {
    match server::get_weather() {
        Weather::Clear => config.clear,
        Weather::Rain => config.rain,
        Weather::Thunder => config.thunder,
    }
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

/// Shares out those farther than `NEAR` among the ticks of a `TURN`.
fn turns(round: &[(ChunkAt, f64)]) -> Vec<Vec<(ChunkAt, f64)>> {
    let far = &round[round.partition_point(|r| r.1 < NEAR)..];
    let turn = |i: usize| {
        let mut all: Vec<_> = far.iter().skip(i).step_by(TURN as usize).copied().collect();
        // (Neighbours one after another, for `Chunks::has`.)
        all.sort_by_key(|((x, z), _)| (x >> 4, z >> 4));
        all
    };
    (0..TURN as usize).map(turn).collect()
}

/// Shares out those nearer than `NEAR` among the ticks of `BEATS[2]`.
fn beats(round: &[(ChunkAt, f64)]) -> Vec<Vec<(ChunkAt, f64)>> {
    let near = &round[..round.partition_point(|r| r.1 < NEAR)];
    let every = BEATS[2].1;
    (0..every).map(|beat| near.iter().filter(|(c, _)| lag(*c) % every == beat).copied().collect()).collect()
}

/// How much sooner than at tick 0 a chunk's turn comes: not all have it at once.
fn lag(c: ChunkAt) -> u64 {
    (c.0 * 5 + c.1 * 3).rem_euclid(1200) as u64
}

/// Which of the `beats` it is round the chunk in the middle.
fn beat_at(now: u64, mid: ChunkAt) -> usize {
    ((now + lag(mid)).wrapping_neg() % BEATS[2].1) as usize
}

/// How deep the water is in a column whose blocks from `WET` under the still sea's surface to `DRY`
/// over it are these. 0: something else is at the top of the sea or over it.
fn deep(is: impl Fn(usize) -> (bool, bool)) -> u8 {
    let open = (WET..WET + DRY).all(|l| is(l).1);
    if open { (0..WET).rev().take_while(|l| is(*l).0).count() as u8 } else { 0 }
}

/// How long the way from here to there is. (`hypot` minds numbers no world has, and takes ten times as long.)
#[inline(always)]
fn long(x: f64, z: f64) -> f64 {
    (x * x + z * z).sqrt()
}

fn away(l: &Location, x: f64, z: f64) -> f64 {
    long(l.x - x, l.z - z)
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

    /// What is known of a chunk's sea.
    fn known(&self, c: ChunkAt) -> Known<'_> {
        let of = |c: i32| c.div_euclid(coast::CHUNKS);
        Known {
            at: c,
            land: self.land.get(&c).and_then(|l| l.land.as_deref()),
            seas: self.seas.get(&c).map(|s| &**s),
            afar: self.afar.get(&(of(c.0), of(c.1))).and_then(|a| a.0.as_ref()),
        }
    }

    /// Hears which chunks changed.
    fn hear(&mut self) {
        let news = server::changed_chunks(Dimension::Overworld, self.heard);
        self.heard = news.upto;
        for c in news.chunks {
            if let Some(l) = self.land.get_mut(&(c.x, c.z)).filter(|l| !l.changed) {
                l.changed = true;
                let due = l.at + l.wait;
                self.stir((c.x, c.z), due);
            }
        }
    }

    /// A chunk is to be looked at again from then on.
    fn stir(&mut self, c: ChunkAt, due: u64) {
        for (_, until) in self.rests.values_mut().filter(|r| (r.0.0 - c.0).abs().max((r.0.1 - c.1).abs()) <= self.view) {
            *until = due.min(*until);
        }
    }

    /// Looks at the chunks round a player, the nearest first.
    fn survey(&mut self, now: u64, p: &Player) {
        let mid = chunk_of(p.location.x, p.location.z);
        if self.rests.get(&p.id).is_some_and(|(m, until)| *m == mid && now < *until) {
            return;
        }
        let mut looks = 0;
        let mut tries = 0;
        // When the next of them is to be looked at.
        let mut next = u64::MAX;
        for i in 0..self.round.len() {
            let ((x, z), far) = self.round[i];
            if far > self.config.reach + self.config.full || x.abs().max(z.abs()) > self.view {
                break;
            }
            if looks == LOOKS || tries == TRIES {
                next = now;
                break;
            }
            let c = (mid.0 + x, mid.1 + z);
            let due = match self.land.get(&c) {
                None => now,
                Some(l) if l.land.is_none() => l.at + ABSENT,
                Some(l) if l.changed => l.at + l.wait,
                Some(_) => u64::MAX,
            };
            if now < due {
                next = next.min(due);
                continue;
            }
            tries += 1;
            let seen = self.look(c);
            looks += seen.is_some() as usize;
            let of = self.land.entry(c).or_default();
            of.at = now;
            if seen.is_none() {
                next = next.min(now + if of.land.is_none() { ABSENT } else { of.wait });
            }
            // What was there stays known when the chunk goes out of play.
            if let Some(seen) = seen {
                of.changed = false;
                of.wait = if of.land.as_deref() == Some(&seen) { (of.wait * 2).clamp(STALE, STALEST) } else { STALE };
                let old = of.land.replace(shared(seen, &self.open.land)).map(|l| l.squares);
                let new = old.is_none();
                // (What was seen of it from afar counts too.)
                let old = old.unwrap_or_else(|| self.squares_afar(c));
                let same = self.land[&c].land.as_ref().is_some_and(|l| l.squares == old);
                // (Those beside one that was only known from afar go by its edge.)
                chunks_round(c, new as i32).for_each(|c| self.beds.forget(c));
                if !same {
                    let r = self.window();
                    self.unsound(|m| (m.0 - c.0).abs().max((m.1 - c.1).abs()) <= r);
                }
            }
        }
        self.rests.insert(p.id, (mid, next));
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
        let known = self.known(c);
        std::array::from_fn(|i| known.from_afar(i) == Some(None))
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
                seas.at(x, z)
            });
            // Mostly it is as it was. (Those beside it go by its edge.)
            if self.seas.get(&c).is_none_or(|was| **was != of) {
                self.seas.insert(c, shared(of, &self.open.seas));
                chunks_round(c, 1).for_each(|c| self.beds.forget(c));
            }
        }
    }

    /// What the waves of a chunk go by.
    fn bed(&self, c: ChunkAt) -> Option<Box<Bed>> {
        let known = self.known(c);
        let squares = std::array::from_fn(|i| {
            // (How deep it is in one place of the square says it for all.)
            let near = known.land.map(|l| l.deep[(i % ACROSS * 4 + 1) + (i / ACROSS * 4 + 1) * 16]);
            let deep = || near.or_else(|| known.from_afar(i).flatten().map(|s| s.0)).unwrap_or_default();
            if known.sea(i).is_some() { deep().max(1) } else { 0 }
        });
        if squares == [0; ACROSS * ACROSS] {
            return None;
        }
        // How high the sea runs in each square, and in those round the chunk.
        const SIDE: usize = ACROSS + 2;
        let mut runs = [0.0; SIDE * SIDE];
        for (x, z) in chunks_round((0, 0), 1) {
            let known = if (x, z) == (0, 0) { &known } else { &self.known((c.0 + x, c.1 + z)) };
            let across = ACROSS as i32;
            let part = |of: i32| (of * across).max(-1)..(of * across + across).min(across + 1);
            for j in part(z) {
                for i in part(x) {
                    let square = i.rem_euclid(across) + j.rem_euclid(across) * across;
                    runs[(i + 1) as usize + (j + 1) as usize * SIDE] = runs_at(known.sea(square as usize));
                }
            }
        }
        // (Each place of the grid is where four squares meet.)
        let share = std::array::from_fn(|i| {
            let k = i % GRID + i / GRID * SIDE;
            ((runs[k] * 0.5 + runs[k + 1] * 0.5) * 0.5 + (runs[k + SIDE] * 0.5 + runs[k + SIDE + 1] * 0.5) * 0.5) as f32
        });
        let other = |l: &&Land| l.deep.iter().enumerate().any(|(k, deep)| *deep != squares[k % 16 / 4 + k / 64 * ACROSS]);
        let columns = known.land.filter(other).map(|l| Box::new(l.deep));
        share.iter().any(|s| *s >= 0.01).then(|| {
            let ground = shared(Ground { share, squares, columns }, &self.open.ground);
            Box::new(Bed { spot: Spot::new(c.0 * 16, c.1 * 16), ground, grain: OnceCell::new(), kept: RefCell::new(None) })
        })
    }

    /// The sea at a place. None: it is not all open water there, or nobody has looked yet.
    fn sea_at(&self, x: f64, z: f64) -> Option<Sea> {
        self.known(chunk_of(x, z)).sea(square_of(x, z))
    }

    /// How deep the water is at a place, as far down as anybody looked.
    fn deep(&self, x: f64, z: f64) -> f64 {
        let known = self.known(chunk_of(x, z));
        let i = (x.floor() as i32 & 15) + (z.floor() as i32 & 15) * 16;
        let near = known.land.map(|l| l.deep[i as usize]);
        near.or_else(|| known.from_afar(square_of(x, z)).flatten().map(|s| s.0)).unwrap_or_default() as f64
    }

    /// How far a place is from the nearest player.
    fn far(&self, x: f64, z: f64) -> f64 {
        self.eyes.iter().map(|e| long(e.x - x, e.z - z) / e.near).fold(f64::MAX, f64::min)
    }

    /// How much of its height the sea may have at a place, from 0 to 1.
    fn share(&self, x: f64, z: f64) -> f64 {
        // Evenly from the middle of one square to the next.
        let (u, v) = (x / 4.0 - 0.5, z / 4.0 - 0.5);
        let (a, b) = (u - u.floor(), v - v.floor());
        let at = |i: f64, j: f64| {
            runs_at(self.sea_at((u.floor() + i) * 4.0 + 2.0, (v.floor() + j) * 4.0 + 2.0))
        };
        (at(0.0, 0.0) * (1.0 - a) + at(1.0, 0.0) * a) * (1.0 - b) + (at(0.0, 1.0) * (1.0 - a) + at(1.0, 1.0) * a) * b
    }

    /// How much of that it has, as ships calm it.
    fn calm_at(&self, x: f64, z: f64) -> f64 {
        self.hulls.values().map(|h| 1.0 - (1.0 - TAMED) * (2.0 - (long(h.x - x, h.z - z) / h.reach)).clamp(0.0, 1.0)).fold(1.0, f64::min)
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
        share * ((self.end() - far) / RIM).clamp(0.0, 1.0) * self.calm_at(x, z) * self.wind.high(x, z) * (of(&m.near, 1.0 - slow) + of(&m.far, slow) - MEAN)
    }

    /// How much of the sea is the slow one so far away.
    fn slow(&self, far: f64) -> f64 {
        ((far - self.config.reach * SLOWS.0) / SLOWS.1).clamp(0.0, 1.0)
    }

    /// How high each place of a chunk is to be for one player (index: x + 16 z).
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    fn rises(&self, now: u64, m: &Time, (cx, cz): ChunkAt, bed: &Bed, eye: &Eye) -> [f32; 256] {
        let mid = long(eye.x - (cx * 16 + 8) as f64, eye.z - (cz * 16 + 8) as f64);
        let edge = 12.0;
        let near = self.slow((mid - edge) / eye.near) < 1.0;
        let far = self.slow((mid + edge) / eye.near) > 0.0;
        let end = if self.sees_far { self.config.far } else { self.config.reach * eye.near };
        let rim = mid + edge > end - RIM;
        // (Here it does not matter where the player is.)
        let same = near && !far && !rim;
        if same {
            let kept = &bed.kept().rises;
            if kept.0 == now {
                return kept.1;
            }
        }
        // (Of the many that are far from everybody nothing is kept.)
        let (near, far) = match (near, far) {
            (false, far) => (None, far.then(|| m.far.grid(&bed.spot))),
            (true, far) => (Some(bed.grid(now, false, &m.near)), far.then(|| bed.grid(now, true, &m.far))),
        };
        // (One thing after another for all 25 places: so the processor does several at once.)
        let mut high = match (near, far) {
            (Some(high), _) | (None, Some(high)) => high,
            (None, None) => [MEAN as f32; GRID * GRID],
        };
        let mut share = bed.ground.share;
        if far.is_some() || rim {
            let (east, south) = ((cx as f64 * 16.0 - eye.x) as f32, (cz as f64 * 16.0 - eye.z) as f32);
            let mut away = [0.0f32; GRID * GRID];
            for (j, row) in away.as_chunks_mut::<GRID>().0.iter_mut().enumerate() {
                let z = south + (j as i32 * STEP) as f32;
                for (i, away) in row.iter_mut().enumerate() {
                    let x = east + (i as i32 * STEP) as f32;
                    *away = (x * x + z * z).sqrt();
                }
            }
            if let (Some(_), Some(far)) = (near, far) {
                let (from, over) = ((self.config.reach * SLOWS.0 * eye.near) as f32, (SLOWS.1 * eye.near) as f32);
                for i in 0..GRID * GRID {
                    let slow = ((away[i] - from) / over).clamp(0.0, 1.0);
                    high[i] = high[i] * (1.0 - slow) + far[i] * slow;
                }
            }
            if rim {
                for i in 0..GRID * GRID {
                    share[i] *= ((end as f32 - away[i]) / RIM as f32).clamp(0.0, 1.0);
                }
            }
        }
        // (Only a few chunks have ships in them.)
        if self.hulls.values().any(|h| long(h.x - (cx * 16 + 8) as f64, h.z - (cz * 16 + 8) as f64) < 2.0 * h.reach + edge) {
            for (i, share) in share.iter_mut().enumerate() {
                *share *= self.calm_at((cx * 16 + (i % GRID) as i32 * STEP) as f64, (cz * 16 + (i / GRID) as i32 * STEP) as f64) as f32;
            }
        }
        let (x, z) = ((cx * 16) as f64, (cz * 16) as f64);
        let mut at = [0.0; GRID * GRID];
        if let Some(runs) = self.wind.even(x + 8.0, z + 8.0) {
            for i in 0..GRID * GRID {
                at[i] = share[i] * runs as f32 * (high[i] - MEAN as f32);
            }
        } else {
            for i in 0..GRID * GRID {
                let runs = self.wind.high(x + ((i % GRID) as i32 * STEP) as f64, z + ((i / GRID) as i32 * STEP) as f64);
                at[i] = share[i] * runs as f32 * (high[i] - MEAN as f32);
            }
        }
        let rises = water::between(&at, &bed.ground.squares, bed.ground.columns.as_deref());
        if same {
            bed.kept().rises = (now, rises);
        }
        rises
    }

    /// Shows every player the sea as high as it is now.
    fn wash(&mut self, now: u64, players: &[Player]) {
        self.eyes = players.iter().map(|p| Eye { x: p.location.x, z: p.location.z, near: if p.edition == Edition::Bedrock { BEDROCK } else { 1.0 } }).collect();
        let m = Time::at(now as f64);
        let mut shown = std::mem::take(&mut self.shown);
        let mut beds = std::mem::take(&mut self.beds);
        let mut whites = std::mem::take(&mut self.white);
        let near = self.round.partition_point(|r| r.1 < NEAR);
        let mut seas = Vec::new();
        for (p, eye) in players.iter().zip(&self.eyes) {
            let Shown { high: of, at } = shown.entry(p.id).or_default();
            let mid = chunk_of(p.location.x, p.location.z);
            seas.clear();
            let white = whites.entry(p.id).or_default();
            if (now + p.id as u64).is_multiple_of(TURN) {
                // What lies behind them now is as it is.
                let end = self.config.far + 48.0;
                of.retain(|c, _| {
                    let near = ((c.0 - mid.0) as f64).hypot((c.1 - mid.1) as f64) * 16.0 <= end;
                    if !near {
                        at.remove(*c);
                        seas.push(self.sea_of(*c, None, None));
                    }
                    near
                });
            }
            // (What is asked of every chunk is worked out once.)
            let together = BEATS.map(|b| (now + p.id as u64).is_multiple_of(b.1));
            // The near ones all, and of the far ones those whose turn it is.
            let turn = &self.turns[(now as usize + near) % TURN as usize];
            // (Those next to a player are all passed over when it is not their time.)
            let [close, next, slow] = [BEATS[0].0, TOGETHER, NEAR].map(|to| self.round.partition_point(|r| r.1 / eye.near < to));
            let of_beat = |b: usize, from: usize, to: usize| if together[b] { &self.round[from..to] } else { &[] };
            // (Of the next ones only those whose beat it is, so none of the others is even looked at.)
            let beat = self.beats[beat_at(now, mid)].iter().filter(|r| (TOGETHER..NEAR).contains(&(r.1 / eye.near)));
            let around = of_beat(0, 0, close).iter().chain(of_beat(1, close, next)).chain(beat).chain(&self.round[slow.min(near)..near]);
            let (mut nones, mut seen) = (None, None);
            for (from, far) in around.chain(turn) {
                let c = (mid.0 + from.0, mid.1 + from.1);
                let (none, first) = (beds.none.has(c, &mut nones), !at.has(c, &mut seen));
                if none && first {
                    continue;
                }
                let far = far / eye.near;
                let when = now + lag(c);
                let due = match BEATS.iter().position(|b| far < b.0) {
                    // Those next to a player all at once, or there are steps where chunks meet.
                    Some(b) if far < TOGETHER => together[b],
                    Some(b) => when.is_multiple_of(BEATS[b].1),
                    // (On Bedrock some of the near ones count as far.)
                    None if far * eye.near < NEAR && !when.is_multiple_of(TURN) => false,
                    None => {
                        let every = TURNS_FAR.iter().find(|b| far < b.0).map_or(1, |b| b.1);
                        first || (when / TURN).is_multiple_of(every)
                    }
                };
                if !due {
                    continue;
                }
                let bed = if none { None } else { beds.get(c, || self.bed(c)) };
                let Some(bed) = bed else {
                    if of.remove(&c).is_some() {
                        at.remove(c);
                        seas.push(self.sea_of(c, None, None));
                        white.remove(&c);
                    }
                    continue;
                };
                let rises = self.rises(now, &m, c, bed, eye);
                let kept = of.get_mut(&c);
                let was = kept.as_ref().map_or([0; 256], |h| h.all());
                let mut new: [i8; 256] = water::steps(&rises, &was, far > HALF);
                if self.wet.contains(&c) {
                    // No wave stands in a ship: the water under her goes no higher than she does.
                    for (k, high) in new.iter_mut().enumerate() {
                        if let Some(ship) = self.covered.get(&(c.0 * 16 + (k as i32 & 15), c.1 * 16 + (k as i32 >> 4))) {
                            *high = (*high).min((water::HALVES * water::under(self.hulls.get(ship).map_or(0.0, |h| h.lift))) as i8);
                        }
                    }
                }
                // (Farther away it is not to be seen among the crests.)
                let mut anew = !water::same(&was, &new);
                if far < HALF + 32.0 && (far >= TOGETHER || together[2]) {
                    // It forms and goes every `BEATS[2]` ticks, and between them only follows the water.
                    let runs = self.wind.high((c.0 * 16 + 8) as f64, (c.1 * 16 + 8) as f64) as f32;
                    let foam = if far < HALF { foam::on(&rises, runs, || bed.grain.get_or_init(|| foam::grain(c))) } else { None };
                    anew |= match (white.get(&c), &foam) {
                        (Some(was), Some(foam)) => !water::same(was, foam),
                        (was, foam) => was.is_some() != foam.is_some(),
                    };
                    match foam {
                        Some(foam) => white.insert(c, foam),
                        None => white.remove(&c),
                    };
                }
                match kept {
                    Some(kept) if anew => kept.set(&new, far >= NEAR),
                    Some(_) => (),
                    None => {
                        at.insert(c);
                        of.insert(c, Heights::new(&new, far >= NEAR));
                    }
                }
                if anew {
                    seas.push(self.sea_of(c, Some(&new), if far < HALF { white.get(&c) } else { None }));
                }
            }
            if now.is_multiple_of(TURN) {
                white.retain(|c, _| {
                    let near = within(c, mid, HALF + 24.0);
                    if let (false, Some(high)) = (near, of.get(c)) {
                        seas.push(self.sea_of(*c, Some(&high.all()), None));
                    }
                    near
                });
            }
            if !seas.is_empty() {
                // (Who left the server is shown nothing any more.)
                let _ = p.show_covered_sea(&foam::BLOCKS, &seas);
            }
        }
        self.shown = shown;
        self.beds = beds;
        self.white = whites;
    }

    /// The sea of a chunk for a player to see, or the real one again.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    fn sea_of(&self, (x, z): ChunkAt, high: Option<&[i8; 256]>, foam: Option<&Foam>) -> CoveredSea {
        let heights = high.map_or(Vec::new(), |h| h.iter().map(|h| h * water::EIGHTHS as i8).collect());
        let cover = high.zip(foam).map_or(Vec::new(), |(h, f)| foam::cover(f, h));
        CoveredSea { sea: ShownSea { chunk: ChunkPos { dimension: Dimension::Overworld, x, z }, y: self.config.sea_level, heights }, cover }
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
                    self.stir(c, 0);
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
        let was = self.shown.values().find_map(|of| of.high.get(&chunk_of(x, z))).map_or(0, |c| c.at(k));
        let rise = self.height(m, x, z).max(1.0 - self.deep(x, z).max(1.0));
        was.max(water::step(rise as f32, was, false)) as i32
    }

    /// Whether something at `l` is as high as the waves there come.
    fn floats(&self, l: &Location) -> bool {
        let high = self.wind.high(l.x, l.z);
        (self.still() - high * MEAN - 2.5..self.still() + high + 3.0).contains(&l.y)
    }

    /// Throws one that floats at `l` so that it stays on the waves, which are as they are `AHEAD` from now
    /// at `soon`.
    fn carry(&mut self, now: u64, soon: &Time, id: i32, l: Location, lies: f64, weight: f64) {
        let last = self.last.insert(id, (l, now));
        let Some((was, then)) = last.filter(|(_, t)| *t < now && now <= *t + ride::EVERY) else { return };
        let took = (now - then) as f64;
        let (vx, vz) = ((l.x - was.x) / took, (l.z - was.z) / took);
        if vx.hypot(vz) > 2.0 {
            return;
        }
        let (x, z) = (l.x + vx * AHEAD, l.z + vz * AHEAD);
        // It lies on the highest of the water there is to be seen under it, now or in a moment: none
        // washes over it.
        let under = [(0.0, 0.0), (0.7, 0.0), (-0.7, 0.0), (0.0, 0.7), (0.0, -0.7)];
        let up = under.iter().map(|(a, b)| self.stands(soon, x + a, z + b)).max().unwrap_or_default() as f64 / water::HALVES as f64;
        let over = l.y - (self.still() - lies);
        if up.abs() < 0.02 && over.abs() < 0.3 {
            return;
        }
        let v = Vec3::new(vx, ride::push(up - over, AHEAD, weight), vz);
        server::set_velocity(id, v);
    }

    fn ride(&mut self, now: u64, players: &[Player]) {
        if now.is_multiple_of(12) {
            self.boats.clear();
            // (Those who are together find the same ones, so that is looked at once.)
            let places: Vec<Location> = players.iter().map(|p| p.location).collect();
            for ball in crowd::balls(&places, 64.0) {
                let near = |e: &Entity| places.iter().any(|p| p.distance(&e.location) <= 64.0);
                self.boats.extend(server::entities_near(ball.middle, ball.radius).into_iter().filter(|e| is_boat(&e.kind) && near(e)).map(|e| e.id));
            }
            self.last.retain(|_, (_, t)| now < *t + 40);
        }
        if !now.is_multiple_of(ride::EVERY) {
            return;
        }
        if self.config.boats {
            let soon = Time::at(now as f64 + AHEAD);
            for id in self.boats.clone() {
                let Some(e) = server::get_entity(id) else { continue };
                if self.floats(&e.location) && server::vehicle(id).is_none() && self.sea_at(e.location.x, e.location.z).is_some() {
                    self.carry(now, &soon, id, e.location, DRAUGHT, 0.04);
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
        self.white.remove(&id);
        let Some(of) = self.shown.remove(&id) else { return };
        let seas: Vec<CoveredSea> = of.high.keys().map(|c| self.sea_of(*c, None, None)).collect();
        // (Who left the server is shown nothing any more.)
        let _ = server::show_covered_sea(id, &[], &seas);
    }

    /// Somebody changed a block at the sea: it is looked at again soon.
    fn changed(&mut self, pos: BlockPos) {
        if pos.dimension == Dimension::Overworld && (-1..6).contains(&(pos.y - self.config.sea_level)) {
            if let Some(l) = self.land.get_mut(&(pos.x >> 4, pos.z >> 4)) {
                (l.changed, l.wait) = (true, 0);
                self.stir((pos.x >> 4, pos.z >> 4), 0);
            }
        }
    }
}

impl Plugin for Groundswell {
    fn content() -> Content {
        foam::content()
    }

    fn enable() -> Result<Self, String> {
        let config = config::read(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("waves").description("Toggle ocean waves").usage("/waves [on|off]").register()?;
        server::schedule(1, 1);
        server::publish(wind::ASK, "");
        info!("Groundswell is ready");
        let round = round(config.far);
        Ok(Groundswell {
            land: Places::default(),
            seas: Places::default(),
            open: Open::default(),
            beds: Beds::default(),
            view: server::get_server_info().view_distance as i32 + 1,
            heard: server::changed_chunks(Dimension::Overworld, 0).upto,
            rests: HashMap::new(),
            sounded: HashMap::new(),
            wind: Wind::new(config.clear),
            afar: Places::default(),
            jobs: HashMap::new(),
            sees_far: false,
            turns: turns(&round),
            beats: beats(&round),
            round,
            shown: HashMap::new(),
            white: HashMap::new(),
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
            self.rests.clear();
            self.land.retain(|c, _| near.contains(&(c.0 >> 4, c.1 >> 4)));
            self.seas.retain(|c, _| near.contains(&(c.0 >> 4, c.1 >> 4)));
            // (There are thousands for each player.)
            if now.is_multiple_of(1200) {
                let far = round((self.config.far / 16.0) as i32 + 8);
                self.beds.keep(&far);
            }
            self.sounded.retain(|id, _| players.iter().any(|p| p.id == *id));
        }
        if now.is_multiple_of(10) {
            self.explore(now, &players);
        }
        if now.is_multiple_of(4) {
            self.find_hulls(&players);
        }
        let config = &self.config;
        self.wind.blow(now, || weather(config));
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
                    self.beds.forget((x, z));
                }
            }
            let r = self.window();
            let away = |m: i32, r: i32| (r * coast::CHUNKS - m).max(m - (r + 1) * coast::CHUNKS + 1);
            self.unsound(|m| away(m.0, region.0).max(away(m.1, region.1)) <= r);
        }
        self.afar.insert(region, (seen.or(old), self.now));
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic != wind::TOPIC {
            // (Never `Unhandled`: then nothing at all would be told any more.)
            return Outcome::Allow;
        }
        if let Err(e) = self.wind.hear(&payload, self.now, &self.config) {
            warn!("cannot read the wind that the weather plugin tells of: {e}");
        }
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
            server::reply("Only players can use /waves.");
            return Outcome::Allow;
        };
        let on = match args.first().map(String::as_str) {
            Some("on") => true,
            Some("off") => false,
            None => self.off.contains(&p.uuid),
            _ => {
                server::reply("§cUsage: /waves [on|off]");
                return Outcome::Allow;
            }
        };
        if on {
            self.off.remove(&p.uuid);
            storage::delete(&off_key(&p.uuid));
            server::reply("§aOcean waves enabled.");
        } else {
            if let Err(e) = storage::set(&off_key(&p.uuid), "1") {
                warn!("{} has the waves off only until they leave: {e}", p.name);
            }
            self.off.insert(p.uuid);
            server::reply("§7Ocean waves disabled. Use §f/waves on§7 to turn them back on.");
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        (args.len() <= 1).then(|| vec!["on".into(), "off".into()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_near_chunk_has_its_beat() {
        let round = round(600.0);
        let near: Vec<_> = round.iter().filter(|r| r.1 < NEAR).map(|r| r.0).collect();
        let (beats, every) = (beats(&round), BEATS[2].1);
        assert_eq!(beats.iter().map(Vec::len).sum::<usize>(), near.len());
        for mid in [(0, 0), (-1237, 88), (400, -9001)] {
            for (now, c) in (77..77 + every).flat_map(|now| near.iter().map(move |c| (now, c))) {
                let due = (now + lag((mid.0 + c.0, mid.1 + c.1))).is_multiple_of(every);
                assert_eq!(beats[beat_at(now, mid)].iter().any(|r| r.0 == *c), due, "{now} {c:?}");
            }
        }
    }

    #[test]
    fn a_chunk_is_there_until_it_is_taken_out() {
        let (mut chunks, mut last) = (Chunks::default(), None);
        let some = [(0, 0), (-1, 5), (15, 15), (16, -16)];
        some.iter().for_each(|c| chunks.insert(*c));
        chunks.remove((15, 15));
        chunks.remove((900, 900));
        let there: Vec<_> = chunks_round((0, 0), 20).filter(|c| chunks.has(*c, &mut last)).collect();
        assert_eq!(there, [(-1, 5), (0, 0), (16, -16)]);
        some.iter().for_each(|c| chunks.remove(*c));
        assert!(chunks.0.is_empty());
    }
}
