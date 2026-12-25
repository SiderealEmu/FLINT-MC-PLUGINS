//! Drawing the world into files, a little in every tick: which chunks wait, and the work.
//!
//! Land nobody has seen on the map yet is drawn at once, the chunks nearest to players first:
//! each goes into the flat tile in memory, which is what minimaps show. All else waits for
//! that. Chunks that changed wait `delay_seconds`, so that a player who builds has their work
//! drawn once and not block by block. A whole world is gone through region by region, the land
//! near players first. Everything is done in small steps, and stops whenever the tick's time is
//! up. The files follow in jobs on another core (`files`), which make the zoomed out tiles and
//! the 3D ones too (`far`). What has to come from the disk is read by a job as well (`fetch`):
//! a chunk is drawn once all it takes is there.

use crate::config::{self, Config, DIMENSIONS};
use crate::far::{self, Far};
use crate::fetch::{self, Fetch, Thing};
use crate::files::{Files, Over};
use crate::scan::{Chunk, Cut};
use crate::tile::Tile;
use flint_plugin::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Zoom levels: a tile of level n covers 128 * 2^n blocks.
pub const ZOOMS: u8 = 6;
/// Chunks kept to look at again (minimaps of caves need them): some 200 KB each.
const CHUNKS: usize = 80;
/// Flat tiles kept: 130 KB each.
const TILES: usize = 110;
/// So many tiles more may stay in memory while their files are behind: those are made one by
/// one, in the time there is for drawing.
const TILES_BEHIND: usize = 16;
/// Regions whose chunks are asked for at a time.
const REGIONS_AT_ONCE: usize = 4;
/// So many tiles may wait for more of their chunks at a time.
const UNSAVED: usize = 40;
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
/// So many zoomed out tiles and 3D tiles for one job, so that the other cores have time left.
const ZOOMS_AT_ONCE: usize = 48;
const MESHES_AT_ONCE: u32 = 8;
/// What a job failed to make waits so long, in ticks.
const AGAIN: u64 = 1200;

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
pub const NETHER: u8 = 1;
/// (dimension, x, z) of a tile, a region or a chunk.
pub type Place = (u8, i32, i32);
pub type TileKey = (u8, Layer, u8, i32, i32);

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
    /// The same for those to make again if they are there.
    #[serde(default)]
    beside: Vec<(Place, u16)>,
}

/// 3D tiles to make, one bit for each of the 4 by 4 in a flat tile.
#[derive(Clone, Copy, Default)]
struct Meshes {
    sure: u16,
    /// Those beside land that changed, if they are there: the job looks.
    beside: u16,
    /// The tick from which to make them.
    from: u64,
}

impl Meshes {
    fn add(&mut self, sure: u16, beside: u16) {
        self.sure |= sure;
        self.beside = (self.beside | beside) & !self.sure;
    }
}

pub const STATE: &str = "/state.json";
/// Where the tiles are.
pub const TILES_AT: &str = "/web/tiles/";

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
    /// 3D tiles to make, by flat tile.
    meshes: BTreeMap<Place, Meshes>,
    /// Chunks drawn into flat tiles since it was last asked.
    painted: Vec<Place>,
    /// A whole world's chunks, by tile, and the regions still to look into.
    whole: BTreeMap<Place, u64>,
    regions: VecDeque<Place>,
    /// Zoomed out tiles to put together again: which quarters.
    zooms: BTreeMap<TileKey, u8>,
    begun: Vec<u8>,
    /// The tick from which the zoomed out tiles are next put together.
    zoom_at: u64,
    chunks: HashMap<Place, (Option<Rc<Chunk>>, u64)>,
    tiles: HashMap<TileKey, (Option<Rc<Tile>>, u64)>,
    /// Which chunks of the closest flat tiles were ever drawn, one bit each, for all looked at so
    /// far: no need to read a tile again to know.
    there: HashMap<Place, u64>,
    /// The flat and zoomed out tiles that have a file.
    filed: HashSet<TileKey>,
    clock: u64,
    news: VecDeque<(u64, String)>,
    pub news_count: u64,
    /// Chunks drawn since the plugin started.
    pub drawn: u64,
    dirty: bool,
    files: Files,
    fetch: Fetch,
}

pub fn div(v: i32, by: i32) -> i32 {
    v.div_euclid(by)
}

pub fn tile_file(k: TileKey) -> String {
    format!("{}/{}/{}/{}_{}.fmt", DIMENSIONS[k.0 as usize].1, k.1.name(), k.2, k.3, k.4)
}

/// The tile of a file in a folder of tiles.
fn tile_named(dim: u8, layer: Layer, zoom: u8, name: &str) -> Option<TileKey> {
    let (x, z) = name.strip_suffix(".fmt")?.split_once('_')?;
    Some((dim, layer, zoom, x.parse().ok()?, z.parse().ok()?))
}

/// The tile a file below `TILES_AT` is, unless it is a 3D one.
fn tile_of(file: &str) -> Option<TileKey> {
    let mut parts = file.split('/');
    let dim = parts.next()?;
    let dim = DIMENSIONS.iter().position(|d| d.1 == dim)? as u8;
    let layer = parts.next()?;
    let layer = [Layer::Surface, Layer::Caves].into_iter().find(|l| l.name() == layer)?;
    tile_named(dim, layer, parts.next()?.parse().ok()?, parts.next()?)
}

/// The tiles of a dimension that have a file.
fn tiles_there(root: &str, dim: u8) -> impl Iterator<Item = TileKey> {
    let folders = [Layer::Surface, Layer::Caves].into_iter().flat_map(|l| (0..ZOOMS).map(move |z| (l, z)));
    folders.flat_map(move |(layer, zoom)| {
        let files = std::fs::read_dir(format!("{root}{}/{}/{zoom}", DIMENSIONS[dim as usize].1, layer.name()));
        files.into_iter().flatten().flatten().filter_map(move |f| tile_named(dim, layer, zoom, f.file_name().to_str()?))
    })
}

pub fn mesh_file(dim: u8, x: i32, z: i32) -> String {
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
            painted: Vec::new(),
            whole: BTreeMap::new(),
            regions: VecDeque::new(),
            zooms: BTreeMap::new(),
            begun: Vec::new(),
            zoom_at: ZOOM_EVERY,
            chunks: HashMap::new(),
            tiles: HashMap::new(),
            there: HashMap::new(),
            filed: dims.iter().flat_map(|d| tiles_there(TILES_AT, *d)).collect(),
            clock: 0,
            news: VecDeque::new(),
            news_count: 0,
            drawn: 0,
            dirty: false,
            files: Files::default(),
            fetch: Fetch::default(),
            dims,
        };
        if let Some(s) = std::fs::read(STATE).ok().and_then(|b| serde_json::from_slice::<Saved>(&b).ok()) {
            r.whole = s.tiles.into_iter().filter(|t| r.dims.contains(&t.0.0)).collect();
            r.regions = s.regions.into_iter().filter(|t| r.dims.contains(&t.0)).collect();
            r.zooms = s.zooms.into_iter().collect();
            r.begun = s.begun;
            let mine = |t: &(Place, u16)| r.three_d && r.dims.contains(&t.0.0);
            s.meshes.into_iter().filter(mine).for_each(|(k, m)| r.meshes.entry(k).or_default().add(m, 0));
            s.beside.into_iter().filter(mine).for_each(|(k, m)| r.meshes.entry(k).or_default().add(0, m));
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
        let meshes = self.meshes.values().map(|m| m.sure).chain(self.files.making().into_iter().flat_map(|f| &f.meshes).map(|m| m.1)).map(u16::count_ones).sum();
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
            tiles.extend(self.unsaved.keys().map(|(dim, _, _, x, z)| ((*dim, *x, *z), u64::MAX)));
        }
        self.dirty = false;
        self.changed.iter().for_each(|(k, w)| *tiles.entry(*k).or_default() |= w.now | w.later);
        let mut meshes = self.meshes.clone();
        // What the job under way makes, it may not get to.
        if let Some(f) = self.files.making() {
            f.meshes.iter().for_each(|(k, m)| meshes.entry(*k).or_default().add(*m, 0));
            f.beside.iter().for_each(|(k, m)| meshes.entry(*k).or_default().add(0, *m));
        }
        for (k, m) in self.files.making().into_iter().flat_map(|f| &f.zooms) {
            // Those farther out too: they follow only from a tile that changes, and it may be there already.
            let mut next = Some((*k, *m));
            while let Some((k, m)) = next {
                *zooms.entry(k).or_default() |= m;
                next = far::parent(k);
            }
        }
        let s = Saved {
            tiles: tiles.into_iter().collect(),
            regions: self.regions.iter().copied().collect(),
            zooms: zooms.into_iter().collect(),
            begun: self.begun.clone(),
            meshes: meshes.iter().filter(|(_, m)| m.sure != 0).map(|(k, m)| (*k, m.sure)).collect(),
            beside: meshes.iter().filter(|(_, m)| m.beside != 0).map(|(k, m)| (*k, m.beside)).collect(),
        };
        self.files.put(STATE.into(), serde_json::to_vec(&s).unwrap_or_default());
        if always {
            self.files.finish();
        }
    }

    /// Have what is missing by now read.
    pub fn fetch(&mut self) {
        self.fetch.send(self.clock);
    }

    pub fn in_memory(&self, k: TileKey) -> Option<Rc<Tile>> {
        self.tiles.get(&k)?.0.clone()
    }

    /// Whether a tile is on its way from the disk.
    pub fn coming(&self, k: TileKey) -> bool {
        self.fetch.coming(Thing::Tile(k))
    }

    /// A job is over: the one that reads, or the one that writes files.
    pub fn job_over(&mut self, job: u32, end: Result<Vec<u8>, String>) {
        if self.fetch.done(job, &end, self.clock) {
            for at in self.regions.iter().copied().collect::<Vec<_>>() {
                let Some(found) = self.fetch.take(Thing::Region(at)) else { continue };
                self.regions.retain(|r| *r != at);
                for (x, z) in fetch::region(&found.unwrap_or_default()) {
                    *self.whole.entry((at.0, div(x, 8), div(z, 8))).or_default() |= bit(x, z);
                }
            }
            return;
        }
        let over = self.files.done(job, end);
        self.over(over);
    }

    fn over(&mut self, over: Option<Over>) {
        let Some(Over { new, undone }) = over else { return };
        // Zoomed out tiles in memory are as the files were.
        self.tiles.retain(|k, _| k.2 == 0 || !new.contains(&format!("{TILES_AT}{}", tile_file(*k))));
        for k in new.iter().filter_map(|f| tile_of(f.strip_prefix(TILES_AT)?)) {
            self.filed.insert(k);
            self.fetch.changed(Thing::Tile(k));
        }
        self.tell(new);
        self.dirty = true;
        if !undone.is_empty() {
            self.zoom_at = self.clock + AGAIN;
            undone.zooms.into_iter().for_each(|(k, m)| *self.zooms.entry(k).or_default() |= m);
            let again = Meshes { from: self.clock + AGAIN, ..Meshes::default() };
            undone.meshes.into_iter().for_each(|(k, m)| self.meshes.entry(k).or_insert(again).add(m, 0));
            undone.beside.into_iter().for_each(|(k, m)| self.meshes.entry(k).or_insert(again).add(0, m));
        }
    }

    /// Send off the files that wait, and with them what else is to be made.
    fn send(&mut self, players: &[(u8, i32, i32)]) {
        let batch = self.files.next();
        let mut far = Far::default();
        if !self.budget.is_zero() {
            far.zooms = self.zooms_due();
            (far.meshes, far.beside) = self.meshes_due(players);
        }
        let over = self.files.send(batch, far);
        self.over(over);
    }

    /// The zoomed out tiles for the next job: those whose closer ones are in their files by then.
    fn zooms_due(&mut self) -> Vec<(TileKey, u8)> {
        if self.clock < self.zoom_at || !self.whole.is_empty() && self.zooms.len() <= 40 {
            return Vec::new();
        }
        let waits = |k: TileKey| self.files.waits(&format!("{TILES_AT}{}", tile_file(k)));
        let ready = |(dim, layer, zoom, x, z): TileKey| zoom > 1 || (0..4).all(|q| !waits((dim, layer, 0, x * 2 + (q & 1), z * 2 + (q >> 1))));
        let mut due: Vec<(TileKey, u8)> = self.zooms.iter().filter(|(k, _)| ready(**k)).map(|(k, q)| (*k, *q)).collect();
        // Closer levels first, so each is put together once.
        due.sort_by_key(|(k, _)| k.2);
        due.truncate(ZOOMS_AT_ONCE);
        for (k, _) in &due {
            self.zooms.remove(k);
        }
        if self.zooms.is_empty() {
            self.zoom_at = self.clock + ZOOM_EVERY;
        }
        due
    }

    /// The 3D tiles for the next job, the nearest first: those to make, and those to make if they
    /// are there.
    fn meshes_due(&mut self, players: &[(u8, i32, i32)]) -> (Vec<(Place, u16)>, Vec<(Place, u16)>) {
        let mut near: Vec<(i32, Place)> = self.meshes.iter().filter(|(_, m)| m.from <= self.clock).map(|(at, _)| (away(players, *at, 8), *at)).collect();
        near.sort_unstable();
        let (mut due, mut beside, mut left) = (Vec::new(), Vec::new(), MESHES_AT_ONCE);
        for (_, at) in near {
            let Some(m) = self.meshes.get_mut(&at) else { continue };
            let (mut now, mut mask) = (0, m.sure | m.beside);
            while left > 0 && mask != 0 {
                now |= mask & mask.wrapping_neg();
                mask &= mask - 1;
                left -= 1;
            }
            for (to, of) in [(&mut due, &mut m.sure), (&mut beside, &mut m.beside)] {
                if *of & now != 0 {
                    to.push((at, *of & now));
                }
                *of &= mask;
            }
            if mask == 0 {
                self.meshes.remove(&at);
            }
            if left == 0 {
                break;
            }
        }
        (due, beside)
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
                self.fetch.changed(Thing::Chunk((d, c.x, c.z)));
                let at = (d, div(c.x, 8), div(c.z, 8));
                // Land that is on no map yet does not wait. (Nor does what there is no time to
                // look up.)
                let late = !self.there.contains_key(&at) && from.elapsed() >= LOOK;
                let new = late || self.there(at).is_none_or(|m| m & bit(c.x, c.z) == 0);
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

    /// The chunks of a tile that were ever drawn; None while that is not known.
    fn there(&mut self, at: Place) -> Option<u64> {
        if let Some(m) = self.there.get(&at) {
            return Some(*m);
        }
        let k = (at.0, Layer::Surface, 0, at.1, at.2);
        let tile = self.tile(k);
        if self.coming(k) {
            return None;
        }
        let mask = tile.map_or(0, |t| (0..64).filter(|i| t.has(i % 8, i / 8)).fold(0, |m, i| m | 1 << i));
        self.there.insert(at, mask);
        Some(mask)
    }

    /// Draw for the time a tick gives. `players`: the chunks where players are, for what comes
    /// first.
    pub fn work(&mut self, players: &[(u8, i32, i32)]) {
        self.clock += 1;
        if self.files.due() {
            self.send(players);
        }
        if self.budget.is_zero() {
            return;
        }
        for w in self.changed.values_mut().filter(|w| w.later != 0 && w.due <= self.clock) {
            w.now |= std::mem::take(&mut w.later);
        }
        // Land of a whole world that a player is at does not wait for its turn.
        for at in self.regions.iter().filter(|r| away(players, **r, 32) <= NEAR) {
            self.fetch.ask(Thing::Region(*at));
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

    /// The chunk to draw next, of those that do not wait for the disk: how far from a player it is, its tile, x and z.
    fn nearest(&self, players: &[(u8, i32, i32)]) -> Option<(i32, Place, i32, i32)> {
        let wait = self.fetch.waiting();
        let now = |at: &Place, w: &Waiting| w.now & !wait.get(at).unwrap_or(&0);
        let (_, at, now) = self.changed.iter().map(|(at, w)| (at, now(at, w))).filter(|(_, now)| *now != 0).map(|(at, now)| (away(players, *at, 8), *at, now)).min()?;
        (0..64).filter(|i| now >> i & 1 == 1).map(|i| (at.1 * 8 + i % 8, at.2 * 8 + i / 8)).map(|(x, z)| (away(players, (at.0, x, z), 1), at, x, z)).min()
    }

    /// One piece of work; false when nothing waits.
    fn step(&mut self, players: &[(u8, i32, i32)]) -> bool {
        let oldest = self.unsaved.iter().min_by_key(|(_, since)| **since).map(|(k, since)| (*k, self.clock - since));
        if let Some((k, _)) = oldest.filter(|o| o.1 >= GATHER_MOST || self.unsaved.len() > UNSAVED) {
            self.write_tile(k);
            return true;
        }
        if let Some((_, at, x, z)) = self.nearest(players)
            && (!self.fetch.enough() || self.at_hand((at.0, x, z)))
        {
            if !self.ready(at, x, z) {
                return true;
            }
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
        if self.whole.len() < 16 && self.regions.iter().filter(|r| self.fetch.coming(Thing::Region(**r))).count() < REGIONS_AT_ONCE {
            let next = self.regions.iter().filter(|r| !self.fetch.coming(Thing::Region(**r))).min_by_key(|r| away(players, **r, 32));
            if let Some(at) = next {
                self.fetch.ask(Thing::Region(*at));
                return true;
            }
        }
        if self.fetch.enough() {
            return false;
        }
        let Some(at) = self.whole.keys().min_by_key(|k| away(players, **k, 8)).copied() else { return false };
        self.changed.entry(at).or_default().now |= self.whole.remove(&at).unwrap_or(0);
        true
    }

    /// Whether a chunk can be had without the disk.
    fn at_hand(&self, at: Place) -> bool {
        self.chunks.contains_key(&at) || self.fetch.is_here(Thing::Chunk(at)) || is_loaded(at)
    }

    /// Whether all is there that drawing a chunk takes. What is not is asked for.
    fn ready(&mut self, tile: Place, x: i32, z: i32) -> bool {
        self.chunk(tile.0, x, z);
        let mut waits = self.fetch.coming(Thing::Chunk((tile.0, x, z))) && !self.chunks.contains_key(&(tile.0, x, z));
        for layer in self.layers(tile.0) {
            let k = (tile.0, layer, 0, tile.1, tile.2);
            self.tile(k);
            waits |= self.coming(k);
        }
        !waits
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
            self.want_mesh(dim, mx, mz, true);
            // A change on a chunk's edge opens or shuts its neighbour's side.
            for (nx, nz) in [(div(x - 1, 2), mz), (div(x + 1, 2), mz), (mx, div(z - 1, 2)), (mx, div(z + 1, 2))] {
                if (nx, nz) != (mx, mz) && self.may_have_mesh(dim, nx, nz) {
                    self.want_mesh(dim, nx, nz, false);
                }
            }
        }
        self.drawn += 1;
        self.dirty = true;
    }

    /// Whether there can be a 3D tile: not where no chunk of it was ever drawn.
    fn may_have_mesh(&self, dim: u8, mx: i32, mz: i32) -> bool {
        let chunks = (0..4).fold(0, |m, i| m | bit(mx * 2 + i % 2, mz * 2 + i / 2));
        self.there.get(&mesh_bit(dim, mx, mz).0).is_none_or(|there| there & chunks != 0)
    }

    /// Have a 3D tile made; if not `sure`, only when it is there already.
    fn want_mesh(&mut self, dim: u8, mx: i32, mz: i32, sure: bool) {
        // Its neighbours are often on their way too.
        let (at, bit) = mesh_bit(dim, mx, mz);
        let from = self.clock + GATHER;
        self.meshes.entry(at).or_insert(Meshes { from, ..Meshes::default() }).add(if sure { bit } else { 0 }, bit);
    }

    /// The chunks drawn into flat tiles since the last call.
    pub fn painted(&mut self) -> Vec<Place> {
        std::mem::take(&mut self.painted)
    }

    /// Have the file of a tile written that changed in memory.
    fn write_tile(&mut self, k: TileKey) {
        self.unsaved.remove(&k);
        let Some((Some(tile), _)) = self.tiles.get(&k) else { return };
        self.files.put(format!("{TILES_AT}{}", tile_file(k)), tile.encode());
        if let Some((k, quarter)) = far::parent(k) {
            *self.zooms.entry(k).or_default() |= quarter;
        }
        self.dirty = true;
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

    /// A chunk, read again only when it changed or was forgotten. One that is not in the server's
    /// memory comes some ticks later.
    pub fn chunk(&mut self, dim: u8, x: i32, z: i32) -> Option<Rc<Chunk>> {
        let clock = self.clock;
        if let Some((c, used)) = self.chunks.get_mut(&(dim, x, z)) {
            *used = clock;
            return c.clone();
        }
        let what = Thing::Chunk((dim, x, z));
        let c = if let Some(found) = self.fetch.take(what) {
            found.and_then(|f| fetch::chunk(&f))
        } else if is_loaded((dim, x, z)) {
            server::read_chunk(ChunkPos { dimension: DIMENSIONS[dim as usize].0, x, z })
        } else {
            self.fetch.ask(what);
            return None;
        };
        let c = c.map(|d| Rc::new(Chunk::new(d)));
        forget(&mut self.chunks, CHUNKS);
        self.chunks.insert((dim, x, z), (c.clone(), clock));
        c
    }

    /// A flat tile, from its file. One that is only on the disk comes some ticks later (`coming`).
    pub fn tile(&mut self, k: TileKey) -> Option<Rc<Tile>> {
        let clock = self.clock;
        if let Some((t, used)) = self.tiles.get_mut(&k) {
            *used = clock;
            return t.clone();
        }
        let t = if let Some(file) = self.files.on_the_way(&format!("{TILES_AT}{}", tile_file(k))) {
            Tile::decode(file)
        } else if !self.filed.contains(&k) {
            None
        } else if let Some(found) = self.fetch.take(Thing::Tile(k)) {
            found.and_then(|f| Tile::decode(&f))
        } else {
            self.fetch.ask(Thing::Tile(k));
            return None;
        };
        let t = t.map(Rc::new);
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
        self.tiles.insert(k, (t.clone(), clock));
        t
    }
}

/// Whether the server has a chunk in memory.
fn is_loaded((dim, x, z): Place) -> bool {
    server::is_loaded(DIMENSIONS[dim as usize].0.block(x * 16, 64, z * 16))
}

/// The bit of a chunk in its tile's mask.
pub fn bit(x: i32, z: i32) -> u64 {
    1 << ((z & 7) * 8 + (x & 7))
}

/// The flat tile a 3D tile is in, and its bit there.
fn mesh_bit(dim: u8, mx: i32, mz: i32) -> (Place, u16) {
    ((dim, div(mx, 4), div(mz, 4)), 1 << ((mz & 3) * 4 + (mx & 3)))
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
    fn the_tiles_there_are_found() {
        let dir = std::env::temp_dir().join(format!("maps-there-{}", std::process::id()));
        let root = format!("{}/", dir.to_str().unwrap());
        let mut all = vec![(0, Layer::Surface, 0, -1, 3), (0, Layer::Surface, 5, 0, 0), (0, Layer::Caves, 0, 2, 2)];
        for file in all.iter().map(|k| tile_file(*k)).chain([tile_file((1, Layer::Surface, 0, 0, 0)), mesh_file(0, 0, 0), "overworld/surface/0/1_1.fmt.part".into()]) {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, []).unwrap();
        }
        let mut found: Vec<TileKey> = tiles_there(&root, 0).collect();
        all.sort();
        found.sort();
        assert_eq!(found, all);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_3d_tile_to_make_is_not_only_one_beside() {
        let mut m = Meshes::default();
        m.add(0, 6);
        m.add(2, 0);
        m.add(0, 2);
        assert_eq!((m.sure, m.beside), (2, 4));
    }

    #[test]
    fn places_and_names() {
        assert_eq!(tile_file((1, Layer::Surface, 2, -1, 3)), "the_nether/surface/2/-1_3.fmt");
        assert_eq!((bit(-1, -1), bit(8, 0)), (1 << 63, 1));
        for k in [(1, Layer::Surface, 2, -1, 3), (0, Layer::Caves, 0, 12, -40)] {
            assert_eq!(tile_of(&tile_file(k)), Some(k));
        }
        assert_eq!((tile_of(&mesh_file(0, 1, 2)), tile_of("overworld/surface/0/1_2.fmt.part")), (None, None));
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
