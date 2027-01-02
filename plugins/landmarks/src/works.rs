//! What moves in some places: clocks, mills and wheels that run on the Create plugin, and
//! airships that Skywright flies.
//!
//! The buildings are made of the game's own blocks, so that they are whole on a server
//! without those plugins. Each thing that can move has an unseen marker in it, which says
//! which one it is and which way the building was turned. When the land around a marker is
//! there and so is the plugin, its blocks go in, the plugin is told of them (`create:adopt`,
//! `skywright:cast_off`), and the marker goes. If the plugin comes to the server later, the
//! markers of the places that exist by then are still waiting.

use crate::config::Moving;
use crate::engines::WORKS;
use crate::rng::Rng;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log};

type Cell = (i32, i32, i32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Needs {
    Create,
    Skywright,
}

impl Needs {
    fn plugin(self) -> &'static str {
        match self {
            Needs::Create => "create",
            Needs::Skywright => "skywright",
        }
    }
}

/// Places in it are counted from the marker, as the building was drawn.
pub struct Work {
    pub id: &'static str,
    pub needs: Needs,
    /// Blocks of the other plugin and where they go.
    pub parts: &'static [(&'static str, &'static [Cell])],
    /// Boxes whose blocks hold together.
    pub glue: &'static [(Cell, Cell)],
    /// The building's own blocks in those boxes.
    pub held: &'static [(&'static str, &'static [Cell])],
    /// Windmills that are set going.
    pub start: &'static [Cell],
    /// Chests that get some parts of the other plugin's.
    pub gifts: &'static [Cell],
    pub voyage: Option<Voyage>,
}

pub struct Voyage {
    pub helm: Cell,
    pub name: &'static str,
    /// Where the middle of the helm goes, and how many ticks it waits there.
    pub legs: &'static [(f64, f64, f64, u32)],
    /// The box she needs for herself at home.
    pub room: (Cell, Cell),
}

/// Every marker has this, and one more with the id of its work after it.
const TAG: &str = "landmarks.work";
/// Fuel for a quarter of an hour, once somebody steers a ship.
const FUEL: u32 = 4_800;
/// How far a ship may reach from her helm: that much land must be there when she leaves.
const SHIP: i32 = 24;
/// Create's things that a chest may get, and how many at most.
const GIFTS: &[(&str, u8)] =
    &[("create:cogwheel", 8), ("create:large_cogwheel", 4), ("create:shaft", 12), ("create:andesite_alloy", 12), ("create:brass_ingot", 6), ("create:gearbox", 3), ("create:wrench", 1), ("create:goggles", 1), ("create:clockwork_bearing", 1), ("create:super_glue", 1), ("create:precision_mechanism", 1)];

/// How a building was turned: quarters clockwise seen from above.
fn quarters(yaw: f32) -> i32 {
    (yaw / 90.0).round() as i32
}

fn turned((x, y, z): Cell, q: i32) -> Cell {
    match q.rem_euclid(4) {
        0 => (x, y, z),
        1 => (-z, y, x),
        2 => (-x, y, -z),
        _ => (z, y, -x),
    }
}

/// The same for a point, counted from the middle of the marker's block.
fn turned_point((x, z): (f64, f64), q: i32) -> (f64, f64) {
    match q.rem_euclid(4) {
        0 => (x, z),
        1 => (-z, x),
        2 => (-x, -z),
        _ => (z, -x),
    }
}

/// A block's state turned with its building: which way it faces and lies.
fn turned_block(block: &str, q: i32) -> String {
    const ROUND: [&str; 4] = ["north", "east", "south", "west"];
    let Some((id, rest)) = block.split_once('[') else { return block.to_string() };
    let props: Vec<String> = rest
        .trim_end_matches(']')
        .split(',')
        .map(|kv| match kv.split_once('=') {
            Some(("facing", way)) => match ROUND.iter().position(|r| *r == way) {
                Some(i) => format!("facing={}", ROUND[(i as i32 + q).rem_euclid(4) as usize]),
                None => kv.to_string(),
            },
            Some(("axis", "x")) if q % 2 != 0 => "axis=z".into(),
            Some(("axis", "z")) if q % 2 != 0 => "axis=x".into(),
            _ => kv.to_string(),
        })
        .collect();
    format!("{id}[{}]", props.join(","))
}

/// Whether a block is part of a tree that grew by itself.
fn of_a_tree(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block).trim_start_matches("minecraft:");
    id.ends_with("_leaves") || (id.ends_with("_log") && !id.starts_with("stripped_")) || matches!(id, "vine" | "bee_nest" | "cocoa")
}

/// The work a marker stands for, from its data.
fn named(data: &str) -> Option<&'static Work> {
    let id = data.split(&format!("{TAG}.")).nth(1)?.split('"').next()?;
    WORKS.iter().find(|w| w.id == id)
}

pub struct Works {
    /// Land came into play since the markers were last looked for.
    pub fresh: bool,
    /// The last look was for new land. A selector finds nobody in the tick in which their land
    /// comes, so there is one more look after it.
    again: bool,
}

impl Works {
    pub fn new() -> Works {
        Works { fresh: true, again: false }
    }

    /// Looks for markers whose time has come. Cheap when there is no new land.
    pub fn look(&mut self, on: &Moving, rng: &mut Rng) {
        let fresh = std::mem::take(&mut self.fresh);
        if !std::mem::replace(&mut self.again, fresh) && !fresh {
            return;
        }
        let running: Vec<String> = server::plugins().into_iter().map(|p| p.id).collect();
        let there = |n: Needs| {
            let wanted = match n {
                Needs::Create => on.create,
                Needs::Skywright => on.skywright,
            };
            wanted && running.iter().any(|p| p == n.plugin())
        };
        if !there(Needs::Create) && !there(Needs::Skywright) {
            return;
        }
        // By their kind: a list of all that lives there takes the longer, the more does. (Not by
        // their tag as well: up to API 0.158 Flint may then find nobody, with few players online.)
        let markers = match server::select("@e[type=minecraft:marker]", Location::new(0.0, 0.0, 0.0), None) {
            Ok(found) => found,
            Err(why) => return log(LogLevel::Warn, &format!("the places that move cannot be looked for: {why}")),
        };
        for e in markers.iter().filter(|e| e.location.dimension == Dimension::Overworld) {
            let Some(work) = server::entity_data(e.id).as_deref().and_then(named) else { continue };
            if !there(work.needs) {
                continue;
            }
            let site = Site { work, at: e.location.block(), q: quarters(e.location.yaw) };
            if !site.is_there() {
                // The rest of it comes with the chunks that are still being made.
                self.fresh = true;
                continue;
            }
            match site.build(rng) {
                Ok(()) => drop(server::remove_entity(e.id)),
                Err(why) => {
                    log(LogLevel::Warn, &format!("{} at {} {} {} stays as it is: {why}", work.id, site.at.x, site.at.y, site.at.z));
                    server::remove_entity(e.id);
                }
            }
        }
    }
}

/// Whether a block of the world is that block, whatever else its state says.
fn is(here: &str, wanted: &str) -> bool {
    let (id, props) = wanted.split_once('[').unwrap_or((wanted, ""));
    let (here, state) = here.split_once('[').unwrap_or((here, ""));
    let state: Vec<&str> = state.trim_end_matches(']').split(',').collect();
    id == here && props.trim_end_matches(']').split(',').filter(|p| !p.is_empty()).all(|p| state.contains(&p))
}

/// What grows or falls there by itself.
fn of_nature(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    matches!(id, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:vine" | "minecraft:snow" | "minecraft:water" | "minecraft:fire")
}

/// What a bearing at `p`, which shows as `block`, takes along: the boxes in front of it.
fn in_front((a, b): (BlockPos, BlockPos), p: BlockPos, block: &str) -> bool {
    /// The hands of a clock go one before the other.
    const FAR: i32 = 2;
    let way = [("north", (0, 0, -1)), ("south", (0, 0, 1)), ("west", (-1, 0, 0)), ("east", (1, 0, 0)), ("up", (0, 1, 0))];
    let Some((_, (x, y, z))) = way.into_iter().find(|(w, _)| is(block, &format!("{}[facing={w}]", block.split('[').next().unwrap_or(block)))) else { return false };
    let within = |a: i32, b: i32, v: i32| (a.min(b)..=a.max(b)).contains(&v);
    (1..=FAR).any(|n| within(a.x, b.x, p.x + x * n) && within(a.y, b.y, p.y + y * n) && within(a.z, b.z, p.z + z * n))
}

/// Create asks whose bearing that is, as an older version of it lost the glue of what it turns
/// (plugins/create/README.md, "Machines that another plugin builds"). None while the land of the
/// place is not all there: it asks again.
pub fn mend(asked: &str) -> Option<String> {
    let mut lines = asked.lines();
    let dim = lines.next()?;
    let n: Vec<i32> = lines.next()?.strip_prefix("bearing ")?.split(' ').filter_map(|w| w.parse().ok()).collect();
    let &[x, y, z] = &n[..] else { return None };
    let p = BlockPos::new(x, y, z);
    let mut text = format!("{dim}\nbearing {x} {y} {z}");
    if dim != "in 0" {
        return Some(text);
    }
    let block = server::get_block(p);
    let mut sites: Vec<(usize, Site)> = Vec::new();
    for work in WORKS.iter().filter(|w| !w.glue.is_empty()) {
        for (part, at) in work.parts.iter().filter(|(b, _)| b.contains("bearing[")) {
            for q in (0..4).filter(|q| is(&block, &turned_block(part, *q))) {
                for c in *at {
                    let (x, y, z) = turned(*c, q);
                    let site = Site { work, at: p.offset(-x, -y, -z), q };
                    if let Some(odd) = site.odd() {
                        sites.push((odd, site));
                    }
                }
            }
        }
    }
    if let Some((_, site)) = sites.into_iter().min_by_key(|s| s.0) {
        if !site.is_there() {
            return None;
        }
        let glue: Vec<(BlockPos, BlockPos)> = site.work.glue.iter().map(|(a, b)| (site.block(*a), site.block(*b))).filter(|g| in_front(*g, p, &block)).collect();
        if glue.iter().all(|g| site.untouched(*g)) {
            for (a, b) in glue {
                text += &format!("\nglue {} {} {} {} {} {}", a.x, a.y, a.z, b.x, b.y, b.z);
            }
        }
    }
    Some(text)
}

/// A work in the world.
struct Site {
    work: &'static Work,
    at: BlockPos,
    q: i32,
}

impl Site {
    fn block(&self, c: Cell) -> BlockPos {
        let (x, y, z) = turned(c, self.q);
        self.at.offset(x, y, z)
    }

    /// Whether all the land it stands on is loaded.
    fn is_there(&self) -> bool {
        let cells = self.work.parts.iter().flat_map(|(_, at)| at.iter().copied()).chain(self.work.glue.iter().flat_map(|(a, b)| [*a, *b]));
        let hull = self.work.voyage.iter().flat_map(|v| [(-SHIP, -SHIP), (-SHIP, SHIP), (SHIP, -SHIP), (SHIP, SHIP), (0, 0)].map(|(x, z)| (v.helm.0 + x, v.helm.1, v.helm.2 + z)));
        let mut chunks: Vec<(i32, i32)> = cells.chain(hull).map(|c| self.block(c)).map(|p| (p.x >> 4, p.z >> 4)).collect();
        chunks.sort_unstable();
        chunks.dedup();
        chunks.iter().all(|(x, z)| server::is_loaded(BlockPos::new(x << 4, self.at.y, z << 4)))
    }

    /// How many of its parts are not where they belong, as far as the land is there. None if that
    /// is so many that this is not the place.
    fn odd(&self) -> Option<usize> {
        let most = self.work.parts.iter().map(|(_, at)| at.len()).sum::<usize>() / 4;
        let mut odd = 0;
        for (block, at) in self.work.parts {
            let block = turned_block(block, self.q);
            for c in *at {
                let p = self.block(*c);
                odd += usize::from(server::is_loaded(p) && !is(&server::get_block(p), &block));
                if odd > most {
                    return None;
                }
            }
        }
        Some(odd)
    }

    /// Whether nothing stands in a box but what the building had there. (Some of it may be
    /// missing, or turn.)
    fn untouched(&self, (a, b): (BlockPos, BlockPos)) -> bool {
        let held: std::collections::HashMap<BlockPos, &str> = self.work.held.iter().flat_map(|(block, at)| at.iter().map(move |c| (self.block(*c), *block))).collect();
        (a.x.min(b.x)..=a.x.max(b.x)).all(|x| {
            (a.y.min(b.y)..=a.y.max(b.y)).all(|y| {
                (a.z.min(b.z)..=a.z.max(b.z)).all(|z| {
                    let p = BlockPos::new(x, y, z);
                    let here = server::get_block(p);
                    of_nature(&here) || held.get(&p).is_some_and(|b| is(&here, b))
                })
            })
        })
    }

    fn build(&self, rng: &mut Rng) -> Result<(), String> {
        let blocks: Vec<(String, BlockPos)> = self.work.parts.iter().flat_map(|(block, at)| at.iter().map(|c| (turned_block(block, self.q), self.block(*c)))).collect();
        // All or nothing: another version of the plugin may lack a block.
        for (block, _) in &blocks {
            if server::get_block_info(block).is_none() {
                return Err(format!("there is no {block}"));
            }
        }
        if let Some(v) = &self.work.voyage {
            self.clear(v.room);
        }
        for (block, at) in &blocks {
            server::set_block(*at, block)?;
        }
        match self.work.needs {
            Needs::Create => {
                for at in self.work.gifts {
                    self.give(self.block(*at), rng);
                }
                server::publish("create:adopt", &self.machine(&blocks));
            }
            Needs::Skywright => {
                if let Some(v) = &self.work.voyage {
                    server::publish("skywright:cast_off", &self.orders(v));
                }
            }
        }
        Ok(())
    }

    /// Trees are planted after the buildings stand, and may have grown into a ship.
    fn clear(&self, (a, b): (Cell, Cell)) {
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                for z in a.2..=b.2 {
                    let at = self.block((x, y, z));
                    if of_a_tree(&server::get_block(at)) {
                        let _ = server::set_block(at, "minecraft:air");
                    }
                }
            }
        }
    }

    /// What Create is told (plugins/create/README.md, "Machines that another plugin builds").
    fn machine(&self, blocks: &[(String, BlockPos)]) -> String {
        let say = |p: BlockPos| format!("{} {} {}", p.x, p.y, p.z);
        let mut text = String::from("in 0");
        for (a, b) in self.work.glue {
            text += &format!("\nglue {} {}", say(self.block(*a)), say(self.block(*b)));
        }
        for (_, at) in blocks {
            text += &format!("\npart {}", say(*at));
        }
        for at in self.work.start {
            text += &format!("\nstart {}", say(self.block(*at)));
        }
        text
    }

    /// What Skywright is told (plugins/skywright/README.md, "Ships of other plugins").
    fn orders(&self, v: &Voyage) -> String {
        let helm = self.block(v.helm);
        let mut text = format!("ship 0 {} {} {}\nname {}\nfuel {FUEL}", helm.x, helm.y, helm.z, v.name);
        for (x, y, z, wait) in v.legs {
            let (dx, dz) = turned_point((x - 0.5, z - 0.5), self.q);
            text += &format!("\ngo {:.2} {:.2} {:.2} {wait}", self.at.x as f64 + 0.5 + dx, self.at.y as f64 + y, self.at.z as f64 + 0.5 + dz);
        }
        text
    }

    fn give(&self, at: BlockPos, rng: &mut Rng) {
        for _ in 0..3 {
            let Some(&(item, most)) = rng.pick(GIFTS) else { return };
            let _ = server::insert_item(at, &ItemStack::new(item, rng.between(1, most).into()), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_trees_are_cleared_away() {
        for b in ["minecraft:oak_leaves[distance=1]", "minecraft:oak_log[axis=y]", "minecraft:vine[up=true]"] {
            assert!(of_a_tree(b), "{b}");
        }
        for b in ["minecraft:stripped_dark_oak_log[axis=y]", "minecraft:air", "minecraft:cave_vines_plant[berries=true]", "minecraft:oak_planks"] {
            assert!(!of_a_tree(b), "{b}");
        }
    }

    #[test]
    fn blocks_turn_with_their_building() {
        assert_eq!(turned_block("create:shaft[axis=x]", 1), "create:shaft[axis=z]");
        assert_eq!(turned_block("create:shaft[axis=y]", 1), "create:shaft[axis=y]");
        assert_eq!(turned_block("create:clockwork_bearing[facing=south]", 1), "create:clockwork_bearing[facing=west]");
        assert_eq!(turned_block("create:mechanical_bearing[facing=up]", 3), "create:mechanical_bearing[facing=up]");
        assert_eq!(turned_block("create:millstone", 2), "create:millstone");
        // North of the marker is east of it after a quarter.
        assert_eq!(turned((0, 5, -3), 1), (3, 5, 0));
        assert_eq!(turned_point((0.0, -3.0), 1), (3.0, 0.0));
        for q in 0..4 {
            assert_eq!(turned(turned((4, 1, 7), q), -q), (4, 1, 7));
        }
        assert_eq!((quarters(0.0), quarters(90.0).rem_euclid(4), quarters(-90.0).rem_euclid(4), quarters(-180.0).rem_euclid(4)), (0, 1, 3, 2));
    }

    #[test]
    fn a_block_is_known_whatever_else_its_state_says() {
        assert!(is("create:shaft[axis=x,turning=still]", "create:shaft[axis=x]") && is("minecraft:gold_block", "minecraft:gold_block"));
        assert!(!is("create:shaft[axis=y,turning=still]", "create:shaft[axis=x]") && !is("create:shaft", "create:shaft[axis=x]") && !is("create:cogwheel[axis=x]", "create:shaft[axis=x]"));
    }

    #[test]
    fn a_bearing_has_its_own_glue_and_no_other() {
        for w in WORKS.iter().filter(|w| !w.glue.is_empty()) {
            let site = Site { work: w, at: BlockPos::new(100, 64, -7), q: 1 };
            for (b, at) in w.parts.iter().filter(|(b, _)| b.contains("bearing[")) {
                for c in *at {
                    let n = w.glue.iter().filter(|(a, z)| in_front((site.block(*a), site.block(*z)), site.block(*c), &turned_block(b, 1))).count();
                    assert_eq!(n, if b.contains("clockwork") { 2 } else { 1 }, "{} {b}", w.id);
                }
            }
            // All that is glued is known.
            assert!(!w.held.is_empty(), "{}", w.id);
        }
    }

    #[test]
    fn markers_say_what_they_are() {
        for w in WORKS {
            assert_eq!(named(&format!("{{Tags:[\"{TAG}\",\"{TAG}.{}\"],id:\"minecraft:marker\"}}", w.id)).map(|w| w.id), Some(w.id));
        }
        assert!(named("{Tags:[\"landmarks.work\"]}").is_none());
        assert!(named("{id:\"minecraft:marker\"}").is_none());
    }

    #[test]
    fn works_are_whole() {
        assert!(WORKS.iter().any(|w| w.needs == Needs::Create) && WORKS.iter().any(|w| w.voyage.is_some()));
        for w in WORKS {
            assert!(crate::places::named(w.id.split('.').next().unwrap()).is_some(), "{}", w.id);
            assert_eq!(w.voyage.is_some(), w.needs == Needs::Skywright, "{}", w.id);
            for (block, at) in w.parts {
                assert!(!at.is_empty() && (block.starts_with(w.needs.plugin()) || *block == "minecraft:air"), "{} {block}", w.id);
            }
            if let Some(v) = &w.voyage {
                let helm = w.parts.iter().find(|(b, _)| b.starts_with("skywright:helm")).unwrap().1;
                assert_eq!(helm, [v.helm], "{}", w.id);
                assert!(v.legs.len() < 64);
            }
        }
    }
}
