//! The seasons at work: the calendar goes on, biomes change their looks, snow comes and melts, crops
//! rest, players are told, and other plugins too.

use crate::biomes::{self, Biome};
use crate::calendar::{self, Moment, Phase, Season};
use crate::config::{self, Config};
use crate::looks;
use crate::snow::{self, Keep, Land, Sort, Stage};
use crate::{crops, titles, worlds};
use flint_plugin::prelude::*;
use flint_plugin::{AreaPlacing, BlockArea, BlockBoxesKind, ChangeRule, PermissionSpec, TemplateMirror, TemplateTurn, config_text, db, info, storage, warn};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::hash::{BuildHasherDefault, Hasher};

/// Ticks between two looks at the clock.
const CLOCK: u64 = 20;
/// Looks at the clock between two times that the calendar is saved.
const SAVE: u64 = 60;
/// Chunks noted in one statement.
const TOGETHER: usize = 100;
const SET: &str = "seasons.set";
/// Plugins that look after crops themselves say so on these topics.
const FARMING: &str = "homegrown:here";
const FARM: &str = "homegrown";

/// Thousands of chunks are looked up every second while snow is laid. The hash of Rust's own maps
/// takes much of that time; this one is enough for places.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_i32(*b as i32));
    }

    fn write_i32(&mut self, n: i32) {
        self.0 = (self.0 ^ n as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type Chunks<T> = HashMap<(i32, i32), T, BuildHasherDefault<Quick>>;
type ChunkSet = HashSet<(i32, i32), BuildHasherDefault<Quick>>;

/// How far a chunk is, and what in it is not ours.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    stage: Stage,
    keep: Option<Box<Keep>>,
}

pub struct Seasons {
    cfg: Config,
    /// How often the clock was looked at.
    looks: u64,
    /// How long the year has gone, in ticks since the first morning of the first spring.
    ticks: u64,
    /// The time of day when that was counted.
    day: u32,
    /// Biomes of this world that have seasons.
    here: Vec<&'static Biome>,
    by_id: HashMap<&'static str, &'static Biome>,
    /// What the biomes wear.
    phase: Phase,
    season: Season,
    /// The last step other plugins were told of.
    told: (Season, u32),
    /// Whether another plugin looks after the crops.
    farmed: bool,
    sorts: HashMap<String, Sort>,
    land: Chunks<Row>,
    /// Chunks that have work, the nearest last.
    queue: Vec<(i32, i32)>,
    /// The timer that works them off, while there are any.
    worker: Option<u32>,
    /// Chunks whose row in the database is not what `land` says. Each write is a transaction of
    /// its own, so they are written together, once a second.
    unsaved: ChunkSet,
    /// Where players are that have nothing left to do around them, at this point of the year.
    rest: (Stage, bool, Vec<(i32, i32)>),
    /// Whether the plugin hears of blocks that players place.
    placing: bool,
}

fn color(m: &Moment) -> String {
    format!("{}{}§r", m.season.color(), m.season.name())
}

impl Seasons {
    fn moment(&self) -> Moment {
        Moment::at(self.ticks, self.cfg.days)
    }

    fn save(&self) {
        if let Err(e) = storage::set("year/ticks", format!("{} {} {}", self.ticks, self.cfg.days, self.day)) {
            warn!("the calendar could not be saved: {e}");
        }
    }

    /// Biomes put on what goes with the time of the year.
    fn wear(&mut self, phase: Phase) {
        let look = |b: &Biome| (phase != Phase::Summer).then(|| format!("seasons:{}", looks::name(b, phase)));
        let all: Vec<(String, Option<String>)> = self.here.iter().map(|b| (b.id.to_string(), look(b))).collect();
        if let Err(e) = server::set_biome_looks(&all) {
            warn!("biomes cannot change their looks: {e}");
        }
        self.phase = phase;
    }

    /// What other plugins are told.
    fn message(&self) -> String {
        let m = self.moment();
        let mut out = format!("{{\"season\":\"{}\",\"progress\":{:.3},\"day\":{},\"days\":{},\"year\":{},\"biomes\":[", m.season.id(), m.progress, m.day, m.days, m.year);
        for (i, b) in self.here.iter().enumerate() {
            let _ = write!(out, "{}\"{}\"", if i > 0 { "," } else { "" }, b.id);
        }
        out += "],\"foliage\":{";
        if self.phase != Phase::Summer {
            for (i, b) in self.here.iter().enumerate() {
                let _ = write!(out, "{}\"{}\":\"{}\"", if i > 0 { "," } else { "" }, b.id, looks::hex(looks::colors(b, self.phase).leaves));
            }
        }
        out + "}}"
    }

    /// Which changes of blocks this plugin wants to hear of: those of crops, when it has a say.
    fn listen(&self) {
        let rules = if self.cfg.crops && !self.farmed && crops::rests(self.season) > 0 {
            vec![ChangeRule::before(crops::CROPS.iter().copied()).with_turns().caused_by([BlockCause::RandomTick])]
        } else {
            Vec::new()
        };
        if let Err(e) = server::hear_changes(&rules) {
            warn!("crops cannot be looked after: {e}");
        }
    }

    /// Whatever changes with the date.
    fn turn(&mut self, announce: bool) {
        let m = self.moment();
        if m.phase() != self.phase {
            self.wear(m.phase());
        }
        if m.season != self.season {
            self.season = m.season;
            self.listen();
            self.save();
            if announce {
                info!("{} of year {} begins", m.season.name(), m.year);
                if self.cfg.titles {
                    for p in server::online_players().iter().filter(|p| p.dimension() == Dimension::Overworld) {
                        let name = color(&m);
                        if !titles::show(p, &name, m.season.greeting()) {
                            p.send_title(&name, m.season.greeting());
                        }
                    }
                }
            }
        }
        let step = (m.season, (m.progress * 20.0) as u32);
        if step != self.told {
            self.told = step;
            server::publish("seasons:now", &self.message());
        }
    }

    fn clock(&mut self) {
        let day = server::time_of_day();
        self.ticks += calendar::since(self.day, day);
        self.day = day;
        self.turn(true);
        if self.looks % SAVE == 0 {
            self.save();
        }
    }

    // ----- snow and ice -----

    fn note(&mut self, at: (i32, i32), row: Row) {
        // What is bare and has nothing to remember needs no row, but in the days when chunks are
        // looked at for the first time: that saves the second look.
        if row.stage == Stage::Bare && row.keep.is_none() && !snow::looks_ahead(&self.moment()) {
            self.land.remove(&at);
        } else {
            self.land.insert(at, row);
        }
        self.unsaved.insert(at);
    }

    /// Writes down what was noted.
    fn write(&mut self) {
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.unsaved).into_iter().partition(|at| self.land.contains_key(at));
        for some in kept.chunks(TOGETHER) {
            let values: Vec<DbValue> = some.iter().flat_map(|at| {
                let row = &self.land[at];
                [at.0.into(), at.1.into(), (row.stage as i64).into(), row.keep.as_ref().map(|k| k.to_vec()).into()]
            }).collect();
            wrote(some.len(), db::execute(&format!("INSERT OR REPLACE INTO land (x, z, stage, keep) VALUES {}", vec!["(?, ?, ?, ?)"; some.len()].join(", ")), &values));
        }
        for some in gone.chunks(TOGETHER) {
            let values: Vec<DbValue> = some.iter().flat_map(|at| [at.0.into(), at.1.into()]).collect();
            wrote(some.len(), db::execute(&format!("DELETE FROM land WHERE (x, z) IN (VALUES {})", vec!["(?, ?)"; some.len()].join(", ")), &values));
        }
    }

    /// What players place matters only in chunks that have a row.
    fn heed(&mut self) {
        let placing = !self.land.is_empty();
        if placing != self.placing {
            match server::hear("on_block_place", placing) {
                Ok(()) => self.placing = placing,
                Err(e) => warn!("placed blocks cannot be heard of: {e}"),
            }
        }
    }

    fn sort(&mut self, state: &str) -> Sort {
        if let Some(s) = self.sorts.get(state) {
            return *s;
        }
        let s = snow::sort(state).unwrap_or_else(|| {
            let boxes = server::block_boxes(state, BlockBoxesKind::Solid).unwrap_or_default();
            // (One box is enough to know a full top: those of stairs and slabs that have one, too.)
            let full = boxes.iter().any(|b| b.from.x <= 0.0 && b.from.z <= 0.0 && b.to.x >= 1.0 && b.to.z >= 1.0 && b.to.y == 1.0);
            if full { Sort::Bears(false) } else { Sort::Other }
        });
        self.sorts.insert(state.into(), s);
        s
    }

    fn wants(&self, at: (i32, i32), stage: Stage, ahead: bool) -> bool {
        match self.land.get(&at) {
            Some(r) => r.stage != stage,
            None => stage != Stage::Bare || ahead,
        }
    }

    /// Which chunks round the players have work, the nearest last.
    fn find(&mut self) {
        let m = self.moment();
        let (stage, ahead) = (Stage::of(&m), snow::looks_ahead(&m));
        let mut at: Vec<(i32, i32)> = server::online_players().iter().filter(|p| p.dimension() == Dimension::Overworld).map(|p| p.block_pos()).map(|p| (p.x >> 4, p.z >> 4)).collect();
        at.sort_unstable();
        at.dedup();
        self.queue.clear();
        if at.is_empty() || self.land.is_empty() && stage == Stage::Bare && !ahead {
            return;
        }
        if (self.rest.0, self.rest.1) != (stage, ahead) {
            self.rest = (stage, ahead, Vec::new());
        }
        let several = at.len() > 1;
        let r = self.cfg.reach;
        let mut found: Vec<(i32, (i32, i32))> = Vec::new();
        let mut seen = ChunkSet::default();
        let mut rest = Vec::new();
        for c in &at {
            // (Around those nothing can have come up since: a chunk only ever goes to this stage.)
            if self.rest.2.binary_search(c).is_ok() {
                rest.push(*c);
                continue;
            }
            let mut done = true;
            for (dx, dz) in (-r..=r).flat_map(|x| (-r..=r).map(move |z| (x, z))).filter(|(x, z)| x * x + z * z <= r * r + r) {
                let chunk = (c.0 + dx, c.1 + dz);
                if self.wants(chunk, stage, ahead) {
                    done = false;
                    if !several || seen.insert(chunk) {
                        found.push((dx * dx + dz * dz, chunk));
                    }
                }
            }
            if done {
                rest.push(*c);
            }
        }
        self.rest.2 = rest;
        found.sort_unstable();
        let loaded = |c: &(i32, i32)| server::is_loaded(BlockPos { dimension: Dimension::Overworld, x: c.0 * 16, y: 64, z: c.1 * 16 });
        self.queue = found.into_iter().map(|f| f.1).filter(loaded).take(self.cfg.chunks * CLOCK as usize).collect();
        self.queue.reverse();
    }

    /// Brings a chunk to where the year is.
    fn bring(&mut self, at: (i32, i32)) {
        let m = self.moment();
        let (stage, ahead) = (Stage::of(&m), snow::looks_ahead(&m));
        if !self.wants(at, stage, ahead) || !server::is_loaded(BlockPos { dimension: Dimension::Overworld, x: at.0 * 16, y: 64, z: at.1 * 16 }) {
            return;
        }
        let Some(c) = server::read_chunk(ChunkPos { dimension: Dimension::Overworld, x: at.0, z: at.1 }) else { return };
        let kinds: Vec<Option<&'static Biome>> = c.biomes.iter().map(|b| self.by_id.get(b.as_str()).copied()).collect();
        let was = self.land.get(&at).cloned();
        if was.is_none() && kinds.iter().all(|k| k.is_none()) {
            // No seasons here: it has nothing to do until the next one.
            self.land.insert(at, Row { stage, keep: None });
            return;
        }
        let sorts: Vec<Sort> = c.palette.iter().map(|p| self.sort(p)).collect();
        let land = Land { min_y: c.min_y, sorts: &sorts, blocks: &c.blocks, light: &c.light, surface: &c.surface, biomes: &|i| kinds[c.surface_biomes[i] as usize] };
        let keep = match was {
            Some(r) => r.keep,
            None => Some(Box::new(snow::first_look(&land, stage != Stage::Bare))).filter(|k| k.iter().any(|b| *b != 0)),
        };
        let changes = snow::work(&land, at.0 * 16, at.1 * 16, stage, keep.as_deref().unwrap_or(&Keep::default()), self.cfg.ice);
        if let Some((y, height, palette, blocks)) = snow::area(&changes, &c.palette) {
            let area = BlockArea { width: 16, height, depth: 16, palette, blocks, data: Vec::new() };
            let how = AreaPlacing { turn: TemplateTurn::None, mirror: TemplateMirror::None, updates: false };
            if let Err(e) = server::set_blocks(BlockPos { dimension: Dimension::Overworld, x: at.0 * 16, y, z: at.1 * 16 }, &area, how) {
                warn!("snow at chunk {} {}: {e}", at.0, at.1);
            }
        }
        self.note(at, Row { stage, keep });
    }

    // ----- commands -----

    fn say(&self, to: &CommandSender, text: &str) {
        match to {
            CommandSender::Player(p) => p.send_message(text),
            CommandSender::Console => info!("{text}"),
        }
    }

    fn about(&self, to: &CommandSender) {
        let m = self.moment();
        self.say(to, &format!("{} §7- Day {}/{}, Year {}", color(&m), m.day, m.days, m.year));
        let next = Season::ALL[(m.season as usize + 1) % 4];
        let left = m.days - m.day + 1;
        self.say(to, &format!("§7{}{} begins in {left} {}.", next.color().to_string() + next.name(), "§7", if left == 1 { "day" } else { "days" }));
        if let CommandSender::Player(p) = to {
            let has = p.dimension() == Dimension::Overworld && self.by_id.contains_key(server::biome(p.block_pos()).as_str());
            self.say(to, if has { "§7This biome experiences seasons." } else { "§7This biome does not change with the seasons." });
        }
    }

    fn set(&mut self, to: &CommandSender, year: u64, season: Season, progress: f64) {
        self.ticks = Moment::ticks(year, season, progress, self.cfg.days);
        self.day = server::time_of_day();
        // A day goes on where it is: the season keeps to whole days.
        self.turn(true);
        self.save();
        self.about(to);
    }
}

/// What a saved calendar says: how long it has gone, if its seasons were as long as now, and the
/// time of day then.
fn read(text: &str, days: u32) -> Option<(u64, u32)> {
    let mut parts = text.split(' ');
    let (ticks, was, day): (u64, u32, u32) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    if was == days || was == 0 {
        return Some((ticks, day));
    }
    let m = Moment::at(ticks, was);
    Some((Moment::ticks(m.year, m.season, m.progress, days), day))
}

fn rows() -> Result<Chunks<Row>, String> {
    db::execute("CREATE TABLE IF NOT EXISTS land (x INTEGER NOT NULL, z INTEGER NOT NULL, stage INTEGER NOT NULL, keep BLOB, PRIMARY KEY (x, z)) WITHOUT ROWID", &[])?;
    let mut out = Chunks::default();
    for r in db::query("SELECT x, z, stage, keep FROM land", &[])?.rows {
        let keep = match &r[3] {
            DbValue::Blob(b) => Keep::try_from(b.as_slice()).ok().map(Box::new),
            _ => None,
        };
        let n = |i: usize| r[i].as_i64().unwrap_or(0);
        out.insert((n(0) as i32, n(1) as i32), Row { stage: Stage::from(n(2)), keep });
    }
    Ok(out)
}

fn wrote(rows: usize, done: Result<u64, String>) {
    if let Err(e) = done {
        warn!("snow in {rows} chunks could not be noted: {e}");
    }
}

impl Plugin for Seasons {
    fn info(info: PluginInfo) -> PluginInfo {
        info.can_use("biometitles", "*")
    }

    fn content() -> Content {
        let cold = config::parse(&config_text(config::DEFAULT)).unwrap_or_default().snow;
        biomes::ALL.iter().flat_map(|b| Phase::LOOKS.map(|p| (b, p))).fold(Content::new(), |c, (b, p)| c.biome_look("seasons", &looks::name(b, p), b.id, &looks::changes(b, p, cold)))
    }

    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        worlds::tables(&["land"])?;
        worlds::storage(&["year/"]);
        let land = rows()?;
        let day = server::time_of_day();
        // (A new world begins when the last snow is gone, at the time of day it has.)
        let (ticks, was) = storage::get("year/ticks").and_then(|t| read(&t, cfg.days)).unwrap_or((calendar::beginning(cfg.days) + day as u64 % calendar::DAY, day));
        let there: HashSet<String> = server::biome_looks().into_iter().map(|l| l.biome).collect();
        let never: Vec<&str> = cfg.never.iter().filter_map(|b| biomes::named(b)).map(|b| b.id).collect();
        let here: Vec<&'static Biome> = biomes::ALL.iter().filter(|b| there.contains(b.id) && !never.contains(&b.id)).collect();
        if here.is_empty() {
            warn!("no biome of this world has seasons");
        }
        server::register_permission(&PermissionSpec { node: SET.into(), description: "Change the current season".into(), default_level: 2 })?;
        Command::new("season").alias("seasons").description("Check or change the current season").usage("/season [next | set <spring | summer | autumn | winter> [percent]]").register()?;
        let mut s = Seasons {
            looks: 0,
            ticks: ticks + calendar::since(was, day),
            day,
            by_id: here.iter().map(|b| (b.id, *b)).collect(),
            here,
            phase: Phase::Summer,
            season: Season::Spring,
            told: (Season::Spring, u32::MAX),
            farmed: server::plugins().iter().any(|p| p.id == FARM),
            sorts: HashMap::new(),
            land,
            queue: Vec::new(),
            worker: None,
            unsaved: ChunkSet::default(),
            rest: (Stage::Bare, false, Vec::new()),
            placing: true,
            cfg,
        };
        s.season = s.moment().season;
        s.wear(s.moment().phase());
        s.listen();
        s.turn(false);
        s.heed();
        server::schedule(CLOCK as u32, CLOCK as u32);
        info!("{} biomes have seasons; it is {}", s.here.len(), s.season.id());
        Ok(s)
    }

    fn disable(&mut self) {
        self.write();
        self.save();
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        if self.worker != Some(task) {
            self.looks += 1;
            self.clock();
            self.write();
            if self.cfg.snow {
                self.find();
            }
            // (Nothing to do most of the year: then there is no call in every tick.)
            if self.queue.is_empty() {
                if let Some(task) = self.worker.take() {
                    server::cancel_task(task);
                }
            } else if self.worker.is_none() {
                self.worker = Some(server::schedule(1, 1));
            }
        } else {
            for _ in 0..self.cfg.chunks {
                let Some(at) = self.queue.pop() else { break };
                self.bring(at);
            }
        }
        self.heed();
        Outcome::Allow
    }

    fn on_block_place(&mut self, _player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        if pos.dimension == Dimension::Overworld && matches!(snow::sort(&block), Some(Sort::Snow(_) | Sort::Ice)) {
            let at = (pos.x >> 4, pos.z >> 4);
            // (In a chunk nobody has looked at yet, the first look finds it.)
            if let Some(mut row) = self.land.get(&at).cloned() {
                snow::keep(row.keep.get_or_insert_default(), (pos.x & 15) as usize + (pos.z & 15) as usize * 16);
                self.note(at, row);
            }
        }
        Outcome::Allow
    }

    fn on_block_change(&mut self, pos: BlockPos, _old: String, _new: String, _cause: BlockCause) -> Outcome {
        if pos.dimension != Dimension::Overworld || !self.cfg.crops || self.farmed {
            return Outcome::Allow;
        }
        let chance = (server::game_time().wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (pos.x as u64) << 20 ^ pos.z as u64).wrapping_mul(0xff51_afd7_ed55_8ccd) >> 33;
        let open = || server::highest_block(pos.dimension, pos.x, pos.z).is_some_and(|y| y <= pos.y + 1);
        if crops::grows(self.season, chance) || !open() || !self.by_id.contains_key(server::biome(pos).as_str()) {
            return Outcome::Allow;
        }
        Outcome::Cancel
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        match topic.as_str() {
            "seasons:ask" => server::publish("seasons:now", &self.message()),
            FARMING if !self.farmed => {
                self.farmed = true;
                self.listen();
            }
            _ => {}
        }
        Outcome::Allow
    }

    fn on_plugin_stop(&mut self, id: String, _why: PluginEnd) -> Outcome {
        if id == FARM && self.farmed {
            self.farmed = false;
            self.listen();
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if args.is_empty() {
            self.about(&sender);
            return Outcome::Allow;
        }
        if let CommandSender::Player(p) = &sender
            && !p.has_permission(SET)
        {
            p.send_message("§cYou don't have permission to change the season.");
            return Outcome::Allow;
        }
        let m = self.moment();
        match args[..] {
            ["next"] => {
                let year = m.year + (m.season == Season::Winter) as u64;
                self.set(&sender, year, Season::ALL[(m.season as usize + 1) % 4], 0.0);
            }
            ["set", season, ref rest @ ..] if rest.len() < 2 => {
                let percent = rest.first().map_or(Ok(0.0), |p| p.trim_end_matches('%').parse::<f64>());
                let (Some(season), Ok(percent @ 0.0..=100.0)) = (Season::named(season), percent) else { return Outcome::Cancel };
                self.set(&sender, m.year, season, percent / 100.0);
            }
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let words: Vec<&str> = match args.len() {
            0 | 1 => vec!["next", "set"],
            2 if args[0] == "set" => Season::ALL.iter().map(|s| s.id()).collect(),
            _ => vec![],
        };
        Some(words.into_iter().map(String::from).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_survives_longer_seasons() {
        let mid_autumn = Moment::ticks(2, Season::Autumn, 0.5, 8);
        assert_eq!(read(&format!("{mid_autumn} 8 500"), 8), Some((mid_autumn, 500)));
        let m = Moment::at(read(&format!("{mid_autumn} 8 500"), 20).unwrap().0, 20);
        assert_eq!((m.year, m.season, m.day), (2, Season::Autumn, 11));
        assert_eq!(read("x", 8), None);
    }
}
