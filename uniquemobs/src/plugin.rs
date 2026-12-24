//! What happens on the server: dressing new mobs, picking mini-bosses, their fights, their
//! loot, the commands.

use crate::bosses::{self, KINDS, Make, Skill, TIER_NAMES, Trait};
use crate::config::{self, Config};
use crate::looks::{self, Custom, FACES, ID, SKELETON_FACES};
use crate::rng::Rng;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, color, log, storage};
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
    sight: Sight,
    searched: u64,
    /// Heads to fetch, and those on their way.
    to_fetch: Vec<(String, String)>,
    fetching: HashMap<u32, String>,
}

fn at_height(l: &Location, h: f64) -> Location {
    l.offset(0.0, h, 0.0)
}

fn fights(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

fn particles(id: &str, at: &Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, *at, count, Vec3::new(spread, spread, spread), speed, None);
}

/// A UUID as SNBT has it: `[I;1,2,3,4]`.
fn uuid_snbt(uuid: &str) -> Option<String> {
    let n = u128::from_str_radix(&uuid.replace('-', ""), 16).ok()?;
    Some(format!("[I;{},{},{},{}]", (n >> 96) as i32, (n >> 64) as i32, (n >> 32) as i32, n as i32))
}

/// Whether a mob fits into a block.
fn open(block: &str) -> bool {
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
        items.into_iter().fold(c, Content::item)
    }

    fn enable() -> Result<UniqueMobs, String> {
        worlds::storage(&["boss/"]);
        let config = Config::load()?;
        std::fs::create_dir_all(SKELETON_FACES).map_err(|e| format!("the folder faces cannot be made: {e}"))?;
        permission::declare(ADMIN, "Spawn mini-bosses and change the plugin's settings", 2)?;
        Command::new("uniquemobs")
            .description("Mini-bosses and unique mobs")
            .usage("/uniquemobs boss <kind> [tier] | folk [mob] | list | clear | reload")
            .alias("um")
            .op_level(2)
            .permission(ADMIN)
            .register()?;
        Command::new("bestiary").description("The mini-bosses and how many of each you beat").usage("/bestiary").register()?;
        server::schedule(BEAT, BEAT);
        let mut u = UniqueMobs {
            config,
            custom: Custom::default(),
            rng: Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick()),
            live: HashMap::new(),
            known: HashMap::new(),
            soon: Vec::new(),
            bars: HashMap::new(),
            sight: Sight::new(100),
            searched: 0,
            to_fetch: Vec::new(),
            fetching: HashMap::new(),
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
        Ok(u)
    }

    fn disable(&mut self) {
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
                let tier = bosses::pick_tier(self.config.bosses.tiers, &mut self.rng);
                let make = Make::new(kind, tier, &mut self.rng);
                self.crown(&entity, make);
                return Outcome::Allow;
            }
        }
        self.dress(&entity);
        Outcome::Allow
    }

    fn on_damage(&mut self, player: Player, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let Some(boss) = attacker.and_then(|a| self.live.get(&a).map(|b| (a, b))) else { return DamageOutcome::Allow };
        let (id, b) = boss;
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
        let Some(b) = self.live.get_mut(&entity.id) else { return DamageOutcome::Allow };
        let cause = cause.strip_prefix("minecraft:").unwrap_or(&cause);
        if matches!(cause, "generic_kill" | "out_of_world" | "outside_border") {
            return DamageOutcome::Allow;
        }
        b.at = entity.location;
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
            server::broadcast(&format!("{}{}{} has beaten {}", color::GOLD, player.name, color::GRAY, b.name));
        }
        Outcome::Allow
    }

    fn on_explode(&mut self, _at: Location, _power: f32, source: Option<Entity>) -> ExplodeOutcome {
        match source {
            Some(e) if self.live.contains_key(&e.id) && !self.config.bosses.break_blocks => ExplodeOutcome::KeepBlocks,
            _ => ExplodeOutcome::Allow,
        }
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let now = server::current_tick();
        self.fetch_heads();
        let search = now >= self.searched + SEARCH && self.known.len() > self.live.len();
        if !search && self.live.is_empty() && self.soon.is_empty() && self.bars.is_empty() {
            return Outcome::Allow;
        }
        let players = server::online_players();
        if search {
            self.searched = now;
            self.search(&players);
        }
        for (_, what) in self.soon.extract_if(.., |(at, _)| *at <= now).collect::<Vec<_>>() {
            self.happen(what, &players);
        }
        let ids: Vec<i32> = self.live.keys().copied().collect();
        for id in ids {
            match server::get_entity(id).filter(|e| e.health > 0.0) {
                Some(e) => self.act(id, &e, &players, now),
                None => {
                    self.live.remove(&id);
                    self.hide_bars(id);
                }
            }
        }
        self.show_bars(&players);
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
                None => server::reply("Only players can read the bestiary."),
            }
            return Outcome::Allow;
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args[..] {
            ["boss", kind] => self.command_boss(&sender, kind, None),
            ["boss", kind, tier] => self.command_boss(&sender, kind, Some(tier)),
            ["folk"] => self.command_folk(&sender, "zombie"),
            ["folk", mob] => self.command_folk(&sender, mob),
            ["list"] => {
                if self.live.is_empty() {
                    server::reply("There are no mini-bosses near anyone.");
                }
                for b in self.live.values() {
                    let l = &b.at;
                    server::reply(&format!("{}§7: {:.0} of {:.0} health at {:.0} {:.0} {:.0}, {}", b.name, b.health, b.max_health, l.x, l.y, l.z, b.make.traits_line()));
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
                server::reply(&format!("Removed {} mini-bosses.", gone.len()));
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.config = c;
                    self.find_heads();
                    server::reply("Read config.toml again.");
                }
                Err(e) => server::reply(&format!("§cNothing changed: {e}")),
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
            [last] => (vec!["boss", "folk", "list", "clear", "reload"], last),
            ["boss", last] => (KINDS.iter().map(|k| k.id).collect(), last),
            ["boss", _, last] => (vec!["1", "2", "3"], last),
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

    // ---------- mini-bosses coming and going ----------

    /// Whether a monster entering the world here is to be a mini-boss.
    fn boss_here(&mut self, at: &Location) -> bool {
        let spawn = server::spawn_location();
        let far = (at.x - spawn.x).hypot(at.z - spawn.z);
        let c = &self.config.bosses;
        if !self.rng.chance(odds(c, far)) {
            return false;
        }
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
        let wears = [(EquipmentSlot::Head, head), (EquipmentSlot::Chest, chest), (EquipmentSlot::Legs, legs), (EquipmentSlot::Feet, feet), (EquipmentSlot::MainHand, make.weapon())];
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
            make,
        };
        self.live.insert(e.id, b);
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
                let _ = server::merge_entity_data(e.id, "{CustomNameVisible:0b}");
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
        let target = players
            .iter()
            .filter(|p| fights(p) && p.location.dimension == b.at.dimension && (p.location.y - b.at.y).abs() < 10.0)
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
    }

    fn hide_bars(&mut self, boss: i32) {
        self.bars.retain(|(player, id), _| {
            if *id == boss {
                server::remove_boss_bar(*player, &format!("boss{id}"));
            }
            *id != boss
        });
    }

    // ---------- commands ----------

    /// Puts a mini-boss into the world.
    fn call(&mut self, kind: usize, tier: u8, at: Location) -> Option<Entity> {
        let mob = format!("minecraft:{}", KINDS[kind].from[0]);
        // Data of its own keeps the mob from coming with random gear.
        let e = server::spawn_entity(&mob, at, Some("{IsBaby:0b}")).ok().and_then(server::get_entity)?;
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

    fn command_boss(&mut self, sender: &CommandSender, kind: &str, tier: Option<&str>) {
        let Some(p) = sender.player() else { return server::reply("Only players can call a mini-boss.") };
        let Some(kind) = bosses::kind_named(kind) else {
            return server::reply(&format!("§cThere is no such mini-boss. There are: {}", KINDS.iter().map(|k| k.id).collect::<Vec<_>>().join(", ")));
        };
        let tier = match tier.map(str::parse) {
            None => bosses::pick_tier(self.config.bosses.tiers, &mut self.rng),
            Some(Ok(t @ 1..=3)) => t,
            _ => return server::reply("§cThe tier is 1, 2 or 3."),
        };
        let Some(e) = self.call(kind, tier, p.location) else { return server::reply("§cIt cannot be here.") };
        if let Some(b) = self.live.get(&e.id) {
            server::reply(&format!("{}§7 is here: {}, {}", b.name, TIER_NAMES[tier as usize - 1], b.make.traits_line()));
        }
    }

    fn command_folk(&mut self, sender: &CommandSender, mob: &str) {
        let Some(p) = sender.player() else { return server::reply("Only players can call a mob.") };
        let kind = if mob.contains(':') { mob.to_string() } else { format!("minecraft:{mob}") };
        if looks::wearer(&kind).is_none() {
            return server::reply("§cThat mob wears no clothes.");
        }
        match server::spawn_entity(&kind, p.location, None).map(server::get_entity) {
            Ok(Some(e)) => {
                self.dress(&e);
                server::reply("Here it is.");
            }
            _ => server::reply("§cIt cannot be here."),
        }
    }

    fn bestiary(&self, p: &Player) {
        let beaten = |k: &str| kills(p, k);
        let all: u32 = KINDS.iter().map(|k| beaten(k.id)).sum();
        // No colour codes: Java's book screen draws a hard shadow behind any text after one.
        let mut book = Book::new("Bestiary", "Unique Mobs").page(&format!(
            "☠ Bestiary\n\nSome monsters have a name, better gear and a few tricks.\n\nMore stars mean a harder fight and better loot.\n\nYou have beaten {all}."
        ));
        for k in KINDS {
            let from: Vec<String> = k.from.iter().map(|m| looks::title(m)).collect();
            book = book.page(&format!("☠ {}\n({})\n\n{}\n\nBeaten: {}", k.title, from.join(", "), k.about, beaten(k.id)));
        }
        if let Err(e) = p.show_book(&book) {
            server::reply(&format!("§cThe bestiary cannot be shown: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
