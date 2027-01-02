//! What happens on the server: elites, the altars, the bosses' fights, the gear's powers and
//! the commands.

use crate::bosses::{self, Attack, BOSSES, Element};
use crate::config::Config;
use crate::elites::{self, ELITES, Trick};
use crate::places::{self, BIOMES, BUILDINGS};
use crate::rng::Rng;
use crate::{files, gear};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use sight::Sight;
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

/// Ticks between two beats of the plugin.
const BEAT: u32 = 2;
/// Beats between two looks at the bosses, at the players' gear and places, and for bosses
/// that came back with their chunk.
const ACT: u64 = 5;
const LOOK: u64 = 20;
const SEARCH: u64 = 50;
const ADMIN: &str = "emberdeep.admin";
/// How far from its altar a boss goes, and how far around it players are in the fight.
const LEASH: f64 = 22.0;
const ARENA: f64 = 40.0;
/// Ticks without anyone to fight before a boss goes back to sleep.
const PATIENCE: u64 = 400;
const HELPERS: usize = 4;
/// The most one blow takes from a boss.
const HARDEST_BLOW: f32 = 45.0;
/// What a player did, for a story or a quest plugin that listens: `<uuid> <what> <how often>`.
const DID: &str = "saga:did";

/// A boss that is awake.
struct Live {
    uuid: String,
    boss: usize,
    altar: BlockPos,
    at: Location,
    health: f32,
    max_health: f32,
    /// When each attack may come again.
    next: Vec<u64>,
    /// When it last saw somebody to fight.
    seen: u64,
    angry: bool,
    /// Rolled up until, and open to blows until.
    shell: u64,
    open: u64,
    helpers: Vec<i32>,
    /// What its bar says: the title and how full it is.
    bar: (String, f32),
    /// Who hurt it.
    fighters: HashSet<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum By {
    Boss(i32),
    Player(i32),
}

/// Something announced that happens a moment later.
struct Burst {
    due: u64,
    at: Location,
    /// It hurts between these distances.
    from: f64,
    to: f64,
    damage: f32,
    element: Element,
    by: By,
}

/// A boss on its way: its altar shines until it is there.
struct Waking {
    due: u64,
    altar: BlockPos,
    boss: usize,
    sigil: bool,
}

pub struct Emberdeep {
    config: Config,
    rng: Rng,
    beat: u64,
    live: HashMap<i32, Live>,
    /// Bosses there are, by UUID, also those whose chunk is not loaded: which, and the altar.
    known: HashMap<String, (usize, BlockPos)>,
    waking: Vec<Waking>,
    bursts: Vec<Burst>,
    bars: HashSet<(i32, i32)>,
    /// What the other plugins were told of them.
    told: bars::Told,
    sight: Sight,
    /// Which set each player wears whole.
    sets: HashMap<i32, &'static str>,
    /// Whose armour has been looked at since it last changed.
    looked: HashSet<i32>,
    /// The biome each player was in last.
    biomes: HashMap<i32, String>,
    /// The building each player's wayfinder is set to.
    ways: HashMap<i32, usize>,
    /// Blocks dug with the smelter's pick this tick.
    dug: Vec<(u64, BlockPos)>,
}

fn up(l: &Location, h: f64) -> Location {
    l.offset(0.0, h, 0.0)
}

fn fights(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

fn particles(id: &str, at: &Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, *at, count, Vec3::new(spread, spread * 0.6, spread), speed, None);
}

fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(id, at, volume, pitch, None);
}

fn flat(a: &Location, b: &Location) -> f64 {
    (a.x - b.x).hypot(a.z - b.z)
}

/// A direction along the ground from `a` to `b`.
fn towards(a: &Location, b: &Location) -> (f64, f64) {
    let d = flat(a, b).max(0.01);
    ((b.x - a.x) / d, (b.z - a.z) / d)
}

/// Whether a mob fits into a block.
fn open(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    matches!(id.strip_prefix("minecraft:").unwrap_or(id), "air" | "cave_air" | "void_air" | "fire" | "soul_fire" | "candle" | "snow" | "light")
}

/// The nearest place to stand at a column, a few blocks up or down.
fn footing(l: &Location) -> Option<Location> {
    [0, 1, -1, 2, -2, 3, -3].into_iter().find_map(|dy| {
        let feet = l.block().offset(0, dy, 0);
        let below = server::get_block(feet.offset(0, -1, 0));
        let fluid = below.starts_with("minecraft:lava") || below.starts_with("minecraft:water");
        (!open(&below) && !fluid && open(&server::get_block(feet)) && open(&server::get_block(feet.offset(0, 1, 0)))).then_some(Location { y: feet.y as f64, ..*l })
    })
}

/// A mob that a player's magic may hurt.
fn foe(e: &Entity) -> bool {
    const FRIENDS: &[&str] = &[
        "player", "villager", "wandering_trader", "iron_golem", "copper_golem", "snow_golem", "armor_stand", "mannequin", "wolf", "cat", "parrot", "horse", "donkey", "mule", "camel", "llama",
        "trader_llama", "allay", "happy_ghast", "strider", "skeleton_horse", "zombie_horse", "mooshroom", "axolotl", "fox", "nautilus", "zombie_nautilus",
    ];
    // Townsfolk has people and guards of its own.
    e.health > 0.0 && !e.kind.starts_with("townsfolk:") && !FRIENDS.contains(&e.kind.strip_prefix("minecraft:").unwrap_or(&e.kind))
}

/// Blocks that do something of their own when they are used.
fn has_a_use(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    let id = id.strip_prefix("minecraft:").unwrap_or(id);
    ["chest", "barrel", "door", "gate", "button", "lever", "table", "furnace", "smoker", "anvil", "bed", "shulker_box", "hopper", "dispenser", "dropper", "crafter", "stand", "lectern", "grindstone", "loom", "stonecutter", "beacon", "anchor", "bell", "cauldron", "pot", "jukebox", "lodestone"]
        .iter()
        .any(|w| id.ends_with(w))
}

fn save_pos(p: BlockPos) -> String {
    format!("{} {} {} {}", dims::code(p.dimension), p.x, p.y, p.z)
}

/// `cinder_king 1 120 44 -8` as a boss is written down: which one, and its altar.
fn read_boss(text: &str) -> Option<(usize, BlockPos)> {
    let mut w = text.split(' ');
    let boss = bosses::named(w.next()?)?;
    let dimension = dims::from_code(w.next()?.parse().ok()?);
    let mut n = || w.next()?.parse::<i32>().ok();
    Some((boss, BlockPos::in_dimension(dimension, n()?, n()?, n()?)))
}

impl Plugin for Emberdeep {
    fn content() -> Content {
        let mut c = Content::new();
        for i in gear::items() {
            c = c.item(i);
        }
        for r in gear::recipes() {
            c = c.recipe(r);
        }
        let world = match Config::load() {
            Ok(config) => config.world,
            Err(e) => {
                log(LogLevel::Warn, &format!("{e}; the new Nether is made as if it said nothing"));
                Config::default().world
            }
        };
        if !world.new_nether {
            return c;
        }
        for l in gear::loot() {
            c = c.loot(l);
        }
        for (path, bytes) in files::for_world(world.tall) {
            // Of the game's own files, the Nether's is changed and the tags are added to.
            c = if path.starts_with("minecraft/dimension/") { c.merge_world_file(path, bytes) } else { c.world_file(path, bytes) };
        }
        c
    }

    fn enable() -> Result<Emberdeep, String> {
        worlds::storage(&["boss/"]);
        let config = Config::load()?;
        permission::declare(ADMIN, "Spawn bosses and elites, build altars, and reload settings", 2)?;
        Command::new("emberdeep")
            .description("Open your Emberdeep journal or manage Nether bosses and elites")
            .usage("/emberdeep [journal] | boss <name> | altar <name> | elite <name> | clear | reload")
            .register()?;
        // Everybody else's clicks and dug blocks are none of its business, and hearing of them costs more than its own.
        server::hear_with("on_interact", &["emberdeep:*"])?;
        server::hear_with("on_block_break", &["emberdeep:smelters_pick"])?;
        server::schedule(BEAT, BEAT);
        let known = storage::keys("boss/")
            .into_iter()
            .filter_map(|key| {
                let boss = storage::get(&key).and_then(|v| read_boss(&v));
                if boss.is_none() {
                    storage::delete(&key);
                }
                Some((key["boss/".len()..].to_string(), boss?))
            })
            .collect();
        Ok(Emberdeep {
            config,
            rng: Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick()),
            beat: 0,
            live: HashMap::new(),
            known,
            waking: Vec::new(),
            bursts: Vec::new(),
            bars: HashSet::new(),
            told: bars::Told::default(),
            sight: Sight::new(200),
            sets: HashMap::new(),
            looked: HashSet::new(),
            biomes: HashMap::new(),
            ways: HashMap::new(),
            dug: Vec::new(),
        })
    }

    fn disable(&mut self) {
        // A sigil that was just laid down is not lost.
        for w in std::mem::take(&mut self.waking) {
            give_back(&w);
        }
        for (player, boss) in self.bars.drain() {
            server::remove_boss_bar(player, &format!("ember{boss}"));
        }
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.bars.retain(|(p, _)| *p != player.id);
        self.sets.remove(&player.id);
        self.looked.remove(&player.id);
        self.biomes.remove(&player.id);
        self.ways.remove(&player.id);
        Outcome::Allow
    }

    // ---------- monsters ----------

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        if entity.kind == "minecraft:item" {
            self.smelt(&entity);
            return Outcome::Allow;
        }
        if entity.location.dimension != Dimension::Nether || !elites::may_be(&entity.kind) || !self.rng.chance(self.config.monsters.elite_chance) {
            return Outcome::Allow;
        }
        if !matches!(server::spawn_reason(entity.id).as_deref(), Some("natural" | "chunk_generation")) {
            return Outcome::Allow;
        }
        if let Some(e) = elites::elite_for(&entity.kind, &server::biome(entity.location.block())) {
            self.raise(&entity, e);
        }
        Outcome::Allow
    }

    fn on_damage(&mut self, player: Player, _amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let set = self.sets.get(&player.id).copied();
        if set == Some("cinder") && matches!(cause.as_str(), "minecraft:in_fire" | "minecraft:on_fire" | "minecraft:campfire" | "minecraft:hot_floor" | "minecraft:lava") {
            return DamageOutcome::Cancel;
        }
        let Some(a) = attacker.filter(|a| *a != player.id) else { return DamageOutcome::Allow };
        let blow = matches!(cause.as_str(), "minecraft:mob_attack" | "minecraft:mob_attack_no_aggro" | "minecraft:arrow");
        if !blow {
            return DamageOutcome::Allow;
        }
        match set {
            Some("cinder") => drop(server::set_on_fire(a, 60)),
            Some("rime") => drop(server::add_effect(a, &Effect::new("minecraft:slowness", 3, 1))),
            _ => {}
        }
        if let Some(b) = self.live.get(&a) {
            match BOSSES[b.boss].element {
                Element::Fire | Element::Slag => drop(server::set_on_fire(player.id, 60)),
                Element::Frost => drop(player.add_effect("minecraft:slowness", 3, 1)),
            }
            return DamageOutcome::Allow;
        }
        for t in elite_of(a).map_or(&[][..], |e| e.tricks) {
            match *t {
                Trick::Hit(effect, seconds, level) => drop(player.add_effect(effect, seconds, level)),
                Trick::Ignite(ticks) => drop(server::set_on_fire(player.id, ticks)),
                _ => {}
            }
        }
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let short = cause.strip_prefix("minecraft:").unwrap_or(&cause);
        if let Some(b) = self.live.get_mut(&entity.id) {
            if matches!(short, "generic_kill" | "out_of_world") {
                return DamageOutcome::Allow;
            }
            // Its home does not hurt it, nor do its helpers.
            let Some(p) = attacker.and_then(server::get_player) else { return DamageOutcome::Cancel };
            b.at = entity.location;
            b.fighters.insert(p.uuid);
            let now = server::current_tick();
            let mut hit = amount.min(HARDEST_BLOW);
            if now < b.shell {
                sound("minecraft:block.copper.hit", entity.location, 1.0, 0.6);
                hit *= 0.1;
            } else if now < b.open {
                particles("minecraft:crit", &up(&entity.location, 1.5), 12, 0.8, 0.3);
                hit *= 1.5;
            }
            return DamageOutcome::Change(hit);
        }
        if short == "player_attack"
            && elites::may_be(&entity.kind)
            && elite_of(entity.id).is_some_and(|e| e.tricks.contains(&Trick::Thorns))
            && let Some(p) = attacker.and_then(server::get_player) {
                server::damage(p.id, (amount * 0.2).clamp(0.5, 3.0), None);
                particles("minecraft:end_rod", &up(&entity.location, 1.2), 8, 0.4, 0.1);
            }
        DamageOutcome::Allow
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        if self.live.contains_key(&entity.id) {
            self.fallen(&entity, killer);
            return Outcome::Allow;
        }
        if !elites::may_be(&entity.kind) {
            return Outcome::Allow;
        }
        let Some(e) = elite_of(entity.id) else { return Outcome::Allow };
        let at = entity.location;
        for t in e.tricks {
            match t {
                Trick::Burst => {
                    sound("minecraft:entity.creeper.primed", at, 1.0, 0.8);
                    self.bursts.push(Burst { due: server::current_tick() + 24, at, from: 0.0, to: 3.2, damage: 6.0, element: Element::Fire, by: By::Boss(entity.id) });
                }
                Trick::Cloud => {
                    let data = "{Radius:2.6f,Duration:140,WaitTime:20,RadiusPerTick:-0.01f,potion_contents:{custom_color:10276650,custom_effects:[{id:\"minecraft:poison\",amplifier:0b,duration:80}]}}";
                    let _ = server::spawn_entity("minecraft:area_effect_cloud", at, Some(data));
                }
                _ => {}
            }
        }
        if let Some(p) = killer.and_then(server::get_player) {
            let shards = gear::stack(e.shard, self.rng.between(1, 3));
            let _ = server::drop_item(&shards, up(&at, 0.4));
            let _ = server::spawn_entity("minecraft:experience_orb", up(&at, 0.4), Some("{Value:15s}"));
            did(&p, &format!("elite/{}", e.id));
            let _ = p.grant_advancement("emberdeep:elite");
            let _ = p.grant_step("emberdeep:every_elite", e.id);
        }
        Outcome::Allow
    }

    // ---------- places ----------

    /// The world files hold an advancement for every place; that of a building is done by
    /// standing in it.
    fn on_advancement(&mut self, player: Player, advancement: String, _title: Option<String>) -> Outcome {
        let Some(id) = advancement.strip_prefix("emberdeep:found/") else { return Outcome::Allow };
        did(&player, &format!("found/{id}"));
        if let Some((_, name)) = BUILDINGS.iter().find(|b| b.0 == id) {
            player.send_action_bar(&format!("§6{name}"));
            server::play_sound("minecraft:block.amethyst_block.chime", player.location, 1.0, 0.8, Some(player.id));
        }
        Outcome::Allow
    }

    /// The traders' own goods are put out when somebody first looks.
    fn on_open_container(&mut self, _player: Player, screen: String, _block: Option<BlockPos>, entity: Option<i32>) -> Outcome {
        if screen == "minecraft:merchant"
            && let Some(e) = entity.and_then(server::get_entity)
            && e.data("stocked").is_none()
            && let Some(data) = server::entity_data(e.id)
            && let Some((_, goods)) = gear::TRADERS.iter().find(|t| data.contains(t.0))
        {
            let mut offers = e.trades().unwrap_or_default();
            offers.extend(goods.iter().map(|(item, count, price)| TradeOffer::new(ItemStack::new("minecraft:emerald", *price), gear::stack(item, *count)).experience()));
            match e.set_trades(&offers).and_then(|()| e.set_data("stocked", "1")) {
                Ok(()) => {}
                Err(problem) => log(LogLevel::Warn, &format!("a trader has nothing new: {problem}")),
            }
        }
        Outcome::Allow
    }

    // ---------- gear ----------

    fn on_wear(&mut self, player: Player, _slot: EquipmentSlot, _item: Option<ItemStack>, _was: Option<ItemStack>) -> Outcome {
        self.looked.remove(&player.id);
        Outcome::Allow
    }

    // What is lost or kept through a death, `on_wear` does not tell.
    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        self.looked.remove(&player.id);
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        self.looked.remove(&player.id);
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(item) = item else { return Outcome::Allow };
        let Some(name) = item.id.strip_prefix("emberdeep:") else { return Outcome::Allow };
        let clicked = block.map(server::get_block);
        if bosses::is_sigil(&item.id) {
            return match block {
                Some(pos) if clicked.as_deref() == Some("minecraft:lodestone") => {
                    self.lay_sigil(&player, &item.id, pos);
                    Outcome::Cancel
                }
                _ => Outcome::Allow,
            };
        }
        if name == "ember_bow" && !matches!(player.game_mode, GameMode::Creative) && !has_arrow(&player) {
            return Outcome::Cancel;
        }
        if clicked.as_deref().is_some_and(has_a_use) || server::item_cooldown(player.id, &item.id) > 0 {
            return Outcome::Allow;
        }
        let Some(rest) = self.power(&player, name) else { return Outcome::Allow };
        let _ = server::set_item_cooldown(player.id, &item.id, rest);
        if gear::ITEMS.iter().any(|i| i.0 == name) && !matches!(name, "gale_horn" | "wayfinder") {
            let _ = server::wear_item(player.id, hand, 2);
        }
        Outcome::Cancel
    }

    fn on_item_release(&mut self, player: Player, item: ItemStack, hand: Hand, ticks: u32, _finished: bool) -> Outcome {
        match item.id.as_str() {
            "emberdeep:ember_bow" if ticks >= 4 => {
                let power = (ticks as f32 / 20.0).min(1.0);
                if player.game_mode != GameMode::Creative && ["arrow", "spectral_arrow", "tipped_arrow"].iter().all(|a| server::take_item(player.id, &format!("minecraft:{a}"), 1) == 0) {
                    return Outcome::Allow;
                }
                match player.shoot(&Shot::new("minecraft:arrow", 3.0 * power).damage(8.0 * power).no_pickup()) {
                    Ok(arrow) => {
                        let _ = server::set_data(DataHolder::Entity(arrow), "ember", Some(if power > 0.9 { "full" } else { "weak" }));
                        server::set_on_fire(arrow, 200);
                        sound("minecraft:entity.arrow.shoot", player.location, 1.0, 0.8);
                        let _ = server::wear_item(player.id, hand, 1);
                    }
                    Err(e) => log(LogLevel::Warn, &format!("the ember bow does not shoot: {e}")),
                }
            }
            "emberdeep:soul_censer" if ticks >= 10 => {
                self.loose_souls(&player, (ticks as f32 / 40.0).min(1.0));
                let _ = server::wear_item(player.id, hand, 1);
                let _ = server::set_item_cooldown(player.id, &item.id, 30);
            }
            _ => {}
        }
        Outcome::Allow
    }

    fn on_projectile_hit(&mut self, projectile: Entity, shooter: Option<i32>, _hit: ProjectileHit) -> Outcome {
        if projectile.kind != "minecraft:arrow" {
            return Outcome::Allow;
        }
        let Some(power) = projectile.data("ember") else { return Outcome::Allow };
        let full = power == "full";
        let by = shooter.map_or(By::Boss(0), By::Player);
        self.bursts.push(Burst { due: 0, at: projectile.location, from: 0.0, to: if full { 3.0 } else { 1.8 }, damage: if full { 5.0 } else { 2.0 }, element: Element::Fire, by });
        projectile.remove();
        Outcome::Allow
    }

    fn on_block_break(&mut self, player: Player, pos: BlockPos, _block: String) -> Outcome {
        if player.game_mode != GameMode::Creative && player.held_item.as_ref().is_some_and(|i| i.id == "emberdeep:smelters_pick") {
            self.dug.push((server::current_tick(), pos));
        }
        Outcome::Allow
    }

    // ---------- the beat ----------

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "biometitles:ready" {
            let all: Vec<String> = BIOMES.iter().map(|(id, name, colour, about)| format!("emberdeep:{id}|{name}|{colour}|{about}")).collect();
            server::publish("biometitles:biome", &all.join("\n"));
        }
        Outcome::Allow // Who answers `Unhandled` is not asked again.
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        let now = server::current_tick();
        let (act, look) = (self.beat.is_multiple_of(ACT), self.beat.is_multiple_of(LOOK));
        let search = self.beat.is_multiple_of(SEARCH);
        // Most beats need nobody, and to tell of everyone costs more than the rest of such a beat.
        let needed = look || (search && self.known.len() > self.live.len()) || (act && !self.live.is_empty()) || self.waking.iter().any(|w| w.due <= now) || self.bursts.iter().any(|b| b.due <= now);
        let players = if needed { server::online_players() } else { Vec::new() };
        self.dug.retain(|(t, _)| *t + 4 > now);
        for w in self.waking.extract_if(.., |w| w.due <= now).collect::<Vec<_>>() {
            self.wake(w, &players);
        }
        for w in &self.waking {
            let c = up(&w.altar.center(), 0.8);
            let turn = now as f64 * 0.35;
            for k in 0..3 {
                let a = turn + k as f64 * TAU / 3.0;
                let r = (w.due - now) as f64 / 60.0 * 4.0;
                particles(spark(BOSSES[w.boss].element), &c.offset(a.cos() * r, 0.3, a.sin() * r), 2, 0.05, 0.01);
            }
        }
        self.burst(now, &players);
        if act {
            for id in self.live.keys().copied().collect::<Vec<_>>() {
                match server::get_entity(id).filter(|e| e.health > 0.0) {
                    Some(e) => self.act(id, &e, &players, now),
                    None => {
                        self.live.remove(&id);
                        self.hide_bars(id);
                    }
                }
            }
            self.show_bars(&players);
        }
        if look {
            self.look_at_players(&players);
        }
        if search && self.known.len() > self.live.len() {
            self.search(&players);
        }
        Outcome::Allow
    }

    // ---------- commands ----------

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let [] | ["journal"] = args[..] {
            match sender.player() {
                Some(p) => journal(p),
                None => server::reply("Only players can open the Emberdeep journal."),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou don't have permission for that. Use /emberdeep to open your journal.");
            return Outcome::Allow;
        }
        match args[..] {
            ["boss", name] | ["altar", name] => {
                let Some(p) = sender.player() else {
                    server::reply("Only players can run this command.");
                    return Outcome::Allow;
                };
                let Some(boss) = bosses::named(name) else {
                    server::reply(&format!("§cUnknown boss. Available: {}", BOSSES.iter().map(|b| b.id).collect::<Vec<_>>().join(", ")));
                    return Outcome::Allow;
                };
                if args[0] == "altar" {
                    let at = build_altar(p.block_pos().next(p.facing()).next(p.facing()), boss);
                    server::reply(&format!("Built an altar for {} at {}, {}, {}.", BOSSES[boss].name, at.x, at.y, at.z));
                } else {
                    let altar = p.block_pos();
                    self.wake(Waking { due: 0, altar, boss, sigil: false }, &server::online_players());
                }
            }
            ["elite", name] => {
                let Some(p) = sender.player() else {
                    server::reply("Only players can run this command.");
                    return Outcome::Allow;
                };
                let Some(e) = elites::named(name) else {
                    server::reply(&format!("§cUnknown elite. Available: {}", ELITES.iter().map(|e| e.id).collect::<Vec<_>>().join(", ")));
                    return Outcome::Allow;
                };
                match server::spawn_entity(&format!("minecraft:{}", e.from), p.location, None).map(server::get_entity) {
                    Ok(Some(mob)) => {
                        self.raise(&mob, e);
                        server::reply(&format!("Spawned {}.", e.name));
                    }
                    _ => server::reply("§cFailed to spawn here."),
                }
            }
            ["clear"] => {
                self.search(&server::online_players());
                let all: Vec<(i32, Live)> = self.live.drain().collect();
                for (id, b) in &all {
                    self.dismiss(*id, b);
                }
                server::reply(&if all.len() == 1 { "Cleared 1 active boss.".to_string() } else { format!("Cleared {} active bosses.", all.len()) });
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.config = c;
                    server::reply("Reloaded config.toml.");
                }
                Err(e) => server::reply(&format!("§cReload failed: {e}")),
            },
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (all, last): (Vec<&str>, &str) = match args[..] {
            [last] if admin => (vec!["journal", "boss", "altar", "elite", "clear", "reload"], last),
            [last] => (vec!["journal"], last),
            ["boss" | "altar", last] if admin => (BOSSES.iter().map(|b| b.id).collect(), last),
            ["elite", last] if admin => (ELITES.iter().map(|e| e.id).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).map(str::to_string).collect())
    }
}

// ---------- small things that need no state ----------

fn did(p: &Player, what: &str) {
    server::publish(DID, &format!("{} emberdeep:{what} 1", p.uuid));
}

fn elite_of(id: i32) -> Option<&'static elites::Elite> {
    server::get_data(DataHolder::Entity(id), "elite").and_then(|n| elites::named(&n))
}

fn has_arrow(p: &Player) -> bool {
    server::inventory(p.id).iter().flatten().any(|s| matches!(s.id.as_str(), "minecraft:arrow" | "minecraft:spectral_arrow" | "minecraft:tipped_arrow"))
}

fn spark(e: Element) -> &'static str {
    match e {
        Element::Fire => "minecraft:flame",
        Element::Frost => "minecraft:snowflake",
        Element::Slag => "minecraft:lava",
    }
}

fn give_back(w: &Waking) {
    if w.sigil {
        let _ = server::drop_item(&gear::stack(BOSSES[w.boss].sigil, 1), up(&w.altar.center(), 1.0));
    }
}

/// Put an altar down: three wide, the lodestone in the middle. Gives where that is.
fn build_altar(at: BlockPos, boss: usize) -> BlockPos {
    for dx in -1..=1 {
        for dz in -1..=1 {
            let _ = server::set_block(at.offset(dx, 0, dz), if (dx, dz) == (0, 0) { "minecraft:crying_obsidian" } else { BOSSES[boss].ring });
            if dx != 0 && dz != 0 {
                let _ = server::set_block(at.offset(dx, 1, dz), "minecraft:candle[candles=3,lit=true]");
            }
        }
    }
    let top = at.offset(0, 1, 0);
    let _ = server::set_block(top, "minecraft:lodestone");
    top
}

fn journal(p: &Player) {
    let found = storage::get(&format!("found/{}", p.uuid)).unwrap_or_default();
    let found: Vec<&str> = found.split(',').collect();
    let n = BIOMES.iter().filter(|b| found.contains(&b.0)).count();
    // No colour codes: Java's book screen draws a hard shadow behind any text after one.
    let mut book = Book::new("Journal of the Emberdeep", "Emberdeep").page(&format!(
        "Emberdeep\n\nExplore the deeper reaches of the Nether.\n\nBiomes discovered: {n} of {}\n\nThree boss altars await their sigils. Find sigils in nearby chests or craft them from shards.",
        BIOMES.len()
    ));
    for (id, name, _, about) in BIOMES {
        book = book.page(&if found.contains(id) { format!("{name}\n\n{about}") } else { "???\n\nNot yet discovered.".to_string() });
    }
    let been = |id: &str| p.has_advancement(&format!("emberdeep:found/{id}"));
    for few in BUILDINGS.chunks(7) {
        let lines: Vec<&str> = few.iter().map(|(id, name)| if been(id) { *name } else { "???" }).collect();
        book = book.page(&format!("Structures\n\n{}", lines.join("\n")));
    }
    for b in BOSSES {
        let beaten = storage::get_as::<u32>(&format!("beaten/{}/{}", p.uuid, b.id)).unwrap_or(0);
        book = book.page(&format!("{}\n\n{}\n\nDefeated: {beaten}", b.name, b.about));
    }
    if let Err(e) = p.show_book(&book) {
        server::reply(&format!("§cFailed to open journal: {e}"));
    }
}

impl Emberdeep {
    /// Make a monster an elite.
    fn raise(&mut self, mob: &Entity, e: &'static elites::Elite) {
        // Another plugin made something of it already.
        if server::get_entity(mob.id).is_none_or(|m| m.name.is_some()) {
            return;
        }
        if let Err(problem) = server::merge_entity_data(mob.id, &e.data(self.config.monsters.strength)) {
            log(LogLevel::Warn, &format!("no {}: {problem}", e.name));
            return;
        }
        for (slot, item) in e.gear {
            // Its gear stays with it; the shards are its loot.
            if let Err(problem) = server::set_equipment(mob.id, *slot, Some(&ItemStack::new(item, 1)), Some(0.0)) {
                log(LogLevel::Warn, &format!("{} goes without {item}: {problem}", e.name));
            }
        }
        let _ = server::set_data(DataHolder::Entity(mob.id), "elite", Some(e.id));
    }

    /// An item that just fell from a block the smelter's pick dug.
    fn smelt(&mut self, e: &Entity) {
        let Some(stack) = &e.item else { return };
        let Some(into) = gear::smelted(&stack.id) else { return };
        let at = e.location.block();
        if self.dug.iter().any(|(_, p)| p.dimension == at.dimension && (p.x - at.x).abs() <= 1 && (p.y - at.y).abs() <= 1 && (p.z - at.z).abs() <= 1) {
            let _ = server::set_item_entity(e.id, &ItemStack::new(into, stack.count));
            particles("minecraft:flame", &e.location, 6, 0.2, 0.02);
        }
    }

    // ---------- the gear's powers ----------

    /// Use a weapon or tool that has a power. Gives the ticks it rests, or none when this
    /// item has no power of its own.
    fn power(&mut self, p: &Player, name: &str) -> Option<u32> {
        let now = server::current_tick();
        let here = p.location;
        let by = By::Player(p.id);
        let burst = |due, at, to, damage, element| Burst { due, at, from: 0.0, to, damage, element, by };
        Some(match name {
            "kingsbrand" => {
                let yaw = (here.yaw as f64).to_radians();
                let mut at = here;
                for k in 1..=6u64 {
                    let next = here.offset(-yaw.sin() * 2.0 * k as f64, 0.0, yaw.cos() * 2.0 * k as f64);
                    // It follows the ground, and a wall stops it.
                    match footing(&Location { y: at.y, ..next }) {
                        Some(l) => at = l,
                        None => break,
                    }
                    self.bursts.push(burst(now + 2 * k, at, 1.9, 8.0, Element::Fire));
                }
                sound("minecraft:entity.blaze.shoot", here, 1.0, 0.6);
                120
            }
            "ash_reaper" => {
                for e in server::entities_near(up(&here, 0.9), 4.2).iter().filter(|e| foe(e)) {
                    server::damage(e.id, 7.0, Some(p.id));
                    server::add_effect(e.id, &Effect::new("minecraft:wither", 4, 1));
                }
                for k in 0..12 {
                    let a = k as f64 * TAU / 12.0;
                    particles("minecraft:sweep_attack", &here.offset(a.cos() * 2.6, 1.0, a.sin() * 2.6), 1, 0.0, 0.0);
                }
                particles("minecraft:white_ash", &up(&here, 1.0), 60, 2.0, 0.05);
                sound("minecraft:entity.player.attack.sweep", here, 1.0, 0.6);
                80
            }
            "abbots_crook" => {
                self.bursts.push(burst(now, here, 6.0, 5.0, Element::Frost));
                160
            }
            "foundry_maul" => {
                for e in server::entities_near(here, 5.5).iter().filter(|e| foe(e)) {
                    server::damage(e.id, 9.0, Some(p.id));
                    if !self.live.contains_key(&e.id) {
                        server::add_velocity(e.id, Vec3::new(0.0, 0.75, 0.0));
                    }
                }
                particles("minecraft:lava", &here, 20, 2.0, 0.1);
                particles("minecraft:explosion", &here, 5, 2.0, 0.0);
                sound("minecraft:item.mace.smash_ground_heavy", here, 1.0, 0.7);
                160
            }
            "gale_horn" => {
                for e in server::entities_near(up(&here, 1.0), 8.0).iter().filter(|e| foe(e) && !self.live.contains_key(&e.id)) {
                    let (x, z) = towards(&here, &e.location);
                    server::add_velocity(e.id, Vec3::new(x * 1.3, 0.5, z * 1.3));
                }
                server::add_velocity(p.id, Vec3::new(0.0, 1.0, 0.0));
                p.add_effect("minecraft:slow_falling", 4, 0);
                particles("minecraft:gust", &up(&here, 0.5), 6, 1.5, 0.1);
                sound("minecraft:item.goat_horn.sound.1", here, 0.7, 1.2);
                200
            }
            "wayfinder" => {
                let way = self.ways.entry(p.id).or_insert(0);
                if p.sneaking {
                    *way = (*way + 1) % BUILDINGS.len();
                    p.send_action_bar(&format!("§6The needle looks for: §e{}", BUILDINGS[*way].1));
                    sound("minecraft:ui.button.click", here, 0.4, 1.4);
                    return Some(5);
                }
                let (id, title) = BUILDINGS[*way];
                self.point(p, id, title);
                60
            }
            _ => return None,
        })
    }

    /// Tell which way a building lies.
    fn point(&self, p: &Player, id: &str, title: &str) {
        let l = &p.location;
        if l.dimension != Dimension::Nether {
            return p.send_action_bar("§7The needle hangs still. It only knows the Nether.");
        }
        let lines = server::run_command(&format!("execute in minecraft:the_nether positioned {:.1} {:.1} {:.1} run locate structure emberdeep:{id}", l.x, l.y, l.z));
        match lines.iter().find_map(|a| places::located(a)) {
            Some((x, z)) => {
                let (dx, dz) = (x - l.x, z - l.z);
                let away = dx.hypot(dz);
                if away < 24.0 {
                    p.send_action_bar(&format!("§6{title}§7: it is right here."));
                } else {
                    p.send_action_bar(&format!("§6{title}§7: §e{away:.0}§7 blocks to the §e{}", places::bearing(dx, dz)));
                }
                for k in 1..=8 {
                    let at = p.eyes().offset(dx / away.max(1.0) * k as f64 * 0.6, -0.2, dz / away.max(1.0) * k as f64 * 0.6);
                    let _ = server::spawn_particle("minecraft:soul_fire_flame", at, 1, Vec3::new(0.0, 0.0, 0.0), 0.0, Some(p.id));
                }
                server::play_sound("minecraft:item.lodestone_compass.lock", *l, 0.8, 1.0, Some(p.id));
            }
            None => p.send_action_bar(&format!("§7The needle finds no {title} anywhere near.")),
        }
    }

    /// The censer's beam: through every monster on the line, up to the first wall.
    fn loose_souls(&mut self, p: &Player, power: f32) {
        let eyes = p.eyes();
        let d = eyes.direction();
        let reach = server::raycast(eyes, d, 28.0, RayStops::BLOCKS, Some(p.id)).map_or(28.0, |h| h.distance);
        let mut k = 1.0;
        while k < reach {
            particles("minecraft:soul_fire_flame", &eyes.offset(d.x * k, d.y * k - 0.2, d.z * k), 2, 0.08, 0.01);
            k += 0.7;
        }
        let mut healed = 0.0;
        for e in server::entities_near(eyes.offset(d.x * reach / 2.0, d.y * reach / 2.0, d.z * reach / 2.0), reach / 2.0 + 2.0).iter().filter(|e| foe(e)) {
            let (x, y, z) = (e.location.x - eyes.x, e.location.y + 0.9 - eyes.y, e.location.z - eyes.z);
            let along = x * d.x + y * d.y + z * d.z;
            let off = (x * x + y * y + z * z - along * along).max(0.0).sqrt();
            if along > 0.0 && along < reach + 1.0 && off < 1.4 && server::damage(e.id, 4.0 + 12.0 * power, Some(p.id)) {
                particles("minecraft:soul", &up(&e.location, 1.0), 10, 0.4, 0.05);
                healed += 1.0;
            }
        }
        if healed > 0.0 {
            server::set_health(p.id, (p.health + f32::min(healed, 4.0)).min(p.max_health));
        }
        sound("minecraft:particle.soul_escape", p.location, 2.0, 0.8);
        sound("minecraft:entity.warden.sonic_boom", p.location, 0.3 * power, 1.7);
    }

    // ---------- bosses coming and going ----------

    fn lay_sigil(&mut self, p: &Player, sigil: &str, altar: BlockPos) {
        let under = server::get_block(altar.offset(0, -1, 0));
        let boss = bosses::called_by(sigil, &server::get_block(altar.offset(1, -1, 0)));
        let Some(boss) = boss.filter(|_| under == "minecraft:crying_obsidian") else {
            return p.send_action_bar("§7The stone does not know this sigil.");
        };
        let near = |at: BlockPos| at.dimension == altar.dimension && at.center().distance(&altar.center()) < 2.0 * ARENA;
        // A boss that is gone without having died (peaceful, a deleted chunk) keeps no altar.
        self.search(std::slice::from_ref(p));
        let awake = |uuid: &String| self.live.values().any(|b| b.uuid == *uuid);
        let gone: Vec<String> = self.known.iter().filter(|(uuid, k)| near(k.1) && !awake(uuid)).map(|k| k.0.clone()).collect();
        for uuid in gone {
            self.forget(&uuid);
        }
        if self.waking.iter().any(|w| near(w.altar)) || self.known.values().any(|k| near(k.1)) {
            return p.send_action_bar("§7Something is awake here already.");
        }
        if server::run_command("difficulty").iter().any(|l| l.contains("Peaceful")) {
            return p.send_action_bar("§7Nothing answers. The world is too peaceful.");
        }
        if p.game_mode != GameMode::Creative && server::take_item(p.id, sigil, 1) == 0 {
            return;
        }
        let at = altar.center();
        sound("minecraft:block.respawn_anchor.charge", at, 1.5, 0.6);
        sound("minecraft:block.end_portal.spawn", at, 0.5, 0.7);
        self.waking.push(Waking { due: server::current_tick() + 60, altar, boss, sigil: p.game_mode != GameMode::Creative });
    }

    /// The boss steps out beside its altar.
    fn wake(&mut self, w: Waking, players: &[Player]) {
        let b = &BOSSES[w.boss];
        let middle = w.altar.center();
        let near: Vec<&Player> = players.iter().filter(|p| p.location.dimension == w.altar.dimension && p.location.distance(&middle) < ARENA).collect();
        let first = near.iter().min_by(|x, y| x.location.distance(&middle).total_cmp(&y.location.distance(&middle)));
        // Away from the players, and not into a wall.
        let turn = first.map_or(0.0, |p| (middle.z - p.location.z).atan2(middle.x - p.location.x));
        let at = [0.0, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.1]
            .into_iter()
            .find_map(|a: f64| footing(&middle.offset((turn + a).cos() * 4.0, -0.5, (turn + a).sin() * 4.0)))
            .unwrap_or_else(|| up(&middle, 0.5));
        let strength = self.config.bosses.strength;
        let most = b.max_health(strength, near.iter().filter(|p| fights(p)).count(), self.config.bosses.health_per_player);
        let mob = server::spawn_entity(&format!("minecraft:{}", b.from), at, Some(&b.data(most, strength))).map(server::get_entity);
        let Ok(Some(mob)) = mob else {
            log(LogLevel::Warn, &format!("{} could not come: {:?}", b.name, mob.err()));
            return give_back(&w);
        };
        for (slot, item) in b.gear {
            if let Err(e) = server::set_equipment(mob.id, *slot, Some(&ItemStack::new(&format!("emberdeep:{item}"), 1)), Some(0.0)) {
                log(LogLevel::Warn, &format!("{} goes without {item}: {e}", b.name));
            }
        }
        server::strike_lightning(at, true);
        sound(b.roar, at, 2.0, 0.6);
        particles("minecraft:explosion_emitter", &at, 1, 0.0, 0.0);
        for p in &near {
            let (name, line) = (format!("§6{}", b.name), format!("§7{}", b.greeting));
            if !titles::show_now(p, &name, &line) {
                p.send_title(&name, &line);
            }
            self.sight.told(p.id, mob.id, server::current_tick());
        }
        if let Err(e) = storage::set(&format!("boss/{}", mob.uuid), format!("{} {}", b.id, save_pos(w.altar))) {
            log(LogLevel::Warn, &format!("a boss cannot be saved: {e}"));
        }
        self.known.insert(mob.uuid.clone(), (w.boss, w.altar));
        self.follow(&mob, w.boss, w.altar);
    }

    fn follow(&mut self, e: &Entity, boss: usize, altar: BlockPos) {
        let now = server::current_tick();
        let b = Live {
            uuid: e.uuid.clone(),
            boss,
            altar,
            at: e.location,
            health: e.health,
            max_health: e.max_health,
            next: BOSSES[boss].attacks.iter().enumerate().map(|(i, a)| now + 40 + a.1 * (i as u64 + 1) / 4).collect(),
            seen: now,
            angry: false,
            shell: 0,
            open: 0,
            helpers: Vec::new(),
            bar: Default::default(),
            fighters: HashSet::new(),
        };
        self.live.insert(e.id, b);
    }

    /// Find bosses that came back with their chunk.
    fn search(&mut self, players: &[Player]) {
        let mut looked: Vec<Dimension> = Vec::new();
        for d in players.iter().map(|p| p.location.dimension) {
            if looked.contains(&d) || !self.known.values().any(|k| k.1.dimension == d) {
                continue;
            }
            looked.push(d);
            for e in server::entities(d) {
                if !self.live.contains_key(&e.id)
                    && let Some((boss, altar)) = self.known.get(&e.uuid).copied() {
                        // Those of older versions showed their name through walls.
                        let _ = server::merge_entity_data(e.id, "{CustomNameVisible:0b}");
                        self.follow(&e, boss, altar);
                    }
            }
        }
    }

    fn forget(&mut self, uuid: &str) {
        self.known.remove(uuid);
        storage::delete(&format!("boss/{uuid}"));
    }

    /// A boss nobody fights goes back to sleep and leaves its sigil on the altar.
    fn dismiss(&mut self, id: i32, b: &Live) {
        particles("minecraft:large_smoke", &up(&b.at, 1.0), 60, 1.0, 0.05);
        sound(BOSSES[b.boss].roar, b.at, 1.0, 0.5);
        server::remove_entity(id);
        self.dismiss_helpers(b);
        self.hide_bars(id);
        self.forget(&b.uuid);
        give_back(&Waking { due: 0, altar: b.altar, boss: b.boss, sigil: true });
    }

    fn dismiss_helpers(&self, b: &Live) {
        for h in &b.helpers {
            if let Some(e) = server::get_entity(*h) {
                particles("minecraft:poof", &up(&e.location, 0.8), 12, 0.4, 0.05);
                server::remove_entity(*h);
            }
        }
    }

    /// A boss is beaten: everyone who fought it gets a share.
    fn fallen(&mut self, e: &Entity, killer: Option<i32>) {
        let Some(live) = self.live.remove(&e.id) else { return };
        self.hide_bars(e.id);
        self.forget(&live.uuid);
        self.dismiss_helpers(&live);
        self.bursts.retain(|b| b.by != By::Boss(e.id));
        let b = &BOSSES[live.boss];
        let at = e.location;
        particles("minecraft:totem_of_undying", &up(&at, 1.5), 120, 0.8, 0.5);
        sound("minecraft:ui.toast.challenge_complete", at, 1.0, 0.9);
        let winners: Vec<Player> =
            server::online_players().into_iter().filter(|p| (live.fighters.contains(&p.uuid) || Some(p.id) == killer) && p.location.dimension == at.dimension && p.location.distance(&at) < 2.0 * ARENA).collect();
        for p in &winners {
            for item in b.loot(&mut self.rng) {
                if p.give_stack(&item).is_err() {
                    let _ = server::drop_item(&item, p.location);
                }
            }
            server::give_experience(p.id, 250);
            let key = format!("beaten/{}/{}", p.uuid, b.id);
            let _ = storage::set(&key, storage::get_as::<u32>(&key).unwrap_or(0) + 1);
            did(p, &format!("beat/{}", b.id));
            let _ = p.grant_advancement(&format!("emberdeep:beat/{}", b.id));
            let (name, line) = ("§6Victory", format!("§7{} is no more", b.name));
            if !titles::show_now(p, name, &line) {
                p.send_title(name, &line);
            }
        }
        if self.config.bosses.announce && !winners.is_empty() {
            let names: Vec<&str> = winners.iter().map(|p| p.name.as_str()).collect();
            server::broadcast(&format!("§6{}§7 beat §6{}§7.", names.join("§7, §6"), b.name));
        }
    }

    // ---------- the fight ----------

    /// One look at a boss: who it fights, where it is, what it does next.
    fn act(&mut self, id: i32, e: &Entity, players: &[Player], now: u64) {
        let Some(mut b) = self.live.remove(&id) else { return };
        let kind = &BOSSES[b.boss];
        (b.at, b.health, b.max_health) = (e.location, e.health, e.max_health);
        let home = b.altar.center();
        let here: Vec<&Player> = players.iter().filter(|p| fights(p) && p.location.dimension == home.dimension && p.location.distance(&home) < ARENA).collect();
        if !here.is_empty() {
            b.seen = now;
        } else if now > b.seen + PATIENCE {
            return self.dismiss(id, &b);
        }
        // It keeps to its altar.
        if b.at.distance(&home) > LEASH || b.at.y < home.y - 8.0 {
            let back = footing(&home.offset(2.5, 0.0, 0.0)).unwrap_or_else(|| up(&home, 0.5));
            particles(spark(kind.element), &up(&b.at, 1.0), 40, 0.6, 0.1);
            server::teleport(id, back);
            sound("minecraft:entity.enderman.teleport", back, 1.0, 0.5);
            b.at = back;
        }
        particles(spark(kind.element), &up(&b.at, kind.scale), 3, 0.6, 0.02);
        if !b.angry && b.health < b.max_health * 0.5 {
            b.angry = true;
            sound(kind.roar, b.at, 2.0, 0.8);
            particles("minecraft:angry_villager", &up(&b.at, 2.0 * kind.scale), 10, 0.8, 0.0);
            server::add_effect(id, &Effect::forever("minecraft:speed", 0));
        }
        if now < b.shell {
            self.spit(id, &b, now);
            self.live.insert(id, b);
            return;
        }
        if b.open > now {
            particles("minecraft:campfire_cosy_smoke", &up(&b.at, 1.5), 2, 0.5, 0.02);
        }
        let target = here.iter().map(|p| (*p, p.location.distance(&b.at))).min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((p, d)) = target {
            for (i, (attack, wait)) in kind.attacks.iter().enumerate() {
                if now >= b.next[i] && self.attack(*attack, id, &mut b, p, d, &here, now) {
                    // Quicker once it is angry, and never quite in time.
                    let wait = if b.angry { wait * 2 / 3 } else { *wait };
                    b.next[i] = now + wait + self.rng.below(30) as u64;
                    // One thing at a time.
                    for n in &mut b.next {
                        *n = (*n).max(now + 30);
                    }
                    break;
                }
            }
        }
        self.live.insert(id, b);
    }

    /// Start an attack. False when this was not the moment.
    #[allow(clippy::too_many_arguments)]
    fn attack(&mut self, attack: Attack, id: i32, b: &mut Live, p: &Player, d: f64, here: &[&Player], now: u64) -> bool {
        let kind = &BOSSES[b.boss];
        let hurt = self.config.bosses.strength as f32;
        let (at, element, by) = (b.at, kind.element, By::Boss(id));
        match attack {
            Attack::Rings => {
                for k in 0..3u64 {
                    let r = 2.0 + 3.0 * k as f64;
                    self.bursts.push(Burst { due: now + 24 + 14 * k, at, from: r - 1.6, to: r + 1.6, damage: 8.0 * hurt, element, by });
                }
                sound("minecraft:entity.blaze.ambient", at, 2.0, 0.5);
            }
            Attack::Rain => {
                for q in here {
                    self.bursts.push(Burst { due: now + 28, at: q.location, from: 0.0, to: 2.4, damage: 9.0 * hurt, element, by });
                    for _ in 0..if b.angry { 5 } else { 3 } {
                        let (a, r) = (self.rng.unit() * TAU, 3.0 + self.rng.unit() * 6.0);
                        let l = q.location.offset(a.cos() * r, 0.0, a.sin() * r);
                        let l = footing(&l).unwrap_or(l);
                        self.bursts.push(Burst { due: now + 28 + self.rng.below(16) as u64, at: l, from: 0.0, to: 2.4, damage: 9.0 * hurt, element, by });
                    }
                }
                sound("minecraft:entity.ghast.warn", at, 1.5, 0.6);
            }
            Attack::Line => {
                let (x, z) = towards(&at, &p.location);
                for side in if b.angry { &[-0.45, 0.0, 0.45][..] } else { &[0.0][..] } {
                    let (x, z) = (x * f64::cos(*side) - z * f64::sin(*side), x * f64::sin(*side) + z * f64::cos(*side));
                    let mut last = at;
                    for k in 1..=8u64 {
                        let r = 1.8 * k as f64;
                        last = footing(&Location { y: last.y, ..at.offset(x * r, 0.0, z * r) }).unwrap_or(last);
                        self.bursts.push(Burst { due: now + 16 + 3 * k, at: last, from: 0.0, to: 1.5, damage: 6.0 * hurt, element, by });
                    }
                }
                sound("minecraft:block.glass.break", at, 1.5, 0.5);
            }
            Attack::Nova if d < 7.0 => {
                self.bursts.push(Burst { due: now + 26, at, from: 0.0, to: 6.0, damage: 8.0 * hurt, element, by });
                particles("minecraft:snowflake", &up(&at, 1.0), 80, 2.2, 0.05);
                sound("minecraft:block.powder_snow.step", at, 2.0, 0.4);
            }
            Attack::Leap if (6.0..24.0).contains(&d) => {
                let (x, z) = towards(&at, &p.location);
                let v = (d * 0.13).min(1.9);
                server::set_velocity(id, Vec3::new(x * v, 0.55, z * v));
                self.bursts.push(Burst { due: now + 22, at: p.location, from: 0.0, to: 3.0, damage: 9.0 * hurt, element, by });
                sound(kind.roar, at, 1.5, 1.2);
            }
            Attack::Blink if d > 4.0 => {
                let yaw = (p.location.yaw as f64).to_radians();
                let Some(to) = footing(&p.location.offset(yaw.sin() * 3.0, 0.0, -yaw.cos() * 3.0)) else { return false };
                if to.distance(&b.altar.center()) > LEASH {
                    return false;
                }
                particles("minecraft:snowflake", &up(&at, 1.0), 50, 0.5, 0.1);
                server::teleport(id, Location { yaw: p.location.yaw, pitch: 0.0, ..to });
                particles("minecraft:snowflake", &up(&to, 1.0), 50, 0.5, 0.1);
                sound("minecraft:entity.illusioner.mirror_move", to, 1.5, 0.8);
                b.at = to;
                self.bursts.push(Burst { due: now + 20, at: to, from: 0.0, to: 3.5, damage: 6.0 * hurt, element, by });
            }
            Attack::Call => {
                b.helpers.retain(|h| server::get_entity(*h).is_some_and(|e| e.health > 0.0));
                let n = if b.angry { 3 } else { 2 };
                let mut came = false;
                for _ in 0..n {
                    if b.helpers.len() >= HELPERS {
                        break;
                    }
                    let a = self.rng.unit() * TAU;
                    let Some(spot) = footing(&at.offset(a.cos() * 4.0, 0.0, a.sin() * 4.0)) else { continue };
                    let kind = format!("minecraft:{}", self.rng.pick(kind.helpers).copied().unwrap_or("blaze"));
                    // Without loot: a fight must not be a farm.
                    let data = if kind.ends_with("magma_cube") { "{Size:1,DeathLootTable:\"minecraft:empty\"}" } else { "{DeathLootTable:\"minecraft:empty\"}" };
                    if let Ok(h) = server::spawn_entity(&kind, spot, Some(data)) {
                        particles("minecraft:poof", &up(&spot, 0.8), 12, 0.4, 0.05);
                        b.helpers.push(h);
                        came = true;
                    }
                }
                if !came {
                    return false;
                }
                sound("minecraft:entity.evoker.prepare_summon", at, 1.5, 0.7);
            }
            Attack::Shell if b.health < b.max_health * 0.85 => {
                b.shell = now + 120;
                b.open = now + 240;
                server::add_effect(id, &Effect::new("minecraft:slowness", 6, 4));
                sound("minecraft:block.anvil.land", at, 1.5, 0.5);
                for q in here {
                    q.send_action_bar("§6The shell glows. Blades slide off it!");
                }
            }
            _ => return false,
        }
        true
    }

    /// Slag flies from the glowing shell.
    fn spit(&mut self, id: i32, b: &Live, now: u64) {
        particles("minecraft:lava", &up(&b.at, 1.6), 12, 0.9, 0.1);
        let hurt = self.config.bosses.strength as f32;
        for _ in 0..2 {
            let (a, r) = (self.rng.unit() * TAU, 2.5 + self.rng.unit() * 9.0);
            let l = b.at.offset(a.cos() * r, 0.0, a.sin() * r);
            let l = footing(&l).unwrap_or(l);
            self.bursts.push(Burst { due: now + 24, at: l, from: 0.0, to: 2.0, damage: 7.0 * hurt, element: Element::Slag, by: By::Boss(id) });
        }
        if now + ACT * BEAT as u64 >= b.shell {
            sound("minecraft:block.fire.extinguish", b.at, 1.5, 0.6);
            sound("minecraft:block.copper.break", b.at, 1.5, 0.5);
        }
    }

    /// Show what is about to burst, and let burst what is due.
    fn burst(&mut self, now: u64, players: &[Player]) {
        let due: Vec<Burst> = self.bursts.extract_if(.., |b| b.due <= now).collect();
        // Players see where it will hurt; their own powers need no warning.
        for b in self.bursts.iter().filter(|b| matches!(b.by, By::Boss(_)) && b.due < now + 30) {
            let n = (b.to * 4.0) as u32;
            for k in 0..n {
                let a = (k as f64 + (now % 4) as f64 / 4.0) * TAU / n as f64;
                let ring = if b.from > 0.0 { (b.from + b.to) / 2.0 } else { b.to };
                particles(if b.element == Element::Frost { "minecraft:end_rod" } else { "minecraft:small_flame" }, &b.at.offset(a.cos() * ring, 0.15, a.sin() * ring), 1, 0.0, 0.0);
            }
        }
        for b in due {
            let wide = (b.from + b.to) / 2.0;
            match b.element {
                Element::Fire | Element::Slag => {
                    let n = if b.from > 0.0 { (wide * 5.0) as u32 } else { 1 };
                    for k in 0..n {
                        let a = k as f64 * TAU / n as f64;
                        let l = if n > 1 { b.at.offset(a.cos() * wide, 0.4, a.sin() * wide) } else { up(&b.at, 0.4) };
                        particles("minecraft:flame", &l, if n > 1 { 5 } else { 30 }, if n > 1 { 0.4 } else { b.to * 0.5 }, 0.06);
                    }
                    particles("minecraft:lava", &b.at, 6, b.to * 0.4, 0.1);
                    sound("minecraft:entity.generic.explode", b.at, 0.5, 1.3);
                }
                Element::Frost => {
                    particles("minecraft:snowflake", &up(&b.at, 0.5), (b.to * 20.0) as u32, b.to * 0.45, 0.12);
                    sound("minecraft:block.glass.break", b.at, 0.8, 0.7);
                }
            }
            let hit = |l: &Location| l.dimension == b.at.dimension && (b.from..=b.to).contains(&flat(l, &b.at)) && (-1.5..2.5).contains(&(l.y - b.at.y));
            let struck = |id: i32, attacker: Option<i32>| {
                server::damage(id, b.damage, attacker);
                match b.element {
                    Element::Fire | Element::Slag => drop(server::set_on_fire(id, 60)),
                    Element::Frost => {
                        server::add_effect(id, &Effect::new("minecraft:slowness", 4, 2));
                        server::set_frozen_ticks(id, 200);
                    }
                }
            };
            match b.by {
                By::Boss(id) => {
                    let from = self.live.contains_key(&id).then_some(id);
                    // Rings are jumped over: only who stands on the ground is hit.
                    players.iter().filter(|p| fights(p) && hit(&p.location) && (b.from == 0.0 || server::on_ground(p.id))).for_each(|p| struck(p.id, from));
                }
                By::Player(id) => {
                    server::entities_near(b.at, b.to + 1.0).iter().filter(|e| foe(e) && hit(&e.location)).for_each(|e| struck(e.id, Some(id)));
                }
            }
        }
    }

    // ---------- players ----------

    /// The sets they wear and the places they find.
    fn look_at_players(&mut self, players: &[Player]) {
        for p in players {
            // All their items come over for four of them, so only when those are others (`on_wear`).
            if self.looked.insert(p.id) {
                match gear::full_set(server::inventory(p.id).get(36..40).unwrap_or(&[])) {
                    Some(set) => drop(self.sets.insert(p.id, set)),
                    None => drop(self.sets.remove(&p.id)),
                }
            }
            match self.sets.get(&p.id) {
                Some(&"cinder") => drop(p.add_effect("minecraft:fire_resistance", 11, 0)),
                Some(_) => {
                    p.add_effect("minecraft:speed", 11, 0);
                    server::set_frozen_ticks(p.id, 0);
                }
                None => {}
            }
            if p.location.dimension != Dimension::Nether {
                self.biomes.remove(&p.id);
                continue;
            }
            let biome = server::biome(p.location.block());
            if self.biomes.get(&p.id) == Some(&biome) {
                continue;
            }
            if let Some(i) = places::biome(&biome) {
                self.found(p, i);
            }
            self.biomes.insert(p.id, biome);
        }
    }

    fn found(&self, p: &Player, biome: usize) {
        let (id, name, colour, about) = BIOMES[biome];
        // Also for those who were here before there were advancements for it.
        let _ = p.grant_advancement(&format!("emberdeep:found/{id}"));
        let key = format!("found/{}", p.uuid);
        let before = storage::get(&key).unwrap_or_default();
        if before.split(',').any(|b| b == id) {
            return;
        }
        let after = if before.is_empty() { id.to_string() } else { format!("{before},{id}") };
        let n = after.split(',').count();
        let _ = storage::set(&key, &after);
        if self.config.players.biome_titles {
            // The Biome Titles plugin shows every biome's name, these too (`on_message`).
            if !server::plugins().iter().any(|p| p.id == "biometitles") {
                p.send_title(&format!("{colour}{name}"), &format!("§7{about}"));
                server::play_sound("minecraft:block.amethyst_block.chime", p.location, 1.0, 0.6, Some(p.id));
            }
            if n == BIOMES.len() {
                p.send_message("§6You have found every place of the Emberdeep.");
            }
        }
    }

    // ---------- boss bars ----------

    fn show_bars(&mut self, players: &[Player]) {
        let now = server::current_tick();
        let mut shown = HashSet::new();
        for (id, b) in &mut self.live {
            let kind = &BOSSES[b.boss];
            let title = match () {
                _ if now < b.shell => format!("§6{} §7(shell closed)", kind.name),
                _ if now < b.open => format!("§6{} §e(shell cracked)", kind.name),
                _ => format!("§6{}", kind.name),
            };
            let colour = match kind.element {
                Element::Fire => BarColor::Red,
                Element::Frost => BarColor::Blue,
                Element::Slag => BarColor::Yellow,
            };
            let says = (title, (b.health / b.max_health.max(1.0)).clamp(0.0, 1.0));
            let changed = says != b.bar;
            let bar = BossBar::new(&says.0, says.1).color(colour).style(BarStyle::Notched10);
            b.bar = says;
            for p in players.iter().filter(|p| p.location.dimension == b.at.dimension && p.location.distance(&b.at) < ARENA + 8.0) {
                // A bar would give away what is behind a wall.
                if self.sight.sees(p, *id, &b.at, now) {
                    if changed || !self.bars.contains(&(p.id, *id)) {
                        p.set_boss_bar(&format!("ember{id}"), &bar);
                    }
                    shown.insert((p.id, *id));
                }
            }
        }
        for (player, id) in self.bars.difference(&shown) {
            server::remove_boss_bar(*player, &format!("ember{id}"));
        }
        self.bars = shown;
        self.tell_bars(now);
    }

    /// Who sees a bar, for plugins that want the same place.
    fn tell_bars(&mut self, now: u64) {
        if let Some(said) = self.told.news(now, self.bars.iter().map(|b| (b.0, Some(b.1)))) {
            server::publish(bars::TOPIC, &said);
        }
    }

    fn hide_bars(&mut self, boss: i32) {
        self.bars.retain(|(player, id)| {
            if *id == boss {
                server::remove_boss_bar(*player, &format!("ember{id}"));
            }
            *id != boss
        });
        self.tell_bars(server::current_tick());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boss_can_be_written_down_and_read_back() {
        for (i, b) in BOSSES.iter().enumerate() {
            let altar = BlockPos::in_dimension(Dimension::Nether, 120, 44, -8);
            let (boss, pos) = read_boss(&format!("{} {}", b.id, save_pos(altar))).unwrap();
            assert_eq!((boss, pos.x, pos.y, pos.z, pos.dimension == Dimension::Nether), (i, 120, 44, -8, true));
        }
        assert!(["", "nobody 1 1 1 1", "cinder_king x 1 1 1", "cinder_king 1 1 1"].iter().all(|t| read_boss(t).is_none()));
    }

    #[test]
    fn chests_open_and_stones_do_not() {
        assert!(has_a_use("minecraft:chest[facing=north]") && has_a_use("minecraft:crimson_door[half=lower]") && has_a_use("minecraft:lodestone"));
        assert!(!has_a_use("minecraft:netherrack") && !has_a_use("minecraft:polished_blackstone"));
    }
}
