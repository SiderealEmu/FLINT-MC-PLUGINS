//! How the Hearth grows. A house does not appear: first a plot is staked out and whoever it is for
//! camps beside it. Then the players bring what it takes, part by part, and it is put up block by
//! block, by its owner and by whoever lends a hand. It is one house for everybody in the world.

use crate::fights::{particles, sound};
use crate::land::{self, Built};
use flint_plugin::prelude::*;
use flint_plugin::template;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// A house round the fire.
pub struct House {
    pub name: &'static str,
    /// The quest after which its plot is staked out.
    pub after: &'static str,
    /// The quest in which it is built.
    pub quest: &'static str,
    /// Up to which height over the ground each part goes. The last goes to the top, and what
    /// stands and hangs inside belongs to it.
    pub cuts: &'static [i32],
    /// What lies ready for each part.
    pub piles: &'static [&'static str],
    /// What its builder works with.
    pub tool: &'static str,
    /// What the owner has brought along.
    pub luggage: &'static str,
}

const OAK: &str = "minecraft:oak_log[axis=x]";
const PLANKS: &str = "minecraft:spruce_planks";
const STONE: &str = "minecraft:cobblestone";
const BRICKS: &str = "minecraft:stone_bricks";

pub const HOUSES: [House; 9] = [
    House { name: "inn", after: "first_night", quest: "inn", cuts: &[0, 4], piles: &[STONE, OAK, PLANKS], tool: "minecraft:iron_axe", luggage: "minecraft:smoker[facing=south,lit=false]" },
    House { name: "forge", after: "first_night", quest: "forge", cuts: &[0, 4], piles: &[STONE, STONE, "minecraft:coal_block"], tool: "minecraft:iron_pickaxe", luggage: "minecraft:anvil[facing=west]" },
    House { name: "lodge", after: "roof", quest: "lodge", cuts: &[4], piles: &[OAK, PLANKS], tool: "minecraft:iron_axe", luggage: "minecraft:fletching_table" },
    House { name: "chapel", after: "ribbons", quest: "chapel", cuts: &[6], piles: &[BRICKS, "minecraft:glass"], tool: "minecraft:iron_shovel", luggage: "minecraft:lectern[facing=south,has_book=false,powered=false]" },
    House { name: "workshop", after: "windmill", quest: "workshop", cuts: &[4], piles: &["minecraft:bricks", "minecraft:copper_block"], tool: "minecraft:iron_pickaxe", luggage: "minecraft:crafting_table" },
    House { name: "archive", after: "library", quest: "archive", cuts: &[5], piles: &[BRICKS, "minecraft:bookshelf"], tool: "minecraft:iron_shovel", luggage: "minecraft:bookshelf" },
    House { name: "dock", after: "wreck", quest: "dock", cuts: &[8], piles: &[OAK, PLANKS], tool: "minecraft:iron_axe", luggage: "minecraft:barrel[facing=up,open=false]" },
    House { name: "ember", after: "ash_names", quest: "ember", cuts: &[3], piles: &["minecraft:blackstone", "minecraft:gold_block"], tool: "minecraft:golden_pickaxe", luggage: "minecraft:gilded_blackstone" },
    House { name: "pond", after: "regent", quest: "fishpond", cuts: &[0], piles: &["minecraft:clay", "minecraft:sand"], tool: "minecraft:iron_shovel", luggage: "minecraft:composter[level=0]" },
];

pub fn house(name: &str) -> Option<&'static House> {
    HOUSES.iter().find(|h| h.name == name)
}

impl House {
    pub fn parts(&self) -> usize {
        self.cuts.len() + 1
    }
}

/// How long a part takes whoever builds it alone, and how much of it a helping hand does.
const SECONDS: f64 = 80.0;
const HAND: f64 = 0.012;
/// How many blocks go in at a time at most, with somebody there to see it and without.
const SEEN: usize = 2;
const UNSEEN: usize = 40;
/// From how far one sees it grow.
const FAR: f64 = 72.0;

/// How far a house is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Work {
    /// For how many parts there is material.
    pub paid: usize,
    /// How many parts are done: 1.4 is the second, not quite half.
    pub done: f64,
    /// How many of its blocks are there.
    put: usize,
    /// Where one stands before it: x, y, z, and the way one looks.
    front: [f64; 4],
    /// What stands there only as long as it is being built, and the places of the pile.
    props: Vec<[i32; 3]>,
    pile: Vec<[i32; 3]>,
}

impl Work {
    pub fn front(&self, d: Dimension) -> Location {
        Location { yaw: self.front[3] as f32, ..d.at(self.front[0], self.front[1], self.front[2]) }
    }

    /// Whether a block is one of its stakes, of the luggage or of the pile.
    pub fn uses(&self, at: &BlockPos) -> bool {
        self.props.iter().chain(&self.pile).any(|p| *p == [at.x, at.y, at.z])
    }

    /// Whether there is anything to do now.
    pub fn goes_on(&self) -> bool {
        self.done < self.paid as f64
    }
}

/// What is known of a building site while the plugin runs.
struct Site {
    /// The land first: what is dug away, and what is filled up.
    ground: VecDeque<(BlockPos, String)>,
    blocks: Vec<(BlockPos, String)>,
    /// Where in `blocks` each part ends.
    ends: Vec<usize>,
    /// What had to wait because somebody stood there.
    later: Vec<(BlockPos, String)>,
    /// The last block that went in.
    last: Option<BlockPos>,
    near: bool,
    /// For how many beats only what had to wait is missing.
    waited: u32,
}

#[derive(Default)]
pub struct Works {
    sites: HashMap<String, Site>,
    /// When the last of them was begun.
    begun: Option<u64>,
}

/// Where somebody is at work now.
pub struct Toil {
    pub house: &'static House,
    /// Where they stand for it, and what they look at.
    pub stand: Location,
    pub at: Location,
}

/// What furnishes a house and holds nothing up. Of that, what hangs on something else comes last.
fn fitting(id: &str) -> Option<u8> {
    const HANGS: [&str; 15] = ["_door", "_bed", "ladder", "lantern", "candle", "_sign", "_button", "torch", "_pressure_plate", "potted_", "lever", "bell", "lily_pad", "lightning_rod", "campfire"];
    const STANDS: [&str; 15] = ["barrel", "furnace", "smoker", "cauldron", "anvil", "smithing_table", "grindstone", "crafting_table", "fletching_table", "cartography_table", "composter", "lectern", "coal_block", "copper_bulb", "redstone_lamp"];
    if HANGS.iter().any(|w| id.ends_with(w) || id.starts_with(w)) {
        Some(1)
    } else if STANDS.iter().any(|w| id.ends_with(w)) {
        Some(0)
    } else {
        None
    }
}

pub fn is_fitting(id: &str) -> bool {
    fitting(id).is_some()
}

/// The blocks of a house in the order they go in, and where each part ends.
fn plan(h: &House, b: &Built) -> Result<(Vec<(BlockPos, String)>, Vec<usize>), String> {
    let (corner, how) = b.placing().ok_or("no such building")?;
    let all = template::blocks(&format!("saga:{}", b.plan), corner, how)?;
    Ok(order(h, (b.x, b.y, b.z), all))
}

fn order(h: &House, (mx, my, mz): (i32, i32, i32), all: Vec<(BlockPos, String)>) -> (Vec<(BlockPos, String)>, Vec<usize>) {
    let last = h.parts() - 1;
    // Round and round, so that the walls rise on all sides.
    let round = |p: &BlockPos| ((p.x - mx) as f64).atan2((p.z - mz) as f64);
    type Key = (usize, u8, i32, String);
    let mut keyed: Vec<(Key, f64, (BlockPos, String))> = Vec::new();
    for (p, block) in all {
        let id = land::short(&block).to_string();
        let y = p.y - my;
        if h.name == "pond" {
            // First it is dug, from the top, and then the water comes in, from the bottom.
            let water = id == "water" || block.contains("waterlogged=true");
            if y <= 0 {
                keyed.push(((0, 0, -y, String::new()), round(&p), (p, if water { "minecraft:air".into() } else { block.clone() })));
            }
            if water {
                keyed.push(((1, 0, y, String::new()), round(&p), (p, block)));
            } else if y > 0 && id != "air" {
                keyed.push(((1, 1, y, String::new()), round(&p), (p, block)));
            }
            continue;
        }
        if matches!(id.as_str(), "air" | "cave_air" | "structure_void") {
            continue;
        }
        let key = match fitting(&id) {
            // Both halves of a door or a bed one after the other.
            Some(1) if id.ends_with("_door") => (last, 2, p.x * 1000 + p.z, id),
            Some(1) if id.ends_with("_bed") => (last, 3, 0, id),
            Some(1) => (last, 4, y, id),
            Some(k) => (last, 1 + k, y, id),
            None => (h.cuts.iter().position(|c| y <= *c).unwrap_or(last), 0, y, String::new()),
        };
        let beds = key.1 == 3;
        keyed.push((key, if beds { (p.x * 1000 + p.z) as f64 } else { round(&p) }, (p, block)));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let ends = (0..h.parts()).map(|k| keyed.iter().filter(|b| b.0.0 <= k).count()).collect();
    (keyed.into_iter().map(|b| b.2).collect(), ends)
}

/// What a block sounds like as it is put down.
fn knock(id: &str) -> &'static str {
    if id.contains("glass") {
        "minecraft:block.glass.place"
    } else if ["log", "planks", "stairs", "wood", "fence", "slab", "shelf", "barrel", "stem"].iter().any(|w| id.contains(w)) {
        "minecraft:block.wood.place"
    } else if id.contains("water") {
        "minecraft:item.bucket.empty"
    } else if id.contains("copper") || id.contains("iron") || id.contains("gold") {
        "minecraft:block.copper.place"
    } else if id == "air" || ["dirt", "sand", "gravel", "clay", "grass"].iter().any(|w| id.contains(w)) {
        "minecraft:block.gravel.break"
    } else {
        "minecraft:block.stone.place"
    }
}

fn pos(d: Dimension, at: &[i32; 3]) -> BlockPos {
    d.block(at[0], at[1], at[2])
}

impl Works {
    /// Stakes out a plot. The land there must be loaded.
    pub fn stake(&mut self, h: &House, b: &Built) -> Work {
        let d = b.dim();
        let (from, to) = b.bounds();
        let mut w = Work::default();
        let mut set = |x: i32, z: i32, up: &[&str]| {
            let Some(g) = land::ground(d, x, z) else { return };
            for (k, block) in up.iter().enumerate() {
                let at = d.block(x, g.y + 1 + k as i32, z);
                let there = server::get_block(at);
                if !land::above_ground(land::short(&there)) || server::set_block(at, block).is_err() {
                    return;
                }
                w.props.push([at.x, at.y, at.z]);
            }
        };
        const STAKE: &str = "minecraft:oak_fence";
        for x in from.x..=to.x {
            for z in from.z..=to.z {
                let (ex, ez) = (x == from.x || x == to.x, z == from.z || z == to.z);
                if ex && ez {
                    set(x, z, &[STAKE, "minecraft:torch"]);
                } else if ex && (z - from.z) % 3 == 0 || ez && (x - from.x) % 3 == 0 {
                    set(x, z, &[STAKE]);
                }
            }
        }
        // Whoever it is for has put their things down beside where the door will be.
        let front = b.front();
        let beside = |right: f64, forth: f64| crate::shows::put(&front, right, 0.0, forth).block();
        for (right, block) in [(2.0, h.luggage), (3.0, "minecraft:barrel[facing=up,open=false]")] {
            let at = beside(right, 0.0);
            set(at.x, at.z, &[block]);
        }
        for right in [-2.0, -3.0] {
            let at = beside(right, 0.0);
            if let Some(g) = land::ground(d, at.x, at.z) {
                w.pile.push([at.x, g.y + 1, at.z]);
            }
        }
        w.pile.extend(w.pile.clone().iter().map(|p| [p[0], p[1] + 1, p[2]]));
        let l = land::footing(&front, 9).unwrap_or(front);
        w.front = [l.x, l.y, l.z, l.yaw as f64];
        w
    }

    /// Goes on with one house. Every beat. True: it is finished.
    pub fn beat(&mut self, h: &House, b: &Built, w: &mut Work, players: &[Player], seconds: f64) -> bool {
        if w.goes_on() {
            w.done = (w.done + seconds / SECONDS).min(w.paid as f64);
        }
        if w.done == 0.0 {
            return false;
        }
        let d = b.dim();
        let near = players.iter().any(|p| p.location.dimension == d && land::flat(&p.location, &b.middle()) < FAR);
        if !self.sites.contains_key(h.name) {
            // (One house a tick: reading its plan and its land takes a while.)
            if self.begun == Some(server::current_tick()) || !b.is_loaded() {
                return false;
            }
            self.begun = Some(server::current_tick());
            let (blocks, ends) = match plan(h, b) {
                Ok(p) => p,
                Err(e) => {
                    flint_plugin::log(flint_plugin::LogLevel::Error, &format!("{} cannot be built: {e}", h.name));
                    return true;
                }
            };
            // What was put up may have been lost with a server that was killed.
            let there = blocks.iter().take(w.put).filter(|(p, block)| land::short(&server::get_block(*p)) == land::short(block)).count();
            if there * 2 < w.put {
                w.put = 0;
            }
            let ground = if w.put == 0 { ground(h, b) } else { VecDeque::new() };
            self.sites.insert(h.name.into(), Site { ground, blocks, ends, later: Vec::new(), last: None, near, waited: 0 });
        }
        let Some(s) = self.sites.get_mut(h.name) else { return false };
        s.near = near;
        if !near && !b.is_loaded() {
            return false;
        }
        let mut left = if near { SEEN } else { UNSEEN };
        // Digging goes quicker than building.
        for _ in 0..left * 3 {
            let Some((at, block)) = s.ground.pop_front() else { break };
            let was = server::get_block(at);
            if server::set_block(at, &block).is_ok() && near && s.ground.len().is_multiple_of(4) {
                sound(knock(land::short(if block == "minecraft:air" { &was } else { &block })), at.center(), 0.7, 0.9);
            }
            s.last = Some(at);
            left = 0;
        }
        let k = (w.done as usize).min(h.parts() - 1);
        let from = if k == 0 { 0 } else { s.ends[k - 1] };
        let to = from + ((s.ends[k] - from) as f64 * (w.done - k as f64)).round() as usize;
        let stood = |at: &BlockPos| players.iter().any(|p| p.location.dimension == d && p.location.x.floor() as i32 == at.x && p.location.z.floor() as i32 == at.z && (at.y == p.location.y.floor() as i32 || at.y == (p.location.y + 1.0).floor() as i32));
        while left > 0 && w.put < to.min(s.blocks.len()) {
            let (at, block) = s.blocks[w.put].clone();
            w.put += 1;
            let id = land::short(&block);
            if id != "air" && id != "water" && stood(&at) {
                s.later.push((at, block));
                continue;
            }
            let _ = server::set_block(at, &block);
            s.last = Some(at);
            if near {
                sound(knock(id), at.center(), 0.9, 0.85);
                particles("minecraft:poof", at.center(), 2, 0.3, 0.01);
            }
            // Never half a door.
            if !id.ends_with("_door") && !id.ends_with("_bed") {
                left -= 1;
            }
        }
        s.waited = if w.put >= s.blocks.len() { s.waited + 1 } else { 0 };
        // (Whoever stands there for ever has it built round them.)
        if let Some(i) = s.later.iter().position(|(at, _)| !stood(at) || s.waited > 200) {
            let (at, block) = s.later.remove(i);
            let _ = server::set_block(at, &block);
        }
        let over = w.done >= h.parts() as f64 && w.put >= s.blocks.len() && s.later.is_empty() && s.ground.is_empty();
        if over {
            self.sites.remove(h.name);
            clear_props(b, w);
            let (from, to) = b.bounds();
            land::whiten(d, (from.x, from.z), (to.x, to.z), &|_, _| true);
            // What the signs say, what the chests hold, and whatever was knocked off.
            if let Err(e) = b.place() {
                flint_plugin::log(flint_plugin::LogLevel::Warn, &format!("{} is not quite finished: {e}", h.name));
            }
        }
        over
    }

    /// How much lies on the pile. Once a second.
    pub fn stack(&self, h: &House, b: &Built, w: &Work) {
        if !b.is_loaded() {
            return;
        }
        let left = w.paid as f64 - w.done;
        let k = (w.done as usize).min(h.parts() - 1);
        for (i, at) in w.pile.iter().enumerate() {
            let at = pos(b.dim(), at);
            let there = server::get_block(at);
            let lies = h.piles.iter().any(|p| land::short(p) == land::short(&there));
            if (i as f64) < left * 4.0 {
                if !lies && land::above_ground(land::short(&there)) {
                    let _ = server::set_block(at, h.piles[k]);
                }
            } else if lies {
                let _ = server::set_block(at, "minecraft:air");
            }
        }
    }

    /// How much of a part is there, in hundredths.
    pub fn percent(&self, h: &House, w: &Work, part: usize) -> u32 {
        let mut done = w.done;
        if let Some(s) = self.sites.get(h.name) {
            let k = s.ends.iter().filter(|e| **e <= w.put).count().min(h.parts() - 1);
            let from = if k == 0 { 0 } else { s.ends[k - 1] };
            let put = if s.ground.is_empty() { k as f64 + (w.put - from) as f64 / (s.ends[k] - from).max(1) as f64 } else { 0.0 };
            done = done.min(put);
        }
        let n = ((done - part as f64 + 1.0).clamp(0.0, 1.0) * 100.0 + 0.001) as u32;
        // The very last of it is done when all is.
        if part >= h.parts() { n.min(99) } else { n }
    }

    /// Where its builder is at work, if a player is there to see it.
    pub fn toil(&self, h: &'static House, b: &Built, w: &Work) -> Option<Toil> {
        let s = self.sites.get(h.name).filter(|s| s.near)?;
        let at = s.last.filter(|_| w.goes_on() || w.put < *s.ends.last().unwrap_or(&0))?;
        let (from, to) = b.bounds();
        // The nearest place outside.
        let (x, z) = (at.x.clamp(from.x, to.x), at.z.clamp(from.z, to.z));
        let sides = [(x - from.x, (from.x - 2, z)), (to.x - x, (to.x + 2, z)), (z - from.z, (x, from.z - 2)), (to.z - z, (x, to.z + 2))];
        let (x, z) = sides.into_iter().min_by_key(|s| s.0)?.1;
        let l = b.dim().at(x as f64 + 0.5, b.y as f64 + 1.0, z as f64 + 0.5);
        Some(Toil { house: h, stand: land::footing(&l, 9)?, at: at.center() })
    }

    pub fn forget(&mut self) {
        self.sites.clear();
    }
}

/// Somebody lends a hand. False: there is nothing to do.
pub fn lend(w: &mut Work) -> bool {
    if !w.goes_on() {
        return false;
    }
    w.done = (w.done + HAND).min(w.paid as f64);
    true
}

/// Takes away the stakes, the luggage and the pile.
pub fn clear_props(b: &Built, w: &Work) {
    for at in w.props.iter().rev().chain(w.pile.iter().rev()).map(|p| pos(b.dim(), p)) {
        let _ = server::set_block(at, "minecraft:air");
    }
}

/// How many of a house's blocks are not there, whatever state they are in.
pub fn missing(b: &Built) -> usize {
    let all = b.placing().and_then(|(at, how)| template::blocks(&format!("saga:{}", b.plan), at, how).ok()).unwrap_or_default();
    all.iter().filter(|(p, block)| !land::open(block) && land::short(&server::get_block(*p)) != land::short(block)).count()
}

/// What has to be dug away, from the top, and filled up, from the bottom, before a floor can lie.
fn ground(h: &House, b: &Built) -> VecDeque<(BlockPos, String)> {
    let mut dig = Vec::new();
    let mut tops = HashMap::new();
    for at in b.above() {
        if at.y > *tops.entry((at.x, at.z)).or_insert_with(|| server::highest_block(at.dimension, at.x, at.z).unwrap_or(i32::MAX)) {
            continue;
        }
        let there = server::get_block(at);
        if !matches!(land::short(&there), "air" | "cave_air") {
            dig.push((at, "minecraft:air".to_string()));
        }
    }
    dig.sort_by_key(|(p, _)| (-p.y, p.x, p.z));
    let mut fill = if h.name == "pond" { Vec::new() } else { b.footings() };
    fill.sort_by_key(|(p, _)| (p.y, p.x, p.z));
    dig.into_iter().chain(fill).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_house_goes_up_from_the_ground() {
        let at = |x, y, z| Dimension::Overworld.block(x, y, z);
        let b = |x, y, z, id: &str| (at(x, y, z), format!("minecraft:{id}"));
        let all = vec![b(0, 72, 0, "spruce_stairs[facing=north]"), b(0, 65, 0, "oak_door[half=upper]"), b(3, 66, 0, "wall_torch"), b(0, 64, 0, "oak_door[half=lower]"), b(1, 66, 0, "stone"), b(2, 63, 0, "cobblestone"), b(1, 64, 0, "stone"), b(2, 64, 0, "barrel"), b(2, 65, 0, "air")];
        let (blocks, ends) = order(house("inn").unwrap(), (0, 63, 0), all);
        let ids: Vec<&str> = blocks.iter().map(|b| land::short(&b.1)).collect();
        assert_eq!(ids, ["cobblestone", "stone", "stone", "spruce_stairs", "barrel", "oak_door", "oak_door", "wall_torch"]);
        assert_eq!(ends, [1, 3, 8]);
    }

    #[test]
    fn the_pond_is_dug_before_it_fills() {
        let at = |x, y, z| Dimension::Overworld.block(x, y, z);
        let all = vec![(at(0, 61, 0), "minecraft:water[level=0]".to_string()), (at(0, 63, 0), "minecraft:water[level=0]".to_string()), (at(0, 60, 0), "minecraft:clay".to_string()), (at(1, 64, 0), "minecraft:lily_pad".to_string())];
        let (blocks, ends) = order(house("pond").unwrap(), (0, 63, 0), all);
        let told: Vec<(i32, &str)> = blocks.iter().map(|b| (b.0.y, land::short(&b.1))).collect();
        assert_eq!(told, [(63, "air"), (61, "air"), (60, "clay"), (61, "water"), (63, "water"), (64, "lily_pad")]);
        assert_eq!(ends, [3, 6]);
    }

    #[test]
    fn nothing_grows_without_material() {
        let mut w = Work::default();
        assert!(!lend(&mut w));
        w.paid = 1;
        assert!(lend(&mut w) && w.goes_on());
        w.done = 0.999;
        assert!(lend(&mut w) && !w.goes_on() && w.done == 1.0);
        for h in &HOUSES {
            assert_eq!(h.piles.len(), h.parts(), "{}", h.name);
        }
    }
}
