//! What Maps reads on another core: its own tiles, land that is to be drawn, land that is not in
//! the server's memory, and the lists of saved land. A busy disk takes up to half a second for one
//! of them, and the whole game would wait along; a chunk takes half a millisecond even from
//! memory, and with many players far apart there are dozens to draw in every tick. So whoever
//! asks goes on without, and finds it here some ticks later.

use crate::render::{NETHER, Place, TILES_AT, TileKey, bit, div, tile_file};
use crate::scan::{Chunk, Cut};
use crate::tile::Part;
use crate::{config::DIMENSIONS, files};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::collections::{HashMap, HashSet, VecDeque};

/// The job that reads.
pub const JOB: &str = "read";
/// So much at a time, for the sake of what is asked for next.
const AT_ONCE: usize = 32;
/// So many chunks to draw may be on their way: some for the job under way, and those for the next.
const AHEAD: usize = 64;
/// What nobody comes for is dropped after so many ticks.
const KEEP: u64 = 200;
/// After a job failed, the next one waits so long, in ticks.
const AGAIN: u64 = 20;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Thing {
    /// A tile of the flat map: its file, not packed any more.
    Tile(TileKey),
    /// A chunk (`chunk`).
    Chunk(Place),
    /// What a chunk looks like from above, and its caves if they are wanted (`parts`).
    Look(Place, bool),
    /// The chunks in the file of a region (`region`).
    Region(Place),
}

/// Nothing when it is not there.
type Found = Option<Vec<u8>>;

#[derive(Default)]
pub struct Fetch {
    want: VecDeque<Thing>,
    /// What is wanted or on its way.
    asked: HashSet<Thing>,
    going: Option<(u32, Vec<Thing>)>,
    /// What changed while it was on its way.
    stale: HashSet<Thing>,
    here: HashMap<Thing, (Found, u64)>,
    /// The tick from which to go on.
    from: u64,
}

impl Fetch {
    pub fn ask(&mut self, what: Thing) {
        if self.asked.insert(what) {
            self.want.push_back(what);
        }
    }

    /// Whether it was asked for and is not here yet.
    pub fn coming(&self, what: Thing) -> bool {
        self.asked.contains(&what)
    }

    pub fn is_here(&self, what: Thing) -> bool {
        self.here.contains_key(&what)
    }

    /// What was asked for, once it is here.
    pub fn take(&mut self, what: Thing) -> Option<Found> {
        self.here.remove(&what).map(|h| h.0)
    }

    /// Whether so much land to draw is on its way that no more is to be asked for.
    pub fn enough(&self) -> bool {
        self.asked.iter().filter(|t| matches!(t, Thing::Look(..))).count() >= AHEAD
    }

    /// The chunks that wait for something, by flat tile, one bit each.
    pub fn waiting(&self) -> HashMap<Place, u64> {
        let mut all = HashMap::new();
        for t in &self.asked {
            match *t {
                Thing::Tile((d, _, 0, x, z)) => *all.entry((d, x, z)).or_default() = u64::MAX,
                Thing::Look((d, x, z), _) => *all.entry((d, div(x, 8), div(z, 8))).or_default() |= bit(x, z),
                _ => {}
            }
        }
        all
    }

    /// It is not as it was any more.
    pub fn changed(&mut self, what: Thing) {
        self.here.remove(&what);
        if self.going.as_ref().is_some_and(|g| g.1.contains(&what)) {
            self.stale.insert(what);
        }
    }

    /// Send a job for what is wanted, if none is under way.
    pub fn send(&mut self, clock: u64) {
        if self.want.is_empty() || self.going.is_some() || clock < self.from {
            return;
        }
        let some: Vec<Thing> = self.want.drain(..self.want.len().min(AT_ONCE)).collect();
        match server::start_job(JOB, &serde_json::to_vec(&some).unwrap_or_default()) {
            Ok(job) => self.going = Some((job, some)),
            Err(e) => {
                warn!("the map cannot read its files yet: {e}");
                self.again(some, clock);
            }
        }
    }

    fn again(&mut self, some: Vec<Thing>, clock: u64) {
        some.into_iter().rev().for_each(|t| self.want.push_front(t));
        self.from = clock + AGAIN;
    }

    /// A job is over: whether it was this one's.
    pub fn done(&mut self, job: u32, end: &Result<Vec<u8>, String>, clock: u64) -> bool {
        let Some((_, some)) = self.going.take_if(|g| g.0 == job) else { return false };
        let stale = std::mem::take(&mut self.stale);
        self.here.retain(|_, h| h.1 + KEEP > clock);
        match end.as_ref().map_err(String::as_str).and_then(|b| apart(b, some.len()).ok_or("its answer is cut short")) {
            Ok(found) => {
                for (t, f) in some.into_iter().zip(found) {
                    self.asked.remove(&t);
                    if !stale.contains(&t) {
                        self.here.insert(t, (f, clock));
                    }
                }
            }
            Err(e) => {
                warn!("the map could not read its files, and tries again: {e}");
                self.again(some, clock);
            }
        }
        true
    }
}

/// What the job does.
pub fn run(input: &[u8]) -> Result<Vec<u8>, String> {
    let all: Vec<Thing> = serde_json::from_slice(input).map_err(|e| e.to_string())?;
    Ok(together(all.into_iter().map(read)))
}

fn land((d, x, z): Place) -> Option<ChunkBlocks> {
    server::read_chunk(ChunkPos { dimension: DIMENSIONS[d as usize].0, x, z })
}

/// A chunk's part of the tiles it is in, one for each layer.
fn look(dim: u8, caves: bool, c: &Chunk) -> Vec<u8> {
    let top = if dim == NETHER { Cut::UnderRoof } else { Cut::Top };
    let cuts = std::iter::once(top).chain(caves.then_some(Cut::Caves));
    together(cuts.map(|cut| Some(Part::new(c, &c.columns(cut)).encode())))
}

/// These parts again, still encoded.
pub fn parts(found: &[u8], layers: usize) -> Option<Vec<Vec<u8>>> {
    apart(found, layers)?.into_iter().collect()
}

fn read(what: Thing) -> Found {
    match what {
        Thing::Tile(k) => files::unpacked(std::fs::read(format!("{TILES_AT}{}", tile_file(k))).ok()?),
        Thing::Chunk(at) => land(at).map(|c| chunk_bytes(&c)),
        Thing::Look(at, caves) => land(at).map(|c| look(at.0, caves, &Chunk::new(c))),
        Thing::Region((d, x, z)) => {
            let chunks: Vec<(i32, i32)> = server::saved_chunks(DIMENSIONS[d as usize].0, x, z).iter().map(|c| (c.x, c.z)).collect();
            serde_json::to_vec(&chunks).ok()
        }
    }
}

/// The answer as one: before each its length and one, or 0 for nothing.
fn together(all: impl Iterator<Item = Found>) -> Vec<u8> {
    let mut out = Vec::new();
    for f in all {
        out.extend(f.as_ref().map_or(0, |f| f.len() as u32 + 1).to_le_bytes());
        out.extend(f.unwrap_or_default());
    }
    out
}

fn apart(mut from: &[u8], count: usize) -> Option<Vec<Found>> {
    let mut all = Vec::with_capacity(count);
    for _ in 0..count {
        let (len, rest) = from.split_first_chunk::<4>()?;
        let len = u32::from_le_bytes(*len) as usize;
        let (found, rest) = rest.split_at_checked(len.saturating_sub(1))?;
        all.push((len > 0).then(|| found.to_vec()));
        from = rest;
    }
    from.is_empty().then_some(all)
}

/// The chunks of a region.
pub fn region(found: &[u8]) -> Vec<(i32, i32)> {
    serde_json::from_slice(found).unwrap_or_default()
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Head {
    min_y: i32,
    palette: Vec<String>,
    map_colors: Vec<u32>,
    surface: Vec<i32>,
    biomes: Vec<String>,
}

fn chunk_bytes(c: &ChunkBlocks) -> Vec<u8> {
    let head = Head { min_y: c.min_y, palette: c.palette.clone(), map_colors: c.map_colors.clone(), surface: c.surface.clone(), biomes: c.biomes.clone() };
    let blocks: Vec<u8> = c.blocks.iter().flat_map(|b| b.to_le_bytes()).collect();
    together([serde_json::to_vec(&head).ok(), Some(blocks), Some(c.light.clone()), Some(c.surface_biomes.clone())].into_iter())
}

pub fn chunk(found: &[u8]) -> Option<ChunkBlocks> {
    let [head, blocks, light, surface_biomes]: [Found; 4] = apart(found, 4)?.try_into().ok()?;
    let Head { min_y, palette, map_colors, surface, biomes } = serde_json::from_slice(&head?).ok()?;
    let blocks = blocks?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    Some(ChunkBlocks { min_y, palette, map_colors, blocks, light: light?, surface, biomes, surface_biomes: surface_biomes? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_comes_as_it_was() {
        let c = crate::scan::tests::chunk(|x, y, z| if y as usize > x + z { "minecraft:air" } else { "minecraft:stone" }).data;
        let bytes = chunk_bytes(&c);
        assert_eq!(format!("{:?}", chunk(&bytes).unwrap()), format!("{c:?}"));
        assert!(chunk(&bytes[..bytes.len() - 1]).is_none());
    }

    #[test]
    fn a_chunk_is_seen_from_above_and_in_its_caves() {
        // Stone with a cave in it.
        let mut c = crate::scan::tests::chunk(|_, y, _| if y < 4 || y == 8 { "minecraft:stone" } else { "minecraft:air" });
        c.data.light.iter_mut().take(8 * 256).for_each(|l| *l = 0);
        let bytes = look(0, true, &c);
        let found = parts(&bytes, 2).unwrap();
        assert_eq!(found, [Cut::Top, Cut::Caves].map(|cut| Part::new(&c, &c.columns(cut)).encode()));
        assert!(found[0] != found[1] && parts(&bytes, 1).is_none());
        assert_eq!(parts(&look(0, false, &c), 1).unwrap(), found[..1]);
    }

    #[test]
    fn what_is_asked_for_comes_once_and_never_old() {
        let (a, b, c) = (Thing::Look((0, -1, 9), true), Thing::Tile((0, crate::render::Layer::Surface, 0, 4, 4)), Thing::Region((1, 0, 0)));
        let mut f = Fetch::default();
        [a, b, a, c].into_iter().for_each(|t| f.ask(t));
        assert_eq!(f.want.len(), 3);
        assert_eq!(f.waiting(), [((0, -1, 1), 1 << 15), ((0, 4, 4), u64::MAX)].into());
        f.going = Some((7, f.want.drain(..).collect()));
        f.changed(b);
        let answer = together([Some(vec![1, 2]), Some(vec![3]), None].into_iter());
        assert!(!f.done(6, &Ok(answer.clone()), 1) && f.coming(a));
        assert!(f.done(7, &Ok(answer), 1) && !f.coming(a) && f.is_here(a));
        assert_eq!((f.take(a), f.take(a), f.take(b), f.take(c)), (Some(Some(vec![1, 2])), None, None, Some(None)));
        // One that fails is tried again, later.
        f.ask(b);
        let some = f.want.drain(..).collect();
        f.again(some, 5);
        assert_eq!((f.coming(b), f.want.len(), f.from), (true, 1, 5 + AGAIN));
    }
}
