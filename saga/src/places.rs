//! Where in the world the places of the story are: the nearest of each kind to the Hearth,
//! or, when that is too far, one the plugin has built in land where nobody has been.

use crate::config::Config;
use crate::taken::{self, Taken};
use flint_plugin::prelude::*;
use flint_plugin::{ChunkPos, LogLevel, log, storage};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// Places that lie under the ground, so that who stands above them is not there yet.
const UNDER: [&str; 13] = ["buried_library", "old_station", "echo_vault", "deep_forge", "deep_hold", "titans_tomb", "miners_refuge", "mushroom_hollow", "crystal_shrine", "spider_nest", "smugglers_vault", "trial_chambers", "deepdelve"];
/// Places of Landmarks that need the sea.
const SEA: [&str; 8] = ["ghost_galleon", "sunken_cathedral", "drowned_statue", "diving_bell", "coral_court", "frozen_ship", "lighthouse", "fishers_dock"];

fn at_sea(id: &str) -> bool {
    id.starts_with("fathoms:") || SEA.contains(&name_of(id))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found {
    At(BlockPos),
    /// The world has none, and none could be built.
    None,
}

enum Step {
    /// Has land made ready: which try it is.
    Build { tries: usize, held: Vec<ChunkPos>, at: BlockPos, since: u64, far: Option<BlockPos> },
}

#[derive(Default)]
pub struct Places {
    pub known: BTreeMap<String, Found>,
    waiting: VecDeque<String>,
    asked: HashMap<u32, (String, bool)>,
    /// One is built at a time.
    building: Option<(String, Step)>,
    to_build: VecDeque<(String, Option<BlockPos>)>,
    sea: Option<BlockPos>,
}

pub fn name_of(id: &str) -> &str {
    id.split_once(':').map_or(id, |p| p.1)
}

pub fn name_of_plugin(id: &str) -> &str {
    id.split_once(':').map_or("minecraft", |p| p.0)
}

pub fn under(id: &str) -> bool {
    UNDER.contains(&name_of(id))
}

/// What the game calls it: some of them are a whole family of structures.
pub fn structure(id: &str) -> String {
    match id.split_once(':') {
        Some(("minecraft", "village")) | Some(("caldera", "volcano")) => format!("#{id}"),
        // A kind of village, whatever its size.
        Some(("townsfolk", kind)) if !kind.contains('_') => format!("#{id}"),
        _ => id.into(),
    }
}

/// Places that are taken where they are, however far that is: too large to be built in between, or
/// at home only in their own land.
fn wild(id: &str) -> bool {
    matches!(name_of_plugin(id), "minecraft" | "townsfolk" | "caldera")
}

/// The dimension a kind of place is in.
pub fn dimension_of(id: &str) -> Dimension {
    match id.split_once(':') {
        Some(("emberdeep", _)) | Some(("minecraft", "fortress" | "bastion_remnant")) => Dimension::Nether,
        Some(("lastlight", _)) | Some(("minecraft", "end_city")) => Dimension::TheEnd,
        _ => Dimension::Overworld,
    }
}

fn write(at: &BlockPos) -> String {
    format!("{} {} {} {}", dims::code(at.dimension), at.x, at.y, at.z)
}

fn read(text: &str) -> Option<Found> {
    if text == "none" {
        return Some(Found::None);
    }
    let mut w = text.split(' ').map(|n| n.parse::<i32>().ok());
    let d = dims::from_code(w.next()?? as u8);
    Some(Found::At(BlockPos::in_dimension(d, w.next()??, w.next()??, w.next()??)))
}

impl Places {
    pub fn load() -> Places {
        let known = storage::keys("place/").into_iter().filter_map(|k| Some((k["place/".len()..].to_string(), read(&storage::get(&k)?)?))).collect();
        Places { known, ..Places::default() }
    }

    pub fn at(&self, id: &str) -> Option<BlockPos> {
        match self.known.get(id) {
            Some(Found::At(p)) => Some(*p),
            _ => None,
        }
    }

    pub fn gone(&self) -> HashSet<String> {
        self.known.iter().filter(|(_, f)| **f == Found::None).map(|(id, _)| id.clone()).collect()
    }

    pub fn set(&mut self, id: &str, found: Found) {
        let text = match &found {
            Found::At(p) => write(p),
            Found::None => "none".into(),
        };
        if let Err(e) = storage::set(&format!("place/{id}"), text) {
            log(LogLevel::Warn, &format!("where {id} is cannot be saved: {e}"));
        }
        self.known.insert(id.into(), found);
    }

    /// All that was found was in another world. What has been asked goes unanswered.
    pub fn forget(&mut self) {
        if let Some((_, Step::Build { held, .. })) = &self.building {
            server::release_chunks(held);
        }
        for id in self.known.keys() {
            storage::delete(&format!("place/{id}"));
        }
        *self = Places::default();
    }

    /// Somebody has to go there: find out where it is.
    pub fn want(&mut self, id: &str) {
        let busy = self.waiting.iter().any(|w| w == id) || self.asked.values().any(|a| a.0 == id) || self.to_build.iter().any(|b| b.0 == id) || self.building.as_ref().is_some_and(|b| b.0 == id);
        if !self.known.contains_key(id) && !busy {
            self.waiting.push_back(id.into());
        }
    }

    /// Where the search for a kind of place begins.
    fn from(home: &Location, id: &str) -> BlockPos {
        let at = home.block();
        match dimension_of(id) {
            Dimension::Nether => BlockPos::in_dimension(Dimension::Nether, at.x / 8, 70, at.z / 8),
            Dimension::TheEnd => BlockPos::in_dimension(Dimension::TheEnd, 1100, 60, 0),
            _ => at,
        }
    }

    /// Goes on with the search. `home` is the Hearth.
    pub fn work(&mut self, home: &Location, taken: &Taken) {
        while self.asked.len() < 3 {
            let Some(id) = self.waiting.pop_front() else { break };
            match Places::from(home, &id).find_structure(&structure(&id)) {
                Ok(request) => drop(self.asked.insert(request, (id, false))),
                Err(e) if e.contains("at a time") || e.contains("many") => {
                    self.waiting.push_front(id);
                    break;
                }
                Err(e) => {
                    log(LogLevel::Info, &format!("the story goes on without {id}: {e}"));
                    self.set(&id, Found::None);
                }
            }
        }
        if self.building.is_none()
            && let Some((id, far)) = self.to_build.pop_front()
        {
            if at_sea(&id) && self.sea.is_none() {
                // The nearest sea first.
                match home.block().find_biome("#minecraft:is_ocean") {
                    Ok(request) => drop(self.asked.insert(request, (id, true))),
                    Err(_) => self.settle(&id, far),
                }
            } else {
                self.next_try(id, far, home, taken, 0);
            }
        }
        self.build(home, taken);
    }

    /// Land for one more try.
    fn next_try(&mut self, id: String, far: Option<BlockPos>, home: &Location, taken: &Taken, first: usize) {
        let mut hash = id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let middle = if at_sea(&id) { self.sea.unwrap_or(home.block()) } else { home.block() };
        let (start, step) = if at_sea(&id) { (60.0, 90.0) } else { (620.0, 110.0) };
        for tries in first..14 {
            hash = hash.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let a = (hash % 360) as f64 + tries as f64 * 137.5;
            let r = start + step * tries as f64;
            let at = BlockPos::new(middle.x + (a.to_radians().cos() * r) as i32, 64, middle.z + (a.to_radians().sin() * r) as i32);
            // Only where nobody has been: nothing of a player's is in the way there.
            let reach = 104;
            let been = taken.touched(at.x, at.z, reach + 16) || !taken::unmade(at.x, at.z, reach + 16);
            if been {
                continue;
            }
            let held = at.dimension.chunks((at.x - reach, at.z - reach), (at.x + reach, at.z + reach));
            if server::hold_chunks(&held).is_ok() {
                self.building = Some((id, Step::Build { tries, held, at, since: server::current_tick(), far }));
                return;
            }
        }
        self.settle(&id, far);
    }

    /// No nearer one is to be had: the far one counts, if there is any.
    fn settle(&mut self, id: &str, far: Option<BlockPos>) {
        if far.is_none() {
            log(LogLevel::Info, &format!("this world has no {id}; the story goes on without it"));
        }
        self.set(id, far.map_or(Found::None, Found::At));
    }

    fn build(&mut self, home: &Location, taken: &Taken) {
        let Some((id, Step::Build { tries, held, at, since, far })) = self.building.take() else { return };
        let ready = held.iter().all(|c| server::is_loaded(at.dimension.block(c.x * 16, 64, c.z * 16)));
        if !ready && server::current_tick() < since + 20 * 180 {
            self.building = Some((id, Step::Build { tries, held, at, since, far }));
            return;
        }
        let made = if taken.touched(at.x, at.z, 104) {
            Err("somebody has begun to build there".into())
        } else if ready { at.place_structure(&id) } else { Err("the land does not come".into()) };
        server::release_chunks(&held);
        match made {
            Ok(()) => {
                log(LogLevel::Info, &format!("built {id} at {} {}", at.x, at.z));
                self.set(&id, Found::At(at));
            }
            Err(_) if tries < 13 => self.next_try(id, far, home, taken, tries + 1),
            Err(e) => {
                log(LogLevel::Info, &format!("{id} cannot be built: {e}"));
                self.settle(&id, far);
            }
        }
    }

    /// For `on_place_found`. Whether the question was ours.
    pub fn answer(&mut self, request: u32, found: Option<FoundPlace>, home: &Location, config: &Config) {
        let Some((id, sea)) = self.asked.remove(&request) else { return };
        if sea {
            match found {
                Some(f) => {
                    self.sea = Some(f.pos);
                    self.to_build.push_front((id, None));
                }
                None => self.settle(&id, None),
            }
            return;
        }
        let at = found.map(|f| f.pos);
        let from = Places::from(home, &id);
        let away = at.map(|p| ((p.x - from.x) as f64).hypot((p.z - from.z) as f64));
        let most = config.places.farthest as f64;
        // The game's own places and those of other dimensions are taken as they come.
        let ours = !wild(&id) && dimension_of(&id) == Dimension::Overworld || id == "minecraft:stronghold";
        match at {
            Some(p) if most == 0.0 || !ours || away.is_some_and(|a| a <= most) || id == "minecraft:stronghold" => self.set(&id, Found::At(p)),
            far if ours && most > 0.0 => self.to_build.push_back((id, far)),
            _ => self.settle(&id, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_know_their_dimension() {
        assert_eq!(dimension_of("emberdeep:cinder_citadel"), Dimension::Nether);
        assert_eq!(dimension_of("minecraft:stronghold"), Dimension::Overworld);
        assert_eq!(dimension_of("landmarks:windmill"), Dimension::Overworld);
        assert_eq!((structure("caldera:volcano"), structure("townsfolk:oakstead")), ("#caldera:volcano".into(), "#townsfolk:oakstead".into()));
        assert_eq!((structure("townsfolk:oakstead_outpost"), structure("landmarks:windmill")), ("townsfolk:oakstead_outpost".into(), "landmarks:windmill".into()));
        assert!(under("landmarks:buried_library") && !under("landmarks:windmill"));
    }

    #[test]
    fn what_is_saved_is_read() {
        assert_eq!(read("none"), Some(Found::None));
        assert_eq!(read("1 5 64 -9"), Some(Found::At(BlockPos::in_dimension(Dimension::Nether, 5, 64, -9))));
        assert_eq!(read("x"), None);
    }
}
