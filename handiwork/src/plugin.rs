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
    plays: bool,
    /// Somebody is close.
    close: bool,
    /// When it is next looked at.
    due: u64,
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
        let mut near: HashMap<BlockPos, f64> = HashMap::new();
        for p in &players {
            let chunk = |v: f64| (v.floor() as i32) >> 4;
            for x in chunk(p.x - wide)..=chunk(p.x + wide) {
                for z in chunk(p.z - wide)..=chunk(p.z + wide) {
                    for pos in self.chunks.get(&(p.dimension, x, z)).into_iter().flatten() {
                        let far = p.distance(&middle(pos));
                        if far <= wide {
                            near.entry(*pos).and_modify(|f| *f = f.min(far)).or_insert(far);
                        }
                    }
                }
            }
        }
        let mut order: Vec<(BlockPos, f64)> = near.into_iter().filter(|(pos, far)| *far <= self.cfg.reach || self.shown.contains_key(pos)).collect();
        if order.len() > self.cfg.most {
            order.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| (a.0.x, a.0.y, a.0.z).cmp(&(b.0.x, b.0.y, b.0.z))));
            order.truncate(self.cfg.most);
        }
        let keep: HashSet<BlockPos> = order.iter().map(|o| o.0).collect();
        let gone: Vec<BlockPos> = self.shown.keys().filter(|p| !keep.contains(*p)).copied().collect();
        for pos in gone {
            self.hide(&pos);
        }
        for (pos, far) in order {
            let s = self.shown.entry(pos).or_default();
            s.close = far <= CLOSE;
            if s.close {
                s.due = s.due.min(self.now + OFTEN);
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

    /// Read what it holds, and bring what is shown of it up to date.
    fn look_at(&mut self, pos: BlockPos) {
        let Some(&b) = self.benches.get(&pos) else { return };
        let Some(mut s) = self.shown.remove(&pos) else { return };
        // (Not all in one tick.)
        s.due = self.now + if s.close { OFTEN } else { SELDOM };
        let front = self.is_clear(room(&pos, Room::Front, b.quarter));
        let above = self.is_clear(room(&pos, Room::Above, b.quarter));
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
        let mut want: Vec<(String, ItemStack, Place, usize, usize)> = Vec::new();
        if free {
            let laid = slots.iter().enumerate().filter_map(|(i, stack)| Some((stack.clone()?, bench::place(b.kind, i)?)));
            let result = hand.and_then(|h| h.result.clone()).map(|r| (r, bench::RESULT));
            for (stack, place) in laid.chain(result) {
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
        for (key, stack, place, i, n) in want {
            if !s.pieces.iter().any(|p| p.0 == key) {
                if let Some(id) = self.put_item(pos, &stack, &place, quarter, i, n) {
                    s.pieces.push((key, id));
                }
            }
        }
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

    fn tick(&mut self) {
        self.now += 1;
        if self.now % LOOK == 0 {
            self.look_who_is_near();
            self.sparked.retain(|_, t| *t + 20 > self.now);
        }
        let mut due: Vec<BlockPos> = self.dirty.drain().collect();
        due.extend(self.shown.iter().filter(|(_, s)| s.due <= self.now).map(|(p, _)| *p));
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
        let start = Instant::now();
        self.tick();
        self.spent += start.elapsed();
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
