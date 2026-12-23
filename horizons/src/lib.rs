//! Horizons: land far beyond the view distance, for Java players who have the Distant Horizons mod.
//!
//! The mod asks for the land around its player in sections of 4 by 4 chunks, wider and coarser ones
//! farther away (`wire.rs`). Jobs on other
//! cores look at those chunks from afar and pack them the way the mod keeps them (`lod.rs`); each player
//! is sent the nearest first, so much a second. Nobody needs the mod, and without it nothing changes.

pub mod config;
pub mod lod;
pub mod wire;

use config::Config;
use flint_plugin::prelude::*;
use flint_plugin::storage;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};
use wire::{No, Said, Section};

/// How many requests a client may have under way.
const REQUESTS: i32 = 100;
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
/// Ticks between two looks at what is to be sent.
const PERIOD: u32 = 2;

struct Client {
    /// What it waits for: the request's number and the section.
    wants: Vec<(i32, Section)>,
    /// How many bytes it may be sent now; below 0 after a large section.
    budget: i64,
    warned: bool,
    /// How many sections and bytes it got.
    sent: (u32, u64),
}

struct Horizons {
    config: Config,
    /// This server's world, for the client's saved maps.
    world: String,
    clients: HashMap<i32, Client>,
    /// The jobs under way, by their number and by the sections they make.
    jobs: HashMap<u32, Section>,
    making: HashSet<Section>,
    made: HashMap<Section, (u64, Rc<Vec<u8>>)>,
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
fn look(x: i32, z: i32, side: i32) -> Result<Vec<ChunkBlocks>, String> {
    let places: Vec<ChunkPos> =
        (0..side * side).map(|i| ChunkPos { dimension: Dimension::Overworld, x: x + i % side, z: z + i / side }).collect();
    server::look_from_afar(&places)
}

/// Makes the sections of one job: each its length and its bytes.
fn make(job: Section) -> Result<Vec<u8>, String> {
    let world = server::dimensions().into_iter().find(|d| d.dimension == Dimension::Overworld).ok_or("there is no overworld")?;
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
        let there = look((x + left) * step, (z + top) * step, across * step)?;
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
        let land = lod::Land { chunks: (0..n * n).map(of).collect(), lowest: world.lowest, tall: world.highest - world.lowest + 1 };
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
    fn wanted(&mut self, p: &Player, request: i32, level: &str, section: Section, known: bool) -> Option<Vec<u8>> {
        let no = |no, why| Some(wire::refuse(request, no, why));
        let away = section.distance(p.location.x, p.location.z);
        if section.level > WIDEST || section.level > wire::BLOCKS && away < COARSE * (1 << (section.level - wire::BLOCKS)) as f64 {
            return no(No::Split, "");
        }
        if section.level < wire::BLOCKS {
            return no(No::Never, "there is nothing smaller than blocks");
        }
        if p.location.dimension != Dimension::Overworld || level != wire::level_key("minecraft:overworld", &self.world) {
            return no(No::Never, "only the overworld is shown from afar");
        }
        // (The player goes on while the request is on its way.)
        if away > (self.config.distance * 16 + 256) as f64 {
            return no(No::TooFar, "too far away");
        }
        if known {
            return Some(wire::unchanged(request));
        }
        let client = self.client(p.id);
        if client.wants.len() >= REQUESTS as usize * 2 {
            return no(No::TooMany, "too many at once");
        }
        client.wants.push((request, section));
        None
    }

    fn client(&mut self, player: i32) -> &mut Client {
        self.clients.entry(player).or_insert(Client { wants: Vec::new(), budget: 0, warned: false, sent: (0, 0) })
    }

    /// Send what is made, as much as each may get, and have the nearest of the rest made.
    fn go_on(&mut self) {
        let each = self.config.kilobytes_per_second as i64 * 1000 * PERIOD as i64 / 20;
        let mut missing: Vec<(f64, Section)> = Vec::new();
        let ids: Vec<i32> = self.clients.iter().filter(|(_, c)| !c.wants.is_empty()).map(|(id, _)| *id).collect();
        for id in ids {
            let Some(p) = server::get_player(id) else {
                self.clients.remove(&id);
                continue;
            };
            let far = |s: &Section| s.distance(p.location.x, p.location.z);
            let client = self.clients.get_mut(&id).unwrap();
            client.budget = (client.budget + each).min(each * 5);
            client.wants.sort_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
            let mut send = Vec::new();
            client.wants.retain(|&(request, section)| {
                let Some((used, land)) = self.made.get_mut(&section) else {
                    missing.push((far(&section), job_of(section)));
                    return true;
                };
                if client.budget <= 0 {
                    return true;
                }
                self.clock += 1;
                *used = self.clock;
                client.budget -= land.len() as i64;
                client.sent = (client.sent.0 + 1, client.sent.1 + land.len() as u64);
                send.push((request, self.clock as i32, land.clone()));
                false
            });
            for (request, buffer, land) in send {
                wire::land(request, buffer, &land).iter().for_each(|m| self.say(id, m));
            }
        }
        missing.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, wanted) in missing {
            if self.jobs.len() >= JOBS {
                break;
            }
            if self.making.contains(&wanted) {
                continue;
            }
            match server::start_job("land", &wanted.pack().to_le_bytes()) {
                Ok(job) => {
                    self.jobs.insert(job, wanted);
                    self.making.insert(wanted);
                }
                Err(e) => {
                    flint_plugin::warn!("no far land can be made now: {e}");
                    break;
                }
            }
        }
    }

    /// Take in what a job made.
    fn keep(&mut self, job: Section, land: &[u8]) {
        let mut rest = land;
        for at in sections_of(job) {
            let Some((n, more)) = rest.split_first_chunk::<4>() else { return };
            let Some((section, more)) = more.split_at_checked(u32::from_le_bytes(*n) as usize) else { return };
            self.clock += 1;
            self.made.insert(at, (self.clock, Rc::new(section.to_vec())));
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
        Ok(Horizons {
            config,
            world: world_name(),
            clients: HashMap::new(),
            jobs: HashMap::new(),
            making: HashSet::new(),
            made: HashMap::new(),
            clock: 0,
        })
    }

    fn on_mod_message(&mut self, player: Player, _channel: String, data: Vec<u8>) -> Outcome {
        let answer = match wire::read(&data) {
            Ok(Said::WhichLevel(_)) => {
                let id = dimension_id(player.location.dimension);
                Some(wire::level(&id, &self.world, now()))
            }
            Ok(Said::Settings) => Some(wire::settings(self.config.distance, REQUESTS, self.config.kilobytes_per_second)),
            Ok(Said::Wants { request, level, section, known }) => self.wanted(&player, request, &level, section, known),
            Ok(Said::Cancel(request)) => {
                self.client(player.id).wants.retain(|(r, _)| *r != request);
                None
            }
            Ok(Said::Other) => None,
            Err(why) => {
                if !std::mem::replace(&mut self.client(player.id).warned, true) {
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
            server::reply(&format!("{name}: {sections} sections sent ({:.1} MB), {} asked for", bytes as f64 / 1e6, c.wants.len()));
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.go_on();
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.clients.remove(&player.id);
        Outcome::Allow
    }

    fn run_job(_name: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        let job = input.as_slice().try_into().map_err(|_| "which land?")?;
        make(Section::unpack(i64::from_le_bytes(job)))
    }

    fn on_job_done(&mut self, job: u32, _name: String, end: Result<Vec<u8>, String>) -> Outcome {
        let Some(place) = self.jobs.remove(&job) else { return Outcome::Allow };
        self.making.remove(&place);
        match end {
            Ok(land) => self.keep(place, &land),
            Err(e) => {
                flint_plugin::warn!("far land could not be made: {e}");
                // Not again and again: whoever asked is told no.
                let refused: Vec<(i32, i32)> = self
                    .clients
                    .iter_mut()
                    .flat_map(|(&id, c)| c.wants.extract_if(.., |(_, s)| job_of(*s) == place).map(move |(r, _)| (id, r)).collect::<Vec<_>>())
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
