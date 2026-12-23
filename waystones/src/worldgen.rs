//! Waystones the world comes with: now and then in the wild, and one in each village. The
//! game makes a new chunk, and the plugin looks for a good place on it.

use crate::content::Part;
use crate::names;
use crate::plugin::Waystones;
use crate::store::{Access, Pick, Point, Power, Spot, dim_code, dim_of, pos, up};
use crate::travel::{floor, passable};
use flint_plugin::prelude::*;

/// Natural ground a stone may stand on (not leaves, logs, roofs or water).
fn ground(block: &str) -> bool {
    let b = block.split('[').next().unwrap_or("").trim_start_matches("minecraft:");
    floor(block)
        && !["leaves", "_log", "_wood", "_stem", "mushroom", "planks", "slab", "stairs", "ice", "bamboo", "azalea", "chorus", "obsidian", "bedrock", "glass", "wart_block", "shroomlight"]
            .iter()
            .any(|s| b.contains(s))
}

fn room(s: Spot) -> bool {
    (0..3).all(|n| passable(&server::get_block(pos(up(s, n)))))
}

/// A style that suits the place.
fn style(dim: u8, under: &str, biome: &str, y: i32, h: u64) -> u8 {
    let named = |n: &str| crate::content::STYLES.iter().position(|s| s.0 == n).unwrap() as u8;
    match dim {
        1 if h % 2 == 0 || under.contains("basalt") || under.contains("blackstone") => named("blackstone"),
        1 => named("nether"),
        2 => named("end"),
        _ if under.contains("sand") => named("sandstone"),
        _ if biome.contains("mangrove") || under.contains("mud") => named("mud"),
        _ if ["swamp", "jungle", "old_growth", "dark_forest", "lush"].iter().any(|b| biome.contains(b)) => named("mossy"),
        _ if biome.contains("ocean") || biome.contains("beach") => named("prismarine"),
        _ if y > 110 || biome.contains("peaks") || biome.contains("slopes") => named("deepslate"),
        _ => named("stone"),
    }
}

impl Waystones {
    /// A chunk that was just made.
    pub fn new_chunk(&mut self, chunk: ChunkPos) {
        let dim = dim_code(chunk.dimension);
        let h = names::hash(&[self.seed, dim as i64, chunk.x as i64, chunk.z as i64]);
        if self.config.wild_chance > 0 && h % self.config.wild_chance as u64 == 0 {
            self.wild(dim, chunk.x, chunk.z, h);
        }
        if dim == 0 && self.config.village_waystones {
            self.village(chunk.x, chunk.z, h);
        }
    }

    fn wild(&mut self, dim: u8, cx: i32, cz: i32, h: u64) {
        for i in 0..12u64 {
            let r = names::hash(&[h as i64, i as i64]);
            let (x, z) = (cx * 16 + 2 + (r % 12) as i32, cz * 16 + 2 + ((r >> 8) % 12) as i32);
            let at = if dim == 1 {
                // Under the roof of the Nether: the first cave floor going down.
                (33..100).rev().map(|y| (dim, x, y, z)).find(|&s| room(s) && ground(&server::get_block(pos(up(s, -1)))))
            } else {
                server::highest_block(dim_of(dim), x, z).map(|y| if passable(&server::get_block(pos((dim, x, y, z)))) { (dim, x, y, z) } else { (dim, x, y + 1, z) })
            };
            let Some(at) = at else { continue };
            if room(at) && ground(&server::get_block(pos(up(at, -1)))) {
                self.grow(at, (r >> 16) as u8 & 3, r);
                return;
            }
        }
    }

    /// One waystone for a village, near its bell.
    fn village(&mut self, cx: i32, cz: i32, h: u64) {
        let d = Dimension::Overworld;
        // Village streets give a village away; only then is the chunk searched for a bell.
        let mut street = None;
        'look: for x in (0..16).step_by(2) {
            for z in (0..16).step_by(2) {
                let (x, z) = (cx * 16 + x, cz * 16 + z);
                let Some(y) = server::highest_block(d, x, z) else { return };
                let b = server::get_block(BlockPos::new(x, y, z));
                if ["minecraft:dirt_path", "minecraft:smooth_sandstone", "minecraft:bell"].iter().any(|s| b.split('[').next() == Some(s)) {
                    street = Some(y);
                    break 'look;
                }
            }
        }
        let Some(level) = street else { return };
        // A stone from the wild that is this close serves the village too.
        let near = |p: &Point| p.natural && p.at.0 == 0 && (p.at.1 - cx * 16).abs() < 80 && (p.at.3 - cz * 16).abs() < 80;
        if self.store.points.values().any(near) {
            return;
        }
        let bell = (level - 4..level + 8).flat_map(|y| (0..256).map(move |i| BlockPos::new(cx * 16 + i % 16, y, cz * 16 + i / 16))).find(|&p| server::get_block(p).starts_with("minecraft:bell"));
        let Some(bell) = bell else { return };
        for reach in 3..=9i32 {
            for i in 0..reach * 8 {
                // Round the edge of a square, from a corner on.
                let (side, along) = (i / (reach * 2), i % (reach * 2) - reach);
                let (dx, dz) = [(along, -reach), (reach, along), (-along, reach), (-reach, -along)][side as usize];
                let (x, z) = (bell.x + dx, bell.z + dz);
                if !server::is_loaded(BlockPos::new(x, bell.y, z)) {
                    continue;
                }
                let Some(top) = server::highest_block(d, x, z) else { continue };
                let y = if passable(&server::get_block(BlockPos::new(x, top, z))) { top } else { top + 1 };
                let at = (0, x, y, z);
                if (y - bell.y).abs() <= 3 && room(at) && ground(&server::get_block(pos(up(at, -1)))) {
                    // Its front looks to the bell.
                    let front = if dx.abs() > dz.abs() { if dx > 0 { 1 } else { 3 } } else if dz > 0 { 2 } else { 0 };
                    self.grow(at, front, h);
                    return;
                }
            }
        }
    }

    /// Puts a natural waystone up.
    fn grow(&mut self, at: Spot, front: u8, seed: u64) {
        let under = server::get_block(pos(up(at, -1)));
        let part = Part::Way { style: style(at.0, &under, &server::biome(pos(at)), at.2, seed >> 24), top: false };
        // The top first: a plant two blocks tall must not pop on the way.
        if server::set_block(pos(up(at, 1)), &part.half(true).id()).is_err() || server::set_block(pos(at), &part.id()).is_err() {
            return;
        }
        let name = self.store.free_name(seed);
        match self.adopt(at, part, front, name) {
            Ok(_) => flint_plugin::info!("a waystone stands at {} {} {} in {}", at.1, at.2, at.3, ["the Overworld", "the Nether", "the End"][at.0 as usize]),
            Err(e) => flint_plugin::warn!("a waystone could not be kept: {e}"),
        }
    }

    /// A stone another plugin wants (`<dimension> <x> <y> <z> <name>`). The one that is there
    /// already is as good.
    pub fn raise(&mut self, words: &str) -> Result<i64, String> {
        let mut w = words.splitn(5, ' ');
        let d = w.next().and_then(Dimension::named).ok_or("no such dimension")?;
        let mut n = || w.next().and_then(|n| n.parse::<i32>().ok()).ok_or("three numbers are needed");
        let at = (dims::code(d), n()?, n()?, n()?);
        let name = w.next().map(str::trim).filter(|n| !n.is_empty()).ok_or("it needs a name")?.chars().take(32).collect();
        if let Some(p) = self.store.at(at) {
            return Ok(p.id);
        }
        let under = server::get_block(pos(up(at, -1)));
        let part = Part::Way { style: style(at.0, &under, &server::biome(pos(at)), at.2, 0), top: false };
        server::set_block(pos(up(at, 1)), &part.half(true).id())?;
        server::set_block(pos(at), &part.id())?;
        self.adopt(at, part, 2, name)
    }

    /// Takes in a stone nobody placed: the world's, or one from a command.
    pub fn adopt(&mut self, at: Spot, part: Part, front: u8, name: String) -> Result<i64, String> {
        let id = self.store.add(Point {
            id: 0,
            part,
            at,
            front,
            name,
            owner: None,
            owner_name: String::new(),
            access: Access::Found,
            natural: true,
            packed: false,
            mods: Vec::new(),
            shards: Vec::new(),
            pick: Pick::First,
            power: Power::Ignore,
        })?;
        self.mend(id);
        self.announce(id, false);
        Ok(id)
    }
}
