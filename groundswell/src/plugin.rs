//! Putting waves on the sea round the players, and carrying what floats there.

use crate::coast::{ACROSS, Land, Sea, Window};
use crate::config::{self, Config};
use crate::content::{self, Tint};
use crate::ride;
use crate::rng::Rng;
use crate::roll::{self, PACE, Step, Wave, Way};
use crate::shape::WIDE;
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
/// Waves of all players together.
const MOST_WAVES: usize = 400;
/// Players higher or deeper than this over the sea have no waves made for them.
const UP: f64 = 100.0;
const DOWN: f64 = 30.0;
/// The models are drawn at a quarter of their size, and their middle is so high over the foot.
const SCALE: f64 = 4.0;
const MIDDLE: f64 = 5.5;
/// Ticks the spray of a breaking wave hangs in the air.
const SPRAY: u64 = 9;
/// Water left free between two waves.
const APART: f64 = 5.0;
/// How deep a boat lies in still water, and a swimmer.
const DRAUGHT: f64 = 0.366;
const SWIMMER: f64 = 1.3;
/// How far off a ship feels a wave, and which share of its height lifts her.
const FEELS: f64 = 14.0;
const HEAVE: f64 = 0.25;

/// A wave on the sea, and the models that show it.
struct Rolling {
    wave: Wave,
    tint: Tint,
    models: Vec<i32>,
    /// At which of the `PACE` ticks it steps.
    beat: u64,
    stepped: u64,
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
    rng: Rng,
    /// None: it could not be looked at, and when that was.
    land: HashMap<ChunkAt, (Option<Land>, u64)>,
    seas: HashMap<ChunkAt, ([Sea; ACROSS * ACROSS], u64)>,
    waves: Vec<Rolling>,
    /// What hangs in the air for a moment, and since when.
    spray: Vec<(u64, i32)>,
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

    fn high(&self) -> f64 {
        match server::get_weather() {
            Weather::Clear => self.config.clear,
            Weather::Rain => self.config.rain,
            Weather::Thunder => self.config.thunder,
        }
    }

    /// The largest a wave may be where it stands and one block on; none where it cannot be.
    fn may(&self, w: &Wave, high: f64) -> Option<usize> {
        let ((dx, dz), (ax, az)) = (w.way.along(), w.way.across());
        let mut may = usize::MAX;
        for (_, x, z) in w.middles() {
            for u in [-5.5, -2.0, 2.0, 5.5, 7.0] {
                for v in [-5.5, -2.0, 2.0, 5.5] {
                    let at = (x as f64 + dx as f64 * u + ax as f64 * v, z as f64 + dz as f64 * u + az as f64 * v);
                    may = may.min(roll::largest(self.sea_at(at.0, at.1)?, high)?);
                }
            }
        }
        Some(may)
    }

    // ---------- the waves ----------

    /// All run the same way, another one each day.
    fn way(&self) -> Way {
        let day = server::game_time() / 24000;
        Way((Rng::new(day.wrapping_mul(0x9E37_79B9)).next() >> 60) as u8 & 3)
    }

    fn put(&self, name: &str, at: Location, way: Way) -> Option<i32> {
        let id = server::spawn_model(name, at, ModelPose::new(0.0, way.0 as f32 * 90.0)).ok()?;
        let look = format!("{{Tags:[\"{TAG}\"],view_range:3.0f,transformation:{{scale:[{SCALE:.1}f,{SCALE:.1}f,{SCALE:.1}f]}}}}");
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

    fn place(&self, x: i32, z: i32) -> Location {
        Location { yaw: 0.0, pitch: 0.0, ..Location::in_dimension(Dimension::Overworld, x as f64, self.still() + MIDDLE, z as f64) }
    }

    fn show(&self, w: &Wave, tint: Tint) -> Vec<i32> {
        w.middles().filter_map(|(piece, x, z)| self.put(&content::model(tint, w.rank, piece), self.place(x, z), w.way)).collect()
    }

    /// New waves where there are fewer than there should be.
    fn raise(&mut self, now: u64, players: &[Player]) {
        let (high, way) = (self.high(), self.way());
        let storm = server::get_weather() == Weather::Thunder;
        let want = if storm { self.config.storm } else { self.config.waves };
        let reach = self.config.reach;
        for p in players {
            let l = p.location;
            let there = self.waves.iter().filter(|r| { let m = r.wave.middle(); away(&l, m.0, m.1) < reach }).count();
            if there >= want || self.waves.len() >= MOST_WAVES {
                continue;
            }
            for _ in 0..8 {
                // As many near as far for the same water.
                let (turn, far) = (self.rng.unit() * std::f64::consts::TAU, self.rng.unit().sqrt() * reach);
                let (dx, dz) = way.along();
                // They come on, so more of them begin before a player than behind.
                let (x, z) = (l.x + turn.cos() * far - dx as f64 * 16.0, l.z + turn.sin() * far - dz as f64 * 16.0);
                let Some(most) = self.sea_at(x, z).and_then(|s| roll::largest(s, high)) else { continue };
                // Among the high ones there are lower ones.
                let most = if self.rng.chance(if storm { 0.75 } else { 0.55 }) { most } else { most.saturating_sub(1 + self.rng.below(2)) };
                let pieces = match most {
                    0 => 1,
                    1 => 1 + self.rng.below(2),
                    _ => 2 + self.rng.below(3),
                };
                let (ax, az) = way.across();
                let back = WIDE * (pieces as i32 - 1) / 2;
                let lasts = 12 + self.rng.below(30) as u32;
                let w = Wave::new(way, x.floor() as i32 - ax * back, z.floor() as i32 - az * back, pieces, most, lasts);
                if self.may(&w, high).is_none() || self.waves.iter().any(|r| crowded(&r.wave, &w)) || self.hulls.values().any(|h| w.from(h.x, h.z) < h.reach + 8.0) {
                    continue;
                }
                let m = w.middle();
                let tint = Tint::of(&server::biome(BlockPos::in_dimension(Dimension::Overworld, m.0 as i32, self.config.sea_level, m.1 as i32)));
                let models = self.show(&w, tint);
                self.waves.push(Rolling { wave: w, tint, models, beat: self.rng.next() % PACE, stepped: now });
                break;
            }
        }
    }

    fn roll(&mut self, now: u64, players: &[Player]) {
        let high = self.high();
        let far = self.config.reach + 30.0;
        let mut waves = std::mem::take(&mut self.waves);
        waves.retain_mut(|r| {
            if now % PACE != r.beat {
                return true;
            }
            let (mx, mz) = r.wave.middle();
            let seen = players.iter().any(|p| away(&p.location, mx, mz) < far);
            // On a ship it breaks.
            let hit = self.hulls.values().any(|h| r.wave.from(h.x, h.z) < h.reach + 1.0);
            let may = self.may(&r.wave, high).filter(|_| seen);
            let may = if hit && !r.wave.is_breaking() { may.map(|_| 0) } else { may };
            let before = r.wave.rank;
            let step = r.wave.step(may);
            r.stepped = now;
            match step {
                Step::Gone => {
                    r.models.drain(..).for_each(gone);
                    return false;
                }
                Step::Turned => {
                    let new = self.show(&r.wave, r.tint);
                    r.models.drain(..).for_each(gone);
                    r.models = new;
                }
                Step::On | Step::Broke => {
                    for (id, (_, x, z)) in r.models.iter().zip(r.wave.middles()) {
                        server::teleport(*id, self.place(x, z));
                    }
                }
            }
            if before >= 2 && (step == Step::Broke || r.wave.is_breaking() && step == Step::Turned) {
                let (dx, dz) = r.wave.way.along();
                for (i, (_, x, z)) in r.wave.middles().enumerate() {
                    let mut at = self.place(x + dx * 2, z + dz * 2);
                    at.y -= (4 - before.min(4)) as f64;
                    if let Some(id) = self.put(content::spray((i + r.beat as usize) % 2 == 1), at, r.wave.way) {
                        self.spray.push((now, id));
                    }
                }
                let at = Location::in_dimension(Dimension::Overworld, mx, self.still() + 1.0, mz);
                if step == Step::Broke {
                    let _ = server::play_sound("minecraft:entity.generic.splash", at, 0.5 + before as f32 * 0.25, 0.5, None);
                }
            }
            true
        });
        self.waves = waves;
        self.spray.retain(|(since, id)| {
            let stays = now < since + SPRAY;
            if !stays {
                server::remove_entity(*id);
            }
            stays
        });
    }

    /// How high the waves stand at a place `ahead` ticks from now, over the still sea.
    fn height(&self, now: u64, x: f64, z: f64, ahead: f64) -> f64 {
        self.waves
            .iter()
            .map(|r| {
                // It is drawn in steps, but what rides on it goes evenly.
                let on = ((now - r.stepped) as f64 + ahead) / PACE as f64 - 0.5;
                r.wave.height(x, z, on)
            })
            .fold(0.0, f64::max)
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
    fn heave(&mut self) {
        let mut hulls = std::mem::take(&mut self.hulls);
        for (id, h) in &mut hulls {
            let goal = self
                .waves
                .iter()
                .map(|r| {
                    let near = 1.0 - ((r.wave.from(h.x, h.z) - h.reach) / FEELS).clamp(0.0, 1.0);
                    // A long ship lies on more than one wave.
                    r.wave.rank as f64 * HEAVE * near * (8.0 / h.reach).min(1.0)
                })
                .fold(0.0, f64::max);
            h.lift += (goal - h.lift).clamp(-0.05, 0.05);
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
        // The highest under all of it: it must not sink into the front of a wave.
        let up = [(0.0, 0.0), (0.7, 0.0), (-0.7, 0.0), (0.0, 0.7), (0.0, -0.7)].iter().map(|(a, b)| self.height(now, x + a, z + b, ahead)).fold(0.0, f64::max);
        let over = l.y - (self.still() - lies);
        if up < 0.2 && over < 0.3 {
            return;
        }
        // A wave is no water to lie in: they go over the top of it.
        let goal = up + (lies + 0.1) * up.min(1.0);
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
        let floats = |y: f64, still: f64| (still - 1.6..still + 5.5).contains(&y);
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
        for r in self.waves.drain(..) {
            r.models.into_iter().for_each(gone);
        }
        for (_, id) in self.spray.drain(..) {
            server::remove_entity(id);
        }
    }

    /// Takes away what the world kept from the time before.
    fn sweep(&mut self, players: &[Player]) {
        let ours: HashSet<i32> = self.waves.iter().flat_map(|r| r.models.iter().copied()).chain(self.spray.iter().map(|s| s.1)).collect();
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
        for id in self.waves.iter().flat_map(|r| &r.models).chain(self.spray.iter().map(|s| &s.1)) {
            let _ = server::set_seen_by(*id, self.seen_by.as_deref());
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

/// Whether two waves would run into each other's water.
fn crowded(a: &Wave, b: &Wave) -> bool {
    let ((am, bm), (dx, dz), (ax, az)) = ((a.middle(), b.middle()), a.way.along(), a.way.across());
    let (x, z) = (am.0 - bm.0, am.1 - bm.1);
    let along = (x * dx as f64 + z * dz as f64).abs() - WIDE as f64;
    let across = (x * ax as f64 + z * az as f64).abs() - WIDE as f64 * (a.pieces + b.pieces) as f64 / 2.0;
    if a.way != b.way {
        return x.hypot(z) < WIDE as f64 * (a.pieces + b.pieces) as f64;
    }
    along < APART && across < APART
}

impl Plugin for Groundswell {
    fn content() -> Content {
        content::content()
    }

    fn enable() -> Result<Self, String> {
        let config = config::read(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("waves").description("See waves on the sea, or don't").usage("/waves [on|off]").register()?;
        server::schedule(1, 1);
        info!("Groundswell is ready");
        Ok(Groundswell {
            config,
            rng: Rng::new(server::game_time() ^ server::current_tick().rotate_left(32)),
            land: HashMap::new(),
            seas: HashMap::new(),
            waves: Vec::new(),
            spray: Vec::new(),
            hulls: HashMap::new(),
            shapes: HashMap::new(),
            new_hulls: HashSet::new(),
            boats: HashSet::new(),
            last: HashMap::new(),
            off: server::online_players().into_iter().map(|p| p.uuid).filter(|u| storage::get(&off_key(u)).is_some()).collect(),
            seen_by: None,
            other: HashSet::new(),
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
            self.raise(now, &players);
            self.heave();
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
