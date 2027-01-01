//! The Hearth: where it lies, and how it grows. And the story's own places, which are built
//! when somebody has to go there. Building is done one piece at a time, each once its chunks
//! are there.

use crate::config::Config;
use crate::content;
use crate::land::{self, Built, Ground, Survey, Watch};
use crate::shape::{self, Plan, Shape};
use crate::story::Story;
use crate::taken::{self, Land, Taken};
use crate::works::{self, HOUSES, House, Toil, Work, Works, house};
use flint_plugin::prelude::*;
use flint_plugin::{ChunkPos, LogLevel, log, storage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// How far the houses are from the fire.
const RING: f64 = 33.0;
/// Half of what the village takes up.
pub const HALF: i32 = 44;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub houses: BTreeMap<String, Built>,
    pub sites: BTreeMap<String, Built>,
    /// Those of the houses that are not finished.
    pub works: BTreeMap<String, Work>,
    /// The blocks of the bridges on the paths.
    pub bridges: Vec<[i32; 3]>,
    /// The land of the village still has to be shaped. (Not said of a village from before.)
    pub rough: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Job {
    /// Looks at one place after the other for the village.
    Look { spots: Vec<(i32, i32)>, next: usize, best: Option<(i32, i32, i32, f64)> },
    /// Shapes the land, for what is there and for all houses to come, or only for this one. Whether
    /// the owner asked for it, in a village that stands already.
    Shape(Option<Built>, bool),
    /// Stakes the plot of a house, or puts the house there, and lays the path to it.
    Plot(Built, bool),
    /// Lays the path to a house again.
    Way(String),
    /// Puts something up, one step after the other.
    Raise(Raised, Built, u8),
    /// A house, how many of its plots were taken, and whether it is put there finished: for a
    /// village whose players built it long ago.
    House(String, usize, bool),
    /// A site; how often it was tried, and the best place so far.
    Site { id: String, tries: usize, best: Option<(i32, i32, i32, f64)> },
}

#[derive(Clone, Debug, PartialEq)]
enum Raised {
    Hearth,
    House(String),
    Site(String),
}

pub struct Village {
    pub kept: Kept,
    jobs: VecDeque<Job>,
    held: Vec<ChunkPos>,
    since: u64,
    pub taken: Taken,
    /// The land there was before the search for the village began.
    before: Land,
    /// What found no free land. It is not tried again before the next start.
    homeless: HashSet<String>,
    /// Whether the Hearth is still to be looked at: see `check`.
    pub doubted: bool,
    /// Which of the other buildings have been looked at since the start.
    sure: HashSet<String>,
    works: Works,
    /// The best plot for a house so far, and how bad its ground is.
    grounds: HashMap<String, (usize, f64)>,
    /// Whether the land for the first job is there, and what is known of it.
    ready: bool,
    land: Survey,
    shape: Shape,
    /// What is still to be laid of the building that goes up.
    laying: Option<VecDeque<(BlockPos, String)>>,
}

/// A house looks at so many plots for even ground, unless one is better than this.
const LOOKS: usize = 6;
const EVEN: f64 = 3.0;
/// Added to the number of a plot: this one, whatever its ground is like.
const THIS: usize = 1000;

/// So much land round the fire has to be new: the first ring of houses, and some more.
const NEW: i32 = HALF + 20;
/// How often a house and a site look for a free plot.
const PLOTS: usize = 36;
const SITES: usize = 96;
/// How bad ground is that a player has come to in the meantime.
const NEVER: f64 = 1000.0;

/// How far from the fire no tree is left standing.
const CLEAR: f64 = 34.0;

/// The try that goes back to the best place there was.
const LAST: usize = usize::MAX;

/// Something new stands.
pub enum Stands {
    Hearth,
    House(String),
    /// Its stakes are in the ground.
    Plot,
    /// The land the owner wanted shaped is done; and its people have to be put down again.
    Land,
    Site,
}

impl Village {
    pub fn load() -> Village {
        let kept = storage::get("village").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut v = Village { kept, jobs: VecDeque::new(), held: Vec::new(), since: 0, taken: Taken::load(), before: Land::new(), homeless: HashSet::new(), doubted: false, sure: HashSet::new(), works: Works::default(), grounds: HashMap::new(), ready: false, land: Survey::default(), shape: Shape::default(), laying: None };
        v.doubted = v.plaza().is_some();
        if v.kept.rough {
            v.jobs.push_back(Job::Shape(None, false));
        }
        // A village from before this was written down: all land there is now counts as old.
        if let Some((x, z)) = v.plaza().map(|p| (p.x, p.z)).filter(|_| !v.taken.known)
            && let Err(e) = v.taken.remember(x, z, &taken::there(&[(x, z)]), false)
        {
            log(LogLevel::Error, &format!("the old land cannot be written down: {e}"));
        }
        v
    }

    pub fn save(&self) {
        if let Err(e) = serde_json::to_string(&self.kept).map_err(|e| e.to_string()).and_then(|t| storage::set("village", t)) {
            log(LogLevel::Error, &format!("the village cannot be saved: {e}"));
        }
    }

    pub fn plaza(&self) -> Option<&Built> {
        self.kept.houses.get("plaza")
    }

    /// Where somebody or something is: `hearth:forge`, `site:ring`.
    pub fn spot(&self, at: &str, who: &str) -> Option<Location> {
        let (kind, name) = at.split_once(':')?;
        match kind {
            "hearth" => match (self.kept.houses.get(name), self.kept.works.get(name)) {
                // As long as it is being built one stands before it.
                (Some(b), Some(w)) => Some(w.front(b.dim())),
                (Some(b), None) => b.spot(name),
                _ => self.plaza()?.spot(name),
            },
            "site" => {
                let b = self.kept.sites.get(name)?;
                b.spot(who).or_else(|| b.spot(&b.plan)).or_else(|| b.spot("guest"))
            }
            _ => None,
        }
    }

    /// Whether it matters if a player changes this block: near the surface, and where something
    /// of the village may come. Mines deep below are in nobody's way.
    pub fn watches(&self, at: &BlockPos) -> bool {
        at.dimension == Dimension::Overworld
            && self.plaza().is_none_or(|p| (at.x - p.x).abs().max((at.z - p.z).abs()) <= taken::REACH)
            && server::highest_block(at.dimension, at.x, at.z).is_none_or(|top| at.y >= top - 16)
    }

    /// Whether a block belongs to the village's own buildings.
    pub fn owns(&self, at: &BlockPos) -> bool {
        if at.dimension == Dimension::Overworld && self.kept.bridges.contains(&[at.x, at.y, at.z]) {
            return true;
        }
        // (Of a building site also what lies before it.)
        self.kept.houses.iter().any(|(n, b)| b.holds(at, if self.kept.works.contains_key(n) { 4 } else { 0 })) || self.kept.sites.values().any(|b| b.holds(at, 0))
    }

    pub fn near(&self, l: &Location, blocks: f64) -> bool {
        self.plaza().is_some_and(|p| p.dim() == l.dimension && land::flat(&p.middle(), l) <= blocks)
    }

    /// Whether the world is still the one the Hearth was built in. What a plugin saves lies beside
    /// the world, not in it: it is still there when the owner begins a new world, and it is saved
    /// sooner than the land, so a server that is killed can lose the houses and keep the list.
    /// Called until it is no longer `doubted`; true: there is no Hearth, and all has to be forgotten.
    pub fn check(&mut self) -> bool {
        let Some(b) = self.plaza().cloned() else {
            self.doubted = false;
            return false;
        };
        let seed = server::get_server_info().seed.to_string();
        let known = storage::get("seed");
        if known.as_ref().is_some_and(|k| *k != seed) {
            log(LogLevel::Info, "this is a new world: the Hearth is looked for again. What the players have done in the story stays; /saga reset <player> lets somebody begin again");
            return true;
        }
        if !b.is_loaded() {
            let now = server::current_tick();
            if self.held.is_empty() || now > self.since + 20 * 120 {
                self.let_go();
                let (from, to) = b.bounds();
                self.held = b.dim().chunks((from.x, from.z), (to.x, to.z));
                self.since = now;
                if let Err(e) = server::hold_chunks(&self.held) {
                    log(LogLevel::Warn, &format!("the Hearth cannot be looked at: {e}"));
                    self.held.clear();
                }
            }
            return false;
        }
        let stands = b.stands();
        self.let_go();
        self.doubted = false;
        if !stands && known.is_some() && self.taken.touched(b.x, b.z, 9) {
            // Players took it down, which the owner has to have allowed.
            log(LogLevel::Warn, &format!("the Hearth at {} {} {} is gone. /saga hearth here builds a new one", b.x, b.y, b.z));
            return false;
        }
        if !stands {
            log(LogLevel::Warn, &format!("there is no Hearth at {} {} {}, where it should be: this is another world, or the server was stopped before the land was saved. A new one is built", b.x, b.y, b.z));
        } else if known.is_none() {
            let _ = storage::set("seed", seed);
        }
        !stands
    }

    /// Forgets the village and all land. The search begins again by itself.
    pub fn forget(&mut self) {
        self.drop_jobs();
        self.kept = Kept::default();
        self.works.forget();
        self.homeless.clear();
        self.sure.clear();
        self.taken.forget();
        self.doubted = false;
        self.save();
    }

    /// Looks once at each house and site when somebody is near. What is not there, although no
    /// player was at it, is struck off the list, so that it is built again.
    pub fn check_houses(&mut self) {
        let all = self.kept.houses.iter().filter(|h| h.0 != "plaza" && !self.kept.works.contains_key(h.0)).chain(&self.kept.sites);
        let Some((name, b)) = all.map(|(n, b)| (n.clone(), b.clone())).find(|(n, b)| !self.sure.contains(n) && b.is_loaded()) else { return };
        if !b.stands() && !self.taken.touched(b.x, b.z, 9) {
            log(LogLevel::Warn, &format!("{name} is not at {} {} {}, where it should be; it is built again", b.x, b.y, b.z));
            self.kept.houses.remove(&name);
            self.kept.sites.remove(&name);
            self.save();
        }
        self.sure.insert(name);
    }

    /// Begins to look for a place for the village.
    pub fn look_for_home(&mut self, config: &Config) {
        if self.plaza().is_some() || !self.jobs.is_empty() || self.homeless.contains("plaza") {
            return;
        }
        let s = server::spawn_location();
        let spots = taken::untouched(s.x as i32, s.z as i32, config.village.nearest, config.village.farthest, NEW);
        if spots.is_empty() {
            log(LogLevel::Error, "there is no land near the spawn where nobody has been, so the Hearth is not built. An operator can put it somewhere: /saga hearth here");
            self.homeless.insert("plaza".into());
            return;
        }
        self.before = taken::there(&spots);
        self.jobs.push_back(Job::Look { spots, next: 0, best: None });
    }

    /// Puts the village where the owner wants it. What was built elsewhere stays there.
    /// `anyway`: also where it looks as if somebody had built.
    pub fn move_to(&mut self, l: &Location, anyway: bool) -> Result<(), String> {
        if l.dimension != Dimension::Overworld {
            return Err("The Hearth must be placed in the Overworld.".into());
        }
        let at = l.block();
        if !anyway && (self.taken.touched(at.x, at.z, 12) || land::suspicious(&Survey::default(), at.dimension, at.x, at.z, 10)) {
            return Err("This area looks built on, wooded, or uneven (the plaza is 17x17 and clears existing blocks). Run /saga hearth here anyway to force placement.".into());
        }
        self.drop_jobs();
        self.kept = Kept::default();
        self.works.forget();
        self.homeless.clear();
        self.doubted = false;
        self.before = taken::there(&[(at.x, at.z)]);
        let y = land::ground(at.dimension, at.x, at.z).map_or(at.y - 1, |g| g.y);
        self.found(at.x, y, at.z)
    }

    /// Whether there is something to do every beat, and not only once a second.
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    fn let_go(&mut self) {
        server::release_chunks(&std::mem::take(&mut self.held));
        self.ready = false;
        self.laying = None;
        self.land.clear();
        self.shape = Shape::default();
    }

    fn drop_jobs(&mut self) {
        self.jobs.clear();
        self.let_go();
    }

    fn found(&mut self, x: i32, y: i32, z: i32) -> Result<(), String> {
        self.taken.remember(x, z, &std::mem::take(&mut self.before), true)?;
        let b = Built::new("plaza", Dimension::Overworld.block(x, y, z), 0);
        b.build()?;
        self.settle(b)
    }

    /// The Hearth is there.
    fn settle(&mut self, b: Built) -> Result<(), String> {
        let (x, y, z) = (b.x, b.y, b.z);
        log(LogLevel::Info, &format!("the Hearth stands at {x} {y} {z}"));
        self.kept.houses.insert("plaza".into(), b);
        storage::set("seed", server::get_server_info().seed.to_string())?;
        self.kept.rough = true;
        self.save();
        self.jobs.push_front(Job::Shape(None, false));
        Ok(())
    }

    /// Has the land of a village that stands already shaped, and its paths laid anew.
    pub fn level(&mut self) -> Result<(), String> {
        if self.plaza().is_none() || self.doubted {
            return Err("The Hearth hasn't been built yet.".into());
        }
        if self.jobs.iter().any(|j| matches!(j, Job::Shape(None, _) | Job::Way(_))) {
            return Err("The land is already being shaped.".into());
        }
        self.jobs.push_back(Job::Shape(None, true));
        Ok(())
    }

    /// Lays the path to a house.
    fn lay_path(&mut self, b: &Built) {
        let Some((from, to)) = self.plaza().and_then(|p| shape::way(p, b)) else { return };
        let laid = land::path(&from, &to, &|x, z| self.free(x, z, 1) && !self.ours(x, z, 0));
        self.kept.bridges.extend(laid);
    }

    /// Everything that is known of the village for shaping its land. `only`: for one house to come.
    fn shape_on(&mut self, only: Option<&Built>, again: bool, watch: &Watch) -> bool {
        let Some(home) = self.plaza().cloned() else { return true };
        let (sites, stand): (Vec<_>, Vec<_>) = self.kept.houses.iter().filter(|h| h.0 != "plaza").partition(|h| self.kept.works.contains_key(h.0));
        let all = |v: Vec<(&String, &Built)>| v.into_iter().map(|h| h.1.clone()).collect::<Vec<Built>>();
        let (sites, stand) = (all(sites), all(stand));
        let come = match only {
            Some(b) => vec![vec![b.clone()]],
            None => HOUSES.iter().filter(|h| !self.kept.houses.contains_key(h.name) && !self.homeless.contains(h.name)).map(|h| (0..LOOKS).filter_map(|t| self.plot(h.name, t)).map(|(x, z, turn)| Built::new(h.name, Dimension::Overworld.block(x, home.y, z), turn)).collect()).collect(),
        };
        let taken = &self.taken;
        // What lies in the village's way belongs to somebody, or was there before.
        let free = |x: i32, z: i32| taken.free(x, z, 0) && !taken.touched(x, z, 2);
        let plan = Plan { home: &home, stand, sites, come, fell: if only.is_some() { 0.0 } else { CLEAR }, again, free: &free };
        self.shape.work(&plan, watch)
    }

    /// Has the plot of a house staked out, if it is not there yet. `whole`: the house itself.
    pub fn want_house(&mut self, h: &House, whole: bool) {
        let there = self.kept.houses.contains_key(h.name) || self.jobs.iter().any(|j| matches!(j, Job::House(n, ..) | Job::Raise(Raised::House(n), ..) if n == h.name));
        if self.plaza().is_some() && !there && !self.homeless.contains(h.name) {
            self.jobs.push_back(Job::House(h.name.into(), 0, whole));
        }
    }

    /// Somebody has brought what so many parts of a house take.
    pub fn pay(&mut self, h: &House, parts: usize) {
        if let Some(w) = self.kept.works.get_mut(h.name).filter(|w| w.paid < parts) {
            w.paid = parts;
            self.save();
        }
    }

    /// Goes on with what is being built, and says what is finished. Every beat.
    pub fn build_on(&mut self, players: &[Player], seconds: f64) -> Vec<&'static House> {
        let mut over = Vec::new();
        for h in &HOUSES {
            let (Some(b), Some(w)) = (self.kept.houses.get(h.name), self.kept.works.get_mut(h.name)) else { continue };
            if self.works.beat(h, b, w, players, seconds) {
                over.push(h);
            }
        }
        for h in &over {
            self.kept.works.remove(h.name);
            self.save();
        }
        over
    }

    /// The piles beside the building sites.
    pub fn stack(&self) {
        for h in &HOUSES {
            if let (Some(b), Some(w)) = (self.kept.houses.get(h.name), self.kept.works.get(h.name)) {
                self.works.stack(h, b, w);
            }
        }
    }

    pub fn at_work(&self) -> bool {
        !self.kept.works.is_empty()
    }

    /// Where somebody has something to do now.
    pub fn toils(&self) -> Vec<Toil> {
        HOUSES.iter().filter_map(|h| self.works.toil(h, self.kept.houses.get(h.name)?, self.kept.works.get(h.name)?)).collect()
    }

    /// The building site a block belongs to.
    pub fn site_of(&self, at: &BlockPos) -> Option<&'static House> {
        self.kept.works.keys().filter(|n| self.kept.houses.get(*n).is_some_and(|b| b.holds(at, 1))).find_map(|n| house(n))
    }

    /// Somebody lends a hand. False: there is nothing to do before more material is there.
    pub fn lend(&mut self, h: &House) -> bool {
        self.kept.works.get_mut(h.name).is_some_and(works::lend)
    }

    /// How much of a part of a house stands, in hundredths. What cannot be built holds nobody up.
    pub fn built(&self, name: &str, part: usize) -> u32 {
        match (house(name), self.kept.works.get(name)) {
            (Some(h), Some(w)) => self.works.percent(h, w, part),
            _ if self.kept.houses.contains_key(name) || self.homeless.contains(name) => 100,
            _ => 0,
        }
    }

    pub fn stands(&self, name: &str) -> bool {
        self.kept.houses.contains_key(name) && !self.kept.works.contains_key(name)
    }

    /// How far each house is, for an operator.
    pub fn report(&self) -> Vec<serde_json::Value> {
        let all = HOUSES.iter().filter_map(|h| Some((h, self.kept.houses.get(h.name)?)));
        all.map(|(h, b)| {
            let parts: Vec<u32> = (1..=h.parts()).map(|k| self.built(h.name, k)).collect();
            let w = self.kept.works.get(h.name);
            let front = w.map(|w| w.front(b.dim())).unwrap_or(b.front());
            serde_json::json!({ "house": h.name, "at": [b.x, b.y, b.z], "front": [front.x, front.y, front.z], "parts": parts, "paid": w.map_or(h.parts(), |w| w.paid), "missing": works::missing(b) })
        })
        .collect()
    }

    pub fn is_homeless(&self, name: &str) -> bool {
        self.homeless.contains(name)
    }

    /// The parts nobody has to bring anything for any more: `hearth:inn:1`.
    pub fn paid(&self) -> impl Iterator<Item = String> + '_ {
        HOUSES.iter().flat_map(|h| {
            let n = match self.kept.works.get(h.name) {
                Some(w) => w.paid,
                None if self.stands(h.name) || self.is_homeless(h.name) => h.parts(),
                None => 0,
            };
            (1..=n).map(|k| format!("hearth:{}:{k}", h.name))
        })
    }

    pub fn want_site(&mut self, id: &str) {
        let there = self.kept.sites.contains_key(id) || self.jobs.iter().any(|j| matches!(j, Job::Site { id: i, .. } | Job::Raise(Raised::Site(i), ..) if i == id));
        if self.plaza().is_some() && !there && !self.homeless.contains(id) {
            self.jobs.push_back(Job::Site { id: id.into(), tries: 0, best: None });
        }
    }

    /// Where a house goes: its middle and how it is turned, door to the fire.
    /// `tries`: that many plots were not free, so it goes a bit to the side, and then further out.
    fn plot(&self, name: &str, tries: usize) -> Option<(i32, i32, u8)> {
        let p = self.plaza()?;
        let tries = tries % THIS;
        let n = HOUSES.iter().position(|h| h.name == name)?;
        // Neighbours in time are not neighbours in place, so that the village grows on all sides.
        let a = ((n * 4) % 9) as f64 * std::f64::consts::TAU / 9.0 - 0.35 + [0.0, 0.35, -0.35][tries % 3];
        let ring = RING + (tries / 3) as f64 * 15.0;
        let (dx, dz) = (a.sin() * ring, -a.cos() * ring);
        let turn = if dz.abs() >= dx.abs() { if dz < 0.0 { 0 } else { 2 } } else if dx > 0.0 { 1 } else { 3 };
        Some((p.x + dx.round() as i32, p.z + dz.round() as i32, turn))
    }

    /// Whether nothing of a player's can be there. Where the owner put the Hearth into old land
    /// himself, old land will do for the rest as well, if it looks bare (`finish` sees to that).
    fn free(&self, x: i32, z: i32, half: i32) -> bool {
        if self.taken.chosen { !self.taken.touched(x, z, half) } else { self.taken.free(x, z, half) }
    }

    /// Whether one of our own buildings is there.
    fn ours(&self, x: i32, z: i32, half: i32) -> bool {
        self.kept.houses.values().chain(self.kept.sites.values()).any(|b| b.reaches(x, z, half))
    }

    /// The next plot from this try on that is free.
    fn next_plot(&self, name: &str, from: usize) -> Option<usize> {
        // (Once the best was taken after all, any will do.)
        (from..from + 1).chain(if from >= THIS { LOOKS } else { from }..PLOTS).find(|t| self.plot(name, *t).is_some_and(|(x, z, _)| self.free(x, z, 14) && !self.ours(x, z, 9)))
    }

    fn next_site(&self, story: &Story, id: &str, from: usize) -> Option<usize> {
        (from..SITES).find(|t| self.site_at(story, id, *t).is_some_and(|(x, z)| self.free(x, z, 22) && !self.ours(x, z, 16)))
    }

    fn give_up(&mut self, what: &str) {
        log(LogLevel::Warn, &format!("there is no free land for {what}; it is not built"));
        self.homeless.insert(what.into());
    }

    fn site_at(&self, story: &Story, id: &str, tries: usize) -> Option<(i32, i32)> {
        let (p, s) = (self.plaza()?, story.site(id)?);
        // Further round and further out if the ground is no good.
        let a = (s.way + [0.0, 18.0, -18.0, 36.0, -36.0, 60.0, -60.0, 90.0, -90.0, 130.0, -130.0, 180.0][tries % 12]).to_radians();
        let far = s.far * (1.0 + (tries / 3) as f64 * 0.15);
        Some((p.x + (a.sin() * far) as i32, p.z - (a.cos() * far) as i32))
    }

    /// Goes on with what is being built.
    pub fn work(&mut self, story: &Story) -> Option<Stands> {
        let job = match self.jobs.front().cloned()? {
            // Nobody waits for land that is not free.
            Job::House(name, tries, whole) => match self.next_plot(&name, tries) {
                Some(t) => Job::House(name, t, whole),
                None => {
                    self.jobs.pop_front();
                    self.give_up(&name);
                    return None;
                }
            },
            Job::Site { id, tries, best } if tries != LAST => match self.next_site(story, &id, tries) {
                Some(tries) => Job::Site { id, tries, best },
                None if best.is_some() => Job::Site { id, tries: LAST, best },
                None => {
                    self.jobs.pop_front();
                    self.give_up(&id);
                    return None;
                }
            },
            job => job,
        };
        if self.jobs.front() != Some(&job) {
            // Other land than what is held.
            self.let_go();
            self.jobs[0] = job.clone();
        }
        let over = Dimension::Overworld;
        let (x, z, half) = match &job {
            Job::Look { spots, next, .. } => {
                let &(x, z) = spots.get(*next).or(spots.last())?;
                (x, z, HALF)
            }
            Job::Shape(..) => {
                let p = self.plaza()?;
                (p.x, p.z, shape::REACH)
            }
            Job::Plot(b, _) => (b.x, b.z, 24),
            Job::Way(_) => {
                let p = self.plaza()?;
                (p.x, p.z, HALF)
            }
            Job::Raise(_, b, _) => (b.x, b.z, 24),
            Job::House(name, tries, _) => {
                let (x, z, _) = self.plot(name, *tries)?;
                (x, z, 24)
            }
            Job::Site { tries: LAST, best: Some(b), .. } => (b.0, b.2, 18),
            Job::Site { id, tries, .. } => match self.site_at(story, id, *tries) {
                Some((x, z)) => (x, z, 18),
                None => {
                    self.jobs.pop_front();
                    return None;
                }
            },
        };
        let now = server::current_tick();
        if self.held.is_empty() {
            self.held = over.chunks((x - half, z - half), (x + half, z + half));
            self.since = now;
            if let Err(e) = server::hold_chunks(&self.held) {
                log(LogLevel::Warn, &format!("no land to build on: {e}"));
                self.drop_jobs();
            }
            return None;
        }
        if !self.ready && !self.held.iter().all(|c| server::is_loaded(over.block(c.x * 16, 64, c.z * 16))) {
            if now > self.since + 20 * 120 {
                log(LogLevel::Warn, "land to build on does not come; it is tried again");
                self.let_go();
            }
            return None;
        }
        self.ready = true;
        let watch = Watch::start();
        let look = |half: i32, every: usize, judged: i32| land::columns(x, z, half, every).chain(land::columns(x, z, judged, land::judged(judged)));
        let known = match &job {
            Job::Look { next, spots, .. } => *next >= spots.len() || self.land.read(over, look(HALF - 2, 4, HALF - 4), &watch),
            Job::House(..) => self.land.read(over, look(10, 1, 7), &watch),
            Job::Site { id, .. } => self.land.read(over, look(story.site(id).map_or(16, |s| half_of(&s.build)), 1, 8), &watch),
            Job::Shape(..) | Job::Plot(..) | Job::Way(_) | Job::Raise(..) => true,
        };
        if !known {
            return None;
        }
        let out = self.finish(story, job, x, z, &watch);
        // The same land goes on being needed.
        if !matches!(self.jobs.front(), Some(Job::Shape(..) | Job::Plot(..) | Job::Way(_) | Job::Raise(..))) {
            self.let_go();
        }
        out
    }

    fn finish(&mut self, story: &Story, job: Job, x: i32, z: i32, watch: &Watch) -> Option<Stands> {
        self.jobs.pop_front();
        let over = Dimension::Overworld;
        match job {
            Job::Look { spots, next, mut best } => {
                if next < spots.len()
                    && let Some((y, bad)) = land::judge(&self.land, over, x, z, HALF - 4)
                {
                    let bad = if self.taken.touched(x, z, NEW) { NEVER } else if bad < 40.0 && land::settled(&self.land, over, x, z, HALF - 2, 4, 3) { bad + 40.0 } else { bad };
                    if best.is_none_or(|b| bad < b.3) {
                        best = Some((x, y, z, bad));
                    }
                    if bad > 5.0 {
                        let last = next + 1 >= spots.len();
                        // The last look goes back to the best there was.
                        let spots = if last { vec![best.map_or((x, z), |b| (b.0, b.2))] } else { spots };
                        if !(last && next == 0) {
                            self.jobs.push_front(Job::Look { next: if last { 0 } else { next + 1 }, spots, best });
                            return None;
                        }
                    }
                }
                if self.taken.touched(x, z, NEW) {
                    // Somebody was quicker everywhere: the search begins again.
                    return None;
                }
                let y = best.filter(|b| (b.0, b.2) == (x, z)).map(|b| b.1).or_else(|| land::ground(over, x, z).map(|g| g.y))?;
                if let Err(e) = self.taken.remember(x, z, &std::mem::take(&mut self.before), false) {
                    log(LogLevel::Error, &format!("the Hearth cannot be built: {e}"));
                    return None;
                }
                let b = Built::new("plaza", over.block(x, y.max(server_floor(x, z)), z), 0);
                self.jobs.push_front(Job::Raise(Raised::Hearth, b, 0));
                None
            }
            Job::Raise(what, b, step) => {
                if step == 1 {
                    // Most of it goes in over several ticks.
                    let laid = self.laying.get_or_insert_with(|| b.plain());
                    while let Some((at, block)) = laid.pop_front() {
                        let _ = server::set_block(at, &block);
                        if watch.is_over() {
                            self.jobs.push_front(Job::Raise(what, b, step));
                            return None;
                        }
                    }
                }
                self.laying = None;
                if step + 1 == Built::STEPS && what != Raised::Hearth {
                    let (from, to) = b.bounds();
                    land::whiten(over, (from.x, from.z), (to.x, to.z), &|_, _| true);
                }
                if let Err(e) = b.build_step(step) {
                    log(LogLevel::Warn, &format!("{} cannot be built: {e}", b.plan));
                    if what == Raised::Hearth {
                        return None;
                    }
                } else if step + 1 < Built::STEPS {
                    self.jobs.push_front(Job::Raise(what, b, step + 1));
                    return None;
                }
                let stands = match what {
                    Raised::Hearth => {
                        if let Err(e) = self.settle(b) {
                            log(LogLevel::Error, &format!("the Hearth cannot be written down: {e}"));
                        }
                        return Some(Stands::Hearth);
                    }
                    Raised::House(name) => {
                        self.kept.houses.insert(name.clone(), b);
                        Stands::House(name)
                    }
                    Raised::Site(id) => {
                        self.kept.sites.insert(id, b);
                        Stands::Site
                    }
                };
                self.save();
                Some(stands)
            }
            Job::Shape(only, again) => {
                if !self.shape_on(only.as_ref(), again, watch) {
                    self.jobs.push_front(Job::Shape(only, again));
                    return None;
                }
                let changed = std::mem::take(&mut self.shape).changed;
                if only.is_some() {
                    return None;
                }
                log(LogLevel::Info, &format!("the land round the Hearth is shaped: {changed} blocks"));
                self.kept.rough = false;
                if again {
                    self.kept.bridges.clear();
                    let all: Vec<String> = self.kept.houses.keys().filter(|n| *n != "plaza").cloned().collect();
                    all.into_iter().for_each(|n| self.jobs.push_front(Job::Way(n)));
                }
                self.save();
                again.then_some(Stands::Land)
            }
            Job::Way(name) => {
                if let Some(b) = self.kept.houses.get(&name).cloned() {
                    self.lay_path(&b);
                    self.save();
                }
                None
            }
            Job::Plot(b, whole) => {
                // (Somebody may have come by while the land was shaped.)
                if !self.free(b.x, b.z, 14) {
                    self.jobs.push_front(Job::House(b.plan.clone(), 0, whole));
                    return None;
                }
                let name = b.plan.clone();
                if whole {
                    self.lay_path(&b);
                    self.jobs.push_front(Job::Raise(Raised::House(name), b, 0));
                    return None;
                }
                let w = self.works.stake(house(&name)?, &b);
                self.kept.works.insert(name.clone(), w);
                self.lay_path(&b);
                self.kept.houses.insert(name, b);
                self.save();
                Some(Stands::Plot)
            }
            Job::House(name, tries, whole) => {
                let (_, _, turn) = self.plot(&name, tries)?;
                if !self.free(x, z, 14) || land::settled(&self.land, over, x, z, 10, 1, 12) || self.taken.old(x, z, 14) && land::suspicious(&self.land, over, x, z, 10) {
                    self.jobs.push_front(Job::House(name, if tries >= THIS { LOOKS } else { tries + 1 }, whole));
                    return None;
                }
                let (y, mut bad) = land::judge(&self.land, over, x, z, 7)?;
                let home = self.plaza()?.clone();
                // It is worse if one has to climb to the door, or down to it.
                let door = Built::new(&name, over.block(x, y, z), turn).front().block();
                bad += land::ground(over, door.x, door.z).map_or(9.0, |g| (g.y - y).abs() as f64 * 2.0) + ((y - home.y).abs() - 9).max(0) as f64 * 3.0;
                if tries < LOOKS && bad > EVEN {
                    let best = self.grounds.get(&name).copied().filter(|b| b.1 <= bad).unwrap_or((tries, bad));
                    self.grounds.insert(name.clone(), best);
                    let next = self.next_plot(&name, tries + 1).filter(|t| *t < LOOKS).unwrap_or(best.0 + THIS);
                    self.jobs.push_front(Job::House(name, next, whole));
                    return None;
                }
                let up = shape::climb(land::flat(&home.middle(), &over.at(x as f64 + 0.5, 0.0, z as f64 + 0.5)));
                let b = Built::new(&name, over.block(x, y.clamp(home.y - up, home.y + up), z), turn);
                let others: Vec<Built> = self.kept.houses.iter().filter(|h| h.0 != "plaza").map(|h| h.1.clone()).collect();
                let b = Built { y: shape::beside(&b, &others), ..b };
                // The ground is made ready for it first, as far as it is not yet.
                self.jobs.push_front(Job::Plot(b.clone(), whole));
                self.jobs.push_front(Job::Shape(Some(b), false));
                None
            }
            Job::Site { id, tries, mut best } => {
                let s = story.site(&id)?;
                let judged = land::judge(&self.land, over, x, z, 8);
                if let Some((y, bad)) = judged {
                    let half = half_of(&s.build);
                    let taken = !self.free(x, z, 22) || land::settled(&self.land, over, x, z, half, 1, 12) || self.taken.old(x, z, 22) && land::suspicious(&self.land, over, x, z, half);
                    let bad = if taken { NEVER } else { bad };
                    if !taken && best.is_none_or(|b| bad < b.3) {
                        best = Some((x, y, z, bad));
                    }
                    if tries == LAST && taken {
                        // Somebody was quicker: the search begins again.
                        self.jobs.push_front(Job::Site { id, tries: 0, best: None });
                        return None;
                    }
                    if bad > 7.0 && tries != LAST {
                        // The last look goes back to the best there was.
                        self.jobs.push_front(Job::Site { id, tries: if tries >= 7 && best.is_some() { LAST } else { tries + 1 }, best });
                        return None;
                    }
                    let b = Built::new(&s.build, over.block(x, y, z), 0);
                    self.jobs.push_front(Job::Raise(Raised::Site(id), b, 0));
                }
                None
            }
        }
    }
}

/// Half of what a site takes up, and some more.
fn half_of(build: &str) -> i32 {
    content::plan(build).map_or(16, |p| p.size[0].max(p.size[2]) / 2 + 2)
}

/// Never below the water: a village over the sea stands on its walls.
fn server_floor(x: i32, z: i32) -> i32 {
    match land::ground(Dimension::Overworld, x, z) {
        Some(Ground { y, wet: true, .. }) => y + 1,
        _ => i32::MIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn houses_do_not_touch() {
        let mut v = Village { kept: Kept::default(), jobs: VecDeque::new(), held: Vec::new(), since: 0, taken: Taken::default(), before: Land::new(), homeless: HashSet::new(), doubted: false, sure: HashSet::new(), works: Works::default(), grounds: HashMap::new(), ready: false, land: Survey::default(), shape: Shape::default(), laying: None };
        let made = |plan: &str, x, z, turn| Built { plan: plan.into(), dimension: "minecraft:overworld".into(), x, y: 64, z, turn };
        v.kept.houses.insert("plaza".into(), made("plaza", 0, 0, 0));
        let all: Vec<(&str, [i32; 4])> = HOUSES
            .iter()
            .map(|h| {
                let (x, z, turn) = v.plot(h.name, 0).unwrap();
                let p = content::plan(h.name).unwrap();
                let (w, d) = if turn % 2 == 0 { (p.size[0], p.size[2]) } else { (p.size[2], p.size[0]) };
                (h.name, [x - w / 2 - 1, x + w / 2 + 1, z - d / 2 - 1, z + d / 2 + 1])
            })
            .collect();
        for (i, a) in all.iter().enumerate() {
            assert!(a.1[0] > 8 || a.1[1] < -8 || a.1[2] > 8 || a.1[3] < -8, "{} stands on the plaza", a.0);
            for b in &all[i + 1..] {
                let apart = a.1[1] < b.1[0] || b.1[1] < a.1[0] || a.1[3] < b.1[2] || b.1[3] < a.1[2];
                assert!(apart, "{} and {} touch: {:?} {:?}", a.0, b.0, a.1, b.1);
            }
        }
    }
}
