//! Events and commands: who has a hook out, what bites, the fight on the water, and what comes of it.

use crate::config::Config;
use crate::content::{FULL_MOON, LOG, UNKNOWN};
use crate::fight::{CLICK, End, Fight, Hands, Phase};
use crate::fish::{self, Body, Chapter, FISH, Fish, Odds};
use crate::gear::{self, Bait, PARTS, Place};
use crate::log::{Choice, GIFTS, Log, Records};
use crate::rng::Rng;
use crate::screens::{self, Act, Page, Shown, Viewer, length, weight};
use crate::water::{self, CAVE, MILD, RIVER, Spot};
use crate::{ID, advancements};
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use panels::{Panels, Press};
use std::collections::{HashMap, HashSet};

pub const ADMIN: &str = "creel.admin";
const LOOK_TEST: &str = include_str!("../testbench/creel.toml");
const ROD: &str = "minecraft:fishing_rod";
/// The two bars of a fight.
const BARS: [&str; 2] = ["creel_line", "creel_fish"];

/// How long the rod stays still after a fight, in ticks.
const STILL: u64 = 12;

/// Tells the others (Whatsit) whose screen is needed for a fight now.
fn fighting(player: i32, on: bool) {
    server::publish("creel:fight", &format!("{player} {}", if on { "on" } else { "off" }));
}

/// For how long after its first tug a fish can be hooked, in ticks: as long as the game's own at the
/// most, so that a click that was a little late on its way counts.
const BITE: u64 = 40;
/// A tug is this fast downwards, in blocks a tick. Waves and bobbing are far slower.
const TUG: f64 = -0.17;
/// For so many ticks a hook has to float quietly first: it falls into the water, too.
const CALM: u32 = 8;
/// Ticks between two steps of a fight.
const BEAT: u64 = 2;
/// A hook slows down by itself. This much more speed takes it as far in a beat as it should go.
const DRAG: f64 = 1.22;
/// Who has fought so often gets no more hints.
const LEARNT: u32 = 3;

/// A fish that is on the hook.
struct Battle {
    fight: Fight,
    fish: usize,
    cm: u16,
    /// What is seen of it, and how far below the hook it swims.
    mob: Option<i32>,
    depth: f64,
    /// Until when the last click reels.
    reels: u64,
    /// When it was clicked last, so that one click that is told twice counts once.
    bars: [(String, i32, i32); 2],
    /// Which way it swims, as an entity's yaw.
    way: f32,
    bait: bool,
}

/// A hook that is out.
struct Line {
    bobber: i32,
    hand: Hand,
    /// For how many ticks it has floated quietly.
    calm: u32,
    /// Until when a fish can be hooked.
    bites: Option<u64>,
    /// The bait on the hook.
    bait: Option<Bait>,
    /// What comes up when the game reels in now.
    plan: Option<(usize, u16, bool)>,
    battle: Option<Box<Battle>>,
}

pub struct Creel {
    rules: Config,
    rng: Rng,
    logs: HashMap<String, Log>,
    records: Records,
    /// By the player's id.
    lines: HashMap<i32, Line>,
    /// Until when the rod stays still after a fight: whoever still clicks doesn't mean to cast.
    still: HashMap<i32, u64>,
    task: Option<u32>,
    /// How often the timer has come. What happens every so many ticks goes by this: on a slow server the clock's ticks jump.
    step: u64,
    panels: Panels,
    /// What each card and button on a player's screen does, and which page it is.
    open: HashMap<i32, (Page, Vec<Act>, Vec<Act>)>,
    season: u8,
    /// The biomes that have seasons.
    seasonal: HashSet<String>,
}

/// Gives a player an item, or drops it at their feet.
fn hand(p: &Player, s: &ItemStack) {
    if p.give_stack(s).is_err() {
        let _ = server::drop_item(s, p.location);
    }
}

fn id_of(block: &str) -> &str {
    block.split('[').next().unwrap_or(block)
}

fn is_water(block: &str) -> bool {
    id_of(block) == "minecraft:water" || block.contains("waterlogged=true") || matches!(id_of(block), "minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:seagrass" | "minecraft:tall_seagrass")
}

/// An angle between -180 and 180.
fn turned(degrees: f64) -> f64 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// How a caught fish comes: its item, which says more of a fine one.
fn stack(f: &Fish, cm: u16, who: &str) -> ItemStack {
    let s = ItemStack::new(&f.item(), 1);
    if !f.is_trophy(cm) {
        return s;
    }
    s.named(&format!("{}Trophy {}", f.rarity.color(), f.name)).lore(&format!("§7{}, {}", length(cm), weight(f.weight(cm)))).lore(&format!("§8Landed by {who}"))
}

fn gift(id: &str) -> ItemStack {
    if id != ROD {
        return ItemStack::new(id, 1);
    }
    let s = ItemStack::new(ROD, 1).named("§6The Last Cast").lore("§7For who has caught them all");
    [("lure", 3), ("luck_of_the_sea", 3), ("unbreaking", 3), ("mending", 1)].iter().fold(s, |s, (e, n)| s.enchant(&format!("minecraft:{e}"), *n))
}

impl Plugin for Creel {
    fn info(info: PluginInfo) -> PluginInfo {
        // (Skills and the like find their own in a catch first.)
        info.named("Creel").asked_last()
    }

    fn content() -> Content {
        crate::content::content()
    }

    fn enable() -> Result<Creel, String> {
        let rules = Config::load()?;
        permission::declare(ADMIN, "Give Creel's fish, bait and tackle, and read its settings again", 2)?;
        Command::new("fish").description("Your log of all the fish you caught").usage("/fish [tackle | records | give <item> [player] | hook <fish> | log <fish|all> | reload]").register()?;
        server::hear_with("on_interact", &[ROD, "creel:*"])?;
        server::hear_on("on_block_break", &["#minecraft:dirt"])?;
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        server::publish("testbench:test", LOOK_TEST);
        server::publish("seasons:ask", "");
        Ok(Creel {
            rules,
            rng,
            logs: HashMap::new(),
            records: storage::get("records").map_or_else(Records::default, |r| Records::read(&r)),
            lines: HashMap::new(),
            still: HashMap::new(),
            task: None,
            step: 0,
            panels: Panels::default(),
            open: HashMap::new(),
            season: 0,
            seasonal: HashSet::new(),
        })
    }

    fn disable(&mut self) {
        for id in self.lines.keys().copied().collect::<Vec<_>>() {
            self.let_go(id);
        }
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.let_go(player.id);
        self.still.remove(&player.id);
        self.logs.remove(&player.uuid);
        self.panels.forget(player.id);
        self.open.remove(&player.id);
        Outcome::Allow
    }

    // ---------- the hook ----------

    fn on_launch(&mut self, projectile: Entity, shooter: Entity) -> Outcome {
        if projectile.kind == "minecraft:fishing_bobber" && shooter.is_player() {
            self.let_go(shooter.id);
            let main = server::get_player(shooter.id).and_then(|p| p.held_item).is_some_and(|i| i.id == ROD);
            let hand = if main { Hand::MainHand } else { Hand::OffHand };
            self.lines.insert(shooter.id, Line { bobber: projectile.id, hand, calm: 0, bites: None, bait: None, plan: None, battle: None });
            self.task.get_or_insert_with(|| server::schedule(1, 1));
        }
        Outcome::Allow
    }

    fn on_fish_wait(&mut self, player: Player, _at: Location, ticks: u32) -> FishWaitOutcome {
        let Some(line) = self.lines.get(&player.id) else { return FishWaitOutcome::Allow };
        if line.battle.is_some() {
            // No other fish comes near.
            return FishWaitOutcome::Change(1_000_000);
        }
        let bait = self.bait_of(&player);
        let share = self.rules.bites.wait * if bait.is_some() { 1.0 - self.rules.bites.bait } else { 1.0 };
        if let Some(line) = self.lines.get_mut(&player.id) {
            line.bait = bait;
        }
        if share == 1.0 { FishWaitOutcome::Allow } else { FishWaitOutcome::Change(((ticks as f64 * share) as u32).max(1)) }
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, _block: Option<BlockPos>) -> Outcome {
        let Some(item) = item else { return Outcome::Allow };
        if item.id != ROD {
            return self.uses(&player, &item.id);
        }
        let now = server::current_tick();
        if let Some(until) = self.still.get(&player.id) {
            if now < *until {
                return Outcome::Cancel;
            }
            self.still.remove(&player.id);
        }
        let Some(line) = self.lines.get_mut(&player.id).filter(|l| l.hand == hand) else { return Outcome::Allow };
        if let Some(b) = &mut line.battle {
            if player.sneaking {
                player.send_action_bar("§7You cut the line.");
                // (The rod takes the hook in by itself now.)
                self.let_go(player.id);
                return Outcome::Allow;
            }
            b.reels = now + (CLICK * 20.0) as u64;
            return Outcome::Cancel;
        }
        if line.bites.is_none_or(|until| now > until) {
            return Outcome::Allow;
        }
        if self.hooks(&player) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_fish(&mut self, player: Player, at: Location, item: ItemStack) -> FishOutcome {
        let line = self.lines.remove(&player.id);
        let games = FISH.iter().any(|f| f.is_games() && f.item() == item.id);
        // Treasure, junk, and what other plugins put on the hook.
        if !games {
            return FishOutcome::Allow;
        }
        let plan = line.and_then(|l| l.plan).or_else(|| {
            // It bit, and nobody saw it here: a small one.
            let spot = Spot { open: false, ..self.spot(&at) };
            let i = (0..8).filter_map(|_| fish::pick(&spot, &Odds::default(), &mut self.rng)).min_by_key(|i| FISH[*i].power)?;
            Some((i, fish::size(&FISH[i], false, &mut self.rng), false))
        });
        let Some((i, cm, bait)) = plan else { return FishOutcome::Allow };
        self.enters(&player, i, cm, false, bait);
        self.tell_others(&player, &at, i, cm, false);
        FishOutcome::Replace(stack(&FISH[i], cm, &player.name))
    }

    fn on_interact_entity(&mut self, _player: Player, entity: Entity, _hand: Hand) -> Outcome {
        // (A bucket would take the fish off the hook.)
        Outcome::allow_if(!self.lines.values().any(|l| l.battle.as_ref().is_some_and(|b| b.mob == Some(entity.id))))
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let now = server::current_tick();
        self.step += 1;
        for id in self.lines.keys().copied().collect::<Vec<_>>() {
            let Some(line) = self.lines.get_mut(&id) else { continue };
            if line.battle.is_some() {
                if self.step % BEAT == 0 {
                    self.beat(id, now);
                }
                continue;
            }
            let Some(v) = server::velocity(line.bobber) else {
                self.let_go(id);
                continue;
            };
            if line.calm >= CALM && v.y < TUG {
                line.bites = Some(now + BITE);
                line.calm = 0;
            } else if v.y.abs() < 0.12 && v.x.abs() < 0.05 && v.z.abs() < 0.05 {
                line.calm += 1;
            } else {
                line.calm = 0;
            }
        }
        if self.lines.is_empty()
            && let Some(t) = self.task.take()
        {
            server::cancel_task(t);
        }
        Outcome::Allow
    }

    // ---------- bait ----------

    fn on_block_break(&mut self, player: Player, pos: BlockPos, _block: String) -> Outcome {
        let w = &self.rules.bait;
        if player.game_mode != GameMode::Survival || w.worms <= 0.0 {
            return Outcome::Allow;
        }
        let dice = self.rng.unit();
        if dice < w.worms * w.rain.max(1.0) {
            let chance = w.worms * if server::weather_at(pos.center()).rain > 0.2 { w.rain } else { 1.0 };
            if dice < chance {
                let _ = server::drop_item(&ItemStack::new("creel:worm", 1), pos.center());
            }
        }
        Outcome::Allow
    }

    // ---------- other plugins ----------

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        match topic.as_str() {
            "testbench:tests?" => server::publish("testbench:test", LOOK_TEST),
            "seasons:now" => {
                let said: serde_json::Value = serde_json::from_str(&payload).unwrap_or_default();
                self.season = match said["season"].as_str() {
                    Some("spring") => water::SPRING,
                    Some("summer") => water::SUMMER,
                    Some("autumn") => water::AUTUMN,
                    Some("winter") => water::WINTER,
                    _ => 0,
                };
                self.seasonal = said["biomes"].as_array().into_iter().flatten().filter_map(|b| b.as_str().map(str::to_string)).collect();
            }
            _ => {}
        }
        Outcome::Allow
    }

    fn on_plugin_stop(&mut self, id: String, _why: PluginEnd) -> Outcome {
        if id == "seasons" {
            self.season = 0;
        }
        Outcome::Allow
    }

    // ---------- the log ----------

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            let Some((page, cards, foot)) = self.open.remove(&player.id) else { return Outcome::Allow };
            let act = match press {
                Press::Card(n) => cards.get(n).copied(),
                Press::Foot(n) => foot.get(n).copied(),
                Press::Tab(n) => Some(screens::tab(n)),
                _ => None,
            };
            if let Some(act) = act {
                self.act(&player, act, page);
            }
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let page = match args[..] {
            [] => Some(Page::Chapter(Chapter::Rivers)),
            ["tackle"] => Some(Page::Tackle),
            ["records"] => Some(Page::Records),
            _ => None,
        };
        if let Some(page) = page {
            match sender.player() {
                Some(p) => self.show(p, page),
                None => server::reply("Only players have a log."),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou may only look into your log: /fish");
            return Outcome::Allow;
        }
        match args[..] {
            ["give", what] | ["give", what, _] => {
                let whom = match args.get(2) {
                    Some(n) => server::online_players().into_iter().find(|p| p.name.eq_ignore_ascii_case(n)),
                    None => sender.player().cloned(),
                };
                match whom {
                    _ if !things().any(|g| g == what) => server::reply("§cThere is no such thing. Tab lists them."),
                    Some(p) => {
                        hand(&p, &ItemStack::new(&format!("{ID}:{what}"), 1));
                        server::reply(&format!("{} has it now.", p.name));
                    }
                    None => server::reply("§cNobody of that name is here."),
                }
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.rules = c;
                    server::reply("Read config.toml again.");
                }
                Err(e) => server::reply(&format!("§cNothing changed: {e}")),
            },
            // For tests: what is fought next.
            ["hook", id] | ["hook", id, _] => match (sender.player(), fish::index(id)) {
                (Some(p), Some(i)) if self.lines.contains_key(&p.id) => {
                    let p = p.clone();
                    let cm = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(FISH[i].size.1);
                    self.starts(&p, i, cm, false);
                }
                (Some(_), Some(_)) => server::reply("§cCast your rod first."),
                _ => server::reply("§cThere is no such fish. Tab lists them."),
            },
            ["log", id] => {
                let all: Vec<usize> = if id == "all" { (0..FISH.len()).collect() } else { fish::index(id).into_iter().collect() };
                match sender.player() {
                    Some(p) if !all.is_empty() => {
                        for i in &all {
                            let cm = fish::size(&FISH[*i], false, &mut self.rng);
                            self.log(p).add(*i, cm);
                        }
                        self.save(p);
                        server::reply("It is in your log now. (Records and gifts come with what you catch.)");
                    }
                    _ => server::reply("§cThere is no such fish. Tab lists them."),
                }
            }
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let names = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (all, last) = match args[..] {
            [last] if admin => (names(&["tackle", "records", "give", "hook", "log", "reload"]), last),
            [last] => (names(&["tackle", "records"]), last),
            ["give", last] if admin => (things().map(str::to_string).collect(), last),
            ["hook", last] if admin => (FISH.iter().map(|f| f.id.to_string()).collect(), last),
            ["log", last] if admin => (FISH.iter().map(|f| f.id.to_string()).chain(["all".to_string()]).collect(), last),
            ["give", _, last] if admin => (server::online_players().into_iter().map(|p| p.name).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).collect())
    }
}

/// Everything `/fish give` knows.
fn things() -> impl Iterator<Item = &'static str> {
    crate::art::ART.iter().map(|a| a.0).filter(|n| UNKNOWN.strip_prefix("creel:") != Some(*n))
}

impl Creel {
    fn log(&mut self, p: &Player) -> &mut Log {
        self.logs.entry(p.uuid.clone()).or_insert_with(|| storage::get(&format!("log-{}", p.uuid)).map_or_else(Log::default, |l| Log::read(&l)))
    }

    fn save(&mut self, p: &Player) {
        if let Some(l) = self.logs.get(&p.uuid)
            && let Err(e) = storage::set(&format!("log-{}", p.uuid), l.write())
        {
            warn!("the log of {} is not kept: {e}", p.name);
        }
    }

    /// The bait they would use now.
    fn bait_of(&mut self, p: &Player) -> Option<Bait> {
        match self.log(p).bait {
            Choice::None => None,
            Choice::Only(b) => (server::count_items(p.id, &format!("{ID}:{}", b.id())) > 0).then_some(b),
            Choice::First => server::inventory(p.id).iter().flatten().find_map(|i| Bait::of(&i.id)),
        }
    }

    /// What the water is like where a hook lies.
    fn spot(&self, at: &Location) -> Spot {
        let mut pos = at.block();
        if !is_water(&server::get_block(pos)) && is_water(&server::get_block(pos.offset(0, -1, 0))) {
            pos = pos.offset(0, -1, 0);
        }
        let biome = server::biome(pos);
        let dimension = pos.dimension.info().map_or_else(String::new, |d| d.id);
        let roofed = server::light(pos.offset(0, 1, 0)).is_some_and(|l| l.sky < 4);
        let mut s = Spot::new(&dimension, &biome, pos.y, roofed);
        // All rivers are called the same: the land beside one says how warm it is.
        if s.water == RIVER && s.climate == MILD {
            let beside = [(40, 0), (-40, 0), (0, 40), (0, -40)].into_iter().map(|(x, z)| pos.offset(x, 0, z)).filter(|b| server::is_loaded(*b));
            if let Some(land) = beside.map(|b| Spot::new(&dimension, &server::biome(b), 62, false)).find(|l| l.water != RIVER && l.climate != MILD) {
                s.climate = land.climate;
            }
        }
        let sky = server::weather_at(*at);
        let around = [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, 2), (2, -2), (-2, -2)];
        let wet = around.iter().flat_map(|(x, z)| [pos.offset(*x, 0, *z), pos.offset(*x, -1, *z)]).filter(|b| is_water(&server::get_block(*b))).count();
        s.open = wet >= if s.water == CAVE { 10 } else { 15 };
        (s.rain, s.thunder) = (sky.rain > 0.2, sky.rain * sky.thunder > 0.5);
        s.time = server::time_of_day();
        // Only a loot table knows the moon.
        s.moon = if s.is_night() && server::roll_loot(FULL_MOON, *at, None, 0.0).is_ok_and(|l| !l.is_empty()) { 0 } else { 1 };
        s.season = if self.seasonal.contains(&biome) { self.season } else { 0 };
        s
    }

    /// They strike while a fish bites. Whether there is a fight now.
    fn hooks(&mut self, p: &Player) -> bool {
        let Some(line) = self.lines.get(&p.id) else { return false };
        let (bobber, bait, hand) = (line.bobber, line.bait, line.hand);
        let Some(at) = server::get_entity(bobber).map(|e| e.location) else { return false };
        // It may be gone by now, traded or eaten by another fish.
        let bait = bait.filter(|b| server::count_items(p.id, &format!("{ID}:{}", b.id())) > 0);
        let golden = gear::is_lucky(&self.log(p).fitted);
        let potion = server::effects(p.id).iter().find(|e| e.id == "minecraft:luck").map_or(0, |e| e.amplifier + 1);
        let rod = match hand {
            Hand::MainHand => p.held_item.clone(),
            Hand::OffHand => server::inventory(p.id).get(40).cloned().flatten(),
        };
        let luck = potion + golden as u8 + rod.map_or(0, |r| r.enchantment("minecraft:luck_of_the_sea"));
        let spot = self.spot(&at);
        let Some(i) = fish::pick(&spot, &Odds { bait, luck }, &mut self.rng) else { return false };
        let f = &FISH[i];
        let cm = fish::size(f, golden || bait == Some(Bait::Spinner), &mut self.rng);
        if let Some(b) = bait
            && p.game_mode != GameMode::Creative
        {
            server::take_item(p.id, &format!("{ID}:{}", b.id()), 1);
        }
        if f.power > 1 && self.rules.fight.on {
            self.starts(p, i, cm, bait.is_some());
            return true;
        }
        if let Some(line) = self.lines.get_mut(&p.id) {
            line.plan = Some((i, cm, bait.is_some()));
        }
        false
    }

    fn starts(&mut self, p: &Player, i: usize, cm: u16, bait: bool) {
        let f = &FISH[i];
        let hard = self.rules.fight.strength;
        let log = self.log(p);
        let (tackle, fights) = (gear::tackle(&log.fitted), log.fights);
        log.fights += 1;
        self.save(p);
        let Some(line) = self.lines.get(&p.id) else { return };
        let Some(at) = server::get_entity(line.bobber).map(|e| e.location) else { return };
        // A large one of its kind is a little stronger.
        let large = (cm - f.size.0.min(cm)) as f64 / (f.size.1 - f.size.0) as f64;
        let power = ((f.power as f64 + large - 0.3) * hard).round().clamp(1.0, 10.0) as u8;
        let (mob, depth) = body(f, cm, &at);
        let battle = Battle {
            fight: Fight::new(power, f.style, tackle, &mut self.rng),
            fish: i,
            cm,
            mob,
            depth,
            reels: 0,
            bars: Default::default(),
            way: 0.0,
            bait,
        };
        if let Some(line) = self.lines.get_mut(&p.id) {
            line.battle = Some(Box::new(battle));
            fighting(p.id, true);
        }
        server::play_sound("minecraft:entity.fishing_bobber.splash", at, 0.6, 0.7, None);
        let _ = server::swing_arm(p.id, self.lines[&p.id].hand);
        if fights < LEARNT {
            p.send_message("§bA strong one!§7 Click to reel it in, but stop when the line gets red. While it runs to a side, look to the other side to tire it. Sneak and click to cut the line.");
        }
    }

    /// A step of the fight.
    fn beat(&mut self, id: i32, now: u64) {
        let step = self.step;
        let Some(line) = self.lines.get_mut(&id) else { return };
        let Some(b) = &mut line.battle else { return };
        let (Some(p), Some(hook)) = (server::get_player(id), server::get_entity(line.bobber)) else {
            if let Some(p) = server::get_player(id) {
                p.send_action_bar("§7It got away.");
            }
            return self.let_go(id);
        };
        let at = hook.location;
        let (dx, dz) = (at.x - p.location.x, at.z - p.location.z);
        let distance = dx.hypot(dz);
        let (ax, az) = if distance > 0.01 { (dx / distance, dz / distance) } else { (0.0, 1.0) };
        let aside = turned(p.location.yaw as f64 - (-dx).atan2(dz).to_degrees());
        let reeling = now < b.reels;
        let (pull, end) = b.fight.step(Hands { reeling, aside, distance }, &mut self.rng);
        if let Some(end) = end {
            return self.ends(&p, end, at);
        }
        // Blocks a tick. To the right of who looks along (ax, az) is (-az, ax).
        let (vx, vz) = ((ax * pull.away - az * pull.right) / 20.0, (az * pull.away + ax * pull.right) / 20.0);
        let vy = server::velocity(line.bobber).map_or(0.0, |v| v.y);
        server::set_velocity(line.bobber, Vec3::new(vx * DRAG, vy, vz * DRAG));
        if vx.hypot(vz) > 0.02 {
            // A tired one is pulled by its mouth, so it always looks where it goes.
            b.way = (-vx).atan2(vz).to_degrees() as f32;
        }
        let high = if b.fight.phase == Phase::Leap { b.fight.leap() * 1.7 } else { 0.0 };
        if let Some(mob) = b.mob {
            let to = Location { x: at.x + vx * 2.0, y: at.y - b.depth + high, z: at.z + vz * 2.0, yaw: b.way, pitch: 0.0, ..at };
            server::teleport(mob, to);
        }
        let splashes = matches!(b.fight.phase, Phase::Run(_)) && step % 6 == 0 || high > 0.0 && step % 4 == 0;
        if splashes {
            let _ = server::spawn_particle("minecraft:splash", at.offset(0.0, 0.2, 0.0), 8, Vec3::new(0.3, 0.1, 0.3), 0.1, None);
        }
        if b.fight.just_leapt() {
            server::play_sound("minecraft:entity.fish.swim", at, 0.9, 0.7, None);
            server::play_sound("minecraft:entity.fishing_bobber.splash", at, 0.5, 1.1, None);
        }
        if reeling && step % 4 == 0 {
            server::play_sound("minecraft:block.tripwire.click_on", p.location, 0.25, (0.8 + b.fight.tension * 0.9) as f32, Some(id));
        } else if b.fight.is_tight() && step % 8 == 0 {
            server::play_sound("minecraft:block.note_block.hat", p.location, 0.5, 1.8, Some(id));
        }

        // What they read.
        let f = &FISH[b.fish];
        let (words, color) = says(&b.fight, reeling);
        let known = self.logs.get(&p.uuid).is_some_and(|l| l.fish.contains_key(&b.fish));
        let name = if known { format!("{}{}", f.rarity.color(), f.name) } else { "§7Something unknown".to_string() };
        let line = (b.fight.tension.min(1.0) * 25.0) as i32;
        // Bedrock's screen has room for one bar, so there the words say the rest.
        let bars = if p.edition == Edition::Bedrock {
            let left = ((b.fight.strength * 10.0).ceil() * 10.0) as i32;
            vec![(format!("{words}§7 | {name}§7, {distance:.0} m, §b{left}%"), line, color)]
        } else {
            vec![(words.to_string(), line, color), (format!("{name}§7, {distance:.0} m away"), (b.fight.strength * 40.0).ceil() as i32, BarColor::Blue)]
        };
        for (k, (title, full, color)) in bars.into_iter().enumerate() {
            let is = (title, full, color as i32);
            if b.bars[k] != is {
                let parts = if k == 0 { 25.0 } else { 40.0 };
                p.set_boss_bar(BARS[k], &BossBar::new(&is.0, is.1 as f32 / parts).color(color));
                b.bars[k] = is;
            }
        }
    }

    fn ends(&mut self, p: &Player, end: End, at: Location) {
        let Some(line) = self.lines.get_mut(&p.id) else { return };
        let (bobber, hand_) = (line.bobber, line.hand);
        let Some(b) = line.battle.take() else { return };
        fighting(p.id, false);
        self.still.insert(p.id, server::current_tick() + STILL);
        if let Some(m) = b.mob {
            server::remove_entity(m);
        }
        self.let_go(p.id);
        server::remove_entity(bobber);
        let f = &FISH[b.fish];
        if end != End::Landed {
            p.send_action_bar(match end {
                End::Snapped => "§cThe line snapped! Stop reeling when it gets red.",
                End::Off => "§eThe hook came off. Keep the line a little tight.",
                _ => "§eIt took all of your line.",
            });
            server::play_sound(if end == End::Snapped { "minecraft:entity.item.break" } else { "minecraft:entity.fishing_bobber.retrieve" }, p.location, 0.7, 1.2, None);
            return;
        }
        let _ = server::wear_item(p.id, hand_, 1 + f.power as u16 / 3);
        self.throws(p, &at, stack(f, b.cm, &p.name));
        let open = self.spot(&at).open;
        if open && self.rng.chance(self.rules.bites.treasure) {
            let luck = gear::is_lucky(&self.log(p).fitted) as u8 as f32;
            for s in server::roll_loot("minecraft:gameplay/fishing/treasure", at, Some(p.id), luck).unwrap_or_default() {
                self.throws(p, &at, s);
            }
            p.send_message("§aSomething else hung on the line!");
        }
        server::give_experience(p.id, 2 + f.power as i32);
        server::play_sound("minecraft:entity.fishing_bobber.retrieve", p.location, 0.8, 0.8, None);
        server::play_sound("minecraft:entity.fishing_bobber.splash", at, 0.5, 0.9, None);
        let _ = p.set_statistic("custom", "fish_caught", p.statistic("custom", "fish_caught") + 1);
        // The game's own advancement for a fish on a rod has a step for each of its four.
        if let Ok(a) = p.advancement("minecraft:husbandry/fishy_business")
            && let Some(step) = a.lacks.first()
        {
            let _ = p.grant_step("minecraft:husbandry/fishy_business", step);
        }
        self.enters(p, b.fish, b.cm, true, b.bait);
        self.tell_others(p, &at, b.fish, b.cm, true);
    }

    /// An item flies from the water to who caught it. (The game's own throw falls short from as near
    /// as a fight ends.)
    fn throws(&self, p: &Player, from: &Location, s: ItemStack) {
        let v = throw(p.location.x - from.x, p.location.y + 0.5 - from.y, p.location.z - from.z);
        match server::drop_item(&s, *from) {
            Ok(i) => server::set_velocity(i, v),
            Err(e) => warn!("{} has no place in the world: {e}", s.id),
        }
    }

    /// Into the log, with all that comes of it.
    fn enters(&mut self, p: &Player, i: usize, cm: u16, fought: bool, bait: bool) {
        let f = &FISH[i];
        let log = self.log(p);
        let news = log.add(i, cm);
        let gifts = log.due();
        let (log, had) = (log.clone(), log.gifts - gifts.len());
        self.save(p);
        let size = format!("{}{}§7, {}, {}", f.rarity.color(), f.name, length(cm), weight(f.weight(cm)));
        let more = match () {
            _ if f.is_trophy(cm) => " §6Trophy!",
            _ if news.longer => " §eYour longest!",
            _ => "",
        };
        p.send_action_bar(&format!("{size}{more}"));
        if news.first {
            let _ = p.show_toast(&Toast::new(&format!("New fish: {}", f.name)).message(&format!("{} of {} kinds in your log", log.kinds(), FISH.len())).icon(&f.item()));
            p.play_sound("minecraft:entity.experience_orb.pickup");
        }
        advancements::caught(p, &log, &news, i, cm, fought, bait);
        for (k, g) in gifts.iter().enumerate() {
            hand(p, &gift(g));
            p.send_message(&format!("§b{} kinds of fish in your log!§7 This is for you: §f{}", GIFTS[had + k].0, PARTS.iter().find(|x| g.ends_with(x.id)).map_or("The Last Cast", |x| x.name)));
        }
        let first = self.records.of(i).is_none();
        let beaten = self.records.add(i, cm, &p.name);
        if first || beaten.is_some() {
            if let Err(e) = storage::set("records", self.records.write()) {
                warn!("the records are not kept: {e}");
            }
            if let Some((was, who)) = beaten.filter(|_| self.rules.records.announce && f.power > 1) {
                let who = if who == p.name { "their own".to_string() } else { format!("{who}'s") };
                server::broadcast(&format!("§b{}§7 landed the longest {} of this server: §f{}§7, over {who} {}", p.name, f.name, length(cm), length(was)));
            }
        }
    }

    /// `creel:caught`, for whoever counts fish: `<uuid> <fish> <cm> <strength> <fought|plain> <x> <y> <z> <dimension>`.
    fn tell_others(&self, p: &Player, at: &Location, i: usize, cm: u16, fought: bool) {
        let f = &FISH[i];
        let pos = at.block();
        let dimension = pos.dimension.info().map_or_else(String::new, |d| d.id);
        server::publish("creel:caught", &format!("{} {} {cm} {} {} {} {} {} {dimension}", p.uuid, f.item(), f.power, if fought { "fought" } else { "plain" }, pos.x, pos.y, pos.z));
    }

    /// The hook is in again, or gone: nothing of a fight stays behind.
    fn let_go(&mut self, id: i32) {
        let Some(line) = self.lines.remove(&id) else { return };
        if let Some(b) = line.battle {
            fighting(id, false);
            if let Some(m) = b.mob {
                server::remove_entity(m);
            }
        }
        if let Some(p) = server::get_player(id) {
            BARS.iter().for_each(|b| p.remove_boss_bar(b));
        }
    }

    // ---------- things in the hand ----------

    fn uses(&mut self, p: &Player, item: &str) -> Outcome {
        if item == LOG {
            self.show(p, Page::Chapter(Chapter::Rivers));
        } else if let Some(b) = Bait::of(item) {
            self.chooses(p, Choice::Only(b));
        } else if let Some(i) = gear::part_of(item) {
            self.fits(p, i);
        } else {
            return Outcome::Allow;
        }
        Outcome::Cancel
    }

    fn chooses(&mut self, p: &Player, c: Choice) {
        self.log(p).bait = c;
        self.save(p);
        // What is on the hook that is out changes as well.
        let bait = self.bait_of(p);
        if let Some(l) = self.lines.get_mut(&p.id) {
            l.bait = bait;
        }
        p.send_action_bar(&format!("§7{}", screens::bait_words(c)));
    }

    fn fits(&mut self, p: &Player, i: usize) {
        let part = &PARTS[i];
        let id = format!("{ID}:{}", part.id);
        let was = self.log(p).fitted[part.place as usize];
        if was == Some(i) {
            p.send_action_bar(&format!("§7Your tackle has a {} already", part.name));
            return;
        }
        if p.game_mode != GameMode::Creative && server::take_item(p.id, &id, 1) == 0 {
            return;
        }
        self.log(p).fitted[part.place as usize] = Some(i);
        self.save(p);
        if let Some(w) = was {
            hand(p, &ItemStack::new(&format!("{ID}:{}", PARTS[w].id), 1));
        }
        p.play_sound("minecraft:item.armor.equip_iron");
        p.send_action_bar(&format!("§aFitted: {}§7. {}", part.name, part.about));
        if self.log(p).fitted.iter().all(Option::is_some) {
            advancements::give(p, "tackle");
        }
    }

    fn takes_off(&mut self, p: &Player, place: Place) {
        if let Some(w) = self.log(p).fitted[place as usize].take() {
            self.save(p);
            hand(p, &ItemStack::new(&format!("{ID}:{}", PARTS[w].id), 1));
            p.play_sound("minecraft:item.armor.equip_leather");
        }
    }

    // ---------- the log ----------

    fn show(&mut self, p: &Player, page: Page) {
        self.log(p);
        let items = server::inventory(p.id);
        let carries = |id: &str| items.iter().flatten().filter(|i| i.id == id).map(|i| i.count as u32).sum();
        let Shown { panel, cards, foot } = screens::show(&Viewer { log: &self.logs[&p.uuid], records: &self.records, carries: &carries }, page);
        match self.panels.show(p, panel) {
            Ok(()) => drop(self.open.insert(p.id, (page, cards, foot))),
            Err(e) => warn!("the log cannot open for {}: {e}", p.name),
        }
    }

    fn act(&mut self, p: &Player, act: Act, page: Page) {
        let page = match act {
            Act::Go(page) => page,
            Act::Off(place) => {
                self.takes_off(p, place);
                page
            }
            Act::Fit(i) => {
                self.fits(p, i);
                page
            }
            Act::Bait(c) => {
                self.chooses(p, c);
                page
            }
            // The same page again: a Bedrock form is gone after a click.
            Act::Nothing => page,
        };
        self.show(p, page);
    }
}

/// How fast an item has to start to be that far away after `FLIGHT` ticks: it falls by 0.04 more each
/// tick, and keeps 0.98 of its speed.
fn throw(dx: f64, dy: f64, dz: f64) -> Vec3 {
    const FLIGHT: i32 = 14;
    let way = (1.0 - 0.98f64.powi(FLIGHT)) / 0.02;
    let (mut speed, mut fallen) = (0.0, 0.0);
    for _ in 0..FLIGHT {
        speed -= 0.04;
        fallen -= speed;
        speed *= 0.98;
    }
    Vec3::new(dx / way, (dy + fallen) / way, dz / way)
}

/// The fish one sees under the hook.
fn body(f: &Fish, cm: u16, at: &Location) -> (Option<i32>, f64) {
    // How long and how high the game's own are, in centimetres and blocks.
    let (kind, more, long, high) = match f.body {
        Body::Cod => ("cod", String::new(), 60.0, 0.3),
        Body::Salmon => ("salmon", String::new(), 80.0, 0.4),
        Body::Puffer => ("pufferfish", String::new(), 40.0, 0.35),
        Body::Tropical(shape, pattern, base, mark) => ("tropical_fish", format!(",Variant:{}", shape as i32 | (pattern as i32) << 8 | (base as i32) << 16 | (mark as i32) << 24), 50.0, 0.4),
    };
    let scale = (cm as f64 / long).clamp(0.6, 3.0);
    // Its back stays just under the water.
    let depth = high * scale + 0.3;
    let data = format!("{{NoAI:1b,Silent:1b,Invulnerable:1b,PersistenceRequired:1b{more}}}");
    let mob = server::spawn_entity(&format!("minecraft:{kind}"), at.offset(0.0, -depth, 0.0), Some(&data)).map_err(|e| warn!("no {kind} can be seen: {e}")).ok();
    if let Some(id) = mob {
        let _ = server::set_saved(id, false);
        let _ = server::set_attribute(id, "minecraft:scale", scale);
    }
    (mob, depth)
}

/// What the angler should do now, and the colour of the line.
fn says(f: &Fight, reeling: bool) -> (&'static str, BarColor) {
    let color = if f.is_tight() {
        BarColor::Red
    } else if f.is_slack() || f.tension > 0.6 {
        BarColor::Yellow
    } else {
        BarColor::Green
    };
    let words = match f.phase {
        _ if f.is_tight() && reeling => "§cThe line is too tight! Stop reeling",
        _ if f.is_slack() => "§eThe line is slack. Reel in",
        Phase::Spent => "§aIt is tired out. Bring it in",
        Phase::Leap => "§bIt leaps! Wait",
        Phase::Run(0) => "§eIt swims away. Let it go",
        Phase::Run(_) if f.countered => "§aGood! Keep looking this way",
        Phase::Run(w) if w > 0 => "§eIt runs to the right. Look left!",
        Phase::Run(_) => "§eIt runs to the left. Look right!",
        Phase::Rest => "§aIt rests. Reel in!",
    };
    (words, color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::BAITS;

    #[test]
    fn angles_turn_round() {
        assert_eq!((turned(190.0), turned(-190.0), turned(10.0)), (-170.0, 170.0, 10.0));
    }

    #[test]
    fn a_catch_reaches_the_hands() {
        for to in [(2.8, 0.6, 0.0), (-1.0, 5.0, 12.0)] {
            let v = throw(to.0, to.1, to.2);
            let (mut vx, mut vy, mut x, mut y) = (v.x, v.y, 0.0, 0.0);
            for _ in 0..14 {
                vy -= 0.04;
                (x, y) = (x + vx, y + vy);
                (vx, vy) = (vx * 0.98, vy * 0.98);
            }
            assert!((x - to.0).abs() < 0.01 && (y - to.1).abs() < 0.01, "{x} {y}");
        }
    }

    #[test]
    fn a_trophy_says_who_landed_it() {
        let pike = &FISH[fish::index("pike").unwrap()];
        assert_eq!(stack(pike, 60, "Ann").name, None);
        let s = stack(pike, 130, "Ann");
        assert!(s.name.unwrap().ends_with("Trophy Pike") && s.lore[1].ends_with("Ann") && s.lore[0].contains("1.30 m"));
        assert!(gift(ROD).enchantments.len() == 4 && gift("creel:silk_line").enchantments.is_empty());
    }

    #[test]
    fn all_baits_are_things_to_give() {
        assert!(BAITS.iter().all(|b| things().any(|t| t == b.id())));
        assert!(things().all(|t| t != "unknown_fish"));
    }
}
