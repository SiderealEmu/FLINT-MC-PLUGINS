//! The plugin itself: who is online and how far they are, experience and levels, timed
//! abilities, and handing events to the skills.

use crate::config::{self, Config};
use crate::data::{Ability, Perk, Skill, angler_wait, chance};
use crate::items::{self, Tool, tool};
use crate::party::Parties;
use crate::placed::Placed;
use crate::store::{self, Profile};
use crate::util::{Rng, dim_key, unix};
use crate::{combat, content, crafting, fishing, gather, ui};
use flint_plugin::prelude::*;
use flint_plugin::{info, warn};
use std::collections::{HashMap, VecDeque};

/// Ticks a readied tool waits for its first use.
const READY_TICKS: u64 = 80;
/// Ticks between two times that what changed is saved.
const SAVE_EVERY: u64 = 300;

/// Whether somebody who begins or ends to sneak has pressed the button just now, and the ticks in
/// which a second press readies a tool. A key is held down, so its end is no press. On a controller
/// or a touch screen one press begins to sneak and the next one ends it; a touch screen wants two
/// taps for each. (Armsmaster's roll goes by the same.)
fn quick(controls: Controls, sneaking: bool) -> Option<u64> {
    match controls {
        Controls::Keyboard => sneaking.then_some(8),
        Controls::Controller => Some(12),
        Controls::Touch => Some(16),
    }
}

/// Whether sneaking twice is Armsmaster's roll now: it is for whoever holds a direction.
fn rolls(p: &Player) -> bool {
    server::held_keys(p.id).is_some_and(|k| k.forward || k.backward || k.left || k.right) && server::plugins().iter().any(|o| o.id == "armsmaster")
}

/// A player who is here.
pub struct Online {
    pub uuid: String,
    pub name: String,
    pub prof: Profile,
    /// The tool they readied, and until when.
    pub ready: Option<(Tool, u64)>,
    /// The ability that is running, and until when.
    pub active: Option<(Ability, u64)>,
    /// When they were last told an ability is still cooling down.
    told: u64,
    /// Abilities whose cooldown they have not been told is over.
    cooling: Vec<Ability>,
    /// Experience per skill since `window` began (diminishing returns).
    earned: [f64; crate::data::COUNT],
    window: u64,
    /// Experience bars on their screen, and when each goes.
    pub bars: Vec<(Skill, u64)>,
    /// Where they landed lately: the same fall over and over teaches nothing.
    pub landings: VecDeque<BlockPos>,
    /// Where they fished lately.
    pub casts: VecDeque<BlockPos>,
    /// When they last pressed to sneak, for the double sneak that readies a Bedrock player's tool; 0 after a second quick press.
    sneaked: u64,
    /// Gear waiting for a second click before it is taken apart.
    pub salvage: Option<(String, u64)>,
    pub party_chat: bool,
}

pub struct Skills {
    pub cfg: Config,
    pub rng: Rng,
    pub now: u64,
    pub players: HashMap<i32, Online>,
    pub placed: Placed,
    pub parties: Parties,
    /// `/xprate`: experience times this for now.
    pub event_rate: Option<f64>,
    pub gather: gather::State,
    pub combat: combat::State,
    pub crafting: crafting::State,
    pub fishing: fishing::State,
    pub ui: ui::State,
    pub screens: crate::screens::Screens,
}

/// Why experience was gained: shared experience is not shared again.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Own,
    Party,
    Command,
}

impl Skills {
    pub fn on_here(&self, d: Dimension) -> bool {
        !self.cfg.worlds_off.iter().any(|w| w.strip_prefix("minecraft:").unwrap_or(w) == dim_key(d))
    }

    /// Whether skills work for this player here and now.
    pub fn plays(&self, p: &Player) -> bool {
        matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && self.on_here(p.location.dimension) && self.players.contains_key(&p.id)
    }

    /// Whether a player may use a skill at all.
    pub fn may(&self, id: i32, s: Skill) -> bool {
        self.cfg.skill_on[s.i()] && server::has_permission(id, &format!("skills.skill.{}", s.key()))
    }

    /// A player's level on the 1 to 100 scale; 0 for a skill they may not use.
    pub fn level(&self, id: i32, s: Skill) -> f32 {
        match self.players.get(&id) {
            Some(_) if self.may(id, s) => self.trained(id, s),
            _ => 0.0,
        }
    }

    /// The same for a skill they are known to be allowed.
    pub fn trained(&self, id: i32, s: Skill) -> f32 {
        self.players.get(&id).map_or(0.0, |o| self.cfg.eff(o.prof.levels[s.i()]))
    }

    pub fn rank(&self, id: i32, perk: Perk) -> usize {
        perk.rank(self.level(id, perk.info().skill))
    }

    /// Whether a perk works this time.
    pub fn roll(&mut self, id: i32, perk: Perk) -> bool {
        let level = self.level(id, perk.info().skill);
        self.roll_at(level, perk)
    }

    /// The same for somebody whose level in its skill is known.
    pub fn roll_at(&mut self, level: f32, perk: Perk) -> bool {
        self.rng.hits(chance(perk, level))
    }

    pub fn active(&self, id: i32, a: Ability) -> bool {
        self.players.get(&id).and_then(|o| o.active).is_some_and(|(x, until)| x == a && until > self.now)
    }

    // ----- experience -----

    /// Gives a player experience they earned (all rates count, and their party shares it).
    pub fn earn(&mut self, p: &Player, s: Skill, xp: f64) {
        if xp <= 0.0 || !self.plays(p) || !self.may(p.id, s) {
            return;
        }
        let xp = xp * self.cfg.rate * self.cfg.skill_rate[s.i()] * self.event_rate.unwrap_or(1.0);
        let near = self.parties.sharers(p, self.cfg.party_range);
        if near.is_empty() {
            return self.gain(p.id, s, xp, Source::Own);
        }
        let each = xp * self.cfg.party_share_bonus / (near.len() + 1) as f64;
        self.gain(p.id, s, each, Source::Own);
        for id in near {
            if self.may(id, s) {
                self.gain(id, s, each, Source::Party);
            }
        }
    }

    /// Adds experience as it is and levels the player up.
    pub fn gain(&mut self, id: i32, s: Skill, mut xp: f64, from: Source) {
        let (now, cfg) = (self.now, &self.cfg);
        let Some(o) = self.players.get_mut(&id) else { return };
        if from != Source::Command && cfg.diminishing {
            if now >= o.window + 12000 {
                (o.window, o.earned) = (now, [0.0; crate::data::COUNT]);
            }
            let over = o.earned[s.i()] / cfg.diminishing_after;
            o.earned[s.i()] += xp;
            if over > 1.0 {
                xp /= over * over;
            }
        }
        let i = s.i();
        let before = o.prof.levels[i];
        let power = o.prof.power();
        o.prof.xp[i] += xp;
        o.prof.dirty = true;
        loop {
            let capped = cfg.cap > 0 && o.prof.levels[i] >= cfg.cap || cfg.power_cap > 0 && o.prof.power() >= cfg.power_cap;
            let need = cfg.needed(o.prof.levels[i]);
            if capped {
                o.prof.xp[i] = o.prof.xp[i].min(need - 1.0).max(0.0);
                break;
            }
            if o.prof.xp[i] < need {
                break;
            }
            o.prof.xp[i] -= need;
            o.prof.levels[i] += 1;
        }
        let after = o.prof.levels[i];
        self.ui_gain(id, s);
        if after > before {
            self.leveled(id, s, before, after, power);
        }
    }

    // ----- abilities -----

    /// Seconds until a player can use an ability again.
    pub fn cooldown_left(&self, id: i32, a: Ability) -> u64 {
        self.players.get(&id).map_or(0, |o| o.prof.cooldowns[a.i()].saturating_sub(unix()))
    }

    pub fn can_use(&self, id: i32, a: Ability) -> bool {
        self.cfg.ability_on[a.i()] && self.rank(id, a.perk()) > 0 && server::has_permission(id, &format!("skills.ability.{}", a.key()))
    }

    pub fn start_cooldown(&mut self, id: i32, a: Ability) {
        let secs = self.cfg.cooldown[a.i()] as u64;
        let Some(o) = self.players.get_mut(&id) else { return };
        if o.prof.god || secs == 0 || !server::has_permission(id, "skills.limits.cooldown") {
            return;
        }
        o.prof.cooldowns[a.i()] = unix() + secs;
        o.prof.dirty = true;
        o.cooling.retain(|x| *x != a);
        o.cooling.push(a);
    }

    /// What a readied tool turns into.
    fn ability_of(t: Tool) -> &'static [Ability] {
        match t {
            Tool::Pickaxe => &[Ability::SuperBreaker],
            Tool::Shovel => &[Ability::GigaDrill],
            Tool::Hoe => &[Ability::GreenTerra],
            Tool::Sword => &[Ability::SerratedStrikes],
            Tool::Axe => &[Ability::TreeFeller, Ability::SkullSplitter],
            Tool::Fist => &[Ability::Berserk],
            _ => &[],
        }
    }

    /// A right-click with a tool readies it for a few seconds.
    pub fn ready(&mut self, p: &Player) {
        let t = tool(p.held_item.as_ref().map(|i| i.id.as_str()));
        let now = self.now;
        let usable: Vec<Ability> = Self::ability_of(t).iter().copied().filter(|a| self.can_use(p.id, *a)).collect();
        let Some(&first) = usable.first() else { return };
        let left = usable.iter().map(|a| self.cooldown_left(p.id, *a)).min().unwrap_or(0);
        let Some(o) = self.players.get_mut(&p.id) else { return };
        if !o.prof.abilities || o.active.is_some_and(|(_, u)| u > now) || o.ready.is_some_and(|(x, u)| x == t && u > now) {
            return;
        }
        if left > 0 {
            if now >= o.told + 60 && o.prof.notices {
                o.told = now;
                p.send_action_bar(&format!("§c{} on cooldown: §e{left}s", first.name()));
            }
            return;
        }
        o.ready = Some((t, now + READY_TICKS));
        if o.prof.notices {
            p.send_action_bar(&format!("§aYou ready your {}...", tool_word(t)));
        }
    }

    /// The first use of a readied tool starts its ability. Whether it is running now.
    pub fn trigger(&mut self, p: &Player, a: Ability) -> bool {
        if self.active(p.id, a) {
            return true;
        }
        let now = self.now;
        let held = tool(p.held_item.as_ref().map(|i| i.id.as_str()));
        if !self.players.get(&p.id).and_then(|o| o.ready).is_some_and(|(t, until)| t == held && until > now) || !Self::ability_of(held).contains(&a) || !self.can_use(p.id, a) {
            return false;
        }
        let left = self.cooldown_left(p.id, a);
        if left > 0 {
            p.send_action_bar(&format!("§c{} on cooldown: §e{left}s", a.name()));
            return false;
        }
        let mut length = a.length(self.level(p.id, a.skill()));
        if self.cfg.max_length > 0 {
            length = length.min(self.cfg.max_length as u64 * 20);
        }
        let Some(o) = self.players.get_mut(&p.id) else { return false };
        o.ready = None;
        // Tree Feller lasts one tree.
        o.active = Some((a, if a == Ability::TreeFeller { now + 2 } else { now + length }));
        if o.prof.notices {
            p.send_message(&format!("§a§l{}!", a.name()));
        }
        server::play_sound("minecraft:block.beacon.activate", p.location, 0.6, 1.6, None);
        self.start_cooldown(p.id, a);
        crate::advancements::used(p, a);
        let secs = (length / 20) as u32 + 1;
        match a {
            Ability::SuperBreaker | Ability::GigaDrill => {
                p.add_effect("minecraft:haste", secs, 2);
            }
            // Soft ground gives way to a berserk fist.
            Ability::Berserk => {
                p.add_effect("minecraft:haste", secs, 9);
            }
            _ => {}
        }
        true
    }

    fn abilities_tick(&mut self) {
        let now = self.now;
        let second = now % 20 == 0;
        for (&id, o) in &mut self.players {
            if let Some((a, until)) = o.active {
                if until <= now {
                    o.active = None;
                    if o.prof.notices && a != Ability::TreeFeller {
                        server::send_message(id, &format!("§7{} is over.", a.name()));
                    }
                }
            }
            if o.ready.is_some_and(|(_, until)| until <= now) {
                o.ready = None;
                if o.prof.notices {
                    server::send_action_bar(id, "§7You lower your guard.");
                }
            }
            if second && !o.cooling.is_empty() {
                let t = unix();
                let cds = o.prof.cooldowns;
                let notices = o.prof.notices;
                o.cooling.retain(|a| {
                    let over = cds[a.i()] <= t;
                    if over && notices {
                        server::send_message(id, &format!("§aYour §e{}§a is ready again.", a.name()));
                    }
                    !over
                });
            }
        }
    }

    // ----- coming and going -----

    fn arrive(&mut self, p: &Player) {
        let prof = match Profile::load(&p.uuid) {
            Ok(found) => found.unwrap_or_default(),
            Err(e) => {
                // Playing on with nothing would overwrite what is there.
                warn!("cannot read {}'s levels, so skills are off for them until they rejoin: {e}", p.name);
                p.send_message("§cYour skills could not be read. Please rejoin; nothing is lost.");
                return;
            }
        };
        let t = unix();
        let cooling = Ability::ALL.into_iter().filter(|a| prof.cooldowns[a.i()] > t).collect();
        let sidebar = prof.sidebar;
        self.players.insert(
            p.id,
            Online {
                uuid: p.uuid.clone(),
                name: p.name.clone(),
                prof,
                ready: None,
                active: None,
                told: 0,
                cooling,
                earned: [0.0; crate::data::COUNT],
                window: self.now,
                bars: Vec::new(),
                landings: VecDeque::new(),
                casts: VecDeque::new(),
                sneaked: 0,
                salvage: None,
                party_chat: false,
            },
        );
        if let Some(o) = self.players.get_mut(&p.id) {
            // So that leaderboards and /inspect know them from the start.
            o.prof.save(&p.uuid, &p.name);
            crate::advancements::levels(p, &self.cfg, &o.prof);
        }
        if sidebar {
            self.show_sidebar(p.id);
        }
    }

    pub fn save_all(&mut self) {
        for o in self.players.values_mut().filter(|o| o.prof.dirty) {
            o.prof.save(&o.uuid, &o.name);
        }
        self.placed.save();
    }

    pub fn reload_config(&mut self) -> Vec<String> {
        let (cfg, problems) = Config::parse(&flint_plugin::config_text(config::DEFAULT));
        for p in &problems {
            warn!("{p}");
        }
        self.cfg = cfg;
        problems
    }

    fn tick(&mut self) {
        self.now += 1;
        self.abilities_tick();
        self.gather_tick();
        self.combat_tick();
        self.fishing_tick();
        if self.now % 10 == 0 {
            self.crafting_tick();
            self.ui_tick();
        }
        // Every quarter minute: a crash costs little. Players take turns, so that a full server
        // does not write them all in one tick.
        let now = self.now;
        for (_, o) in self.players.iter_mut().filter(|(id, o)| o.prof.dirty && (now + id.unsigned_abs() as u64) % SAVE_EVERY == 0) {
            o.prof.save(&o.uuid, &o.name);
        }
        if now % SAVE_EVERY == 0 {
            self.placed.save();
        }
    }
}

pub fn tool_word(t: Tool) -> &'static str {
    match t {
        Tool::Pickaxe => "pickaxe",
        Tool::Axe => "axe",
        Tool::Shovel => "shovel",
        Tool::Hoe => "hoe",
        Tool::Sword => "sword",
        Tool::Fist => "fists",
        _ => "tool",
    }
}

impl Plugin for Skills {
    fn content() -> Content {
        content::content()
    }

    fn enable() -> Result<Skills, String> {
        worlds::tables(&["placed"])?;
        store::open()?;
        crate::commands::register()?;
        let mut s = Skills {
            cfg: Config::default(),
            rng: Rng::new(unix().wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            now: 0,
            players: HashMap::new(),
            placed: Placed::default(),
            parties: Parties::load(),
            event_rate: None,
            gather: Default::default(),
            combat: Default::default(),
            crafting: Default::default(),
            fishing: Default::default(),
            ui: Default::default(),
            screens: Default::default(),
        };
        s.reload_config();
        server::hear_changes(&crate::gather::heard())?;
        // After `/plugins reload` people are here already.
        for p in server::online_players() {
            s.arrive(&p);
        }
        server::schedule(1, 1);
        info!("{} skills ready", Skill::ALL.len());
        Ok(s)
    }

    fn disable(&mut self) {
        self.save_all();
    }

    fn on_join(&mut self, p: Player) -> Outcome {
        self.arrive(&p);
        Outcome::Allow
    }

    fn on_quit(&mut self, p: Player) -> Outcome {
        if let Some(mut o) = self.players.remove(&p.id) {
            o.prof.save(&p.uuid, &p.name);
        }
        self.parties.left(&p.uuid);
        self.fishing.forget(p.id);
        self.ui.forget(p.id);
        self.screens.forget(p.id);
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick();
        Outcome::Allow
    }

    fn on_chat(&mut self, p: Player, message: String) -> ChatOutcome {
        if self.players.get(&p.id).is_some_and(|o| o.party_chat) && self.party_say(&p, &message) {
            return ChatOutcome::Cancel;
        }
        ChatOutcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Outcome {
        self.command(sender, &command, &args)
    }

    fn on_complete(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Option<Vec<String>> {
        Some(self.complete(sender, &command, &args))
    }

    fn on_toggle_sneak(&mut self, p: Player, sneaking: bool) -> Outcome {
        // A Bedrock game says nothing when a tool is used on the air, so there sneaking
        // twice quickly readies it too.
        if p.edition != Edition::Bedrock || !self.plays(&p) {
            return Outcome::Allow;
        }
        let Some(quick) = quick(p.client().map_or(Controls::Keyboard, |c| c.controls), sneaking) else { return Outcome::Allow };
        let now = self.now;
        let Some(o) = self.players.get_mut(&p.id) else { return Outcome::Allow };
        let twice = o.sneaked != 0 && now <= o.sneaked + quick;
        o.sneaked = if twice { 0 } else { now };
        if twice && !rolls(&p) {
            self.ready(&p);
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, p: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if hand != Hand::MainHand || !self.plays(&p) {
            return Outcome::Allow;
        }
        let held = item.as_ref().map(|i| i.id.as_str());
        let t = tool(held);
        let state = block.map(server::get_block);
        if let (Some(at), Some(state)) = (block, &state) {
            if self.crafting_click(&p, item.as_ref(), at, state) || self.gather_click(&p, item.as_ref(), t, at, state) {
                return Outcome::Cancel;
            }
            if t == Tool::FishingRod && self.ice_hole(&p, at, state) {
                return Outcome::Cancel;
            }
        }
        if t == Tool::FishingRod {
            self.reel(&p);
        }
        if self.detonate(&p, t, held) {
            return Outcome::Cancel;
        }
        if p.sneaking && self.call_of_the_wild(&p, item.as_ref()) {
            return Outcome::Cancel;
        }
        if !p.sneaking || t != Tool::Fist {
            if state.as_deref().is_none_or(|s| !items::usable(s)) {
                self.ready(&p);
            }
        }
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, p: Player, e: Entity, hand: Hand) -> Outcome {
        if hand == Hand::MainHand && self.plays(&p) && self.animal_click(&p, &e) {
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, p: Player, pos: BlockPos, block: String) -> Outcome {
        if self.plays(&p) {
            self.broke(&p, pos, &block);
        } else {
            self.placed.take(pos);
        }
        Outcome::Allow
    }

    fn on_block_place(&mut self, _p: Player, pos: BlockPos, block: String, _face: flint_plugin::Direction) -> Outcome {
        if crate::xp::tracked(&block) {
            self.placed.add(pos);
        }
        Outcome::Allow
    }

    fn on_block_change(&mut self, pos: BlockPos, old: String, new: String, cause: BlockCause) -> Outcome {
        self.changed(pos, &old, &new, cause);
        Outcome::Allow
    }

    fn on_piston(&mut self, _pos: BlockPos, direction: Direction, _extending: bool, blocks: Vec<BlockPos>) -> Outcome {
        let step = match direction {
            Direction::Down => (0, -1, 0),
            Direction::Up => (0, 1, 0),
            Direction::North => (0, 0, -1),
            Direction::South => (0, 0, 1),
            Direction::West => (-1, 0, 0),
            Direction::East => (1, 0, 0),
        };
        self.placed.moved(&blocks, step);
        Outcome::Allow
    }

    fn on_chunk_unload(&mut self, chunk: ChunkPos) -> Outcome {
        self.placed.unload(chunk);
        Outcome::Allow
    }

    fn on_consume(&mut self, p: Player, item: ItemStack) -> Outcome {
        if self.plays(&p) {
            self.ate(&p, &item);
        }
        Outcome::Allow
    }

    fn on_damage(&mut self, p: Player, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.player_hurt(&p, amount, &cause, attacker)
    }

    fn on_entity_damage(&mut self, e: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.mob_hurt(&e, amount, &cause, attacker)
    }

    fn on_fish(&mut self, p: Player, at: Location, item: ItemStack) -> FishOutcome {
        match self.caught(&p, at, &item) {
            Some(found) => FishOutcome::Replace(found),
            None => FishOutcome::Allow,
        }
    }

    fn on_fish_wait(&mut self, p: Player, _at: Location, ticks: u32) -> FishWaitOutcome {
        match self.rank(p.id, Perk::MasterAngler) {
            0 => FishWaitOutcome::Allow,
            r if self.plays(&p) && self.may(p.id, Skill::Fishing) => FishWaitOutcome::Change((ticks as f32 * angler_wait(r)) as u32),
            _ => FishWaitOutcome::Allow,
        }
    }

    fn on_entity_death(&mut self, e: Entity, _killer: Option<i32>) -> Outcome {
        self.mob_died(&e);
        Outcome::Allow
    }

    fn on_death(&mut self, p: Player, _message: String) -> Outcome {
        self.player_died(&p);
        Outcome::Allow
    }

    fn on_projectile_hit(&mut self, projectile: Entity, shooter: Option<i32>, hit: ProjectileHit) -> Outcome {
        self.projectile_landed(&projectile, shooter, &hit);
        Outcome::Allow
    }

    fn on_entity_spawn(&mut self, e: Entity) -> Outcome {
        if e.kind == "minecraft:item" {
            self.item_appeared(&e);
        } else if matches!(e.kind.as_str(), "minecraft:arrow" | "minecraft:spectral_arrow") {
            self.arrow_flies(&e);
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, p: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        self.menu_clicked(&p, menu, slot);
        Outcome::Allow
    }

    fn on_menu_close(&mut self, p: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        self.menu_closed(&p, menu);
        Outcome::Allow
    }

    fn on_form_response(&mut self, p: Player, form: u32, response: FormResponse) -> Outcome {
        let Some((form, response)) = panels::filled(&p, form, response) else { return Outcome::Allow };
        self.form_answered(&p, form, response);
        Outcome::Allow
    }

    /// `level` with `<uuid> <skill|total|any>`: the level, all levels together or the best one.
    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        if question != "level" {
            return Reply::Pass;
        }
        let (uuid, what) = details.split_once(' ').unwrap_or((&details, "total"));
        let Some(p) = server::player_by_uuid(uuid) else { return Reply::Refuse("they are not here".into()) };
        let Some(o) = self.players.get(&p.id) else { return Reply::Answer("0".into()) };
        let n = match what {
            "total" => o.prof.power(),
            "any" => o.prof.levels.iter().copied().max().unwrap_or(0),
            s => match Skill::parse(s) {
                Some(s) => o.prof.levels[s.i()],
                None => return Reply::Refuse(format!("there is no skill {s}")),
            },
        };
        Reply::Answer(n.to_string())
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        self.told(&topic, &payload);
        Outcome::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_is_pressed_to_end_sneaking_and_a_key_is_not() {
        assert!(quick(Controls::Keyboard, true).is_some() && quick(Controls::Keyboard, false).is_none());
        for c in [Controls::Controller, Controls::Touch] {
            assert!(quick(c, true).is_some() && quick(c, false).is_some());
        }
    }
}
