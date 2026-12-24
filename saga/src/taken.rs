//! Where a player may have built. A server does not remember who put a block, and a hut of
//! dirt or logs looks like land. So nothing of ours goes into land that was there before the
//! Hearth was looked for (`old`), nor where a player has built or dug since (`touched`).

use flint_plugin::prelude::*;
use flint_plugin::storage;
use std::collections::{BTreeMap, HashMap, HashSet};

/// How far from the Hearth old land is remembered, in blocks. Nothing of the village goes further.
pub const REACH: i32 = 3300;
/// How wide a spot counts as touched, in blocks.
const CELL: i32 = 8;
/// How far round a player land may be there that is not saved yet, in chunks: the furthest a
/// server lets anybody see, and a bit.
const SEEN: i32 = 34;

/// Which of its 32 by 32 chunks are there.
type Region = [u32; 32];
pub type Land = BTreeMap<(i32, i32), Region>;

#[derive(Default)]
pub struct Taken {
    old: Land,
    touched: HashSet<(i32, i32)>,
    /// The owner put the Hearth into old land, by hand.
    pub chosen: bool,
    /// Whether `old` was ever written down.
    pub known: bool,
    dirty: bool,
}

fn over(cx: i32, cz: i32) -> BlockPos {
    Dimension::Overworld.block(cx * 16 + 8, 64, cz * 16 + 8)
}

/// Land round the players that is there, saved or not. What is only about to be made does not
/// count: `untouched` takes it for new, and the two have to agree, or the Hearth ends up beside
/// land that its houses may not use.
fn seen() -> HashSet<(i32, i32)> {
    let mut out = HashSet::new();
    for p in server::online_players().iter().filter(|p| p.location.dimension == Dimension::Overworld) {
        let at = p.location.block();
        for u in -SEEN..=SEEN {
            for v in -SEEN..=SEEN {
                out.insert((((at.x >> 4) + u), ((at.z >> 4) + v)));
            }
        }
    }
    out.retain(|(cx, cz)| server::is_loaded(over(*cx, *cz)));
    out
}

/// All land that is there now, as far as the village can reach from these spots. Looking at a spot
/// makes land, also round it, so this is asked before.
pub fn there(spots: &[(i32, i32)]) -> Land {
    let edge = |c: fn(&(i32, i32)) -> i32| (spots.iter().map(c).min().unwrap_or(0) - REACH) >> 9..=(spots.iter().map(c).max().unwrap_or(0) + REACH) >> 9;
    let mut out: Land = edge(|s| s.0).flat_map(|x| edge(|s| s.1).map(move |z| ((x, z), saved((x, z))))).collect();
    for (cx, cz) in seen() {
        if let Some(bits) = out.get_mut(&(cx >> 5, cz >> 5)) {
            bits[(cz & 31) as usize] |= 1 << (cx & 31);
        }
    }
    out
}

fn saved(region: (i32, i32)) -> Region {
    let mut bits = [0u32; 32];
    for c in server::saved_chunks(Dimension::Overworld, region.0, region.1) {
        bits[(c.z & 31) as usize] |= 1 << (c.x & 31);
    }
    bits
}

fn has(bits: &Region, cx: i32, cz: i32) -> bool {
    bits[(cz & 31) as usize] >> (cx & 31) & 1 == 1
}

fn write(old: &Land) -> String {
    old.iter().map(|((x, z), bits)| format!("{x} {z} {}", bits.iter().map(|b| format!("{b:08x}")).collect::<String>())).collect::<Vec<_>>().join("\n")
}

fn read(text: &str) -> Land {
    let line = |l: &str| {
        let mut w = l.split(' ');
        let at = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
        let hex = w.next().filter(|h| h.len() == 256 && h.is_ascii())?;
        let mut bits = [0u32; 32];
        for (k, b) in bits.iter_mut().enumerate() {
            *b = u32::from_str_radix(&hex[k * 8..k * 8 + 8], 16).ok()?;
        }
        Some((at, bits))
    };
    text.lines().filter_map(line).collect()
}

impl Taken {
    pub fn load() -> Taken {
        let old = storage::get("old_land");
        let touched = storage::get("touched").unwrap_or_default().lines().filter_map(|l| l.split_once(' ').and_then(|(x, z)| Some((x.parse().ok()?, z.parse().ok()?)))).collect();
        Taken { known: old.is_some(), old: read(&old.unwrap_or_default()), touched, chosen: storage::get("chosen").as_deref() == Some("1"), dirty: false }
    }

    pub fn save(&mut self) {
        if std::mem::take(&mut self.dirty) {
            let _ = storage::set("touched", self.touched.iter().map(|(x, z)| format!("{x} {z}")).collect::<Vec<_>>().join("\n"));
        }
    }

    /// This was all about another world.
    pub fn forget(&mut self) {
        *self = Taken::default();
        for k in ["old_land", "touched", "chosen"] {
            storage::delete(k);
        }
    }

    /// Writes down which land round the new Hearth was there before (`land`, see `there`).
    pub fn remember(&mut self, x: i32, z: i32, land: &Land, chosen: bool) -> Result<(), String> {
        let near = |r: i32, c: i32| (c - REACH) >> 9 <= r && r <= (c + REACH) >> 9;
        self.old = land.iter().filter(|((rx, rz), _)| near(*rx, x) && near(*rz, z)).map(|(at, bits)| (*at, *bits)).collect();
        (self.known, self.chosen) = (true, chosen);
        storage::set("old_land", write(&self.old))?;
        storage::set("chosen", if chosen { "1" } else { "0" })
    }

    /// A player built or dug here.
    pub fn touch(&mut self, at: &BlockPos) {
        if at.dimension == Dimension::Overworld && self.touched.insert((at.x.div_euclid(CELL), at.z.div_euclid(CELL))) {
            self.dirty = true;
        }
    }

    /// Whether it is known already that a player built or dug here.
    pub fn knows(&self, at: &BlockPos) -> bool {
        at.dimension == Dimension::Overworld && self.touched.contains(&(at.x.div_euclid(CELL), at.z.div_euclid(CELL)))
    }

    /// Whether a player built or dug within `half` blocks since.
    pub fn touched(&self, x: i32, z: i32, half: i32) -> bool {
        let cells = |c: i32| (c - half).div_euclid(CELL)..=(c + half).div_euclid(CELL);
        cells(x).any(|u| cells(z).any(|v| self.touched.contains(&(u, v))))
    }

    /// Whether any of it was there before the Hearth. What is not known counts as old.
    pub fn old(&self, x: i32, z: i32, half: i32) -> bool {
        ((x - half) >> 4..=(x + half) >> 4).any(|cx| ((z - half) >> 4..=(z + half) >> 4).any(|cz| self.old.get(&(cx >> 5, cz >> 5)).is_none_or(|b| has(b, cx, cz))))
    }

    /// Whether nothing of a player's can be there.
    pub fn free(&self, x: i32, z: i32, half: i32) -> bool {
        !self.touched(x, z, half) && !self.old(x, z, half)
    }
}

/// Spots of `half` blocks each way in land nobody has made yet, the nearest first.
/// Beyond `far` it goes on until there are some.
pub fn untouched(cx: i32, cz: i32, near: u32, far: u32, half: i32) -> Vec<(i32, i32)> {
    const MOST: usize = 40;
    let mut regions: HashMap<(i32, i32), Region> = HashMap::new();
    let mut out = Vec::new();
    let mut r = near as f64;
    let end = (far as f64).max(near as f64 + 6000.0);
    let mut turn = 0.6;
    while r <= end && out.len() < MOST {
        let n = ((r * std::f64::consts::TAU / 90.0) as u32).max(4);
        for k in 0..n {
            let a = turn + k as f64 * std::f64::consts::TAU / n as f64;
            let (x, z) = (cx + (a.cos() * r) as i32, cz + (a.sin() * r) as i32);
            let mut chunks = ((x - half) >> 4..=(x + half) >> 4).flat_map(|u| ((z - half) >> 4..=(z + half) >> 4).map(move |v| (u, v)));
            if chunks.all(|(u, v)| !has(regions.entry((u >> 5, v >> 5)).or_insert_with(|| saved((u >> 5, v >> 5))), u, v) && !server::is_loaded(over(u, v))) {
                out.push((x, z));
                if out.len() >= MOST {
                    break;
                }
            }
        }
        turn += 0.9;
        r += 60.0;
    }
    out
}

/// Whether no chunk within `half` blocks is there yet, saved or not.
pub fn unmade(x: i32, z: i32, half: i32) -> bool {
    let mut regions: HashMap<(i32, i32), Region> = HashMap::new();
    ((x - half) >> 4..=(x + half) >> 4).all(|u| ((z - half) >> 4..=(z + half) >> 4).all(|v| !has(regions.entry((u >> 5, v >> 5)).or_insert_with(|| saved((u >> 5, v >> 5))), u, v) && !server::is_loaded(over(u, v))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Taken {
        let mut bits = [0u32; 32];
        bits[3] = 1 << 5; // Chunk 5 3: blocks 80 to 95, 48 to 63.
        Taken { old: BTreeMap::from([((0, 0), bits)]), known: true, ..Taken::default() }
    }

    #[test]
    fn old_land_is_read_as_written() {
        let t = some();
        assert_eq!(read(&write(&t.old)), t.old);
        assert!(read("1 2 zz").is_empty());
    }

    #[test]
    fn nothing_goes_into_old_land() {
        let t = some();
        assert!(t.old(88, 56, 0) && t.old(70, 56, 10) && !t.old(70, 56, 9));
        assert!(t.old(-40, 56, 2), "what is not known is old");
        assert!(t.free(200, 200, 20) && !t.free(88, 56, 4));
    }

    #[test]
    fn what_players_build_later_is_left_alone() {
        let mut t = some();
        t.touch(&Dimension::Overworld.block(203, 70, 200));
        t.touch(&Dimension::Nether.block(300, 70, 300));
        assert!(!t.free(190, 200, 12) && t.free(180, 200, 12) && t.free(300, 300, 12));
    }
}
