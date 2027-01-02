//! The files of the map, written on another core. A disk that is busy keeps whoever writes waiting,
//! at times for a fifth of a second and more, and the whole game would wait along. The game's thread
//! only keeps the chunks drawn lately, each as its `Part` of a tile. The job puts them into the
//! tile's file, however many tiles many players far apart are at, and makes what comes of the tiles
//! (`far`).

use crate::far::{self, Far, Made};
use crate::render::{STATE, TILES_AT, TileKey, tile_file};
use crate::tile::{Part, Tile};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The job that writes files.
pub const JOB: &str = "write";
/// The job that clears away the maps of a world that is gone.
pub const CLEAR: &str = "clear";
/// Where those lie until then.
const OLD: &str = "/old";
/// The parts that were not in their files yet when the plugin ended.
const LEFT: &str = "/waiting.bin";
/// So many tiles for one job.
const TILES_AT_ONCE: usize = 32;
/// So many bytes may wait (a part has some 2 KB); then nothing more is drawn until the disk has
/// caught up. A plugin has little memory.
const WAIT_MOST: usize = 8 << 20;
/// What waits is gathered for this many ticks, since each job starts a copy of the plugin.
const EVERY: u64 = 10;
/// How long a tile waits for more of its chunks before it is written, in ticks, and how long at
/// most when some are still to be drawn.
const GATHER: u64 = 40;
const GATHER_MOST: u64 = 200;
/// After a job failed, the next one waits so long, in ticks.
const AGAIN: u64 = 200;

/// Chunks of a tile by their place in it (row by row, 0 to 63), as `Part::encode` made them.
type Parts = BTreeMap<u8, Rc<Vec<u8>>>;
type Batch = BTreeMap<TileKey, Parts>;

/// What came of a job.
#[derive(Debug, PartialEq)]
pub struct Over {
    /// The files that changed.
    pub new: Vec<String>,
    /// What is still to be made, as the job failed.
    pub undone: Far,
}

struct Going {
    job: u32,
    tiles: Batch,
    state: Option<Vec<u8>>,
    far: Far,
}

/// What is on its way to the disk. Until it is there it is read from here.
#[derive(Default)]
pub struct Files {
    /// By tile, with the tick of the first.
    waiting: BTreeMap<TileKey, (u64, Parts)>,
    /// The state of the drawing, if it is to be written.
    state: Option<Vec<u8>>,
    going: Option<Going>,
    clock: u64,
    /// The tick from which to go on.
    from: u64,
}

fn size(parts: &Parts) -> usize {
    parts.values().map(|p| p.len()).sum()
}

impl Files {
    /// A chunk was drawn: `at` is its place in the tile.
    pub fn put(&mut self, k: TileKey, at: u8, part: Vec<u8>) {
        self.waiting.entry(k).or_insert_with(|| (self.clock, Parts::new())).1.insert(at, Rc::new(part));
    }

    pub fn put_state(&mut self, state: Vec<u8>) {
        self.state = Some(state);
    }

    fn bytes(&self) -> usize {
        self.waiting.values().map(|w| size(&w.1)).chain(self.going.iter().flat_map(|g| g.tiles.values().map(size))).sum()
    }

    /// Whether so much waits that nothing more should come.
    pub fn full(&self) -> bool {
        self.bytes() >= WAIT_MOST
    }

    /// The chunks of a tile that are not in its file yet, the newest last.
    pub fn parts(&self, k: TileKey) -> impl Iterator<Item = (u8, &[u8])> {
        let going = self.going.as_ref().and_then(|g| g.tiles.get(&k));
        going.into_iter().chain(self.waiting.get(&k).map(|w| &w.1)).flatten().map(|(at, p)| (*at, p.as_slice()))
    }

    /// The tiles whose files are behind, and by which chunks, one bit each.
    pub fn behind(&self) -> impl Iterator<Item = (TileKey, u64)> {
        let going = self.going.iter().flat_map(|g| &g.tiles);
        going.chain(self.waiting.iter().map(|(k, w)| (k, &w.1))).map(|(k, p)| (*k, p.keys().fold(0, |m, at| m | 1 << at)))
    }

    /// Now and then a job can go: whether it is time.
    pub fn due(&mut self) -> bool {
        self.clock += 1;
        self.going.is_none() && self.clock % EVERY == 0 && self.clock >= self.from
    }

    /// The tiles for the next job, those that wait longest. `busy`: whether more of a tile is still
    /// to be drawn.
    pub fn next(&mut self, busy: impl Fn(TileKey) -> bool) -> Batch {
        let much = self.bytes() > WAIT_MOST / 2;
        let ripe = |k: TileKey, since: u64| {
            let age = self.clock - since;
            much || age >= GATHER_MOST || age >= GATHER && !busy(k)
        };
        let mut all: Vec<(u64, TileKey)> = self.waiting.iter().map(|(k, w)| (w.0, *k)).filter(|(since, k)| ripe(*k, *since)).collect();
        all.sort_unstable();
        all.truncate(TILES_AT_ONCE);
        all.into_iter().filter_map(|(_, k)| Some((k, self.waiting.remove(&k)?.1))).collect()
    }

    /// Whether a tile waits for a later job.
    pub fn waits(&self, k: TileKey) -> bool {
        self.waiting.contains_key(&k)
    }

    /// What the job under way makes besides.
    pub fn making(&self) -> Option<&Far> {
        self.going.as_ref().map(|g| &g.far)
    }

    /// Send off a job.
    pub fn send(&mut self, tiles: Batch, far: Far) -> Option<Over> {
        if tiles.is_empty() && far.is_empty() && self.state.is_none() {
            return None;
        }
        let state = self.state.take();
        match server::start_job(JOB, &pack(&tiles, state.as_deref(), &far)) {
            Ok(job) => {
                self.going = Some(Going { job, tiles, state, far });
                None
            }
            Err(e) => Some(self.again(tiles, state, far, &e)),
        }
    }

    /// It did not work: all of it waits again.
    fn again(&mut self, tiles: Batch, state: Option<Vec<u8>>, far: Far, why: &str) -> Over {
        warn!("the map's files could not be written, and are tried again: {why}");
        self.from = self.clock + AGAIN;
        self.back(tiles, state);
        Over { new: Vec::new(), undone: far }
    }

    fn back(&mut self, tiles: Batch, state: Option<Vec<u8>>) {
        for (k, mut parts) in tiles {
            let w = self.waiting.entry(k).or_insert_with(|| (self.clock, Parts::new()));
            // Those drawn since are newer.
            parts.append(&mut w.1);
            w.1 = parts;
        }
        self.state = self.state.take().or(state);
    }

    /// A job is over.
    pub fn done(&mut self, job: u32, end: Result<Vec<u8>, String>) -> Option<Over> {
        let g = self.going.take_if(|g| g.job == job)?;
        Some(match end {
            Ok(names) => Over { new: String::from_utf8_lossy(&names).lines().map(String::from).collect(), undone: Far::default() },
            Err(e) => self.again(g.tiles, g.state, g.far, &e),
        })
    }

    /// The plugin ends: what waits is put away as it is, in one file. To put it into its tiles would
    /// take longer than the server gives. False when it cannot be, so it has to be drawn again.
    pub fn put_away(&mut self) -> bool {
        if let Some(g) = self.going.take() {
            server::cancel_job(g.job);
            self.back(g.tiles, g.state);
        }
        let tiles: Batch = std::mem::take(&mut self.waiting).into_iter().map(|(k, w)| (k, w.1)).collect();
        tiles.is_empty() || write(LEFT, &pack(&tiles, None, &Far::default())).inspect_err(|e| warn!("cannot write {LEFT}: {e}")).is_ok()
    }

    /// What was put away last time.
    pub fn take_up() -> Files {
        let left = std::fs::read(LEFT).ok();
        let _ = std::fs::remove_file(LEFT);
        let tiles = left.and_then(|b| unpack(&b)).map(|u| u.0).unwrap_or_default();
        Files { waiting: tiles.into_iter().map(|(k, parts)| (k, (0, parts))).collect(), ..Files::default() }
    }
}

/// The maps drawn so far show another world. They are out of the way at once, and drawn anew.
pub fn begin_anew(tiles: &str) {
    let _ = std::fs::remove_file(STATE);
    let _ = std::fs::remove_file(LEFT);
    if !std::fs::exists(tiles).unwrap_or(false) {
        return;
    }
    let to = (0..).map(|n| format!("{OLD}/{n}")).find(|p| !std::fs::exists(p).unwrap_or(false)).unwrap_or_default();
    if let Err(e) = std::fs::create_dir_all(OLD).and_then(|()| std::fs::rename(tiles, to)) {
        warn!("the map still shows the world before in places, as its files cannot be moved: {e}");
    }
}

/// Clears old maps away, if there are any. What a job does not manage is left to the next start.
pub fn clear_old() {
    if std::fs::exists(OLD).unwrap_or(false)
        && let Err(e) = server::start_job(CLEAR, &[])
    {
        warn!("the maps of another world stay on the disk for now: {e}");
    }
}

pub fn clear() -> Result<Vec<u8>, String> {
    std::fs::remove_dir_all(OLD).map(|()| Vec::new()).map_err(|e| e.to_string())
}

/// What a job gets, first of all: the tiles with the places of their chunks, and what else there is.
/// The chunks and the state follow, each behind its length.
#[derive(serde::Serialize, serde::Deserialize)]
struct Order {
    tiles: Vec<(TileKey, Vec<u8>)>,
    state: bool,
    far: Far,
}

fn pack(tiles: &Batch, state: Option<&[u8]>, far: &Far) -> Vec<u8> {
    let order = Order { tiles: tiles.iter().map(|(k, p)| (*k, p.keys().copied().collect())).collect(), state: state.is_some(), far: far.clone() };
    let order = serde_json::to_vec(&order).unwrap_or_default();
    let parts = tiles.values().flat_map(BTreeMap::values).map(|p| p.as_slice());
    let mut out = Vec::new();
    for part in std::iter::once(order.as_slice()).chain(parts).chain(state) {
        out.extend((part.len() as u32).to_le_bytes());
        out.extend(part);
    }
    out
}

fn unpack(mut from: &[u8]) -> Option<(Batch, Option<Vec<u8>>, Far)> {
    let mut part = || {
        let (len, rest) = from.split_first_chunk::<4>()?;
        let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        from = rest;
        Some(part.to_vec())
    };
    let order: Order = serde_json::from_slice(&part()?).ok()?;
    let mut tiles = Batch::new();
    for (k, places) in order.tiles {
        let parts = places.into_iter().map(|at| Some((at, Rc::new(part()?)))).collect::<Option<Parts>>()?;
        tiles.insert(k, parts);
    }
    let state = if order.state { Some(part()?) } else { None };
    from.is_empty().then_some((tiles, state, order.far))
}

/// What the job does: put the chunks into their tiles' files, then make what comes of them, and say
/// which files changed, a line each.
pub fn run(input: &[u8]) -> Result<Vec<u8>, String> {
    let (tiles, state, far) = unpack(input).ok_or("these are no files")?;
    let mut made = Made::new();
    let mut new = write_tiles(TILES_AT, &tiles, &mut made);
    if let Some(state) = state {
        write_new(STATE, &state);
    }
    new.extend(far.make(made));
    Ok(new.join("\n").into_bytes())
}

/// Put chunks into the files of tiles: the paths of those that changed. The tiles themselves go into
/// `made`, as the zoomed out ones are made of them next.
fn write_tiles(root: &str, tiles: &Batch, made: &mut Made) -> Vec<String> {
    let write = |(k, parts): (&TileKey, &Parts)| {
        let path = format!("{root}{}", tile_file(*k));
        let mut tile = std::fs::read(&path).ok().and_then(unpacked).and_then(|b| Tile::decode(&b)).unwrap_or_default();
        let mut changed = false;
        for (at, part) in parts {
            changed |= Part::decode(part).is_some_and(|p| tile.put((at % 8) as usize, (at / 8) as usize, &p));
        }
        // Often what changed in the world cannot be seen on the map.
        let new = changed.then(|| write_changed(&path, &tile)).flatten();
        if new.is_some() {
            made.insert(*k, tile);
        }
        new
    };
    tiles.iter().filter_map(write).collect()
}

/// The zoomed out tiles that tiles are a part of, and the bits of their quarters there.
pub fn parents(tiles: &Batch) -> impl Iterator<Item = (TileKey, u8)> {
    tiles.keys().filter_map(|k| far::parent(*k))
}

/// How hard tiles are deflated. 6 takes twice the time for files 2% (3D) to 7% (flat) smaller, and nothing
/// else Maps does takes longer.
const PACKED: u8 = 3;

/// A file as it goes to the disk: tiles are deflated, what is so already or is no tile stays.
pub fn packed(data: &[u8]) -> Cow<'_, [u8]> {
    if data.starts_with(b"FM") { Cow::Owned(miniz_oxide::deflate::compress_to_vec_zlib(data, PACKED)) } else { Cow::Borrowed(data) }
}

/// A tile's file as it was before it was packed.
pub fn unpacked(data: Vec<u8>) -> Option<Vec<u8>> {
    if data.starts_with(b"FM") { Some(data) } else { miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&data, 4 << 20).ok() }
}

/// Write a file, unless it is so already: its path, if it is new. Often what changed in the world
/// cannot be seen on the map.
pub fn write_new(path: &str, data: &[u8]) -> Option<String> {
    let data = packed(data);
    if std::fs::read(path).ok().as_deref() == Some(&*data) {
        return None;
    }
    put_down(path, &data)
}

/// The same for a tile that is known to have changed: what was there need not be read.
pub fn write_changed(path: &str, tile: &Tile) -> Option<String> {
    put_down(path, &packed(&tile.encode()))
}

fn put_down(path: &str, data: &[u8]) -> Option<String> {
    write(path, data).inspect_err(|e| warn!("cannot write {path}: {e}")).ok().map(|()| path.into())
}

fn write(path: &str, data: &[u8]) -> std::io::Result<()> {
    // Put in place whole, so that no browser reads half a file.
    let part = format!("{path}.part");
    std::fs::write(&part, data)
        .or_else(|_| {
            // The folder is not there yet.
            std::fs::create_dir_all(path.rsplit_once('/').map_or("/", |p| p.0))?;
            std::fs::write(&part, data)
        })
        .and_then(|()| std::fs::rename(&part, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::render::Layer;
    use crate::scan::{Cut, tests::chunk};

    const K: TileKey = (0, Layer::Surface, 0, -1, 2);

    fn part(block: &'static str) -> Vec<u8> {
        let c = chunk(move |_, y, _| if y < 4 { block } else { "minecraft:air" });
        Part::new(&c, &c.columns(Cut::Top)).encode()
    }

    fn batch(parts: &[(u8, &'static str)]) -> Batch {
        [(K, parts.iter().map(|(at, b)| (*at, Rc::new(part(b)))).collect())].into()
    }

    #[test]
    fn a_job_gets_all_and_puts_chunks_into_their_tiles() {
        let dir = std::env::temp_dir().join(format!("maps-files-{}", std::process::id()));
        let root = format!("{}/", dir.to_str().unwrap());
        let far = Far { zooms: vec![((0, Layer::Caves, 1, -2, 3), 5)], meshes: vec![((1, 0, -1), 7)], beside: vec![((1, 0, 0), 8)] };
        let first = batch(&[(0, "minecraft:stone"), (63, "minecraft:dirt")]);
        let packed = pack(&first, Some(&[9]), &far);
        assert_eq!(unpack(&packed), Some((first.clone(), Some(vec![9]), far)));
        assert_eq!(unpack(&packed[..packed.len() - 1]), None);

        let path = format!("{root}{}", tile_file(K));
        let mut made = Made::new();
        assert_eq!(write_tiles(&root, &first, &mut made), [path.as_str()]);
        assert!(write_tiles(&root, &batch(&[(63, "minecraft:dirt")]), &mut made).is_empty(), "nothing is new");
        assert_eq!(write_tiles(&root, &batch(&[(63, "minecraft:sand"), (1, "minecraft:dirt")]), &mut made).len(), 1);
        let t = Tile::decode(&unpacked(std::fs::read(path).unwrap()).unwrap()).unwrap();
        let at = |cx: usize, cz: usize| t.blocks[t.cells[cz * 16 * 128 + cx * 16].block as usize].as_str();
        assert_eq!([at(0, 0), at(1, 0), at(7, 7), at(2, 0)], ["stone", "dirt", "sand", ""]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_waits_is_read_from_memory_and_gathers() {
        let mut f = Files::default();
        let blocks = |f: &Files| f.parts(K).map(|(at, p)| (at, p[0])).collect::<Vec<_>>();
        f.put(K, 3, vec![1]);
        f.clock = GATHER - 1;
        assert!(f.next(|_| false).is_empty(), "too early");
        f.clock = GATHER;
        assert!(f.next(|_| true).is_empty(), "more is to come");
        let tiles = f.next(|_| false);
        assert!(!f.waits(K));
        f.going = Some(Going { job: 7, tiles, state: None, far: Far::default() });
        f.put(K, 3, vec![2]);
        f.put(K, 4, vec![3]);
        assert_eq!(blocks(&f), [(3, 1), (3, 2), (4, 3)], "the newest last");
        assert_eq!(f.behind().collect::<Vec<_>>(), [(K, 1 << 3), (K, 3 << 3)]);
        assert_eq!(f.done(6, Ok(b"z".to_vec())), None, "some other job");
        assert_eq!(f.done(7, Ok(b"/web/tiles/x.fmt".to_vec())).unwrap().new, ["/web/tiles/x.fmt"]);
        assert_eq!(blocks(&f), [(3, 2), (4, 3)]);
        // What a job did not write waits again, but for what was drawn anew.
        f.back([(K, [(3, Rc::new(vec![1])), (5, Rc::new(vec![4]))].into())].into(), Some(vec![8]));
        assert_eq!((blocks(&f), f.state), (vec![(3, 2), (4, 3), (5, 4)], Some(vec![8])));
    }
}
