//! What the game is asked and told: the blocks round the listeners, the sounds on their way to them, and
//! what they hear instead. All of it is done within a set amount of work for each tick: what does not
//! fit waits, and is heard as the game has it until then.

use crate::blocks::stuff;
use crate::land::{ByNumbers, C, Land, P, Store, UP, block, len, sub};
use crate::trace::{self, Finder, Hearing, Play, Room};
use flint_plugin::BlockArea;
use flint_plugin::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;

/// What is done in a tick at most: columns of blocks read, rooms and ways worked out.
const READS: usize = 6;
const ROOMS: usize = 3;
const WAYS: usize = 12;
/// How many sounds of a tick have an echo for one listener, and how much of it may wait to be played.
const ECHOES: usize = 4;
const WAITING: usize = 48;
/// How long a way or a room is good for, unless something changes.
const GOOD: u64 = 40;
/// How often it is asked in which chunks blocks changed, and whether something is to be read.
const LOOK: u64 = 5;

fn point(l: &Location) -> P {
    [l.x, l.y, l.z]
}

fn number(d: Dimension) -> u32 {
    match d {
        Dimension::Overworld => 0,
        Dimension::Nether => 1,
        Dimension::TheEnd => 2,
        Dimension::Other(n) => n,
    }
}

/// Whether a sound is short and hard enough to leave a cave humming.
fn knocks(sound: &str) -> bool {
    let is = |parts: &[&str]| parts.iter().any(|p| sound.contains(p));
    is(&["anvil", "explode", ".break", ".place", "door.", "gate.", "chest.close", "piston", ".attack", "firework", ".shoot", "shield.block", "wind_burst", "mace", "bell"])
}

struct Ear {
    dim: u32,
    land: Land,
    /// The store's version and how much news it had when the land was put together, and when it was looked
    /// whether all is there.
    version: u64,
    told: usize,
    looked: u64,
    room: Room,
    /// Where and when that was worked out, and whether the land has been the same ever since.
    at: P,
    made: Option<u64>,
    same: bool,
}

/// Who hears the sounds of a tick.
struct Listener<'a> {
    player: i32,
    at: &'a Location,
    ear: P,
    known: Option<&'a Ear>,
    /// How many of these sounds had an echo for them.
    echoes: usize,
}

/// Something to be played later.
struct Later {
    when: u64,
    player: i32,
    sound: Rc<str>,
    category: SoundCategory,
    at: Location,
    volume: f32,
    pitch: f32,
}

/// How far a way is and where it comes round the last corner, when that was found, and among which blocks.
type Way = (u64, u64, Option<(f64, P)>);

#[derive(Default)]
pub struct Engine {
    store: Store,
    /// The numbers of blocks by their names.
    kinds: HashMap<String, u8>,
    /// How low and how high each dimension goes, and up to where its changes are known.
    heights: HashMap<u32, (i32, i32)>,
    changes: ByNumbers<u32, u64>,
    /// The dimensions whose changes were asked for in this tick.
    asked: Vec<u32>,
    ears: ByNumbers<i32, Ear>,
    ways: ByNumbers<(u32, C, C), Way>,
    finder: Finder,
    later: Vec<Later>,
    /// What is left of this tick's work.
    tick: u64,
    left: [usize; 3],
}

impl Engine {
    fn begin(&mut self) -> u64 {
        let now = server::current_tick();
        if self.tick != now {
            self.tick = now;
            self.left = [READS, ROOMS, WAYS];
            self.asked.clear();
        }
        now
    }

    fn kind(&mut self, state: &str) -> u8 {
        if let Some(k) = self.kinds.get(state) {
            return *k;
        }
        let (solid, full) = server::get_block_info(state).map_or((false, false), |i| (i.solid, i.full_cube));
        let k = self.store.kind(stuff(state, solid, full));
        self.kinds.insert(state.into(), k);
        k
    }

    /// Reads a column of three sections. Where nothing is loaded there is air, until it is looked at again.
    fn read(&mut self, dimension: Dimension, c: C, now: u64) {
        let dim = number(dimension);
        let (lowest, highest) = *self.heights.entry(dim).or_insert_with(|| {
            let all = server::dimensions();
            all.iter().find(|d| d.dimension == dimension).map_or((-64, 319), |d| (d.lowest, d.highest))
        });
        let (from, to) = ((c[1] - UP) * 16, (c[1] + UP) * 16 + 15);
        let (low, high) = (from.max(lowest), to.min(highest));
        let area = if low > high { None } else { BlockArea::read(BlockPos::in_dimension(dimension, c[0] * 16, low, c[2] * 16), BlockPos::in_dimension(dimension, c[0] * 16 + 15, high, c[2] * 16 + 15)).ok() };
        let there = area.is_some() || low > high;
        let mut cells = vec![0u8; ((to - from + 1) * 256) as usize];
        if let Some(a) = area {
            let kinds: Vec<u8> = a.palette.iter().map(|s| self.kind(s)).collect();
            for (cell, b) in cells[((low - from) * 256) as usize..].iter_mut().zip(&a.blocks) {
                *cell = kinds[*b as usize];
            }
        }
        for (y, cells) in (c[1] - UP..).zip(cells.chunks(4096)) {
            self.store.put(dim, [c[0], y, c[2]], cells, now);
        }
        if !there {
            self.store.changed(dim, c[0], c[2]);
        }
    }

    /// Knows the blocks round a listener, and the room they are in.
    fn listen(&mut self, player: i32, ears: &Location, now: u64) {
        let (dim, ear) = (number(ears.dimension), point(ears));
        let known = self.ears.get(&player).filter(|e| e.dim == dim && e.land.middle == block(ear).map(|v| v >> 4));
        let looked = known.map_or(0, |e| e.looked);
        let mut all = true;
        if known.is_none() || looked + LOOK <= now {
            let last = self.changes.get(&dim).copied();
            // (All listeners of a dimension ask once.)
            if (last.is_none() || now.is_multiple_of(LOOK) || looked + 2 * LOOK <= now) && !self.asked.contains(&dim) {
                self.asked.push(dim);
                let news = server::changed_chunks(ears.dimension, last.unwrap_or(0));
                if last.is_some() {
                    news.chunks.iter().for_each(|c| self.store.changed(dim, c.x, c.z));
                }
                self.changes.insert(dim, news.upto);
            }
            for &c in self.store.missing(dim, ear, now).iter() {
                if self.left[0] == 0 {
                    all = false;
                    break;
                }
                self.left[0] -= 1;
                self.read(ears.dimension, c, now);
            }
        }
        let (version, told) = (self.store.version, self.store.told());
        let new = || Ear { dim, land: self.store.view(dim, ear), version, told, looked: 0, room: Room::default(), at: ear, made: None, same: false };
        let e = self.ears.entry(player).or_insert_with(new);
        if e.dim != dim {
            *e = new();
        } else if e.land.middle != block(ear).map(|v| v >> 4) {
            (e.land, e.version, e.told, e.same) = (self.store.view(dim, ear), version, told, false);
        } else if e.version != version {
            e.same &= !self.store.renew(dim, &mut e.land, e.told);
            (e.version, e.told) = (version, told);
        }
        if looked + LOOK <= now || !all {
            e.looked = if all { now } else { 0 };
        }
        if self.left[1] > 0 && e.made.is_none_or(|t| t + GOOD <= now || len(sub(e.at, ear)) > 2.0) {
            self.left[1] -= 1;
            // (For somebody who stands still among blocks that stay it would only come out the same again.)
            if !e.same || e.at != ear {
                (e.room, e.at, e.same) = (trace::room(&e.land, ear), ear, true);
            }
            e.made = Some(now);
        }
    }

    /// What becomes of a sound for one listener whose surroundings are known.
    fn hear(&mut self, known: Option<&Ear>, ear: P, own: bool, p: P, volume: f64, reach: f64) -> Hearing {
        let Some(e) = known else { return Hearing::default() };
        let wall = if own { None } else { trace::walled(&e.land, ear, p) };
        let way = wall.and_then(|(p, _)| {
            let key = (e.dim, block(ear), block(p));
            if let Some((when, version, way)) = self.ways.get(&key)
                && (*version == e.version || when + 5 > self.tick)
                && when + GOOD > self.tick
            {
                return *way;
            }
            if self.left[2] == 0 {
                return None;
            }
            self.left[2] -= 1;
            let way = self.finder.way(&e.land, ear, p, reach.min(32.0) * 1.6);
            self.ways.insert(key, (self.tick, e.version, way));
            way
        });
        let (p, lost) = wall.map_or((p, None), |(p, lost)| (p, Some(lost)));
        trace::hear(&e.room, ear, p, volume, reach, lost, way)
    }

    /// Has what comes back from the walls played in time.
    fn echo(&mut self, player: i32, ears: &Location, (category, sound): (SoundCategory, &str), pitch: f32, heard: &Hearing) {
        if heard.echoes.is_empty() || self.later.len() > WAITING * 8 || self.later.iter().filter(|l| l.player == player).count() > WAITING {
            return;
        }
        let name: Rc<str> = sound.into();
        let ear = point(ears);
        for play in &heard.echoes {
            let (p, volume) = trace::placed(ear, play);
            let at = Location::in_dimension(ears.dimension, p[0], p[1], p[2]);
            self.later.push(Later { when: self.tick + play.after as u64, player, sound: name.clone(), category, at, volume: volume as f32, pitch });
        }
        if heard.hum > 0.15 && knocks(sound) {
            self.around(player, ears, category, "hum", heard.hum * 0.3, 1);
        }
    }

    /// Plays a recording of Earshot's own on both sides of a listener.
    fn around(&mut self, player: i32, ears: &Location, category: SoundCategory, name: &str, loud: f64, after: u32) {
        let yaw = f64::from(ears.yaw).to_radians();
        for (side, by) in [("left", 3.0), ("right", -3.0)] {
            let at = Location::in_dimension(ears.dimension, ears.x + yaw.cos() * by, ears.y, ears.z + yaw.sin() * by);
            let volume = (loud / (1.0 - 3.0 / 16.0)) as f32;
            self.later.push(Later { when: self.tick + after as u64, player, sound: format!("earshot:{name}_{side}").into(), category, at, volume, pitch: 1.0 });
        }
    }

    /// All that is about to be heard in this tick.
    pub fn sounds(&mut self, sounds: &[HeardSound], hearers: &[Hearer]) -> Vec<HeardAs> {
        let now = self.begin();
        for h in hearers {
            self.listen(h.player, &h.ears, now);
        }
        // (Out of the engine for now, so that each listener is looked up once and not for every sound.)
        let known = std::mem::take(&mut self.ears);
        let mut all: Vec<Listener> = hearers.iter().map(|h| Listener { player: h.player, at: &h.ears, ear: point(&h.ears), known: known.get(&h.player), echoes: 0 }).collect();
        let mut out = Vec::new();
        for (i, s) in (0u32..).zip(sounds) {
            let p = [s.at.x, s.at.y, s.at.z];
            let blast = s.sound == "minecraft:entity.generic.explode";
            let mut next = 0;
            for &player in &s.hearers {
                // (A sound names its listeners in the order they all are in.)
                let Some(n) = (next..all.len()).chain(0..next).find(|n| all[*n].player == player) else { continue };
                next = n + 1;
                let Listener { at, ear, known, .. } = all[n];
                let d = len(sub(p, ear));
                if d >= s.carries as f64 {
                    continue;
                }
                let own = s.source == Some(player) || d < 1.3;
                let heard = self.hear(known, ear, own, p, s.volume as f64, s.carries as f64);
                if let Some(play) = heard.instead {
                    out.push(HeardAs { sound: i, player, instead: played(&s.sound, ear, &play, s.pitch) });
                }
                if !heard.echoes.is_empty() && all[n].echoes < ECHOES {
                    all[n].echoes += 1;
                    self.echo(player, at, (s.category, &s.sound), s.pitch, &heard);
                }
                if blast {
                    self.around(player, at, s.category, "rumble", (1.0 - d / s.carries as f64) * 0.5, 1 + (d / 17.0) as u32);
                }
            }
        }
        self.ears = known;
        if self.ways.len() > 2000 {
            let now = self.tick;
            self.ways.retain(|_, w| w.0 + GOOD > now);
        }
        if self.tick.is_multiple_of(200) {
            self.store.tidy(self.tick);
        }
        out
    }

    /// Plays one sound for one player, as the walls have it.
    pub fn play(&mut self, player: i32, sound: &str, source: &Location) {
        let Some(ears) = server::eye_location(player).filter(|a| a.dimension == source.dimension) else { return };
        let now = self.begin();
        self.listen(player, &ears, now);
        let ear = point(&ears);
        let known = self.ears.remove(&player);
        let heard = self.hear(known.as_ref(), ear, false, point(source), 1.0, 16.0);
        self.ears.extend(known.map(|e| (player, e)));
        let at = |v: Vec3| Location::in_dimension(ears.dimension, v.x, v.y, v.z);
        match heard.instead {
            None => server::play_sound_as(SoundCategory::Block, sound, *source, 1.0, 1.0, Some(player)),
            Some(play) => played(sound, ear, &play, 1.0).iter().for_each(|s| server::play_sound_as(SoundCategory::Block, &s.sound, at(s.at), s.volume, s.pitch, Some(player))),
        }
        self.echo(player, &ears, (SoundCategory::Block, sound), 1.0, &heard);
    }

    /// Plays what is due. Tells whether there is more to come.
    pub fn go_on(&mut self) -> bool {
        let now = server::current_tick();
        self.later.retain(|l| {
            if l.when > now {
                return true;
            }
            server::play_sound_as(l.category, &l.sound, l.at, l.volume, l.pitch, Some(l.player));
            false
        });
        !self.later.is_empty()
    }
    pub fn waits(&self) -> bool {
        !self.later.is_empty()
    }

    pub fn forget(&mut self, player: i32) {
        self.ears.remove(&player);
        self.later.retain(|l| l.player != player);
    }
}

/// A sound as `play` has it: nothing at all if that is too faint to hear.
fn played(sound: &str, ear: P, play: &Play, pitch: f32) -> Vec<PlayedSound> {
    if play.loud < trace::FAINT / 2.0 {
        return Vec::new();
    }
    let (p, volume) = trace::placed(ear, play);
    vec![PlayedSound { sound: sound.into(), at: Vec3 { x: p[0], y: p[1], z: p[2] }, volume: volume as f32, pitch }]
}
