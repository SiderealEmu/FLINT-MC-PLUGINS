//! What an encounter is played with. An encounter is an `async fn`: it says a line, waits, asks,
//! and goes on from the answer. There is no runtime behind it: the plugin polls every encounter
//! once a beat, and what it waits for looks at the clock by itself.
//!
//! Nothing of an encounter is a block, and the world saves none of it. When a stage is dropped,
//! whether the encounter ended or its player walked off, all that is left on it goes.

use crate::land::{self, facing, flat, footing};
use crate::past::Past;
use crate::rng::Rng;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::{Future, poll_fn};
use std::rc::Rc;
use std::task::Poll;

/// Ticks between two beats.
pub const BEAT: u32 = 2;
/// Beats between two steps of the words over a head.
const FOLLOW: u64 = 2;

/// Somebody or something of an encounter, by their entity id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Who(pub i32);

/// What happened to an encounter. `by` is the player.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Somebody of it was clicked.
    Click { by: i32, on: Who },
    /// Or struck.
    Blow { by: i32, on: Who },
    /// A player threw or shot something near it.
    Launch { by: i32, shot: i32 },
    /// The player began to dig. Only told to those who asked for it (`Stage::hear_digs`).
    Dig { by: i32, at: BlockPos },
    /// A place that was looked for (`find_place`); none when there is none.
    Found(Option<(String, BlockPos)>),
    /// A player pressed a button of the question they were asked; none when they closed it.
    Press { by: i32, pick: Option<usize> },
}

/// A question that waits to be put on a player's screen.
pub struct Ask {
    pub player: i32,
    pub title: String,
    pub text: String,
    pub picks: Vec<String>,
}

struct Bubble {
    text: i32,
    who: Who,
    until: u64,
    high: f64,
    /// Where the words hang.
    at: Cell<Location>,
}

struct Loop {
    every: u64,
    next: u64,
    what: Box<dyn FnMut(&Stage)>,
}

/// One who is done here and walks off.
pub struct Leaver {
    pub who: i32,
    pub until: u64,
}

struct Inner {
    id: &'static str,
    uuid: String,
    /// The player, by their id, and as they were at the last beat.
    player: i32,
    lead: RefCell<Rc<Player>>,
    at: Cell<Location>,
    now: Cell<u64>,
    beat: Cell<u64>,
    /// How far from its place the player may go before it is over.
    reach: Cell<f64>,
    /// Questions can be answered by looking at whoever asks, for those one cannot reach.
    from_afar: Cell<bool>,
    /// What talks here has no voice: letters.
    mute: Cell<bool>,
    /// Whether it wants to know where its player digs.
    digs: Cell<bool>,
    /// The answers of `find_place` it waits for.
    looks_for: RefCell<Vec<u32>>,
    /// None: this server wants no fights.
    strength: Option<f64>,
    rng: RefCell<Rng>,
    past: Rc<RefCell<Past>>,
    names: RefCell<Vec<(Who, String)>>,
    things: RefCell<Vec<i32>>,
    inbox: RefCell<VecDeque<Event>>,
    bubbles: RefCell<Vec<Bubble>>,
    loops: RefCell<Vec<Loop>>,
    ask: RefCell<Option<Ask>>,
    leavers: RefCell<Vec<Leaver>>,
    /// The last things said, for tests.
    said: RefCell<VecDeque<String>>,
}

#[derive(Clone)]
pub struct Stage(Rc<Inner>);

/// The time of the world, always even: with a beat of two ticks an odd clock would never be a
/// multiple of 20.
pub fn clock() -> u64 {
    server::game_time() / BEAT as u64 * BEAT as u64
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// A block's name with its state as an entity's data has it.
fn state(block: &str) -> String {
    let (id, rest) = block.split_once('[').unwrap_or((block, ""));
    let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
    let props: Vec<String> = rest.trim_end_matches(']').split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| format!("{k}:\"{v}\"")).collect();
    if props.is_empty() { format!("{{id:\"{id}\"}}") } else { format!("{{id:\"{id}\",properties:{{{}}}}}", props.join(",")) }
}

/// How long somebody needs to read a line, in ticks.
fn reading(text: &str) -> u64 {
    34 + text.chars().count() as u64 * 11 / 10
}

impl Stage {
    pub fn new(id: &'static str, lead: Player, at: Location, strength: Option<f64>, past: Rc<RefCell<Past>>, seed: u64) -> Stage {
        Stage(Rc::new(Inner {
            id,
            uuid: lead.uuid.clone(),
            player: lead.id,
            lead: RefCell::new(Rc::new(lead)),
            at: Cell::new(at),
            now: Cell::new(clock()),
            beat: Cell::new(0),
            reach: Cell::new(90.0),
            from_afar: Cell::new(false),
            mute: Cell::new(false),
            digs: Cell::new(false),
            looks_for: RefCell::default(),
            strength,
            rng: RefCell::new(Rng::new(seed)),
            past,
            names: RefCell::default(),
            things: RefCell::default(),
            inbox: RefCell::default(),
            bubbles: RefCell::default(),
            loops: RefCell::default(),
            ask: RefCell::default(),
            leavers: RefCell::default(),
            said: RefCell::default(),
        }))
    }

    // ---------- for the plugin ----------

    pub fn id(&self) -> &'static str {
        self.0.id
    }

    pub fn uuid(&self) -> &str {
        &self.0.uuid
    }

    /// The player's id.
    pub fn player(&self) -> i32 {
        self.0.player
    }

    /// Before each poll: the clock, where the player is, the words over heads, what goes on by itself.
    pub fn tick(&self, now: u64, lead: Player) {
        let i = &self.0;
        i.now.set(now);
        i.beat.set(i.beat.get() + 1);
        i.lead.replace(Rc::new(lead));
        if i.beat.get().is_multiple_of(FOLLOW) {
            let over: Vec<i32> = {
                let mut bubbles = i.bubbles.borrow_mut();
                let (stay, over) = std::mem::take(&mut *bubbles).into_iter().partition(|b| now < b.until && self.follow(b));
                *bubbles = stay;
                over.into_iter().map(|b: Bubble| b.text).collect()
            };
            over.into_iter().for_each(|t| self.remove(Who(t)));
        }
        // (Taken out meanwhile: what a loop does may start another.)
        let mut loops = std::mem::take(&mut *i.loops.borrow_mut());
        for l in loops.iter_mut().filter(|l| l.next <= now) {
            l.next = now + l.every;
            (l.what)(self);
        }
        loops.append(&mut i.loops.borrow_mut());
        i.loops.replace(loops);
    }

    pub fn tell(&self, e: Event) {
        self.0.inbox.borrow_mut().push_back(e);
    }

    pub fn has(&self, entity: i32) -> bool {
        self.0.things.borrow().contains(&entity)
    }

    pub fn take_ask(&self) -> Option<Ask> {
        self.0.ask.borrow_mut().take()
    }

    pub fn hears_digs(&self) -> bool {
        self.0.digs.get()
    }

    pub fn waits_for(&self, request: u32) -> bool {
        let mut of = self.0.looks_for.borrow_mut();
        let n = of.len();
        of.retain(|r| *r != request);
        of.len() < n
    }

    pub fn take_leavers(&self) -> Vec<Leaver> {
        std::mem::take(&mut self.0.leavers.borrow_mut())
    }

    /// Whether the player went too far away.
    pub fn is_left(&self) -> bool {
        flat(&self.p().location, &self.at()) > self.0.reach.get()
    }

    /// All that is known of it, for tests.
    pub fn report(&self) -> serde_json::Value {
        let a = self.at();
        let cast: Vec<_> = self.0.names.borrow().iter().filter_map(|(w, n)| server::get_entity(w.0).map(|e| serde_json::json!({"id": w.0, "name": n, "at": [e.location.x, e.location.y, e.location.z]}))).collect();
        serde_json::json!({"id": self.id(), "player": self.p().name, "at": [a.x, a.y, a.z], "yaw": a.yaw, "cast": cast, "things": self.0.things.borrow().len(), "said": self.0.said.borrow().iter().collect::<Vec<_>>()})
    }

    /// Takes all of it away.
    pub fn clear(&self) {
        self.0.loops.borrow_mut().clear();
        for b in self.0.bubbles.borrow_mut().drain(..) {
            server::remove_entity(b.text);
        }
        for t in std::mem::take(&mut *self.0.things.borrow_mut()) {
            server::remove_entity(t);
        }
    }

    // ---------- the clock, the dice, the player ----------

    pub fn now(&self) -> u64 {
        self.0.now.get()
    }

    /// The player it is about. (Shared, not copied: some ask for them many times in a beat.)
    pub fn p(&self) -> Rc<Player> {
        self.0.lead.borrow().clone()
    }

    /// The middle of it, on the ground. Its yaw looks to where the player came from, square to the world.
    pub fn at(&self) -> Location {
        self.0.at.get()
    }

    /// It takes place somewhere else from now on.
    pub fn shift(&self, at: Location) {
        self.0.at.set(at);
    }

    pub fn reach(&self, blocks: f64) {
        self.0.reach.set(blocks);
    }

    /// From now on it is told where the player digs. (Others are not, as every blow on a block
    /// of everybody on the server costs a call.)
    pub fn hear_digs(&self) {
        self.0.digs.set(true);
    }

    pub fn from_afar(&self) {
        self.0.from_afar.set(true);
    }

    /// Nothing is heard of what is said.
    pub fn mute(&self) {
        self.0.mute.set(true);
    }

    /// Whether somebody may get hurt on this server.
    pub fn fights(&self) -> bool {
        self.0.strength.is_some()
    }

    pub fn unit(&self) -> f64 {
        self.0.rng.borrow_mut().unit()
    }

    pub fn chance(&self, p: f64) -> bool {
        self.unit() < p
    }

    pub fn below(&self, n: usize) -> usize {
        self.0.rng.borrow_mut().below(n)
    }

    pub fn one<'a>(&self, of: &[&'a str]) -> &'a str {
        of.get(self.below(of.len())).copied().unwrap_or("")
    }

    /// The player did this, and it is remembered.
    pub fn did(&self, deed: &str) {
        self.0.past.borrow_mut().deeds.insert(deed.into(), self.now());
    }

    pub fn has_done(&self, deed: &str) -> bool {
        self.0.past.borrow().deeds.contains_key(deed)
    }

    pub fn forget(&self, deed: &str) {
        self.0.past.borrow_mut().deeds.remove(deed);
    }

    /// What comes to this player next on the road (a scene's id).
    pub fn fated(&self, scene: &str) {
        self.0.past.borrow_mut().fate = Some(scene.into());
    }

    /// What that will be.
    pub fn foretell(&self) -> Option<&'static crate::scenes::Scene> {
        crate::director::fate(&self.0.past.borrow(), &crate::plugin::settings(), self.now(), &mut self.0.rng.borrow_mut())
    }

    // ---------- waiting ----------

    pub async fn wait(&self, ticks: u64) {
        let until = self.now() + ticks;
        poll_fn(|_| if self.now() >= until { Poll::Ready(()) } else { Poll::Pending }).await
    }

    /// Looks every beat whether something is so, for so many ticks at most. False: it never was.
    pub async fn until(&self, ticks: u64, mut so: impl FnMut() -> bool) -> bool {
        let end = self.now() + ticks;
        poll_fn(|_| {
            if so() {
                Poll::Ready(true)
            } else if self.now() >= end {
                Poll::Ready(false)
            } else {
                Poll::Pending
            }
        })
        .await
    }

    /// What happened since the last look.
    pub fn events(&self) -> Vec<Event> {
        self.0.inbox.borrow_mut().drain(..).collect()
    }

    /// Waits until the player clicks somebody. False: they did not.
    pub async fn clicked(&self, who: Who, ticks: u64) -> bool {
        self.events();
        self.until(ticks, || self.events().iter().any(|e| matches!(e, Event::Click { on, .. } if *on == who))).await
    }

    /// Does something every so many ticks for as long as the encounter lasts.
    pub fn every(&self, ticks: u64, what: impl FnMut(&Stage) + 'static) {
        self.0.loops.borrow_mut().push(Loop { every: ticks, next: self.now() + ticks, what: Box::new(what) });
    }

    // ---------- places ----------

    /// Where somebody is. (Where the encounter is, when they are gone.)
    pub fn place(&self, who: Who) -> Location {
        server::get_entity(who.0).map_or(self.at(), |e| e.location)
    }

    pub fn is_there(&self, who: Who) -> bool {
        server::get_entity(who.0).is_some_and(|e| e.max_health == 0.0 || e.health > 0.0)
    }

    /// How far the player is from somebody.
    pub fn away(&self, who: Who) -> f64 {
        server::get_entity(who.0).map_or(f64::INFINITY, |e| e.location.distance(&self.p().location))
    }

    /// Ground so far to the right and the front of the middle; to the front is towards the player.
    pub fn on(&self, right: f64, front: f64) -> Location {
        self.ground(&land::put(&self.at(), right, 0.0, front))
    }

    /// The ground at a place, not far above or below it.
    pub fn ground(&self, l: &Location) -> Location {
        footing(l, 5).unwrap_or(*l)
    }

    /// Ground so far from the player: `turn` 0 is ahead of them, 180 behind.
    pub fn round(&self, turn: f64, far: f64) -> Location {
        let p = self.p().location;
        self.ground(&land::along(&p, p.yaw as f64 + turn, far))
    }

    /// The same, but surely somewhere one can stand and is seen: on a deck or in a narrow lane the
    /// place asked for may be in a wall or over the rail.
    pub fn beside(&self, turn: f64, far: f64) -> Location {
        let p = self.p().location;
        let from = p.offset(0.0, 1.4, 0.0);
        let seen = |l: &Location| {
            let d = Vec3::new(l.x - from.x, l.y + 1.0 - from.y, l.z - from.z);
            server::raycast(from, d, (d.x * d.x + d.y * d.y + d.z * d.z).sqrt(), RayStops::BLOCKS, Some(self.p().id)).is_none()
        };
        let free = |l: &Location| self.0.things.borrow().iter().filter_map(|t| server::get_entity(*t)).all(|e| flat(&e.location, l) > 0.9);
        [1.0, 0.75, 1.3, 0.55]
            .into_iter()
            .flat_map(|f| [0.0, 25.0, -25.0, 50.0, -50.0, 80.0, -80.0, 120.0, -120.0, 180.0].map(|t| (f, t)))
            .find_map(|(f, t)| footing(&land::along(&p, p.yaw as f64 + turn + t, far * f), 1).filter(|l| seen(l) && free(l)))
            .unwrap_or_else(|| land::along(&p, p.yaw as f64 + turn, far))
    }

    /// By how many degrees the player looks past something.
    pub fn aims_at(&self, at: &Location) -> f64 {
        let p = self.p();
        let eye = server::eye_location(p.id).unwrap_or(p.location.offset(0.0, 1.62, 0.0));
        let d = p.location.direction();
        let (x, y, z) = (at.x - eye.x, at.y - eye.y, at.z - eye.z);
        let far = (x * x + y * y + z * z).sqrt().max(0.01);
        ((x * d.x + y * d.y + z * d.z) / far).clamp(-1.0, 1.0).acos().to_degrees()
    }

    /// Whether the player looks that way, more or less.
    pub fn looks_at(&self, at: &Location, within: f64) -> bool {
        let p = self.p();
        let d = p.location.direction();
        let (x, z) = (at.x - p.location.x, at.z - p.location.z);
        let far = x.hypot(z).max(0.01);
        let flat = d.x.hypot(d.z).max(0.01);
        ((x * d.x + z * d.z) / (far * flat)).clamp(-1.0, 1.0).acos().to_degrees() < within
    }

    // ---------- people and things ----------

    fn keep(&self, id: i32) -> Who {
        let _ = server::set_saved(id, false);
        self.0.things.borrow_mut().push(id);
        Who(id)
    }

    /// Whether somebody could be put there is only known to the log: the encounter goes on, and
    /// is over soon when it finds nobody.
    fn put(&self, kind: &str, at: Location, data: &str) -> Who {
        match server::spawn_entity(kind, at, Some(data)) {
            Ok(id) => self.keep(id),
            Err(e) => {
                log(LogLevel::Warn, &format!("{}: {kind} cannot be put there: {e}", self.id()));
                Who(-1)
            }
        }
    }

    pub fn npc(&self, npc: Npc, at: Location) -> Who {
        let name = npc.name.clone().unwrap_or_default();
        match server::spawn_npc(at, &npc) {
            Ok(id) => {
                self.0.names.borrow_mut().push((Who(id), name));
                self.keep(id)
            }
            Err(e) => {
                log(LogLevel::Warn, &format!("{}: {name} cannot be put there: {e}", self.id()));
                Who(-1)
            }
        }
    }

    /// One of our people, who can walk and looks at who comes near.
    pub fn person(&self, skin: &str, name: &str, at: Location) -> Who {
        self.npc(Npc::new(name).skin(NpcSkin::Custom(skin.into())).watching(12.0).movable(), at)
    }

    /// One who looks where they are told to.
    pub fn still(&self, skin: &str, name: &str, at: Location, pose: NpcPose) -> Who {
        let npc = if name.is_empty() { Npc::default() } else { Npc::new(name) };
        self.npc(npc.skin(NpcSkin::Custom(skin.into())).posed(pose), at)
    }

    pub fn pose(&self, who: Who, pose: NpcPose) {
        if let Some(n) = server::get_npc(who.0) {
            let _ = server::set_npc(who.0, &Npc { pose, ..n });
        }
    }

    pub fn holds(&self, who: Who, item: &str) {
        self.wears(who, EquipmentSlot::MainHand, item);
    }

    pub fn wears(&self, who: Who, slot: EquipmentSlot, item: &str) {
        let stack = (!item.is_empty()).then(|| ItemStack::new(item, 1));
        let _ = server::set_equipment(who.0, slot, stack.as_ref(), Some(0.0));
    }

    /// An animal or a monster, which goes with the encounter.
    pub fn mob(&self, kind: &str, name: &str, at: Location, data: &str) -> Who {
        let who = self.put(kind, at, data);
        if who.0 >= 0 {
            self.0.names.borrow_mut().push((who, name.into()));
        }
        who
    }

    /// Somebody who means it, with the strength the owner of the server wants.
    pub fn foe(&self, kind: &str, name: &str, at: Location) -> Who {
        let who = self.mob(kind, name, at, "{PersistenceRequired:1b}");
        for (what, most) in [("minecraft:max_health", 1024.0), ("minecraft:attack_damage", 2048.0)] {
            if let Some(v) = server::attribute(who.0, what) {
                let _ = server::set_attribute(who.0, what, (v * self.0.strength.unwrap_or(1.0)).min(most));
            }
        }
        if let Some(h) = server::attribute(who.0, "minecraft:max_health") {
            server::set_health(who.0, h as f32);
        }
        let _ = server::set_attack_target(who.0, Some(self.p().id));
        who
    }

    /// Somebody another plugin has made fights in this encounter, and goes with it.
    pub fn adopt(&self, id: i32, name: &str) -> Who {
        let who = self.keep(id);
        self.0.names.borrow_mut().push((who, name.into()));
        who
    }

    /// Waits until all of them are beaten. False: it took too long.
    pub async fn beaten(&self, foes: &[Who], ticks: u64) -> bool {
        let mut beat = 0;
        self.until(ticks, || {
            beat += 1;
            if beat % 20 == 0 {
                for f in foes.iter().filter(|f| self.is_there(**f) && server::attack_target(f.0).is_none()) {
                    let _ = server::set_attack_target(f.0, Some(self.p().id));
                }
            }
            beat % 5 == 0 && !foes.iter().any(|f| self.is_there(*f))
        })
        .await
    }

    /// A block that is only a picture of one: its middle and its foot are at the place.
    pub fn block(&self, block: &str, at: Location, size: [f64; 3]) -> Who {
        self.leaning(block, at, size, 0.0, (at, at))
    }

    /// The same, leaning so far (radians) up towards the first of two places, seen from the second.
    pub fn leaning(&self, block: &str, at: Location, size: [f64; 3], lean: f64, (up, from): (Location, Location)) -> Who {
        let [x, y, z] = size;
        let (dx, dz) = (up.x - from.x, up.z - from.z);
        // About the z axis what lies to the east goes up, about the x axis what lies to the north.
        let along_x = dx.abs() >= dz.abs();
        let lean = if along_x { lean * dx.signum() } else { -lean * dz.signum() };
        let (sin, cos) = lean.sin_cos();
        let (half, turn) = ((lean / 2.0).cos(), (lean / 2.0).sin());
        let ([tx, ty, tz], [qx, qz]) = if along_x { ([-x / 2.0 * cos, -x / 2.0 * sin, -z / 2.0], [0.0, turn]) } else { ([-x / 2.0, z / 2.0 * sin, -z / 2.0 * cos], [turn, 0.0]) };
        let bright = if ["lantern", "campfire", "froglight", "glowstone", "magma", "candle"].iter().any(|b| block.contains(b)) { ",brightness:{sky:15,block:15}" } else { self.light() };
        let data = format!("{{block_state:{}{bright},view_range:3f,teleport_duration:4,transformation:{{translation:[{tx}f,{ty}f,{tz}f],left_rotation:[{qx}f,0f,{qz}f,{half}f],scale:[{x}f,{y}f,{z}f],right_rotation:[0f,0f,0f,1f]}}}}", state(block));
        self.put("minecraft:block_display", Location { yaw: 0.0, pitch: 0.0, ..at }, &data)
    }

    /// Smoke one sees from afar, as nobody is sent the game's own from farther than 32 blocks: lumps
    /// of dark blocks that climb and drift, like the Hearth's in Saga.
    pub fn smoke(&self, at: Location) {
        let lumps: Vec<Who> = (0..11).map(|k| self.block(["black_concrete_powder", "gray_concrete_powder", "black_wool"][k % 3], at, [0.45 + k as f64 * 0.13; 3])).collect();
        for l in &lumps {
            let _ = server::merge_entity_data(l.0, "{teleport_duration:0}");
        }
        let mut step = 0;
        self.every(8, move |s| {
            step = (step + 1) % 3;
            for (k, l) in lumps.iter().enumerate() {
                let high = k as f64 * 2.1 + step as f64 * 0.7;
                let wave = (k as f64 * 1.9).sin() * 0.4;
                s.move_to(*l, Location { yaw: 0.0, pitch: 0.0, ..at.offset(high * 0.16 + wave, high, high * 0.1 - wave) });
            }
        });
    }

    pub fn cube(&self, block: &str, at: Location) -> Who {
        self.block(block, at, [1.0; 3])
    }

    pub fn change_block(&self, who: Who, block: &str) {
        let _ = server::merge_entity_data(who.0, &format!("{{block_state:{}}}", state(block)));
    }

    /// The light on things in the open. The game takes it from the block a thing begins in, and
    /// against a slope that is earth, where it is dark.
    fn light(&self) -> &'static str {
        use crate::scenes::Place;
        let open = crate::scenes::named(self.0.id).is_some_and(|s| matches!(s.place, Place::Road | Place::Shore | Place::Sea | Place::Aloft));
        if open { ",brightness:{sky:15,block:0}" } else { "" }
    }

    /// An item that stands upright (`flat`: lies) at a place.
    pub fn item(&self, item: &str, at: Location, size: f64, flat: bool) -> Who {
        let turn = if flat { "[0.7071f,0f,0f,0.7071f]" } else { "[0f,0f,0f,1f]" };
        let data = format!("{{item:{{id:\"{item}\",count:1}},item_display:\"fixed\",teleport_duration:4{},Rotation:[{}f,0f],transformation:{{translation:[0f,0.03f,0f],left_rotation:{turn},scale:[{size}f,{size}f,{size}f],right_rotation:[0f,0f,0f,1f]}}}}", self.light(), at.yaw);
        self.put("minecraft:item_display", at, &data)
    }

    /// Words that hang in the air.
    pub fn words(&self, text: &str, at: Location, size: f64) -> Who {
        let data = format!(
            "{{text:{{text:{}}},billboard:\"center\",line_width:200,background:0,brightness:{{sky:15,block:15}},teleport_duration:4,transformation:{{translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],scale:[{size}f,{size}f,{size}f],right_rotation:[0f,0f,0f,1f]}}}}",
            quoted(text)
        );
        self.put("minecraft:text_display", Location { yaw: 0.0, pitch: 0.0, ..at }, &data)
    }

    /// Something unseen that a click hits.
    pub fn grip(&self, name: &str, at: Location, wide: f64, high: f64) -> Who {
        let who = self.put("minecraft:interaction", Location { yaw: 0.0, pitch: 0.0, ..at }, &format!("{{width:{wide}f,height:{high}f,response:1b}}"));
        self.0.names.borrow_mut().push((who, name.into()));
        who
    }

    /// Sits somebody down with their seat at a place. It goes when what comes back is removed.
    pub fn seat(&self, who: Who, at: Location) -> Who {
        let stool = self.put("minecraft:text_display", at, "{text:{text:\"\"},background:0}");
        let _ = server::mount(who.0, stool.0);
        stool
    }

    /// Something of the encounter goes.
    pub fn remove(&self, who: Who) {
        self.0.things.borrow_mut().retain(|t| *t != who.0);
        server::remove_entity(who.0);
    }

    pub fn move_to(&self, who: Who, to: Location) {
        server::teleport(who.0, to);
    }

    // ---------- walking ----------

    /// Sends somebody off, and does not wait for them.
    pub fn go(&self, who: Who, to: &Location, speed: f64) {
        let _ = server::walk_to(who.0, Vec3::new(to.x, to.y, to.z), speed);
    }

    /// Sends somebody somewhere and waits until they are there, or as near as they can get.
    pub async fn walk(&self, who: Who, to: &Location, speed: f64, ticks: u64) -> bool {
        self.go(who, to, speed);
        let mut beat = 0;
        self.until(ticks, || {
            beat += 1;
            beat > 5 && beat % 3 == 0 && (flat(&self.place(who), to) < 1.6 || !server::is_walking(who.0))
        })
        .await;
        flat(&self.place(who), to) < 3.0
    }

    pub fn stop(&self, who: Who) {
        server::stop_walking(who.0);
    }

    pub fn look(&self, who: Who, at: &Location) {
        let _ = server::look_at(who.0, Vec3::new(at.x, at.y + 1.5, at.z));
    }

    /// Turns somebody who does not move.
    pub fn turn(&self, who: Who, to: &Location) {
        let l = self.place(who);
        self.move_to(who, Location { yaw: facing(&l, to), pitch: 0.0, ..l });
    }

    /// Puts an animal on a lead that somebody holds.
    pub fn lead(&self, animal: Who, holder: Who) {
        let _ = server::set_lead(animal.0, Some(LeadEnd::Entity(holder.0)));
    }

    pub fn swing(&self, who: Who) {
        let _ = server::swing_arm(who.0, Hand::MainHand);
    }

    /// Somebody is done here: they walk away from the player, and are gone once they are far off.
    pub fn leave(&self, who: Who, speed: f64) {
        let (l, p) = (self.place(who), self.p().location);
        self.leave_to(who, &land::along(&l, facing(&p, &l) as f64, 44.0), speed);
    }

    pub fn leave_to(&self, who: Who, to: &Location, speed: f64) {
        if let Some(n) = server::get_npc(who.0) {
            // They look where they go.
            let _ = server::set_npc(who.0, &Npc { watches: 0.0, immovable: false, pose: NpcPose::Standing, ..n });
        }
        self.go(who, &self.ground(to), speed);
        self.0.things.borrow_mut().retain(|t| *t != who.0);
        self.0.leavers.borrow_mut().push(Leaver { who: who.0, until: self.now() + 500 });
    }

    // ---------- talking ----------

    pub fn name(&self, who: Who) -> String {
        self.0.names.borrow().iter().find(|n| n.0 == who).map_or(String::new(), |n| n.1.clone())
    }

    fn high(&self, who: Who) -> f64 {
        let place = self.place(who);
        server::eye_location(who.0).map_or(1.9, |e| (e.y - place.y).max(0.3) + 0.75)
    }

    fn follow(&self, b: &Bubble) -> bool {
        let Some(e) = server::get_entity(b.who.0) else { return false };
        let to = Location { yaw: 0.0, pitch: 0.0, ..e.location.offset(0.0, b.high, 0.0) };
        // Most stand still while they talk.
        if b.at.replace(to) != to {
            server::teleport(b.text, to);
        }
        true
    }

    fn bubble(&self, who: Who, text: &str, ticks: u64, size: f64) {
        self.hush(who);
        let high = self.high(who);
        let data = format!(
            "{{text:{{text:{}}},billboard:\"center\",line_width:170,background:1610612736,brightness:{{sky:15,block:15}},teleport_duration:{},transformation:{{translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],scale:[{size}f,{size}f,{size}f],right_rotation:[0f,0f,0f,1f]}}}}",
            quoted(text),
            BEAT as u64 * FOLLOW
        );
        let at = Location { yaw: 0.0, pitch: 0.0, ..self.place(who).offset(0.0, high, 0.0) };
        if let Ok(id) = server::spawn_entity("minecraft:text_display", at, Some(&data)) {
            let _ = server::set_saved(id, false);
            self.0.bubbles.borrow_mut().push(Bubble { text: id, who, until: self.now() + ticks, high, at: Cell::new(at) });
        }
        let mut said = self.0.said.borrow_mut();
        said.push_back(format!("{}: {text}", self.name(who)));
        if said.len() > 12 {
            said.pop_front();
        }
    }

    /// Takes away the words over a head.
    pub fn hush(&self, who: Who) {
        let old: Vec<i32> = {
            let mut b = self.0.bubbles.borrow_mut();
            let (old, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut *b).into_iter().partition(|b| b.who == who);
            *b = stay;
            old.into_iter().map(|b| b.text).collect()
        };
        for t in old {
            server::remove_entity(t);
        }
    }

    fn voice(&self, who: Who, loud: f32) {
        if self.0.mute.get() {
            return;
        }
        // Everybody has a pitch of their own, by their name.
        let name = self.name(who);
        let n = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        server::play_sound("minecraft:entity.villager.ambient", self.place(who), loud, 0.8 + (n % 40) as f32 / 100.0, None);
    }

    /// Says something, and does not wait for it.
    pub fn mutter(&self, who: Who, text: &str) {
        self.bubble(who, text, reading(text) + 10, 1.0);
        self.voice(who, 0.7);
    }

    /// Says something, and waits until one has read it.
    pub async fn say(&self, who: Who, text: &str) {
        self.mutter(who, text);
        self.wait(reading(text)).await;
    }

    /// Calls out from afar: larger letters, a louder voice, and the words above the player's hotbar too.
    pub fn shout(&self, who: Who, text: &str) {
        let far = self.away(who).min(60.0);
        self.bubble(who, text, reading(text) + 20, (far / 14.0).clamp(1.0, 3.2));
        self.voice(who, 2.6);
        self.p().send_action_bar(&format!("§7{}: §f{text}", self.name(who)));
    }

    /// Calls until the player comes near. False: they never did.
    pub async fn hail(&self, who: Who, lines: &[&str], near: f64, ticks: u64) -> bool {
        let (mut next, mut n) = (self.now(), 0);
        self.until(ticks, || {
            if self.away(who) < near {
                return true;
            }
            if self.now() >= next {
                self.shout(who, lines[n % lines.len()]);
                n += 1;
                next = self.now() + 130 + 60 * n as u64;
            }
            false
        })
        .await
    }

    /// Asks the player something. Their answer comes when they click on whoever asked. None: they
    /// went on without one.
    pub async fn ask(&self, who: Who, text: &str, picks: &[&str]) -> Option<usize> {
        self.ask_near(who, text, picks, 16.0, 60).await
    }

    /// The same, for who asks only as long as one stands by: none once the player is further than `reach` for so many ticks.
    pub async fn ask_near(&self, who: Who, text: &str, picks: &[&str], reach: f64, ticks: u32) -> Option<usize> {
        self.bubble(who, text, 2_400, 1.0);
        self.voice(who, 0.7);
        self.events();
        let end = self.now() + 1_800;
        let (mut open, mut far, mut hint, mut looked) = (false, 0, 0, 0);
        let name = self.name(who);
        let afar = self.0.from_afar.get();
        let answer = poll_fn(|_| {
            // (After it was closed one looks a little longer.)
            looked = if afar && !open && self.aims_at(&self.place(who).offset(0.0, 1.2, 0.0)) < 12.0 { looked + 1 } else { looked.min(0) };
            let look = looked == 12;
            for e in self.events() {
                match e {
                    Event::Click { by, on } if on == who && by == self.p().id && !open => {
                        open = true;
                        self.0.ask.replace(Some(Ask { player: by, title: name.clone(), text: text.into(), picks: picks.iter().map(|p| p.to_string()).collect() }));
                    }
                    Event::Press { by, pick } if by == self.p().id => {
                        open = false;
                        looked = -40;
                        if let Some(n) = pick.filter(|n| *n < picks.len()) {
                            return Poll::Ready(Some(n));
                        }
                    }
                    _ => {}
                }
            }
            if look && !open {
                open = true;
                self.0.ask.replace(Some(Ask { player: self.p().id, title: name.clone(), text: text.into(), picks: picks.iter().map(|p| p.to_string()).collect() }));
            }
            let away = self.away(who);
            far = if away > reach { far + 1 } else { 0 };
            if far > ticks || self.now() >= end {
                return Poll::Ready(None);
            }
            hint += 1;
            if hint % 25 == 5 && !open && away < 9.0 {
                self.p().send_action_bar(&format!("§7{} §f{name}§7 to reply", if afar { "Look at" } else { "Interact with" }));
            }
            Poll::Pending
        })
        .await;
        self.hush(who);
        answer
    }

    /// A line above the player's hotbar.
    pub fn hint(&self, text: &str) {
        self.p().send_action_bar(text);
    }

    /// How far something is, 0 to 1, above the hotbar.
    pub fn gauge(&self, what: &str, full: f64) {
        let n = (full.clamp(0.0, 1.0) * 20.0).round() as usize;
        self.hint(&format!("§f{what} §a{}§8{}", "|".repeat(n), "|".repeat(20 - n)));
    }

    // ---------- sounds and lights ----------

    pub fn sound(&self, id: &str, at: &Location, loud: f32, high: f32) {
        let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
        server::play_sound(&id, *at, loud, high, None);
    }

    pub fn dust(&self, id: &str, at: &Location, count: u32, spread: f64, speed: f32) {
        let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
        if let Err(e) = server::spawn_particle(&id, *at, count, Vec3::new(spread, spread * 0.7, spread), speed, None) {
            log(LogLevel::Warn, &format!("{}: {id}: {e}", self.id()));
        }
    }

    /// Somebody or something is gone in a cloud.
    pub fn puff(&self, who: Who) {
        self.dust("poof", &self.place(who).offset(0.0, 0.9, 0.0), 14, 0.3, 0.02);
        self.remove(who);
    }

    // ---------- giving and taking ----------

    pub fn give(&self, item: ItemStack) {
        let p = self.p();
        if let Err(e) = server::give_item(p.id, &item) {
            // Their pockets are full.
            if server::drop_item(&item, p.location).is_err() {
                log(LogLevel::Warn, &format!("{}: {} cannot be given: {e}", self.id(), item.id));
            }
        }
        self.sound("entity.item.pickup", &p.location, 0.6, 0.9);
    }

    pub fn gift(&self, item: &str, count: u8) {
        self.give(ItemStack::new(&format!("minecraft:{item}"), count));
    }

    pub fn learn(&self, points: i32) {
        server::give_experience(self.p().id, points);
        self.sound("entity.experience_orb.pickup", &self.p().location, 0.5, 0.8);
    }

    pub fn count(&self, item: &str) -> u32 {
        let id = format!("minecraft:{item}");
        server::inventory(self.p().id).iter().flatten().filter(|i| i.id == id).map(|i| i.count as u32).sum()
    }

    /// Looks for the nearest structure like that and waits for the answer. A search takes a while.
    pub async fn find(&self, what: &str, ticks: u64) -> Option<(String, BlockPos)> {
        let request = self.at().block().find_structure(what).ok()?;
        self.0.looks_for.borrow_mut().push(request);
        let mut found = None;
        self.until(ticks, || {
            for e in self.events() {
                if let Event::Found(f) = e {
                    found = Some(f);
                }
            }
            found.is_some()
        })
        .await;
        found.flatten()
    }

    /// Puts a mark on the player's own map, if this server has maps.
    pub fn mark(&self, id: &str, name: &str, at: BlockPos) {
        let body = serde_json::json!({"id": format!("byways-{id}-{}", self.uuid()), "name": name, "world": at.dimension.id(), "x": at.x, "y": at.y, "z": at.z, "icon": "minecraft:filled_map", "color": "#d8a24a", "for": self.uuid()});
        server::publish("maps:marker", &body.to_string());
    }

    /// Takes so many of something. False, and nothing is taken, when they have less.
    pub fn take(&self, item: &str, count: u32) -> bool {
        if self.p().game_mode == GameMode::Creative {
            return true;
        }
        self.count(item) >= count && server::take_item(self.p().id, &format!("minecraft:{item}"), count) >= count
    }

    pub fn feel(&self, effect: &str, seconds: u32, level: u8) {
        self.p().add_effect(&format!("minecraft:{effect}"), seconds, level);
    }
}

/// What an encounter comes to: whether it took place, or the player never took notice.
pub type Play = std::pin::Pin<Box<dyn Future<Output = bool>>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_is_written() {
        assert_eq!(state("stone"), "{id:\"minecraft:stone\"}");
        assert_eq!(state("minecraft:campfire[lit=true,facing=north]"), "{id:\"minecraft:campfire\",properties:{lit:\"true\",facing:\"north\"}}");
    }

    #[test]
    fn longer_lines_stay_longer() {
        assert!(reading("Hey!") < 45 && reading(&"x".repeat(100)) > 140);
    }
}
