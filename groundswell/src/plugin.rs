//! Showing players the sea as high as its waves are, and carrying what floats there.

use crate::coast::{ACROSS, Land, Sea, Window};
use crate::config::{self, Config};
use crate::ride;
use crate::swell::Moment;
use crate::water;
use flint_plugin::prelude::*;
use flint_plugin::{info, storage, warn};
use std::collections::{HashMap, HashSet};

type ChunkAt = (i32, i32);

/// Told to other plugins: `<structure id> <blocks>`, how far the waves lift a moving structure.
pub const LIFT: &str = "groundswell:lift";
/// Chunks looked at in one tick, and after how many ticks again.
const LOOKS: usize = 12;
const STALE: u64 = 400;
/// How near Bedrock's players have it all, next to Java's.
const BEDROCK: f64 = 0.62;
/// Over so many blocks the sea grows calm where it is shown no farther.
const RIM: f64 = 32.0;
/// How much of its height the sea has near the shore.
const RIPPLE: f64 = 0.18;
/// Blocks a tick by which its height changes with the weather.
const TURNS: f64 = 0.01;
/// The waves rise from here: what is lower is a trough.
const MEAN: f64 = 0.42;
/// Layers of water that are looked at for the deepest trough, and of air for the highest wave.
const WET: usize = 8;
const DRY: usize = 9;
/// Blocks shown by one call.
const PART: usize = 4000;
/// After how many ticks the sea is looked at again, by how far away it is.
const BEATS: [(f64, i64); 3] = [(40.0, 4), (72.0, 8), (104.0, 12)];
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

pub struct Groundswell {
    config: Config,
    /// None: it could not be looked at, and when that was.
    land: HashMap<ChunkAt, (Option<Land>, u64)>,
    seas: HashMap<ChunkAt, ([Sea; ACROSS * ACROSS], u64)>,
    /// How high the sea is by now, from the lowest trough to the highest crest.
    high: f64,
    /// How high each place is shown to each player, by chunk.
    shown: HashMap<i32, HashMap<ChunkAt, [i8; 256]>>,
    now: u64,
    /// How far round a player the sea moves.
    reach: f64,
    /// Where the players at sea are.
    eyes: Vec<Eye>,
    hulls: HashMap<i32, Hull>,
    shapes: HashMap<i32, Shape>,
    /// The places that ships cover, and which ship does.
    covered: HashMap<(i32, i32), i32>,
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
        Some(Land::new(std::array::from_fn(|i| {
            let open = (WET..WET + DRY).all(|l| is(i + l * 256).1);
            if open { (0..WET).rev().take_while(|l| is(i + l * 256).0).count() as u8 } else { 0 }
        })))
    }

    /// Looks at the chunks round the players, the nearest first.
    fn survey(&mut self, now: u64, players: &[Player]) {
        let r = ((self.reach + self.config.full) / 16.0).ceil() as i32;
        let mut wanted: Vec<(i32, ChunkAt)> = Vec::new();
        for p in players {
            let mid = chunk_of(p.location.x, p.location.z);
            for c in chunks_round(mid, r) {
                let age = match self.land.get(&c) {
                    None => u64::MAX,
                    // Not there yet: try again soon.
                    Some((None, at)) => (now - at) * 20,
                    Some((Some(_), at)) => now - at,
                };
                if age > STALE {
                    let far = (c.0 - mid.0).abs().max((c.1 - mid.1).abs());
                    wanted.push((if age == u64::MAX { far } else { far + 100 }, c));
                }
            }
        }
        wanted.sort_unstable();
        wanted.dedup();
        for (_, c) in wanted.into_iter().take(LOOKS) {
            let seen = self.look(c);
            // What was there stays known when the chunk goes out of play.
            let old = self.land.remove(&c).and_then(|l| l.0);
            self.land.insert(c, (seen.or(old), now));
        }
    }

    /// Works out how high the sea may run round one player.
    fn sound(&mut self, now: u64, p: &Player) {
        let near = (self.reach / 16.0).ceil() as i32 + 2;
        let r = near + (self.config.full / 16.0).ceil() as i32;
        let mid = chunk_of(p.location.x, p.location.z);
        let across = ACROSS as i32;
        let w = Window { corner: [(mid.0 - r) * across, (mid.1 - r) * across], size: (2 * r + 1) as usize * ACROSS };
        let mut land = vec![false; w.size * w.size];
        for c in chunks_round(mid, r) {
            let Some((Some(l), _)) = self.land.get(&c) else { continue };
            for (i, s) in l.squares.iter().enumerate() {
                let x = (c.0 * across - w.corner[0]) as usize + i % ACROSS;
                let z = (c.1 * across - w.corner[1]) as usize + i / ACROSS;
                land[x + z * w.size] = *s;
            }
        }
        let seas = w.seas(self.config.begin, self.config.full, |x, z| land[(x - w.corner[0]) as usize + (z - w.corner[1]) as usize * w.size]);
        for c in chunks_round(mid, near) {
            let of = std::array::from_fn(|i| {
                let x = (c.0 * across - w.corner[0]) as usize + i % ACROSS;
                let z = (c.1 * across - w.corner[1]) as usize + i / ACROSS;
                seas[x + z * w.size]
            });
            self.seas.insert(c, (of, now));
        }
    }

    /// The sea at a place. None: it is not all open water there, or nobody has looked yet.
    fn sea_at(&self, x: f64, z: f64) -> Option<Sea> {
        let c = chunk_of(x, z);
        let i = ((x.floor() as i32 & 15) / 4 + (z.floor() as i32 & 15) / 4 * ACROSS as i32) as usize;
        let open = matches!(self.land.get(&c), Some((Some(l), _)) if !l.squares[i]);
        open.then(|| self.seas.get(&c).map(|s| s.0[i])).flatten()
    }

    /// How deep the water is at a place, as far down as anybody looked.
    fn deep(&self, x: f64, z: f64) -> f64 {
        let i = (x.floor() as i32 & 15) + (z.floor() as i32 & 15) * 16;
        self.land.get(&chunk_of(x, z)).and_then(|l| l.0.as_ref()).map_or(0.0, |l| l.deep[i as usize] as f64)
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

    /// How much of its height the sea has at a place, from 0 to 1.
    fn share(&self, x: f64, z: f64) -> f64 {
        // Evenly from the middle of one square to the next.
        let (u, v) = (x / 4.0 - 0.5, z / 4.0 - 0.5);
        let (a, b) = (u - u.floor(), v - v.floor());
        let at = |i: f64, j: f64| {
            let s = self.sea_at((u.floor() + i) * 4.0 + 2.0, (v.floor() + j) * 4.0 + 2.0).unwrap_or_default();
            s.big + (1.0 - s.big) * s.small * RIPPLE
        };
        let share = (at(0.0, 0.0) * (1.0 - a) + at(1.0, 0.0) * a) * (1.0 - b) + (at(0.0, 1.0) * (1.0 - a) + at(1.0, 1.0) * a) * b;
        let far = self.far(x, z);
        let rim = ((self.reach - far) / RIM).clamp(0.0, 1.0);
        let calm = self.hulls.values().map(|h| 1.0 - (1.0 - TAMED) * (2.0 - ((h.x - x).hypot(h.z - z) / h.reach)).clamp(0.0, 1.0)).fold(1.0, f64::min);
        share * rim * calm
    }

    /// Blocks the sea stands over the still one at a place.
    fn height(&self, m: &Moment, x: f64, z: f64) -> f64 {
        let share = self.share(x, z);
        if share < 0.01 { 0.0 } else { share * self.high * (m.height(x, z) - MEAN) }
    }

    /// How high each place of a chunk is to be, by x and then z.
    fn rises(&self, m: &Moment, (cx, cz): ChunkAt) -> Option<[f64; 256]> {
        // Every four blocks, and evenly between.
        let at: [[f64; 5]; 5] = std::array::from_fn(|i| std::array::from_fn(|j| self.height(m, (cx * 16 + i as i32 * 4) as f64, (cz * 16 + j as i32 * 4) as f64)));
        at.iter().flatten().any(|h| *h != 0.0).then(|| {
            let land = self.land.get(&(cx, cz)).and_then(|l| l.0.as_ref());
            let open: [bool; 16] = std::array::from_fn(|i| self.sea_at((cx * 16 + (i as i32 & 3) * 4 + 1) as f64, (cz * 16 + (i as i32 >> 2) * 4 + 1) as f64).is_some());
            std::array::from_fn(|k| {
                let (x, z) = (k >> 4, k & 15);
                let (i, j, a, b) = (x / 4, z / 4, (x % 4) as f64 / 4.0 + 0.125, (z % 4) as f64 / 4.0 + 0.125);
                if !open[i + j * 4] {
                    return 0.0;
                }
                let high = (at[i][j] * (1.0 - a) + at[i + 1][j] * a) * (1.0 - b) + (at[i][j + 1] * (1.0 - a) + at[i + 1][j + 1] * a) * b;
                // Over a sandbank some water is left in the deepest trough.
                high.max(1.0 - land.map_or(1.0, |l| l.deep[x + z * 16] as f64))
            })
        })
    }

    /// Shows every player the sea as high as it is now.
    fn wash(&mut self, now: u64, players: &[Player]) {
        self.eyes = players.iter().map(|p| Eye { x: p.location.x, z: p.location.z, near: if p.edition == Edition::Bedrock { BEDROCK } else { 1.0 } }).collect();
        self.high += (self.weather() - self.high).clamp(-TURNS, TURNS);
        let m = Moment::at(now as f64);
        let r = (self.reach / 16.0).ceil() as i32 + 1;
        let mut full = None;
        let mut shown = std::mem::take(&mut self.shown);
        // Of the same chunk for several players.
        let mut known: HashMap<ChunkAt, Option<[f64; 256]>> = HashMap::new();
        for p in players {
            let of = shown.entry(p.id).or_default();
            let mid = chunk_of(p.location.x, p.location.z);
            let mut blocks = Vec::new();
            let mut all: Vec<ChunkAt> = chunks_round(mid, r).collect();
            all.extend(of.keys().filter(|c| (c.0 - mid.0).abs() > r || (c.1 - mid.1).abs() > r));
            for c in all {
                let far = away(&p.location, (c.0 * 16 + 8) as f64, (c.1 * 16 + 8) as f64);
                let every = BEATS.iter().find(|b| far < b.0).map_or(16, |b| b.1);
                if (now as i64 + (c.0 * 5 + c.1 * 3) as i64).rem_euclid(every) != 0 {
                    continue;
                }
                let rises = *known.entry(c).or_insert_with(|| self.rises(&m, c));
                if rises.is_none() && !of.contains_key(&c) {
                    continue;
                }
                let was = of.entry(c).or_insert([0; 256]);
                for (k, was) in was.iter_mut().enumerate() {
                    let mut high = rises.map_or(0, |r| water::step(r[k], *was as i32));
                    // No wave stands in a ship: the water under her goes no higher than she does.
                    if let Some(ship) = self.covered.get(&(c.0 * 16 + (k as i32 >> 4), c.1 * 16 + (k as i32 & 15))) {
                        high = high.min(water::under(self.hulls.get(ship).map_or(0.0, |h| h.lift)));
                    }
                    blocks.extend(self.changes(c, k, *was as i32, high));
                    *was = high as i8;
                }
                if rises.is_none() {
                    of.remove(&c);
                }
            }
            let told = blocks.chunks(PART).try_for_each(|part| server::show_blocks(p.id, part));
            if let Err(e) = told {
                full = Some((p.id, e));
            }
        }
        self.shown = shown;
        if let Some((id, e)) = full {
            // A Flint that shows a player fewer blocks. The waves begin again, nearer.
            self.flatten(id);
            if self.reach > 32.0 {
                self.reach = (self.reach * 0.7).max(32.0);
                warn!("{e}, so the waves end {:.0} blocks from a player", self.reach);
            }
        }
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
    }

    /// Ships rise and fall with the waves that come to them.
    fn heave(&mut self, now: u64) {
        let m = Moment::at(now as f64 + 2.0);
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
    fn stands(&self, m: &Moment, x: f64, z: f64) -> i32 {
        let k = ((x.floor() as i32 & 15) as usize) << 4 | (z.floor() as i32 & 15) as usize;
        let was = self.shown.values().find_map(|of| of.get(&chunk_of(x, z))).map_or(0, |c| c[k] as i32);
        let rise = self.height(m, x, z).max(1.0 - self.deep(x, z).max(1.0));
        was.max(water::step(rise, was))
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
        let soon = Moment::at(now as f64 + ahead);
        let under = [(0.0, 0.0), (0.7, 0.0), (-0.7, 0.0), (0.0, 0.7), (0.0, -0.7)];
        let up = under.iter().map(|(a, b)| self.stands(&soon, x + a, z + b)).max().unwrap_or_default() as f64;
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
        let blocks: Vec<ShownBlock> = of.iter().flat_map(|(c, was)| was.iter().enumerate().flat_map(|(k, was)| self.changes(*c, k, *was as i32, 0))).collect();
        // (Who left the server is shown nothing any more.)
        let _ = blocks.chunks(PART).try_for_each(|part| server::show_blocks(id, part));
    }

    /// What there is to show at a place of a chunk when the sea there goes from one height to another.
    fn changes(&self, c: ChunkAt, k: usize, was: i32, high: i32) -> impl Iterator<Item = ShownBlock> + use<> {
        let (x, y, z) = (c.0 * 16 + (k as i32 >> 4), self.config.sea_level, c.1 * 16 + (k as i32 & 15));
        water::change(was, high).map(move |(up, block)| ShownBlock { pos: BlockPos::in_dimension(Dimension::Overworld, x, y + up, z), block: block.map(str::to_string) })
    }

    /// Somebody changed a block at the sea: it is looked at again soon.
    fn changed(&mut self, pos: BlockPos) {
        if pos.dimension == Dimension::Overworld && (-1..6).contains(&(pos.y - self.config.sea_level)) {
            if let Some(l) = self.land.get_mut(&(pos.x >> 4, pos.z >> 4)) {
                l.1 = l.1.saturating_sub(STALE);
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
            land: HashMap::new(),
            seas: HashMap::new(),
            high: config.clear,
            reach: config.reach,
            shown: HashMap::new(),
            now: server::current_tick(),
            eyes: Vec::new(),
            hulls: HashMap::new(),
            shapes: HashMap::new(),
            covered: HashMap::new(),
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
        self.survey(now, &players);
        for (i, p) in players.iter().enumerate() {
            if (now + i as u64 * 7).is_multiple_of(20) {
                self.sound(now, p);
            }
        }
        if now.is_multiple_of(20) {
            let near = |c: &ChunkAt| players.iter().any(|p| (c.0 * 16 - p.location.x as i32).abs().max((c.1 * 16 - p.location.z as i32).abs()) < 320);
            self.land.retain(|c, _| near(c));
            self.seas.retain(|_, s| now < s.1 + 200);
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
