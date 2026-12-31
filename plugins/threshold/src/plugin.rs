//! Events, the key, and walking through.

use crate::behind::Behind;
use crate::config::Config;
use crate::content::{self, KEY};
use crate::gate::{self, Along, Cell, Opening, Point, Way};
use crate::ghosts::Ghosts;
use crate::land::{Land, Names};
use crate::store::{self, Link};
use crate::view::{self, AIR, Limits, Sides, State};
use flint_plugin::prelude::*;
use flint_plugin::{permission, warn};
use std::collections::{HashMap, HashSet};

pub const ADMIN: &str = "threshold.admin";
const LOOK_TESTS: [&str; 2] = [include_str!("../testbench/threshold.toml"), include_str!("../testbench/nether.toml")];
const PORTAL: &str = "minecraft:nether_portal";
/// The largest Nether portal the game makes.
const LARGEST_PORTAL: i32 = 21;
/// So many gates one player sees through at a time.
const GATES: usize = 3;
/// A player can be shown 65536 places. The depth gives way before that is reached.
const PLACES: usize = 40_000;
/// Chunks read in a tick at most, for the view and to look for portals.
const READS: usize = 3;
/// So many lights at most (a plugin may show 256).
const LIGHTS: usize = 240;
/// The Nether is never quite dark. Shown elsewhere it needs lights for that.
const NETHER_GLOW: u8 = 10;
/// Chunks were looked through for portals so many ticks ago: look again.
const SEARCH_AGAIN: u64 = 6000;
/// The same for chunks that something has changed in: commands and other plugins put portals there without a word.
const SEARCH_CHANGED: u64 = 100;
/// The game looks through its saved land to say where a portal leads.
const ASK_AGAIN: u64 = 200;
/// The game puts a new portal at most 16 blocks from where it should be: so many chunks around are needed for it.
const ROOM: i32 = 1;
/// No portal could be made at the other end: try again after so long.
const MAKE_AGAIN: u64 = 6000;
/// One steps on through a gate at the speed one came with, as the game slows it down on the ground.
const GRIP: f64 = 0.546;

struct Gate {
    way: Option<Way>,
    /// When the game was last asked where it leads.
    asked: u64,
    /// Chunks kept ready at the other end.
    held: Vec<ChunkPos>,
    /// When somebody was last near.
    used: u64,
    linked: bool,
    /// The game knows of no portal at the other end, and when one can be made there next.
    alone: bool,
    make: u64,
}

/// What a player is shown, and what they did last.
#[derive(Default)]
struct Watcher {
    dim: u8,
    shown: Vec<(Cell, State)>,
    lights: Vec<(Cell, u8)>,
    eye: Point,
    gates: Vec<Opening>,
    edition: u64,
    at: Option<(u8, Point)>,
    /// The first doorway they chose with a key.
    first: Option<(Opening, u8)>,
}

pub struct Threshold {
    cfg: Config,
    links: Vec<Link>,
    gates: HashMap<Opening, Gate>,
    land: Land,
    watchers: HashMap<i32, Watcher>,
    ghosts: Ghosts,
    behind: Behind,
    /// When a chunk was looked through for Nether portals.
    searched: HashMap<(u8, i32, i32), u64>,
    /// Chunks something has changed in since, and how far that is known (`changed_chunks`).
    changed: HashSet<(u8, i32, i32)>,
    since: [u64; 2],
    /// Where things near linked doorways were.
    things: HashMap<i32, Point>,
    veils: [State; 4],
    now: u64,
}

struct Both<'a> {
    land: &'a mut Land,
    way: Way,
}

impl Sides for Both<'_> {
    fn here(&mut self, c: Cell) -> Option<State> {
        self.land.at(self.way.from.dim, c)
    }

    fn there(&mut self, c: Cell) -> Option<State> {
        let s = self.land.at(self.way.to.dim, c)?;
        Some(self.land.names.turned(s, 4 - self.way.quarters))
    }

    fn clear(&self, s: State) -> bool {
        self.land.names.clear(s)
    }
}

fn point(l: &Location) -> Point {
    [l.x, l.y, l.z]
}

fn cell(b: BlockPos) -> (u8, Cell) {
    (dims::code(b.dimension), [b.x, b.y, b.z])
}

fn pos(dim: u8, c: Cell) -> BlockPos {
    BlockPos::in_dimension(dims::from_code(dim), c[0], c[1], c[2])
}

fn place(dim: u8, p: Point, yaw: f32, pitch: f32) -> Location {
    Location { dimension: dims::from_code(dim), x: p[0], y: p[1], z: p[2], yaw, pitch }
}

fn distance(a: Point, b: Point) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// How bright the sky of a dimension is now, 0 to 15.
fn daylight(dim: u8) -> u8 {
    match dim {
        0 => match server::time_of_day() % 24000 {
            0..12000 | 23500.. => 15,
            12000..13000 | 22500..23500 => 10,
            _ => 4,
        },
        1 => 0,
        _ => 4,
    }
}

impl Threshold {
    // ---------- where the gates are ----------

    fn put_links(&mut self) {
        self.gates.retain(|_, g| {
            if g.linked {
                server::release_chunks(&g.held);
            }
            !g.linked
        });
        for l in &self.links {
            for way in [Way::new(l.a, l.b, l.quarters), Way::new(l.b, l.a, (4 - l.quarters) % 4)] {
                self.gates.insert(way.from, Gate { way: Some(way), asked: 0, held: Vec::new(), used: 0, linked: true, alone: false, make: 0 });
            }
        }
    }

    /// The Nether portal that has this block.
    fn portal_at(&mut self, dim: u8, at: Cell) -> Option<Opening> {
        let state = self.land.at_once(dim, at);
        let along = match self.land.names.name(state) {
            s if !s.starts_with(PORTAL) => return None,
            s if s.contains("axis=z") => Along::Z,
            _ => Along::X,
        };
        let land = std::cell::RefCell::new(&mut self.land);
        let free = |c: Cell| {
            let mut land = land.borrow_mut();
            let s = land.at_once(dim, c);
            land.names.name(s).starts_with(PORTAL)
        };
        Opening::find(dim, at, along, LARGEST_PORTAL, &free)
    }

    fn found_portal(&mut self, dim: u8, at: Cell) {
        if self.gates.keys().any(|o| o.dim == dim && o.has(at)) {
            return;
        }
        if let Some(o) = self.portal_at(dim, at) {
            self.gates.insert(o, Gate { way: None, asked: 0, held: Vec::new(), used: self.now, linked: false, alone: false, make: 0 });
        }
    }

    /// Looks for Nether portals around the players, a chunk or two in a tick.
    fn search(&mut self, players: &[Player]) {
        let mut left = 2;
        // (As far as one sees through them, the nearest first.)
        let far = (self.cfg.range / 16.0).ceil() as i32;
        let ring = |r: i32| (-r..=r).flat_map(move |x| (-r..=r).map(move |z| (x, z))).filter(move |(x, z)| x.abs().max(z.abs()) == r);
        for p in players {
            let (dim, b) = cell(p.location.block());
            if dim > 1 {
                continue;
            }
            for (x, z) in (0..=far).flat_map(ring).map(|(x, z)| ((b[0] >> 4) + x, (b[2] >> 4) + z)) {
                let again = if self.changed.contains(&(dim, x, z)) { SEARCH_CHANGED } else { SEARCH_AGAIN };
                if self.searched.get(&(dim, x, z)).is_some_and(|t| self.now < t + again) {
                    continue;
                }
                let Some(c) = server::read_chunk(ChunkPos { dimension: dims::from_code(dim), x, z }) else {
                    // (Not made yet: ask again in a while.)
                    self.searched.insert((dim, x, z), (self.now + 100).saturating_sub(SEARCH_AGAIN));
                    continue;
                };
                self.searched.insert((dim, x, z), self.now);
                self.changed.remove(&(dim, x, z));
                let portals: HashSet<u16> = (0..).zip(&c.palette).filter(|(_, n)| n.starts_with(PORTAL)).map(|(i, _)| i).collect();
                if !portals.is_empty() {
                    for (i, _) in c.blocks.iter().enumerate().filter(|(_, b)| portals.contains(b)) {
                        let i = i as i32;
                        self.found_portal(dim, [x * 16 + (i & 15), c.min_y + (i >> 8), z * 16 + (i >> 4 & 15)]);
                    }
                }
                left -= 1;
                if left == 0 {
                    return;
                }
            }
        }
    }

    /// Remembers which of the chunks that were looked through have changed since.
    fn hear_of_changes(&mut self) {
        for dim in 0..2u8 {
            if !self.searched.keys().any(|k| k.0 == dim) {
                continue;
            }
            let news = server::changed_chunks(dims::from_code(dim), self.since[usize::from(dim)]);
            self.since[usize::from(dim)] = news.upto;
            self.changed.extend(news.chunks.iter().map(|c| (dim, c.x, c.z)).filter(|k| self.searched.contains_key(k)));
        }
        self.changed.retain(|k| self.searched.contains_key(k));
    }

    /// Finds out where a Nether portal leads: to the portal that the game would take somebody to.
    fn lead(&mut self, o: Opening) {
        let Some(g) = self.gates.get_mut(&o).filter(|g| g.way.is_none() && self.now >= g.asked) else { return };
        g.asked = self.now + ASK_AGAIN;
        g.alone = false;
        let exit = server::portal_exit(pos(o.dim, o.foot()));
        if let Ok(None) = exit
            && let Some(g) = self.gates.get_mut(&o)
        {
            g.alone = true;
        }
        let Ok(Some(exit)) = exit else { return };
        let (dim, at) = cell(exit);
        let Some(to) = self.portal_at(dim, at) else { return };
        let quarters = match (o.along, to.along) {
            (Along::X, Along::Z) => 1,
            (Along::Z, Along::X) => 3,
            _ => 0,
        };
        if let Some(g) = self.gates.get_mut(&o) {
            g.way = Some(Way::new(o, to, quarters));
            // (Other chunks are needed now than while it was made.)
            server::release_chunks(&std::mem::take(&mut g.held));
        }
        self.land.edition += 1;
    }

    /// Has the game make the portal at the other end that it would make for the first who goes through: a thing nobody sees
    /// goes ahead, once the land over there is ready.
    fn send_ahead(&mut self, o: Opening) {
        if !self.cfg.make_other_side || !self.cfg.nether_portals {
            return;
        }
        let now = self.now;
        let Some(g) = self.gates.get_mut(&o).filter(|g| !g.linked && g.way.is_none() && g.alone && now >= g.make) else { return };
        let c = o.center();
        if g.held.is_empty() {
            let there = |v: f64| if o.dim == 0 { v / 8.0 } else { v * 8.0 }.floor() as i32 >> 4;
            let (x, z, dimension) = (there(c[0]), there(c[2]), dims::from_code(1 - o.dim));
            g.held = (-ROOM..=ROOM).flat_map(|dx| (-ROOM..=ROOM).map(move |dz| ChunkPos { dimension, x: x + dx, z: z + dz })).collect();
            if server::hold_chunks(&g.held).is_err() {
                g.held.clear();
                g.make = now + MAKE_AGAIN;
            }
            return;
        }
        if !g.held.iter().all(|c| server::is_loaded(BlockPos { dimension: c.dimension, x: c.x * 16, y: 64, z: c.z * 16 })) {
            return;
        }
        g.make = now + MAKE_AGAIN;
        g.asked = now + 10;
        // (It is gone by itself two seconds later.)
        let thing = "{Item:{id:\"minecraft:obsidian\",count:1},Age:5960s,PickupDelay:32767s,NoGravity:1b,Tags:[\"threshold\"]}";
        match server::spawn_entity("minecraft:item", place(o.dim, [c[0], f64::from(o.low) + 0.1, c[2]], 0.0, 0.0), Some(thing)) {
            Ok(id) => {
                let _ = server::set_seen_by(id, Some(&[]));
                let _ = server::set_saved(id, false);
            }
            Err(e) => warn!("nothing can be sent ahead through a portal: {e}"),
        }
    }

    /// Whether a gate still stands.
    fn stands(&self, o: &Opening, linked: bool) -> bool {
        if !server::is_loaded(pos(o.dim, o.cell(o.lo, o.low, o.at))) {
            return true;
        }
        if linked {
            return o.rim().all(|c| !passable(o.dim, c));
        }
        o.cells().all(|c| server::get_block(pos(o.dim, c)).starts_with(PORTAL))
    }

    /// Twice a second: gates that are gone, those near players, and the land at their far ends.
    fn tend(&mut self, players: &[Player]) {
        let now = self.now;
        let near: Vec<Opening> = self
            .gates
            .keys()
            .filter(|o| players.iter().any(|p| dims::code(p.location.dimension) == o.dim && distance(point(&p.location), o.center()) < self.cfg.range + 12.0))
            .copied()
            .collect();
        for o in near {
            // (The other one of a pair is gone with the first.)
            let Some((linked, far)) = self.gates.get(&o).map(|g| (g.linked, g.way.map(|w| w.to))) else { continue };
            if !self.stands(&o, linked) {
                self.gone(&o);
                continue;
            }
            if far.is_some_and(|to| !self.stands(&to, linked)) {
                if linked {
                    self.gone(&o);
                    continue;
                }
                if let Some(g) = self.gates.get_mut(&o) {
                    g.way = None;
                }
            }
            self.lead(o);
            self.send_ahead(o);
            let Some(g) = self.gates.get_mut(&o) else { continue };
            g.used = now;
            if let Some(w) = g.way.filter(|_| g.held.is_empty()) {
                let c = w.to.center();
                let (x, z) = ((c[0].floor() as i32) >> 4, (c[2].floor() as i32) >> 4);
                let dimension = dims::from_code(w.to.dim);
                // (All that one sees there, and what lies beside it.)
                let ready = (self.cfg.depth + 15) / 16 + 1;
                g.held = (-ready..=ready).flat_map(|dx| (-ready..=ready).map(move |dz| ChunkPos { dimension, x: x + dx, z: z + dz })).collect();
                if let Err(e) = server::hold_chunks(&g.held) {
                    warn!("the land behind a gate cannot be made ready: {e}");
                }
            }
        }
        // (Two gates can need the same chunks. What is let go here is held again by the other one's next turn.)
        let mut let_go = false;
        for g in self.gates.values_mut().filter(|g| !g.held.is_empty() && now > g.used + 600) {
            server::release_chunks(&std::mem::take(&mut g.held));
            let_go = true;
        }
        if let_go {
            self.gates.values_mut().for_each(|g| g.held.clear());
        }
        self.gates.retain(|_, g| g.linked || now < g.used + 6000);
        self.searched.retain(|_, t| now < *t + SEARCH_AGAIN);
    }

    fn gone(&mut self, o: &Opening) {
        let Some(g) = self.gates.remove(o) else { return };
        server::release_chunks(&g.held);
        self.land.edition += 1;
        if g.linked {
            self.links.retain(|l| l.a != *o && l.b != *o);
            store::save(&self.links);
            self.put_links();
            let c = o.center();
            server::play_sound("minecraft:block.amethyst_block.break", place(o.dim, c, 0.0, 0.0), 1.0, 0.6, None);
        } else {
            self.searched.clear();
        }
    }

    // ---------- what one sees ----------

    /// The gates somebody can look through from here, the nearest first.
    fn in_sight(&self, dim: u8, eye: Point) -> Vec<Way> {
        let mut near: Vec<(f64, Way)> = self
            .gates
            .iter()
            .filter(|(o, g)| o.dim == dim && (g.linked || self.cfg.nether_portals))
            .filter_map(|(o, g)| Some((distance(o.center(), eye), g.way?)))
            .filter(|(d, _)| *d <= self.cfg.range)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(GATES);
        near.into_iter().map(|n| n.1).collect()
    }

    fn veil(&self, way: &Way) -> Option<State> {
        // (In the same world the sky is the right one.)
        if way.from.dim == way.to.dim {
            return None;
        }
        Some(self.veils[match way.to.dim {
            1 => 2,
            2 => 3,
            _ if daylight(0) > 4 => 0,
            _ => 1,
        }])
    }

    fn see(&mut self, p: &Player) {
        let dim = dims::code(p.location.dimension);
        let eyes = p.eyes();
        let eye = point(&eyes);
        self.watchers.entry(p.id).or_default();
        let ways = if p.health > 0.0 { self.in_sight(dim, eye) } else { Vec::new() };
        let Some(w) = self.watchers.get_mut(&p.id).filter(|w| !ways.is_empty() || !w.gates.is_empty() || !w.shown.is_empty() || !w.lights.is_empty()) else {
            return;
        };
        if w.dim == dim && w.edition == self.land.edition && distance(w.eye, eye) < 0.05 && w.gates.len() == ways.len() {
            return;
        }
        (w.eye, w.edition) = (eye, self.land.edition);
        w.gates = ways.iter().map(|w| w.from).collect();
        let was = if w.dim == dim { std::mem::take(&mut w.shown) } else { self.unshow(p.id) };
        let info = p.location.dimension.info();
        let (lowest, highest) = info.map_or((-64, 319), |i| (i.lowest, i.highest));
        let (mut shown, mut lights, mut places): (Vec<(Cell, State)>, Vec<(Cell, u8)>, usize) = (Vec::new(), Vec::new(), PLACES);
        for way in &ways {
            let limits = Limits { depth: self.cfg.depth, places, lowest, highest, veil: self.veil(way) };
            let v = view::look(way, eye, &limits, &mut Both { land: &mut self.land, way: *way });
            places = places.saturating_sub(v.shown.len()).max(2000);
            if !self.gates.get(&way.from).is_some_and(|g| g.linked) {
                shown.extend(way.from.cells().map(|c| (c, AIR)));
            }
            shown.extend(v.shown);
            // What is bright over there is bright here too. (Under the open sky on both sides it is so by itself. Else
            // what is shown shuts the light of the sky out in the player's game, however bright it is here.)
            let day = daylight(way.to.dim);
            let few = v.airy.len() + lights.len() > LIGHTS;
            for c in v.airy.iter().filter(|c| !few || (c[0] & 7 < 4) == (c[2] & 7 < 4) && c[1] & 7 < 4) {
                let (block, sky) = self.land.light(way.to.dim, way.cell(*c));
                let same_sky = way.to.dim == 0 && way.from.dim == 0 && sky == 15 && self.land.light(0, *c).1 == 15;
                let least = if way.to.dim == 1 { NETHER_GLOW } else { 0 };
                let level = block.max((sky + day).saturating_sub(15)).max(least);
                if !same_sky && level > 3 && lights.len() < LIGHTS {
                    lights.push((*c, level));
                }
            }
        }
        // (Where two overlap, the nearer gate's comes first.)
        shown.sort_by_key(|s| s.0);
        shown.dedup_by_key(|s| s.0);
        self.tell(p.id, dim, &was, &shown);
        let same = self.watchers.get(&p.id).is_some_and(|w| w.lights == lights);
        if !same && let Err(e) = p.show_lights(lights.iter().map(|(c, l)| (pos(dim, *c), *l))) {
            warn!("no light behind a gate for {}: {e}", p.name);
        }
        if let Some(w) = self.watchers.get_mut(&p.id) {
            (w.dim, w.shown, w.lights) = (dim, shown, lights);
        }
    }

    fn tell(&self, player: i32, dim: u8, was: &[(Cell, State)], now: &[(Cell, State)]) {
        let mut news = view::changes(was, now);
        // (The same block over and over is cheapest for the server.)
        news.sort_by_key(|n| n.1);
        let names: &Names = &self.land.names;
        let blocks: Vec<ShownBlock> = news.into_iter().map(|(c, s)| ShownBlock { pos: pos(dim, c), block: s.map(|s| names.name(s).to_string()) }).collect();
        if !blocks.is_empty()
            && let Err(e) = server::show_blocks(player, &blocks)
        {
            warn!("the other side of a gate cannot be shown: {e}");
        }
    }

    /// They see their own world again. Gives what they are shown from now on: nothing.
    fn unshow(&mut self, player: i32) -> Vec<(Cell, State)> {
        if let Some(w) = self.watchers.get_mut(&player) {
            let (dim, was) = (w.dim, std::mem::take(&mut w.shown));
            w.lights.clear();
            self.tell(player, dim, &was, &[]);
            let _ = server::show_lights(player, &[]);
        }
        Vec::new()
    }

    // ---------- walking through ----------

    fn step(&mut self, p: &Player) {
        let (dim, at) = (dims::code(p.location.dimension), point(&p.location));
        let w = self.watchers.entry(p.id).or_default();
        let before = w.at.replace((dim, at));
        let Some((_, from)) = before.filter(|b| b.0 == dim && distance(b.1, at) < 8.0) else {
            // Whoever is put right into the middle (the game's own portals do that) has yet to choose a side.
            if self.gates.keys().any(|o| o.dim == dim && o.between(at)) {
                w.at = None;
            }
            return;
        };
        if from == at {
            return;
        }
        if p.health <= 0.0 || p.game_mode == GameMode::Spectator {
            return;
        }
        let Some(way) = self.gates.iter().filter(|(o, g)| o.dim == dim && (g.linked || self.cfg.nether_portals) && o.crossed(from, at)).find_map(|(_, g)| g.way) else { return };
        let mut to = way.point(way.from.past(from, at));
        to[1] = to[1].max(f64::from(way.to.low));
        let there = place(way.to.dim, to, way.yaw(p.location.yaw), p.location.pitch);
        if !server::is_loaded(there.block()) {
            server::load_chunk(ChunkPos { dimension: there.dimension, x: there.block().x >> 4, z: there.block().z >> 4 });
        }
        let speed = gate::turned([at[0] - from[0], at[1] - from[1], at[2] - from[2]], way.quarters);
        // (Whoever rides goes with what they ride.)
        let who = server::vehicle(p.id).unwrap_or(p.id);
        server::teleport(who, there);
        let grip = if server::on_ground(p.id) { GRIP } else { 0.91 };
        server::set_velocity(who, Vec3::new(speed[0] * grip, speed[1] * 0.98, speed[2] * grip));
        if let Some(w) = self.watchers.get_mut(&p.id) {
            w.at = Some((way.to.dim, to));
        }
        if let Some(now) = server::get_player(p.id) {
            self.see(&now);
        }
    }

    /// Things thrown, shot or walking on their own go through linked doorways too. (Nether portals take them by themselves.)
    fn things_step(&mut self) {
        let mut seen = HashMap::new();
        let ways: Vec<Way> = self.gates.values().filter(|g| g.linked && self.now < g.used + 40).filter_map(|g| g.way).collect();
        for way in ways {
            let c = way.from.center();
            let reach = f64::from(way.from.width().max(way.from.height())) / 2.0 + 4.0;
            for e in server::entities_near(place(way.from.dim, c, 0.0, 0.0), reach) {
                let fixed = ["player", "display", "marker", "interaction", "item_frame", "painting", "leash_knot", "mannequin", "end_crystal"];
                if fixed.iter().any(|f| e.kind.ends_with(f)) || !e.kind.starts_with("minecraft:") || self.ghosts.is_one(e.id) || server::vehicle(e.id).is_some() {
                    continue;
                }
                let at = point(&e.location);
                let Some(from) = self.things.get(&e.id).filter(|f| way.from.crossed(**f, at) && distance(**f, at) < 10.0).copied() else {
                    seen.entry(e.id).or_insert(at);
                    continue;
                };
                if server::passengers(e.id).iter().any(|r| self.watchers.contains_key(r)) {
                    continue;
                }
                let mut to = way.point(way.from.past(from, at));
                to[1] = to[1].max(f64::from(way.to.low));
                let v = server::velocity(e.id).map_or([at[0] - from[0], at[1] - from[1], at[2] - from[2]], |v| [v.x, v.y, v.z]);
                let v = gate::turned(v, way.quarters);
                server::teleport(e.id, place(way.to.dim, to, way.yaw(e.location.yaw), e.location.pitch));
                server::set_velocity(e.id, Vec3::new(v[0], v[1], v[2]));
                seen.insert(e.id, to);
            }
        }
        self.things = seen;
    }

    fn show_mobs(&mut self, players: &[Player]) {
        let mut gates: HashMap<Opening, (Way, Vec<(String, Point)>)> = HashMap::new();
        for p in players {
            let Some(w) = self.watchers.get(&p.id) else { continue };
            for o in &w.gates {
                if let Some(way) = self.gates.get(o).and_then(|g| g.way) {
                    gates.entry(*o).or_insert((way, Vec::new())).1.push((p.uuid.clone(), w.eye));
                }
            }
        }
        self.behind.follow(gates.values(), self.cfg.depth, players, |id| self.ghosts.is_one(id));
        if !self.cfg.mobs {
            return;
        }
        for (way, viewers) in gates.values() {
            self.ghosts.follow(way, viewers, players, &self.behind, self.cfg.depth, self.now);
        }
        self.ghosts.keep_only(&gates.keys().copied().collect::<Vec<_>>());
    }

    // ---------- the key ----------

    /// The doorway somebody means who clicks on a block around it, or on the wall or floor in it.
    fn doorway(&self, p: &Player, at: BlockPos) -> Option<(Opening, u8)> {
        let (dim, c) = cell(at);
        let eye = p.eyes();
        let yaw = f64::from(p.location.yaw).to_radians();
        // Which way they look decides between two that cross.
        let axes = if yaw.sin().abs() > yaw.cos().abs() { [Along::Z, Along::X] } else { [Along::X, Along::Z] };
        let mut around: Vec<Cell> = Vec::new();
        for d in [[0, 1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]] {
            around.push([c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
        }
        for along in axes {
            let free = |c: Cell| passable(dim, c);
            let mut found: Vec<Opening> = around.iter().filter_map(|a| Opening::find(dim, *a, along, self.cfg.largest, &free)).collect();
            // (The smallest that the clicked block belongs to: not the whole gap between two walls.)
            found.retain(|o| o.rim().any(|r| r == c));
            found.sort_by_key(|o| o.width() * o.height());
            if let Some(o) = found.first() {
                let ahead = o.own(point(&eye))[2] > f64::from(o.at) + 0.5;
                let front = match (along, ahead) {
                    (Along::X, true) => 0,
                    (Along::X, false) => 2,
                    (Along::Z, true) => 3,
                    (Along::Z, false) => 1,
                };
                return Some((*o, front));
            }
        }
        None
    }

    fn turn_key(&mut self, p: &Player, at: BlockPos) -> Result<String, String> {
        if !self.cfg.players_link && !p.has_permission(ADMIN) {
            return Err("Only operators can link doorways.".into());
        }
        let (o, front) = self.doorway(p, at).ok_or_else(|| format!("Not a valid frame: needs solid blocks around an opening up to {0}x{0}.", self.cfg.largest))?;
        if let Some(l) = self.links.iter().find(|l| l.a == o || l.b == o).copied() {
            if !p.sneaking {
                return Err("This doorway is already linked. Sneak + right-click with the key to unlink it.".into());
            }
            self.gone(&l.a);
            if p.game_mode != GameMode::Creative {
                let _ = server::give_item(p.id, &ItemStack::new(KEY, 1));
            }
            return Ok("§7Doorways unlinked.".into());
        }
        let w = self.watchers.entry(p.id).or_default();
        let Some((first, first_front)) = w.first.filter(|f| f.0 != o) else {
            w.first = Some((o, front));
            return Ok(format!("§dNow use the key on another {}x{} doorway to link them.", o.width(), o.height()));
        };
        if (first.width(), first.height()) != (o.width(), o.height()) {
            w.first = Some((o, front));
            return Err(format!("Size mismatch: first was {}x{}, this one is {}x{}. Starting fresh from this one.", first.width(), first.height(), o.width(), o.height()));
        }
        w.first = None;
        if !self.stands(&first, true) {
            return Err("The first doorway is no longer valid.".into());
        }
        if p.game_mode != GameMode::Creative && server::take_item(p.id, KEY, 1) == 0 {
            return Err("You need a Threshold Key in your hand.".into());
        }
        self.links.push(Link { a: first, b: o, quarters: gate::quarters_between(first_front, front) });
        store::save(&self.links);
        self.put_links();
        self.land.edition += 1;
        server::play_sound("minecraft:block.end_portal_frame.fill", place(o.dim, o.center(), 0.0, 0.0), 1.0, 1.2, None);
        Ok("§dDoorways linked! Walk on through.".into())
    }

    fn command(&mut self, sender: &CommandSender, args: &[&str]) -> Result<(), String> {
        match args {
            ["reload"] => {
                self.cfg = Config::load()?;
                self.land.edition += 1;
                server::reply("§aReloaded Threshold config.");
            }
            ["list"] => {
                server::reply(&format!("§7{} linked doorway pairs ({} active gates)", self.links.len(), self.gates.values().filter(|g| g.way.is_some() && self.now < g.used + 40).count()));
                for (n, l) in (1..).zip(&self.links) {
                    let say = |o: &Opening| {
                        let c = o.cell(o.lo, o.low, o.at);
                        format!("{}, {}, {} ({})", c[0], c[1], c[2], dims::from_code(o.dim).id())
                    };
                    server::reply(&format!("§f#{n}§7 {} <-> {}", say(&l.a), say(&l.b)));
                }
            }
            ["unlink", n] => {
                let n: usize = n.trim_start_matches('#').parse().map_err(|_| "Provide a link number from /threshold list.")?;
                let l = *n.checked_sub(1).and_then(|n| self.links.get(n)).ok_or("No linked pair with that number.")?;
                self.gone(&l.a);
                server::reply("§aDoorways unlinked.");
            }
            // For tests: what somebody is shown.
            ["status"] => {
                let p = sender.player().ok_or("Only players can use this subcommand.")?;
                let w = self.watchers.get(&p.id);
                let out = serde_json::json!({"shown": w.map_or(0, |w| w.shown.len()), "lights": w.map_or(0, |w| w.lights.len()), "gates": w.map_or(0, |w| w.gates.len())});
                server::reply(&out.to_string());
            }
            _ => return Err("/threshold [list | unlink <number> | reload | status]".into()),
        }
        Ok(())
    }
}

/// Whether a doorway may have this in it.
fn passable(dim: u8, c: Cell) -> bool {
    let b = server::get_block(pos(dim, c));
    matches!(&*b, "minecraft:air" | "minecraft:cave_air") || server::get_block_info(&b).is_some_and(|i| !i.solid && i.replaceable)
}

impl Plugin for Threshold {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Threshold".into(), ..info }
    }

    fn content() -> Content {
        // (`enable` says what is wrong with the file.)
        content::content(Config::load().unwrap_or_default().nether_loading_screen)
    }

    fn enable() -> Result<Threshold, String> {
        let links = store::open();
        let cfg = Config::load()?;
        permission::declare(ADMIN, "Manage linked doorways and reload Threshold config", 2)?;
        Command::new("threshold").description("Manage see-through portal doorways").usage("/threshold [list | unlink <number> | reload | status]").permission(ADMIN).register()?;
        LOOK_TESTS.iter().for_each(|t| server::publish("testbench:test", t));
        server::schedule(1, 1);
        server::hear_with("on_interact", &[KEY])?;
        let mut land = Land::default();
        land.names.number("minecraft:air");
        let veils = ["day", "night", "nether", "end"].map(|s| land.names.number(&content::veil(s)));
        let mut t = Threshold {
            cfg,
            links,
            gates: HashMap::new(),
            land,
            watchers: HashMap::new(),
            ghosts: Ghosts::default(),
            behind: Behind::default(),
            searched: HashMap::new(),
            changed: HashSet::new(),
            since: [0; 2],
            things: HashMap::new(),
            veils,
            now: 0,
        };
        t.put_links();
        Ok(t)
    }

    fn disable(&mut self) {
        self.behind.show_all();
        self.ghosts.keep_only(&[]);
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.now += 1;
        self.land.now = self.now;
        let players = server::online_players();
        if players.is_empty() {
            self.behind.show_all();
            self.ghosts.keep_only(&[]);
            return Outcome::Allow;
        }
        if self.cfg.nether_portals {
            self.search(&players);
        }
        if self.now.is_multiple_of(10) {
            if self.cfg.nether_portals {
                self.hear_of_changes();
            }
            self.tend(&players);
            if self.now.is_multiple_of(100) {
                self.behind.mend(&players);
            }
            self.land.keep_up();
        }
        if self.gates.is_empty() && self.watchers.values().all(|w| w.shown.is_empty()) {
            self.behind.show_all();
            return Outcome::Allow;
        }
        for p in &players {
            self.step(p);
        }
        self.things_step();
        self.land.read_some(READS);
        for p in &players {
            // (Each second tick, and not all in the same one.)
            if (self.now + p.id as u64).is_multiple_of(2)
                && let Some(p) = server::get_player(p.id)
            {
                self.see(&p);
            }
        }
        if self.now.is_multiple_of(2) {
            self.show_mobs(&players);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.watchers.remove(&player.id);
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(at) = block.filter(|_| item.is_some_and(|i| i.id == KEY)) else { return Outcome::Allow };
        if hand == Hand::MainHand {
            match self.turn_key(&player, at) {
                Ok(text) => player.send_action_bar(&text),
                Err(e) => player.send_action_bar(&format!("§c{e}")),
            }
        }
        Outcome::Cancel
    }

    fn on_interact_entity(&mut self, _player: Player, entity: Entity, _hand: Hand) -> Outcome {
        if self.ghosts.is_one(entity.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_mount(&mut self, rider: Entity, vehicle: Entity) -> Outcome {
        if self.ghosts.is_one(vehicle.id) && !self.ghosts.is_one(rider.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_portal(&mut self, entity: Entity, _to: Dimension) -> Outcome {
        // (It may be another one over there.)
        self.behind.show(entity.id);
        // Players go through by walking, at once, where the other side is known. (The game asks as soon as they touch the
        // portal, with their feet still in front of it.)
        let (dim, at) = cell(entity.location.block());
        let ready = |(o, g): (&Opening, &Gate)| o.dim == dim && !g.linked && g.way.is_some() && o.beside(at);
        if self.cfg.nether_portals && entity.kind == "minecraft:player" && self.gates.iter().any(ready) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_portal_open(&mut self, _way: PortalWay, blocks: Vec<BlockPos>) -> Outcome {
        // (The blocks are there in a moment: look for it then.)
        for b in blocks {
            self.searched.remove(&(dims::code(b.dimension), b.x >> 4, b.z >> 4));
        }
        self.gates.values_mut().for_each(|g| g.asked = self.now + 5);
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            LOOK_TESTS.iter().for_each(|t| server::publish("testbench:test", t));
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = self.command(&sender, &args) {
            server::refuse(&e);
        }
        Outcome::Allow
    }
}
