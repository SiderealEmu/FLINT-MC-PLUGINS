//! Drawing the world into files, a little in every tick: which chunks wait, and the work.
//!
//! Work comes in tiles of 8 by 8 chunks. Chunks that changed wait `delay_seconds`, so that a
//! player who builds has their work drawn once and not block by block; a whole world is gone
//! through region by region, the land near players first. A tile job reads its chunks one
//! after the other, writes the flat tiles, then the 3D tiles, and stops whenever the
//! tick's time is up. Zoomed out tiles follow when their closer ones are done.

use crate::config::{self, Config, DIMENSIONS};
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
const TILES: usize = 48;
/// Files changed lately that browsers are told of.
const NEWS: usize = 2000;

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

/// (dimension, x, z) of a tile, a region or a chunk.
type Place = (u8, i32, i32);
type TileKey = (u8, Layer, u8, i32, i32);

struct Job {
    at: Place,
    chunks: Vec<(i32, i32)>,
    tiles: Vec<(Layer, Tile, bool)>,
    meshes: Vec<(i32, i32)>,
    flat_done: bool,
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
}

const STATE: &str = "/state.json";

pub struct Renderer {
    dims: Vec<u8>,
    caves: bool,
    three_d: bool,
    budget: Duration,
    /// Time drawn over the budget, taken off the next ticks'.
    owed: Duration,
    delay: u64,
    seen: HashMap<u8, u64>,
    /// Changed chunks by tile: a bit for each, and the tick from which to draw them.
    changed: BTreeMap<Place, (u64, u64)>,
    /// A whole world's chunks, by tile, and the regions still to look into.
    whole: BTreeMap<Place, u64>,
    regions: VecDeque<Place>,
    /// Zoomed out tiles to put together again: which quarters.
    zooms: BTreeMap<TileKey, u8>,
    begun: Vec<u8>,
    job: Option<Job>,
    chunks: HashMap<Place, (Option<Rc<Chunk>>, u64)>,
    tiles: HashMap<TileKey, (Option<Rc<Tile>>, u64)>,
    clock: u64,
    news: VecDeque<(u64, String)>,
    pub news_count: u64,
    /// Chunks drawn since the plugin started.
    pub drawn: u64,
    dirty: bool,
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

fn write(file: &str, data: &[u8]) {
    let path = format!("/web/tiles/{file}");
    let done = std::fs::write(&path, data).or_else(|_| {
        // The folder is not there yet.
        std::fs::create_dir_all(path.rsplit_once('/').map_or("/", |p| p.0))?;
        std::fs::write(&path, data)
    });
    if let Err(e) = done {
        flint_plugin::warn!("cannot write {path}: {e}");
    }
}

impl Renderer {
    pub fn new(c: &Config) -> Renderer {
        let dims: Vec<u8> = c.render.worlds.iter().filter_map(|w| config::dim_named(w)).map(|d| d as u8).collect();
        let mut r = Renderer {
            caves: c.render.caves,
            three_d: c.render.three_d,
            budget: Duration::from_millis(c.render.budget_ms.min(45) as u64),
            owed: Duration::ZERO,
            delay: c.render.delay_seconds as u64 * 20,
            seen: HashMap::new(),
            changed: BTreeMap::new(),
            whole: BTreeMap::new(),
            regions: VecDeque::new(),
            zooms: BTreeMap::new(),
            begun: Vec::new(),
            job: None,
            chunks: HashMap::new(),
            tiles: HashMap::new(),
            clock: 0,
            news: VecDeque::new(),
            news_count: 0,
            drawn: 0,
            dirty: false,
            dims,
        };
        if let Some(s) = std::fs::read(STATE).ok().and_then(|b| serde_json::from_slice::<Saved>(&b).ok()) {
            r.whole = s.tiles.into_iter().filter(|t| r.dims.contains(&t.0.0)).collect();
            r.regions = s.regions.into_iter().filter(|t| r.dims.contains(&t.0)).collect();
            r.zooms = s.zooms.into_iter().collect();
            r.begun = s.begun;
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

    /// (tiles with changes, chunks of whole worlds known of, regions not looked into yet).
    pub fn waiting(&self) -> (usize, u32, usize) {
        (self.changed.len(), self.whole.values().map(|m| m.count_ones()).sum(), self.regions.len())
    }

    pub fn draws(&self, d: Dimension) -> bool {
        self.dims.contains(&(d as u8))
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
        self.dirty = false;
        let mut tiles: BTreeMap<Place, u64> = self.whole.clone();
        self.changed.iter().for_each(|(k, (m, _))| *tiles.entry(*k).or_default() |= m);
        if let Some(j) = &self.job {
            // Its 3D tiles may be missing: draw it all again.
            *tiles.entry(j.at).or_default() |= j.chunks.iter().chain(&j.meshes.iter().map(|(x, z)| (x * 2, z * 2)).collect::<Vec<_>>()).fold(0, |m, (x, z)| m | bit(*x, *z));
        }
        let s = Saved {
            tiles: tiles.into_iter().collect(),
            regions: self.regions.iter().copied().collect(),
            zooms: self.zooms.iter().map(|(k, m)| (*k, *m)).collect(),
            begun: self.begun.clone(),
        };
        if let Err(e) = std::fs::write(STATE, serde_json::to_vec(&s).unwrap_or_default()) {
            flint_plugin::warn!("cannot write state.json: {e}");
        }
    }

    /// Ask the server what changed: the chunks (dimension, x, z).
    pub fn look_for_changes(&mut self) -> Vec<(u8, i32, i32)> {
        let mut all = Vec::new();
        for d in self.dims.clone() {
            let news = server::changed_chunks(DIMENSIONS[d as usize].0, self.seen.get(&d).copied().unwrap_or(0));
            self.seen.insert(d, news.upto);
            for c in news.chunks {
                self.chunks.remove(&(d, c.x, c.z));
                let due = self.clock + self.delay;
                self.changed.entry((d, div(c.x, 8), div(c.z, 8))).or_insert((0, due)).0 |= bit(c.x, c.z);
                self.dirty = true;
                all.push((d, c.x, c.z));
            }
        }
        all
    }

    /// Draw for the time a tick gives. `players`: where players are, for what comes first.
    pub fn work(&mut self, players: &[(u8, i32, i32)]) {
        self.clock += 1;
        if self.budget.is_zero() {
            return;
        }
        if self.owed >= self.budget {
            self.owed -= self.budget;
            return;
        }
        let time = self.budget - self.owed;
        let from = Instant::now();
        while from.elapsed() < time {
            if !self.step(players) {
                break;
            }
        }
        self.owed = from.elapsed().saturating_sub(time);
    }

    /// One piece of work; false when nothing waits.
    fn step(&mut self, players: &[(u8, i32, i32)]) -> bool {
        if let Some(mut job) = self.job.take() {
            if !self.job_step(&mut job) {
                self.job = Some(job);
            }
            return true;
        }
        let due = self.changed.iter().filter(|(_, (_, due))| *due <= self.clock).min_by_key(|(_, (_, due))| *due).map(|(k, _)| *k);
        if let Some(at) = due {
            let (mask, _) = self.changed.remove(&at).unwrap_or_default();
            // What a whole world still wants of the same tile is done on the way.
            let more = self.whole.remove(&at).unwrap_or(0);
            self.begin(at, mask | more, mask);
            return true;
        }
        let idle = self.whole.is_empty() && self.regions.is_empty();
        if !self.zooms.is_empty() && (idle || self.zooms.len() > 40) {
            return self.zoom_step();
        }
        let near = |at: &Place, size: i32| {
            let half = size / 2;
            players.iter().filter(|p| p.0 == at.0).map(|p| (at.1 * size + half - p.1).abs().max((at.2 * size + half - p.2).abs())).min().unwrap_or(i32::MAX / 2 + at.1.abs().max(at.2.abs()))
        };
        if self.whole.len() < 16
            && let Some(i) = (0..self.regions.len()).min_by_key(|i| near(&self.regions[*i], 512))
        {
            let Some((d, rx, rz)) = self.regions.remove(i) else { return false };
            for c in server::saved_chunks(DIMENSIONS[d as usize].0, rx, rz) {
                *self.whole.entry((d, div(c.x, 8), div(c.z, 8))).or_default() |= bit(c.x, c.z);
            }
            return true;
        }
        let Some(at) = self.whole.keys().min_by_key(|k| near(k, 128)).copied() else { return false };
        let mask = self.whole.remove(&at).unwrap_or(0);
        self.begin(at, mask, 0);
        true
    }

    fn begin(&mut self, at: Place, mask: u64, changed: u64) {
        let (dim, tx, tz) = at;
        let chunks: Vec<(i32, i32)> = (0..64).filter(|i| mask >> i & 1 == 1).map(|i| (tx * 8 + i % 8, tz * 8 + i / 8)).collect();
        let tiles = self.layers(dim).into_iter().map(|l| (l, self.tile((dim, l, 0, tx, tz)).map_or_else(Tile::default, |t| (*t).clone()), false)).collect();
        let mut meshes: Vec<(i32, i32)> = Vec::new();
        if self.three_d {
            meshes = chunks.iter().map(|(x, z)| (div(*x, 2), div(*z, 2))).collect();
            // A change on a chunk's edge opens or shuts its neighbour's side.
            for i in (0..64).filter(|i| changed >> i & 1 == 1) {
                let (x, z) = (tx * 8 + i % 8, tz * 8 + i / 8);
                for (mx, mz) in [(div(x - 1, 2), div(z, 2)), (div(x + 1, 2), div(z, 2)), (div(x, 2), div(z - 1, 2)), (div(x, 2), div(z + 1, 2))] {
                    if std::fs::exists(format!("/web/tiles/{}", mesh_file(dim, mx, mz))).unwrap_or(false) {
                        meshes.push((mx, mz));
                    }
                }
            }
            // Row by row, taken from the end: neighbours come after each other.
            meshes.sort_unstable_by_key(|(x, z)| (-z, -x));
            meshes.dedup();
        }
        self.job = Some(Job { at, chunks, tiles, meshes, flat_done: false });
    }

    /// True when the job is done.
    fn job_step(&mut self, job: &mut Job) -> bool {
        let (dim, tx, tz) = job.at;
        if let Some((x, z)) = job.chunks.pop() {
            if let Some(c) = self.chunk(dim, x, z) {
                for (layer, tile, changed) in &mut job.tiles {
                    let cut = match layer {
                        Layer::Caves => Cut::Caves,
                        Layer::Surface if dim == Dimension::Nether as u8 => Cut::UnderRoof,
                        Layer::Surface => Cut::Top,
                    };
                    *changed |= tile.put((x & 7) as usize, (z & 7) as usize, &c, &c.columns(cut));
                }
                self.drawn += 1;
            }
            return false;
        }
        if !job.flat_done {
            job.flat_done = true;
            for (layer, tile, changed) in std::mem::take(&mut job.tiles) {
                if changed {
                    self.write_tile((dim, layer, 0, tx, tz), tile);
                }
            }
            return job.meshes.is_empty();
        }
        if let Some((mx, mz)) = job.meshes.last().copied() {
            let near = |i: i32| (mx * 2 - 1 + i % 4, mz * 2 - 1 + i / 4);
            // One chunk at a time, so that a tick's time is kept to.
            if let Some((x, z)) = (0..16).map(near).find(|(x, z)| !self.has_chunk(dim, *x, *z)) {
                self.chunk(dim, x, z);
                return false;
            }
            job.meshes.pop();
            let around: mesh::Around = std::array::from_fn(|i| self.chunk(dim, near(i as i32).0, near(i as i32).1));
            let t0=Instant::now(); let built = mesh::build(&around, dim == Dimension::Nether as u8); flint_plugin::info!("T mesh {} x", t0.elapsed().as_micros()); if let Some(data) = built {
                let file = mesh_file(dim, mx, mz);
                // Often what changed cannot be seen.
                if std::fs::read(format!("/web/tiles/{file}")).ok().as_deref() != Some(&data[..]) {
                    write(&file, &data);
                    self.tell(file);
                }
            }
        }
        job.meshes.is_empty()
    }

    fn write_tile(&mut self, k: TileKey, tile: Tile) {
        let file = tile_file(k);
        write(&file, &tile.encode());
        self.tell(file);
        self.tiles.insert(k, (Some(Rc::new(tile)), self.clock));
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
            self.write_tile(k, tile);
        }
        true
    }

    fn tell(&mut self, file: String) {
        self.news_count += 1;
        self.news.push_back((self.news_count, file));
        if self.news.len() > NEWS {
            self.news.pop_front();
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
    pub fn has_chunk(&self, dim: u8, x: i32, z: i32) -> bool {
        self.chunks.contains_key(&(dim, x, z))
    }

    /// A flat tile, from its file.
    pub fn tile(&mut self, k: TileKey) -> Option<Rc<Tile>> {
        let clock = self.clock;
        if let Some((t, used)) = self.tiles.get_mut(&k) {
            *used = clock;
            return t.clone();
        }
        forget(&mut self.tiles, TILES);
        let t = std::fs::read(format!("/web/tiles/{}", tile_file(k))).ok().and_then(|b| Tile::decode(&b)).map(Rc::new);
        self.tiles.insert(k, (t.clone(), clock));
        t
    }
}

/// The bit of a chunk in its tile's mask.
fn bit(x: i32, z: i32) -> u64 {
    1 << ((z & 7) * 8 + (x & 7))
}

/// Make room for one more: the eighth that was used longest ago goes.
fn forget<K: Copy + Eq + std::hash::Hash, V>(map: &mut HashMap<K, (V, u64)>, max: usize) {
    if map.len() < max {
        return;
    }
    let mut ages: Vec<(u64, K)> = map.iter().map(|(k, (_, t))| (*t, *k)).collect();
    ages.sort_unstable_by_key(|a| a.0);
    for (_, k) in ages.into_iter().take(max / 8 + 1) {
        map.remove(&k);
    }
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
    }
}
