//! A volcano that somebody raises by a command. To have the server build the whole of it at once would hold the game for
//! half a second. So a job reads its pieces on another core and cuts them into cubes, and a few of these are put into the
//! world at a time. (In new land the server does it beside the game, and nobody waits.)

use crate::files::FILES;
use crate::mountains::Kind;
use crate::rng::Rng;
use flint_plugin::prelude::*;
use flint_plugin::warn;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

pub const JOB: &str = "raise";
/// For so long cubes are put into the world at a time.
const WORKS: Duration = Duration::from_millis(5);

/// The side of a piece, as in tools/caldera/gen.py.
const T: i32 = 48;
/// The side of a cube.
const C: i32 = 16;
type Piece = (i32, i32, i32);

/// `caldera/structure/great/0_m1_2.nbt`: the piece (0, -1, 2) of a great one.
fn piece(path: &str, kind: Kind) -> Option<Piece> {
    let name = path.strip_prefix("caldera/structure/")?.strip_prefix(kind.pieces())?.strip_prefix('/')?.strip_suffix(".nbt")?;
    let mut n = name.split('_').map(|v| v.replace('m', "-").parse::<i32>().ok());
    Some((n.next()??, n.next()??, n.next()??))
}

/// A cube of the mountain, by its way from the mountain's middle. What stands in no block has no blocks.
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
struct Cube {
    at: [i32; 3],
    palette: Vec<String>,
    /// What is in its chests.
    data: Vec<(u32, String)>,
    /// What marks its crater: the place and the data.
    marks: Vec<([f64; 3], String)>,
    #[serde(skip)]
    blocks: Vec<u16>,
}

impl Cube {
    fn pack(&self) -> Vec<u8> {
        let mut out = serde_json::to_vec(self).unwrap_or_default();
        out.push(0);
        out.extend(self.blocks.iter().flat_map(|b| b.to_le_bytes()));
        out
    }

    fn unpack(bytes: &[u8]) -> Option<Cube> {
        let end = bytes.iter().position(|b| *b == 0)?;
        let mut c: Cube = serde_json::from_slice(&bytes[..end]).ok()?;
        c.blocks = bytes[end + 1..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        Some(c)
    }
}

/// What a joint between two pieces is in the end. (`minecraft:structure_void`: what was there.)
fn joint(data: &str) -> &str {
    data.split("final_state:\"").nth(1).and_then(|d| d.split('"').next()).filter(|b| !b.contains("structure_void")).unwrap_or("")
}

/// Cuts a piece into cubes, without those that are empty.
fn cut(t: Piece, area: &BlockArea) -> Vec<Cube> {
    let from = [t.0 * T - T / 2, t.1 * T, t.2 * T - T / 2];
    let mut extra: HashMap<u32, &str> = area.data.iter().map(|(i, d)| (*i, d.as_str())).collect();
    let mut out = Vec::new();
    let (w, h, d) = (area.width as i32, area.height as i32, area.depth as i32);
    for (cx, cy, cz) in (0..d.div_euclid(C) + 1).flat_map(|z| (0..h.div_euclid(C) + 1).flat_map(move |y| (0..w.div_euclid(C) + 1).map(move |x| (x * C, y * C, z * C)))) {
        let mut c = Cube { at: [from[0] + cx, from[1] + cy, from[2] + cz], palette: vec![String::new()], blocks: vec![0; (C * C * C) as usize], ..Cube::default() };
        for (i, b) in c.blocks.iter_mut().enumerate() {
            let i = i as i32;
            let (x, y, z) = (cx + i % C, cy + i / (C * C), cz + i / C % C);
            if x >= w || y >= h || z >= d {
                continue;
            }
            let at = (x + z * w + y * w * d) as u32;
            let mut block = area.palette[area.blocks[at as usize] as usize].as_str();
            let data = extra.remove(&at);
            if block.starts_with("minecraft:jigsaw") {
                block = joint(data.unwrap_or_default());
            } else if let Some(data) = data {
                c.data.push((i as u32, data.to_string()));
            }
            *b = c.palette.iter().position(|p| p == block).unwrap_or_else(|| {
                c.palette.push(block.to_string());
                c.palette.len() - 1
            }) as u16;
        }
        if c.palette.len() > 1 {
            out.push(c);
        }
    }
    out
}

/// The job: tells the cubes of a kind of volcano one after the other, from below.
pub fn job(input: &[u8]) -> Result<Vec<u8>, String> {
    let kind = if input == b"great" { Kind::Great } else { Kind::Lesser };
    let mut all: Vec<Piece> = FILES.iter().filter_map(|(path, _)| piece(path, kind)).collect();
    all.sort_by_key(|t| (t.1, t.0.abs() + t.2.abs()));
    for t in all {
        let name = |v: i32| v.to_string().replace('-', "m");
        let b = server::template_building(&format!("caldera:{}/{}_{}_{}", kind.pieces(), name(t.0), name(t.1), name(t.2)))?;
        for c in cut(t, &b.area) {
            server::job_progress(&c.pack())?;
        }
        let marks = b.entities.iter().map(|e| ([e.x + (t.0 * T - T / 2) as f64, e.y + (t.1 * T) as f64, e.z + (t.2 * T - T / 2) as f64], e.data.clone())).collect();
        server::job_progress(&Cube { marks, ..Cube::default() }.pack())?;
    }
    Ok(Vec::new())
}

pub struct Raise {
    pub kind: Kind,
    /// Its middle.
    pub at: BlockPos,
    pub chunks: Vec<ChunkPos>,
    /// How strongly it is to erupt then, if at all.
    pub then: Option<bool>,
    turn: TemplateTurn,
    job: Option<u32>,
    cubes: VecDeque<Vec<u8>>,
    /// The job is over: no more of it comes.
    whole: bool,
}

impl Raise {
    pub fn new(kind: Kind, at: BlockPos, chunks: Vec<ChunkPos>, then: Option<bool>, rng: &mut Rng) -> Raise {
        let turn = [TemplateTurn::None, TemplateTurn::Right, TemplateTurn::Around, TemplateTurn::Left][rng.below(4) as usize];
        Raise { kind, at, chunks, then, turn, job: None, cubes: VecDeque::new(), whole: false }
    }

    /// The land for it is there.
    pub fn begin(&mut self) -> Result<(), String> {
        self.at.y = server::highest_block(self.at.dimension, self.at.x, self.at.z).unwrap_or(self.at.y);
        self.job = Some(server::start_job(JOB, self.kind.pieces().as_bytes())?);
        Ok(())
    }

    pub fn is(&self, job: u32) -> bool {
        self.job == Some(job)
    }

    pub fn builds(&self) -> bool {
        self.job.is_some()
    }

    pub fn more(&mut self, cube: Vec<u8>) {
        self.cubes.push_back(cube);
    }

    pub fn whole(&mut self) {
        self.whole = true;
    }

    /// Where a place of it is, turned with it.
    fn turned<N: std::ops::Neg<Output = N>>(&self, x: N, z: N) -> (N, N) {
        match self.turn {
            TemplateTurn::None => (x, z),
            TemplateTurn::Right => (-z, x),
            TemplateTurn::Around => (-x, -z),
            TemplateTurn::Left => (z, -x),
        }
    }

    /// Builds on for a moment. True: it stands.
    pub fn go_on(&mut self) -> bool {
        let (since, d) = (Instant::now(), self.at.dimension);
        let (lowest, highest) = d.info().map_or((-64, 319), |i| (i.lowest, i.highest));
        while since.elapsed() < WORKS {
            let Some(c) = self.cubes.pop_front() else { return self.whole };
            let Some(mut c) = Cube::unpack(&c) else { continue };
            for (at, data) in &c.marks {
                let (x, z) = self.turned(at[0] - 0.5, at[2] - 0.5);
                let at = Location::in_dimension(d, self.at.x as f64 + 0.5 + x, self.at.y as f64 + at[1], self.at.z as f64 + 0.5 + z);
                if let Err(e) = server::spawn_entity("minecraft:marker", at, Some(data)) {
                    warn!("the crater is not marked: {e}");
                }
            }
            // What would be outside the world is left out.
            let y = self.at.y + c.at[1];
            let (from, to) = ((lowest - y).clamp(0, C), (highest + 1 - y).clamp(0, C));
            if from >= to || c.blocks.is_empty() {
                continue;
            }
            let row = (C * C) as u32;
            let (first, last) = (from as u32 * row, to as u32 * row);
            c.data.retain(|(i, _)| (first..last).contains(i));
            let area = BlockArea {
                width: C as u32,
                height: (to - from) as u32,
                depth: C as u32,
                palette: c.palette,
                blocks: c.blocks[first as usize..last as usize].to_vec(),
                data: c.data.into_iter().map(|(i, d)| (i - first, d)).collect(),
            };
            let corner = self.corner(c.at[0], c.at[2]);
            let at = self.at.offset(corner.0, c.at[1] + from, corner.1);
            if let Err(e) = server::set_blocks(at, &area, AreaPlacing { turn: self.turn, updates: false, ..AreaPlacing::default() }) {
                warn!("a part of the volcano is missing: {e}");
            }
        }
        false
    }

    /// The lowest corner of a cube once it is turned.
    fn corner(&self, x: i32, z: i32) -> (i32, i32) {
        let (a, b) = (self.turned(x, z), self.turned(x + C - 1, z + C - 1));
        (a.0.min(b.0), a.1.min(b.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_known() {
        for (kind, n) in [(Kind::Great, 57), (Kind::Lesser, 19)] {
            let all: Vec<Piece> = FILES.iter().filter_map(|(p, _)| piece(p, kind)).collect();
            assert_eq!(all.len(), n);
            assert!(all.contains(&(0, 0, 0)) && all.contains(&(-1, -1, 1)));
        }
    }

    #[test]
    fn a_piece_is_cut_and_its_joints_go() {
        let mut area = BlockArea::new(48, 48, 48);
        area.set(20, 5, 47, "minecraft:stone");
        area.set(21, 5, 47, "minecraft:jigsaw[orientation=south_up]");
        area.set(22, 5, 47, "minecraft:jigsaw[orientation=south_up]");
        let at = |x: u32| x + 47 * 48 + 5 * 48 * 48;
        area.data = vec![(at(21), r#"{final_state:"minecraft:tuff",id:"minecraft:jigsaw"}"#.into()), (at(22), r#"{final_state:"minecraft:structure_void"}"#.into())];
        let all = cut((0, 1, 0), &area);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].at, all[0].palette.as_slice()), ([-8, 48, 8], ["", "minecraft:stone", "minecraft:tuff"].map(String::from).as_slice()));
        let i = (4 + 15 * 16 + 5 * 256) as usize;
        assert_eq!(all[0].blocks[i..i + 3], [1, 2, 0]);
        assert_eq!(Cube::unpack(&all[0].pack()).as_ref(), Some(&all[0]));
    }
}
