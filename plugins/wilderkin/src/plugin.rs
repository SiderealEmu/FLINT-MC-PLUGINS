//! What the server tells the plugin, and which part hears of it.

use crate::ID;
use crate::bonds::Mode;
use crate::config::Config;
use crate::content::*;
use crate::habits;
use crate::homes::{self, Homes};
use crate::notes::{self, Notes};
use crate::sky::Sky;
use crate::species::{self, SOARS, SPECIES};
use crate::wild::{BEAT, Wild, bitten};
use crate::world::*;
use flint_plugin::prelude::*;
use peril::Peril;
use std::collections::HashMap;

/// What is to be done a little later.
enum Later {
    /// A phoenix comes back out of its ashes, with whom it belonged to.
    Rise { at: Location, friend: Option<(String, String)>, seen_by: Vec<i32> },
}

/// An animal seen through it goes into the field notes.
const SPYGLASS: &str = "minecraft:spyglass";

/// The word that marks the animals of a look test: they are not saved, and `/animals away test` takes only them.
pub const TEST: &str = "test";

/// Where an animal that is brought stands: before the player, or else round them, where no other animal is.
fn room(l: &Location, width: f64, there: &[(Location, f64)]) -> Location {
    let spots = [5.0, 9.0, 13.0, 17.0].into_iter().flat_map(|far| [0.0_f64, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0].map(|turn| (far, turn)));
    let at = |(far, turn): (f64, f64)| {
        let yaw = f64::from(l.yaw) + turn;
        let at = l.offset(-yaw.to_radians().sin() * far, 0.0, yaw.to_radians().cos() * far);
        // It looks at the player.
        Location { yaw: (yaw + 180.0) as f32, pitch: 0.0, ..at }
    };
    let free = |at: &Location| there.iter().all(|(o, w)| (o.x - at.x).hypot(o.z - at.z) > (w + width) / 2.0 + 1.5);
    spots.map(at).find(free).unwrap_or_else(|| at((5.0, 0.0)))
}

/// The look tests for Test Bench.
const LOOKS: [&str; 4] = [include_str!("../data/test_parade.toml"), include_str!("../data/test_friends.toml"), include_str!("../data/test_homes.toml"), include_str!("../data/test_life.toml")];

/// Quests for Saga, whose people ask about the animals.
const QUESTS: &str = include_str!("../data/quests.toml");

pub struct Wilderkin {
    wild: Wild,
    sky: Sky,
    notes: Notes,
    later: Vec<(u64, Later)>,
    /// When each player last clicked: one click is told twice, for each hand.
    used: HashMap<i32, u64>,
    /// Who rides through the air, on whom, and the timer that carries them.
    riders: HashMap<i32, i32>,
    wings: Option<u32>,
}

impl Wilderkin {
    fn take_off(&mut self, rider: i32, mount: i32) {
        self.riders.insert(rider, mount);
        self.wings.get_or_insert_with(|| server::schedule(2, 2));
    }

    /// One step of all who ride through the air.
    fn soar(&mut self) {
        self.riders.retain(|rider, mount| {
            let Some(keys) = server::held_keys(*rider) else { return false };
            if server::vehicle(*rider) != Some(*mount) {
                return false;
            }
            let Some(p) = server::get_entity(*rider) else { return false };
            let ground = server::on_ground(*mount);
            if ground && !keys.jump {
                return true;
            }
            let (yaw, pitch) = ((p.location.yaw as f64).to_radians(), (p.location.pitch as f64).to_radians());
            let ahead = if keys.forward || !keys.jump { 0.72 } else { 0.25 };
            let up = if keys.jump { 0.42 } else { (-pitch.sin() * 0.5).min(0.0) - 0.06 };
            server::set_velocity(*mount, Vec3::new(-yaw.sin() * pitch.cos() * ahead, up, yaw.cos() * pitch.cos() * ahead));
            if keys.jump && server::current_tick() % 12 < 2 {
                sound("minecraft:entity.ender_dragon.flap", p.location, 0.6, 1.5);
            }
            true
        });
        if self.riders.is_empty()
            && let Some(t) = self.wings.take()
        {
            server::cancel_task(t);
        }
    }

    fn command(&mut self, sender: CommandSender, args: &[String]) -> String {
        let me = match &sender {
            CommandSender::Player(p) => Some(p.clone()),
            _ => None,
        };
        match args.first().map(String::as_str) {
            None => {
                let Some(p) = me else { return format!("{} animals, {} of them wild around players now.", SPECIES.len(), self.wild.guests.len()) };
                self.notes.begin(&p);
                String::new()
            }
            Some("bring") => {
                let Some(p) = me.filter(|p| p.is_op(2)) else { return "§cOnly operators in the game can do that.".into() };
                let Some(s) = args.get(1).and_then(|id| species::of(&format!("{ID}:{id}"))) else { return "§cWhich animal? /animals bring <name> [how many] [friend|baby]".into() };
                let n: u32 = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(1).clamp(1, 20);
                let how = args.iter().skip(2).find(|a| matches!(a.as_str(), "friend" | "baby"));
                let mark = if args.iter().skip(2).any(|a| a == TEST) { TEST } else { "1" };
                let mut there: Vec<(Location, f64)> = server::entities_near(p.location, 24.0).iter().filter_map(|e| Some((e.location, species::of(&e.kind)?.width()))).collect();
                for _ in 0..n {
                    let at = room(&p.location, s.width(), &there);
                    there.push((at, s.width()));
                    let Some(e) = self.wild.spawn(s, at, how.is_some_and(|h| h == "baby")).and_then(server::get_entity) else { continue };
                    let _ = e.set_data("brought", mark);
                    if how.is_some_and(|h| h == "friend") {
                        self.wild.befriend(&e, &p);
                        self.wild.order(&e, Mode::Stay);
                    }
                    if mark == TEST {
                        let _ = server::set_saved(e.id, false);
                    }
                }
                format!("§a{n} x {}", s.name)
            }
            Some("scene") => {
                let Some(p) = me.filter(|p| p.is_op(2)) else { return "§cOnly operators in the game can do that.".into() };
                self.wild.night = is_night();
                self.wild.scene(&p, args.get(1).map_or("", String::as_str), args.get(2..).unwrap_or_default(), &self.sky)
            }
            Some("away") => {
                if me.as_ref().is_some_and(|p| !p.is_op(2)) {
                    return "§cOnly operators can do that.".into();
                }
                let test = args.get(1).is_some_and(|a| a == TEST);
                if test {
                    self.wild.homes.undo();
                }
                // (Of the game's own only what came with a test.)
                let goes = |e: &Entity| (species::of(&e.kind).is_some() || test && habits::of(&e.kind).is_some()) && if test { e.data("brought").as_deref() == Some(TEST) } else { e.data("friend").is_none() || e.data("brought").is_some() };
                // (The console, which ends a look test, is nowhere: it means all of them.)
                let lands = me.map_or(vec![Dimension::Overworld, Dimension::Nether, Dimension::TheEnd], |p| vec![p.location.dimension]);
                let n = lands.into_iter().flat_map(server::entities).filter(|e| goes(e) && e.remove()).count();
                format!("§a{n} animals are gone.")
            }
            _ => "§e/animals §7opens your field notes. Operators: §e/animals bring <name> [how many] [friend|baby]§7, §e/animals scene <what> [who]§7, §e/animals away".into(),
        }
    }
}

impl Wilderkin {
    /// Somebody tamed or bred a guest of the game's own kinds: it stays from now on.
    fn stays(&mut self, e: &Entity) {
        if self.wild.guests.contains(&e.id) {
            self.wild.stop(e);
            let _ = e.end_task();
            self.wild.keep(e.id);
        }
    }
}

impl Plugin for Wilderkin {
    fn enable() -> Result<Self, String> {
        let cfg = Config::load()?;
        // (Homes are places in a world: a new world has none of them.)
        worlds::tables(homes::TABLES)?;
        let homes = Homes::open()?;
        Command::new("animals").description("Open your Field Guide of discovered animals").usage("/animals [bring <name>]").register()?;
        // Everybody clicks and eats all the time, mostly with things that are none of our business.
        server::hear_with("on_interact", &["wilderkin:*", SPYGLASS])?;
        server::hear_with("on_consume", &[ANTIDOTE, DRAUGHT])?;
        server::schedule(BEAT as u32, BEAT as u32);
        server::publish("seasons:ask", "");
        server::publish("tempest:ask", "");
        server::publish(peril::ASK, "");
        LOOKS.iter().for_each(|t| server::publish("testbench:test", t));
        server::publish("saga:quests", QUESTS);
        Ok(Wilderkin { wild: Wild::new(cfg, server::game_time() ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64), homes), sky: Sky::default(), notes: Notes::default(), later: Vec::new(), used: HashMap::new(), riders: HashMap::new(), wings: None })
    }

    fn disable(&mut self) {
        self.wild.grow(server::current_tick(), true);
        for (id, w) in &mut self.wild.wits {
            if let Some(e) = w.act.and_then(|_| server::get_entity(*id)) {
                w.wake(&e);
            }
        }
    }

    fn content() -> Content {
        crate::content::content()
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        let read = match topic.as_str() {
            peril::TOPIC => {
                self.wild.peril.hear(&payload);
                Ok(())
            }
            "seasons:now" => self.sky.seasons(&payload),
            "tempest:storms" => self.sky.storms(&payload),
            "saga:quests?" => {
                server::publish("saga:quests", QUESTS);
                Ok(())
            }
            "testbench:tests?" => {
                LOOKS.iter().for_each(|t| server::publish("testbench:test", t));
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = read {
            flint_plugin::warn!("{from} said something that can't be read: {e}");
        }
        Outcome::Allow
    }

    fn on_plugin_stop(&mut self, id: String, _why: PluginEnd) -> Outcome {
        match id.as_str() {
            "seasons" => self.sky.no_seasons(),
            "tempest" => self.sky.no_storms(),
            "saga" => self.wild.peril = Peril::default(),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        if self.wings == Some(task) {
            self.soar();
            return Outcome::Allow;
        }
        let now = server::current_tick();
        if self.wild.timer == Some(task) {
            self.wild.step(now);
            return Outcome::Allow;
        }
        let players = server::online_players();
        self.wild.beat(now, &players, &self.sky);
        if now % 80 < BEAT {
            self.wild.tend(&players);
        }
        for (_, what) in self.later.extract_if(.., |l| l.0 <= now).collect::<Vec<_>>() {
            match what {
                Later::Rise { at, friend, seen_by } => {
                    let Some(sp) = species::of("wilderkin:phoenix") else { continue };
                    particles("minecraft:flame", at.offset(0.0, 0.8, 0.0), 120, 0.7, 0.12);
                    particles("minecraft:lava", at.offset(0.0, 0.5, 0.0), 20, 0.4, 0.0);
                    sound("minecraft:item.totem.use", at, 0.8, 1.3);
                    let Some(e) = self.wild.spawn(sp, at, false).and_then(server::get_entity) else { continue };
                    if let Some((uuid, name)) = friend {
                        let _ = e.set_data("friend", &uuid);
                        let _ = e.set_data("friend_name", &name);
                        self.wild.keep(e.id);
                        self.wild.order(&e, Mode::Follow);
                    }
                    for p in players.iter().filter(|p| seen_by.contains(&p.id)) {
                        feats::give(p, "wilderkin:reborn");
                    }
                }
            }
        }
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        let Some(sp) = species::of(&entity.kind) else { return Outcome::Allow };
        if player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        let now = server::current_tick();
        if self.used.get(&player.id).is_some_and(|t| now <= t + 2) {
            return Outcome::Cancel;
        }
        if hand == Hand::OffHand {
            return Outcome::Cancel;
        }
        if held(&player) == NOTES {
            self.used.insert(player.id, now);
            notes::saw(&player, sp);
            self.notes.about(&player, sp);
            return Outcome::Cancel;
        }
        let did = self.wild.click(&player, &entity);
        if did {
            self.used.insert(player.id, now);
            // (`on_mount` does not tell of those we seat ourselves.)
            if sp.is(SOARS) && server::vehicle(player.id) == Some(entity.id) {
                self.take_off(player.id, entity.id);
            }
        }
        Outcome::allow_if(!did)
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(item) = item.filter(|i| hand == Hand::MainHand && (i.id.starts_with("wilderkin:") || i.id == SPYGLASS)) else { return Outcome::Allow };
        if player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        let now = server::current_tick();
        let again = self.used.get(&player.id).is_some_and(|t| now <= t + if item.id == WHISTLE { 15 } else { 4 });
        match item.id.as_str() {
            SPYGLASS => {
                if let Some(e) = player.target_entity(96.0)
                    && let Some(sp) = species::of(&e.kind)
                {
                    notes::saw(&player, sp);
                }
                return Outcome::Allow;
            }
            _ if again => return Outcome::Cancel,
            NOTES => self.notes.begin(&player),
            WHISTLE => self.wild.whistle(&player),
            BASKET_FULL => {
                let Some(at) = block else { return Outcome::Allow };
                if !self.wild.unpack(&player, &item, Location { yaw: player.location.yaw + 180.0, pitch: 0.0, ..at.offset(0, 1, 0).center().offset(0.0, -0.5, 0.0) }) {
                    return Outcome::Allow;
                }
            }
            _ => return Outcome::Allow,
        }
        self.used.insert(player.id, now);
        Outcome::Cancel
    }

    fn on_consume(&mut self, player: Player, item: ItemStack) -> Outcome {
        let ends: &[&str] = match item.id.as_str() {
            ANTIDOTE => &["poison", "wither"],
            DRAUGHT => &["poison", "wither", "weakness", "slowness", "mining_fatigue", "blindness", "nausea", "darkness", "hunger", "bad_omen", "levitation"],
            _ => &[],
        };
        for e in ends {
            server::remove_effect(player.id, &format!("minecraft:{e}"));
        }
        Outcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        if attacker.is_some_and(|by| self.wild.spares(entity.id, by)) {
            return DamageOutcome::Cancel;
        }
        if !entity.kind.starts_with("wilderkin:") {
            return DamageOutcome::Allow;
        }
        let by = attacker.and_then(server::get_player);
        self.wild.hurt(&entity, by.as_ref(), amount, server::current_tick())
    }

    fn on_damage(&mut self, player: Player, _amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        if let Some(e) = attacker.and_then(server::get_entity).filter(|e| e.kind.starts_with("wilderkin:")) {
            bitten(&player, &e);
        }
        DamageOutcome::Allow
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        if habits::of(&entity.kind).is_none() {
            return Outcome::Allow;
        }
        self.wild.jobs.remove(&entity.id);
        self.wild.life.remove(&entity.id);
        self.wild.homes.leaves(entity.id, true);
        if let Some(by) = killer {
            self.wild.caught(&entity, by, server::current_tick());
        }
        self.wild.wits.remove(&entity.id);
        self.wild.guests.remove(&entity.id);
        let friend = entity.data("friend").map(|f| (f, entity.data("friend_name").unwrap_or_default()));
        if entity.kind == "wilderkin:phoenix" && entity.data("ashes").is_none() {
            particles("minecraft:ash", entity.location.offset(0.0, 0.4, 0.0), 80, 0.5, 0.02);
            particles("minecraft:flame", entity.location.offset(0.0, 0.4, 0.0), 40, 0.4, 0.05);
            let _ = server::drop_item(&ItemStack::new("wilderkin:phoenix_plume", 1), entity.location);
            let seen_by = server::online_players().iter().filter(|p| p.location.distance(&entity.location) < 40.0).map(|p| p.id).collect();
            self.later.push((server::current_tick() + 100, Later::Rise { at: entity.location, friend, seen_by }));
        } else if let Some((uuid, _)) = friend
            && let Some(p) = server::online_players().iter().find(|p| p.uuid == uuid)
            && let Some(sp) = species::of(&entity.kind)
        {
            p.send_message(&format!("§7{} has died.", entity.name.clone().unwrap_or_else(|| format!("Your {}", sp.name.to_lowercase()))));
        }
        Outcome::Allow
    }

    fn on_tame(&mut self, _player: Player, entity: Entity) -> Outcome {
        // One of the game's that we brought: it belongs to somebody now.
        self.stays(&entity);
        Outcome::Allow
    }

    fn on_breed(&mut self, _player: Option<Player>, parent: Entity, other: Entity, _child: Option<Entity>) -> Outcome {
        for e in [parent, other] {
            self.stays(&e);
        }
        Outcome::Allow
    }

    fn on_mount(&mut self, rider: Entity, vehicle: Entity) -> Outcome {
        if rider.is_player() && species::of(&vehicle.kind).is_some_and(|s| s.is(SOARS)) {
            self.take_off(rider.id, vehicle.id);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let says = self.command(sender, &args);
        if !says.is_empty() {
            server::reply(&says);
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        if let CommandSender::Player(p) = &sender
            && !p.is_op(2)
        {
            return Some(Vec::new());
        }
        Some(match args.len() {
            0 | 1 => vec!["bring".into(), "scene".into(), "away".into()],
            2 if args[0] == "bring" => SPECIES.iter().map(|s| s.id.to_string()).collect(),
            2 if args[0] == "scene" => crate::scenes::names(),
            3 | 4 if args[0] == "bring" => vec!["friend".into(), "baby".into()],
            _ => Vec::new(),
        })
    }
    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.notes.panels.answered(&player, form, &response) {
            self.notes.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.notes.forget(&player);
        self.used.remove(&player.id);
        self.riders.remove(&player.id);
        Outcome::Allow
    }
}
