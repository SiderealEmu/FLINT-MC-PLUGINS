//! Horizons: land far beyond the view distance, for Java players who have the Distant Horizons mod.
//!
//! The mod asks for the land around its player in sections of 4 by 4 chunks, wider and coarser ones
//! farther away (`wire.rs`). Jobs on other
//! cores look at those chunks from afar and pack them the way the mod keeps them (`lod.rs`); each player
//! is sent the nearest first, so much a second. Where somebody builds later, those who may have the
//! land are sent it anew (`changes.rs`). Nobody needs the mod, and without it nothing changes.

pub mod changes;
pub mod config;
pub mod lod;
pub mod wire;

use changes::{Changes, World};
use config::Config;
use flint_plugin::prelude::*;
use flint_plugin::storage;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};
use wire::{No, Said, Section};

/// How many requests a client may have under way. (The mod throws away what it has not unpacked in
/// half a minute, and asks again: a slow computer gets through about two a second.)
const REQUESTS: i32 = 40;
/// The widest section that is sent as such: a column of it stands for 8 by 8 blocks.
const WIDEST: u8 = wire::BLOCKS + 3;
/// Land twice as many blocks away comes two blocks to a column, four times as far away four blocks,
/// and so on. (The mod itself asks for no finer land than it is going to show.)
const COARSE: f64 = 384.0;
/// Chunks along a side of what is looked at in one go.
const LOOK: i32 = 8;
/// Jobs under way at once; what waits longer is sorted anew by who is nearest.
const JOBS: usize = 6;
/// Sections kept for others who ask.
const KEEP: usize = 600;
/// What changes so many blocks around a player, they see for themselves: it is sent when they go away.
const SEEN: f64 = 96.0;
/// Ticks between two looks at what is to be sent.
const PERIOD: u32 = 2;
/// How many of those looks there are between two at what changed, and between two savings of it.
const CHANGES: u32 = 10;
const SAVING: u32 = 300;

/// The dimensions that are shown from afar, by their numbers as `World`s.
const WORLDS: [Dimension; 3] = [Dimension::Overworld, Dimension::Nether, Dimension::TheEnd];

fn world_of(dimension: Dimension) -> Option<World> {
    WORLDS.iter().position(|d| *d == dimension).map(|n| n as World)
}

/// A section, and the world it is in.
type Place = (World, Section);

struct Client {
    /// The world it is in, which all of this is about.
    world: World,
    /// What it waits for: the request's number and the section.
    wants: Vec<(i32, Section)>,
    /// Sections that changed since it got them.
    news: HashSet<Section>,
    /// What it has of the sections of single blocks (`lod::sum`).
    has: HashMap<Section, u32>,
    /// How many bytes it may be sent now; below 0 after a large section.
    budget: i64,
    warned: bool,
    /// How many sections and bytes it got.
    sent: (u32, u64),
    /// How many of them because something changed.
    renewed: u32,
}

impl Client {
    fn sends(&mut self, land: &[u8]) {
        self.budget -= land.len() as i64;
        self.sent = (self.sent.0 + 1, self.sent.1 + land.len() as u64);
    }
}

struct Horizons {
    config: Config,
    /// This server's world, for the client's saved maps.
    name: String,
    /// How the client names the land of each of `WORLDS`, and whether this Flint can show it.
    levels: [String; 3],
    blind: [bool; 3],
    clients: HashMap<i32, Client>,
    /// The jobs under way, by their number and by the sections they make.
    jobs: HashMap<u32, Place>,
    /// True: something changed there meanwhile, so what comes of it is out of date.
    making: HashMap<Place, bool>,
    made: HashMap<Place, (u64, Rc<Vec<u8>>)>,
    changes: Changes,
    /// What sections looked like that changed (`lod::sum`), until they are made again.
    before: HashMap<Place, u32>,
    /// How far this plugin has heard of changes in each world.
    heard: [u64; 3],
    looks: u32,
    /// For telling which of `made` was used last, and for numbering what is sent.
    clock: u64,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// A name for this world that stays the same and does not give the seed away.
fn world_name() -> String {
    let salt = storage::get("salt").unwrap_or_else(|| {
        let salt = format!("{:x}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        if let Err(e) = storage::set("salt", &salt) {
            flint_plugin::warn!("players will load the far land anew after a restart: {e}");
        }
        salt
    });
    let text = format!("{salt}/{}", server::get_server_info().seed);
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("flint_{hash:016x}")
}

fn dimension_id(dimension: Dimension) -> String {
    server::dimensions().into_iter().find(|d| d.dimension == dimension).map_or(String::new(), |d| d.id)
}

/// How many sections there are along a side of what one job makes: small neighbours are cheaper
/// together.
fn side(level: u8) -> i32 {
    if level == wire::BLOCKS { 2 } else { 1 }
}

/// The job that makes a section: its level, and which of that level's jobs.
fn job_of(s: Section) -> Section {
    Section { level: s.level, x: s.x.div_euclid(side(s.level)), z: s.z.div_euclid(side(s.level)) }
}

/// The sections a job makes.
fn sections_of(job: Section) -> impl Iterator<Item = Section> {
    let side = side(job.level);
    (0..side * side).map(move |i| Section { level: job.level, x: job.x * side + i % side, z: job.z * side + i / side })
}

/// A square of chunks, row by row.
fn look(dimension: Dimension, x: i32, z: i32, side: i32) -> Result<Vec<ChunkBlocks>, String> {
    let places: Vec<ChunkPos> =
        (0..side * side).map(|i| ChunkPos { dimension, x: x + i % side, z: z + i / side }).collect();
    server::look_from_afar(&places)
}

/// Makes the sections of one job: each its length and its bytes.
fn make((world, job): Place) -> Result<Vec<u8>, String> {
    let dimension = *WORLDS.get(world as usize).ok_or("which world?")?;
    let world = server::dimensions().into_iter().find(|d| d.dimension == dimension).ok_or("there is no such dimension")?;
    let n = lod::CHUNKS as i32;
    // How many chunks along a side are one of the section's.
    let step = 1 << (job.level - wire::BLOCKS);
    let side = side(job.level) * n;
    let (x, z) = (job.x * side, job.z * side);
    // Looked at in squares as large as may be: a few chunks alone take several times as long each.
    let mut chunks: Vec<Option<ChunkBlocks>> = vec![None; (side * side) as usize];
    let across = (LOOK / step).min(side);
    for i in 0..(side / across) * (side / across) {
        let (left, top) = (i % (side / across) * across, i / (side / across) * across);
        let there = look(dimension, (x + left) * step, (z + top) * step, across * step)?;
        let mut there: Vec<Option<ChunkBlocks>> = there.into_iter().map(Some).collect();
        for k in 0..across * across {
            let (cx, cz) = (k % across, k / across);
            let mut of: Vec<ChunkBlocks> = (0..step * step)
                .filter_map(|j| there[((cz * step + j / step) * across * step + cx * step + j % step) as usize].take())
                .collect();
            let one = if step == 1 { of.pop() } else { Some(lod::shrink(&of, step as usize)) };
            chunks[((top + cz) * side + left + cx) as usize] = one;
        }
    }
    let chunks: Vec<ChunkBlocks> = chunks.into_iter().flatten().collect();
    let mut out = Vec::new();
    for s in sections_of(job) {
        let of = |k: i32| &chunks[((s.z * n - z + k / n) * side + s.x * n - x + k % n) as usize];
        let land = lod::Land { chunks: (0..n * n).map(of).collect(), lowest: world.lowest, tall: world.highest - world.lowest + 1, daylight: dimension == Dimension::Overworld };
        let made = lod::section(s, &land, now());
        out.extend((made.len() as u32).to_le_bytes());
        out.extend(made);
    }
    Ok(out)
}

impl Horizons {
    fn say(&self, player: i32, message: &[u8]) {
        if let Err(e) = server::send_to_mod(player, wire::CHANNEL, message) {
            flint_plugin::warn!("cannot answer Distant Horizons: {e}");
        }
    }

    /// A client asks for a section. Some: why it does not get it.
    fn wanted(&mut self, p: &Player, request: i32, level: &str, section: Section, known: Option<i64>) -> Option<Vec<u8>> {
        let no = |no, why| Some(wire::refuse(request, no, why));
        let world = world_of(p.location.dimension).filter(|w| self.levels[*w as usize] == level);
        let Some(world) = world.filter(|w| !self.blind[*w as usize]) else {
            return no(No::Never, "this is not shown from afar");
        };
        let away = |s: &Section| s.distance(p.location.x, p.location.z);
        // (The player goes on while the request is on its way.)
        let reach = (self.config.distance * 16 + 256) as f64;
        if let Some(since) = known {
            // It may have finer land than a wide section would bring, so what changed is sent alone.
            let changed = self.changes.within(world, section, since);
            self.client(p.id, world).news.extend(changed.into_iter().filter(|s| away(s) <= reach));
            return Some(wire::unchanged(request));
        }
        if section.level > WIDEST || section.level > wire::BLOCKS && away(&section) < COARSE * (1 << (section.level - wire::BLOCKS)) as f64 {
            return no(No::Split, "");
        }
        if section.level < wire::BLOCKS {
            return no(No::Never, "there is nothing smaller than blocks");
        }
        if away(&section) > reach {
            return no(No::TooFar, "too far away");
        }
        let client = self.client(p.id, world);
        if client.wants.len() >= REQUESTS as usize * 2 {
            return no(No::TooMany, "too many at once");
        }
        client.wants.push((request, section));
        None
    }

    /// The client of a player who is in this world now.
    fn client(&mut self, player: i32, world: World) -> &mut Client {
        let c = self.clients.entry(player).or_insert_with(|| Client {
            world,
            wants: Vec::new(),
            news: HashSet::new(),
            has: HashMap::new(),
            budget: 0,
            warned: false,
            sent: (0, 0),
            renewed: 0,
        });
        if c.world != world {
            // (The mod has given up what it asked for there.)
            c.world = world;
            c.wants.clear();
            c.news.clear();
            c.has.clear();
        }
        c
    }

    /// Send what is made, as much as each may get, and have the nearest of the rest made.
    fn go_on(&mut self) {
        let each = self.config.kilobytes_per_second as i64 * 1000 * PERIOD as i64 / 20;
        let mut missing: Vec<(f64, Place)> = Vec::new();
        let ids: Vec<i32> = self.clients.iter().filter(|(_, c)| !c.wants.is_empty() || !c.news.is_empty()).map(|(id, _)| *id).collect();
        for id in ids {
            let Some(p) = server::get_player(id) else {
                self.clients.remove(&id);
                continue;
            };
            let Some(world) = world_of(p.location.dimension) else { continue };
            self.client(id, world);
            let far = |s: &Section| s.distance(p.location.x, p.location.z);
            let client = self.clients.get_mut(&id).unwrap();
            client.budget = (client.budget + each).min(each * 5);
            client.wants.sort_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
            let mut messages = Vec::new();
            for (request, section) in std::mem::take(&mut client.wants) {
                let made = self.made.get_mut(&(world, section));
                if made.is_none() {
                    missing.push((far(&section), (world, job_of(section))));
                }
                let Some((used, land)) = made.filter(|_| client.budget > 0) else {
                    client.wants.push((request, section));
                    continue;
                };
                self.clock += 1;
                *used = self.clock;
                client.sends(land);
                if section.level == wire::BLOCKS {
                    client.has.insert(section, lod::sum(land));
                }
                messages.extend(wire::land(request, self.clock as i32, land));
            }
            // (What it asked for comes first: what changed, it has an older picture of.)
            let away = |s: &&Section| s.reaches(p.location.x, p.location.z) > SEEN;
            let mut news: Vec<Section> = client.news.iter().filter(away).copied().collect();
            news.sort_by(|a, b| far(a).total_cmp(&far(b)));
            for section in news {
                let Some((used, land)) = self.made.get_mut(&(world, section)) else {
                    missing.push((far(&section), (world, job_of(section))));
                    continue;
                };
                if client.budget <= 0 {
                    continue;
                }
                client.news.remove(&section);
                if client.has.insert(section, lod::sum(land)) == Some(lod::sum(land)) {
                    continue;
                }
                self.clock += 1;
                *used = self.clock;
                client.sends(land);
                client.renewed += 1;
                messages.extend(wire::news(&self.levels[world as usize], self.clock as i32, land));
            }
            messages.iter().for_each(|m| self.say(id, m));
        }
        missing.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, wanted) in missing {
            if self.jobs.len() >= JOBS {
                break;
            }
            if self.making.contains_key(&wanted) {
                continue;
            }
            let mut input = vec![wanted.0];
            input.extend(wanted.1.pack().to_le_bytes());
            match server::start_job("land", &input) {
                Ok(job) => {
                    self.jobs.insert(job, wanted);
                    self.making.insert(wanted, false);
                }
                Err(e) => {
                    flint_plugin::warn!("no far land can be made now: {e}");
                    break;
                }
            }
        }
    }

    /// Hear what changed in the worlds, and who has to be told.
    fn hear(&mut self, all: bool) {
        let now = now();
        for (n, dimension) in WORLDS.iter().enumerate() {
            let news = server::changed_chunks(*dimension, self.heard[n]);
            self.heard[n] = news.upto;
            news.chunks.iter().for_each(|c| self.changes.saw(n as World, (c.x, c.z), now));
        }
        let changed = self.changes.settle(now, all);
        if changed.is_empty() {
            return;
        }
        // What was made of it, and of what is round it, is out of date.
        for &(world, section) in &changed {
            let mut wide = section;
            while wide.level <= WIDEST {
                // (What one sees of it is compared with this once it is made again.)
                if wide.level == wire::BLOCKS
                    && let Some((_, land)) = self.made.get(&(world, wide))
                {
                    self.before.insert((world, wide), lod::sum(land));
                }
                self.made.remove(&(world, wide));
                if let Some(old) = self.making.get_mut(&(world, job_of(wide))) {
                    *old = true;
                }
                wide = wide.wider();
            }
        }
        let reach = (self.config.distance * 16) as f64;
        for (id, client) in &mut self.clients {
            let Some(p) = server::get_player(*id).filter(|p| world_of(p.location.dimension) == Some(client.world)) else { continue };
            client.news.extend(changed.iter().filter(|(w, s)| *w == client.world && s.distance(p.location.x, p.location.z) <= reach).map(|(_, s)| *s));
        }
    }

    fn save(&mut self) {
        for (key, text) in self.changes.to_save() {
            if let Err(e) = storage::set(&key, &text) {
                flint_plugin::warn!("what changed far away is forgotten after a restart: {e}");
            }
        }
    }

    /// Take in what a job made.
    fn keep(&mut self, (world, job): Place, land: &[u8]) {
        let mut rest = land;
        for at in sections_of(job) {
            let Some((n, more)) = rest.split_first_chunk::<4>() else { return };
            let Some((section, more)) = more.split_at_checked(u32::from_le_bytes(*n) as usize) else { return };
            self.clock += 1;
            if let Some(before) = self.before.remove(&(world, at)) {
                self.changes.looked(world, at, before != lod::sum(section));
            }
            self.made.insert((world, at), (self.clock, Rc::new(section.to_vec())));
            rest = more;
        }
        if self.made.len() > KEEP {
            let mut used: Vec<u64> = self.made.values().map(|(used, _)| *used).collect();
            used.sort();
            let oldest = used[used.len() - KEEP * 3 / 4];
            self.made.retain(|_, (used, _)| *used >= oldest);
        }
    }
}

impl Plugin for Horizons {
    fn enable() -> Result<Self, String> {
        let config = Config::read(&flint_plugin::config_text(config::DEFAULT)).unwrap_or_else(|e| {
            flint_plugin::warn!("config.toml is not right, so the usual settings count: {e}");
            Config::default()
        });
        server::open_mod_channel(wire::CHANNEL)?;
        Command::new("horizons").description("Who is sent far land, and how much").usage("/horizons").op_level(2).register()?;
        server::schedule(PERIOD, PERIOD);
        let name = world_name();
        let mut changes = Changes::default();
        for key in storage::keys("changes/") {
            changes.load(&key, &storage::get(&key).unwrap_or_default());
        }
        Ok(Horizons {
            config,
            levels: WORLDS.map(|d| wire::level_key(&dimension_id(d), &name)),
            blind: [false; 3],
            name,
            clients: HashMap::new(),
            jobs: HashMap::new(),
            making: HashMap::new(),
            made: HashMap::new(),
            changes,
            before: HashMap::new(),
            heard: [0; 3],
            looks: 0,
            clock: 0,
        })
    }

    fn on_mod_message(&mut self, player: Player, _channel: String, data: Vec<u8>) -> Outcome {
        let answer = match wire::read(&data) {
            Ok(Said::WhichLevel(_)) => {
                let id = dimension_id(player.location.dimension);
                Some(wire::level(&id, &self.name, now()))
            }
            Ok(Said::Settings) => {
                // (It hears of changes from here on, whether it asks for anything or not.)
                if let Some(world) = world_of(player.location.dimension) {
                    self.client(player.id, world);
                }
                Some(wire::settings(self.config.distance, REQUESTS, self.config.kilobytes_per_second))
            }
            Ok(Said::Wants { request, level, section, known }) => self.wanted(&player, request, &level, section, known),
            Ok(Said::Cancel(request)) => {
                if let Some(c) = self.clients.get_mut(&player.id) {
                    c.wants.retain(|(r, _)| *r != request);
                }
                None
            }
            Ok(Said::Other) => None,
            Err(why) => {
                let world = world_of(player.location.dimension).unwrap_or(0);
                if !std::mem::replace(&mut self.client(player.id, world).warned, true) {
                    flint_plugin::warn!("{}'s Distant Horizons is not understood: {why}", player.name);
                }
                None
            }
        };
        if let Some(answer) = answer {
            self.say(player.id, &answer);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, _sender: CommandSender, _command: String, _args: Vec<String>) -> Outcome {
        server::reply(&format!(
            "Far land up to {} chunks away; {} jobs under way, {} sections at hand",
            self.config.distance,
            self.jobs.len(),
            self.made.len()
        ));
        for (id, c) in &self.clients {
            let name = server::get_player(*id).map_or(String::new(), |p| p.name);
            let (sections, bytes) = c.sent;
            let mb = bytes as f64 / 1e6;
            server::reply(&format!("{name}: {sections} sections sent ({mb:.1} MB), {} of them because of changes; {} asked for, {} changed", c.renewed, c.wants.len(), c.news.len()));
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.looks += 1;
        if self.looks % CHANGES == 0 {
            self.hear(false);
        }
        if self.looks % SAVING == 0 {
            self.save();
        }
        self.go_on();
        Outcome::Allow
    }

    fn disable(&mut self) {
        self.hear(true);
        self.save();
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.clients.remove(&player.id);
        Outcome::Allow
    }

    fn run_job(_name: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        let (world, section) = input.split_first().ok_or("which world?")?;
        let section = section.try_into().map_err(|_| "which land?")?;
        make((*world, Section::unpack(i64::from_le_bytes(section))))
    }

    fn on_job_done(&mut self, job: u32, _name: String, end: Result<Vec<u8>, String>) -> Outcome {
        let Some(place) = self.jobs.remove(&job) else { return Outcome::Allow };
        let out_of_date = self.making.remove(&place) == Some(true);
        match end {
            // (Whoever wants it still does, so it is made again.)
            Ok(_) if out_of_date => {}
            Ok(land) => self.keep(place, &land),
            Err(e) => {
                // A Flint from before the Nether and the End could be seen from afar, or a flat world.
                if e.contains("the land of this dimension") {
                    let n = place.0 as usize;
                    if !std::mem::replace(&mut self.blind[n], true) {
                        flint_plugin::info!("this Flint does not show {} from afar", dimension_id(WORLDS[n]));
                    }
                } else {
                    flint_plugin::warn!("far land could not be made: {e}");
                }
                // Not again and again: whoever asked is told no.
                let refused: Vec<(i32, i32)> = self
                    .clients
                    .iter_mut()
                    .filter(|(_, c)| c.world == place.0)
                    .flat_map(|(&id, c)| {
                        c.news.retain(|s| job_of(*s) != place.1);
                        c.wants.extract_if(.., |(_, s)| job_of(*s) == place.1).map(move |(r, _)| (id, r)).collect::<Vec<_>>()
                    })
                    .collect();
                for (id, request) in refused {
                    self.say(id, &wire::refuse(request, No::Never, "that land could not be made"));
                }
            }
        }
        Outcome::Allow
    }
}

flint_plugin::export!(Horizons);
