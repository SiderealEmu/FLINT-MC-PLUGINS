//! Drawing the world into files, a little in every tick: which chunks wait, and the work.
//!
//! Land nobody has seen on the map yet is drawn at once, the chunks nearest to players first:
//! each goes into the flat tile in memory, which is what minimaps show. All else waits for
//! that. Chunks that changed wait `delay_seconds`, so that a player who builds has their work
//! drawn once and not block by block. The files follow: the flat tiles, the zoomed out ones,
//! then the 3D tiles, which take most of the time. A whole world is gone through region by
//! region, the land near players first. Everything is done in small steps, and stops whenever
//! the tick's time is up.

use crate::config::{self, Config, DIMENSIONS};
use crate::files::Files;
use crate::mesh;
use crate::scan::{Chunk, Cut};
use crate::tile::Tile;
use flint_plugin::prelude::*;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Zoom levels: a tile of level n covers 128 * 2^n blocks.
pub const ZOOMS: u8 = 6;
/// Chunks kept to look at again (their neighbours need them): some 100 KB each.
const CHUNKS: usize = 110;
const TILES: usize = 80;
/// So many tiles more may stay in memory while their files are behind: those are made one by
/// one, in the time there is for drawing.
const TILES_BEHIND: usize = 16;
/// How long a look at what changed may take to read tiles.
const LOOK: Duration = Duration::from_millis(5);
/// Files changed lately that browsers are told of.
const NEWS: usize = 2000;
/// Land this close to a player (in chunks) may be on their minimap.
const NEAR: i32 = 12;
/// How long a flat tile in memory waits for more of its chunks before it is written, in ticks,
/// and how long at most when there is always something nearer to draw.
const GATHER: u64 = 40;
const GATHER_MOST: u64 = 200;
/// Zoomed out tiles are put together this often, so that what is drawn in between is done once.
const ZOOM_EVERY: u64 = 100;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize)]
pub enum Layer {
    Surface,
    Caves,
}

impl Layer {
    pub fn name(self) -> &'static str {
        match self {
            Layer::Surface => "surface",
            Layer::Caves => "caves",
        }
    }
}

/// The Nether in `DIMENSIONS`.
const NETHER: u8 = 1;
/// (dimension, x, z) of a tile, a region or a chunk.
type Place = (u8, i32, i32);
type TileKey = (u8, Layer, u8, i32, i32);

/// Chunks of a tile that wait to be drawn, one bit each.
#[derive(Clone, Copy, Default)]
struct Waiting {
    now: u64,
    /// Those that changed, and the tick from which to draw them.
    later: u64,
    due: u64,
}

/// What still waits, as it is kept over a restart.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Saved {
    /// Tiles with the chunks to draw, one bit each.
    tiles: Vec<(Place, u64)>,
    regions: Vec<Place>,
    zooms: Vec<(TileKey, u8)>,
    /// Dimensions whose whole land was set to be drawn once.
    begun: Vec<u8>,
    /// 3D tiles to make, by tile, one bit each.
    #[serde(default)]
    meshes: Vec<(Place, u16)>,
}

pub const STATE: &str = "/state.json";
/// Where the tiles are.
const TILES_AT: &str = "/web/tiles/";

pub struct Renderer {
    dims: Vec<u8>,
    caves: bool,
    three_d: bool,
    budget: Duration,
    /// The same while land near a player is missing.
    pub near_budget: Duration,
    /// Time drawn over the budget, taken off the next ticks'.
    owed: Duration,
    delay: u64,
    seen: HashMap<u8, u64>,
    /// Chunks to draw, by tile.
    changed: BTreeMap<Place, Waiting>,
    /// Flat tiles whose file is behind, and since when.
    unsaved: BTreeMap<TileKey, u64>,
    /// 3D tiles to make: a bit for each of the 4 by 4 in a tile, and the tick from which.
    meshes: BTreeMap<Place, (u16, u64)>,
    /// The tile whose 3D tiles are being made.
    mesh_job: Option<(Place, u16)>,
    /// Chunks drawn into flat tiles since it was last asked.
    painted: Vec<Place>,
    /// A whole world's chunks, by tile, and the regions still to look into.
    whole: BTreeMap<Place, u64>,
    regions: VecDeque<Place>,
    /// Zoomed out tiles to put together again: which quarters.
    zooms: BTreeMap<TileKey, u8>,
    begun: Vec<u8>,
    /// The tick the zoomed out tiles were last all done.
    zoomed: u64,
    chunks: HashMap<Place, (Option<Rc<Chunk>>, u64)>,
    tiles: HashMap<TileKey, (Option<Rc<Tile>>, u64)>,
    /// Which chunks of the closest flat tiles were ever drawn, one bit each, for all looked at so
    /// far: no need to read a tile again to know.
    there: HashMap<Place, u64>,
    clock: u64,
    news: VecDeque<(u64, String)>,
    pub news_count: u64,
    /// Chunks drawn since the plugin started.
    pub drawn: u64,
    dirty: bool,
    files: Files,
}

fn div(v: i32, by: i32) -> i32 {
    v.div_euclid(by)
}

pub fn tile_file(k: TileKey) -> String {
    format!("{}/{}/{}/{}_{}.fmt", DIMENSIONS[k.0 as usize].1, k.1.name(), k.2, k.3, k.4)
}

fn mesh_file(dim: u8, x: i32, z: i32) -> String {
    format!("{}/3d/{x}_{z}.fmt", DIMENSIONS[dim as usize].1)
}

impl Renderer {
    pub fn new(c: &Config) -> Renderer {
        let dims: Vec<u8> = c.render.worlds.iter().filter_map(|w| config::dim_named(w)).filter_map(config::dim_index).collect();
        let mut r = Renderer {
            caves: c.render.caves,
            three_d: c.render.three_d,
            budget: Duration::from_millis(c.render.budget_ms.min(45) as u64),
            near_budget: Duration::from_millis(c.render.near_budget_ms.max(c.render.budget_ms).min(45) as u64),
            owed: Duration::ZERO,
            delay: c.render.delay_seconds as u64 * 20,
            seen: HashMap::new(),
            changed: BTreeMap::new(),
            unsaved: BTreeMap::new(),
            meshes: BTreeMap::new(),
            mesh_job: None,
            painted: Vec::new(),
            whole: BTreeMap::new(),
            regions: VecDeque::new(),
            zooms: BTreeMap::new(),
            begun: Vec::new(),
            zoomed: 0,
            chunks: HashMap::new(),
            tiles: HashMap::new(),
            there: HashMap::new(),
            clock: 0,
            news: VecDeque::new(),
            news_count: 0,
            drawn: 0,
            dirty: false,
            files: Files::default(),
            dims,
        };
        if let Some(s) = std::fs::read(STATE).ok().and_then(|b| serde_json::from_slice::<Saved>(&b).ok()) {
            r.whole = s.tiles.into_iter().filter(|t| r.dims.contains(&t.0.0)).collect();
            r.regions = s.regions.into_iter().filter(|t| r.dims.contains(&t.0)).collect();
            r.zooms = s.zooms.into_iter().collect();
            r.begun = s.begun;
            r.meshes = s.meshes.into_iter().filter(|t| r.three_d && r.dims.contains(&t.0.0)).map(|(k, m)| (k, (m, 0))).collect();
        }
        for d in r.dims.clone() {
            // From here on the server keeps count of what changes.
            r.seen.insert(d, server::changed_chunks(DIMENSIONS[d as usize].0, 0).upto);
            if !r.begun.contains(&d) {
                r.render_all(d);
            }
        }
        r
    }

    /// Draw a whole dimension (again).
    pub fn render_all(&mut self, dim: u8) {
        self.regions.retain(|r| r.0 != dim);
        self.whole.retain(|t, _| t.0 != dim);
        self.regions.extend(server::saved_regions(DIMENSIONS[dim as usize].0).into_iter().map(|(x, z)| (dim, x, z)));
        if !self.begun.contains(&dim) {
            self.begun.push(dim);
        }
        self.dirty = true;
    }

    /// Draw the land within so many chunks of a chunk; how many chunks that is.
    pub fn render_around(&mut self, dim: u8, cx: i32, cz: i32, radius: i32) -> u32 {
        let mut n = 0;
        for z in cz - radius..=cz + radius {
            for x in cx - radius..=cx + radius {
                *self.whole.entry((dim, div(x, 8), div(z, 8))).or_default() |= bit(x, z);
                n += 1;
            }
        }
        self.dirty = true;
        n
    }

    /// Stop drawing whole worlds; changes are still drawn. False when none was being drawn.
    pub fn cancel(&mut self) -> bool {
        let any = !self.whole.is_empty() || !self.regions.is_empty();
        self.whole.clear();
        self.regions.clear();
        self.dirty = true;
        any
    }

    /// (tiles with changes, chunks of whole worlds known of, regions not looked into yet, 3D
    /// tiles to make).
    pub fn waiting(&self) -> (usize, u32, usize, u32) {
        let meshes = self.meshes.values().map(|m| m.0).chain(self.mesh_job.map(|j| j.1)).map(u16::count_ones).sum();
        (self.changed.len(), self.whole.values().map(|m| m.count_ones()).sum(), self.regions.len(), meshes)
    }

    pub fn draws(&self, d: Dimension) -> bool {
        config::dim_index(d).is_some_and(|d| self.dims.contains(&d))
    }

    pub fn layers(&self, dim: u8) -> Vec<Layer> {
        if self.caves && dim == 0 { vec![Layer::Surface, Layer::Caves] } else { vec![Layer::Surface] }
    }

    /// Files that changed after news number `since`.
    pub fn news(&self) -> impl Iterator<Item = &(u64, String)> {
        self.news.iter()
    }

    pub fn save(&mut self, always: bool) {
        if !self.dirty && !always {
            return;
        }
        let mut tiles: BTreeMap<Place, u64> = self.whole.clone();
        let mut zooms = self.zooms.clone();
        if always {
            for k in self.unsaved.keys().copied().collect::<Vec<_>>() {
                self.write_tile(k);
            }
            zooms.clone_from(&self.zooms);
        } else {
            // Their files come one by one. Should the server crash before, they are drawn again.
            for (dim, layer, zoom, x, z) in self.unsaved.keys().copied() {
                if zoom == 0 {
                    tiles.insert((dim, x, z), u64::MAX);
                } else {
                    zooms.insert((dim, layer, zoom, x, z), 15);
                }
            }
        }
        self.dirty = false;
        self.changed.iter().for_each(|(k, w)| *tiles.entry(*k).or_default() |= w.now | w.later);
        let mut meshes: BTreeMap<Place, u16> = self.meshes.iter().map(|(k, m)| (*k, m.0)).collect();
        if let Some((k, m)) = self.mesh_job {
            *meshes.entry(k).or_default() |= m;
        }
        let s = Saved {
            tiles: tiles.into_iter().collect(),
            regions: self.regions.iter().copied().collect(),
            zooms: zooms.into_iter().collect(),
            begun: self.begun.clone(),
            meshes: meshes.into_iter().collect(),
        };
        self.files.put(STATE.into(), serde_json::to_vec(&s).unwrap_or_default());
        if always {
            self.files.finish();
        }
    }

    /// The job that wrote files is over.
    pub fn written(&mut self, job: u32, end: Result<Vec<u8>, String>) {
        let files = self.files.done(job, end);
        self.tell(files);
    }

    /// Ask the server what changed: the chunks (dimension, x, z).
    pub fn look_for_changes(&mut self) -> Vec<(u8, i32, i32)> {
        let mut all = Vec::new();
        let from = Instant::now();
        for d in self.dims.clone() {
            let news = server::changed_chunks(DIMENSIONS[d as usize].0, self.seen.get(&d).copied().unwrap_or(0));
            self.seen.insert(d, news.upto);
            for c in news.chunks {
                self.chunks.remove(&(d, c.x, c.z));
                let at = (d, div(c.x, 8), div(c.z, 8));
                // Land that is on no map yet does not wait. (Nor does what there is no time to
                // look up.)
                let late = !self.there.contains_key(&at) && from.elapsed() >= LOOK;
                let new = late || self.there(at) & bit(c.x, c.z) == 0;
                let (clock, delay) = (self.clock, self.delay);
                let w = self.changed.entry(at).or_default();
                if new {
                    w.now |= bit(c.x, c.z);
                } else if w.now & bit(c.x, c.z) == 0 {
                    if w.later == 0 {
                        w.due = clock + delay;
                    }
                    w.later |= bit(c.x, c.z);
                }
                self.dirty = true;
                all.push((d, c.x, c.z));
            }
        }
        // It comes off the time for drawing.
        self.owed += from.elapsed();
        all
    }

    /// The chunks of a tile that were ever drawn.
    fn there(&mut self, at: Place) -> u64 {
        if let Some(m) = self.there.get(&at) {
            return *m;
        }
        let mask = self.tile((at.0, Layer::Surface, 0, at.1, at.2)).map_or(0, |t| (0..64).filter(|i| t.has(i % 8, i / 8)).fold(0, |m, i| m | 1 << i));
        self.there.insert(at, mask);
        mask
    }

    /// Draw for the time a tick gives. `players`: the chunks where players are, for what comes
    /// first.
    pub fn work(&mut self, players: &[(u8, i32, i32)]) {
        self.clock += 1;
        let files = self.files.tick();
        self.tell(files);
        if self.budget.is_zero() {
            return;
        }
        for w in self.changed.values_mut().filter(|w| w.later != 0 && w.due <= self.clock) {
            w.now |= std::mem::take(&mut w.later);
        }
        // Land of a whole world that a player is at does not wait for its turn.
        for i in (0..self.regions.len()).rev().filter(|i| away(players, self.regions[*i], 32) <= NEAR).collect::<Vec<_>>() {
            self.look_into(i);
        }
        for at in self.whole.keys().filter(|at| away(players, **at, 8) <= NEAR).copied().collect::<Vec<_>>() {
            self.changed.entry(at).or_default().now |= self.whole.remove(&at).unwrap_or(0);
        }
        let budget = if self.nearest(players).is_some_and(|(far, ..)| far <= NEAR) { self.near_budget } else { self.budget };
        if self.owed >= budget {
            self.owed -= budget;
            return;
        }
        let time = budget - self.owed;
        let from = Instant::now();
        while from.elapsed() < time {
            if !self.step(players) {
                break;
            }
        }
        self.owed = from.elapsed().saturating_sub(time);
    }

    /// The chunk to draw next: how far from a player it is, its tile, x and z.
    fn nearest(&self, players: &[(u8, i32, i32)]) -> Option<(i32, Place, i32, i32)> {
        let (_, at, now) = self.changed.iter().filter(|(_, w)| w.now != 0).map(|(at, w)| (away(players, *at, 8), *at, w.now)).min()?;
        (0..64).filter(|i| now >> i & 1 == 1).map(|i| (at.1 * 8 + i % 8, at.2 * 8 + i / 8)).map(|(x, z)| (away(players, (at.0, x, z), 1), at, x, z)).min()
    }

    /// One piece of work; false when nothing waits.
    fn step(&mut self, players: &[(u8, i32, i32)]) -> bool {
        let oldest = self.unsaved.iter().min_by_key(|(_, since)| **since).map(|(k, since)| (*k, self.clock - since));
        if let Some((k, _)) = oldest.filter(|o| o.1 >= GATHER_MOST || self.unsaved.len() > TILES / 2) {
            self.write_tile(k);
            return true;
        }
        if let Some((_, at, x, z)) = self.nearest(players) {
            if let Some(w) = self.changed.get_mut(&at) {
                w.now &= !bit(x, z);
                if w.now | w.later == 0 {
                    self.changed.remove(&at);
                }
            }
            self.draw_chunk(at.0, x, z);
            return true;
        }
        if let Some((k, _)) = oldest.filter(|o| o.1 >= GATHER) {
            self.write_tile(k);
            return true;
        }
        if !self.zooms.is_empty() && self.clock >= self.zoomed + ZOOM_EVERY && (self.whole.is_empty() || self.zooms.len() > 40) {
            let more = self.zoom_step();
            if self.zooms.is_empty() {
                self.zoomed = self.clock;
            }
            return more;
        }
        if self.mesh_job.is_none() {
            let next = self.meshes.iter().filter(|(_, m)| m.1 <= self.clock).map(|(at, _)| (away(players, *at, 8), *at)).min();
            self.mesh_job = next.and_then(|(_, at)| Some((at, self.meshes.remove(&at)?.0)));
        }
        if let Some((at, mask)) = self.mesh_job.take() {
            self.mesh_step(at, mask);
            return true;
        }
        if self.whole.len() < 16
            && let Some(i) = (0..self.regions.len()).min_by_key(|i| away(players, self.regions[*i], 32))
        {
            self.look_into(i);
            return true;
        }
        let Some(at) = self.whole.keys().min_by_key(|k| away(players, **k, 8)).copied() else { return false };
        self.changed.entry(at).or_default().now |= self.whole.remove(&at).unwrap_or(0);
        true
    }

    /// Find the chunks of a region that waits.
    fn look_into(&mut self, i: usize) {
        let Some((d, rx, rz)) = self.regions.remove(i) else { return };
        for c in server::saved_chunks(DIMENSIONS[d as usize].0, rx, rz) {
            *self.whole.entry((d, div(c.x, 8), div(c.z, 8))).or_default() |= bit(c.x, c.z);
        }
    }

    /// Draw a chunk into the flat tiles in memory, and set its 3D tile to be made.
    fn draw_chunk(&mut self, dim: u8, x: i32, z: i32) {
        let Some(c) = self.chunk(dim, x, z) else { return };
        for layer in self.layers(dim) {
            let cut = match layer {
                Layer::Caves => Cut::Caves,
                Layer::Surface if dim == NETHER => Cut::UnderRoof,
                Layer::Surface => Cut::Top,
            };
            let k = (dim, layer, 0, div(x, 8), div(z, 8));
            self.tile(k);
            let Some((tile, _)) = self.tiles.get_mut(&k) else { continue };
            if Rc::make_mut(tile.get_or_insert_default()).put((x & 7) as usize, (z & 7) as usize, &c, &c.columns(cut)) {
                self.unsaved.entry(k).or_insert(self.clock);
                if layer == Layer::Surface {
                    // (Looked up again when it is next asked for, if it was not known.)
                    let has = tile.as_ref().is_some_and(|t| t.has((x & 7) as usize, (z & 7) as usize));
                    self.there.entry((dim, k.3, k.4)).and_modify(|m| *m = *m & !bit(x, z) | if has { bit(x, z) } else { 0 });
                    self.painted.push((dim, x, z));
                }
            }
        }
        if self.three_d {
            let (mx, mz) = (div(x, 2), div(z, 2));
            self.want_mesh(dim, mx, mz);
            // A change on a chunk's edge opens or shuts its neighbour's side.
            for (nx, nz) in [(div(x - 1, 2), mz), (div(x + 1, 2), mz), (mx, div(z - 1, 2)), (mx, div(z + 1, 2))] {
                if (nx, nz) != (mx, mz) && self.files.exists(&format!("{TILES_AT}{}", mesh_file(dim, nx, nz))) {
                    self.want_mesh(dim, nx, nz);
                }
            }
        }
        self.drawn += 1;
        self.dirty = true;
    }

    fn want_mesh(&mut self, dim: u8, mx: i32, mz: i32) {
        // Its neighbours are often on their way too.
        self.meshes.entry((dim, div(mx, 4), div(mz, 4))).or_insert((0, self.clock + GATHER)).0 |= 1 << ((mz & 3) * 4 + (mx & 3));
    }

    /// The chunks drawn into flat tiles since the last call.
    pub fn painted(&mut self) -> Vec<Place> {
        std::mem::take(&mut self.painted)
    }

    /// Read one chunk for the next 3D tile of a tile, or make it when they are all there.
    fn mesh_step(&mut self, at: Place, mask: u16) {
        let dim = at.0;
        let i = mask.trailing_zeros() as i32;
        let (mx, mz) = (at.1 * 4 + i % 4, at.2 * 4 + i / 4);
        let near = |i: i32| (mx * 2 - 1 + i % 4, mz * 2 - 1 + i / 4);
        // One chunk at a time, so that a tick's time is kept to.
        if let Some((x, z)) = (0..16).map(near).find(|(x, z)| !self.has_chunk(dim, *x, *z)) {
            self.chunk(dim, x, z);
            self.mesh_job = Some((at, mask));
            return;
        }
        let rest = mask & (mask - 1);
        self.mesh_job = (rest != 0).then_some((at, rest));
        let around: mesh::Around = std::array::from_fn(|i| self.chunk(dim, near(i as i32).0, near(i as i32).1));
        if let Some(data) = mesh::build(&around, dim == NETHER) {
            self.files.put(format!("{TILES_AT}{}", mesh_file(dim, mx, mz)), data);
        }
    }

    /// Have the file of a tile written that changed in memory.
    fn write_tile(&mut self, k: TileKey) {
        self.unsaved.remove(&k);
        let Some((Some(tile), _)) = self.tiles.get(&k) else { return };
        self.files.put(format!("{TILES_AT}{}", tile_file(k)), tile.encode());
        let (dim, layer, zoom, x, z) = k;
        if zoom + 1 < ZOOMS {
            *self.zooms.entry((dim, layer, zoom + 1, div(x, 2), div(z, 2))).or_default() |= 1 << ((z & 1) * 2 + (x & 1));
        }
        self.dirty = true;
    }

    fn zoom_step(&mut self) -> bool {
        // Closer levels first, so each is put together once.
        let Some(k) = self.zooms.keys().min_by_key(|k| k.2).copied() else { return false };
        let quarters = self.zooms.remove(&k).unwrap_or(0);
        let (dim, layer, zoom, x, z) = k;
        let old = self.tile(k);
        let mut tile = old.as_deref().cloned().unwrap_or_default();
        for q in (0..4).filter(|q| quarters >> q & 1 == 1) {
            let (qx, qz) = (q & 1, q >> 1);
            if let Some(t) = self.tile((dim, layer, zoom - 1, x * 2 + qx, z * 2 + qz)) {
                tile.put_quarter(qx as usize, qz as usize, &t);
            }
        }
        if old.is_none_or(|o| *o != tile) {
            self.tiles.insert(k, (Some(Rc::new(tile)), self.clock));
            self.write_tile(k);
        }
        true
    }

    /// These files are new: browsers get to know.
    fn tell(&mut self, files: Vec<String>) {
        for file in files.iter().filter_map(|f| f.strip_prefix(TILES_AT)) {
            self.news_count += 1;
            self.news.push_back((self.news_count, file.into()));
            if self.news.len() > NEWS {
                self.news.pop_front();
            }
        }
    }

    /// A chunk, read again only when it changed or was forgotten.
    pub fn chunk(&mut self, dim: u8, x: i32, z: i32) -> Option<Rc<Chunk>> {
        let clock = self.clock;
        if let Some((c, used)) = self.chunks.get_mut(&(dim, x, z)) {
            *used = clock;
            return c.clone();
        }
        forget(&mut self.chunks, CHUNKS);
        let c = server::read_chunk(ChunkPos { dimension: DIMENSIONS[dim as usize].0, x, z }).map(|d| Rc::new(Chunk::new(d)));
        self.chunks.insert((dim, x, z), (c.clone(), clock));
        c
    }

    /// Whether a chunk can be had without reading it.
    fn has_chunk(&self, dim: u8, x: i32, z: i32) -> bool {
        self.chunks.contains_key(&(dim, x, z))
    }

    /// A flat tile, from its file.
    pub fn tile(&mut self, k: TileKey) -> Option<Rc<Tile>> {
        let clock = self.clock;
        if let Some((t, used)) = self.tiles.get_mut(&k) {
            *used = clock;
            return t.clone();
        }
        if self.tiles.len() >= TILES {
            // What goes from memory must be in its file.
            let old = oldest(&self.tiles, self.tiles.len());
            let (behind, there): (Vec<TileKey>, Vec<TileKey>) = old.into_iter().partition(|k| self.unsaved.contains_key(k));
            for k in there.iter().take(TILES / 8 + 1) {
                self.tiles.remove(k);
            }
            if let Some(k) = behind.first().filter(|_| self.tiles.len() >= TILES + TILES_BEHIND) {
                self.write_tile(*k);
                self.tiles.remove(k);
            }
        }
        let t = self.files.read(&format!("{TILES_AT}{}", tile_file(k))).and_then(|b| Tile::decode(&b)).map(Rc::new);
        self.tiles.insert(k, (t.clone(), clock));
        t
    }
}

/// The bit of a chunk in its tile's mask.
fn bit(x: i32, z: i32) -> u64 {
    1 << ((z & 7) * 8 + (x & 7))
}

/// How many chunks from the nearest player the middle of a place of so many chunks each way is;
/// far for all in a dimension without players, the middle of the world first.
fn away(players: &[(u8, i32, i32)], at: Place, size: i32) -> i32 {
    let half = size / 2;
    players.iter().filter(|p| p.0 == at.0).map(|p| (at.1 * size + half - p.1).abs().max((at.2 * size + half - p.2).abs())).min().unwrap_or(i32::MAX / 2 + at.1.abs().max(at.2.abs()))
}

/// Make room for one more: the eighth that was used longest ago goes.
fn forget<K: Copy + Eq + std::hash::Hash, V>(map: &mut HashMap<K, (V, u64)>, max: usize) {
    if map.len() >= max {
        for k in oldest(map, max / 8 + 1) {
            map.remove(&k);
        }
    }
}

/// The ones used longest ago.
fn oldest<K: Copy + Eq + std::hash::Hash, V>(map: &HashMap<K, (V, u64)>, count: usize) -> Vec<K> {
    let mut ages: Vec<(u64, K)> = map.iter().map(|(k, (_, t))| (*t, *k)).collect();
    ages.sort_unstable_by_key(|a| a.0);
    ages.into_iter().take(count).map(|a| a.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_names() {
        assert_eq!(tile_file((1, Layer::Surface, 2, -1, 3)), "the_nether/surface/2/-1_3.fmt");
        assert_eq!((bit(-1, -1), bit(8, 0)), (1 << 63, 1));
        assert_eq!((div(-1, 8), div(7, 8)), (-1, 0));
        let mut m: HashMap<i32, ((), u64)> = (0..16).map(|i| (i, ((), i as u64))).collect();
        forget(&mut m, 16);
        assert_eq!(m.len(), 13);
        assert!(!m.contains_key(&2) && m.contains_key(&3));
        // The tile a player stands in, and the one after the next.
        assert_eq!((away(&[(0, 100, -3)], (0, 12, -1), 8), away(&[(0, 100, -3)], (0, 14, -1), 8)), (1, 16));
        assert!(away(&[(1, 0, 0)], (0, 0, 0), 8) > 1 << 29);
    }
}
