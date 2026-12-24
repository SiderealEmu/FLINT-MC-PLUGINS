//! Putting waves on the sea round the players, and carrying what floats there.

use crate::coast::{ACROSS, Land, Sea, Window};
use crate::config::{self, Config};
use crate::content::{self, Look, RISES, Tint};
use crate::ride;
use crate::swell::Moment;
use flint_plugin::prelude::*;
use flint_plugin::{info, storage, warn};
use std::collections::{HashMap, HashSet};

type ChunkAt = (i32, i32);

const TAG: &str = "groundswell";
/// Told to other plugins: `<structure id> <blocks>`, how far the waves lift a moving structure.
pub const LIFT: &str = "groundswell:lift";
/// Chunks looked at in one tick, and after how many ticks again.
const LOOKS: usize = 12;
const STALE: u64 = 400;
/// Pieces of the sea (four blocks each) of all players together.
const MOST_TILES: usize = 4000;
/// How wide a piece is, and how near to a player they are that small. Its blocks are half as wide.
const WIDTHS: [(i32, f64); 3] = [(2, 18.0), (4, 52.0), (8, f64::MAX)];
/// A piece keeps its shape until another fits so much better, in blocks of rise for each block.
const STAYS: f64 = 0.05;
/// After how many ways it is looked up again how much of its height the sea has there.
const ASKS: u32 = 5;
/// How near Bedrock's players have it all, next to Java's.
const BEDROCK: f64 = 0.62;
/// Ticks a piece takes from where it is to where it is sent, by its width.
const GLIDES: [u64; 3] = [8, 12, 16];
/// Over so many blocks the sea grows calm where it is shown no farther.
const RIM: f64 = 32.0;
/// How much of its height the sea has near the shore.
const RIPPLE: f64 = 0.10;
/// With less of its height than this the sea is drawn thin.
const SHALLOWS: f64 = 0.2;
/// Blocks a tick by which its height changes with the weather.
const TURNS: f64 = 0.01;
/// Players higher or deeper than this over the sea have no waves made for them.
const UP: f64 = 100.0;
const DOWN: f64 = 30.0;
/// The blocks' own place is so high over the still sea: they are lit as it is there.
const MIDDLE: f64 = 1.2;
/// How deep a boat lies in still water, and a swimmer.
const DRAUGHT: f64 = 0.366;
const SWIMMER: f64 = 1.3;
/// The sea is so high round a ship at most, as a share, for her deck to stay dry.
const TAMED: f64 = 0.7;

/// Its north-west corner, and how wide it is.
type TileAt = (i32, i32, i32);

/// A piece of the sea that is shown.
struct Tile {
    id: i32,
    tint: Tint,
    look: Look,
    /// Its shape, and by how many quarters it is turned (`fit`).
    shape: (usize, u8),
    share: f64,
    ways: u32,
    /// When it is where it was sent.
    there: u64,
}

/// A player at sea. Everything round one on Bedrock is so much nearer as `near` is under 1:
/// phones and consoles draw fewer pieces.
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

pub struct Groundswell {
    config: Config,
    /// None: it could not be looked at, and when that was.
    land: HashMap<ChunkAt, (Option<Land>, u64)>,
    seas: HashMap<ChunkAt, ([Sea; ACROSS * ACROSS], u64)>,
    /// How high the sea is by now, from the lowest trough to the highest crest.
    high: f64,
    tiles: HashMap<TileAt, Tile>,
    /// What a tile of each kind holds, as the game writes it down.
    items: HashMap<(usize, Look), String>,
    /// Where the players at sea are.
    eyes: Vec<Eye>,
    hulls: HashMap<i32, Hull>,
    shapes: HashMap<i32, (u32, f64)>,
    /// Those whose surroundings were looked at again.
    new_hulls: HashSet<i32>,
    boats: HashSet<i32>,
    /// Where those that ride were last.
    last: HashMap<i32, (Location, u64)>,
    off: HashSet<String>,
    /// Who sees the waves, when some do not.
    seen_by: Option<Vec<String>>,
    /// Item displays that are no part of it.
    other: HashSet<i32>,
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

fn gone(id: i32) {
    server::remove_entity(id);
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
        let from = BlockPos::in_dimension(Dimension::Overworld, cx * 16, self.config.sea_level - 1, cz * 16);
        if !server::is_loaded(from) {
            return None;
        }
        // Two layers of water, and air as high as the highest wave.
        let area = server::read_blocks(from, from.offset(15, 6, 15)).ok()?;
        let good: Vec<(bool, bool)> = area.palette.iter().map(|b| (is_water(b), is_air(b))).collect();
        let is = |i: usize| area.blocks.get(i).and_then(|b| good.get(*b as usize)).copied().unwrap_or_default();
        Some(Land::new(std::array::from_fn(|i| !(0..7).all(|l| if l < 2 { is(i + l * 256).0 } else { is(i + l * 256).1 }))))
    }

    /// Looks at the chunks round the players, the nearest first.
    fn survey(&mut self, now: u64, players: &[Player]) {
        let r = ((self.config.reach + self.config.full) / 16.0).ceil() as i32;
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
        let near = (self.config.reach / 16.0).ceil() as i32 + 2;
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
        let rim = ((self.config.reach - far) / RIM).clamp(0.0, 1.0);
        let calm = self.hulls.values().map(|h| 1.0 - (1.0 - TAMED) * (2.0 - ((h.x - x).hypot(h.z - z) / h.reach)).clamp(0.0, 1.0)).fold(1.0, f64::min);
        share * rim * calm
    }

    /// Blocks the sea stands over the still one at a place.
    fn height(&self, m: &Moment, x: f64, z: f64) -> f64 {
        let share = self.share(x, z);
        if share < 0.01 { 0.0 } else { share * self.high * m.height(x, z) }
    }

    /// How much of its height the sea has at a piece. None where there is land in it.
    fn share_of(&self, (x, z, wide): TileAt) -> Option<f64> {
        for i in 0..(wide / 4).max(1) {
            for j in 0..(wide / 4).max(1) {
                self.sea_at((x + i * 4 + 1) as f64, (z + j * 4 + 1) as f64)?;
            }
        }
        Some(self.share((x + wide / 2) as f64, (z + wide / 2) as f64))
    }

    /// How high a piece is at a moment, its shape if it was `last` before, and its look.
    fn lie(&self, m: &Moment, (x, z, wide): TileAt, share: f64, last: (usize, u8)) -> (f64, (usize, u8), Look) {
        let (x, z) = ((x + wide / 2) as f64, (z + wide / 2) as f64);
        let (h, east, south) = m.slope(x, z);
        if share < SHALLOWS {
            return (h * share * self.high, (0, 0), Look::SHALLOW);
        }
        let shape = fit(east * share * self.high, south * share * self.high, last);
        // Not all pieces of one height have foam at once.
        let other = ((x * 0.37 + z * 0.73).sin() * 43758.5).rem_euclid(1.0) * 0.12 - 0.06;
        let shade = [0.14, 0.28, 0.42, 0.57, 0.72, 0.83].iter().filter(|s| h * share + other > **s).count();
        (h * share * self.high, shape, Look::new(shade, shape.0))
    }

    /// The pieces there should be: small ones near the players, larger ones farther off.
    fn cover(&self) -> HashSet<TileAt> {
        let mut all = HashSet::new();
        let far = |x: i32, z: i32, w: i32| self.far((x + w / 2) as f64, (z + w / 2) as f64);
        let r = (self.config.reach / 8.0).ceil() as i32;
        for e in &self.eyes {
            let mid = ((e.x / 8.0).floor() as i32, (e.z / 8.0).floor() as i32);
            for (i, j) in chunks_round(mid, r) {
                let (x, z) = (i * 8, j * 8);
                if far(x, z, 8) >= self.config.reach {
                    continue;
                }
                if far(x, z, 8) >= WIDTHS[1].1 {
                    all.insert((x, z, 8));
                    continue;
                }
                for (x, z) in [(x, z), (x + 4, z), (x, z + 4), (x + 4, z + 4)] {
                    if far(x, z, 4) >= WIDTHS[0].1 {
                        all.insert((x, z, 4));
                    } else {
                        all.extend([(x, z, 2), (x + 2, z, 2), (x, z + 2, 2), (x + 2, z + 2, 2)]);
                    }
                }
            }
        }
        all
    }

    /// A new piece, as high as it should be right now.
    fn put(&mut self, at: TileAt, high: f64, tint: Tint, look: Look, turn: u8) -> Option<i32> {
        let (x, z, wide) = at;
        let half = wide as f64 / 2.0;
        let place = Location { yaw: 0.0, pitch: 0.0, ..Location::in_dimension(Dimension::Overworld, x as f64 + half, self.still() + MIDDLE, z as f64 + half) };
        let id = server::spawn_model(&content::model(tint, look), place, ModelPose::new(0.0, 0.0)).ok()?;
        let look = format!(
            "{{Tags:[\"{TAG}\"],view_range:4.0f,Rotation:[{}f,0f],transformation:{{translation:[0f,{:.3}f,0f],scale:[{wide}f,{wide}f,{wide}f]}}}}",
            turn as u32 * 90,
            high - MIDDLE
        );
        if server::merge_entity_data(id, &look).is_err() {
            server::remove_entity(id);
            return None;
        }
        let _ = server::set_saved(id, false);
        if self.seen_by.is_some() {
            let _ = server::set_seen_by(id, self.seen_by.as_deref());
        }
        Some(id)
    }

    fn roll(&mut self, now: u64, players: &[Player]) {
        self.eyes = players.iter().map(|p| Eye { x: p.location.x, z: p.location.z, near: if p.edition == Edition::Bedrock { BEDROCK } else { 1.0 } }).collect();
        self.high += (self.weather() - self.high).clamp(-TURNS, TURNS);
        let size = |wide: i32| WIDTHS.iter().position(|w| w.0 == wide).unwrap_or_default();
        let start = Moment::at(now as f64);
        let moments = GLIDES.map(|t| Moment::at((now + t) as f64));
        if now.is_multiple_of(5) {
            let want = self.cover();
            self.tiles.retain(|at, t| {
                let stays = want.contains(at);
                if !stays {
                    gone(t.id);
                }
                stays
            });
            for at in want {
                if self.tiles.contains_key(&at) || self.tiles.len() >= MOST_TILES {
                    continue;
                }
                let Some(share) = self.share_of(at).filter(|s| *s > 0.01) else { continue };
                let (high, shape, look) = self.lie(&start, at, share, (0, 0));
                let tint = Tint::of(&server::biome(BlockPos::in_dimension(Dimension::Overworld, at.0 + at.2 / 2, self.config.sea_level, at.1 + at.2 / 2)));
                if let Some(id) = self.put(at, high, tint, look, shape.1) {
                    // Not all of them are sent on in the same tick.
                    let there = now + 1 + (at.0 / at.2 * 5 + at.1 / at.2 * 3).rem_euclid(GLIDES[size(at.2)] as i32) as u64;
                    self.tiles.insert(at, Tile { id, tint, look, shape, share, ways: 0, there });
                }
            }
        }
        let mut tiles = std::mem::take(&mut self.tiles);
        tiles.retain(|at, t| {
            if now < t.there {
                return true;
            }
            let takes = GLIDES[size(at.2)];
            t.ways += 1;
            if t.ways.is_multiple_of(ASKS) {
                let Some(share) = self.share_of(*at).filter(|s| *s > 0.01) else {
                    gone(t.id);
                    return false;
                };
                t.share = share;
            }
            let (high, shape, look) = self.lie(&moments[size(at.2)], *at, t.share, t.shape);
            t.there = now + takes;
            let mut to = format!("{{start_interpolation:0,interpolation_duration:{takes},transformation:{{translation:[0f,{:.3}f,0f]}}", high - MIDDLE);
            if look != t.look && let Some(item) = self.item(t.tint, look) {
                to += &format!(",item:{item}");
                t.look = look;
            }
            if shape.1 != t.shape.1 {
                // (That is done at once, without a glide.)
                to += &format!(",Rotation:[{}f,0f]", shape.1 as u32 * 90);
            }
            t.shape = shape;
            to.push('}');
            server::merge_entity_data(t.id, &to).is_ok()
        });
        self.tiles = tiles;
    }

    /// What a tile of a kind holds. (Asked of one that is made for that and taken away again.)
    fn item(&mut self, tint: Tint, look: Look) -> Option<String> {
        let key = (tint as usize, look);
        if !self.items.contains_key(&key) {
            let e = self.eyes.first()?;
            let id = server::spawn_model(&content::model(tint, look), Location::in_dimension(Dimension::Overworld, e.x, self.still() - 40.0, e.z), ModelPose::new(0.0, 0.0)).ok()?;
            let data = server::entity_data(id);
            server::remove_entity(id);
            self.items.insert(key, part(&data?, "item")?);
        }
        self.items.get(&key).cloned()
    }

    // ---------- what is on the sea ----------

    fn find_hulls(&mut self, players: &[Player]) {
        let ids = server::structures();
        self.shapes.retain(|id, _| ids.contains(id));
        self.hulls.retain(|id, _| ids.contains(id));
        self.new_hulls.retain(|id| ids.contains(id));
        for id in ids {
            let Some(s) = server::get_structure(id) else { continue };
            let near = players.iter().any(|p| away(&p.location, s.at.x, s.at.z) < 128.0);
            if self.shapes.get(&id).is_none_or(|(n, _)| *n != s.blocks) {
                let reach = server::structure_blocks(id).iter().map(|b| (b.x as f64).hypot(b.z as f64)).fold(0.0, f64::max) + 1.0;
                self.shapes.insert(id, (s.blocks, reach));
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
            let reach = self.shapes[&id].1;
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
            let goal = under.iter().map(|(x, z)| self.height(&m, h.x + x, h.z + z) * TAMED).sum::<f64>() / under.len() as f64;
            h.lift += (goal - h.lift).clamp(-0.12, 0.12);
            if (h.lift - h.told).abs() > 0.02 || h.lift == 0.0 && h.told != 0.0 {
                h.told = h.lift;
                server::publish(LIFT, &format!("{id} {:.3}", h.lift));
            }
        }
        self.hulls = hulls;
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
        let m = Moment::at(now as f64 + ahead);
        // The highest under all of it: it must not sink into the front of a wave.
        let up = [(0.0, 0.0), (0.7, 0.0), (-0.7, 0.0), (0.0, 0.7), (0.0, -0.7)].iter().map(|(a, b)| self.height(&m, x + a, z + b)).fold(0.0, f64::max);
        let over = l.y - (self.still() - lies);
        if up < 0.02 && over < 0.3 {
            return;
        }
        // The waves are no water to lie in: they go over the top of it.
        let goal = up + (lies + 0.1) * (up * 5.0).min(1.0);
        let v = Vec3::new(vx, ride::push(goal - over, ahead, weight), vz);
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
        let floats = |y: f64, still: f64| (still - 1.6..still + high + 3.0).contains(&y);
        if self.config.boats {
            for id in self.boats.clone() {
                let Some(e) = server::get_entity(id) else { continue };
                if floats(e.location.y, self.still()) && server::vehicle(id).is_none() && self.sea_at(e.location.x, e.location.z).is_some() {
                    self.carry(now, id, e.location, DRAUGHT, 0.04);
                }
            }
        }
        if self.config.swimmers {
            for p in players {
                let l = p.location;
                let flies = server::get_flight(p.id).is_some_and(|f| f.flying) || p.game_mode == GameMode::Spectator;
                let here = floats(l.y + SWIMMER - 0.4, self.still()) && !flies && server::vehicle(p.id).is_none();
                // (On deck, or on a block somebody put there, one does not swim.)
                let feet = server::get_block(l.block());
                let wet = is_water(&feet) || self.last.contains_key(&p.id) && is_air(&feet) && {
                    let under = server::get_block(l.offset(0.0, -0.6, 0.0).block());
                    is_air(&under) || is_water(&under)
                };
                if here && wet && self.sea_at(l.x, l.z).is_some() {
                    self.carry(now, p.id, l, SWIMMER, 0.08);
                } else {
                    self.last.remove(&p.id);
                }
            }
        }
    }

    // ---------- the rest ----------

    fn clear(&mut self) {
        for t in std::mem::take(&mut self.tiles).into_values() {
            gone(t.id);
        }
    }

    /// Takes away what the world kept from the time before.
    fn sweep(&mut self, players: &[Player]) {
        let ours: HashSet<i32> = self.tiles.values().map(|t| t.id).collect();
        if self.other.len() > 4000 {
            self.other.clear();
        }
        for p in players {
            for e in server::entities_near(p.location, self.config.reach + 48.0) {
                if e.kind != "minecraft:item_display" || ours.contains(&e.id) || self.other.contains(&e.id) {
                    continue;
                }
                if server::entity_data(e.id).is_some_and(|d| d.contains(&format!("\"{TAG}\""))) {
                    server::remove_entity(e.id);
                } else {
                    self.other.insert(e.id);
                }
            }
        }
    }

    /// Who has turned the waves off is not shown them.
    fn tell_who_sees(&mut self) {
        let players = server::online_players();
        let some_do_not = players.iter().any(|p| self.off.contains(&p.uuid));
        let new = some_do_not.then(|| players.iter().filter(|p| !self.off.contains(&p.uuid)).map(|p| p.uuid.clone()).collect::<Vec<_>>());
        if new == self.seen_by {
            return;
        }
        self.seen_by = new;
        for t in self.tiles.values() {
            let _ = server::set_seen_by(t.id, self.seen_by.as_deref());
        }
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

/// The shape that is most like a slope to the east and to the south, and by how many quarters,
/// clockwise seen from above, it is turned for that. It stays the `last` one if that is nearly as good.
fn fit(east: f64, south: f64, last: (usize, u8)) -> (usize, u8) {
    let off = |(k, turn): (usize, u8)| {
        let (mut e, mut s) = RISES[k];
        for _ in 0..turn {
            (e, s) = (-s, e);
        }
        (e - east).hypot(s - south)
    };
    let all = std::iter::once((0, 0)).chain((1..RISES.len()).flat_map(|k| (0..4).map(move |t| (k, t))));
    let best = all.min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(last);
    if off(best) + STAYS < off(last) { best } else { last }
}

/// The compound that a compound written down has under `key` at its top.
fn part(data: &str, key: &str) -> Option<String> {
    let (mut depth, mut quote, mut skip) = (0, None, false);
    let mut from = None;
    for (i, c) in data.char_indices() {
        if skip {
            skip = false;
            continue;
        }
        match (quote, c) {
            (Some(_), '\\') => skip = true,
            (Some(q), _) if q == c => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '{' | '[') => {
                if depth == 1 && c == '{' && data[..i].trim_end().trim_end_matches(':').trim_end().trim_end_matches('"').ends_with(key) {
                    from = Some(i);
                }
                depth += 1;
            }
            (None, '}' | ']') => {
                depth -= 1;
                if let (1, Some(f)) = (depth, from) {
                    return Some(data[f..=i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_has_the_shape_of_the_slope() {
        assert_eq!(fit(0.45, 0.05, (0, 0)), (2, 0));
        // It rises to the south: turned once.
        assert_eq!(fit(0.0, 0.24, (0, 0)), (1, 1));
        assert_eq!(fit(-0.25, 0.25, (0, 0)), (3, 1));
        assert_eq!(fit(-0.02, -0.5, (0, 0)), (2, 3));
        // Between two it keeps what it is.
        assert_eq!((fit(0.13, 0.0, (0, 0)), fit(0.13, 0.0, (1, 0))), ((0, 0), (1, 0)));
    }

    #[test]
    fn a_part_is_found_in_what_is_written_down() {
        let data = r#"{Tags:["item:{"],a:{item:{no:1b}},item:{id:"x",components:{"a:b":"}\""}},z:{}}"#;
        assert_eq!(part(data, "item").as_deref(), Some(r#"{id:"x",components:{"a:b":"}\""}}"#));
        assert_eq!(part("{a:1b}", "item"), None);
    }
}

impl Plugin for Groundswell {
    fn content() -> Content {
        content::content()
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
            tiles: HashMap::new(),
            items: HashMap::new(),
            eyes: Vec::new(),
            hulls: HashMap::new(),
            shapes: HashMap::new(),
            new_hulls: HashSet::new(),
            boats: HashSet::new(),
            last: HashMap::new(),
            off: server::online_players().into_iter().map(|p| p.uuid).filter(|u| storage::get(&off_key(u)).is_some()).collect(),
            seen_by: None,
            other: HashSet::new(),
            config,
        })
    }

    fn disable(&mut self) {
        self.clear();
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let now = server::current_tick();
        let mut players = server::online_players();
        players.retain(|p| self.at_sea(p));
        self.survey(now, &players);
        for (i, p) in players.iter().enumerate() {
            if (now + i as u64 * 7).is_multiple_of(20) {
                self.sound(now, p);
            }
        }
        if now.is_multiple_of(20) {
            self.tell_who_sees();
            let near = |c: &ChunkAt| players.iter().any(|p| (c.0 * 16 - p.location.x as i32).abs().max((c.1 * 16 - p.location.z as i32).abs()) < 320);
            self.land.retain(|c, _| near(c));
            self.seas.retain(|_, s| now < s.1 + 200);
        }
        if now.is_multiple_of(200) {
            self.sweep(&players);
        }
        if now.is_multiple_of(4) {
            self.find_hulls(&players);
        }
        self.roll(now, &players);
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
        self.tell_who_sees();
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        (args.len() <= 1).then(|| vec!["on".into(), "off".into()])
    }
}
