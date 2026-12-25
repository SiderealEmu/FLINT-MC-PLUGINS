//! The benches in the world, and what players see of them.
//!
//! Flint tells of every bench in the land that is in play (`follow_blocks`). Those near a player
//! get their parts (one of our models, in the place before or above the block, where there is
//! light) and an item display for every thing that lies there. What a block holds is read now and
//! then, and right after a player moved something in it. What lies on a screen, as on a crafting
//! table, is known only from the moves of whoever works there.
//! None of it is ever saved, and the blocks themselves are not touched, so a world stays as it
//! was without the plugin.
//!
//! No display glides or turns by itself (`teleport_duration`), as a real Bedrock client loses
//! those: only a record spins, and that is a model.

use crate::bench::{self, Bench, Keeps, Kind, Place, Room, Way};
use crate::config::{self, Config};
use crate::content;
use crate::item;
use crate::shape;
use flint_plugin::prelude::*;
use flint_plugin::{BlockBoxesKind, BlockNews, BlockPos, Command, CommandSender, Dimension, FollowedBlock, LogLevel, ModelAxis, ModelPose, RecipePlace, ScreenSlot, SlotChange};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// The tag on every display of ours.
const TAG: &str = "handiwork";
/// How often it is seen who is near what, in ticks.
const LOOK: u64 = 10;
/// How often what a block holds is read: near somebody, and further away.
const OFTEN: u64 = 10;
const SELDOM: u64 = 40;
const CLOSE: f64 = 12.0;
/// Benches are looked at in every fifth tick only. (`OFTEN` and `SELDOM` are multiples of it.)
const TURNS: u64 = 5;
/// How many benches that come into sight at once are laid out in one tick.
const AT_ONCE: usize = 20;
/// How much further than `reach` somebody has to go before a bench is let go of.
const SLACK: f64 = 6.0;
/// A record turns as a real one does, 33 times and a third a minute.
const RPM: f32 = 10.0;

/// What is shown of one bench.
#[derive(Default)]
struct Shown {
    /// Its model, and the entity of it.
    part: Option<(&'static str, i32)>,
    /// What each display shows, and the display.
    pieces: Vec<(String, i32)>,
    /// The record on it, whether it turns, and the entity.
    record: Option<(&'static str, bool, i32)>,
    /// What the block holds, as last read.
    holds: Vec<Option<ItemStack>>,
    /// What `pieces` were made from.
    laid: Option<Laid>,
    /// Whether there is room before it and above it, once that is known.
    room: Option<[bool; 2]>,
    plays: bool,
    /// Somebody is close.
    close: bool,
    /// When it is next looked at.
    due: u64,
    /// When somebody was last seen near it.
    near: u64,
}

/// All that decides how the items on a bench lie.
#[derive(PartialEq)]
struct Laid {
    quarter: u8,
    free: bool,
    slots: Vec<Option<ItemStack>>,
    result: Option<ItemStack>,
}

/// What somebody has lying on the screen of a bench.
struct Hand {
    pos: BlockPos,
    slots: Vec<Option<ItemStack>>,
    /// The side they stand at.
    quarter: u8,
    result: Option<ItemStack>,
    since: u64,
}

type Chunk = (Dimension, i32, i32);

fn chunk_of(p: &BlockPos) -> Chunk {
    (p.dimension, p.x >> 4, p.z >> 4)
}

/// When a bench is next looked at, if that is every so many ticks. They take turns, so that they are
/// not all looked at in the same tick, but some together, as the first question to the server in a tick
/// takes much longer than the next.
fn turn(p: &BlockPos, now: u64, every: u64) -> u64 {
    let own = [p.x, p.y, p.z].iter().fold(0u32, |n, v| (n ^ *v as u32).wrapping_mul(0x9E37_79B1).rotate_left(15)) as u64 * TURNS;
    now + every - (now + own) % every
}

/// The middle of a block.
fn middle(p: &BlockPos) -> Location {
    Location { dimension: p.dimension, x: p.x as f64 + 0.5, y: p.y as f64 + 0.5, z: p.z as f64 + 0.5, yaw: 0.0, pitch: 0.0 }
}

/// A place on a bench (in sixteenths of its block) in the world.
fn spot(p: &BlockPos, at: [f32; 3], yaw: f32) -> Location {
    let [x, y, z] = at.map(|v| v as f64 / 16.0);
    Location { dimension: p.dimension, x: p.x as f64 + x, y: p.y as f64 + y, z: p.z as f64 + z, yaw, pitch: 0.0 }
}

/// The place where a bench's parts or items are.
fn room(p: &BlockPos, room: Room, quarter: u8) -> BlockPos {
    let (dx, dy, dz) = match (room, quarter) {
        (Room::Above, _) => (0, 1, 0),
        (Room::Front, 1) => (1, 0, 0),
        (Room::Front, 2) => (0, 0, 1),
        (Room::Front, 3) => (-1, 0, 0),
        (Room::Front, _) => (0, 0, -1),
    };
    p.offset(dx, dy, dz)
}

pub struct Handiwork {
    cfg: Config,
    benches: HashMap<BlockPos, Bench>,
    chunks: HashMap<Chunk, Vec<BlockPos>>,
    shown: HashMap<BlockPos, Shown>,
    /// By the player who works there.
    hands: HashMap<i32, Hand>,
    /// To look at in the next tick.
    dirty: HashSet<BlockPos>,
    /// No bench is due before this tick.
    next: u64,
    /// The last change of the land that was heard of, by dimension.
    heard: HashMap<Dimension, u64>,
    /// Whether a block leaves room for what we show in its place.
    clear: HashMap<String, bool>,
    blocks: HashMap<String, bool>,
    sparked: HashMap<BlockPos, u64>,
    now: u64,
    spent: Duration,
    ticks: u32,
    last: f64,
}

impl Handiwork {
    // ---------- which benches ----------

    fn found(&mut self, pos: BlockPos, block: &str) {
        let Some(b) = bench::read(block) else { return self.lost(&pos) };
        let was = self.benches.insert(pos, b);
        if was.is_none() {
            self.chunks.entry(chunk_of(&pos)).or_default().push(pos);
        } else if was.is_some_and(|w| (w.kind, w.quarter) != (b.kind, b.quarter)) {
            self.hide(&pos);
        }
        if self.shown.contains_key(&pos) {
            self.dirty.insert(pos);
        }
    }

    fn lost(&mut self, pos: &BlockPos) {
        if self.benches.remove(pos).is_none() {
            return;
        }
        self.hide(pos);
        self.dirty.remove(pos);
        self.hands.retain(|_, h| h.pos != *pos);
        if let Some(all) = self.chunks.get_mut(&chunk_of(pos)) {
            all.retain(|p| p != pos);
            if all.is_empty() {
                self.chunks.remove(&chunk_of(pos));
            }
        }
    }

    fn hide(&mut self, pos: &BlockPos) {
        let Some(s) = self.shown.remove(pos) else { return };
        let ids = s.part.iter().map(|p| p.1).chain(s.pieces.iter().map(|p| p.1)).chain(s.record.iter().map(|r| r.2));
        for id in ids {
            server::remove_entity(id);
        }
    }

    /// Benches near a player are shown, those that nobody is near any more are let go.
    fn look_who_is_near(&mut self) {
        let players: Vec<Location> = server::online_players().iter().map(|p| p.location).collect();
        let wide = self.cfg.reach + SLACK;
        let mut order: Vec<(BlockPos, f64)> = Vec::new();
        let mut here: Vec<&Location> = Vec::new();
        for ((dimension, x, z), all) in &self.chunks {
            // How far somebody is from a chunk along one axis.
            let off = |v: f64, chunk: i32| (v - (chunk as f64 * 16.0 + 8.0)).abs() - 8.0;
            here.clear();
            here.extend(players.iter().filter(|p| p.dimension == *dimension && off(p.x, *x) <= wide && off(p.z, *z) <= wide));
            if here.is_empty() {
                continue;
            }
            for pos in all {
                let m = middle(pos);
                let far = here.iter().map(|p| (p.x - m.x).powi(2) + (p.y - m.y).powi(2) + (p.z - m.z).powi(2)).fold(f64::MAX, f64::min).sqrt();
                if far <= self.cfg.reach || far <= wide && self.shown.contains_key(pos) {
                    order.push((*pos, far));
                }
            }
        }
        if order.len() > self.cfg.most {
            order.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| (a.0.x, a.0.y, a.0.z).cmp(&(b.0.x, b.0.y, b.0.z))));
            order.truncate(self.cfg.most);
        }
        let mut new = 0;
        for (pos, far) in order {
            let s = self.shown.entry(pos).or_insert_with(|| {
                new += 1;
                Shown { due: self.now + ((new - 1) / AT_ONCE) as u64, ..Shown::default() }
            });
            s.near = self.now;
            s.close = far <= CLOSE;
            if s.close {
                s.due = s.due.min(turn(&pos, self.now, OFTEN));
            }
            self.next = self.next.min(s.due);
        }
        let gone: Vec<BlockPos> = self.shown.iter().filter(|(_, s)| s.near != self.now).map(|(p, _)| *p).collect();
        for pos in gone {
            self.hide(&pos);
        }
    }

    /// Where blocks changed, see again whether the benches there have room.
    fn look_around(&mut self) {
        let mut dimensions: Vec<Dimension> = Vec::new();
        for p in self.shown.keys() {
            if !dimensions.contains(&p.dimension) {
                dimensions.push(p.dimension);
            }
        }
        for d in dimensions {
            let news = server::changed_chunks(d, self.heard.get(&d).copied().unwrap_or(0));
            self.heard.insert(d, news.upto);
            for c in news.chunks {
                for pos in self.chunks.get(&(d, c.x, c.z)).cloned().unwrap_or_default() {
                    let Some(was) = self.shown.get(&pos).and_then(|s| s.room) else { continue };
                    let Some(b) = self.benches.get(&pos).copied() else { continue };
                    let is = self.has_room(&pos, &b);
                    if is != was {
                        if let Some(s) = self.shown.get_mut(&pos) {
                            s.room = Some(is);
                        }
                        self.dirty.insert(pos);
                    }
                }
            }
        }
    }

    // ---------- what is seen of one ----------

    fn is_clear(&mut self, pos: BlockPos) -> bool {
        let block = server::get_block(pos);
        if let Some(&known) = self.clear.get(&block) {
            return known;
        }
        // What one can walk through leaves room.
        let clear = server::block_boxes(&block, BlockBoxesKind::Solid).is_none_or(|b| b.is_empty());
        self.clear.insert(block, clear);
        clear
    }

    /// Whether there is room before a bench, and above it.
    fn has_room(&mut self, pos: &BlockPos, b: &Bench) -> [bool; 2] {
        [Room::Front, Room::Above].map(|r| self.is_clear(room(pos, r, b.quarter)))
    }

    /// Read what it holds, and bring what is shown of it up to date.
    fn look_at(&mut self, pos: BlockPos) {
        let Some(&b) = self.benches.get(&pos) else { return };
        let Some(mut s) = self.shown.remove(&pos) else { return };
        s.due = turn(&pos, self.now, if s.close { OFTEN } else { SELDOM });
        self.next = self.next.min(s.due);
        let [front, above] = match s.room {
            Some(known) => known,
            None => self.has_room(&pos, &b),
        };
        // (`look_around` hears of changes in the bench's own chunk. What is in the next one is asked
        // for every time: it may not be loaded yet, and nothing tells when it is.)
        s.room = (chunk_of(&room(&pos, Room::Front, b.quarter)) == chunk_of(&pos)).then_some([front, above]);
        let is_free = |r: Room| if r == Room::Front { front } else { above };

        if self.cfg.items && b.kind.keeps() == Keeps::Block {
            s.holds = server::container(pos).unwrap_or_default();
            s.plays = b.kind == Kind::Jukebox && s.holds.iter().any(Option::is_some) && server::block_data(pos).is_some_and(|d| d.contains("ticks_since_song_started"));
        }

        let part = b.kind.part(b.lit).filter(|_| self.cfg.parts && is_free(b.kind.room()));
        let stands = s.part.is_some_and(|(_, id)| server::velocity(id).is_some());
        if s.part.map(|p| p.0) != part || s.part.is_some() && !stands {
            let old = s.part.take();
            s.part = part.and_then(|name| Some((name, self.put_part(name, &pos, &b)?)));
            if let Some((_, id)) = old {
                server::remove_entity(id);
            }
        }

        let free = b.kind.items_room().is_none_or(is_free) && b.upright;
        if b.kind == Kind::Jukebox {
            self.turn_record(&pos, &mut s, free);
        } else if self.cfg.items {
            self.lay_out(&pos, &b, &mut s, free);
        }
        self.shown.insert(pos, s);
    }

    fn put_part(&self, name: &str, pos: &BlockPos, b: &Bench) -> Option<i32> {
        let at = middle(&room(pos, b.kind.room(), b.quarter));
        self.put_model(name, at, b.quarter as f32 * 90.0)
    }

    fn put_model(&self, name: &str, at: Location, turned: f32) -> Option<i32> {
        match server::spawn_model(&format!("handiwork:{name}"), at, ModelPose::new(0.0, turned)) {
            Ok(id) => {
                let _ = server::set_saved(id, false);
                Some(id)
            }
            Err(e) => {
                server::log(LogLevel::Debug, &format!("no {name}: {e}"));
                None
            }
        }
    }

    fn turn_record(&self, pos: &BlockPos, s: &mut Shown, free: bool) {
        let disc = s.holds.first().and_then(|d| d.as_ref()).filter(|_| free && self.cfg.items);
        let want = disc.map(|d| content::record(&d.id));
        let there = s.record.is_some_and(|(_, _, id)| server::velocity(id).is_some());
        if s.record.map(|r| r.0) != want || s.record.is_some() && !there {
            if let Some((_, _, id)) = s.record.take() {
                server::remove_entity(id);
            }
            s.record = want.and_then(|name| Some((name, false, self.put_model(name, spot(pos, [8.0, 16.9, 8.0], 0.0), 0.0)?)));
        }
        if let Some((_, turns, id)) = s.record.as_mut().filter(|r| r.1 != s.plays) {
            *turns = s.plays;
            let _ = server::spin_model(*id, ModelAxis::Y, if s.plays { -RPM } else { 0.0 });
        }
    }

    /// Lay out the items of a bench as they are now.
    fn lay_out(&mut self, pos: &BlockPos, b: &Bench, s: &mut Shown, free: bool) {
        let hand = self.hands.values().filter(|h| h.pos == *pos && h.slots.iter().any(Option::is_some)).max_by_key(|h| h.since);
        // Benches that look alike from all sides have their front where somebody works.
        let round = matches!(b.kind, Kind::CraftingTable | Kind::SmithingTable | Kind::EnchantingTable);
        let quarter = hand.map_or(b.quarter, |h| if round { h.quarter } else { b.quarter });
        let slots = hand.map_or(&s.holds, |h| &h.slots);
        let result = hand.and_then(|h| h.result.as_ref());
        let same = s.laid.as_ref().is_some_and(|l| l.quarter == quarter && l.free == free && l.slots == *slots && l.result.as_ref() == result);
        if same && s.pieces.iter().all(|(_, id)| server::velocity(*id).is_some()) {
            return;
        }
        let laid = Laid { quarter, free, slots: slots.clone(), result: result.cloned() };
        let mut want: Vec<(String, ItemStack, Place, usize, usize)> = Vec::new();
        if free {
            let all = laid.slots.iter().enumerate().filter_map(|(i, stack)| Some((stack.clone()?, bench::place(b.kind, i)?)));
            let result = laid.result.clone().map(|r| (r, bench::RESULT));
            for (stack, place) in all.chain(result) {
                let n = bench::pieces(stack.count, place.pieces);
                for i in 0..n {
                    let key = format!("{quarter} {:?} {i}/{n} {}", place.at, item::snbt(&stack));
                    want.push((key, stack.clone(), place, i, n));
                }
            }
        }
        s.pieces.retain(|(key, id)| {
            let stays = want.iter().any(|w| w.0 == *key) && server::velocity(*id).is_some();
            if !stays {
                server::remove_entity(*id);
            }
            stays
        });
        let wanted = want.len();
        for (key, stack, place, i, n) in want {
            if !s.pieces.iter().any(|p| p.0 == key) {
                if let Some(id) = self.put_item(pos, &stack, &place, quarter, i, n) {
                    s.pieces.push((key, id));
                }
            }
        }
        // (What could not be put there is tried again.)
        s.laid = (s.pieces.len() == wanted).then_some(laid);
    }

    fn put_item(&mut self, pos: &BlockPos, stack: &ItemStack, place: &Place, quarter: u8, i: usize, n: usize) -> Option<i32> {
        let blocks = &mut self.blocks;
        let shape = shape::of(&stack.id, || *blocks.entry(stack.id.clone()).or_insert_with(|| server::get_block_info(&stack.id).is_some()));
        let (turn, shift, up) = match place.way {
            Way::Lies => {
                let l = shape.lying();
                (l.turn, l.shift, l.up)
            }
            Way::Stands => ([0.0, 0.0, 0.0, 1.0], shape.middle.map(|v| -v), shape.size[1] / 2.0),
        };
        // Solid things fill more than a picture does.
        let [x, y, z] = shape.size;
        let solid = x.min(z) > y * 0.45;
        let size = place.size / 16.0 / x.max(y).max(z) * if solid { 0.8 } else { 1.0 };
        let [side, front] = bench::beside(i, n, place.apart);
        let at = bench::turned([place.at[0] - side, place.at[1] + up * size * 16.0, place.at[2] - front], quarter);
        let at = spot(pos, at, quarter as f32 * 90.0);
        let floats = |v: &[f32]| v.iter().map(|v| format!("{v:.4}f")).collect::<Vec<_>>().join(",");
        let nbt = format!(
            "{{item:{},item_display:\"ground\",Tags:[\"{TAG}\"],transformation:{{translation:[{}],left_rotation:[{}],scale:[{size:.4}f,{size:.4}f,{size:.4}f],right_rotation:[0f,0f,0f,1f]}}}}",
            item::snbt(stack),
            floats(&shift.map(|v| v * size)),
            floats(&turn),
        );
        match server::spawn_entity("minecraft:item_display", at, Some(&nbt)) {
            Ok(id) => {
                let _ = server::set_saved(id, false);
                // Entities made from data turn as the data says, not as the place does.
                server::teleport(id, at);
                Some(id)
            }
            Err(e) => {
                server::log(LogLevel::Debug, &format!("no display for {}: {e}", stack.id));
                None
            }
        }
    }

    // ---------- who works there ----------

    /// Somebody's things are off the bench again.
    fn leaves(&mut self, player: i32) {
        if let Some(h) = self.hands.remove(&player) {
            self.dirty.insert(h.pos);
        }
    }

    fn works(&mut self, player: &Player, pos: BlockPos, kind: Kind, changes: &[SlotChange]) {
        let on_screen: Vec<(usize, &SlotChange)> = changes.iter().filter_map(|c| if let ScreenSlot::Screen(i) = c.slot { Some((i as usize, c)) } else { None }).filter(|(i, _)| *i < 9).collect();
        if on_screen.is_empty() {
            return;
        }
        if self.hands.get(&player.id).is_none_or(|h| h.pos != pos) {
            self.leaves(player.id);
            let m = middle(&pos);
            let quarter = bench::side_of(player.location.x - m.x, player.location.z - m.z);
            self.hands.insert(player.id, Hand { pos, slots: vec![None; 9], quarter, result: None, since: 0 });
        }
        let Some(h) = self.hands.get_mut(&player.id) else { return };
        for (i, c) in on_screen {
            h.slots[i] = c.after.clone();
        }
        h.since = self.now;
        h.result = None;
        if kind == Kind::CraftingTable && self.cfg.result && h.slots.iter().any(Option::is_some) {
            h.result = server::would_make(RecipePlace::Crafting, &h.slots, 3).ok().and_then(|p| Some(p.into_iter().next()?.makes));
        }
        self.dirty.insert(pos);
    }

    /// Whether there is anything to do in this tick. In most there is not.
    fn is_busy(&self) -> bool {
        self.now % LOOK == 0 || self.now >= self.next || !self.dirty.is_empty()
    }

    fn tick(&mut self) {
        if self.now % LOOK == 0 {
            self.look_who_is_near();
            self.look_around();
            self.sparked.retain(|_, t| *t + 20 > self.now);
        }
        let mut due: Vec<BlockPos> = self.dirty.drain().collect();
        if self.now >= self.next {
            // (`look_at` sets it again for those that are looked at now.)
            self.next = u64::MAX;
            for (p, s) in &self.shown {
                if s.due <= self.now {
                    due.push(*p);
                } else {
                    self.next = self.next.min(s.due);
                }
            }
        }
        due.sort_unstable_by_key(|p| (p.x, p.y, p.z));
        due.dedup();
        for pos in due {
            self.look_at(pos);
        }
    }
}

impl Plugin for Handiwork {
    fn content() -> Content {
        content::models().into_iter().fold(Content::new(), |c, m| c.model(m))
    }

    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("handiwork").description("How many workbenches show what is on them, and what that costs").usage("/handiwork").op_level(2).register()?;
        let kinds: Vec<&str> = Kind::ALL.iter().filter(|k| !cfg.leave.iter().any(|l| l == k.name())).flat_map(|k| k.blocks()).copied().collect();
        server::follow_blocks(&kinds, true)?;
        server::schedule(1, 1);
        Ok(Handiwork {
            cfg,
            benches: HashMap::new(),
            chunks: HashMap::new(),
            shown: HashMap::new(),
            hands: HashMap::new(),
            dirty: HashSet::new(),
            next: 0,
            heard: HashMap::new(),
            clear: HashMap::new(),
            blocks: HashMap::new(),
            sparked: HashMap::new(),
            now: 0,
            spent: Duration::ZERO,
            ticks: 0,
            last: 0.0,
        })
    }

    fn disable(&mut self) {
        for pos in self.shown.keys().copied().collect::<Vec<_>>() {
            self.hide(&pos);
        }
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.now += 1;
        if self.is_busy() {
            // (Reading the clock costs more than a tick with nothing to do.)
            let start = Instant::now();
            self.tick();
            self.spent += start.elapsed();
        }
        self.ticks += 1;
        if self.ticks == 100 {
            self.last = self.spent.as_secs_f64() * 1000.0 / 100.0;
            (self.spent, self.ticks) = (Duration::ZERO, 0);
        }
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        for b in blocks {
            match b.news {
                BlockNews::Here | BlockNews::Turned => self.found(b.pos, &b.block),
                BlockNews::Gone | BlockNews::Away => self.lost(&b.pos),
            }
        }
        Outcome::Allow
    }

    fn on_move_items(&mut self, player: Player, _screen: String, block: Option<BlockPos>, _entity: Option<i32>, changes: Vec<SlotChange>, _dropped: Vec<ItemStack>) -> Outcome {
        let Some((pos, b)) = block.and_then(|p| Some((p, *self.benches.get(&p)?))) else { return Outcome::Allow };
        if !self.cfg.items {
            return Outcome::Allow;
        }
        match b.kind.keeps() {
            Keeps::Screen => self.works(&player, pos, b.kind, &changes),
            // (It moves after this: by the next tick the block has it.)
            Keeps::Block => {
                self.dirty.insert(pos);
            }
            Keeps::Nothing => {}
        }
        Outcome::Allow
    }

    fn on_close_container(&mut self, player: Player, _screen: String, _block: Option<BlockPos>, _entity: Option<i32>) -> Outcome {
        self.leaves(player.id);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.leaves(player.id);
        Outcome::Allow
    }

    fn on_craft(&mut self, player: Player, _item: ItemStack, _recipe: String) -> Outcome {
        let Some(pos) = self.hands.get(&player.id).map(|h| h.pos).filter(|_| self.cfg.effects) else { return Outcome::Allow };
        let table = self.benches.get(&pos).is_some_and(|b| b.kind == Kind::CraftingTable);
        // (A whole stack at once is one knock.)
        if table && self.shown.contains_key(&pos) && self.sparked.get(&pos).is_none_or(|t| *t + 3 < self.now) {
            self.sparked.insert(pos, self.now);
            let _ = server::spawn_particle("minecraft:crit", spot(&pos, [8.0, 20.0, 8.0], 0.0), 5, Vec3::new(0.15, 0.08, 0.15), 0.05, None);
            server::play_sound("minecraft:block.wood.hit", spot(&pos, [8.0, 16.0, 8.0], 0.0), 0.5, 1.2 + (self.now % 5) as f32 * 0.05, None);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, _sender: CommandSender, _command: String, _args: Vec<String>) -> Outcome {
        let items: usize = self.shown.values().map(|s| s.pieces.len() + s.record.is_some() as usize).sum();
        let parts = self.shown.values().filter(|s| s.part.is_some()).count();
        server::reply(&format!("{} workbenches in play, {} near players: {parts} with their parts, {items} items on them. {:.2} ms a tick.", self.benches.len(), self.shown.len(), self.last));
        Outcome::Allow
    }
}
