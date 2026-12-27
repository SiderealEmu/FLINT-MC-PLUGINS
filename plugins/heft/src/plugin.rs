//! The items in the world, and the pictures of them that players see.
//!
//! The game's own dropped items stay what they are: hoppers, belts, mobs and players take them,
//! and they merge, burn and vanish as ever. Clients draw them floating and turning, though, and
//! nothing can tell them not to. So nobody is shown the item itself, but item displays (one for
//! each piece of its pile) that go where it goes, tumble while it falls and lie where it lands.
//! Bedrock players have displays of their own, which never glide: Flint draws those that do with
//! a formula that a real Bedrock client gets wrong (an Xbox showed nothing, or the item beside
//! its place, 2026-12-24). They turn a little every tick instead, and the client smooths the way.
//! The displays are never saved, and the items are shown again when the plugin stops or their
//! chunk goes out of play, so a world stays whole without the plugin.

use crate::config::{self, Config};
use crate::shape::{self, Lying};
use crate::snbt;
use crate::weight::{self, Stuff, Weight};
use crowd::Ball;
use flint_plugin::prelude::*;
use flint_plugin::{BlockPos, ChunkPos, Command, CommandSender, Edition, LogLevel, TeleportCause};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The tag on every display of ours.
const TAG: &str = "heft";
/// Nobody's UUID. It is among those who see an item that we show our way, so that we know the
/// item again after the server stopped short.
const MARK: &str = "68656674-0000-4000-8000-000000000001";
/// How long Java's displays glide to where they are sent, in ticks.
const GLIDE: u32 = 2;
/// A resting item is looked at every so many ticks, and thoroughly every so many (some of those).
const LOOK: u64 = 2;
const LOOK_WELL: u64 = 20;
/// Slower than this along the ground, an item is at rest.
const STILL: f64 = 0.01;
/// An item that is no further than this from where it was has not moved.
const UNMOVED: f64 = 0.004;
/// Something else moves the item (a fan, a bubble column, a blast) when its speed is this far
/// from what falling makes of it. Then its weight does not matter for a while.
const PUSHED: f64 = 0.02;
const PUSHED_FOR: u64 = 20;
/// Items this near a player are ours; further than `LEAVE` from everybody they are the game's
/// again. (Their chunk may be saved any moment then, and the world is to keep them as they were.)
const REACH: f64 = 48.0;
const LEAVE: f64 = 60.0;
/// New items this near a player are found soonest.
const CLOSE: f64 = 16.0;
/// Whether the game counts something this near the edge of a ball as in it, we can't be sure.
const EDGE: f64 = 0.001;
/// Counting the items in a ball costs the game about as much as this many more items in it would,
/// however few there are. So one larger ball is often counted sooner than two (up to `WIDEST`).
const PER_COUNT: usize = 100;
const WIDEST: f64 = 64.0;
/// At most this many sounds of landing in one tick.
const THUDS: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Moving,
    /// In water, and not on the ground.
    Afloat,
    Resting,
}

/// A dropped item of the game, and what is shown for it.
struct Item {
    id: i32,
    kind: String,
    count: u32,
    lying: Lying,
    weight: Weight,
    stuff: Stuff,
    /// How many pieces its pile has, and the displays of them that each edition sees.
    pile: usize,
    java: Vec<i32>,
    bedrock: Vec<i32>,
    state: State,
    at: Location,
    /// How it is turned, and how fast it tumbles.
    yaw: f32,
    pitch: f32,
    spin: f32,
    sway: f32,
    since: u64,
    /// What its speed should be now if nothing but the game and its weight moved it.
    foreseen: Option<Vec3>,
    pushed_until: u64,
    /// Out of a dispenser: machines count on how these fly.
    plain: bool,
    fell: f64,
    in_air: bool,
    /// In water that is still.
    still: bool,
    /// Where that water ends, if it is the topmost block of it.
    top: Option<f64>,
    /// Heavy, in still water: goes to the bottom and stays there.
    sunk: bool,
    /// Lies on something that is no block, and may move with it.
    aboard: bool,
    /// When we last saw all there is to know of it (what it holds, where it is).
    seen: u64,
}

/// A picked up item on its way to who took it.
struct Taken {
    pieces: Vec<i32>,
    until: u64,
}

/// An item that lies about and is not ours.
struct Stranger {
    at: Location,
    /// Whether we ever tried to take it on.
    asked: bool,
    /// It lay still when it was last looked at.
    lies: bool,
}

impl Stranger {
    /// See where it is by now. False when it is gone.
    fn look(&mut self, id: i32) -> bool {
        // (What lay still and has no speed is where it was. That is asked for much sooner than all
        // there is to know of it.)
        let Some(v) = server::velocity(id) else { return false };
        let still = v.x.hypot(v.z) < STILL && v.y.abs() < 0.1;
        if !(still && self.lies) {
            let Some(e) = server::get_entity(id) else { return false };
            self.lies = still && self.at.distance(&e.location) < UNMOVED;
            self.at = e.location;
        }
        true
    }
}

/// Who sees what: the UUIDs of the players of each edition.
#[derive(Default, PartialEq)]
struct Viewers {
    java: Vec<String>,
    bedrock: Vec<String>,
}

impl Viewers {
    fn of(players: &[Player]) -> Viewers {
        let on = |e: Edition| -> Vec<String> {
            let mut all: Vec<String> = players.iter().filter(|p| p.edition == e).map(|p| p.uuid.clone()).collect();
            all.sort_unstable();
            all
        };
        Viewers { java: on(Edition::Java), bedrock: on(Edition::Bedrock) }
    }

    fn any(&self, e: Edition) -> bool {
        !self.on(e).is_empty()
    }

    fn on(&self, e: Edition) -> &Vec<String> {
        if e == Edition::Java { &self.java } else { &self.bedrock }
    }

    /// Who is to see the displays of an edition. (None: only its players are here, so all.)
    fn see(&self, e: Edition) -> Option<&[String]> {
        let other = if e == Edition::Java { Edition::Bedrock } else { Edition::Java };
        self.any(other).then_some(self.on(e))
    }
}

/// Nobody sees the game's own item.
fn nobody() -> [String; 1] {
    [MARK.to_string()]
}

/// Whether we took an item over once (it came back by another way: a portal, or a crash).
fn ours(seen_by: &Option<Vec<String>>) -> bool {
    // (An empty list is what Heft 0.1.0 left.)
    seen_by.as_ref().is_some_and(|by| by.is_empty() || by.iter().any(|u| u == MARK))
}

pub struct Heft {
    cfg: Config,
    viewers: Viewers,
    items: BTreeMap<i32, Item>,
    /// Items that are left as they are.
    others: HashSet<i32>,
    /// All items we know of that are not ours: those `others`, and what is too far from
    /// everybody or too many.
    strangers: BTreeMap<i32, Stranger>,
    /// Who is about to pick up what.
    picked: HashMap<i32, Player>,
    taken: Vec<Taken>,
    blocks: HashMap<String, bool>,
    /// Where the players are, and where there is still to look for items around them.
    places: Vec<Location>,
    close: Vec<Ball>,
    wide: Vec<Ball>,
    now: u64,
    dispensed: u64,
    thuds: usize,
    dice: u32,
    spent: std::time::Duration,
    ticks: u32,
    last: f64,
}

/// The game's own steps for a falling thing.
fn falls(v: Vec3) -> Vec3 {
    Vec3 { x: v.x * 0.98, y: (v.y - 0.04) * 0.98, z: v.z * 0.98 }
}

/// How many items the game has in there. (None: it did not say.)
fn items_in(ball: &Ball) -> Option<usize> {
    counted(&server::run_command(&count_in(ball)))
}

/// The command for it. It is short, since reading it takes the game a third of the time: the place
/// stands in the selector, and the overworld, where the console is, need not be named.
fn count_in(ball: &Ball) -> String {
    let at = &ball.middle;
    let there = if at.dimension == Dimension::Overworld { String::new() } else { format!("in {} ", at.dimension.id()) };
    format!("execute {there}if entity @e[type=item,x={:.6},y={:.6},z={:.6},distance=..{:.6}]", at.x, at.y, at.z, ball.radius)
}

/// All items in there, without anything else that is. (None: the game did not say.)
fn all_items(ball: &Ball) -> Option<Vec<Entity>> {
    server::select(&format!("@e[type=item,distance=..{:.6}]", ball.radius), ball.middle, None).ok()
}

/// What `execute if entity` answered.
fn counted(said: &[String]) -> Option<usize> {
    match said {
        [one] if one == "Test failed" => Some(0),
        [one] => one.strip_prefix("Test passed. Count: ")?.parse().ok(),
        _ => None,
    }
}

/// The same ground in fewer balls, where that takes the game less. `items`: how many there are
/// about in a ball.
fn joined(balls: Vec<Ball>, items: impl Fn(&Ball) -> usize) -> Vec<Ball> {
    let mut out: Vec<Ball> = Vec::with_capacity(balls.len());
    for ball in balls {
        let better = out.iter().enumerate().find_map(|(i, o)| {
            let both = o.with(&ball).filter(|b| b.radius <= WIDEST)?;
            (items(&both) <= items(o) + items(&ball) + PER_COUNT).then_some((i, both))
        });
        match better {
            Some((i, both)) => out[i] = both,
            None => out.push(ball),
        }
    }
    out
}

fn chunk_of(l: &Location) -> (i32, i32) {
    ((l.x.floor() as i32) >> 4, (l.z.floor() as i32) >> 4)
}

fn floats(v: &[f32]) -> String {
    v.iter().map(|v| format!("{v:.4}f")).collect::<Vec<_>>().join(",")
}

/// Still water (a source, not a bubble column): where heavy things sink.
fn still_water(block: &str) -> bool {
    block == "minecraft:water" || block.starts_with("minecraft:water[") && block.contains("level=0]")
}

fn water(block: &str) -> bool {
    let name = block.split('[').next().unwrap_or(block);
    matches!(name, "minecraft:water" | "minecraft:bubble_column" | "minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:seagrass" | "minecraft:tall_seagrass") || block.contains("waterlogged=true")
}

impl Item {
    fn is_heavy(&self) -> bool {
        self.weight == Weight::Heavy
    }

    /// Not all are looked at in the same tick: what each goes by instead of the time.
    fn turn(&self, now: u64) -> u64 {
        now + self.id as u64
    }

    /// Where a piece of the pile goes.
    fn place(&self, i: usize) -> Location {
        let (off, turn) = shape::piled(i, self.pile.max(1), &self.lying);
        let (sin, cos) = (self.yaw as f64).to_radians().sin_cos();
        let (x, z) = (off[0] as f64, off[2] as f64);
        // What tumbles or bobs turns about its middle, and needs room under it.
        let tipped = (self.pitch as f64).to_radians().sin().abs() * self.lying.wide as f64 * 0.8;
        let mut to = self.at.offset(x * cos - z * sin, off[1] as f64 + tipped, x * sin + z * cos);
        if let Some(top) = self.top.filter(|top| self.state == State::Afloat && self.at.y > top - 0.4) {
            // The game keeps what swims a little under the water: show it on top, half in it.
            to.y = top + (off[1] - self.lying.up) as f64 + 0.01;
        }
        Location { yaw: self.yaw + turn, pitch: self.pitch, ..to }
    }

    fn show(&self) {
        for all in [&self.java, &self.bedrock] {
            for (i, &d) in all.iter().enumerate() {
                server::teleport(d, self.place(i));
            }
        }
    }

    fn hide(&mut self) {
        for d in self.java.drain(..).chain(self.bedrock.drain(..)) {
            server::remove_entity(d);
        }
    }

    /// Whether an edition's displays are not as they should be: it has none and players to see
    /// them, or something took them away (a `/kill`, another plugin).
    fn lacks(&self, e: Edition, viewers: &Viewers) -> bool {
        let all = if e == Edition::Java { &self.java } else { &self.bedrock };
        viewers.any(e) && (all.is_empty() || all.iter().any(|&d| server::velocity(d).is_none()))
    }

    /// Make its displays. `stack` is the item as the world's data has it.
    fn draw(&mut self, stack: &str, most: usize, viewers: &Viewers) {
        self.hide();
        self.pile = shape::pieces(self.count, most);
        if viewers.any(Edition::Java) {
            self.java = self.make(stack, GLIDE, viewers.see(Edition::Java));
        }
        if viewers.any(Edition::Bedrock) {
            self.bedrock = self.make(stack, 0, viewers.see(Edition::Bedrock));
        }
    }

    fn make(&self, stack: &str, glide: u32, seen_by: Option<&[String]>) -> Vec<i32> {
        let l = self.lying;
        let nbt = format!(
            "{{item:{stack},item_display:\"ground\",teleport_duration:{glide},shadow_radius:0.15f,shadow_strength:0.75f,Tags:[\"{TAG}\"],\
             transformation:{{translation:[{}],left_rotation:[{}],scale:[1f,1f,1f],right_rotation:[0f,0f,0f,1f]}}}}",
            floats(&l.shift),
            floats(&l.turn),
        );
        let mut made = Vec::with_capacity(self.pile);
        for at in (0..self.pile).map(|i| self.place(i)) {
            match server::spawn_entity("minecraft:item_display", at, Some(&nbt)) {
                Ok(d) => {
                    let _ = server::set_saved(d, false);
                    if seen_by.is_some() {
                        let _ = server::set_seen_by(d, seen_by);
                    }
                    // Entities made from data turn as the data says, not as the place does.
                    server::teleport(d, at);
                    made.push(d);
                }
                Err(e) => server::log(LogLevel::Debug, &format!("no display for {}: {e}", self.kind)),
            }
        }
        made
    }
}

impl Heft {
    fn random(&mut self) -> f32 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }

    fn weigh(&self, kind: &str) -> Weight {
        self.cfg.weights.get(kind).copied().unwrap_or_else(|| weight::weight(kind))
    }

    fn lying(&mut self, kind: &str) -> Lying {
        let blocks = &mut self.blocks;
        shape::of(kind, || *blocks.entry(kind.to_string()).or_insert_with(|| server::get_block_info(kind).is_some())).lying()
    }

    /// Show an item our way, unless it is for show or there are too many. `new`: it has just
    /// come into the world, and nobody has seen it yet.
    fn adopt(&mut self, e: &Entity, new: bool) {
        if self.items.contains_key(&e.id) || self.others.contains(&e.id) {
            return;
        }
        if self.items.len() >= self.cfg.most {
            if !new && ours(&server::seen_by(e.id)) {
                let _ = server::set_seen_by(e.id, None);
            }
            return;
        }
        let (Some(stack), Some(data)) = (&e.item, server::entity_data(e.id)) else { return };
        let seen_by = server::seen_by(e.id);
        if snbt::for_show(&data) || seen_by.is_some() && !ours(&seen_by) {
            self.others.insert(e.id);
            return;
        }
        let Some(raw) = snbt::field(&data, "Item") else { return };
        if server::set_seen_by(e.id, Some(&nobody())).is_err() {
            return;
        }
        let side = if self.random() < 0.5 { -1.0 } else { 1.0 };
        let rests = !new && server::on_ground(e.id);
        let mut it = Item {
            id: e.id,
            kind: stack.id.clone(),
            count: stack.count as u32,
            lying: self.lying(&stack.id),
            weight: self.weigh(&stack.id),
            stuff: weight::stuff(&stack.id),
            pile: 0,
            java: Vec::new(),
            bedrock: Vec::new(),
            state: State::Moving,
            at: e.location,
            yaw: self.random() * 360.0,
            pitch: 0.0,
            spin: side * (9.0 + self.random() * 14.0),
            sway: self.random() * std::f32::consts::TAU,
            since: self.now,
            foreseen: None,
            pushed_until: 0,
            plain: new && self.dispensed == server::current_tick(),
            fell: 0.0,
            in_air: !rests,
            still: false,
            top: None,
            sunk: false,
            aboard: false,
            seen: self.now,
        };
        if !rests {
            it.pitch = 50.0 * it.sway.sin();
        }
        it.draw(raw, self.cfg.pile, &self.viewers);
        self.items.insert(e.id, it);
    }

    /// An item is gone: what is shown of it goes to who took it, or away.
    fn let_go(&mut self, mut it: Item) {
        let Some(p) = self.picked.remove(&it.id).and_then(|p| server::get_player(p.id)) else { return it.hide() };
        if p.location.distance(&it.at) > 8.0 {
            return it.hide();
        }
        // (Clients make this sound themselves, but only for an item they know of.)
        let pitch = 1.4 + self.random() * 0.6;
        for near in server::online_players() {
            if near.location.distance(&p.location) < 16.0 {
                server::play_sound("minecraft:entity.item.pickup", p.location, 0.2, pitch, Some(near.id));
            }
        }
        let pieces: Vec<i32> = it.java.drain(..).chain(it.bedrock.drain(..)).collect();
        for &d in &pieces {
            server::teleport(d, Location { yaw: it.yaw, pitch: it.pitch, ..p.location.offset(0.0, 0.8, 0.0) });
        }
        self.taken.push(Taken { pieces, until: self.now + GLIDE as u64 });
    }

    /// It holds something else now, or more or less of it.
    fn changed(&mut self, it: &mut Item, stack: &ItemStack) {
        let count = stack.count as u32;
        let same = it.kind == stack.id && shape::pieces(it.count, self.cfg.pile) == shape::pieces(count, self.cfg.pile);
        it.count = count;
        if same {
            return;
        }
        it.kind = stack.id.clone();
        (it.lying, it.weight, it.stuff) = (self.lying(&stack.id), self.weigh(&stack.id), weight::stuff(&stack.id));
        if let Some(data) = server::entity_data(it.id) {
            if let Some(raw) = snbt::field(&data, "Item") {
                it.draw(raw, self.cfg.pile, &self.viewers);
            }
        }
    }

    /// It gets new displays if it has not all that it should have.
    fn mend(&mut self, it: &mut Item) {
        if it.lacks(Edition::Java, &self.viewers) || it.lacks(Edition::Bedrock, &self.viewers) {
            if let Some(data) = server::entity_data(it.id) {
                if let Some(raw) = snbt::field(&data, "Item") {
                    it.draw(raw, self.cfg.pile, &self.viewers);
                }
            }
        }
    }

    fn thud(&mut self, it: &Item) {
        if !self.cfg.sounds || self.thuds >= THUDS || it.fell < 0.2 {
            return;
        }
        self.thuds += 1;
        let (sound, loud, pitch) = it.stuff.thud();
        let loud = loud * (it.fell as f32 / 0.5).clamp(0.4, 1.0);
        let pitch = pitch + (self.random() - 0.5) * 0.2;
        server::play_sound(sound, it.at, loud, pitch, None);
    }

    /// One tick of an item that moves. False when it is gone.
    fn moves(&mut self, it: &mut Item) -> bool {
        let Some(e) = server::get_entity(it.id) else { return false };
        let Some(stack) = &e.item else { return false };
        if stack.count as u32 != it.count || stack.id != it.kind {
            self.changed(it, stack);
        }
        let Some(v) = server::velocity(it.id) else { return false };
        if (self.now + it.id as u64) % LOOK_WELL == 0 {
            self.mend(it);
        }
        let ground = server::on_ground(it.id);
        it.seen = self.now;
        let was = std::mem::replace(&mut it.at, e.location);
        let went = was.distance(&it.at);
        let along = v.x.hypot(v.z);

        if self.now % 4 == it.id as u64 % 4 || it.since == self.now {
            let block = server::get_block(it.at.block());
            let wet = water(&block);
            it.still = wet && self.cfg.weight && self.cfg.sink && still_water(&block);
            it.sunk = it.still && it.is_heavy();
            let here = it.at.block();
            let above = BlockPos { y: here.y + 1, ..here };
            it.top = (it.still && !it.sunk && !water(&server::get_block(above))).then(|| above.y as f64 - 1.0 / 9.0);
            if wet && !ground {
                it.state = State::Afloat;
            } else if it.state == State::Afloat {
                it.state = State::Moving;
            }
        }
        if let Some(f) = it.foreseen.take() {
            if it.state == State::Moving && !ground && ((v.x - f.x).abs() > PUSHED || (v.y - f.y).abs() > PUSHED || (v.z - f.z).abs() > PUSHED) {
                it.pushed_until = self.now + PUSHED_FOR;
            }
        }
        let weighs = self.cfg.weight && !it.plain && self.now >= it.pushed_until;
        match it.state {
            State::Afloat => {
                if it.sunk && weighs && along < 0.03 && v.y > -0.12 {
                    server::add_velocity(it.id, Vec3::new(0.0, -0.02, 0.0));
                } else if it.still && weighs && !it.is_heavy() && v.y < 0.05 {
                    // What swims comes up soon.
                    server::add_velocity(it.id, Vec3::new(0.0, (-v.y * 0.25).max(0.012), 0.0));
                }
                it.pitch = 7.0 * (self.now as f32 * 0.13 + it.sway).sin();
                it.yaw += it.spin * 0.04;
                it.in_air = true;
                it.fell = 0.0;
            }
            _ if ground => {
                if std::mem::take(&mut it.in_air) {
                    self.thud(it);
                    it.fell = 0.0;
                    if weighs && it.is_heavy() && along > STILL && !it.sunk {
                        server::set_velocity(it.id, Vec3::new(v.x * 0.35, v.y, v.z * 0.35));
                    }
                }
                it.pitch = 0.0;
            }
            _ => {
                it.in_air = true;
                it.fell = -v.y;
                let mut by = 0.0;
                if weighs {
                    match it.weight {
                        Weight::Heavy => by = -0.025,
                        // A feather falls at a tenth of a block a tick, no faster.
                        Weight::Light if v.y < 0.0 => by = (0.034f64).max(-0.1 - v.y + 0.04),
                        _ => {}
                    }
                    if by != 0.0 {
                        server::add_velocity(it.id, Vec3::new(0.0, by, 0.0));
                    }
                }
                it.foreseen = Some(falls(Vec3::new(v.x, v.y + by, v.z)));
                let t = (self.now - it.since) as f32;
                let (far, fast, turn) = match it.weight {
                    Weight::Light => (32.0, 0.24, 0.3),
                    Weight::Medium => (70.0, 0.42, 1.0),
                    Weight::Heavy => (45.0, 0.3, 0.6),
                };
                it.pitch = far * (t * fast + it.sway).sin();
                it.yaw += it.spin * turn;
            }
        }
        let rests = ground && it.state != State::Afloat && along < STILL && went < UNMOVED;
        if rests {
            it.state = State::Resting;
            let under = server::get_block(BlockPos { y: (it.at.y - 0.1).floor() as i32, ..it.at.block() });
            it.aboard = matches!(under.split('[').next(), Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:water"));
        }
        // What only bobs is moved every other tick.
        if it.state != State::Afloat || self.now % 2 == 0 {
            it.show();
        }
        true
    }

    /// What an item that lies there holds now, and where. False when it is gone.
    fn see(&mut self, it: &mut Item, e: &Entity) -> bool {
        let Some(stack) = &e.item else { return false };
        it.seen = self.now;
        if stack.count as u32 != it.count || stack.id != it.kind {
            self.changed(it, stack);
        }
        if it.at.distance(&e.location) > 0.01 {
            it.at = e.location;
            it.show();
        }
        true
    }

    /// An item that lies there. False when it is gone.
    fn rests(&mut self, it: &mut Item) -> bool {
        let turn = it.turn(self.now);
        if turn % LOOK_WELL == 0 {
            self.mend(it);
        }
        // (Most have been seen with all the others around, see `look_at`.)
        if it.aboard || self.now > it.seen + LOOK_WELL {
            let Some(e) = server::get_entity(it.id) else { return false };
            if !self.see(it, &e) {
                return false;
            }
        }
        if turn % LOOK != 0 {
            return true;
        }
        let Some(v) = server::velocity(it.id) else { return false };
        if !it.sunk && !server::on_ground(it.id) || v.x.hypot(v.z) > STILL || v.y > 0.1 {
            (it.state, it.foreseen, it.since) = (State::Moving, None, self.now);
            it.sway = 0.0;
        } else if it.sunk && v.y > -0.03 {
            // Water lifts it: hold it down.
            server::add_velocity(it.id, Vec3::new(0.0, -0.04 - v.y, 0.0));
        }
        true
    }

    fn tick(&mut self) {
        self.now += 1;
        self.thuds = 0;
        // (All at once out of `self`: each by itself out of the map and back costs as much as
        // asking the server about it.)
        let mut items = std::mem::take(&mut self.items);
        let mut gone = Vec::new();
        for (&id, it) in &mut items {
            let picked = !self.picked.is_empty() && self.picked.contains_key(&id);
            if it.state == State::Resting && !it.aboard && it.turn(self.now) % LOOK != 0 && !picked {
                continue;
            }
            let there = if picked && server::velocity(id).is_none() {
                false
            } else if it.state == State::Resting {
                self.rests(it)
            } else {
                self.moves(it)
            };
            if !there {
                gone.push(id);
            }
        }
        let gone: Vec<Item> = gone.iter().filter_map(|id| items.remove(id)).collect();
        self.items = items;
        for it in gone {
            self.let_go(it);
        }
        self.picked.clear();
        let now = self.now;
        self.taken.retain(|t| {
            if now < t.until {
                return true;
            }
            for &d in &t.pieces {
                server::remove_entity(d);
            }
            false
        });
        self.look_around();
    }

    /// Items come into the world without a word when other plugins drop them, and with chunks
    /// that load. Every five ticks for those close to a player, every twenty for all the others,
    /// and never all players in the same tick.
    fn look_around(&mut self) {
        let now = self.now;
        if now % 400 == 0 {
            self.others.clear();
            self.strangers.clear();
        }
        if now % 5 == 0 {
            let players = server::online_players();
            self.look_who_sees(&players);
            self.places = players.iter().map(|p| p.location).collect();
            self.leave_far(&self.places.clone());
            self.close = joined(crowd::balls(&self.places, CLOSE), |ball| self.items.values().filter(|it| ball.middle.distance(&it.at) <= ball.radius).count());
            if now % 20 == 0 {
                self.wide = crowd::balls(&self.places, REACH);
            }
        }
        // As many a tick as it takes to be through with them in time.
        let share = |left: usize, ticks: u64| left.div_ceil(ticks as usize);
        let wide = share(self.wide.len(), 20 - now % 20);
        for ball in self.wide.drain(..wide).collect::<Vec<_>>() {
            self.look_at(ball, REACH);
            // What is in it has been seen by now.
            self.close.retain(|c| !ball.holds(c));
        }
        let close = share(self.close.len(), 5 - now % 5);
        for ball in self.close.drain(..close).collect::<Vec<_>>() {
            self.look_at(ball, CLOSE);
        }
    }

    /// Take on the items there that are within `reach` of a player.
    fn look_at(&mut self, ball: Ball, reach: f64) {
        // Far around, each item is due for a good look anyway: all at once costs less than one by
        // one. Close by, only when the game has not as many as we know of.
        if reach == REACH || !self.nothing_new(&ball) {
            let Some(there) = all_items(&ball) else { return };
            let seen: HashSet<i32> = there.iter().map(|e| e.id).collect();
            self.strangers.retain(|id, s| ball.middle.distance(&s.at) > ball.radius || seen.contains(id));
            let mut items = std::mem::take(&mut self.items);
            let mut met = Vec::new();
            for e in &there {
                match items.get_mut(&e.id) {
                    // (What moves is looked at every tick.)
                    Some(it) if it.state == State::Resting => _ = self.see(it, e),
                    Some(_) => {}
                    None => met.push(e),
                }
            }
            self.items = items;
            for e in met {
                self.meet(e, reach);
            }
            return;
        }
        let known: Vec<i32> = self.strangers.iter().filter(|(_, s)| ball.middle.distance(&s.at) <= ball.radius).map(|(&id, _)| id).collect();
        for id in known {
            let s = &self.strangers[&id];
            let may = !self.others.contains(&id) && (!s.asked || self.items.len() < self.cfg.most);
            if may && self.near_somebody(&s.at, reach) {
                if let Some(e) = server::get_entity(id) {
                    self.meet(&e, reach);
                }
            }
        }
    }

    /// An item that is not ours: take it on if it is near enough, and else remember it.
    fn meet(&mut self, e: &Entity, reach: f64) {
        let near = self.near_somebody(&e.location, reach);
        // (Asked once, it stays a stranger until there is room.)
        let asked = self.others.contains(&e.id) || self.items.len() >= self.cfg.most && self.strangers.get(&e.id).is_some_and(|s| s.asked);
        if near && !asked {
            self.adopt(e, false);
        }
        if self.items.contains_key(&e.id) {
            self.strangers.remove(&e.id);
        } else {
            let was = self.strangers.get(&e.id);
            let asked = near || was.is_some_and(|s| s.asked);
            let lies = was.is_some_and(|s| s.at.distance(&e.location) < UNMOVED);
            self.strangers.insert(e.id, Stranger { at: e.location, asked, lies });
        }
    }

    fn near_somebody(&self, at: &Location, reach: f64) -> bool {
        self.places.iter().any(|p| p.distance(at) <= reach)
    }

    /// Whether we know every item in there. The game counts them for less than it takes to hand
    /// them over. If the numbers differ, mostly a stranger only moved or is gone, so see to those
    /// first.
    fn nothing_new(&mut self, ball: &Ball) -> bool {
        let Some(count) = items_in(ball) else { return false };
        if self.known_in(ball) == Some(count) {
            return true;
        }
        self.strangers.retain(|&id, s| ball.middle.distance(&s.at) > ball.radius + EDGE || s.look(id));
        self.known_in(ball) == Some(count)
    }

    /// How many items we know of in there. (None: one is too near the edge to say.)
    fn known_in(&self, ball: &Ball) -> Option<usize> {
        let mut count = 0;
        let mut unsure = false;
        // (Nobody tells us when a stranger goes or is moved. Then the numbers differ.)
        for at in self.items.values().map(|it| &it.at).chain(self.strangers.values().map(|s| &s.at)) {
            let far = ball.middle.distance(at);
            unsure |= (far - ball.radius).abs() < EDGE;
            count += (far <= ball.radius) as usize;
        }
        (!unsure).then_some(count)
    }

    /// Players came or went: each edition is to see its own displays. (Those of an edition that
    /// had nobody here are made by `mend`, within a second and not all in one tick.)
    fn look_who_sees(&mut self, players: &[Player]) {
        let viewers = Viewers::of(players);
        if viewers == self.viewers {
            return;
        }
        self.viewers = viewers;
        for it in self.items.values_mut() {
            for (e, all) in [(Edition::Java, &mut it.java), (Edition::Bedrock, &mut it.bedrock)] {
                if self.viewers.any(e) {
                    for &d in all.iter() {
                        let _ = server::set_seen_by(d, self.viewers.see(e));
                    }
                } else {
                    for d in all.drain(..) {
                        server::remove_entity(d);
                    }
                }
            }
        }
    }

    /// Leave alone what is far from all these places, where the players are.
    fn leave_far(&mut self, players: &[Location]) {
        self.give_back(|it| players.iter().all(|p| p.distance(&it.at) > LEAVE));
    }

    /// Everybody sees the game's own items again.
    fn give_back(&mut self, which: impl Fn(&Item) -> bool) {
        self.items.retain(|_, it| {
            if !which(it) {
                return true;
            }
            let _ = server::set_seen_by(it.id, None);
            it.hide();
            false
        });
    }
}

impl Plugin for Heft {
    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("heft").description("How many items lie on the ground, and what that costs").usage("/heft").op_level(2).register()?;
        server::schedule(1, 1);
        Ok(Heft {
            cfg,
            viewers: Viewers::of(&server::online_players()),
            items: BTreeMap::new(),
            others: HashSet::new(),
            strangers: BTreeMap::new(),
            picked: HashMap::new(),
            taken: Vec::new(),
            blocks: HashMap::new(),
            places: Vec::new(),
            close: Vec::new(),
            wide: Vec::new(),
            now: 0,
            dispensed: u64::MAX,
            thuds: 0,
            dice: server::current_tick() as u32 ^ 0x9E37_79B9,
            spent: std::time::Duration::ZERO,
            ticks: 0,
            last: 0.0,
        })
    }

    fn disable(&mut self) {
        self.give_back(|_| true);
        for t in self.taken.drain(..) {
            for d in t.pieces {
                server::remove_entity(d);
            }
        }
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let start = std::time::Instant::now();
        self.tick();
        self.spent += start.elapsed();
        self.ticks += 1;
        if self.ticks == 100 {
            self.last = self.spent.as_secs_f64() * 1000.0 / 100.0;
            (self.spent, self.ticks) = (std::time::Duration::ZERO, 0);
        }
        Outcome::Allow
    }

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        if entity.kind == "minecraft:item" {
            // (Mostly somebody was right there a moment ago. That spares a look at all players for
            // each of the many items that a blast or a farm drops at once.)
            let near = self.near_somebody(&entity.location, CLOSE) || server::online_players().iter().any(|p| p.location.distance(&entity.location) < REACH);
            if near {
                self.adopt(&entity, true);
            }
            if !self.items.contains_key(&entity.id) {
                self.strangers.insert(entity.id, Stranger { at: entity.location, asked: false, lies: false });
            }
        }
        Outcome::Allow
    }

    fn on_dispense(&mut self, _pos: BlockPos, _item: ItemStack) -> Outcome {
        self.dispensed = server::current_tick();
        Outcome::Allow
    }

    fn on_pickup_item(&mut self, player: Player, _item: ItemStack, entity: i32) -> Outcome {
        if self.items.contains_key(&entity) {
            self.picked.insert(entity, player);
        }
        Outcome::Allow
    }

    /// Chunks can go out of play at once when somebody goes far away.
    fn on_teleport(&mut self, player: Player, to: Location, _cause: TeleportCause) -> Outcome {
        self.places = server::online_players().iter().map(|p| if p.id == player.id { to } else { p.location }).collect();
        self.leave_far(&self.places.clone());
        Outcome::Allow
    }

    fn on_join(&mut self, _player: Player) -> Outcome {
        self.look_who_sees(&server::online_players());
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.places = server::online_players().iter().filter(|p| p.id != player.id).map(|p| p.location).collect();
        self.leave_far(&self.places.clone());
        Outcome::Allow
    }

    fn on_chunk_unload(&mut self, chunk: ChunkPos) -> Outcome {
        self.give_back(|it| it.at.dimension == chunk.dimension && chunk_of(&it.at) == (chunk.x, chunk.z));
        Outcome::Allow
    }

    fn on_command(&mut self, _sender: CommandSender, _command: String, _args: Vec<String>) -> Outcome {
        let rest = self.items.values().filter(|i| i.state == State::Resting).count();
        let shown: usize = self.items.values().map(|i| i.java.len() + i.bedrock.len()).sum();
        server::reply(&format!("{} items on the ground ({} at rest, {shown} pieces drawn), {} left alone. {:.2} ms a tick.", self.items.len(), rest, self.others.len(), self.last));
        Outcome::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dimension_is_named_but_for_the_overworld() {
        let ball = |dimension| Ball { middle: Location { dimension, x: 1.5, y: -60.0, z: 3.0, yaw: 0.0, pitch: 0.0 }, radius: 16.0 };
        assert_eq!(count_in(&ball(Dimension::Overworld)), "execute if entity @e[type=item,x=1.500000,y=-60.000000,z=3.000000,distance=..16.000000]");
        assert!(count_in(&ball(Dimension::Nether)).starts_with("execute in minecraft:the_nether if entity @e["));
    }

    #[test]
    fn balls_are_joined_where_that_is_less_to_count() {
        let ball = |x: f64| Ball { middle: Location { dimension: Dimension::Overworld, x, y: 0.0, z: 0.0, yaw: 0.0, pitch: 0.0 }, radius: 16.0 };
        // Few items: one count for both, which holds both.
        let one = joined(vec![ball(0.0), ball(40.0)], |_| 10);
        assert_eq!(one.len(), 1);
        assert!(one[0].holds(&ball(0.0)) && one[0].holds(&ball(40.0)));
        // Many in between, or far apart: each by itself.
        assert_eq!(joined(vec![ball(0.0), ball(40.0)], |b| if b.radius > 16.0 { 500 } else { 10 }).len(), 2);
        assert_eq!(joined(vec![ball(0.0), ball(400.0)], |_| 10).len(), 2);
    }

    #[test]
    fn only_a_clear_answer_counts() {
        let said = |lines: &[&str]| counted(&lines.iter().map(|l| l.to_string()).collect::<Vec<_>>());
        assert_eq!(said(&["Test passed. Count: 12"]), Some(12));
        assert_eq!(said(&["Test failed"]), Some(0));
        // Without feedback (a game rule), in other words, or when the command went wrong.
        assert_eq!(said(&[]), None);
        assert_eq!(said(&["Test passed"]), None);
        assert_eq!(said(&["Unknown dimension", "execute in <--[HERE]"]), None);
    }
}
