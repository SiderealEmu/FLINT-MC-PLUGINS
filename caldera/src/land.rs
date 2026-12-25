//! The land round a volcano: what its blocks are to lava, looked at a chunk at a time, and changed many at once.

use crate::config::Spare;
use crate::flow::{Column, Ground, Spill, Top};
use crate::rng::Rng;
use flint_plugin::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Air,
    /// Plants and the like, which are gone at once.
    Soft,
    /// Trees and wood, which carry no lava and burn.
    Burns,
    Fire,
    Water,
    Lava,
    Solid,
    /// It stays as it is.
    Kept,
}

/// `minecraft:oak_log[axis=y]` without all that is not its name.
fn name(block: &str) -> &str {
    let id = block.split('[').next().unwrap_or(block);
    id.strip_prefix("minecraft:").unwrap_or(id)
}

pub fn kind(block: &str) -> Kind {
    const SOFT: [&str; 47] = [
        "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "bush", "short_dry_grass", "tall_dry_grass", "firefly_bush", "vine", "snow", "sugar_cane", "leaf_litter", "wildflowers", "pink_petals", "dandelion",
        "golden_dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "oxeye_daisy", "cornflower", "lily_of_the_valley", "sunflower", "lilac", "rose_bush", "peony", "wheat", "carrots", "potatoes", "beetroots", "sweet_berry_bush",
        "brown_mushroom", "red_mushroom", "melon_stem", "pumpkin_stem", "attached_melon_stem", "attached_pumpkin_stem", "cactus_flower", "glow_lichen", "torch", "wall_torch", "cobweb", "lily_pad", "hanging_roots", "torchflower",
    ];
    const WOOD: [&str; 12] = ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "pale_oak", "bamboo", "poplar", "stripped"];
    const ALSO: [&str; 16] =
        ["hay_block", "bookshelf", "lectern", "composter", "beehive", "bee_nest", "target", "scaffolding", "ladder", "crafting_table", "loom", "cartography_table", "fletching_table", "azalea", "flowering_azalea", "chiseled_bookshelf"];
    let n = name(block);
    match n {
        "air" | "cave_air" | "void_air" | "light" => return Kind::Air,
        "water" | "bubble_column" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant" | "ice" | "frosted_ice" => return Kind::Water,
        "lava" => return Kind::Lava,
        "fire" | "soul_fire" => return Kind::Fire,
        _ => {}
    }
    let wood = |w: &&str| n.strip_prefix(*w).is_some_and(|rest| rest.is_empty() || rest.starts_with('_'));
    // Whatever holds something, or is another plugin's, stays: lava goes round it, as nobody would get back what was in it.
    const HOLDS: [&str; 19] = [
        "chest", "barrel", "shulker_box", "furnace", "smoker", "hopper", "dropper", "dispenser", "brewing_stand", "crafter", "beacon", "spawner", "vault", "bedrock", "obsidian", "frame", "portal", "bed", "shelf",
    ];
    let other = block.split('[').next().is_some_and(|id| id.contains(':') && !id.starts_with("minecraft:"));
    if other || HOLDS.iter().any(|h| n.strip_suffix(h).is_some_and(|rest| rest.is_empty() || rest.ends_with('_'))) && n != "chiseled_bookshelf" {
        return Kind::Kept;
    }
    if SOFT.contains(&n) || n.ends_with("_tulip") || n.ends_with("_sapling") || n == "mangrove_propagule" {
        Kind::Soft
    } else if n.ends_with("_leaves") || n.ends_with("_log") || n.ends_with("_wool") || n.ends_with("_carpet") || ALSO.contains(&n) || WOOD.iter().any(wood) || n.ends_with("mushroom_block") || n == "mushroom_stem" {
        Kind::Burns
    } else {
        Kind::Solid
    }
}

/// Earth that heat turns bare.
fn grown(block: &str) -> bool {
    matches!(name(block), "grass_block" | "podzol" | "mycelium" | "moss_block" | "farmland" | "dirt_path" | "rooted_dirt")
}

/// A chunk is looked at in bands of so many blocks of height, each with so many below and above it. (Streams at the
/// top of a mountain and at its foot then do not take turns in having the same chunk read again.)
const BAND: i32 = 32;
const BELOW: i32 = 40;
const ABOVE: i32 = 32;
/// After so many ticks a chunk is looked at again: somebody may have built a wall.
const STALE: u64 = 600;
/// Nothing is set on fire this near to a place that stays whole.
const MARGIN: i32 = 12;

struct Patch {
    seen: u64,
    y0: i32,
    kinds: Vec<Kind>,
    area: BlockArea,
}

impl Patch {
    fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        let up = y - self.y0;
        (0..self.area.height as i32).contains(&up).then(|| ((x & 15) + (z & 15) * 16 + up * 256) as usize)
    }

    fn kind(&self, x: i32, y: i32, z: i32) -> Option<Kind> {
        self.index(x, y, z).map(|i| self.kinds[self.area.blocks[i] as usize])
    }
}

pub struct Land {
    pub dimension: Dimension,
    pub spared: Vec<Spare>,
    pub burn: bool,
    /// The lowest and the highest y of this world.
    bounds: (i32, i32),
    now: u64,
    /// Where the lava is about: that high is looked.
    near: i32,
    /// By chunk and band.
    patches: HashMap<(i32, i32, i32), Patch>,
    held: HashSet<(i32, i32)>,
}

impl Land {
    pub fn new(dimension: Dimension, spared: Vec<Spare>, burn: bool) -> Land {
        let bounds = dimension.info().map_or((-64, 319), |i| (i.lowest, i.highest));
        Land { dimension, spared, burn, bounds, now: 0, near: 100, patches: HashMap::new(), held: HashSet::new() }
    }

    /// A new moment: what was looked at long ago is looked at again.
    pub fn at_tick(&mut self, now: u64) {
        self.now = now;
    }

    pub fn look_near(&mut self, y: i32) {
        self.near = y;
    }

    pub fn pos(&self, x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::in_dimension(self.dimension, x, y, z)
    }

    /// Blocks to the nearest place that stays whole; 0 or less inside one.
    pub fn off(&self, x: i32, z: i32) -> i32 {
        self.spared.iter().map(|s| s.off(x, z)).min().unwrap_or(i32::MAX)
    }

    /// Has the server keep a chunk in play while the volcano is at work.
    pub fn hold(&mut self, chunks: impl IntoIterator<Item = (i32, i32)>) {
        let new: Vec<(i32, i32)> = chunks.into_iter().filter(|c| !self.held.contains(c)).collect();
        let list: Vec<ChunkPos> = new.iter().map(|&(x, z)| ChunkPos { dimension: self.dimension, x, z }).collect();
        // (There is a limit to them. Without, it goes on for as long as somebody is near.)
        if !list.is_empty() && server::hold_chunks(&list).is_ok() {
            self.held.extend(new);
        }
    }

    pub fn let_go(&mut self) {
        let list: Vec<ChunkPos> = self.held.drain().map(|(x, z)| ChunkPos { dimension: self.dimension, x, z }).collect();
        if !list.is_empty() {
            server::release_chunks(&list);
        }
        self.patches.clear();
    }

    fn patch(&mut self, x: i32, z: i32) -> Option<&Patch> {
        let (now, band) = (self.now, self.near.div_euclid(BAND));
        let at = (x >> 4, z >> 4, band);
        if !self.patches.get(&at).is_some_and(|p| p.seen + STALE > now) {
            let y0 = (band * BAND - BELOW).max(self.bounds.0);
            let y1 = (band * BAND + BAND - 1 + ABOVE).min(self.bounds.1);
            if y1 < y0 {
                return None;
            }
            let from = self.pos(at.0 << 4, y0, at.1 << 4);
            let area = server::read_blocks(from, from.offset(15, y1 - y0, 15)).ok()?;
            let kinds = area.palette.iter().map(|b| kind(b)).collect();
            self.patches.insert(at, Patch { seen: now, y0, kinds, area });
        }
        self.patches.get(&at)
    }

    /// Something changed there.
    pub fn forget(&mut self, x: i32, z: i32) {
        const FAR: i32 = 3;
        let at = |v: i32| ((v - FAR) >> 4)..=((v + FAR) >> 4);
        self.patches.retain(|&(cx, cz, _), _| !at(x).contains(&cx) || !at(z).contains(&cz));
    }

    /// The highest solid blocks with air above them right round a place, a little above or below it. It is looked at
    /// anew, and only there.
    pub fn tops(&self, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
        let (y0, y1) = ((y - 18).max(self.bounds.0), (y + 4).min(self.bounds.1));
        if y1 <= y0 {
            return Vec::new();
        }
        let from = self.pos(x - 1, y0, z - 1);
        let Ok(area) = server::read_blocks(from, from.offset(2, y1 - y0, 2)) else { return Vec::new() };
        let of = |dx: i32, up: i32, dz: i32| kind(&area.palette[area.blocks[(dx + dz * 3 + up * 9) as usize] as usize]);
        let mut out = Vec::new();
        for (dx, dz) in (0..9).map(|i| (i % 3, i / 3)) {
            if let Some(up) = (0..y1 - y0).rev().find(|&up| of(dx, up, dz) == Kind::Solid && of(dx, up + 1, dz) != Kind::Solid) {
                if of(dx, up + 1, dz) == Kind::Air {
                    out.push((x - 1 + dx, y0 + up, z - 1 + dz));
                }
            }
        }
        out
    }

    pub fn kind_at(&mut self, x: i32, y: i32, z: i32) -> Option<Kind> {
        self.patch(x, z)?.kind(x, y, z)
    }

    /// The lava's work: what its blocks turn into, what goes, and what catches fire.
    pub fn take(&mut self, spill: &Spill, paint: &mut Paint, rng: &mut Rng) {
        let &Spill { x, z, from, to, quenched, .. } = spill;
        if quenched {
            for y in to - 2..=to {
                if self.kind_at(x, y, z) == Some(Kind::Water) {
                    paint.set(x, y, z, if rng.chance(0.15) { "minecraft:magma_block" } else { "minecraft:basalt" });
                }
            }
            return;
        }
        for y in from..=to {
            paint.set(x, y, z, "minecraft:lava");
        }
        // What stood there. A tree's trunk goes at its foot, and what hangs above it begins to burn.
        for y in to + 1..to + 18 {
            match self.kind_at(x, y, z) {
                Some(Kind::Soft) => paint.set(x, y, z, "minecraft:air"),
                Some(Kind::Burns) if y < to + 3 => paint.set(x, y, z, "minecraft:air"),
                Some(Kind::Burns) if rng.chance(0.4) => paint.light(x, y, z),
                Some(Kind::Solid | Kind::Kept | Kind::Water | Kind::Lava) | None => break,
                _ => {}
            }
        }
        // And round it the heat does its work.
        for _ in 0..3 {
            let (sx, sz) = (x + rng.below(7) as i32 - 3, z + rng.below(7) as i32 - 3);
            self.scorch(sx, to, sz, 0.5, paint, rng);
        }
    }

    /// Heat comes to a place at about this height.
    pub fn scorch(&mut self, x: i32, y: i32, z: i32, fire: f64, paint: &mut Paint, rng: &mut Rng) {
        if self.off(x, z) <= MARGIN {
            return;
        }
        let burn = self.burn;
        let Some(p) = self.patch(x, z) else { return };
        let Some(ground) = (y - 5..=y + 5).rev().find(|&y| p.kind(x, y, z) == Some(Kind::Solid)) else { return };
        if p.index(x, ground, z).is_some_and(|i| grown(&p.area.palette[p.area.blocks[i] as usize])) {
            paint.set(x, ground, z, if rng.chance(0.6) { "minecraft:coarse_dirt" } else { "minecraft:dirt" });
        }
        let above = p.kind(x, ground + 1, z);
        // Leaves and boards up to a few blocks higher take fire too.
        let high = (ground + 2..ground + 9).find(|&y| p.kind(x, y, z) == Some(Kind::Burns));
        match above {
            Some(Kind::Soft) if burn && rng.chance(fire) => paint.light(x, ground + 1, z),
            Some(Kind::Soft) => paint.set(x, ground + 1, z, "minecraft:air"),
            _ => {}
        }
        if let Some(y) = high.filter(|_| burn && rng.chance(fire)) {
            paint.light(x, y, z);
        }
    }
}

impl Ground for Land {
    fn ready(&mut self, x: i32, z: i32) -> bool {
        const FAR: i32 = 5;
        let chunks: HashSet<(i32, i32)> = [(-FAR, -FAR), (FAR, -FAR), (-FAR, FAR), (FAR, FAR)].map(|(dx, dz)| ((x + dx) >> 4, (z + dz) >> 4)).into();
        // (What was looked at is known, also when it is not in play any more.)
        let missing: Vec<(i32, i32)> = chunks.into_iter().filter(|c| !self.held.contains(c) || !self.patches.contains_key(&(c.0, c.1, self.near.div_euclid(BAND)))).filter(|c| !server::is_loaded(self.pos(c.0 << 4, self.near, c.1 << 4))).collect();
        if missing.is_empty() {
            return true;
        }
        self.hold(missing);
        false
    }

    fn at(&mut self, x: i32, z: i32) -> Option<Column> {
        if self.off(x, z) <= 0 {
            return Some(Column { y: self.near, top: Top::Kept });
        }
        let burn = self.burn;
        let p = self.patch(x, z)?;
        let mut wood = false;
        for y in (p.y0..p.y0 + p.area.height as i32).rev() {
            let top = match p.kind(x, y, z)? {
                Kind::Kept => Top::Kept,
                Kind::Solid => Top::Solid,
                Kind::Water => Top::Water,
                Kind::Lava => Top::Lava,
                Kind::Burns => {
                    wood = true;
                    continue;
                }
                _ => continue,
            };
            return Some(Column { y, top: if wood && !burn { Top::Kept } else { top } });
        }
        None
    }
}

/// Changes to the world that are made together.
#[derive(Default)]
pub struct Paint {
    /// By cubes of 16 blocks, so that no box is mostly empty.
    cubes: BTreeMap<(i32, i32, i32), Vec<(i32, i32, i32, &'static str)>>,
    fires: Vec<(i32, i32, i32)>,
}

/// More fires than this are not lit at a time.
const FIRES: usize = 10;

impl Paint {
    pub fn set(&mut self, x: i32, y: i32, z: i32, block: &'static str) {
        self.cubes.entry((x >> 4, y >> 4, z >> 4)).or_default().push((x, y, z, block));
    }

    pub fn light(&mut self, x: i32, y: i32, z: i32) {
        self.fires.push((x, y, z));
    }

    /// `updates`: water, sand and lava notice what changed beside them.
    pub fn put(self, dimension: Dimension, updates: bool) {
        for list in self.cubes.values() {
            let ends = |of: fn(&(i32, i32, i32, &'static str)) -> i32| (list.iter().map(of).min().unwrap_or(0), list.iter().map(of).max().unwrap_or(0));
            let ((x0, x1), (y0, y1), (z0, z1)) = (ends(|b| b.0), ends(|b| b.1), ends(|b| b.2));
            let mut area = BlockArea::new((x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32, (z1 - z0 + 1) as u32);
            for &(x, y, z, block) in list {
                area.set((x - x0) as u32, (y - y0) as u32, (z - z0) as u32, block);
            }
            let how = AreaPlacing { updates, ..AreaPlacing::default() };
            // (Outside of the world or of what is loaded nothing changes.)
            let _ = server::set_blocks(BlockPos::in_dimension(dimension, x0, y0, z0), &area, how);
        }
        for (x, y, z) in self.fires.into_iter().take(FIRES) {
            let _ = server::set_block(BlockPos::in_dimension(dimension, x, y, z), "minecraft:fire");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_told_apart() {
        for (block, is) in [
            ("minecraft:oak_log[axis=y]", Kind::Burns),
            ("minecraft:dark_oak_stairs[facing=east]", Kind::Burns),
            ("minecraft:jungle_leaves[distance=1]", Kind::Burns),
            ("minecraft:red_wool", Kind::Burns),
            ("minecraft:stone", Kind::Solid),
            ("minecraft:grass_block[snowy=false]", Kind::Solid),
            ("minecraft:mossy_cobblestone_wall[up=true]", Kind::Solid),
            ("minecraft:bamboo[age=0]", Kind::Burns),
            ("minecraft:cherry_sapling", Kind::Soft),
            ("minecraft:snow[layers=2]", Kind::Soft),
            ("minecraft:snow_block", Kind::Solid),
            ("minecraft:kelp", Kind::Water),
            ("minecraft:lava[level=0]", Kind::Lava),
            ("create:cogwheel[axis=y]", Kind::Kept),
            ("minecraft:chest[facing=east]", Kind::Kept),
            ("minecraft:oak_shelf", Kind::Kept),
            ("minecraft:red_bed[part=foot]", Kind::Kept),
            ("minecraft:chiseled_bookshelf", Kind::Burns),
            ("minecraft:bookshelf", Kind::Burns),
        ] {
            assert_eq!(kind(block), is, "{block}");
        }
    }
}
