//! Events, and who sits where.

use crate::clicks::Clicks;
use crate::config::Config;
use crate::seats::{self, Kind};
use crate::{ID, advancements, animals, crops, doors, id_of, shelf};
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// The tag on what people sit on, which nobody sees.
const TAG: &str = "pastimes_seat";
/// The clock runs only while there is something to do, every so many ticks.
const BEAT: u64 = 2;
/// How far one reaches for a seat, from the feet.
const REACH: f64 = 4.5;
/// How near a fire warms, in blocks to each side.
const FIRE: i32 = 4;
/// How long a hand stays up for a high five.
const HAND_UP: u64 = 80;
/// How long after a click for a seat on the ground one may still let go of sneak.
const SETTLE: u64 = 60;
/// Between two pats, knocks or books of the same player.
const REST: u64 = 12;
/// What is stored about where people sat when they left, which is about the world.
const STAND: &str = "stand/";
/// Who does not want to sit down by clicking.
const OFF: &str = "off/";

struct Seat {
    entity: i32,
    /// The block they sit on, and what it was; none on the bare ground.
    block: Option<(BlockPos, String)>,
    at: Location,
    /// Where they stood before, and stand again after.
    stand: Location,
    fire: Option<BlockPos>,
    since: u64,
    /// Whether the fire was told of.
    warm: bool,
}

/// Something for a later beat.
enum Later {
    /// The door at `door` was clicked while it was `open`: its other half is to follow.
    Fellow { door: BlockPos, open: bool },
    Knock { at: Location, sound: &'static str, pitch: f32 },
    Plant { player: i32, at: BlockPos, seed: &'static str, block: String },
    /// They got up from `seat`.
    Stand { player: i32, seat: Location, to: Location },
    /// They sit down where they are once they let go of sneak.
    Ground { player: i32, until: u64 },
}

pub struct Pastimes {
    cfg: Config,
    clicks: Clicks,
    seats: HashMap<i32, Seat>,
    later: Vec<(u64, Later)>,
    /// Who holds up a hand for whom, and until when.
    hands: HashMap<i32, (i32, u64)>,
    /// When somebody last petted, knocked or read.
    did: HashMap<i32, u64>,
    /// In which tick somebody's empty hand did something, so that the other hand does not
    /// put down what it holds with the same click.
    used: HashMap<i32, u64>,
    clock: Option<u32>,
    books: usize,
}

fn solid(block: &str) -> bool {
    server::get_block_info(block).is_some_and(|b| b.solid)
}

/// Tools of the game's that do nothing to what one can sit on. (An axe strips logs.)
fn idle_on_seats(item: &str) -> bool {
    item.starts_with("minecraft:") && ["_sword", "_pickaxe", "_shovel"].iter().any(|end| item.ends_with(end))
}

/// Whether there is room to stand.
fn free(at: &Location) -> bool {
    let feet = at.offset(0.0, 0.6, 0.0).block();
    [feet, feet.offset(0, 1, 0)].iter().all(|p| !solid(&server::get_block(*p)))
}

fn burns(block: &str) -> bool {
    id_of(block).ends_with("campfire") && block_property(block, "lit") == Some("true")
}

/// The campfire nearest to a place, burning or not.
fn fire_near(at: BlockPos) -> Option<BlockPos> {
    let mut best: Option<(i32, BlockPos)> = None;
    for dx in -FIRE..=FIRE {
        for dz in -FIRE..=FIRE {
            let far = dx * dx + dz * dz;
            if far > FIRE * FIRE || best.is_some_and(|(b, _)| b <= far) {
                continue;
            }
            for dy in -1..=1 {
                let p = at.offset(dx, dy, dz);
                if id_of(&server::get_block(p)).ends_with("campfire") {
                    best = Some((far, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn sound(name: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(name, at, volume, pitch, None);
}

fn particles(name: &str, at: Location, count: u32, spread: f64, speed: f32) {
    if let Err(e) = server::spawn_particle(name, at, count, Vec3::new(spread, spread, spread), speed, None) {
        flint_plugin::warn!("no {name}: {e}");
    }
}

fn write(l: &Location) -> String {
    format!("{} {} {} {}", l.dimension.id(), l.x, l.y, l.z)
}

fn read(text: &str) -> Option<Location> {
    let mut w = text.split(' ');
    let dimension = Dimension::named(w.next()?)?;
    let mut n = || w.next()?.parse::<f64>().ok();
    Some(Location::in_dimension(dimension, n()?, n()?, n()?))
}

impl Pastimes {
    /// Have the clock run if there is something to do, and not otherwise.
    fn wind(&mut self) {
        let busy = !self.seats.is_empty() || !self.later.is_empty();
        match self.clock {
            None if busy => self.clock = Some(server::schedule(1, BEAT as u32)),
            Some(task) if !busy => {
                server::cancel_task(task);
                self.clock = None;
            }
            _ => {}
        }
    }

    fn after(&mut self, ticks: u64, what: Later) {
        self.later.push((server::current_tick() + ticks, what));
        self.wind();
    }

    /// Whether they may do another small thing already.
    fn rested(&mut self, p: &Player) -> bool {
        let now = server::current_tick();
        if self.did.get(&p.id).is_some_and(|t| now < t + REST) {
            return false;
        }
        self.did.insert(p.id, now);
        true
    }

    // ---------- sitting ----------

    /// Sit them down with their seat's top at `at`.
    fn seat(&mut self, p: &Player, at: Location, yaw: f32, block: Option<(BlockPos, String)>, fire: Option<BlockPos>) -> bool {
        // From one seat to the next they still stand up where they came from.
        let from = self.seats.remove(&p.id);
        let stand = from.as_ref().map_or(p.location, |s| s.stand);
        let data = format!("{{Tags:[\"{TAG}\"],background:0,text:\"\"}}");
        let made = server::spawn_entity("minecraft:text_display", at, Some(&data)).and_then(|entity| {
            let _ = server::set_saved(entity, false);
            server::teleport(p.id, Location { yaw, pitch: 5.0, ..p.location });
            server::mount(p.id, entity).map(|_| entity).inspect_err(|_| {
                server::remove_entity(entity);
            })
        });
        if let Some(old) = &from {
            server::remove_entity(old.entity);
        }
        match made {
            Ok(entity) => {
                self.seats.insert(p.id, Seat { entity, block, at, stand, fire, since: server::current_tick(), warm: false });
                feats::give(p, "pastimes:sit");
                if p.edition == Edition::Bedrock {
                    p.send_action_bar("§7Jump or sneak to stand up");
                }
                self.wind();
                true
            }
            Err(e) => {
                flint_plugin::warn!("{} cannot sit down: {e}", p.name);
                false
            }
        }
    }

    /// Somebody clicked a block that may be a seat.
    fn sit_on(&mut self, p: &Player, at: BlockPos, block: &str) -> bool {
        if !self.cfg.sit || p.location.distance(&at.center()) > REACH {
            return false;
        }
        // Most blocks are none, which costs nothing to see: the server is asked only about the others.
        let Some(seat) = seats::find(at, block, &self.cfg, server::get_block, solid) else { return false };
        if server::storage_get(&format!("{OFF}{}", p.uuid)).is_some() {
            return false;
        }
        // Somebody in a boat or on a horse stays there.
        if server::vehicle(p.id).is_some() && !self.seats.contains_key(&p.id) {
            return false;
        }
        if let Some((who, _)) = self.seats.iter().find(|(_, s)| s.block.as_ref().is_some_and(|(b, _)| *b == at)) {
            if *who != p.id {
                p.send_action_bar("§7Someone is already sitting here");
            }
            return true;
        }
        let fire = fire_near(at);
        let middle = at.center();
        let to = fire.map_or(p.location, |f| f.center());
        let way = seats::look(&seat.ways, (to.x - middle.x, to.z - middle.z));
        let (x, _, z) = way.step();
        let f = seats::forward(seat.kind);
        let top = Location { y: at.y as f64 + seat.high, ..middle }.offset(x as f64 * f, 0.0, z as f64 * f);
        if self.seat(p, top, seats::yaw(way), Some((at, id_of(block).to_string())), fire) {
            let on = if seat.kind == Kind::Carpet { "minecraft:block.wool.step" } else { "minecraft:block.wood.step" };
            sound(on, top, 0.5, 0.8);
        }
        true
    }

    /// Down on the ground where they stand.
    fn sit_down(&mut self, p: &Player) -> bool {
        if server::vehicle(p.id).is_some() || !server::on_ground(p.id) || p.health <= 0.0 || p.game_mode == GameMode::Spectator {
            return false;
        }
        self.seat(p, p.location, p.location.yaw, None, fire_near(p.location.block()))
    }

    /// Get them up and to where they stood before.
    fn get_up(&mut self, who: i32) {
        let Some(s) = self.seats.remove(&who) else { return };
        server::dismount(who);
        server::remove_entity(s.entity);
        self.put_back(who, s.at, s.stand);
        self.wind();
    }

    /// The game puts whoever gets up on top of the seat. Not those whom something took away.
    fn put_back(&self, who: i32, seat: Location, to: Location) {
        let Some(p) = server::get_player(who) else { return };
        if p.health > 0.0 && p.location.distance(&seat) < 3.5 && server::vehicle(who).is_none() && free(&to) {
            server::teleport(who, Location { yaw: p.location.yaw, pitch: p.location.pitch, ..to });
        }
    }

    fn mind_seats(&mut self, now: u64) {
        let mut sitting: Vec<i32> = self.seats.keys().copied().collect();
        sitting.sort_unstable();
        for who in sitting {
            let s = &self.seats[&who];
            let age = now - s.since;
            if age >= 10 && server::held_keys(who).is_some_and(|k| k.jump) {
                self.get_up(who);
                continue;
            }
            if age % 20 >= BEAT {
                continue;
            }
            if server::vehicle(who) != Some(s.entity) {
                // Died, or was taken away without a word.
                server::remove_entity(s.entity);
                self.seats.remove(&who);
                continue;
            }
            if s.block.as_ref().is_some_and(|(at, id)| id_of(&server::get_block(*at)) != id) {
                self.get_up(who);
                continue;
            }
            self.warm(who, age);
        }
    }

    /// What a fire does for somebody who sits at it, once a second.
    fn warm(&mut self, who: i32, age: u64) {
        let every = self.cfg.warmth_seconds as u64;
        let Some(fire) = self.seats[&who].fire.filter(|f| every > 0 && burns(&server::get_block(*f))) else { return };
        let Some(p) = server::get_player(who) else { return };
        let company = self.seats.iter().any(|(w, s)| *w != who && s.fire == Some(fire));
        if company {
            feats::give(&p, "pastimes:together");
        }
        let s = self.seats.get_mut(&who).expect("they sit");
        if !std::mem::replace(&mut s.warm, true) {
            p.send_action_bar("§6The fire warms you");
            feats::give(&p, "pastimes:fire");
        }
        server::set_frozen_ticks(who, 0);
        if (age / 20) % every == every - 1 && p.health > 0.0 && p.health < p.max_health {
            server::set_health(who, (p.health + 1.0).min(p.max_health));
        }
    }

    // ---------- the rest ----------

    fn poke(&mut self, p: &Player, at: BlockPos, block: &str) -> bool {
        if !burns(block) {
            return false;
        }
        if self.rested(p) {
            let _ = server::swing_arm(p.id, Hand::MainHand);
            let c = at.center();
            particles("minecraft:lava", c, 6, 0.15, 0.0);
            particles("minecraft:campfire_cosy_smoke", c.offset(0.0, 0.5, 0.0), 2, 0.1, 0.02);
            sound("minecraft:block.campfire.crackle", c, 1.0, 1.2);
            sound("minecraft:block.wood.hit", c, 0.5, 0.7);
        }
        true
    }

    fn leaf(&mut self, p: &Player, at: BlockPos) {
        if self.rested(p) {
            self.books = self.books.wrapping_mul(5).wrapping_add(server::current_tick() as usize | 1);
            sound("minecraft:item.book.page_turn", at.center(), 0.8, 1.0);
            p.send_action_bar(&format!("§f{}", shelf::line(self.books >> 1)));
            feats::give(p, "pastimes:read");
        }
    }

    fn harvest(&mut self, p: &Player, at: BlockPos, block: &str) -> bool {
        let Some((seed, young)) = crops::ripe(block) else { return false };
        // Broken as if they did it, so that whoever guards the place or counts harvests knows.
        if p.break_block(at).is_err() {
            return false;
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        self.after(2, Later::Plant { player: p.id, at, seed, block: young });
        true
    }

    /// Plant again what was harvested, with a seed of what dropped or of their own.
    fn plant(&self, player: i32, at: BlockPos, seed: &str, block: &str) {
        let is_air = |b: &str| matches!(id_of(b), "minecraft:air" | "minecraft:cave_air");
        // Something kept it, or planted it already.
        if !is_air(&server::get_block(at)) {
            return;
        }
        let dropped = server::entities_near(at.center(), 2.0).into_iter().find_map(|e| Some((e.id, e.item.filter(|i| i.id == seed)?)));
        let paid = match dropped {
            Some((id, mut stack)) => {
                stack.count -= 1;
                server::set_item_entity(id, &stack).is_ok()
            }
            None => server::take_item(player, seed, 1) == 1 || server::get_player(player).is_some_and(|p| p.game_mode == GameMode::Creative),
        };
        if paid && server::set_block(at, block).is_ok() {
            sound("minecraft:item.crop.plant", at.center(), 0.7, 1.0);
        }
    }

    /// The other half of a double door goes the way of the first.
    fn fellow(&self, door: BlockPos, was: bool) {
        let first = server::get_block(door);
        if !doors::is_door(&first) || doors::is_open(&first) == was {
            return;
        }
        let Some(at) = doors::other_way(&first).map(|d| door.next(d)) else { return };
        let second = server::get_block(at);
        if !doors::pair(&first, &second) || doors::is_open(&second) != was {
            return;
        }
        let open = if was { "false" } else { "true" };
        let other = at.offset(0, if block_property(&second, "half") == Some("upper") { -1 } else { 1 }, 0);
        for part in [at, other] {
            let b = server::get_block(part);
            if doors::is_door(&b) && doors::is_open(&b) == was {
                let _ = server::set_block_property(part, "open", open);
            }
        }
    }

    fn high_five(&mut self, p: &Player, other: &Entity) {
        let now = server::current_tick();
        let _ = server::swing_arm(p.id, Hand::MainHand);
        if self.hands.get(&other.id).is_some_and(|(whom, until)| *whom == p.id && now <= *until) {
            self.hands.remove(&other.id);
            self.hands.remove(&p.id);
            let (a, b) = (p.location, other.location);
            let between = Location { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 + 1.6, z: (a.z + b.z) / 2.0, ..a };
            let _ = server::swing_arm(other.id, Hand::MainHand);
            sound("minecraft:entity.player.attack.strong", between, 1.0, 1.7);
            particles("minecraft:crit", between, 14, 0.1, 0.35);
            for who in [Some(p.clone()), server::get_player(other.id)].into_iter().flatten() {
                who.send_action_bar("§eHigh five!");
                feats::give(&who, "pastimes:five");
            }
            return;
        }
        let new = self.hands.insert(p.id, (other.id, now + HAND_UP)).is_none_or(|(whom, until)| whom != other.id || now > until);
        if new {
            p.send_action_bar("§7You raise a hand for a high five");
            if let Some(o) = server::get_player(other.id) {
                o.send_action_bar(&format!("§e{} wants a high five!§7 Right-click them with an empty hand", p.name));
            }
        }
    }

    fn pet(&mut self, p: &Player, e: &Entity, noise: &str) {
        if !self.rested(p) {
            return;
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        let _ = e.look_at(p.eyes());
        particles("minecraft:heart", e.location.offset(0.0, 0.9, 0.0), 3, 0.3, 0.0);
        sound(noise, e.location, 0.8, 1.1);
        feats::give(p, "pastimes:pet");
    }

    /// What an empty hand does to a block. True when it did something.
    fn touch(&mut self, p: &Player, at: BlockPos, block: &str) -> bool {
        if p.sneaking {
            let feet = p.location.offset(0.0, -0.1, 0.0).block();
            if self.cfg.sit_on_ground && at == feet && p.location.pitch > 55.0 && server::vehicle(p.id).is_none() {
                self.later.retain(|(_, l)| !matches!(l, Later::Ground { player, .. } if *player == p.id));
                self.after(1, Later::Ground { player: p.id, until: server::current_tick() + SETTLE });
                p.send_action_bar("§7Release sneak to sit down");
                return true;
            }
            return false;
        }
        if self.cfg.read && block == "minecraft:bookshelf" {
            self.leaf(p, at);
            return true;
        }
        self.cfg.harvest && self.harvest(p, at, block) || self.sit_on(p, at, block)
    }
}

impl Plugin for Pastimes {
    fn enable() -> Result<Self, String> {
        worlds::storage(&[STAND]);
        let cfg = Config::load()?;
        Command::new("sit").description("Sit on the ground, or toggle right-click sitting on seats").usage("/sit [on|off]").register()?;
        server::publish("testbench:test", include_str!("../data/test_seats.toml"));
        let clicks = Clicks::choose(&cfg)?;
        Ok(Pastimes { cfg, clicks, seats: HashMap::new(), later: Vec::new(), hands: HashMap::new(), did: HashMap::new(), used: HashMap::new(), clock: None, books: 7 })
    }

    fn disable(&mut self) {
        let sitting: Vec<i32> = self.seats.keys().copied().collect();
        for who in sitting {
            self.get_up(who);
        }
    }

    fn content() -> Content {
        feats::content(Content::new(), ID, "minecraft:block/spruce_planks", &advancements::feats())
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            server::publish("testbench:test", include_str!("../data/test_seats.toml"));
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let CommandSender::Player(p) = sender else {
            server::reply("Only players can use /sit.");
            return Outcome::Allow;
        };
        let key = format!("{OFF}{}", p.uuid);
        match args.first().map(String::as_str) {
            None if self.seats.contains_key(&p.id) => self.get_up(p.id),
            None if !self.cfg.sit_on_ground => server::reply("§7Sitting on the ground is disabled on this server."),
            None => {
                if !self.sit_down(&p) {
                    server::reply("§7You can't sit here.");
                }
            }
            Some("on") => {
                server::storage_delete(&key);
                server::reply("Click-to-sit enabled. Right-click stairs, slabs, logs, or carpets with an empty hand to sit.");
            }
            Some("off") => {
                if let Err(e) = server::storage_set(&key, "1") {
                    flint_plugin::warn!("{} cannot switch sitting off: {e}", p.name);
                }
                server::reply("Click-to-sit disabled. Use /sit on to re-enable it (/sit still works on the ground).");
            }
            _ => server::reply("/sit [on|off]"),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        (args.len() <= 1).then(|| vec!["on".into(), "off".into()])
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        self.clicks.heard();
        let Some(at) = block.filter(|_| player.game_mode != GameMode::Spectator) else { return Outcome::Allow };
        let now = server::current_tick();
        if hand == Hand::OffHand {
            // The game asks for the other hand with the same click.
            return if self.used.get(&player.id).is_some_and(|t| now <= t + 1) { Outcome::Cancel } else { Outcome::Allow };
        }
        // Asked for once, as clicks come by the dozen and most of them are none of ours.
        let b = server::get_block(at);
        let did = match item.as_ref().map(|i| i.id.as_str()) {
            None => self.touch(&player, at, &b),
            Some("minecraft:stick") => self.cfg.poke && !player.sneaking && self.poke(&player, at, &b),
            Some(hoe) if hoe.ends_with("_hoe") => self.cfg.harvest && !player.sneaking && self.harvest(&player, at, &b),
            // Nothing else to do on a chair, and a hand is seldom empty on the road.
            Some(tool) if idle_on_seats(tool) => !player.sneaking && self.sit_on(&player, at, &b),
            _ => false,
        };
        if did {
            self.used.insert(player.id, now);
            return Outcome::Cancel;
        }
        if self.cfg.double_doors && doors::is_door(&b) {
            self.after(1, Later::Fellow { door: at, open: doors::is_open(&b) });
        }
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        if hand != Hand::MainHand || player.held_item.is_some() || player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        if entity.is_player() {
            if self.cfg.high_five && player.location.distance(&entity.location) < 4.0 {
                self.high_five(&player, &entity);
            }
            return Outcome::Allow;
        }
        if self.cfg.pet
            && player.sneaking
            && let Some(noise) = animals::sound(&entity.kind)
        {
            self.pet(&player, &entity, noise);
            if animals::obeys(&entity.kind) {
                return Outcome::Cancel;
            }
        }
        Outcome::Allow
    }

    fn on_block_hit(&mut self, player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        if self.cfg.knock
            && player.held_item.is_none()
            && matches!(player.game_mode, GameMode::Survival | GameMode::Adventure)
            && doors::is_door(&block)
            && self.rested(&player)
        {
            let (sound, pitch) = doors::knock(&block);
            for n in 0..3 {
                self.after(1 + n * 4, Later::Knock { at: pos.center(), sound, pitch: pitch + n as f32 * 0.03 });
            }
            feats::give(&player, "pastimes:knock");
        }
        Outcome::Allow
    }

    fn on_toggle_sneak(&mut self, player: Player, sneaking: bool) -> Outcome {
        self.clicks.sneaks(player.id, sneaking);
        Outcome::Allow
    }

    fn on_dismount(&mut self, rider: Entity, vehicle: Option<Entity>) -> Outcome {
        let left = vehicle.map(|v| v.id);
        if self.seats.get(&rider.id).is_some_and(|s| left.is_none_or(|v| v == s.entity)) {
            let s = self.seats.remove(&rider.id).expect("it is there");
            server::remove_entity(s.entity);
            self.after(1, Later::Stand { player: rider.id, seat: s.at, to: s.stand });
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        if let Some(s) = self.seats.remove(&player.id) {
            // They are saved where they sat, which is half in the ground.
            if let Err(e) = server::storage_set(&format!("{STAND}{}", player.uuid), &write(&s.stand)) {
                flint_plugin::warn!("where {} stood is lost: {e}", player.name);
            }
            server::remove_entity(s.entity);
        }
        for map in [&mut self.did, &mut self.used] {
            map.remove(&player.id);
        }
        self.hands.remove(&player.id);
        self.clicks.sneaks(player.id, false);
        self.wind();
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        // (Whoever came through an update of the running server may sneak already.)
        if self.cfg.sit_on_ground && player.sneaking {
            self.clicks.sneaks(player.id, true);
        }
        let key = format!("{STAND}{}", player.uuid);
        if let Some(to) = server::storage_get(&key).as_deref().and_then(read) {
            server::storage_delete(&key);
            self.after(1, Later::Stand { player: player.id, seat: player.location, to });
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let now = server::current_tick();
        let (due, later) = std::mem::take(&mut self.later).into_iter().partition(|(at, _)| *at <= now);
        self.later = later;
        let due: Vec<(u64, Later)> = due;
        for (_, what) in due {
            match what {
                Later::Fellow { door, open } => self.fellow(door, open),
                Later::Knock { at, sound: name, pitch } => sound(name, at, 1.0, pitch),
                Later::Plant { player, at, seed, block } => self.plant(player, at, seed, &block),
                Later::Stand { player, seat, to } => {
                    if !self.seats.contains_key(&player) {
                        self.put_back(player, seat, to);
                    }
                }
                Later::Ground { player, until } => match server::get_player(player) {
                    Some(p) if p.sneaking && now < until => self.later.push((now + BEAT, Later::Ground { player, until })),
                    Some(p) if !p.sneaking => {
                        self.sit_down(&p);
                    }
                    _ => {}
                },
            }
        }
        self.mind_seats(now);
        self.wind();
        Outcome::Allow
    }
}
