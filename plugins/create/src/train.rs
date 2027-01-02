//! Trains (`content/trains`), first part: track, stations, bogeys, driving and schedules.
//!
//! Track is laid block by block: each piece runs along the way it faces, and pieces join
//! their neighbours ahead and behind, also one block up or down for a slope; where a piece
//! meets one running across it, the line turns there. A train station stands beside the
//! track. Bogeys stand on the track with the train built on them (glued or stuck together,
//! as any contraption), and train controls somewhere on it; using the station with an empty
//! hand opens its form, which names the station, puts together the train standing at it or
//! takes it apart, boards it to drive, and gives it a schedule.
//!
//! Driving (riding the train): forward speeds up, back slows down and then backs, jump
//! brakes, left and right pick the way at a junction. Trains reach Create's top speed of 28
//! blocks a second (14 on a turn), gaining 3 blocks a second each second. A schedule sends
//! the train round its stations, waiting at each, finding its way through junctions, and
//! backing up when a station is behind it.
//!
//! The whole train is one rigid structure: it follows the track under its first and last
//! bogey. Signals, several carriages bending apart, and the train's own map come later.

use crate::contraption;
use crate::kinetics::{Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};

pub const TRACK: &str = "create:track";
pub const STATION: &str = "create:track_station";
pub const BOGEY: &str = "create:small_bogey";
/// The large bogey (`LARGE_BOGEY`): the wrench on a bogey switches sizes.
pub const LARGE_BOGEY: &str = "create:large_bogey";
pub const CASING: &str = "create:railway_casing";

fn is_bogey(s: &str) -> bool {
    matches!(world::id(s), BOGEY | LARGE_BOGEY)
}
pub const CONTROLS: &str = "create:controls";
pub const SIGNAL: &str = "create:track_signal";
pub const OBSERVER: &str = "create:track_observer";
/// `trainTopSpeed`, `trainTurningTopSpeed`, `trainAcceleration`, in blocks and ticks.
const TOP: f64 = 28.0 / 20.0;
const TURNING: f64 = 14.0 / 20.0;
const ACCEL: f64 = 3.0 / 400.0;
/// `poweredTrainTopSpeed`, `poweredTrainTurningTopSpeed`: a train burning fuel (its
/// acceleration, `poweredTrainAcceleration`, is the same 3).
const POWERED_TOP: f64 = 40.0 / 20.0;
const POWERED_TURNING: f64 = 20.0 / 20.0;
/// `maxAssemblyLength`.
const MAX_LENGTH: usize = 128;

const HORIZONTAL: [Dir; 4] = [Dir::North, Dir::South, Dir::West, Dir::East];

#[derive(Clone, Debug, Default)]
pub struct Station {
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Train {
    pub id: i32,
    pub dim: u8,
    /// Track under the train and ahead of and behind it, and where on it the pivot bogey
    /// and the far bogey are (in blocks along it; `pts[0]` is at 0).
    pub pts: Vec<Pos>,
    pub a: f64,
    pub b: Option<f64>,
    /// The heading at assembly, and the height of the structure's middle above the track.
    pub yaw0: f64,
    pub speed: f64,
    pub driver: Option<i32>,
    pub schedule: Vec<String>,
    pub stop: usize,
    pub wait: u32,
    pub until: u64,
    pub heading: f64,
    /// The way picked for the next junction: -1 left, 1 right, 0 straight.
    pub pick: i8,
    /// Where along the path a red signal holds it (checked every few ticks).
    pub held: Option<f64>,
    /// The carriages behind or ahead of the first (`Carriage`): each its own structure,
    /// following the same track a set distance from the first carriage's pivot bogey, and
    /// turning on its own bogeys, so carriages bend apart on curves.
    pub cars: Vec<Car>,
    /// Ticks of fuel left (`Train.fuelTicks`).
    pub fuel: u32,
    /// The uuids of its structures, the first carriage's then the others' in order: entity
    /// ids do not last when a structure is put away with its chunk, these do.
    pub uuids: Vec<String>,
    /// Forward on the controls drives towards the start of `pts` (`control`'s `inverted`:
    /// the controls face their driver, who looks the other way).
    pub backward: bool,
}

#[derive(Clone, Debug)]
pub struct Car {
    pub id: i32,
    /// Its pivot bogey and far bogey, along the track from the first carriage's pivot.
    pub da: f64,
    pub db: Option<f64>,
    pub yaw0: f64,
    pub heading: f64,
}

fn is_track(s: &str) -> bool {
    world::id(s) == TRACK
}

fn axis_of(s: &str) -> Option<Dir> {
    world::prop(s, "facing").and_then(Dir::from_name)
}

fn track_at(dim: u8, p: Pos) -> Option<String> {
    let s = contraption::block(dim, p);
    is_track(&s).then_some(s)
}

/// The pieces a piece joins, with the way to each (`TrackGraph` edges for straight track).
pub fn links(dim: u8, p: Pos) -> Vec<Pos> {
    let Some(s) = track_at(dim, p) else { return Vec::new() };
    let mine = axis_of(&s).map(|f| f.axis());
    let mut out = Vec::new();
    for d in HORIZONTAL {
        for dy in [0, 1, -1] {
            let q = p.offset(d).add(0, dy, 0);
            let Some(t) = track_at(dim, q) else { continue };
            let theirs = axis_of(&t).map(|f| f.axis());
            let along = Some(d.axis());
            let ok = if dy == 0 { mine == along || theirs == along } else { mine == along && theirs == along };
            if ok {
                out.push(q);
                break;
            }
        }
    }
    out
}

fn v3(p: Pos) -> (f64, f64, f64) {
    (p.x as f64 + 0.5, p.y as f64 + 0.5, p.z as f64 + 0.5)
}

fn heading_of(dx: f64, dz: f64) -> f64 {
    (-dz).atan2(dx).to_degrees()
}

fn unwrap_near(now: f64, a: f64) -> f64 {
    let mut d = (a - now) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    now + d
}

/// The next piece after `cur` coming from `prev`: straight on if it can, else the turn;
/// at a junction `pick` chooses (left or right as the train sees it).
fn next_piece(dim: u8, prev: Pos, cur: Pos, pick: i8) -> Option<Pos> {
    let ls: Vec<Pos> = links(dim, cur).into_iter().filter(|q| (q.x, q.z) != (prev.x, prev.z)).collect();
    if ls.len() <= 1 {
        return ls.first().copied();
    }
    let (dx, dz) = ((cur.x - prev.x) as f64, (cur.z - prev.z) as f64);
    let h = heading_of(dx, dz);
    let turn = |q: &Pos| wrap((heading_of((q.x - cur.x) as f64, (q.z - cur.z) as f64)) - h);
    let want = match pick {
        -1 => 90.0,
        1 => -90.0,
        _ => 0.0,
    };
    ls.iter().min_by(|a, b| (turn(a) - want).abs().partial_cmp(&(turn(b) - want).abs()).unwrap()).copied()
}

fn wrap(a: f64) -> f64 {
    unwrap_near(0.0, a)
}

/// The shortest way along the track from `from` (leaving it away from `not`) to `to`.
fn route(dim: u8, from: Pos, not: Option<Pos>, to: Pos) -> Option<Vec<Pos>> {
    let mut came: HashMap<Pos, Pos> = HashMap::new();
    let mut q = VecDeque::from([from]);
    let mut seen = HashSet::from([from]);
    while let Some(p) = q.pop_front() {
        if p == to {
            let mut out = vec![p];
            let mut c = p;
            while let Some(b) = came.get(&c) {
                out.push(*b);
                c = *b;
            }
            out.reverse();
            return Some(out);
        }
        if seen.len() > 4096 {
            break;
        }
        for n in links(dim, p) {
            if p == from && Some(n) == not {
                continue;
            }
            // No reversing on the spot: a piece's way on must not be back where it came from.
            if let Some(b) = came.get(&p) {
                if (n.x, n.z) == (b.x, b.z) {
                    continue;
                }
            }
            if seen.insert(n) {
                came.insert(n, p);
                q.push_back(n);
            }
        }
    }
    None
}

impl Train {
    /// The places along the track of every bogey of every carriage.
    fn bogeys(&self) -> Vec<f64> {
        let mut v = vec![self.a];
        v.extend(self.b);
        for car in &self.cars {
            v.push(self.a + car.da);
            v.extend(car.db.map(|d| self.a + d));
        }
        v
    }

    /// The rearmost and the foremost bogey along the track.
    fn lo(&self) -> f64 {
        self.bogeys().into_iter().fold(f64::MAX, f64::min)
    }

    fn hi(&self) -> f64 {
        self.bogeys().into_iter().fold(f64::MIN, f64::max)
    }

    fn point(&self, s: f64) -> (f64, f64, f64) {
        let n = self.pts.len();
        let s = s.clamp(0.0, (n - 1) as f64);
        let i = (s.floor() as usize).min(n.saturating_sub(2));
        let f = s - i as f64;
        let (a, b) = (v3(self.pts[i]), v3(self.pts[(i + 1).min(n - 1)]));
        (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f)
    }

    /// Room on the track ahead of the front (the larger of the bogeys' places) and behind
    /// the back, laying more path as needed.
    fn extend(&mut self) {
        let front = self.hi();
        while (self.pts.len() as f64 - 1.0) - front < 4.0 && self.pts.len() >= 2 {
            let n = self.pts.len();
            match next_piece(self.dim, self.pts[n - 2], self.pts[n - 1], if self.speed >= 0.0 { self.pick } else { 0 }) {
                Some(p) if !self.pts[n.saturating_sub(8)..].contains(&p) => self.pts.push(p),
                _ => break,
            }
        }
        let back = self.lo();
        while back < 4.0 && self.pts.len() >= 2 {
            match next_piece(self.dim, self.pts[1], self.pts[0], if self.speed < 0.0 { -self.pick } else { 0 }) {
                Some(p) if !self.pts[..8.min(self.pts.len())].contains(&p) => {
                    self.pts.insert(0, p);
                    self.a += 1.0;
                    if let Some(b) = self.b.as_mut() {
                        *b += 1.0;
                    }
                    if back + 1.0 >= 4.0 {
                        break;
                    }
                }
                _ => break,
            }
            if self.lo() >= 4.0 {
                break;
            }
        }
        // Forget track far behind.
        let back = self.lo();
        if back > 24.0 {
            let cut = (back - 8.0).floor() as usize;
            self.pts.drain(..cut);
            self.a -= cut as f64;
            if let Some(b) = self.b.as_mut() {
                *b -= cut as f64;
            }
        }
    }

    /// Where the structure goes now, and its turn.
    fn pose(&mut self) -> (Vec3, f64) {
        let (at, h) = self.pose_at(self.a, self.b, self.heading);
        self.heading = h;
        (at, self.heading - self.yaw0)
    }

    /// Where a carriage with its pivot bogey at `a` and far bogey at `b` goes, and its
    /// heading (kept near `was`, so it does not jump a whole turn).
    fn pose_at(&self, a: f64, b: Option<f64>, was: f64) -> (Vec3, f64) {
        let (ax, ay, az) = self.point(a);
        let h = match b {
            Some(b) if (b - a).abs() > 0.01 => {
                let (bx, _, bz) = self.point(b);
                let (dx, dz) = if a > b { (ax - bx, az - bz) } else { (bx - ax, bz - az) };
                heading_of(dx, dz)
            }
            _ => {
                let (nx, _, nz) = self.point(a + 0.5);
                let (px, _, pz) = self.point(a - 0.5);
                heading_of(nx - px, nz - pz)
            }
        };
        (Vec3::new(ax, ay + 1.0, az), unwrap_near(was, h))
    }

    /// Where each further carriage goes, and its turn.
    fn car_poses(&mut self) -> Vec<(i32, Vec3, f64)> {
        let mut out = Vec::new();
        for i in 0..self.cars.len() {
            let car = self.cars[i].clone();
            let (at, h) = self.pose_at(self.a + car.da, car.db.map(|d| self.a + d), car.heading);
            self.cars[i].heading = h;
            out.push((car.id, at, h - car.yaw0));
        }
        out
    }

    /// Whether the track bends under or just ahead of the train.
    fn turning(&self) -> bool {
        let s = if self.speed >= 0.0 { self.hi() } else { self.lo() };
        let i = s.round() as i64;
        let dir = if self.speed >= 0.0 { 1 } else { -1 };
        let at = |k: i64| self.pts.get(k as usize).copied();
        let (Some(p0), Some(p1), Some(p2)) = (at(i - dir), at(i), at(i + dir * 2)) else { return false };
        (p1.x - p0.x, p1.z - p0.z) != ((p2.x - p1.x).signum(), (p2.z - p1.z).signum()) && (p2.x - p0.x).abs() > 0 && (p2.z - p0.z).abs() > 0
    }
}

fn save_station(c: &Create, k: &Key) {
    if let Some(s) = c.stations.get(k) {
        save_thing(k, "station", s.name.clone());
    }
}

pub fn load_station(c: &mut Create, k: Key, data: &str) {
    c.stations.insert(k, Station { name: data.to_string() });
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == OBSERVER && n != OBSERVER {
        c.track_observers.remove(&k);
        delete_thing(&k);
    }
    if n == OBSERVER && !c.track_observers.contains(&k) {
        c.track_observers.insert(k);
        save_thing(&k, "track_observer", String::new());
    }
    if o == SIGNAL && n != SIGNAL {
        c.signals.remove(&k);
        delete_thing(&k);
    }
    if n == SIGNAL && !c.signals.contains(&k) {
        c.signals.insert(k);
        save_thing(&k, "signal", String::new());
    }
    if o == STATION && n != STATION {
        c.stations.remove(&k);
        delete_thing(&k);
    }
    if n == STATION && !c.stations.contains_key(&k) {
        let name = format!("Station {}", c.stations.len() + 1);
        c.stations.insert(k, Station { name });
        save_station(c, &k);
    }
    if n == TRACK && o != TRACK {
        crate::portal::track_placed(k.0, k.1, new);
    }
}

pub fn load_signal(c: &mut Create, k: Key) {
    c.signals.insert(k);
}

pub fn load_observer(c: &mut Create, k: Key) {
    c.track_observers.insert(k);
}

/// Track observers (`TrackObserverBlockEntity`) give a signal while a train is over their
/// piece of track.
fn watch(c: &Create) {
    let dims: HashSet<u8> = c.track_observers.iter().map(|k| k.0).collect();
    for dim in dims {
        let occ = occupied(c, dim);
        for k in c.track_observers.iter().filter(|k| k.0 == dim) {
            if !world::loaded(k) {
                continue;
            }
            let on = station_track(k).is_some_and(|p| occ.contains_key(&p));
            let _ = server::set_redstone_output(state::block_pos(k), if on { 15 } else { 0 });
        }
    }
}

/// The track pieces signals stand beside, with the signal.
fn signal_pieces(c: &Create, dim: u8) -> HashMap<Pos, Key> {
    c.signals.iter().filter(|k| k.0 == dim).filter_map(|k| Some((station_track(k)?, *k))).collect()
}

/// The pieces each train stands on.
fn occupied(c: &Create, dim: u8) -> HashMap<Pos, i32> {
    let mut out = HashMap::new();
    for (id, t) in c.trains.iter().filter(|(_, t)| t.dim == dim) {
        let lo = t.lo().floor().max(0.0) as usize;
        let hi = (t.hi().ceil() as usize).min(t.pts.len().saturating_sub(1));
        for p in &t.pts[lo..=hi.max(lo)] {
            out.insert(*p, *id);
        }
    }
    out
}

/// The section of track a piece is in (`SignalEdgeGroup`): the pieces reached without
/// passing a signal's piece.
fn section(dim: u8, start: Pos, signals: &HashMap<Pos, Key>) -> HashSet<Pos> {
    let mut seen = HashSet::from([start]);
    let mut todo = vec![start];
    while let Some(p) = todo.pop() {
        if seen.len() > 2048 {
            break;
        }
        if signals.contains_key(&p) && p != start {
            continue;
        }
        for n in links(dim, p) {
            if seen.insert(n) {
                todo.push(n);
            }
        }
    }
    seen
}

/// Whether a signal shows red for a train coming over its piece from `from`: the section
/// beyond holds another train, or the signal has a redstone signal.
fn red(dim: u8, piece: Pos, beyond: Pos, sig: &Key, signals: &HashMap<Pos, Key>, occ: &HashMap<Pos, i32>, me: i32) -> bool {
    if server::redstone_power(state::block_pos(sig)) > 0 {
        return true;
    }
    let _ = piece;
    section(dim, beyond, signals).iter().any(|p| occ.get(p).is_some_and(|id| *id != me))
}

/// The place before the first signal ahead of the train (forwards or back) that shows
/// it red, if any (`TrainNavigation`).
fn signal_hold(c: &Create, t: &Train, id: i32, fwd: bool) -> Option<f64> {
    let sigs = signal_pieces(c, t.dim);
    if sigs.is_empty() {
        return None;
    }
    let occ = occupied(c, t.dim);
    let (lo, hi) = (t.lo(), t.hi());
    let reach = (t.speed * t.speed / (2.0 * ACCEL * 0.8) + 8.0).ceil() as i64;
    let start = if fwd { hi.ceil() as i64 } else { lo.floor() as i64 };
    let step = if fwd { 1 } else { -1 };
    for n in 0..=reach {
        let i = start + n * step;
        if i < 0 {
            break;
        }
        let (Some(p), Some(nx)) = (t.pts.get(i as usize).copied(), t.pts.get((i + step).max(0) as usize).copied()) else { break };
        if let Some(sig) = sigs.get(&p) {
            if red(t.dim, p, nx, sig, &sigs, &occ, id) {
                return Some(i as f64 - step as f64 * 0.5);
            }
            return None;
        }
    }
    None
}

/// Shows each signal's state (`SignalBlockEntity`): red while a section beside it holds a
/// train or it has a redstone signal.
fn show_signals(c: &Create) {
    let dims: HashSet<u8> = c.signals.iter().map(|k| k.0).collect();
    for dim in dims {
        let sigs = signal_pieces(c, dim);
        let occ = occupied(c, dim);
        for (piece, sig) in &sigs {
            if !world::loaded(sig) {
                continue;
            }
            let busy = server::redstone_power(state::block_pos(sig)) > 0
                || links(dim, *piece).into_iter().any(|n| section(dim, n, &sigs).iter().any(|p| occ.contains_key(p) && !(occ.contains_key(piece) && occ.get(p) == occ.get(piece))));
            let want = if busy { "red" } else { "green" };
            let pos = state::block_pos(sig);
            if world::prop(&server::get_block(pos), "state") != Some(want) {
                let _ = server::set_block_property(pos, "state", want);
            }
        }
    }
}

/// The track a station serves: the piece beside it.
fn station_track(k: &Key) -> Option<Pos> {
    for d in HORIZONTAL {
        for dy in [0, -1] {
            let p = k.1.offset(d).add(0, dy, 0);
            if track_at(k.0, p).is_some() {
                return Some(p);
            }
        }
    }
    None
}

fn station_named(c: &Create, dim: u8, name: &str) -> Option<(Key, Pos)> {
    c.stations.iter().filter(|(k, s)| k.0 == dim && s.name.eq_ignore_ascii_case(name.trim())).find_map(|(k, _)| Some((*k, station_track(k)?)))
}

/// The train standing at a station, if any.
fn train_at(c: &Create, track: Pos) -> Option<i32> {
    c.trains.iter().find(|(_, t)| {
        let lo = t.lo().max(0.0).floor() as usize;
        let hi = t.hi().ceil() as usize;
        t.pts.get(lo.saturating_sub(1)..(hi + 2).min(t.pts.len())).is_some_and(|s| s.contains(&track))
    }).map(|(id, _)| *id)
}

/// The track a station puts a train together on: the line through its piece both ways.
fn station_line(dim: u8, start: Pos) -> Vec<Pos> {
    let mut line = vec![start];
    for dir in [0, 1] {
        let mut prev = start;
        let mut cur = match links(dim, start).get(dir) {
            Some(p) => *p,
            None => continue,
        };
        let mut part = Vec::new();
        while part.len() < MAX_LENGTH {
            part.push(cur);
            match next_piece(dim, prev, cur, 0) {
                Some(n) if !part.contains(&n) && n != start => {
                    prev = cur;
                    cur = n;
                }
                _ => break,
            }
        }
        if dir == 0 {
            part.reverse();
            line = part.into_iter().chain(line).collect();
        } else {
            line.extend(part);
        }
    }
    line
}

/// `TrainStationBlockEntity.assemble`: the bogeys on the line through the station, and
/// what is built on them.
fn assemble(c: &mut Create, k: Key) -> Result<i32, String> {
    let start = station_track(&k).ok_or("no track beside the station")?;
    let dim = k.0;
    let line = station_line(dim, start);
    let bogeys: Vec<usize> = (0..line.len()).filter(|i| is_bogey(&contraption::block(dim, line[*i].offset(Dir::Up)))).collect();
    if bogeys.is_empty() {
        return Err("no bogey on the track here".into());
    }
    let tracks: HashSet<Pos> = line.iter().copied().collect();
    let mut anchors = tracks.clone();
    anchors.insert(k.1);
    let seeds: Vec<Pos> = bogeys.iter().map(|i| line[*i].offset(Dir::Up)).collect();
    let blocks = contraption::gather(c, dim, &seeds, None, &anchors)?;
    if !blocks.iter().any(|p| world::id(&contraption::block(dim, *p)) == CONTROLS) {
        return Err("the train needs train controls".into());
    }
    // A steam whistle aboard honks when the driver sprints (`Train.determineHonk`): the
    // lowest whistle's sound.
    let whistle = blocks.iter().filter(|p| world::id(&contraption::block(dim, **p)) == crate::whistle::WHISTLE).map(|p| c.whistles.get(&(dim, *p)).map(|w| w.size).unwrap_or(0)).max();
    // Carriages: the blocks that hang together, each on its own one or two bogeys.
    let groups = carriages(&blocks, &bogeys.iter().map(|i| (*i, line[*i].offset(Dir::Up))).collect::<Vec<_>>())?;
    // The first carriage is the one with the controls; the rest follow it.
    let lead = groups.iter().position(|(g, _)| g.iter().any(|p| world::id(&contraption::block(dim, *p)) == CONTROLS)).unwrap_or(0);
    let (lead_blocks, lead_bogeys) = &groups[lead];
    let (first, last) = (*lead_bogeys.first().unwrap(), *lead_bogeys.last().unwrap());
    let pivot = line[last].offset(Dir::Up);
    let controls = lead_blocks.iter().find(|p| world::id(&contraption::block(dim, **p)) == CONTROLS).and_then(|p| world::prop(&contraption::block(dim, *p), "facing").and_then(Dir::from_name).map(|f| (*p, f)));
    let id = contraption::lift(c, dim, lead_blocks, pivot)?;
    if let Some(size) = whistle {
        HORNS.with(|h| h.borrow_mut().insert(id, size));
    }
    let (a, b) = (last as f64, (first != last).then_some(first as f64));
    let mut cars = Vec::new();
    for (i, (g, bs)) in groups.iter().enumerate() {
        if i == lead {
            continue;
        }
        let (f, l) = (*bs.first().unwrap(), *bs.last().unwrap());
        let cid = contraption::lift(c, dim, g, line[l].offset(Dir::Up))?;
        cars.push(Car { id: cid, da: l as f64 - a, db: (f != l).then_some(f as f64 - a), yaw0: 0.0, heading: 0.0 });
    }
    let mut t = Train {
        id,
        dim,
        pts: line,
        a,
        b,
        yaw0: 0.0,
        speed: 0.0,
        driver: None,
        schedule: Vec::new(),
        stop: 0,
        wait: 5,
        until: 0,
        heading: 0.0,
        pick: 0,
        held: None,
        cars,
        fuel: 0,
        uuids: Vec::new(),
        backward: false,
    };
    // Which way forward goes: the way the driver at the controls looks along the track.
    if let Some((cp, f)) = controls {
        {
            let i = (0..t.pts.len()).min_by_key(|i| (t.pts[*i].x - cp.x).abs() + (t.pts[*i].z - cp.z).abs()).unwrap_or(0);
            let (p0, p1) = if i + 1 < t.pts.len() { (t.pts[i], t.pts[i + 1]) } else { (t.pts[i.saturating_sub(1)], t.pts[i]) };
            let (fx, _, fz) = f.normal();
            t.backward = (p1.x - p0.x) * fx + (p1.z - p0.z) * fz > 0;
        }
    }
    t.uuids = std::iter::once(id).chain(t.cars.iter().map(|c| c.id)).map(contraption::uuid).collect();
    let (_, _) = t.pose();
    t.yaw0 = t.heading;
    let _ = t.car_poses();
    for car in t.cars.iter_mut() {
        car.yaw0 = car.heading;
    }
    for car in &t.cars {
        c.train_cars.insert(car.id, id);
    }
    c.trains.insert(id, t);
    Ok(id)
}

/// Splits a train's blocks into carriages: the groups of blocks that touch, each with the
/// line indices of the bogeys under it (in order along the track).
fn carriages(blocks: &[Pos], bogeys: &[(usize, Pos)]) -> Result<Vec<(Vec<Pos>, Vec<usize>)>, String> {
    let all: HashSet<Pos> = blocks.iter().copied().collect();
    let mut seen: HashSet<Pos> = HashSet::new();
    let mut out = Vec::new();
    for &start in blocks {
        if !seen.insert(start) {
            continue;
        }
        let mut group = vec![start];
        let mut q = VecDeque::from([start]);
        while let Some(p) = q.pop_front() {
            for d in Dir::ALL {
                let n = p.offset(d);
                if all.contains(&n) && seen.insert(n) {
                    group.push(n);
                    q.push_back(n);
                }
            }
        }
        let set: HashSet<Pos> = group.iter().copied().collect();
        let mut on: Vec<usize> = bogeys.iter().filter(|(_, p)| set.contains(p)).map(|(i, _)| *i).collect();
        on.sort();
        if on.is_empty() {
            return Err("a carriage has no bogey under it".into());
        }
        if on.len() > 2 {
            // Create's carriages stand on one or two bogeys; more than that, and they are
            // one rigid carriage over its first and last.
            on = vec![on[0], *on.last().unwrap()];
        }
        out.push((group, on));
    }
    out.sort_by_key(|(_, on)| on[0]);
    Ok(out)
}

/// Puts a train down square on the track where it stands.
fn disassemble(c: &mut Create, id: i32) -> bool {
    let Some(mut t) = c.trains.get(&id).cloned() else { return true };
    t.a = t.a.round();
    if let Some(b) = t.b.as_mut() {
        *b = b.round();
    }
    let (at, turn) = t.pose();
    let quarter = (turn / 90.0).round() * 90.0;
    let _ = server::move_structure(id, at, Turn::about(Vec3::new(0.0, 1.0, 0.0), quarter), 0);
    if let Some(d) = t.driver {
        server::dismount(d);
    }
    for (cid, cat, cturn) in t.car_poses() {
        let q = (cturn / 90.0).round() * 90.0;
        let _ = server::move_structure(cid, cat, Turn::about(Vec3::new(0.0, 1.0, 0.0), q), 0);
    }
    if !contraption::land(c, id) {
        return false;
    }
    for car in &t.cars {
        contraption::land(c, car.id);
        c.train_cars.remove(&car.id);
    }
    if let Some(p) = t.pts.first() {
        crate::chainconv::train_gone(c, id, state::block_pos(&(t.dim, p.add(0, 1, 0))));
    }
    c.trains.remove(&id);
    DERAILED.with(|d| d.borrow_mut().remove(&id));
    HORNS.with(|h| h.borrow_mut().remove(&id));
    true
}

/// What the rows of trains begin with (rides.rs).
pub const ROW: &str = "train\n";
/// Between a schedule's stops, and a carriage's numbers.
const SEP: char = '\u{1f}';

/// What to save of a train.
pub fn row(t: &Train, now: u64) -> String {
    let some = |v: Option<f64>| v.map(|v| v.to_string()).unwrap_or_default();
    let flags = [&DERAILED, &DOORS_OPEN].map(|f| f.with(|f| f.borrow().contains(&t.id)) as u8);
    let horn = HORNS.with(|h| h.borrow().get(&t.id).map(|n| n.to_string())).unwrap_or_default();
    let mut out = format!("{ROW}uuids {}\nat {} {} {} {} {}\n", t.uuids.join(" "), t.dim, t.a, t.yaw0, t.heading, some(t.b));
    out += &format!("state {} {} {} {} {} {} {} {horn}\n", t.stop, t.wait, t.until.saturating_sub(now).div_ceil(20) * 20, t.fuel, t.backward as u8, flags[0], flags[1]);
    for car in &t.cars {
        out += &format!("car {} {} {} {}\n", car.da, car.yaw0, car.heading, some(car.db));
    }
    out += &format!("track {}\n", t.pts.iter().map(|p| format!("{},{},{}", p.x, p.y, p.z)).collect::<Vec<_>>().join(" "));
    if !t.schedule.is_empty() {
        out += &format!("schedule {}\n", t.schedule.join(&SEP.to_string()).replace('\n', " "));
    }
    out
}

/// The uuids of a saved train's structures.
pub fn uuids_of(data: &str) -> Vec<String> {
    let line = data.strip_prefix(ROW).and_then(|d| d.lines().next()).and_then(|l| l.strip_prefix("uuids "));
    line.map(|l| l.split(' ').map(str::to_string).collect()).unwrap_or_default()
}

/// A saved train, and whether it crashed, its doors are open, and its whistle's size.
fn read(data: &str) -> Option<(Train, bool, bool, Option<u8>)> {
    let mut t = Train {
        id: 0, dim: 0, pts: Vec::new(), a: 0.0, b: None, yaw0: 0.0, speed: 0.0, driver: None, schedule: Vec::new(), stop: 0, wait: 5, until: 0,
        heading: 0.0, pick: 0, held: None, cars: Vec::new(), fuel: 0, uuids: uuids_of(data), backward: false,
    };
    let (mut derailed, mut doors, mut horn) = (false, false, None);
    for line in data.strip_prefix(ROW)?.lines() {
        let (what, rest) = line.split_once(' ')?;
        let w: Vec<&str> = rest.split(' ').collect();
        let n = |i: usize| w.get(i)?.parse::<f64>().ok();
        match what {
            "at" => (t.dim, t.a, t.yaw0, t.heading, t.b) = (n(0)? as u8, n(1)?, n(2)?, n(3)?, n(4)),
            "state" => {
                (t.stop, t.wait, t.until, t.fuel, t.backward) = (n(0)? as usize, n(1)? as u32, n(2)? as u64, n(3)? as u32, n(4)? != 0.0);
                (derailed, doors, horn) = (n(5)? != 0.0, n(6)? != 0.0, n(7).map(|v| v as u8));
            }
            "car" => t.cars.push(Car { id: 0, da: n(0)?, yaw0: n(1)?, heading: n(2)?, db: n(3) }),
            "track" => {
                for p in &w {
                    let v: Vec<i32> = p.split(',').filter_map(|v| v.parse().ok()).collect();
                    let [x, y, z] = v[..] else { return None };
                    t.pts.push(Pos::new(x, y, z));
                }
            }
            "schedule" => t.schedule = rest.split(SEP).map(str::to_string).collect(),
            _ => {}
        }
    }
    (t.pts.len() >= 2 && t.uuids.len() == t.cars.len() + 1).then_some((t, derailed, doors, horn))
}

/// After a restart: a train goes on with its schedule from where it is. False as long as not all
/// its carriages are here.
pub fn resume(c: &mut Create, w: &mut crate::rides::Waiting, here: &HashMap<String, i32>) -> bool {
    /// How long a train waits for a carriage with players about, in looks.
    const ALONE: u32 = 100;
    let Some((mut t, derailed, doors, horn)) = read(&w.data) else { return true };
    let Some(id) = here.get(&t.uuids[0]).copied() else {
        // (Carriages whose first one is gone for good are put down, and not left in the air.)
        let rest: Vec<i32> = t.uuids.iter().filter_map(|u| here.get(u).copied()).collect();
        w.alone += rest.first().and_then(|r| server::get_structure(*r)).is_some_and(|s| world::in_play(&s.at)) as u32;
        if w.alone > ALONE {
            for r in rest {
                contraption::put_down_near(c, r);
            }
        }
        return w.alone > ALONE;
    };
    let Some(lead) = server::get_structure(id) else { return false };
    if t.uuids.iter().any(|u| !here.contains_key(u)) {
        w.alone += world::in_play(&lead.at) as u32;
        if w.alone <= ALONE {
            return false;
        }
        // A carriage that doesn't come any more is left out.
        let there: Vec<bool> = t.uuids.iter().map(|u| here.contains_key(u)).collect();
        let (mut i, mut j) = (0, 0);
        t.cars.retain(|_| {
            i += 1;
            there[i]
        });
        t.uuids.retain(|_| {
            j += 1;
            there[j - 1]
        });
    }
    for (car, u) in t.cars.iter_mut().zip(&t.uuids[1..]) {
        car.id = here[u];
    }
    t.id = id;
    t.until += c.tick;
    if !on_track(&mut t, &lead.at, lead.turn) {
        flint_plugin::warn!("A train at {:.0} {:.0} {:.0} has lost its track and is put down.", lead.at.x, lead.at.y, lead.at.z);
        for id in t.cars.iter().map(|c| c.id).chain([id]) {
            contraption::put_down_near(c, id);
        }
        return true;
    }
    for id in t.cars.iter().map(|c| c.id).chain([id]) {
        contraption::wake(id);
    }
    for car in &t.cars {
        c.train_cars.insert(car.id, id);
    }
    if derailed {
        DERAILED.with(|d| d.borrow_mut().insert(id));
    }
    if doors {
        DOORS_OPEN.with(|d| d.borrow_mut().insert(id));
    }
    if let Some(size) = horn {
        HORNS.with(|h| h.borrow_mut().insert(id, size));
    }
    c.trains.insert(id, t);
    true
}

/// Finds where on its track a train stands that has just come back. After a crash the world is older
/// than what was saved of the train, and the train somewhere else on the line.
fn on_track(t: &mut Train, lead: &Location, lead_turn: Turn) -> bool {
    let off = |at: Vec3| (at.x - lead.x).abs() + (at.y - lead.y).abs() + (at.z - lead.z).abs();
    let heading = t.heading;
    if off(t.pose().0) < 0.5 {
        return true;
    }
    let turned = 2.0 * lead_turn.y.atan2(lead_turn.w).to_degrees();
    let heads = t.yaw0 + turned;
    let (x, y, z) = (lead.x.floor() as i32, lead.y.floor() as i32 - 1, lead.z.floor() as i32);
    let under = (-1..=1).flat_map(|dy| (-1..=1).flat_map(move |dx| (-1..=1).map(move |dz| (dx, dy, dz))));
    let mut pieces: Vec<Pos> = under.map(|(dx, dy, dz)| Pos::new(x + dx, y + dy, z + dz)).filter(|p| track_at(t.dim, *p).is_some()).collect();
    pieces.sort_by_key(|p| (p.x - x).abs() + (p.y - y).abs() + (p.z - z).abs());
    for p in pieces {
        let line = station_line(t.dim, p);
        if line.len() < 2 {
            continue;
        }
        for back in [false, true] {
            let mut new = t.clone();
            new.pts = line.clone();
            if back {
                new.pts.reverse();
            }
            new.heading = heads;
            let Some(i) = new.pts.iter().position(|q| *q == p) else { continue };
            let best = (-75..=75).map(|n| i as f64 + f64::from(n) / 50.0).filter(|s| *s >= 0.0 && *s <= (line.len() - 1) as f64).min_by(|a, b| {
                let d = |s: f64| {
                    let (x, y, z) = new.point(s);
                    off(Vec3::new(x, y + 1.0, z))
                };
                d(*a).total_cmp(&d(*b))
            });
            let Some(a) = best else { continue };
            new.b = t.b.map(|b| b - t.a + a);
            new.a = a;
            let (at, turn) = new.pose();
            if off(at) < 1.0 && wrap(turn - turned).abs() < 60.0 && new.lo() >= 0.0 && new.hi() <= (line.len() - 1) as f64 {
                for car in new.cars.iter_mut() {
                    car.heading = unwrap_near(heads, car.heading);
                }
                *t = new;
                return true;
            }
        }
    }
    // (Not far from where it was noted, it goes there.)
    t.heading = heading;
    off(t.pose().0) < 16.0
}

/// Puts down the trains whose first carriage is in some place.
pub fn land_where(c: &mut Create, there: &dyn Fn(&Location) -> bool) {
    let ids: Vec<i32> = c.trains.keys().copied().collect();
    for id in ids {
        if server::get_structure(id).is_some_and(|s| there(&s.at)) {
            disassemble(c, id);
        }
    }
}

pub fn form(c: &Create, player: &Player, k: &Key) -> Option<u32> {
    let s = c.stations.get(k)?;
    let here = station_track(k).and_then(|p| train_at(c, p));
    let sched = here.and_then(|id| c.trains.get(&id)).map(|t| t.schedule.join(", ")).unwrap_or_default();
    let wait = here.and_then(|id| c.trains.get(&id)).map(|t| t.wait).unwrap_or(5);
    let actions: &[&str] = if here.is_some() {
        &["None", "Board and drive", "Start schedule", "Stop schedule", "Disassemble train"]
    } else {
        &["None", "Assemble train"]
    };
    let f = Form::input("Train Station")
        .text("Station name", "Name", &s.name)
        .dropdown("Action", actions, 0)
        .text("Schedule (comma-separated station names)", "Station 1, Station 2", &sched)
        .slider("Wait at each station (seconds)", 0.0, 60.0, 1.0, wait as f32)
        .submit("Save");
    panels::show_form(player, &f).ok()
}

pub fn set_form(c: &mut Create, player: &Player, k: Key, values: Vec<FormValue>) {
    let mut texts = Vec::new();
    let mut choice = 0;
    let mut wait = 5u32;
    for v in values {
        match v {
            FormValue::Text(t) => texts.push(t),
            FormValue::Choice(i) => choice = i,
            FormValue::Number(n) => wait = n.round().max(0.0) as u32,
            _ => {}
        }
    }
    if let (Some(name), Some(s)) = (texts.first(), c.stations.get_mut(&k)) {
        if !name.trim().is_empty() {
            s.name = name.trim().chars().take(32).collect();
        }
    }
    save_station(c, &k);
    let track = station_track(&k);
    let here = track.and_then(|p| train_at(c, p));
    let schedule: Vec<String> = texts.get(1).map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    let say = |m: &str| server::send_action_bar(player.id, &format!("§6Train Station§7: {m}"));
    match (here, choice) {
        (None, 1) => match assemble(c, k) {
            Ok(id) => {
                say("§atrain assembled");
                crate::advancements::award(c, &player.name, "train");
                if c.trains.get(&id).is_some_and(|t| t.cars.len() + 1 >= 6) {
                    crate::advancements::award(c, &player.name, "long_train");
                }
            }
            Err(e) => say(&format!("§c{e}")),
        },
        (Some(id), 1) => {
            if server::mount(player.id, id).is_ok() {
                if let Some(t) = c.trains.get_mut(&id) {
                    t.driver = Some(player.id);
                    t.schedule.clear();
                }
                say("§aDriving: W/S to move, Space to brake, A/D at junctions, Sneak to dismount");
            }
        }
        (Some(id), 2) => {
            if let Some(t) = c.trains.get_mut(&id) {
                t.schedule = schedule.clone();
                t.wait = wait;
                t.stop = 0;
                t.until = 0;
            }
            say(if schedule.is_empty() { "§cschedule is empty" } else { "§aschedule started" });
            if !schedule.is_empty() {
                crate::advancements::award(c, &player.name, "conductor");
            }
        }
        (Some(id), 3) => {
            if let Some(t) = c.trains.get_mut(&id) {
                t.schedule.clear();
            }
            say("schedule stopped");
        }
        (Some(id), 4) => {
            if !disassemble(c, id) {
                say("§cnot enough space to disassemble");
            }
        }
        (Some(id), _) => {
            if let Some(t) = c.trains.get_mut(&id) {
                t.wait = wait;
                if !schedule.is_empty() {
                    t.schedule = schedule;
                }
            }
        }
        _ => {}
    }
}

/// Moves the bogeys `ds` blocks along the track (back when negative); false where the
/// track ends.
fn advance(t: &mut Train, ds: f64) -> bool {
    t.extend();
    let n = t.pts.len() as f64 - 1.0;
    let (lo, hi) = (t.lo(), t.hi());
    let room = if ds >= 0.0 { n - hi } else { -lo };
    let ok = if ds >= 0.0 { ds <= room } else { ds >= room };
    let ds = if ok { ds } else { room };
    t.a += ds;
    if let Some(b) = t.b.as_mut() {
        *b += ds;
    }
    ok
}

/// Where along the path a piece is, if on it.
fn place_of(t: &Train, p: Pos) -> Option<f64> {
    t.pts.iter().position(|q| *q == p).map(|i| i as f64)
}

/// Lays the path to the next station of the schedule: true when the station is ahead or
/// behind on it.
fn plan(t: &mut Train, to: Pos) -> bool {
    if place_of(t, to).is_some() {
        return true;
    }
    // Ahead: from the front end; else behind, from the back end.
    let (lo, hi) = (t.lo(), t.hi());
    let hi_i = (hi.round() as usize).min(t.pts.len() - 1);
    let lo_i = lo.round() as usize;
    let prev = |i: usize, back: bool| if back { t.pts.get(i + 1).copied() } else { i.checked_sub(1).and_then(|j| t.pts.get(j)).copied() };
    if let Some(r) = route(t.dim, t.pts[hi_i], prev(hi_i, false), to) {
        t.pts.truncate(hi_i + 1);
        t.pts.extend(r.into_iter().skip(1));
        return true;
    }
    if let Some(r) = route(t.dim, t.pts[lo_i], prev(lo_i, true), to) {
        let mut head: Vec<Pos> = r.into_iter().skip(1).collect();
        head.reverse();
        let shift = head.len() as f64 - lo_i as f64;
        t.pts = head.into_iter().chain(t.pts[lo_i..].iter().copied()).collect();
        t.a += shift;
        if let Some(b) = t.b.as_mut() {
            *b += shift;
        }
        return true;
    }
    false
}

/// For a station in another dimension: lays the path to a track piece running into a
/// portal that leads to that dimension, ahead or behind. True when there is one.
fn plan_portal(c: &Create, t: &mut Train, station: &str) -> bool {
    let Some(want) = c.stations.iter().find(|(k, s)| k.0 != t.dim && s.name == station).map(|(k, _)| k.0) else { return false };
    let into = |p: Pos| crate::portal::runs_into(t.dim, p, Some(want)).is_some();
    let n = t.pts.len();
    if t.pts.last().is_some_and(|p| into(*p)) || t.pts.first().is_some_and(|p| into(*p)) {
        return true;
    }
    let (lo, hi) = (t.lo(), t.hi());
    let hi_i = (hi.round() as usize).min(n - 1);
    let lo_i = lo.round() as usize;
    let prev = |i: usize, back: bool| if back { t.pts.get(i + 1).copied() } else { i.checked_sub(1).and_then(|j| t.pts.get(j)).copied() };
    if let Some(r) = route_to(t.dim, t.pts[hi_i], prev(hi_i, false), &into) {
        t.pts.truncate(hi_i + 1);
        t.pts.extend(r.into_iter().skip(1));
        return true;
    }
    if let Some(r) = route_to(t.dim, t.pts[lo_i], prev(lo_i, true), &into) {
        let mut head: Vec<Pos> = r.into_iter().skip(1).collect();
        head.reverse();
        let shift = head.len() as f64 - lo_i as f64;
        t.pts = head.into_iter().chain(t.pts[lo_i..].iter().copied()).collect();
        t.a += shift;
        if let Some(b) = t.b.as_mut() {
            *b += shift;
        }
        return true;
    }
    false
}

/// Like `route`, to the nearest piece that `goal` takes.
fn route_to(dim: u8, from: Pos, not: Option<Pos>, goal: &dyn Fn(Pos) -> bool) -> Option<Vec<Pos>> {
    let mut came: HashMap<Pos, Pos> = HashMap::new();
    let mut q = VecDeque::from([from]);
    let mut seen = HashSet::from([from]);
    while let Some(p) = q.pop_front() {
        if p != from && goal(p) {
            let mut out = vec![p];
            let mut c = p;
            while let Some(b) = came.get(&c) {
                out.push(*b);
                c = *b;
            }
            out.reverse();
            return Some(out);
        }
        if seen.len() > 4096 {
            break;
        }
        for n in links(dim, p) {
            if p == from && Some(n) == not {
                continue;
            }
            if let Some(b) = came.get(&p) {
                if (n.x, n.z) == (b.x, b.z) {
                    continue;
                }
            }
            if seen.insert(n) {
                came.insert(n, p);
                q.push_back(n);
            }
        }
    }
    None
}

/// A train that ran out of track into a portal comes out of the portal it leads to (the
/// whole train at once, its back at the portal), with what its carriages hold, its riders
/// and its schedule: `Carriage`'s portal crossing. None when the end of the track is no
/// portal, or there is not track enough on the other side for the whole train.
fn cross(c: &mut Create, t: &Train, id: i32) -> Option<i32> {
    let fwd = t.speed > 0.0;
    let n = t.pts.len();
    if n < 2 {
        return None;
    }
    let (end, prev) = if fwd { (t.pts[n - 1], t.pts[n - 2]) } else { (t.pts[0], t.pts[1]) };
    let going = Dir::nearest(end.x - prev.x, 0, end.z - prev.z);
    if end.y != prev.y || !crate::portal::is_portal(t.dim, end.offset(going)) {
        return None;
    }
    let (d2, piece, out) = crate::portal::exit(t.dim, end.offset(going), going)?;
    track_at(d2, piece)?;
    // The track out there, away from the portal.
    let length = (t.hi() - t.lo()).ceil() as usize + 3;
    let mut line = vec![piece];
    let (mut back, mut cur) = (piece.offset(out.opposite()), piece);
    while line.len() < length + 8 {
        match next_piece(d2, back, cur, 0) {
            Some(p) if !line.contains(&p) => {
                line.push(p);
                back = cur;
                cur = p;
            }
            _ => break,
        }
    }
    if line.len() < length {
        return None;
    }
    // What the carriages are made of and hold, and who rides them.
    let olds: Vec<i32> = std::iter::once(id).chain(t.cars.iter().map(|c| c.id)).collect();
    let mut made: Vec<(Vec<StructureBlock>, Vec<(StructurePos, Vec<ItemStack>)>)> = Vec::new();
    for &sid in &olds {
        let blocks = server::structure_blocks(sid);
        let mut held = Vec::new();
        for b in &blocks {
            let at = StructurePos { structure: sid, x: b.x, y: b.y, z: b.z };
            let items: Vec<ItemStack> = at.items().unwrap_or_default().into_iter().flatten().collect();
            if !items.is_empty() {
                held.push((at, items));
            }
        }
        made.push((blocks, held));
    }
    let riders: Vec<(i32, usize)> = server::online_players().iter().filter_map(|p| server::vehicle(p.id).and_then(|v| olds.iter().position(|o| *o == v)).map(|i| (p.id, i))).collect();
    // Bogeys keep their places from the back of the train, now from the portal outwards.
    let s = if fwd { 1.0 } else { -1.0 };
    let rear = if fwd { t.lo() } else { t.hi() };
    let at = |u: f64| 1.0 + s * (u - rear);
    let turn = heading_of(out.normal().0 as f64, out.normal().2 as f64) - heading_of(going.normal().0 as f64, going.normal().2 as f64);
    let mut t2 = t.clone();
    t2.dim = d2;
    t2.pts = line;
    t2.a = at(t.a);
    t2.b = t.b.map(at);
    t2.speed = t.speed.abs();
    t2.heading = t.heading + turn;
    t2.held = None;
    t2.backward = t.backward != !fwd;
    for car in t2.cars.iter_mut() {
        car.da *= s;
        car.db = car.db.map(|d| d * s);
        car.heading += turn;
    }
    // The carriages go up again on the other side.
    let (lead_at, lead_turn) = t2.pose();
    let poses: Vec<(Vec3, f64)> = std::iter::once((lead_at, lead_turn)).chain(t2.car_poses().into_iter().map(|(_, a, r)| (a, r))).collect();
    let mut news: Vec<i32> = Vec::new();
    for (i, (blocks, _)) in made.iter().enumerate() {
        let (p, r) = poses[i];
        let loc = Location { x: p.x, y: p.y, z: p.z, yaw: 0.0, pitch: 0.0, dimension: state::dimension(d2) };
        match server::spawn_structure(blocks, loc) {
            Ok(nid) => {
                let _ = server::set_structure_solid(nid, true);
                let _ = server::move_structure(nid, p, Turn::about(Vec3::new(0.0, 1.0, 0.0), r), 0);
                news.push(nid);
            }
            Err(e) => {
                flint_plugin::warn!("a train could not come out of the portal: {e}");
                for nid in news {
                    server::remove_entity(nid);
                }
                return None;
            }
        }
    }
    for (i, (_, held)) in made.iter().enumerate() {
        for (at, items) in held {
            let there = StructurePos { structure: news[i], ..*at };
            for it in items {
                let _ = there.insert(it);
            }
        }
    }
    for (i, &old) in olds.iter().enumerate() {
        contraption::rekey(c, old, news[i]);
        c.train_cars.remove(&old);
        server::remove_entity(old);
    }
    let nid = news[0];
    t2.id = nid;
    t2.uuids = news.iter().map(|n| contraption::uuid(*n)).collect();
    for (i, car) in t2.cars.iter_mut().enumerate() {
        car.id = news[i + 1];
        c.train_cars.insert(car.id, nid);
    }
    if let Some(size) = HORNS.with(|h| h.borrow_mut().remove(&id)) {
        HORNS.with(|h| h.borrow_mut().insert(nid, size));
    }
    DOORS_OPEN.with(|d| d.borrow_mut().remove(&id));
    // Riders come along, and are Dimensional Commuters.
    for (p, i) in riders {
        if let Some(pl) = server::get_player(p) {
            crate::advancements::award(c, &pl.name, "train_portal");
        }
        let (at, _) = poses[i];
        server::teleport(p, Location { x: at.x, y: at.y + 0.5, z: at.z, yaw: 0.0, pitch: 0.0, dimension: state::dimension(d2) });
        if server::mount(p, news[i]).is_err() {
            REMOUNT.with(|r| r.borrow_mut().push((p, news[i], 20)));
        }
    }
    c.trains.remove(&id);
    c.trains.insert(nid, t2);
    Some(nid)
}

/// A train whose structures came back with other entity ids (put away with their chunk and
/// loaded again): it goes on under the new ones. True when they were all found.
fn refind(c: &mut Create, id: i32) -> bool {
    let Some(t) = c.trains.get(&id).cloned() else { return false };
    if t.uuids.is_empty() {
        return false;
    }
    let by_uuid: HashMap<String, i32> = server::structures().into_iter().map(|s| (contraption::uuid(s), s)).collect();
    let Some(news) = t.uuids.iter().map(|u| by_uuid.get(u).copied()).collect::<Option<Vec<i32>>>() else { return false };
    let olds: Vec<i32> = std::iter::once(id).chain(t.cars.iter().map(|c| c.id)).collect();
    let mut t2 = t;
    let nid = news[0];
    t2.id = nid;
    for (i, car) in t2.cars.iter_mut().enumerate() {
        c.train_cars.remove(&car.id);
        car.id = news[i + 1];
        c.train_cars.insert(car.id, nid);
    }
    for (o, n) in olds.iter().zip(&news) {
        contraption::lock(*n, false);
        contraption::lock(*o, false);
    }
    for set in [&DOORS_OPEN, &DERAILED] {
        set.with(|d| {
            let mut d = d.borrow_mut();
            if d.remove(&id) {
                d.insert(nid);
            }
        });
    }
    if let Some(size) = HORNS.with(|h| h.borrow_mut().remove(&id)) {
        HORNS.with(|h| h.borrow_mut().insert(nid, size));
    }
    MISSING.with(|m| m.borrow_mut().remove(&id));
    c.trains.remove(&id);
    c.trains.insert(nid, t2);
    true
}

/// Riders who came through a portal before they could be seated again: tried each tick.
fn remount() {
    REMOUNT.with(|r| {
        r.borrow_mut().retain_mut(|(p, s, tries)| {
            if server::vehicle(*p) == Some(*s) || server::mount(*p, *s).is_ok() {
                return false;
            }
            *tries -= 1;
            *tries > 0
        })
    });
}

thread_local! {
    /// Riders to seat again on a carriage come through a portal, and tries left.
    static REMOUNT: std::cell::RefCell<Vec<(i32, i32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Trains whose structure is missing where the world is loaded, and for how many ticks.
    static MISSING: std::cell::RefCell<HashMap<i32, u32>> = std::cell::RefCell::new(HashMap::new());
    /// Trains with a steam whistle aboard, and its size.
    static HORNS: std::cell::RefCell<HashMap<i32, u8>> = std::cell::RefCell::new(HashMap::new());
    /// Trains standing at a station with their doors open.
    static DOORS_OPEN: std::cell::RefCell<HashSet<i32>> = std::cell::RefCell::new(HashSet::new());
    /// Trains that crashed (`Train.derailed`): they move no more until taken apart.
    static DERAILED: std::cell::RefCell<HashSet<i32>> = std::cell::RefCell::new(HashSet::new());
    /// Where each player riding a train got on.
    static BOARDED: std::cell::RefCell<HashMap<i32, Location>> = std::cell::RefCell::new(HashMap::new());
}

/// `long_travel`: getting off a train over 5000 blocks from where one got on.
fn field_trip(c: &mut Create) {
    if c.trains.is_empty() && BOARDED.with(|b| b.borrow().is_empty()) {
        return;
    }
    for p in server::online_players() {
        let riding = server::vehicle(p.id).is_some_and(|v| c.trains.contains_key(&v) || c.train_cars.contains_key(&v));
        let start = BOARDED.with(|b| b.borrow().get(&p.id).copied());
        match (riding, start) {
            (true, None) => BOARDED.with(|b| {
                b.borrow_mut().insert(p.id, p.location);
            }),
            (false, Some(s)) => {
                BOARDED.with(|b| b.borrow_mut().remove(&p.id));
                let far = (p.location.x - s.x).hypot(p.location.z - s.z);
                if far > 5000.0 {
                    crate::advancements::award(c, &p.name, "long_travel");
                }
            }
            _ => {}
        }
    }
}

pub fn tick(c: &mut Create) {
    if c.tick % 10 == 0 && !c.signals.is_empty() {
        show_signals(c);
    }
    if c.tick % 4 == 0 && !c.track_observers.is_empty() {
        watch(c);
    }
    if c.tick % 10 == 0 {
        field_trip(c);
    }
    remount();
    let ids: Vec<i32> = c.trains.keys().copied().collect();
    let now = c.tick;
    for id in ids {
        let Some(mut t) = c.trains.get(&id).cloned() else { continue };
        if server::get_structure(id).is_none() {
            // Put away with its chunk, nobody being near (the blocks there stay loaded a
            // while longer): it waits, and is found again by its uuid when it comes back.
            let at = t.pts.get((t.a.round() as usize).min(t.pts.len().saturating_sub(1))).copied();
            if at.is_some_and(|p| !world::in_play(&state::block_pos(&(t.dim, p)).center())) {
                continue;
            }
            if refind(c, id) {
                continue;
            }
            let gone = MISSING.with(|m| {
                let mut m = m.borrow_mut();
                let n = m.entry(id).or_insert(0);
                *n += 1;
                *n > 40
            });
            if !gone {
                continue;
            }
            MISSING.with(|m| m.borrow_mut().remove(&id));
            c.trains.remove(&id);
            DERAILED.with(|d| d.borrow_mut().remove(&id));
            DOORS_OPEN.with(|d| d.borrow_mut().remove(&id));
            HORNS.with(|h| h.borrow_mut().remove(&id));
            continue;
        }
        // A driver who got off lets go.
        if let Some(d) = t.driver {
            if server::vehicle(d) != Some(id) {
                t.driver = None;
            }
        }
        let mut want: Option<f64> = None;
        if let Some(d) = t.driver {
            let keys = server::held_keys(d);
            if keys.as_ref().is_some_and(|k| k.sprint) && now % 10 == 0 {
                honk(c, id, d);
            }
            if let Some(k) = keys {
                t.pick = if k.left { -1 } else if k.right { 1 } else { 0 };
                if k.jump {
                    want = Some(0.0);
                } else if k.forward || k.backward {
                    // `CarriageContraptionEntity.control`: fuel burns while driven.
                    burn_fuel(&mut t);
                    want = Some(if k.forward != t.backward { top_speed(&t) } else { -top_speed(&t) });
                }
            }
            // `Train.tick`: a driver taking the train past a red signal.
            if t.speed != 0.0 && (now + id as u64) % 5 == 0 {
                let front = if t.speed > 0.0 { t.hi() } else { t.lo() };
                if signal_hold(c, &t, id, t.speed > 0.0).is_some_and(|h| (h - front).abs() < 1.5) {
                    if let Some(p) = server::get_player(d) {
                        crate::advancements::award(c, &p.name, "red_signal");
                    }
                }
            }
        } else if !t.schedule.is_empty() && now >= t.until && ready(c, &t, id) {
            // Gone from the stop: its wait conditions no longer count. Without this, a train
            // that burns the coal it waited for falls short of its condition on the way and
            // coasts on at a crawl.
            t.until = 0;
            let entry = Stop::parse(&t.schedule[t.stop % t.schedule.len()]);
            let name = entry.station.clone();
            // Of the stations with that name, the one the train is already bound for, else
            // the first it can reach (`Navigation`'s search takes any station that matches).
            let named: Vec<(Key, Pos)> = c
                .stations
                .iter()
                .filter(|(k, s)| k.0 == t.dim && s.name.eq_ignore_ascii_case(name.trim()))
                .filter_map(|(k, _)| Some((*k, station_track(k)?)))
                .collect();
            let bound = named.iter().find(|(_, to)| place_of(&t, *to).is_some()).copied();
            let found = bound.or_else(|| named.iter().find(|(_, to)| plan(&mut t, *to)).copied());
            match found {
                Some((sk, to)) => {
                    // `Navigation.tick`: fuel burns on the way.
                    burn_fuel(&mut t);
                    let top = top_speed(&t);
                    let at = place_of(&t, to).unwrap_or(t.a);
                    // Stop with the leading bogey at the station (leading as the train came
                    // towards it: a small overshoot backs up to the same bogey).
                    let mid = (t.lo() + t.hi()) / 2.0;
                    let front = if at >= mid { t.hi() } else { t.lo() };
                    let mut left = at - front;
                    if (now + id as u64) % 5 == 0 {
                        t.held = signal_hold(c, &t, id, left >= 0.0);
                    }
                    if let Some(h) = t.held {
                        let to_signal = h - front;
                        if to_signal.signum() == left.signum() && to_signal.abs() < left.abs() {
                            left = to_signal;
                        } else if to_signal.abs() < 1.0 {
                            // Ran a little past the place to stop: stop here.
                            left = 0.0;
                        }
                    }
                    let brake = t.speed * t.speed / (2.0 * ACCEL * 0.8) + t.speed.abs();
                    if left.abs() < 0.05 && t.speed.abs() < ACCEL * 2.0 && t.held.is_some() && (at - front).abs() >= 0.05 {
                        // Waiting at a red signal.
                        t.speed = 0.0;
                    } else if left.abs() < 0.05 && t.speed.abs() < ACCEL * 2.0 {
                        t.speed = 0.0;
                        crate::chainconv::train_stop(c, id, sk);
                        // `StationBlockEntity`'s door control: the doors open at the platform.
                        let mut any = contraption::set_doors(id, true);
                        for car in &t.cars {
                            any |= contraption::set_doors(car.id, true);
                        }
                        if any {
                            DOORS_OPEN.with(|d| d.borrow_mut().insert(id));
                        }
                        t.stop += 1;
                        t.until = now + entry.delay.unwrap_or(t.wait) as u64 * 20;
                    } else if left.abs() <= brake {
                        want = Some(left.signum() * (2.0 * ACCEL * 0.8 * left.abs()).sqrt().min(top));
                    } else {
                        want = Some(left.signum() * top);
                    }
                }
                None if plan_portal(c, &mut t, &name) => {
                    // The station is in another dimension: run on into a portal that
                    // leads there, at full speed.
                    burn_fuel(&mut t);
                    let ahead = t.pts.last().is_some_and(|p| crate::portal::runs_into(t.dim, *p, None).is_some());
                    want = Some(if ahead { top_speed(&t) } else { -top_speed(&t) });
                }
                _ => {
                    // Nowhere to go: skip to the next stop.
                    t.stop += 1;
                    t.until = now + 40;
                }
            }
        }
        // Speed up or slow down towards what is wanted; coast otherwise.
        if let Some(w) = want {
            let d = (w - t.speed).clamp(-ACCEL * if w == 0.0 { 3.0 } else { 1.0 }, ACCEL * if w == 0.0 { 3.0 } else { 1.0 });
            t.speed += d;
        }
        let top = top_speed(&t);
        t.speed = t.speed.clamp(-top, top);
        if DERAILED.with(|d| d.borrow().contains(&id)) {
            // A crashed train stays where it is until it is taken apart.
            t.speed = 0.0;
        }
        // Doors shut as the train sets off, and stay locked while it moves.
        contraption::lock(id, t.speed != 0.0);
        for car in &t.cars {
            contraption::lock(car.id, t.speed != 0.0);
        }
        if t.speed != 0.0 && DOORS_OPEN.with(|d| d.borrow_mut().remove(&id)) {
            contraption::set_doors(id, false);
            for car in &t.cars {
                contraption::set_doors(car.id, false);
            }
        }
        if t.speed != 0.0 {
            let v = t.speed;
            if !advance(&mut t, v) {
                // Out of track: into a portal, the train comes out on the other side.
                if cross(c, &t, id).is_some() {
                    continue;
                }
                t.speed = 0.0;
            }
            let (at, turn) = t.pose();
            let _ = server::move_structure(id, at, Turn::about(Vec3::new(0.0, 1.0, 0.0), turn), 1);
            for (cid, cat, cturn) in t.car_poses() {
                let _ = server::move_structure(cid, cat, Turn::about(Vec3::new(0.0, 1.0, 0.0), cturn), 1);
                if now % 2 == 0 {
                    contraption::act(cid);
                }
            }
            if now % 2 == 0 {
                contraption::act(id);
            }
            run_over(c, &t, id);
            crash(c, &mut t, id);
        }
        c.trains.insert(id, t);
    }
}

const HOSTILE: &[&str] = &[
    "zombie", "husk", "drowned", "skeleton", "stray", "bogged", "creeper", "spider", "cave_spider", "witch", "pillager",
    "vindicator", "evoker", "ravager", "slime", "magma_cube", "blaze", "ghast", "piglin_brute", "hoglin", "zoglin",
    "zombified_piglin", "wither_skeleton", "enderman", "endermite", "silverfish", "phantom", "vex", "guardian",
    "elder_guardian", "shulker", "breeze", "zombie_villager", "warden",
];

/// Whether a player is aboard a train (on any of its carriages).
fn aboard(c: &Create, train: i32, t: &Train, player: i32) -> bool {
    server::vehicle(player).is_some_and(|v| v == train || t.cars.iter().any(|car| car.id == v) || c.train_cars.get(&v) == Some(&train))
}

/// The place a block and a half ahead of the leading bogey, the way the train goes.
fn nose(t: &Train) -> (f64, f64, f64) {
    if t.speed >= 0.0 {
        t.point(t.hi() + 1.5)
    } else {
        t.point(t.lo() - 1.5)
    }
}

/// Each train for the train map: its id, what it is doing, its dimension and where its
/// middle is.
pub fn on_map(c: &Create) -> Vec<(i32, String, u8, (f64, f64, f64))> {
    let mut out: Vec<_> = c.trains.iter().map(|(id, t)| {
        let n = t.schedule.len();
        let station = |i: usize| Stop::parse(&t.schedule[i % n]).station;
        let name = if n == 0 {
            if t.driver.is_some() { "Train (driven)".to_string() } else { "Train".to_string() }
        } else if t.speed == 0.0 && t.stop > 0 && c.tick < t.until {
            // Arrived: the stop already counts on to the next one.
            format!("Train at {}", station(t.stop - 1))
        } else {
            format!("Train to {}", station(t.stop))
        };
        (*id, name, t.dim, t.point((t.lo() + t.hi()) / 2.0))
    }).collect();
    out.sort_by_key(|x| x.0);
    out
}

/// `CarriageContraptionEntity`'s running over: what stands in front of a train going fast
/// is hurt and thrown aside; a hostile mob hit while a player drives is `train_roadkill`.
fn run_over(c: &mut Create, t: &Train, id: i32) {
    if t.speed.abs() < 0.1 {
        return;
    }
    let (x, y, z) = nose(t);
    let at = Location { x, y: y + 1.0, z, ..state::block_pos(&(t.dim, Pos::new(0, 0, 0))).center() };
    let hit = (t.speed.abs() * 10.0) as f32;
    for e in server::entities_near(at.clone(), 1.6) {
        if e.kind == "minecraft:item" || e.kind.ends_with("_display") || e.kind.ends_with("armor_stand") || e.health <= 0.0 {
            continue;
        }
        if server::get_player(e.id).is_some() && aboard(c, id, t, e.id) || server::vehicle(e.id).is_some() {
            continue;
        }
        server::damage(e.id, hit, None);
        let (dx, dz) = (e.location.x - x, e.location.z - z);
        let n = dx.hypot(dz).max(0.1);
        server::add_velocity(e.id, Vec3::new(dx / n * 0.6 + t.speed.signum() * 0.2, 0.4, dz / n * 0.6));
        let kind = e.kind.trim_start_matches("minecraft:");
        if HOSTILE.contains(&kind) {
            if let Some(p) = t.driver.and_then(server::get_player) {
                crate::advancements::award(c, &p.name, "train_roadkill");
            }
        }
    }
}

/// `Train.collideWithOtherTrains`: a train running into another stops dead, and so does the
/// other; whoever rides either sees it (`train_crash`), and a driver backing into it gets
/// `train_crash_backwards`.
fn crash(c: &mut Create, t: &mut Train, id: i32) {
    let (x, y, z) = nose(t);
    let mut hit = None;
    for (oid, o) in c.trains.iter() {
        if *oid == id || o.dim != t.dim {
            continue;
        }
        let (lo, hi) = (o.lo() - 1.5, o.hi() + 1.5);
        let mut s = lo;
        while s <= hi {
            let (px, py, pz) = o.point(s);
            if (px - x).powi(2) + (pz - z).powi(2) < 1.0 && (py - y).abs() < 2.0 {
                hit = Some(*oid);
                break;
            }
            s += 0.5;
        }
        if hit.is_some() {
            break;
        }
    }
    let Some(oid) = hit else { return };
    let backwards = t.speed < 0.0;
    t.speed = 0.0;
    if let Some(o) = c.trains.get_mut(&oid) {
        o.speed = 0.0;
    }
    DERAILED.with(|d| {
        let mut d = d.borrow_mut();
        d.insert(id);
        d.insert(oid);
    });
    let at = Location { x, y: y + 1.0, z, ..state::block_pos(&(t.dim, Pos::new(0, 0, 0))).center() };
    server::play_sound("minecraft:entity.generic.explode", at.clone(), 1.0, 1.2, None);
    let _ = server::spawn_particle("minecraft:explosion", at, 3, Vec3::new(0.5, 0.5, 0.5), 0.0, None);
    let other = c.trains.get(&oid).cloned();
    let riders: Vec<Player> = server::online_players()
        .into_iter()
        .filter(|p| aboard(c, id, t, p.id) || other.as_ref().is_some_and(|o| aboard(c, oid, o, p.id)))
        .collect();
    for p in riders {
        crate::advancements::award(c, &p.name, "train_crash");
    }
    if backwards {
        if let Some(p) = t.driver.and_then(server::get_player) {
            crate::advancements::award(c, &p.name, "train_crash_backwards");
        }
    }
}

/// One entry of a schedule (`ScheduleEntry`): the station to travel to, and what the train
/// waits for there before it goes on (`ScheduleWaitCondition`s), written after the name in
/// brackets: `Beta [10s redstone time 6000 riders 1]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stop {
    pub station: String,
    /// `ScheduledDelay`: seconds to wait (the schedule's wait when not given).
    pub delay: Option<u32>,
    /// `RedstoneLinkCondition`, here a redstone signal at the station.
    pub redstone: bool,
    /// `TimeOfDayCondition`: the time of day (ticks, 0 to 23999) to leave at.
    pub time: Option<u32>,
    /// `PlayerPassengerCondition`: players aboard before it leaves.
    pub riders: Option<u32>,
    /// `ItemThresholdCondition`: items of a kind (or `any`) in the train's chests and barrels,
    /// more than, fewer than or just this many: `items coal > 32`.
    pub items: Option<(String, char, u32)>,
    /// `IdleCargoCondition`: seconds the cargo has gone unchanged: `idle 5`.
    pub idle: Option<u32>,
    /// `FluidThresholdCondition`: millibuckets of a fluid (or `any`) in the train's tanks:
    /// `fluids water > 8000`.
    pub fluids: Option<(String, char, u32)>,
}

impl Stop {
    pub fn parse(s: &str) -> Stop {
        let (name, conds) = match s.split_once('[') {
            Some((n, c)) => (n, c.trim_end_matches(']')),
            None => (s, ""),
        };
        let mut st = Stop { station: name.trim().to_string(), ..Default::default() };
        let words: Vec<&str> = conds.split_whitespace().collect();
        let mut i = 0;
        while i < words.len() {
            let w = words[i].to_ascii_lowercase();
            let next = words.get(i + 1).and_then(|n| n.parse::<u32>().ok());
            match w.as_str() {
                "redstone" => st.redstone = true,
                "time" if next.is_some() => {
                    st.time = next.map(|t| t % 24000);
                    i += 1;
                }
                "riders" if next.is_some() => {
                    st.riders = next;
                    i += 1;
                }
                "idle" if next.is_some() => {
                    st.idle = next;
                    i += 1;
                }
                "items" | "fluids" if i + 1 < words.len() => {
                    let what = words[i + 1].to_ascii_lowercase();
                    let what = if what == "any" || what.contains(':') { what } else { format!("minecraft:{what}") };
                    // `> 32`, `>32`, or a bare number for "at least".
                    let (op, n, used) = match words.get(i + 2) {
                        Some(w) if w.starts_with(['>', '<', '=']) => {
                            let op = w.chars().next().unwrap_or('>');
                            match w[1..].parse::<u32>() {
                                Ok(n) => (op, Some(n), 2),
                                Err(_) => (op, words.get(i + 3).and_then(|n| n.parse().ok()), 3),
                            }
                        }
                        Some(w) => ('>', w.parse::<u32>().ok().map(|n| n.saturating_sub(1)), 2),
                        None => ('>', Some(0), 1),
                    };
                    if w == "items" {
                        st.items = Some((what, op, n.unwrap_or(0)));
                    } else {
                        st.fluids = Some((what, op, n.unwrap_or(0)));
                    }
                    i += used;
                }
                _ => {
                    if let Some(n) = w.strip_suffix('s').and_then(|n| n.parse().ok()) {
                        st.delay = Some(n);
                    }
                }
            }
            i += 1;
        }
        st
    }
}

/// Whether the conditions of the stop the train waits at are met.
fn ready(c: &Create, t: &Train, id: i32) -> bool {
    if t.stop == 0 || t.until == 0 {
        return true;
    }
    let st = Stop::parse(&t.schedule[(t.stop - 1) % t.schedule.len()]);
    if st.redstone && !station_named(c, t.dim, &st.station).is_some_and(|(k, _)| world::powered(&k)) {
        return false;
    }
    if let Some(at) = st.time {
        // Leaves within a quarter of a minute's worth of game time after the hour.
        let now = server::time_of_day() % 24000;
        if (now + 24000 - at) % 24000 > 300 {
            return false;
        }
    }
    if let Some(n) = st.riders {
        let aboard = server::passengers(id).into_iter().filter(|p| server::get_player(*p).is_some()).count() as u32;
        if aboard < n {
            return false;
        }
    }
    if let Some((what, op, n)) = &st.fluids {
        let have: u32 = std::iter::once(t.id)
            .chain(t.cars.iter().map(|c| c.id))
            .flat_map(|id| crate::cargo::fluids(&crate::contraption::uuid(id)))
            .filter(|(f, _)| what == "any" || f == what)
            .map(|(_, n)| n)
            .sum();
        let ok = match op {
            '<' => have < *n,
            '=' => have == *n,
            _ => have > *n,
        };
        if !ok {
            return false;
        }
    }
    if st.items.is_some() || st.idle.is_some() {
        let cargo = cargo(t);
        if let Some((what, op, n)) = &st.items {
            let have: u32 = cargo.iter().filter(|(id, _)| what == "any" || id == what).map(|(_, n)| *n).sum();
            let ok = match op {
                '<' => have < *n,
                '=' => have == *n,
                _ => have > *n,
            };
            if !ok {
                return false;
            }
        }
        if let Some(secs) = st.idle {
            let now = server::current_tick();
            let changed = CARGO_SEEN.with(|m| {
                let mut m = m.borrow_mut();
                let e = m.entry(t.id).or_insert((cargo.clone(), now));
                if e.0 != cargo {
                    *e = (cargo.clone(), now);
                }
                e.1
            });
            if now.saturating_sub(changed) < secs as u64 * 20 {
                return false;
            }
        }
    }
    true
}

thread_local! {
    /// Each waiting train's cargo when last looked at, and the tick it last changed.
    static CARGO_SEEN: std::cell::RefCell<std::collections::HashMap<i32, (Vec<(String, u32)>, u64)>> = Default::default();
}

/// How fast the train may go now: faster while it burns fuel, slower on a bend.
fn top_speed(t: &Train) -> f64 {
    match (t.turning(), t.fuel > 0) {
        (false, false) => TOP,
        (true, false) => TURNING,
        (false, true) => POWERED_TOP,
        (true, true) => POWERED_TURNING,
    }
}

/// `Train.burnFuel`: a tick of the fuel burning, or, with none left, one piece of furnace
/// fuel from the chests and barrels on its carriages (from the front, or from the back
/// going backwards; vaults give none), its burn time added and its bucket put back.
pub fn burn_fuel(t: &mut Train) {
    if t.fuel > 0 {
        t.fuel -= 1;
        return;
    }
    let mut ids: Vec<i32> = std::iter::once(t.id).chain(t.cars.iter().map(|c| c.id)).collect();
    if t.speed < 0.0 {
        ids.reverse();
    }
    for id in ids {
        for b in server::structure_blocks(id) {
            let p = StructurePos { structure: id, x: b.x, y: b.y, z: b.z };
            let Some(slots) = p.items() else { continue };
            for s in slots.into_iter().flatten() {
                let item = crate::assembly::id_of(&s);
                let Some((1, ticks)) = crate::processing::fuel_of(&item) else { continue };
                if !matches!(p.extract(Some(&s.id), 1), Ok(Some(_))) {
                    continue;
                }
                t.fuel += ticks as u32;
                if item == "minecraft:lava_bucket" {
                    let _ = p.insert(&ItemStack::new("minecraft:bucket", 1));
                }
                return;
            }
        }
    }
}

/// What the chests and barrels on all of a train's carriages hold, by kind, sorted.
fn cargo(t: &Train) -> Vec<(String, u32)> {
    let mut all: std::collections::BTreeMap<String, u32> = Default::default();
    for id in std::iter::once(t.id).chain(t.cars.iter().map(|c| c.id)) {
        for b in server::structure_blocks(id) {
            let p = StructurePos { structure: id, x: b.x, y: b.y, z: b.z };
            for s in p.items().unwrap_or_default().into_iter().flatten() {
                *all.entry(crate::assembly::id_of(&s)).or_default() += s.count as u32;
            }
        }
        for s in crate::cargo::stacks(&crate::contraption::uuid(id)) {
            *all.entry(s.id).or_default() += s.count;
        }
    }
    all.into_iter().collect()
}

/// `/create station <x> <y> <z> <what>`: `name <name>`, `assemble`, `apart`, `drive`,
/// `schedule <wait seconds> <station>,<station>...`, `stop`.
pub fn command(c: &mut Create, player: &Player, k: Key, args: &[String]) -> String {
    if !c.stations.contains_key(&k) {
        return "§cNo train station there.".into();
    }
    let here = station_track(&k).and_then(|p| train_at(c, p));
    let actions_here = ["Nothing", "Board and drive", "Start the schedule", "Stop the schedule", "Take the train apart"];
    let name = c.stations.get(&k).map(|s| s.name.clone()).unwrap_or_default();
    let mut values = vec![FormValue::Text(name)];
    let rest = args[1..].join(" ");
    let (choice, sched, wait) = match args[0].as_str() {
        "name" => {
            values[0] = FormValue::Text(rest.clone());
            (0, String::new(), 5.0)
        }
        "assemble" if here.is_none() => (1, String::new(), 5.0),
        "drive" => (actions_here.iter().position(|a| *a == "Board and drive").unwrap(), String::new(), 5.0),
        "schedule" => {
            let wait: f32 = args.get(1).and_then(|w| w.parse().ok()).unwrap_or(5.0);
            (2, args[2..].join(" "), wait)
        }
        "stop" => (3, String::new(), 5.0),
        "apart" => (4, String::new(), 5.0),
        _ => return "§cname <name> | assemble | apart | drive | schedule <wait> <stations> | stop".into(),
    };
    values.push(FormValue::Choice(choice as u32));
    values.push(FormValue::Text(sched));
    values.push(FormValue::Number(wait));
    set_form(c, player, k, values);
    describe(c, &k).unwrap_or_default()
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    if c.track_observers.contains(k) {
        let on = station_track(k).is_some_and(|p| occupied(c, k.0).contains_key(&p));
        return Some(format!("§6Track Observer§7: {}", if on { "§aa train is over it" } else { "§fno train" }));
    }
    if c.signals.contains(k) {
        let st = world::prop(&server::get_block(state::block_pos(k)), "state").unwrap_or("green").to_string();
        return Some(format!("§6Train Signal§7: §f{st}"));
    }
    let s = c.stations.get(k)?;
    let here = station_track(k).and_then(|p| train_at(c, p)).and_then(|id| c.trains.get(&id));
    let t = match here {
        Some(t) if !t.schedule.is_empty() => format!("a train is here (schedule: {})", t.schedule.join(", ")),
        Some(_) => "a train is here".to_string(),
        None => "no train".to_string(),
    };
    Some(format!("§6Train Station §f{}§7: {t}", s.name))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_read_as_they_are_written() {
        let pts = (0..9).map(|i| Pos::new(i, 64, -3)).collect();
        let car = Car { id: 0, da: -4.0, db: None, yaw0: 90.0, heading: 91.5 };
        let t = Train { id: 0, dim: 2, pts, a: 5.25, b: Some(3.25), yaw0: 90.0, speed: 0.0, driver: None, schedule: vec!["A 5".into(), "B [redstone]".into()], stop: 3, wait: 7, until: 140, heading: 88.0, pick: 0, held: None, cars: vec![car], fuel: 9, uuids: vec!["a".into(), "b".into()], backward: true };
        let text = row(&t, 100);
        let (back, derailed, doors, horn) = read(&text).unwrap();
        assert_eq!((back.until, back.b, back.schedule.len(), derailed, doors, horn), (40, Some(3.25), 2, false, false, None));
        assert_eq!(row(&back, 0), text);
        assert_eq!(uuids_of(&text), ["a", "b"]);
    }

    #[test]
    fn fuel_raises_top_speed() {
        let straight: Vec<Pos> = (0..20).map(|x| Pos::new(x, 0, 0)).collect();
        let mut t = Train { id: 1, dim: 0, pts: straight, a: 5.0, b: Some(8.0), yaw0: 0.0, speed: 1.0, driver: None, schedule: Vec::new(), stop: 0, wait: 5, until: 0, heading: 0.0, pick: 0, held: None, cars: Vec::new(), fuel: 0, uuids: Vec::new(), backward: false };
        assert_eq!(top_speed(&t) * 20.0, 28.0);
        t.fuel = 1600;
        assert_eq!(top_speed(&t) * 20.0, 40.0);
    }

    #[test]
    fn track_runs() {
        let r = track_run(Pos::new(0, 0, 0), Pos::new(3, 1, 2), Some(Dir::East)).unwrap();
        let ps: Vec<(i32, i32, i32)> = r.iter().map(|(p, _)| (p.x, p.y, p.z)).collect();
        assert_eq!(ps, vec![(1, 1, 0), (2, 1, 0), (3, 1, 0), (3, 1, 1), (3, 1, 2)]);
        assert_eq!(r[2].1, Dir::East);
        assert_eq!(r[3].1, Dir::South);
        assert!(track_run(Pos::new(0, 0, 0), Pos::new(1, 3, 0), None).is_err());
    }

    #[test]
    fn schedule_stops() {
        assert_eq!(Stop::parse(" Beta "), Stop { station: "Beta".into(), ..Default::default() });
        let s = Stop::parse("North End [10s redstone time 6000 riders 2]");
        assert_eq!(s.station, "North End");
        assert_eq!((s.delay, s.redstone, s.time, s.riders), (Some(10), true, Some(6000), Some(2)));
        let s = Stop::parse("Mine [items coal > 32 idle 5]");
        assert_eq!((s.items, s.idle), (Some(("minecraft:coal".into(), '>', 32)), Some(5)));
        let s = Stop::parse("Tanker [fluids water >= 1000]");
        assert_eq!(s.fluids, Some(("minecraft:water".into(), '>', 1000)));
        let s = Stop::parse("Mine [items any <1]");
        assert_eq!(s.items, Some(("any".into(), '<', 1)));
    }

    #[test]
    fn headings() {
        assert_eq!(heading_of(1.0, 0.0), 0.0);
        assert_eq!(heading_of(0.0, -1.0), 90.0);
        assert!((unwrap_near(170.0, -170.0) - 190.0).abs() < 1e-9);
    }
}

// ---------------------------------------------------------------- the schedule item

/// A train schedule (`ScheduleItem`): stations to go round and the wait at each, written
/// on the item and handed to a train at its station.
pub const SCHEDULE: &str = "create:schedule";
const SCHED_KEY: &str = "create_schedule";

/// What a schedule says: the wait in seconds and the stations, if anything is written.
pub fn written(s: &ItemStack) -> Option<(u32, Vec<String>)> {
    let c = s.components.as_deref()?;
    let at = c.find(SCHED_KEY)?;
    let body: String = c[at + SCHED_KEY.len()..].trim_start_matches([':', ' ', '"']).chars().take_while(|ch| *ch != '"').collect();
    let (wait, stops) = body.split_once('|')?;
    let stops: Vec<String> = stops.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    (!stops.is_empty()).then(|| (wait.parse().unwrap_or(5), stops))
}

/// A schedule with `stops` written on it, and lore listing them.
pub fn schedule_stack(wait: u32, stops: &[String]) -> ItemStack {
    let clean: Vec<String> = stops.iter().map(|s| s.replace(['"', '|', '\\', ','], "")).filter(|s| !s.is_empty()).collect();
    let mut st = ItemStack::new(SCHEDULE, 1).components(&format!("{{\"minecraft:custom_data\":{{{SCHED_KEY}:\"{wait}|{}\"}}}}", clean.join(",")));
    for s in &clean {
        st = st.lore(&format!("§7Travel to §f{s}"));
    }
    st.lore(&format!("§8Wait {wait}s at each"))
}

/// The schedule editor (`ScheduleScreen`), as a form.
pub fn schedule_form(player: &Player, held: &ItemStack) -> Option<u32> {
    let (wait, stops) = written(held).unwrap_or((5, Vec::new()));
    let f = Form::input("Train Schedule")
        .text("Stations (comma-separated). Optional wait conditions in brackets: [10s redstone time 6000 riders 1 items coal > 32 fluids water > 1000 idle 5]", "Station 1, Station 2 [redstone]", &stops.join(", "))
        .slider("Wait at each station (seconds)", 0.0, 60.0, 1.0, wait as f32)
        .submit("Save");
    panels::show_form(player, &f).ok()
}

/// Writes the form's answers on the schedule in the player's hand.
pub fn write_schedule(player: &Player, values: Vec<FormValue>) {
    let mut stops = Vec::new();
    let mut wait = 5u32;
    for v in values {
        match v {
            FormValue::Text(t) => stops = t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            FormValue::Number(n) => wait = n.round().max(0.0) as u32,
            _ => {}
        }
    }
    set_held_schedule(player.id, wait, &stops);
}

/// Writes on the first schedule in the hotbar: whether there was one.
pub fn set_held_schedule(player: i32, wait: u32, stops: &[String]) -> bool {
    let inv = server::inventory(player);
    let Some(slot) = (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == SCHEDULE)) else { return false };
    let count = inv[slot as usize].as_ref().map(|s| s.count).unwrap_or(1);
    let mut st = schedule_stack(wait, stops);
    st.count = count;
    let _ = server::set_slot(player, slot, Some(&st));
    true
}

/// A schedule used on a station with a train at it: the train takes it and sets off
/// (`ScheduleItem.interactLivingEntity`, handed to the train's conductor).
pub fn hand_schedule(c: &mut Create, player: &Player, k: Key, held: &ItemStack) {
    let say = |m: &str| server::send_action_bar(player.id, &format!("§6Train Schedule§7: {m}"));
    let Some((wait, stops)) = written(held) else {
        say("§cschedule is blank (right-click in the air to edit)");
        return;
    };
    let Some(id) = station_track(&k).and_then(|p| train_at(c, p)) else {
        say("§cno train at this station");
        return;
    };
    if let Some(t) = c.trains.get_mut(&id) {
        t.schedule = stops;
        t.wait = wait;
        t.stop = 0;
        t.until = 0;
        t.driver = None;
    }
    say("§aschedule assigned to train");
    crate::advancements::award(c, &player.name, "conductor");
}

// ---------------------------------------------------------------- making bogeys

/// `StationBlockEntity.trackClicked`: railway casing used on the track a station puts trains
/// together on makes a bogey above it; the wrench on a bogey there switches its size.
/// Whether the click was taken.
pub fn track_clicked(c: &Create, player: &Player, at: BlockPos, held: &str) -> bool {
    let k = state::key(&at);
    let here = server::get_block(at);
    let (track, bogey) = if is_track(&here) {
        (k.1, None)
    } else if is_bogey(&here) && held == crate::plugin::WRENCH {
        (k.1.offset(Dir::Down), Some(here.clone()))
    } else {
        return false;
    };
    if bogey.is_none() && held != CASING {
        return false;
    }
    let near_station = c.stations.keys().filter(|s| s.0 == k.0 && (s.1.x - track.x).abs() <= MAX_LENGTH as i32 && (s.1.z - track.z).abs() <= MAX_LENGTH as i32).any(|s| station_track(s).is_some_and(|st| station_line(k.0, st).contains(&track)));
    if !near_station {
        if bogey.is_none() {
            server::send_action_bar(player.id, "§cBogeys can only be placed on track next to a station");
            return true;
        }
        return false;
    }
    let up = state::block_pos(&(k.0, track.offset(Dir::Up)));
    if let Some(old) = bogey {
        let facing = world::prop(&old, "facing").unwrap_or("north").to_string();
        let to = if world::id(&old) == BOGEY { LARGE_BOGEY } else { BOGEY };
        let _ = server::set_block(up, &format!("{to}[facing={facing}]"));
        server::play_sound("minecraft:block.copper.place", up.center(), 0.6, 1.2, None);
        return true;
    }
    let above = server::get_block(up);
    if server::get_block_info(&above).is_some_and(|i| i.hardness < 0.0) {
        return true;
    }
    if !world::is_air(&above) {
        server::break_block(up, true);
    }
    let along = axis_of(&here).unwrap_or(Dir::North);
    let _ = server::set_block(up, &format!("{BOGEY}[facing={}]", along.name()));
    server::play_sound("minecraft:block.netherite_block.place", up.center(), 0.8, 0.8, None);
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, CASING, 1);
    }
    server::send_action_bar(player.id, "§6Bogey placed");
    true
}

// ---------------------------------------------------------------- laying track

/// Laying a run of track between two places (`TrackPlacement`): Create bends one smooth
/// curve between them; here the run goes straight along one way and then the other,
/// turning at a corner piece, and climbs or drops a block at a time on the straight parts.
/// The pieces to lay from `from` to `to`, with the way each runs; `first` says which way
/// to go first (the way the track at `from` runs, if it is track).
pub fn track_run(from: Pos, to: Pos, first: Option<Dir>) -> Result<Vec<(Pos, Dir)>, String> {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let x_first = match first.map(|d| d.axis()) {
        Some(crate::kinetics::Axis::Z) => dz == 0,
        _ => dx != 0,
    };
    let leg = |n: i32, along_x: bool| -> Vec<Dir> {
        let d = if along_x { if n > 0 { Dir::East } else { Dir::West } } else if n > 0 { Dir::South } else { Dir::North };
        vec![d; n.unsigned_abs() as usize]
    };
    let mut steps = if x_first { leg(dx, true) } else { leg(dz, false) };
    let corner = steps.len();
    steps.extend(if x_first { leg(dz, false) } else { leg(dx, true) });
    if steps.len() > 64 {
        return Err("too long (max 64 tracks at a time)".into());
    }
    // Climbs (or drops) go on straight steps whose piece and the one before it run the same
    // way: not onto or off the corner, nor the first step off a turn.
    let dy = to.y - from.y;
    let mut climbs: Vec<usize> = Vec::new();
    for i in 0..steps.len() {
        let before = if i == 0 { first.unwrap_or(steps[0]) } else { steps[i - 1] };
        let corner_piece = corner > 0 && corner < steps.len() && (i == corner - 1 || i == corner);
        if before.axis() == steps[i].axis() && !corner_piece && steps.get(i + 1).is_none_or(|n| n.axis() == steps[i].axis()) {
            climbs.push(i);
        }
    }
    if climbs.len() < dy.unsigned_abs() as usize {
        return Err("slope too steep (max 1 block up per block forward)".into());
    }
    let climb_at: HashSet<usize> = climbs.into_iter().take(dy.unsigned_abs() as usize).collect();
    let mut out = Vec::new();
    let mut p = from;
    for (i, d) in steps.iter().enumerate() {
        p = p.offset(*d);
        if climb_at.contains(&i) {
            p = p.add(0, dy.signum(), 0);
        }
        // A corner piece runs the way the run arrives at it.
        out.push((p, *d));
    }
    Ok(out)
}

/// Sneak-using track: the first click marks where the run starts, the second lays it.
pub fn lay_track(c: &mut Create, player: &Player, clicked: BlockPos, face: Option<Direction>) -> bool {
    let k = state::key(&clicked);
    let here = server::get_block(clicked);
    let spot = if is_track(&here) {
        k.1
    } else if face == Some(Direction::Up) || face.is_none() {
        k.1.offset(Dir::Up)
    } else {
        return false;
    };
    let say = |m: &str| server::send_action_bar(player.id, &format!("§6Track§7: {m}"));
    let Some((sd, start)) = c.track_start.remove(&player.id) else {
        c.track_start.insert(player.id, (k.0, spot));
        say("sneak-click the end point to lay track");
        return true;
    };
    if sd != k.0 || start == spot {
        say("§cselection cancelled");
        return true;
    }
    let first = track_at(sd, start).and_then(|s| axis_of(&s));
    let run = match track_run(start, spot, first) {
        Ok(r) => r,
        Err(e) => {
            say(&format!("§c{e}"));
            return true;
        }
    };
    // The start piece is already there when it is track; the rest must be free.
    let pieces: Vec<(Pos, Dir)> = run.into_iter().filter(|(p, _)| track_at(sd, *p).is_none()).collect();
    for (p, _) in &pieces {
        let s = contraption::block(sd, *p);
        if !world::is_air(&s) && !world::is_passable(&s) {
            say("§cpath is blocked");
            return true;
        }
    }
    let need = pieces.len() as u32 + if track_at(sd, start).is_none() { 1 } else { 0 };
    if player.game_mode != GameMode::Creative {
        let have: u32 = server::inventory(player.id).iter().flatten().filter(|s| s.id == TRACK).map(|s| s.count as u32).sum();
        if have < need {
            say(&format!("§cneeds {need} track"));
            return true;
        }
        server::take_item(player.id, TRACK, need);
    }
    if track_at(sd, start).is_none() {
        let d = pieces.first().map(|(_, d)| *d).unwrap_or(Dir::North);
        let _ = server::set_block(state::block_pos(&(sd, start)), &format!("{TRACK}[facing={}]", d.name()));
    }
    for (p, d) in &pieces {
        let _ = server::set_block(state::block_pos(&(sd, *p)), &format!("{TRACK}[facing={}]", d.name()));
    }
    server::play_sound("minecraft:block.metal.place", state::block_pos(&(sd, spot)).center(), 0.8, 1.0, None);
    say(&format!("laid {need} pieces"));
    true
}

/// `StationSummaryDisplaySource` / `TrainTimetable`: for a station, each train whose
/// schedule calls there, with when it is due: `Now` for one standing there, else the time
/// at full speed over the straight distance (`in 12s`, `in 3min`).
pub fn timetable(c: &Create, k: &Key) -> Option<Vec<String>> {
    let s = c.stations.get(k)?;
    let track = station_track(k)?;
    let here = train_at(c, track);
    let mut rows: Vec<(f64, String)> = Vec::new();
    let mut ids: Vec<&i32> = c.trains.keys().collect();
    ids.sort();
    for (n, id) in ids.into_iter().enumerate() {
        let t = &c.trains[id];
        if t.dim != k.0 {
            continue;
        }
        let calls = t.schedule.iter().any(|e| Stop::parse(e).station.eq_ignore_ascii_case(&s.name));
        if Some(*id) == here && (calls || t.schedule.is_empty()) {
            rows.push((0.0, format!("Train {} Now", n + 1)));
            continue;
        }
        if !calls {
            continue;
        }
        let (x, _, z) = t.point(t.a);
        let d = ((x - track.x as f64).powi(2) + (z - track.z as f64).powi(2)).sqrt();
        let secs = d / TOP / 20.0 + (t.until.saturating_sub(c.tick) as f64) / 20.0;
        let when = if secs < 60.0 { format!("in {}s", secs.ceil() as i64) } else { format!("in {}min", (secs / 60.0).ceil() as i64) };
        rows.push((secs, format!("Train {} {when}", n + 1)));
    }
    rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Some(rows.into_iter().map(|r| r.1).collect())
}

/// The driver sprinting sounds the train's whistle, if it has one (`HonkPacket`); doing so
/// while moving is `train_whistle`.
fn honk(c: &mut Create, id: i32, driver: i32) {
    let Some(size) = HORNS.with(|h| h.borrow().get(&id).copied()) else { return };
    let Some(st) = server::get_structure(id) else { return };
    let sound = match size {
        0 => "minecraft:block.note_block.chime",
        1 => "minecraft:block.note_block.flute",
        _ => "minecraft:block.note_block.didgeridoo",
    };
    server::play_sound(sound, st.at.clone(), 3.0, 0.8, None);
    let _ = server::spawn_particle("minecraft:cloud", st.at.offset(0.0, 1.5, 0.0), 4, Vec3::new(0.2, 0.3, 0.2), 0.02, None);
    if c.trains.get(&id).is_some_and(|t| t.speed.abs() > 0.01) {
        if let Some(p) = server::get_player(driver) {
            crate::advancements::award(c, &p.name, "train_whistle");
        }
    }
}
