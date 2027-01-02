//! What happens on the server: dressing new mobs, picking mini-bosses, their fights, their
//! loot, the commands.

use crate::bosses::{self, KINDS, Make, Skill, TIER_NAMES, Trait};
use crate::config::{self, Config};
use crate::creatures::{self, CREATURES};
use crate::looks::{self, Custom, FACES, ID, SKELETON_FACES};
use crate::moves::{Players, fights, particles};
use crate::rng::Rng;
use crate::weaver::{self, Ask, Weaver};
use crate::wild::{self, Pack};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, color, log, storage};
use peril::Peril;
use sight::Sight;
use std::collections::{HashMap, HashSet};

/// Ticks between two looks at the mini-bosses.
const BEAT: u32 = 10;
/// Ticks between two searches for mini-bosses that came back with their chunk.
const SEARCH: u64 = 100;
/// Up to so many of them are asked for one by one; for more, all there is in the world is gone through.
const ONE_BY_ONE: usize = 200;
/// A mini-boss not seen for this long (100 days of the world) is forgotten.
const FORGET: u64 = 100 * 24_000;
const ADMIN: &str = "uniquemobs.admin";
/// Helpers a mini-boss can have at once.
const HELPERS: usize = 4;
/// Helpers a mini-boss calls in its life, for each star: they leave loot like any mob, and
/// must not be a farm.
const CALLS: usize = 5;
/// Boss bars a player sees at once.
const BARS: usize = 3;
/// Operators look at the giant spider from the Test Bench's menu.
const LOOK_TESTS: [&str; 2] = [include_str!("../assets/giant_spider.toml"), include_str!("../assets/creatures.toml")];

/// A mini-boss in the world.
struct Live {
    uuid: String,
    make: Make,
    name: String,
    at: Location,
    health: f32,
    max_health: f32,
    /// When its skills and its traits may be used again, in the order of `KINDS` and `Make`.
    skills: Vec<u64>,
    traits: Vec<u64>,
    helpers: Vec<i32>,
    called: usize,
    angry: bool,
    /// How the giant spider fights.
    weaver: Option<Weaver>,
}

/// What comes in place of a spider, a creeper or one of the undead.
enum Swap {
    Creature(usize),
    Giant,
    /// Is the giant already, from an egg or a command, and only has to become a mini-boss.
    Crown,
}

/// Something that was announced and happens a little later.
enum Soon {
    Frost(i32),
    Lightning(i32, Location),
}

pub struct UniqueMobs {
    config: Config,
    custom: Custom,
    rng: Rng,
    live: HashMap<i32, Live>,
    /// Every mini-boss there is, by UUID, also those whose chunk is not loaded.
    known: HashMap<String, Make>,
    soon: Vec<(u64, Soon)>,
    /// Boss bars on screens: player and mini-boss, and how full the bar is.
    bars: HashMap<(i32, i32), f32>,
    /// What the other plugins were told of them.
    told: bars::Told,
    sight: Sight,
    searched: u64,
    /// Heads to fetch, and those on their way.
    to_fetch: Vec<(String, String)>,
    fetching: HashMap<u32, String>,
    pack: Pack,
    /// How dangerous the land is to be for whom (from Saga).
    peril: Peril,
    /// Mobs of the game that another takes the place of, once they are in the world: until then
    /// another plugin may still keep them out.
    swaps: Vec<(i32, Swap)>,
    /// The timer for those in motion, while there are any.
    quick: Option<u32>,
    beat: u32,
}

fn at_height(l: &Location, h: f64) -> Location {
    l.offset(0.0, h, 0.0)
}

/// A UUID as SNBT has it: `[I;1,2,3,4]`.
fn uuid_snbt(uuid: &str) -> Option<String> {
    let n = u128::from_str_radix(&uuid.replace('-', ""), 16).ok()?;
    Some(format!("[I;{},{},{},{}]", (n >> 96) as i32, (n >> 64) as i32, (n >> 32) as i32, n as i32))
}

/// Whether a mob fits into a block.
pub fn open(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    matches!(id.strip_prefix("minecraft:").unwrap_or(id), "air" | "cave_air" | "void_air" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush")
}

/// The nearest place to stand at a column, a few blocks up or down.
fn footing(l: &Location) -> Option<Location> {
    [0, 1, -1, 2, -2, 3, -3].into_iter().find_map(|dy| {
        let feet = l.block().offset(0, dy, 0);
        let below = server::get_block(feet.offset(0, -1, 0));
        let fluid = below.starts_with("minecraft:water") || below.starts_with("minecraft:lava");
        let free = open(&server::get_block(feet)) && open(&server::get_block(feet.offset(0, 1, 0)));
        (free && !open(&below) && !fluid).then(|| Location { y: feet.y as f64, ..*l })
    })
}

fn is_baby(id: i32) -> bool {
    server::entity_data(id).is_some_and(|d| d.contains("IsBaby:1b"))
}

/// Whether players can meet a mini-boss from this spawn reason.
fn counts(reason: &str, spawners: bool) -> bool {
    match reason {
        "natural" | "chunk_generation" | "structure" | "reinforcement" | "patrol" | "event" => true,
        "spawner" | "trial_spawner" => spawners,
        _ => false,
    }
}

/// How likely a monster this far from the world's spawn is a mini-boss.
fn odds(c: &config::Bosses, distance: f64) -> f64 {
    c.chance * (1.0 + c.chance_per_1000_blocks * distance / 1000.0)
}

/// A chance made smaller or greater. Greater, it leaves one in ten as the game made them.
fn scaled(chance: f64, by: f64) -> f64 {
    if by > 1.0 { (chance * by).min(chance.max(0.9)) } else { chance * by }
}

/// How many of a kind of mini-boss a player has beaten.
fn kills(p: &Player, kind: &str) -> u32 {
    storage::get_as(&format!("kills/{}/{kind}", p.uuid)).unwrap_or(0)
}

impl Plugin for UniqueMobs {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Unique Mobs".into(), ..info }
    }

    fn content() -> Content {
        let read = |folder: &str| -> Vec<(String, Vec<u8>)> {
            looks::custom_names(folder).into_iter().filter_map(|n| std::fs::read(format!("{folder}/{n}.png")).ok().map(|b| (n, b))).collect()
        };
        let mut custom = read(FACES);
        // A name in both folders is one item; the first picture is its look.
        custom.extend(read(SKELETON_FACES));
        let mut seen = HashSet::new();
        custom.retain(|(n, _)| seen.insert(n.clone()));
        let (items, problems) = looks::items(&custom);
        for p in problems {
            log(LogLevel::Warn, &p);
        }
        let c = feats::content(Content::new(), "uniquemobs", "minecraft:block/soul_soil", &crate::advancements::all());
        let c = items.into_iter().fold(c, Content::item);
        CREATURES.iter().fold(c, |c, m| c.mob(m.mob()))
    }

    fn enable() -> Result<UniqueMobs, String> {
        worlds::storage(&["boss/"]);
        let config = Config::load()?;
        std::fs::create_dir_all(SKELETON_FACES).map_err(|e| format!("the folder faces cannot be made: {e}"))?;
        permission::declare(ADMIN, "Spawn mini-bosses and manage Unique Mobs settings", 2)?;
        Command::new("uniquemobs")
            .description("Spawn and manage mini-bosses and custom creatures")
            .usage("/uniquemobs boss <kind> [tier] | creature <kind> [hide] | folk [mob] | list | clear | reload")
            .alias("um")
            .op_level(2)
            .permission(ADMIN)
            .register()?;
        Command::new("bestiary").description("View mini-bosses and your kill counts").usage("/bestiary").register()?;
        let beat = server::schedule(BEAT, BEAT);
        let mut u = UniqueMobs {
            config,
            custom: Custom::default(),
            rng: Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick()),
            live: HashMap::new(),
            known: HashMap::new(),
            soon: Vec::new(),
            bars: HashMap::new(),
            told: bars::Told::default(),
            sight: Sight::new(100),
            searched: 0,
            to_fetch: Vec::new(),
            fetching: HashMap::new(),
            pack: Pack::default(),
            peril: Peril::default(),
            swaps: Vec::new(),
            quick: None,
            beat,
        };
        let now = server::game_time();
        for key in storage::keys("boss/") {
            let kept = storage::get(&key).and_then(|v| {
                let (seen, make) = v.split_once(' ')?;
                (now.saturating_sub(seen.parse().ok()?) < FORGET).then(|| Make::read(make)).flatten()
            });
            match kept {
                Some(make) => drop(u.known.insert(key["boss/".len()..].to_string(), make)),
                None => storage::delete(&key),
            }
        }
        u.find_heads();
        LOOK_TESTS.iter().for_each(|t| server::publish("testbench:test", t));
        server::publish(peril::ASK, "");
        server::publish(peril::RED_ASK, "");
        Ok(u)
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic == peril::TOPIC {
            self.peril.hear(&payload);
        }
        if topic == peril::RED {
            self.peril.hear_red(&payload);
        }
        if topic == "testbench:tests?" {
            LOOK_TESTS.iter().for_each(|t| server::publish("testbench:test", t));
        }
        Outcome::Allow
    }

    fn disable(&mut self) {
        self.pack.release();
        for (id, b) in &mut self.live {
            if let Some(w) = &mut b.weaver {
                w.release(*id);
            }
        }
        for ((player, boss), _) in self.bars.drain() {
            server::remove_boss_bar(player, &format!("boss{boss}"));
        }
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        crate::advancements::beaten(&player, |k| kills(&player, k));
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.bars.retain(|(p, _), _| *p != player.id);
        Outcome::Allow
    }

    /// `crown` brings a mini-boss (see `call_for`); the answer is its UUID.
    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        if question != "crown" {
            return Reply::Pass;
        }
        self.call_for(&details).map_or_else(Reply::Refuse, Reply::Answer)
    }

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        if entity.kind == weaver::kind() {
            self.later(entity.id, Swap::Crown);
            return Outcome::Allow;
        }
        let like = matches!(entity.kind.as_str(), "minecraft:spider" | "minecraft:creeper" | "minecraft:zombie" | "minecraft:skeleton");
        if like && self.swaps(&entity) {
            return Outcome::Allow;
        }
        let wearer = looks::wearer(&entity.kind);
        let kind = bosses::kind_for(&entity.kind, &mut self.rng);
        if wearer.is_none() && kind.is_none() {
            return Outcome::Allow;
        }
        let reason = server::spawn_reason(entity.id).unwrap_or_default();
        if reason == "conversion" {
            self.converted(&entity);
            return Outcome::Allow;
        }
        if let Some(kind) = kind {
            if counts(&reason, self.config.bosses.from_spawners) && self.boss_here(&entity.location) && !is_baby(entity.id) {
                let tier = self.tier_at(&entity.location);
                let make = Make::new(kind, tier, &mut self.rng);
                self.crown(&entity, make);
                return Outcome::Allow;
            }
        }
        self.dress(&entity);
        Outcome::Allow
    }

    fn on_damage(&mut self, player: Player, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let Some(boss) = attacker.and_then(|a| self.live.get(&a).map(|b| (a, b))) else {
            if let Some(by) = attacker.filter(|_| cause == "minecraft:mob_attack").and_then(server::get_entity) {
                self.pack.bit(&by, &player);
            }
            return DamageOutcome::Allow;
        };
        let (id, b) = boss;
        if b.weaver.as_ref().is_some_and(|w| w.mock) {
            return DamageOutcome::Cancel;
        }
        // Its bites and blows, not its spells and arrows.
        if cause != "minecraft:mob_attack" && cause != "minecraft:mob_attack_no_aggro" {
            return DamageOutcome::Allow;
        }
        let m = &b.make;
        let longer = m.tier as u32;
        if m.does(Skill::Bleed) {
            player.add_effect("minecraft:wither", 2 + longer, 0);
            particles("minecraft:damage_indicator", &at_height(&player.location, 1.0), 4, 0.3, 0.1);
        }
        if m.does(Skill::PoisonHit) || m.has(Trait::Venomous) {
            player.add_effect("minecraft:poison", 3 + longer, 0);
        }
        if m.has(Trait::Frosty) {
            player.add_effect("minecraft:slowness", 2 + longer, 1);
        }
        if m.has(Trait::Vampiric) {
            let healed = (b.health + amount.min(12.0) * 0.6).min(b.max_health);
            server::set_health(id, healed);
            particles("minecraft:heart", &at_height(&b.at, 2.2), 2, 0.3, 0.0);
        }
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let cause = cause.strip_prefix("minecraft:").unwrap_or(&cause);
        let now = server::current_tick();
        let Some(b) = self.live.get_mut(&entity.id) else {
            if matches!(cause, "generic_kill" | "out_of_world" | "outside_border") {
                return DamageOutcome::Allow;
            }
            let what = self.pack.hurt(&entity, amount, cause, now);
            self.hurry();
            return what.unwrap_or(DamageOutcome::Allow);
        };
        if matches!(cause, "generic_kill" | "out_of_world" | "outside_border") {
            return DamageOutcome::Allow;
        }
        b.at = entity.location;
        if let Some(what) = b.weaver.as_mut().and_then(|w| w.hurt(entity.id, cause, now)) {
            return what;
        }
        if b.make.does(Skill::ArrowProof) && matches!(cause, "arrow" | "trident" | "thrown" | "fireworks") {
            server::play_sound("minecraft:item.shield.block", entity.location, 1.0, 0.8, None);
            return DamageOutcome::Cancel;
        }
        // `amount` is before armour, so it is never too late for this.
        if b.make.has(Trait::Undying) && !b.make.risen && amount >= entity.health {
            b.make.risen = true;
            server::set_health(entity.id, entity.max_health * 0.4);
            server::play_sound("minecraft:item.totem.use", entity.location, 0.8, 0.7, None);
            particles("minecraft:totem_of_undying", &at_height(&entity.location, 1.0), 40, 0.5, 0.4);
            let (uuid, make) = (b.uuid.clone(), b.make.clone());
            self.remember(&uuid, make);
            return DamageOutcome::Cancel;
        }
        if b.make.has(Trait::Thorny) && cause == "player_attack" {
            if let Some(a) = attacker {
                server::damage(a, (amount * 0.25).min(4.0), None);
            }
        }
        DamageOutcome::Allow
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        self.pack.died(entity.id);
        let Some(b) = self.live.remove(&entity.id) else { return Outcome::Allow };
        self.forget(&b.uuid);
        self.hide_bars(entity.id);
        let at = at_height(&entity.location, 0.5);
        for skill in b.make.kind().skills {
            if let Skill::Burst(kind, n) = skill {
                for _ in 0..*n {
                    let near = at.offset(self.rng.unit() - 0.5, 0.0, self.rng.unit() - 0.5);
                    let _ = server::spawn_entity(kind, near, None);
                }
            }
        }
        let Some(player) = killer.and_then(server::get_player) else { return Outcome::Allow };
        for item in b.make.loot(self.config.bosses.loot, &mut self.rng) {
            if let Err(e) = server::drop_item(&item, at) {
                log(LogLevel::Warn, &format!("{} cannot drop: {e}", item.id));
            }
        }
        let xp = (b.make.experience() as f64 * self.config.bosses.loot).round() as u32;
        if xp > 0 {
            let _ = server::spawn_entity("minecraft:experience_orb", at, Some(&format!("{{Value:{}s}}", xp.min(2000))));
        }
        server::play_sound("minecraft:ui.toast.challenge_complete", at, 0.7, 1.0, None);
        let key = format!("kills/{}/{}", player.uuid, b.make.kind().id);
        let _ = storage::set(&key, storage::get_as::<u32>(&key).unwrap_or(0) + 1);
        crate::advancements::beaten(&player, |k| kills(&player, k));
        if b.make.tier >= 3 {
            feats::give(&player, "uniquemobs:nightmare");
        }
        if b.make.tier >= self.config.bosses.announce_from_tier {
            server::broadcast(&format!("{}{}{} defeated {}", color::GOLD, player.name, color::GRAY, b.name));
        }
        Outcome::Allow
    }

    fn on_target(&mut self, mob: Entity, target: Entity) -> Outcome {
        if !self.live.contains_key(&mob.id) {
            // Nobody is told of what another plugin spawns: here is one that has no crown yet.
            if mob.kind == weaver::kind() {
                self.later(mob.id, Swap::Crown);
                return Outcome::Allow;
            }
            let tricks = self.config.creatures.tricks * if mob.location.dimension == Dimension::Overworld { self.peril.of(&target.uuid) } else { peril::USUAL };
            self.pack.found(&mob, &target, tricks, server::current_tick());
            self.hurry();
        }
        Outcome::Allow
    }

    fn on_projectile_hit(&mut self, projectile: Entity, _shooter: Option<i32>, hit: ProjectileHit) -> Outcome {
        if self.pack.balls.contains_key(&projectile.id) {
            self.pack.splat(projectile.id, &projectile.location, &hit);
        }
        Outcome::Allow
    }

    fn on_explode(&mut self, at: Location, _power: f32, source: Option<Entity>) -> ExplodeOutcome {
        if let Some(e) = source.as_ref().filter(|e| creatures::of(&e.kind).is_some()) {
            self.pack.blast(at, e, &server::online_players(), &mut self.rng, server::current_tick());
            self.hurry();
            return if self.config.bosses.break_blocks { ExplodeOutcome::Allow } else { ExplodeOutcome::KeepBlocks };
        }
        match source {
            Some(e) if self.live.contains_key(&e.id) && !self.config.bosses.break_blocks => ExplodeOutcome::KeepBlocks,
            _ => ExplodeOutcome::Allow,
        }
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        let now = server::current_tick();
        if !self.swaps.is_empty() {
            self.swap();
        }
        if Some(task) == self.quick {
            self.quick_step(now);
            return Outcome::Allow;
        }
        if task != self.beat {
            return Outcome::Allow;
        }
        self.fetch_heads();
        let players = Players::with([]);
        if !self.pack.idle() {
            self.pack.beat(&players, now, &mut self.rng);
            self.hurry();
        }
        let search = now >= self.searched + SEARCH && self.known.len() > self.live.len();
        if !search && self.live.is_empty() && self.soon.is_empty() && self.bars.is_empty() {
            return Outcome::Allow;
        }
        let players = players.all();
        if search {
            self.searched = now;
            self.search(players);
        }
        for (_, what) in self.soon.extract_if(.., |(at, _)| *at <= now).collect::<Vec<_>>() {
            self.happen(what, players);
        }
        let ids: Vec<i32> = self.live.keys().copied().collect();
        for id in ids {
            match server::get_entity(id).filter(|e| e.health > 0.0) {
                Some(e) => self.act(id, &e, players, now),
                None => {
                    self.live.remove(&id);
                    self.hide_bars(id);
                }
            }
        }
        self.show_bars(players);
        Outcome::Allow
    }

    fn on_http_response(&mut self, request: u32, response: Result<HttpResponse, String>) -> Outcome {
        let Some(name) = self.fetching.remove(&request) else { return Outcome::Allow };
        let done = response.and_then(|r| {
            if !r.ok() {
                return Err(format!("the server answered {}", r.status));
            }
            // Only what will work as a head is kept.
            crate::art::Picture::decode(&r.body).and_then(|p| crate::art::face_of_skin(&p))?;
            std::fs::write(format!("{FACES}/{name}.png"), &r.body).map_err(|e| e.to_string())
        });
        match done {
            Ok(()) => log(LogLevel::Info, &format!("the custom head {name} is here; mobs wear it once the server is restarted")),
            Err(e) => log(LogLevel::Warn, &format!("the custom head {name} could not be fetched: {e}")),
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Outcome {
        if command == "bestiary" {
            match sender.player() {
                Some(p) => self.bestiary(p),
                None => server::reply("Only players can open the Bestiary."),
            }
            return Outcome::Allow;
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args[..] {
            ["boss", kind] => self.command_boss(&sender, kind, None, false),
            ["boss", kind, tier] => self.command_boss(&sender, kind, Some(tier), false),
            ["boss", kind, tier, "show"] => self.command_boss(&sender, kind, Some(tier), true),
            ["creature", kind] => self.command_creature(&sender, kind, false),
            ["creature", kind, "hide"] => self.command_creature(&sender, kind, true),
            ["creatures"] => {
                for line in self.pack.list() {
                    server::reply(&line);
                }
                server::reply(&format!("Tracking {} active creature(s).", self.pack.list().len()));
            }
            ["folk"] => self.command_folk(&sender, "zombie"),
            ["folk", mob] => self.command_folk(&sender, mob),
            ["list"] => {
                if self.live.is_empty() {
                    server::reply("No active mini-bosses found.");
                }
                for b in self.live.values() {
                    let l = &b.at;
                    server::reply(&format!("{}§7: {:.0}/{:.0} HP at {:.0}, {:.0}, {:.0} ({})", b.name, b.health, b.max_health, l.x, l.y, l.z, b.make.traits_line()));
                    if let Some(w) = &b.weaver {
                        server::reply(&format!("§7Current action: {}", w.doing().to_lowercase()));
                    }
                }
            }
            ["clear"] => {
                // Those whose chunk just came back too.
                self.search(&server::online_players());
                let gone: Vec<(i32, Live)> = self.live.drain().collect();
                for (id, b) in &gone {
                    server::remove_entity(*id);
                    self.hide_bars(*id);
                    self.forget(&b.uuid);
                }
                server::reply(&format!("Removed {} mini-boss(es).", gone.len()));
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.config = c;
                    self.find_heads();
                    server::reply("Reloaded config.toml.");
                }
                Err(e) => server::reply(&format!("§cReload failed: {e}")),
            },
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, command: String, args: Vec<String>) -> Option<Vec<String>> {
        if command == "bestiary" {
            return None;
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (all, last): (Vec<&str>, &str) = match args[..] {
            [last] => (vec!["boss", "creature", "folk", "list", "clear", "reload"], last),
            ["boss", last] => (KINDS.iter().map(|k| k.id).collect(), last),
            ["boss", _, last] => (vec!["1", "2", "3"], last),
            ["boss", _, _, last] => (vec!["show"], last),
            ["creature", last] => (CREATURES.iter().map(|c| c.id).filter(|c| *c != creatures::GIANT).collect(), last),
            ["creature", _, last] => (vec!["hide"], last),
            ["folk", last] => (vec!["zombie", "husk", "drowned", "skeleton", "stray", "bogged", "wither_skeleton", "zombie_villager", "zombified_piglin"], last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).map(str::to_string).collect())
    }
}

impl UniqueMobs {
    // ---------- looks ----------

    /// Give a mob a face and clothes where it wears nothing yet.
    fn dress(&mut self, e: &Entity) {
        let Some(w) = looks::wearer(&e.kind) else { return };
        let outfit = looks::dress(w, &self.config.looks, &self.custom, &mut self.rng);
        if outfit.iter().all(Option::is_none) {
            return;
        }
        let has = server::equipment(e.id);
        let slots = [EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet];
        for (slot, piece) in slots.into_iter().zip(outfit) {
            let Some(piece) = piece else { continue };
            if has.get(slot as usize).is_none_or(Option::is_some) {
                continue;
            }
            let item = ItemStack::new(&format!("{ID}:{piece}"), 1);
            if server::set_equipment(e.id, slot, Some(&item), Some(self.config.looks.drop_chance as f32)).is_err() {
                // A head that came after the server started is no item yet.
                if let Some(name) = piece.strip_prefix("head_") {
                    self.custom.zombies.retain(|n| n != name);
                    self.custom.skeletons.retain(|n| n != name);
                }
            }
        }
    }

    /// A mob turned into another: its face takes the new skin, a mini-boss stays one.
    fn converted(&mut self, e: &Entity) {
        let was = self.live.iter().find(|(_, b)| Some(&b.name) == e.name.as_ref() && b.at.dimension == e.location.dimension && b.at.distance(&e.location) < 8.0).map(|(id, _)| *id);
        if let Some(b) = was.and_then(|id| self.live.remove(&id)) {
            self.hide_bars(was.unwrap_or_default());
            self.forget(&b.uuid);
            self.crown_as(e, b.make, b.name);
            return;
        }
        let Some(looks::Face::Zombie(skin)) = looks::wearer(&e.kind).and_then(|w| w.face) else { return };
        let Some(Some(head)) = server::equipment(e.id).into_iter().nth(EquipmentSlot::Head as usize) else { return };
        if let Some(face) = looks::reskinned(&head.id, skin) {
            let _ = server::set_equipment(e.id, EquipmentSlot::Head, Some(&ItemStack::new(&face, 1)), None);
        }
    }

    /// The custom heads there are, and which of the config still have to be fetched.
    fn find_heads(&mut self) {
        self.custom = Custom { zombies: looks::custom_names(FACES), skeletons: looks::custom_names(SKELETON_FACES) };
        self.to_fetch.clear();
        for entry in &self.config.looks.heads {
            match config::head(entry) {
                Ok((name, _)) if self.custom.zombies.contains(&name) || self.custom.skeletons.contains(&name) => {}
                Ok((name, code)) => self.to_fetch.push((name, format!("http://textures.minecraft.net/texture/{code}"))),
                Err(e) => log(LogLevel::Warn, &format!("a custom head in config.toml is left out: {e}")),
            }
        }
        if let Some((_, url)) = self.to_fetch.first() {
            if !http::allowed(url) {
                log(LogLevel::Warn, "custom heads cannot be fetched: flint.toml needs uniquemobs = [\"textures.minecraft.net\"] under [plugins.network]");
                self.to_fetch.clear();
            }
        }
    }

    fn fetch_heads(&mut self) {
        while self.fetching.len() < 4 {
            let Some((name, url)) = self.to_fetch.pop() else { return };
            match HttpRequest::get(&url).send() {
                Ok(id) => drop(self.fetching.insert(id, name)),
                Err(e) => log(LogLevel::Warn, &format!("the custom head {name} could not be fetched: {e}")),
            }
        }
    }

    // ---------- creatures ----------

    /// Has another creature take the place of a mob that spawns here, or not.
    fn swaps(&mut self, e: &Entity) -> bool {
        let c = &self.config.creatures;
        let spider = e.kind == "minecraft:spider";
        let share = match e.kind.as_str() {
            "minecraft:spider" => c.spiders,
            "minecraft:creeper" => c.creepers,
            _ => c.undead,
        };
        let (giants, at) = (c.giant_spider, e.location);
        let giant = spider && self.comes(giants, 2, &at);
        if !giant && !self.comes(share, 1, &at) {
            return false;
        }
        // Asked for only now, as most mobs never get here.
        if !counts(&server::spawn_reason(e.id).unwrap_or_default(), false) {
            return false;
        }
        let what = if giant && self.giant_here(&e.location) {
            Swap::Giant
        } else {
            let place = creatures::place(&server::biome(e.location.block()), e.location.y);
            match creatures::instead_of(&e.kind, place, &self.config.creatures.off, &mut self.rng) {
                Some(i) => Swap::Creature(i),
                None => return false,
            }
        };
        self.later(e.id, what);
        true
    }

    /// How dangerous the land is to be at a place.
    fn peril_at(&self, at: &Location) -> f64 {
        if self.peril.is_usual() || at.dimension != Dimension::Overworld {
            return peril::USUAL;
        }
        let players = server::online_players();
        self.peril.at(players.iter().filter(|p| p.location.dimension == at.dimension).map(|p| (p.uuid.as_str(), p.location.distance(at))))
    }

    /// Whether something with this chance comes at a place: less likely where it is to be calm, more
    /// where it is to be hard. With a `power` of 2 that counts twice.
    fn comes(&mut self, chance: f64, power: i32, at: &Location) -> bool {
        let of = |peril: f64| scaled(chance, peril.powi(power));
        let most = of(self.peril.most());
        // The players are looked up only for the few that could.
        self.rng.chance(most) && (self.peril.is_usual() || self.rng.chance(of(self.peril_at(at)) / most))
    }

    /// The tier of a mini-boss there.
    fn tier_at(&mut self, at: &Location) -> u8 {
        let p = self.peril_at(at);
        let [a, b, c] = self.config.bosses.tiers;
        let by = |n: u32, k: f64| (n as f64 * 100.0 * k) as u32;
        bosses::pick_tier(if p == peril::USUAL || a == 0 { [a, b, c] } else { [by(a, 1.0), by(b, p), by(c, p * p)] }, &mut self.rng)
    }

    fn later(&mut self, id: i32, what: Swap) {
        if self.swaps.is_empty() {
            server::schedule(1, 0);
        }
        self.swaps.push((id, what));
    }

    fn giant_here(&self, at: &Location) -> bool {
        let spawn = server::spawn_location();
        let c = &self.config.bosses;
        let far = (at.x - spawn.x).hypot(at.z - spawn.z);
        let near = at.dimension == spawn.dimension && far < c.safe_radius.max(64.0);
        let spacing = self.config.creatures.giant_spacing;
        let another = self.live.values().any(|b| b.weaver.is_some() && b.at.dimension == at.dimension && b.at.distance(at) < spacing);
        !near && !another && server::game_time() >= c.grace_days * 24_000 && weaver::fits(at)
    }

    /// The creatures step in for those that made it into the world.
    fn swap(&mut self) {
        let now = server::current_tick();
        for (id, what) in std::mem::take(&mut self.swaps) {
            let Some(e) = server::get_entity(id).filter(|e| e.health > 0.0) else { continue };
            if let Swap::Crown = what {
                if self.live.contains_key(&id) || self.known.contains_key(&e.uuid) {
                    continue;
                }
                let Some(kind) = bosses::kind_named(creatures::GIANT) else { continue };
                // The Test Bench has one that hurts nobody.
                let show = server::entity_data(id).is_some_and(|d| d.contains("uniquemobs_show"));
                let tier = if show { 1 } else { bosses::pick_tier(self.config.bosses.tiers, &mut self.rng) };
                let make = Make::new(kind, tier, &mut self.rng);
                self.crown(&e, make);
                if let Some(w) = self.live.get_mut(&id).and_then(|b| b.weaver.as_mut()) {
                    w.mock = show;
                }
                continue;
            }
            // A spider with a skeleton on its back stays what it is.
            if !server::passengers(id).is_empty() || server::vehicle(id).is_some() || is_baby(id) {
                continue;
            }
            server::remove_entity(id);
            match what {
                Swap::Giant => {
                    let Some(kind) = bosses::kind_named(creatures::GIANT) else { continue };
                    let tier = self.tier_at(&e.location);
                    self.call(kind, tier, e.location);
                }
                Swap::Crown => {}
                Swap::Creature(i) => {
                    // They come in groups: not all on one spot of the ceiling.
                    let mut at = e.location;
                    let aside = at.offset(self.rng.unit() * 6.0 - 3.0, 0.0, self.rng.unit() * 6.0 - 3.0);
                    let hides = self.rng.chance(self.config.creatures.ambush);
                    if let (true, Some(foot)) = (hides, footing(&aside)) {
                        at = foot;
                    }
                    if let Ok(new) = server::spawn_entity(&CREATURES[i].kind(), at, None) {
                        if self.peril.is_red() {
                            server::publish(peril::RED_CAME, &new.to_string());
                        }
                        if hides {
                            self.pack.hide(new, i, &at, now);
                        }
                    }
                }
            }
        }
    }

    /// Looks more often while somebody is in motion.
    fn hurry(&mut self) {
        let busy = self.pack.busy() || self.live.values().any(|b| b.weaver.is_some());
        match self.quick {
            None if busy => self.quick = Some(server::schedule(wild::PACE, wild::PACE)),
            Some(task) if !busy => {
                server::cancel_task(task);
                self.quick = None;
            }
            _ => {}
        }
    }

    fn quick_step(&mut self, now: u64) {
        let players = Players::with(self.pack.targets(now).chain(self.live.values().filter_map(|b| b.weaver.as_ref()?.target())));
        if self.pack.busy() {
            self.pack.step(&players, now, &mut self.rng);
        }
        let strength = self.config.bosses.strength;
        let mut young = Vec::new();
        for (id, b) in self.live.iter_mut().filter(|(_, b)| b.weaver.is_some()) {
            let Some(w) = &mut b.weaver else { continue };
            // Nobody to fight: once in a while is enough.
            if w.walks() && !w.awake(&b.at, &players, now) {
                continue;
            }
            let Some(e) = server::get_entity(*id).filter(|e| e.health > 0.0) else { continue };
            b.at = e.location;
            if let Some(Ask::Young(places)) = w.step(*id, &e, &players, b.make.power(strength) as f32, b.make.tier, &mut self.pack.balls, &mut self.rng, now) {
                let target = server::attack_target(*id);
                young.extend(places.into_iter().map(|p| (p, target)));
            }
        }
        for (at, target) in young {
            if let Ok(id) = server::spawn_entity(&weaver::young(), at, None) {
                particles("minecraft:item_cobweb", &at, 10, 0.3, 0.05);
                let _ = server::set_attack_target(id, target);
            }
        }
        self.hurry();
    }

    // ---------- mini-bosses coming and going ----------

    /// Whether a monster entering the world here is to be a mini-boss.
    fn boss_here(&mut self, at: &Location) -> bool {
        let spawn = server::spawn_location();
        let far = (at.x - spawn.x).hypot(at.z - spawn.z);
        let c = &self.config.bosses;
        let odds = odds(c, far);
        if !self.comes(odds, 1, at) {
            return false;
        }
        let c = &self.config.bosses;
        if at.dimension == spawn.dimension && far < c.safe_radius || server::game_time() < c.grace_days * 24_000 {
            return false;
        }
        let here = self.live.values().filter(|b| b.at.dimension == at.dimension);
        here.clone().count() < c.max_alive && here.clone().all(|b| b.at.distance(at) >= c.spacing)
    }

    /// Make a mob a mini-boss.
    fn crown(&mut self, e: &Entity, make: Make) {
        let name = make.display_name(&mut self.rng);
        self.crown_as(e, make, name);
    }

    fn crown_as(&mut self, e: &Entity, make: Make, name: String) {
        if let Err(problem) = server::merge_entity_data(e.id, &make.data(&name, self.config.bosses.strength)) {
            log(LogLevel::Warn, &format!("no mini-boss: {problem}"));
            return;
        }
        let gear = make.gear().map(|g| g.map(Some)).unwrap_or_default();
        let [head, chest, legs, feet] = gear;
        // What it leaves, not what it holds: the giant spider has no hands.
        let weapon = make.weapon().filter(|_| !make.does(Skill::Weaver));
        let wears = [(EquipmentSlot::Head, head), (EquipmentSlot::Chest, chest), (EquipmentSlot::Legs, legs), (EquipmentSlot::Feet, feet), (EquipmentSlot::MainHand, weapon)];
        for (slot, item) in wears {
            if let Some(item) = item {
                // What it leaves is up to its loot.
                if let Err(problem) = server::set_equipment(e.id, slot, Some(&item), Some(0.0)) {
                    log(LogLevel::Warn, &format!("a mini-boss goes without {}: {problem}", item.id));
                }
            }
        }
        if make.does(Skill::ArrowProof) {
            let _ = server::set_equipment(e.id, EquipmentSlot::OffHand, Some(&ItemStack::new("minecraft:shield", 1)), Some(0.0));
        }
        self.remember(&e.uuid, make.clone());
        self.follow(e, make, name);
    }

    /// Start looking after a mini-boss.
    fn follow(&mut self, e: &Entity, make: Make, name: String) {
        let now = server::current_tick();
        let health = server::get_entity(e.id).map_or((e.health, e.max_health), |e| (e.health, e.max_health));
        let b = Live {
            uuid: e.uuid.clone(),
            name,
            at: e.location,
            health: health.0,
            max_health: health.1,
            skills: vec![now + 30; make.kind().skills.len()],
            traits: vec![now + 80; make.traits.len()],
            helpers: Vec::new(),
            called: 0,
            angry: false,
            weaver: make.does(Skill::Weaver).then(|| Weaver::new(e.location, health.0 / health.1.max(1.0), now, false)),
            make,
        };
        self.live.insert(e.id, b);
        self.hurry();
    }

    fn remember(&mut self, uuid: &str, make: Make) {
        if let Err(e) = storage::set(&format!("boss/{uuid}"), format!("{} {}", server::game_time(), make.save())) {
            log(LogLevel::Warn, &format!("a mini-boss cannot be saved: {e}"));
        }
        self.known.insert(uuid.to_string(), make);
    }

    fn forget(&mut self, uuid: &str) {
        self.known.remove(uuid);
        storage::delete(&format!("boss/{uuid}"));
    }

    /// Find mini-bosses that came back with their chunk.
    fn search(&mut self, players: &[Player]) {
        let here: HashSet<&Dimension> = players.iter().map(|p| &p.location.dimension).collect();
        let back: Vec<Entity> = if self.known.len() <= ONE_BY_ONE {
            self.known.keys().filter_map(|u| server::entity_by_uuid(u)).filter(|e| here.contains(&e.location.dimension)).collect()
        } else {
            here.into_iter().flat_map(|d| server::entities(*d)).collect()
        };
        for e in back {
            if self.live.contains_key(&e.id) {
                continue;
            }
            if let Some(make) = self.known.get(&e.uuid).cloned() {
                let name = e.name.clone().unwrap_or_else(|| make.kind().title.to_string());
                // Those of older versions showed their name through walls.
                let _ = server::merge_entity_data(e.id, if make.does(Skill::Weaver) { "{CustomNameVisible:0b,NoAI:0b}" } else { "{CustomNameVisible:0b}" });
                self.follow(&e, make, name);
            }
        }
    }

    // ---------- the fight ----------

    /// One beat of a mini-boss's life.
    fn act(&mut self, id: i32, e: &Entity, players: &[Player], now: u64) {
        let Some(mut b) = self.live.remove(&id) else { return };
        (b.at, b.health, b.max_health) = (e.location, e.health, e.max_health);
        let middle = at_height(&b.at, b.make.kind().scale);
        if players.iter().any(|p| p.location.dimension == b.at.dimension && p.location.distance(&b.at) < 48.0) {
            particles(b.make.kind().particle, &middle, 2 + b.make.tier as u32, 0.45, 0.01);
        }
        let mock = b.weaver.as_ref().is_some_and(|w| w.mock);
        let target = players
            .iter()
            .filter(|p| !mock && fights(p) && p.location.dimension == b.at.dimension && (p.location.y - b.at.y).abs() < 10.0)
            .map(|p| (p, p.location.distance(&b.at)))
            .filter(|(_, d)| *d < 24.0)
            .min_by(|x, y| x.1.total_cmp(&y.1));
        for i in 0..b.make.traits.len() {
            if now >= b.traits[i] {
                if let Some(wait) = self.use_trait(b.make.traits[i], id, &b, target, now) {
                    b.traits[i] = now + wait;
                }
            }
        }
        if let Some((player, d)) = target {
            if b.make.does(Skill::Bleed) && !b.angry && b.health < b.max_health * 0.4 {
                b.angry = true;
                server::add_effect(id, &Effect::new("minecraft:speed", 600, 1));
                server::play_sound("minecraft:entity.ravager.roar", b.at, 1.0, 1.2, None);
                particles("minecraft:angry_villager", &at_height(&b.at, 2.0), 6, 0.5, 0.0);
            }
            for (i, skill) in b.make.kind().skills.iter().enumerate() {
                if now >= b.skills[i] {
                    if let Some(wait) = self.use_skill(*skill, id, &mut b, player, d, players, now) {
                        // Never quite in time, and quicker for higher tiers.
                        b.skills[i] = now + wait * 10 / (9 + b.make.tier as u64) + self.rng.below(40) as u64;
                    }
                }
            }
        }
        self.live.insert(id, b);
    }

    /// Use a trait whose time has come. Gives the ticks until the next time, or none when it
    /// was not the moment.
    fn use_trait(&mut self, t: Trait, id: i32, b: &Live, target: Option<(&Player, f64)>, now: u64) -> Option<u64> {
        match t {
            Trait::Regenerating if b.health < b.max_health => {
                server::set_health(id, (b.health + b.max_health * 0.015).min(b.max_health));
                Some(20)
            }
            Trait::Blinking => {
                let (p, _) = target.filter(|(_, d)| (5.0..20.0).contains(d))?;
                // Behind the player's back.
                let yaw = (p.location.yaw as f64).to_radians();
                let to = footing(&p.location.offset(yaw.sin() * 2.0, 0.0, -yaw.cos() * 2.0))?;
                particles("minecraft:portal", &at_height(&b.at, 1.0), 30, 0.5, 0.5);
                server::play_sound("minecraft:entity.enderman.teleport", b.at, 1.0, 1.0, None);
                server::teleport(id, Location { yaw: p.location.yaw, pitch: 0.0, ..to });
                particles("minecraft:portal", &at_height(&to, 1.0), 30, 0.5, 0.5);
                Some(160)
            }
            Trait::Stormcaller => {
                let (p, _) = target?;
                server::play_sound("minecraft:item.trident.thunder", b.at, 0.5, 1.6, None);
                particles("minecraft:electric_spark", &at_height(&p.location, 0.2), 40, 0.8, 0.1);
                self.soon.push((now + 30, Soon::Lightning(id, p.location)));
                Some(200)
            }
            _ => None,
        }
    }

    /// Use a skill on the nearest player, `d` blocks away. Gives the ticks until the next
    /// time, or none when it was not the moment.
    #[allow(clippy::too_many_arguments)]
    fn use_skill(&mut self, skill: Skill, id: i32, b: &mut Live, p: &Player, d: f64, players: &[Player], now: u64) -> Option<u64> {
        let owner = uuid_snbt(&b.uuid)?;
        let power = b.make.power(self.config.bosses.strength);
        let eyes = at_height(&b.at, 1.5 * b.make.kind().scale);
        match skill {
            Skill::PoisonCloud if d < 14.0 => {
                let data = format!(
                    "{{Radius:2.2f,Duration:120,WaitTime:25,RadiusPerTick:-0.008f,Owner:{owner},potion_contents:{{custom_color:7707956,custom_effects:[{{id:\"minecraft:poison\",amplifier:0b,duration:70}}]}}}}"
                );
                server::spawn_entity("minecraft:area_effect_cloud", p.location, Some(&data)).ok()?;
                server::play_sound("minecraft:entity.witch.throw", b.at, 1.0, 0.7, None);
                Some(140)
            }
            Skill::Raise(kind) if d < 20.0 => {
                b.helpers.retain(|h| server::get_entity(*h).is_some_and(|e| e.health > 0.0));
                let most = CALLS * b.make.tier as usize;
                if b.helpers.len() >= HELPERS || b.called >= most {
                    return None;
                }
                for _ in 0..1 + b.make.tier.min(2) {
                    if b.helpers.len() >= HELPERS || b.called >= most {
                        break;
                    }
                    let turn = self.rng.unit() * std::f64::consts::TAU;
                    let Some(at) = footing(&b.at.offset(turn.cos() * 2.5, 0.0, turn.sin() * 2.5)) else { continue };
                    let Ok(helper) = server::spawn_entity(kind, at, None) else { continue };
                    if let Some(e) = server::get_entity(helper) {
                        self.dress(&e);
                    }
                    particles("minecraft:poof", &at, 12, 0.4, 0.05);
                    b.helpers.push(helper);
                    b.called += 1;
                }
                server::play_sound("minecraft:entity.evoker.prepare_summon", b.at, 0.8, 0.8, None);
                Some(300)
            }
            Skill::Blind if d < 9.0 => {
                for q in players.iter().filter(|q| fights(q) && q.location.dimension == b.at.dimension && q.location.distance(&b.at) < 9.0) {
                    q.add_effect("minecraft:blindness", 3 + b.make.tier as u32 / 2, 0);
                }
                particles("minecraft:white_ash", &eyes, 80, 2.5, 0.1);
                server::play_sound("minecraft:block.sand.break", b.at, 1.0, 0.6, None);
                Some(240)
            }
            Skill::Pull if (5.0..18.0).contains(&d) => {
                let pull = 0.28 * d.min(9.0) / d;
                let v = Vec3::new((b.at.x - p.location.x) * pull, 0.35, (b.at.z - p.location.z) * pull);
                server::set_velocity(p.id, v);
                particles("minecraft:splash", &at_height(&p.location, 0.5), 30, 0.5, 0.2);
                server::play_sound("minecraft:item.trident.riptide_1", p.location, 0.8, 0.9, None);
                Some(160)
            }
            Skill::Volley if d > 3.0 => {
                let (dx, dy, dz) = (p.location.x - eyes.x, p.location.y + 1.2 - eyes.y, p.location.z - eyes.z);
                let flat = dx.hypot(dz).max(0.1);
                for i in -2..=2 {
                    let (sin, cos) = (i as f64 * 0.14).sin_cos();
                    let (x, z) = ((dx * cos - dz * sin) / flat, (dx * sin + dz * cos) / flat);
                    let data = format!(
                        "{{Motion:[{:.4}d,{:.4}d,{:.4}d],Owner:{owner},pickup:0b,damage:{:.2}d}}",
                        x * 1.6,
                        dy / flat * 1.6 + flat * 0.018,
                        z * 1.6,
                        1.5 * power
                    );
                    let _ = server::spawn_entity("minecraft:arrow", eyes.offset(x, 0.0, z), Some(&data));
                }
                server::play_sound("minecraft:entity.skeleton.shoot", b.at, 1.0, 0.7, None);
                Some(130)
            }
            Skill::FrostNova if d < 7.0 => {
                particles("minecraft:snowflake", &at_height(&b.at, 0.3), 80, 2.0, 0.05);
                server::play_sound("minecraft:block.powder_snow.step", b.at, 1.5, 0.5, None);
                self.soon.push((now + 25, Soon::Frost(id)));
                Some(180)
            }
            Skill::Fireball if d > 3.0 => {
                let to = [p.location.x - eyes.x, p.location.y + 1.0 - eyes.y, p.location.z - eyes.z];
                let len = to.iter().map(|v| v * v).sum::<f64>().sqrt().max(0.1);
                let [x, y, z] = to.map(|v| v / len);
                let data = format!("{{Motion:[{:.4}d,{:.4}d,{:.4}d],Owner:{owner},acceleration_power:0.08d}}", x * 0.4, y * 0.4, z * 0.4);
                server::spawn_entity("minecraft:small_fireball", eyes.offset(x, y, z), Some(&data)).ok()?;
                server::play_sound("minecraft:entity.blaze.shoot", b.at, 1.0, 0.8, None);
                Some(90)
            }
            _ => None,
        }
    }

    /// What was announced a moment ago. Nothing comes of it when the mini-boss died.
    fn happen(&mut self, what: Soon, players: &[Player]) {
        let (id, center, reach) = match what {
            Soon::Frost(id) => match self.live.get(&id) {
                Some(b) => (id, b.at, 5.0),
                None => return,
            },
            Soon::Lightning(id, at) => (id, at, 2.5),
        };
        let Some(b) = self.live.get(&id) else { return };
        let power = b.make.power(self.config.bosses.strength) as f32;
        let hit: Vec<&Player> = players.iter().filter(|p| fights(p) && p.location.dimension == center.dimension && p.location.distance(&center) < reach).collect();
        match what {
            Soon::Frost(_) => {
                particles("minecraft:snowflake", &at_height(&center, 0.8), 150, 2.5, 0.2);
                server::play_sound("minecraft:block.glass.break", center, 1.2, 0.6, None);
                for p in hit {
                    server::damage(p.id, 4.0 * power, Some(id));
                    p.add_effect("minecraft:slowness", 5, 2);
                }
            }
            Soon::Lightning(..) => {
                server::strike_lightning(center, true);
                for p in hit {
                    server::damage(p.id, 5.0 * power, Some(id));
                }
            }
        }
    }

    // ---------- boss bars ----------

    fn show_bars(&mut self, players: &[Player]) {
        let range = self.config.bosses.bar_range;
        let now = server::current_tick();
        let mut shown = HashMap::new();
        for p in players {
            let mut near: Vec<(f64, i32)> = self
                .live
                .iter()
                .filter(|(_, b)| b.at.dimension == p.location.dimension)
                .map(|(id, b)| (b.at.distance(&p.location), *id))
                .filter(|(d, _)| *d < range)
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Only those the player can see: a bar would give away what is behind a wall.
            let (live, sight) = (&self.live, &mut self.sight);
            for (_, id) in near.into_iter().filter(|(_, id)| sight.sees(p, *id, &live[id].at, now)).take(BARS) {
                let b = &live[&id];
                let full = (b.health / b.max_health.max(1.0)).clamp(0.0, 1.0);
                let before = self.bars.get(&(p.id, id));
                // The rest of a bar stays as it is for as long as its mini-boss lives.
                if before != Some(&full) {
                    let colour = [BarColor::Yellow, BarColor::Red, BarColor::Purple][b.make.tier as usize - 1];
                    let title = format!("{} §7{}", b.name, b.make.traits_line());
                    p.set_boss_bar(&format!("boss{id}"), &BossBar::new(&title, full).color(colour));
                }
                if before.is_none() {
                    server::play_sound("minecraft:entity.wither.ambient", b.at, 0.4, 0.7, Some(p.id));
                }
                shown.insert((p.id, id), full);
            }
        }
        for (player, id) in self.bars.keys().filter(|k| !shown.contains_key(k)) {
            server::remove_boss_bar(*player, &format!("boss{id}"));
        }
        self.bars = shown;
        self.tell_bars(now);
    }

    /// Who sees a bar, for plugins that want the same place.
    fn tell_bars(&mut self, now: u64) {
        if let Some(said) = self.told.news(now, self.bars.keys().map(|b| (b.0, Some(b.1)))) {
            server::publish(bars::TOPIC, &said);
        }
    }

    fn hide_bars(&mut self, boss: i32) {
        self.bars.retain(|(player, id), _| {
            if *id == boss {
                server::remove_boss_bar(*player, &format!("boss{id}"));
            }
            *id != boss
        });
        self.tell_bars(server::current_tick());
    }

    // ---------- commands ----------

    /// Puts a mini-boss into the world.
    fn call(&mut self, kind: usize, tier: u8, at: Location) -> Option<Entity> {
        let mob = KINDS[kind].mob();
        // Data of its own keeps the mob from coming with random gear.
        let e = server::spawn_entity(&mob, at, Some(if KINDS[kind].from.is_empty() { "{}" } else { "{IsBaby:0b}" })).ok().and_then(server::get_entity)?;
        let make = Make::new(kind, tier, &mut self.rng);
        self.crown(&e, make);
        Some(e)
    }

    /// Another plugin wants one: `<kind> <tier> <dimension> <x> <y> <z>`.
    fn call_for(&mut self, words: &str) -> Result<String, String> {
        let w: Vec<&str> = words.split_whitespace().collect();
        let [kind, tier, dimension, x, y, z] = w[..] else { return Err("kind, tier, dimension and three numbers".into()) };
        let kind = bosses::kind_named(kind).ok_or("no such mini-boss")?;
        let tier = tier.parse::<u8>().ok().filter(|t| (1..=3).contains(t)).ok_or("the tier is 1, 2 or 3")?;
        let d = Dimension::named(dimension).ok_or("no such dimension")?;
        let n = |t: &str| t.parse::<f64>().map_err(|e| e.to_string());
        self.call(kind, tier, d.at(n(x)?, n(y)?, n(z)?)).map(|e| e.uuid).ok_or_else(|| "it cannot be there".into())
    }

    fn command_boss(&mut self, sender: &CommandSender, kind: &str, tier: Option<&str>, show: bool) {
        let Some(p) = sender.player() else { return server::reply("Only players can spawn a mini-boss.") };
        let Some(kind) = bosses::kind_named(kind) else {
            return server::reply(&format!("§cUnknown mini-boss. Available: {}", KINDS.iter().map(|k| k.id).collect::<Vec<_>>().join(", ")));
        };
        let tier = match tier.map(str::parse) {
            None => bosses::pick_tier(self.config.bosses.tiers, &mut self.rng),
            Some(Ok(t @ 1..=3)) => t,
            _ => return server::reply("§cTier must be 1, 2, or 3."),
        };
        // For show it waits at the other end of the hall that Test Bench has built.
        let at = if show { crate::moves::facing(&p.location.offset(0.0, 0.0, 18.0), &p.location) } else { p.location };
        let Some(e) = self.call(kind, tier, at) else { return server::reply("§cFailed to spawn here.") };
        if let Some(b) = self.live.get_mut(&e.id) {
            if let Some(w) = &mut b.weaver {
                w.mock = show;
            }
            server::reply(&format!("Spawned {}§7 ({}, {}).", b.name, TIER_NAMES[tier as usize - 1], b.make.traits_line()));
        }
    }

    fn command_creature(&mut self, sender: &CommandSender, kind: &str, hide: bool) {
        let Some(p) = sender.player() else { return server::reply("Only players can spawn a creature.") };
        let Some(i) = creatures::named(kind).filter(|_| kind != creatures::GIANT) else {
            return server::reply("§cUnknown creature.");
        };
        // Not on top of who calls it.
        let look = (p.location.yaw as f64).to_radians();
        let ahead = p.location.offset(-look.sin() * 3.0, 0.0, look.cos() * 3.0);
        let at = footing(&ahead).unwrap_or(p.location);
        match server::spawn_entity(&CREATURES[i].kind(), at, None) {
            Ok(id) if hide => match self.pack.hide(id, i, &at, server::current_tick()) {
                true => server::reply("Spawned in ambush."),
                false => server::reply("§cNo suitable ambush spot found here."),
            },
            Ok(_) => server::reply("Spawned."),
            Err(e) => server::reply(&format!("§cFailed to spawn: {e}")),
        }
    }

    fn command_folk(&mut self, sender: &CommandSender, mob: &str) {
        let Some(p) = sender.player() else { return server::reply("Only players can spawn a mob.") };
        let kind = if mob.contains(':') { mob.to_string() } else { format!("minecraft:{mob}") };
        if looks::wearer(&kind).is_none() {
            return server::reply("§cThat mob type doesn't support custom outfits.");
        }
        match server::spawn_entity(&kind, p.location, None).map(server::get_entity) {
            Ok(Some(e)) => {
                self.dress(&e);
                server::reply("Spawned.");
            }
            _ => server::reply("§cFailed to spawn here."),
        }
    }

    fn bestiary(&self, p: &Player) {
        let beaten = |k: &str| kills(p, k);
        let all: u32 = KINDS.iter().map(|k| beaten(k.id)).sum();
        // No colour codes: Java's book screen draws a hard shadow behind any text after one.
        let mut book = Book::new("Bestiary", "Unique Mobs").page(&format!(
            "☠ Bestiary\n\nNamed mini-bosses roam the world with special gear and abilities.\n\nHigher star tiers mean tougher fights and better loot.\n\nTotal defeated: {all}"
        ));
        for k in KINDS {
            let from: Vec<String> = k.from.iter().map(|m| looks::title(m)).collect();
            let origin = if from.is_empty() { "Unique Boss".to_string() } else { from.join(", ") };
            book = book.page(&format!("☠ {}\n({origin})\n\n{}\n\nDefeated: {}", k.title, k.about, beaten(k.id)));
        }
        if let Err(e) = p.show_book(&book) {
            server::reply(&format!("§cFailed to open Bestiary: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chance_goes_up_and_down_and_leaves_some_as_they_were() {
        assert_eq!([0.25, 1.0, 2.0].map(|p| scaled(0.4, p)), [0.1, 0.4, 0.8]);
        assert_eq!((scaled(0.6, 2.0), scaled(1.0, 2.0), scaled(0.95, 2.0), scaled(0.0, 2.0)), (0.9, 1.0, 0.95, 0.0));
    }

    #[test]
    fn uuids_turn_into_snbt() {
        assert_eq!(uuid_snbt("00000001-0000-0002-ffff-ffff80000000").as_deref(), Some("[I;1,2,-1,-2147483648]"));
        assert_eq!(uuid_snbt("nobody"), None);
    }

    #[test]
    fn far_away_is_more_dangerous() {
        let c = config::Bosses::default();
        assert_eq!(odds(&c, 0.0), 0.015);
        assert_eq!(odds(&c, 4000.0), 0.03);
    }

    #[test]
    fn eggs_and_commands_make_no_mini_bosses() {
        assert!(counts("natural", false) && counts("spawner", true));
        assert!(!counts("spawner", false) && !counts("command", true) && !counts("spawn_item_use", true) && !counts("breeding", true));
    }

    #[test]
    fn mobs_stand_in_grass_but_not_in_stone() {
        assert!(open("minecraft:air") && open("minecraft:tall_grass[half=lower]"));
        assert!(!open("minecraft:stone") && !open("minecraft:water[level=0]"));
    }
}
