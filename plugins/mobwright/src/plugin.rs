//! What the server tells, and the commands.

use crate::def::{Mob, When, full};
use crate::fight::{Target, fair};
use crate::live::{Herd, KEY as MOBS, called, marked};
use crate::places::{self, Place, Places, dimension_named};
use crate::rng::Rng;
use crate::screens::Screens;
use crate::store;
use flint_plugin::prelude::*;
use flint_plugin::warn;
use peril::Peril;
use sight::Sight;
use std::rc::Rc;

/// Ticks between two looks at the mobs.
const BEAT: u32 = 10;
/// Ticks between two looks while something is about to happen.
const QUICK: u32 = 1;
pub const ADMIN: &str = "mobwright.admin";
/// What only matters while one of ours is in the world.
const HEARD: [&str; 6] = ["on_damage", "on_entity_damage", "on_entity_drops", "on_entity_death", "on_ignite", "on_transform"];
const LOOK_TEST: &str = include_str!("../testbench/mobwright.toml");

pub struct Mobwright {
    pub mobs: Vec<Rc<Mob>>,
    /// What is wrong with the files that are no mobs.
    pub problems: Vec<String>,
    pub herd: Herd,
    pub places: Places,
    pub screens: Screens,
    rng: Rng,
    sight: Sight,
    peril: Peril,
    /// New mobs of the game that one of ours takes the place of, once they are in the world: until then another
    /// plugin may still keep them out. And those that are ours already and have to be made so.
    swaps: Vec<(i32, Rc<Mob>, bool)>,
    beat: u32,
    quick: Option<u32>,
    hears: bool,
}

/// Those that come into the world by themselves.
fn by_itself(reason: &str) -> bool {
    matches!(reason, "natural" | "chunk_generation" | "structure" | "reinforcement" | "patrol")
}

/// Whether a kind is one of those named: ids and tags.
fn among(kind: TagKind, id: &str, names: &[String]) -> bool {
    names.iter().any(|n| {
        let n = full(n);
        n.strip_prefix('#').map_or(n == id, |tag| server::has_tag(kind, id, tag))
    })
}

impl Plugin for Mobwright {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Mobwright")
    }

    fn content() -> Content {
        store::looks(crate::screens::content(Content::new()))
    }

    fn enable() -> Result<Mobwright, String> {
        worlds::storage(&[places::KEY, MOBS]);
        if let Err(e) = store::begin() {
            warn!("{e}");
        }
        permission::declare(ADMIN, "Make mobs and bosses, call them, and say where they come back", 2)?;
        Command::new("mobwright")
            .description("Mobs and bosses of this server's own")
            .usage("/mobwright [call | egg | place | places | unplace | list | clear | reload]")
            .alias("mw")
            .op_level(2)
            .permission(ADMIN)
            .register()?;
        let mut m = Mobwright {
            mobs: Vec::new(),
            problems: Vec::new(),
            herd: Herd::default(),
            places: Places::load(),
            screens: Screens::default(),
            rng: Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick()),
            sight: Sight::new(100),
            peril: Peril::default(),
            swaps: Vec::new(),
            beat: server::schedule(BEAT, BEAT),
            quick: None,
            hears: true,
        };
        m.herd.load();
        m.read_files();
        server::publish("testbench:test", LOOK_TEST);
        server::publish(peril::ASK, "");
        server::publish(peril::RED_ASK, "");
        m.listen();
        Ok(m)
    }

    fn disable(&mut self) {
        self.herd.hide_all();
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic == peril::TOPIC {
            self.peril.hear(&payload);
        }
        if topic == peril::RED {
            self.peril.hear_red(&payload);
        }
        if topic == "testbench:tests?" {
            server::publish("testbench:test", LOOK_TEST);
        }
        Outcome::Allow
    }

    /// `call` brings one (`<mob> <dimension> <x> <y> <z>`), and the answer is its UUID. `mobs` lists the ids.
    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        match question.as_str() {
            "mobs" => Reply::Answer(self.mobs.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(" ")),
            "call" => self.call_for(&details).map_or_else(Reply::Refuse, Reply::Answer),
            _ => Reply::Pass,
        }
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.herd.left(player.id);
        self.screens.forget(player.id);
        Outcome::Allow
    }

    fn on_entity_spawn(&mut self, e: Entity) -> Outcome {
        if e.max_health <= 0.0 {
            return Outcome::Allow;
        }
        // From a spawn egg, a spawner or /summon.
        if let Some(m) = marked(&e, &self.mobs) {
            let ours = e.kind.starts_with("mobwright:");
            let m = m.clone();
            self.swap_soon(e.id, m, ours);
        } else if let Some(m) = self.instead_of(&e) {
            self.swap_soon(e.id, m, false);
        }
        Outcome::Allow
    }

    fn on_damage(&mut self, player: Player, _amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        // Its blows, not its spells and arrows.
        if cause.contains("mob_attack")
            && let Some(id) = attacker.filter(|a| self.herd.live.contains_key(a))
        {
            self.herd.triggered(id, When::Hit, Some(Target::player(&player)), server::current_tick());
            self.hurry();
        }
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, e: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let now = server::current_tick();
        // It struck another mob.
        if cause.contains("mob_attack")
            && let Some(id) = attacker.filter(|a| self.herd.live.contains_key(a))
        {
            self.herd.triggered(id, When::Hit, Some(Target::of(&e)), now);
            self.hurry();
        }
        if !self.herd.live.contains_key(&e.id) || matches!(cause.as_str(), "minecraft:generic_kill" | "minecraft:out_of_world" | "minecraft:outside_border") {
            return DamageOutcome::Allow;
        }
        let counts = self.herd.counts(e.id, now);
        if counts <= 0.0 {
            server::play_sound("minecraft:item.shield.block", e.location, 1.0, 0.8, None);
            return DamageOutcome::Cancel;
        }
        let by = attacker.and_then(server::get_player);
        if let (Some(p), Some(l)) = (&by, self.herd.live.get_mut(&e.id)) {
            l.hurt_by.entry(p.uuid.clone()).or_insert((p.name.clone(), 0.0)).1 += amount * counts as f32;
        }
        let target = by.as_ref().filter(|p| fair(p)).map(Target::player).or_else(|| attacker.and_then(server::get_entity).map(|a| Target::of(&a)));
        self.herd.triggered(e.id, When::Hurt, target, now);
        self.hurry();
        if counts < 1.0 { DamageOutcome::Change(amount * counts as f32) } else { DamageOutcome::Allow }
    }

    fn on_ignite(&mut self, e: Entity, _ticks: u32, cause: FireCause, _by: Option<i32>) -> AmountOutcome {
        match self.herd.live.get(&e.id) {
            Some(l) if cause == FireCause::Sun && !l.mob.burns => AmountOutcome::Cancel,
            _ => AmountOutcome::Allow,
        }
    }

    /// A zombie under water stays what it is.
    fn on_transform(&mut self, mob: Entity, _into: String) -> Outcome {
        if self.herd.live.contains_key(&mob.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    /// Comes before `on_entity_death`, and not when there is nothing: what the file says it leaves is dropped there.
    fn on_entity_drops(&mut self, e: Entity, _killer: Option<i32>, drops: Drops) -> DropsOutcome {
        let Some(l) = self.herd.live.get(&e.id) else { return DropsOutcome::Allow };
        let m = &l.mob;
        if m.usual_drops && m.experience.is_none() {
            return DropsOutcome::Allow;
        }
        let worn: Vec<String> = m.gear.pieces().into_iter().flatten().map(|i| i.id()).collect();
        let items = drops.items.into_iter().filter(|i| m.usual_drops || worn.contains(&i.id)).collect();
        DropsOutcome::Change(Drops { items, experience: if m.experience.is_some() { 0 } else { drops.experience } })
    }

    fn on_entity_death(&mut self, e: Entity, killer: Option<i32>) -> Outcome {
        if self.herd.live.contains_key(&e.id) {
            self.herd.died(&e, killer.and_then(server::get_player), &mut self.places, &mut self.rng, server::current_tick());
            self.hurry();
            self.listen();
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        let now = server::current_tick();
        if !self.swaps.is_empty() {
            self.swap(now);
        }
        if Some(task) == self.quick {
            if self.herd.fights.busy() {
                self.herd.fights.step(now, &server::online_players(), &mut self.rng);
                self.herd.wishes(&self.mobs, now);
            }
            if !self.herd.fights.busy() {
                server::cancel_task(task);
                self.quick = None;
            }
        }
        if task == self.beat && !(self.herd.known.is_empty() && self.places.0.is_empty()) {
            let players = server::online_players();
            self.herd.beat(&self.mobs, &mut self.places, &players, &mut self.sight, now);
            self.come_back(&players, now);
        }
        self.hurry();
        self.listen();
        Outcome::Allow
    }

    fn on_form_response(&mut self, p: Player, form: u32, response: FormResponse) -> Outcome {
        let Some((form, response)) = panels::filled(&p, form, response) else { return Outcome::Allow };
        self.answered(&p, form, response);
        self.hurry();
        self.listen();
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let said = self.command(&sender, &args);
        match said {
            Ok(words) if words.is_empty() => {}
            Ok(words) => server::reply(&words),
            Err(words) => server::reply(&format!("§c{words}")),
        }
        self.hurry();
        self.listen();
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let all: Vec<String> = match args[..] {
            [_] => ["call", "egg", "place", "places", "unplace", "list", "clear", "reload"].map(String::from).to_vec(),
            ["call" | "egg" | "place" | "clear", _] => self.mobs.iter().map(|m| m.id.clone()).collect(),
            ["unplace", _] => self.places.0.keys().map(u32::to_string).collect(),
            ["place", _, _] => vec!["300".into(), "900".into(), "3600".into()],
            _ => Vec::new(),
        };
        let last = args.last().copied().unwrap_or("");
        Some(all.into_iter().filter(|c| c.starts_with(last)).collect())
    }
}

impl Mobwright {
    /// Reads the files. What is wrong with them is told in the log and on the screen.
    pub fn read_files(&mut self) {
        (self.mobs, self.problems) = store::load();
        for p in &self.problems {
            warn!("{p}");
        }
        self.herd.renewed(&self.mobs, server::current_tick());
    }

    pub fn mob(&self, id: &str) -> Result<Rc<Mob>, String> {
        self.mobs.iter().find(|m| m.id == id).cloned().ok_or_else(|| {
            let ids: Vec<&str> = self.mobs.iter().map(|m| m.id.as_str()).collect();
            format!("There is no mob \"{id}\". There are: {}", ids.join(", "))
        })
    }

    /// Hears of blows and deaths only while they may be about one of ours.
    pub fn listen(&mut self) {
        let hears = !self.herd.live.is_empty();
        if hears != self.hears {
            self.hears = hears;
            for e in HEARD {
                if let Err(e) = server::hear(e, hears) {
                    warn!("{e}");
                }
            }
        }
    }

    /// Has a timer for every tick while something is about to happen.
    pub fn hurry(&mut self) {
        if self.quick.is_none() && self.herd.fights.busy() {
            self.quick = Some(server::schedule(QUICK, QUICK));
        }
    }

    // ---------- where they come from ----------

    /// Which of ours takes the place of a mob that turned up, if any.
    fn instead_of(&mut self, e: &Entity) -> Option<Rc<Mob>> {
        let mut reason = None;
        for m in &self.mobs {
            for s in &m.spawns {
                if !among(TagKind::EntityType, &e.kind, &s.instead_of) {
                    continue;
                }
                let at = &e.location;
                if dimension_named(&full(&s.dimension)).is_none_or(|d| d != at.dimension) || s.min_y.is_some_and(|y| at.y < y) || s.max_y.is_some_and(|y| at.y > y) {
                    continue;
                }
                // A story that has only begun has fewer of them.
                let peril = if self.peril.is_usual() || at.dimension != Dimension::Overworld {
                    peril::USUAL
                } else {
                    let players = server::online_players();
                    self.peril.at(players.iter().filter(|p| p.location.dimension == at.dimension).map(|p| (p.uuid.as_str(), p.location.distance(at))))
                };
                if !self.rng.chance(s.chance * if m.foe_of_players() { peril } else { peril::USUAL }) {
                    continue;
                }
                let night = (13_000..23_000).contains(&(server::time_of_day() % 24_000));
                let time = match s.time.as_str() {
                    "day" => !night,
                    "night" => night,
                    "red" => self.peril.is_red(),
                    _ => true,
                };
                let origin = server::spawn_location();
                let away = at.dimension != Dimension::Overworld || (at.x - origin.x).hypot(at.z - origin.z) >= s.away;
                // (Those that come in the next tick count too: the game brings many at once into empty land.)
                let many = self.herd.live.values().filter(|l| l.mob.id == m.id && l.at.dimension == at.dimension && l.at.distance(at) < 128.0).count() + self.swaps.iter().filter(|w| w.1.id == m.id).count();
                if !time || !away || many >= s.most || !(s.biomes.is_empty() || among(TagKind::Biome, &server::biome(at.block()), &s.biomes)) {
                    continue;
                }
                let why = reason.get_or_insert_with(|| server::spawn_reason(e.id).unwrap_or_default());
                if by_itself(why) {
                    return Some(m.clone());
                }
            }
        }
        None
    }

    fn swap_soon(&mut self, id: i32, m: Rc<Mob>, ours: bool) {
        self.swaps.push((id, m, ours));
        server::schedule(1, 0);
    }

    fn swap(&mut self, now: u64) {
        for (id, m, ours) in std::mem::take(&mut self.swaps) {
            // (Another plugin made something of it meanwhile: a mini-boss has a name.)
            let named = |e: &Entity| e.name.is_some() && marked(e, &self.mobs).is_none();
            let Some(e) = server::get_entity(id).filter(|e| e.health > 0.0 && !named(e)) else { continue };
            if self.herd.live.contains_key(&id) {
                continue;
            }
            if ours {
                let _ = server::merge_entity_data(id, &m.data(m.stays()));
                self.herd.make(&m, &e, None, now);
                continue;
            }
            match self.herd.call(&m, e.location, None, now) {
                Ok(_) => drop(server::remove_entity(id)),
                Err(e) => warn!("{} cannot come: {e}", m.id),
            }
        }
    }

    /// The places where the next may come.
    fn come_back(&mut self, players: &[Player], now: u64) {
        let time = server::game_time();
        let ready = self.places.ready(players, time, |n| self.herd.known.values().filter(|k| k.place == Some(n)).count());
        for n in ready {
            let Some(p) = self.places.0.get(&n).cloned() else { continue };
            // (Tried again later when it cannot be: the mob is gone, or the game is peaceful.)
            let due = time + p.every.max(5) * 20;
            if let Ok(m) = self.mob(&p.mob)
                && let Err(e) = self.herd.call(&m, p.at, Some(n), now)
            {
                warn!("{} cannot come back to place {n}: {e}", p.mob);
            }
            self.places.set(n, Place { due, ..p });
        }
    }

    fn call_for(&mut self, words: &str) -> Result<String, String> {
        let w: Vec<&str> = words.split_whitespace().collect();
        let [mob, dimension, x, y, z] = w[..] else { return Err("mob, dimension and three numbers".into()) };
        let m = self.mob(mob)?;
        let d = dimension_named(dimension).ok_or("no such dimension")?;
        let n = |t: &str| t.parse::<f64>().map_err(|e| e.to_string());
        let e = self.herd.call(&m, d.at(n(x)?, n(y)?, n(z)?), None, server::current_tick())?;
        self.hurry();
        self.listen();
        Ok(e.uuid)
    }

    // ---------- what an owner does, from a command or a screen ----------

    /// Calls some, a few steps ahead of somebody.
    pub fn call_near(&mut self, p: &Player, m: &Rc<Mob>, count: usize) -> Result<String, String> {
        let look = (p.location.yaw as f64).to_radians();
        let ahead = p.location.offset(-look.sin() * 5.0, 0.0, look.cos() * 5.0);
        let at = crate::fight::footing(&ahead).unwrap_or(p.location).facing(p.location.point());
        for _ in 0..count {
            self.herd.call(m, at, None, server::current_tick())?;
        }
        Ok(if count == 1 { format!("{}§r§7 is here.", m.name) } else { format!("{count} of {}§r§7 are here.", m.name) })
    }

    /// A spawn egg that brings one, from a hand or in a spawner.
    pub fn egg(&self, p: &Player, m: &Mob) -> Result<String, String> {
        let kind = &m.kind;
        let own = format!("{kind}_spawn_egg");
        let egg = |id: &str| {
            ItemStack::new(id, 1)
                .named(&format!("§r{}", m.name))
                .lore("§7Mobwright")
                .components(&format!("{{\"minecraft:entity_data\":{{id:\"{kind}\",Tags:[\"{}\"]}}}}", m.tag()))
        };
        // (Some mobs have no egg: then it is another's, with this one in it.)
        p.give_stack(&egg(&own)).or_else(|_| p.give_stack(&egg("minecraft:zombie_spawn_egg")))?;
        Ok(format!("An egg of {}§r§7. It works on a spawner too.", m.name))
    }

    pub fn place(&mut self, p: &Player, m: &Mob, every: u64, most: usize, leash: f64) -> u32 {
        self.places.add(Place { mob: m.id.clone(), at: p.location, every, most, leash, due: 0 })
    }

    /// A place goes, and those that belong to it with it.
    pub fn unplace(&mut self, n: u32) -> Result<String, String> {
        let p = self.places.remove(n).ok_or_else(|| format!("There is no place {n}. /mobwright places lists them."))?;
        let theirs: Vec<String> = self.herd.known.iter().filter(|(_, k)| k.place == Some(n)).map(|(u, _)| u.clone()).collect();
        for uuid in theirs {
            let id = self.herd.live.iter().find(|(_, l)| l.uuid == uuid).map(|(id, _)| *id);
            if let Some(id) = id {
                server::remove_entity(id);
                self.herd.live.remove(&id);
                self.herd.fights.forget(id);
            }
            self.herd.forget(&uuid);
        }
        Ok(format!("Place {n} of {} is gone, and those who were there.", p.mob))
    }

    fn command(&mut self, sender: &CommandSender, args: &[&str]) -> Result<String, String> {
        let player = || sender.player().ok_or("Only a player can do that: it happens where they stand.".to_string());
        let number = |t: &str, from: u64, to: u64| t.parse::<u64>().ok().filter(|n| (from..=to).contains(n)).ok_or_else(|| format!("\"{t}\" is no number from {from} to {to}."));
        match args {
            [] => match sender.player() {
                Some(p) => {
                    self.home(p);
                    Ok(String::new())
                }
                None => Ok(self.mobs.iter().map(|m| called(m)).collect::<Vec<_>>().join("\n")),
            },
            ["call", id, rest @ ..] => {
                let m = self.mob(id)?;
                match rest {
                    [x, y, z] => {
                        let n = |t: &str| t.parse::<f64>().map_err(|_| format!("\"{t}\" is no number."));
                        let d = sender.player().map_or(Dimension::Overworld, |p| p.location.dimension);
                        self.herd.call(&m, d.at(n(x)?, n(y)?, n(z)?), None, server::current_tick())?;
                        Ok(format!("{}§r§7 is there.", m.name))
                    }
                    [] => self.call_near(player()?, &m, 1),
                    [n] => self.call_near(player()?, &m, number(n, 1, 20)? as usize),
                    _ => Err("/mobwright call <mob> [how many | x y z]".into()),
                }
            }
            ["egg", id] => self.egg(player()?, &*self.mob(id)?),
            ["place", id, rest @ ..] => {
                let (m, p) = (self.mob(id)?, player()?);
                let every = rest.first().map_or(Ok(300), |t| number(t, 5, 604_800))?;
                let most = rest.get(1).map_or(Ok(1), |t| number(t, 1, 32))? as usize;
                let n = self.place(p, &m, every, most, 40.0);
                Ok(format!("{}§r§7 lives here now (place {n}) and comes back {every} seconds after it is beaten.", m.name))
            }
            ["places"] => {
                let all: Vec<String> = self.places.0.iter().map(|(n, p)| format!("§f{n}§7: {} at {:.0} {:.0} {:.0} in {}, every {} s, {} at most", p.mob, p.at.x, p.at.y, p.at.z, p.at.dimension.id(), p.every, p.most)).collect();
                Ok(if all.is_empty() { "There are no places yet. /mobwright place <mob> makes one where you stand.".into() } else { all.join("\n") })
            }
            ["unplace", n] => self.unplace(number(n, 1, u32::MAX as u64)? as u32),
            ["list"] => {
                let all: Vec<String> = self.herd.live.values().map(|l| format!("{}§r§7: {:.0} of {:.0} health at {:.0} {:.0} {:.0}, phase {}", l.mob.name, l.health, l.most, l.at.x, l.at.y, l.at.z, l.phase + 1)).collect();
                Ok(if all.is_empty() { "None of your mobs are near anybody.".into() } else { all.join("\n") })
            }
            ["clear"] => Ok(format!("Removed {} mobs.", self.herd.clear(None))),
            ["clear", id] => {
                let m = self.mob(id)?;
                Ok(format!("Removed {} mobs.", self.herd.clear(Some(&m.id))))
            }
            ["reload"] => {
                self.read_files();
                let mut words = format!("{} mobs.", self.mobs.len());
                for p in &self.problems {
                    words += &format!("\n§c{p}");
                }
                Ok(words)
            }
            _ => Err("/mobwright [call | egg | place | places | unplace | list | clear | reload]".into()),
        }
    }
}
