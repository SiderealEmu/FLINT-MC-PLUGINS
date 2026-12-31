//! Events and commands.

use crate::arms::{GUNS, HAND_FUSE, Perk, THINGS, gun, thing};
use crate::battery::{Flyer, Spare, Who};
use crate::config::Config;
use crate::crew::{Crew, Stand};
use crate::ordnance::{PIECES, piece};
use crate::rng::Rng;
use crate::smoke::Smoke;
use crate::{ID, advancements, content, own};
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

pub const ADMIN: &str = "powderkeg.admin";
/// On a gun with two barrels that has fired one.
const ONE_LEFT: &str = "§eOne barrel left";
/// What sets a light to things, in a hand.
const LIGHTERS: [&str; 3] = ["powderkeg:linstock", "minecraft:flint_and_steel", "minecraft:fire_charge"];
const LOOK_TEST: &str = include_str!("../testbench/powderkeg.toml");

/// What is to happen at a certain tick.
pub enum Due {
    Keg { pos: BlockPos, by: Option<Who>, row: u32 },
    Trail { pos: BlockPos, by: Option<Who>, row: u32 },
    Tnt { pos: BlockPos },
    /// A gun that was lit fires.
    Fires { pos: BlockPos, by: Option<Who> },
    Rocket { pivot: Location, aim: (f32, f32), by: Option<Who>, spare: Spare, i: u8 },
    /// The block of a gun that is drawn as models shows no more than a speck.
    Bare(BlockPos),
    /// Models that are no longer needed.
    Gone([i32; 2]),
    Rolls(BlockPos),
    Rests(BlockPos),
    /// A sound of loading, if they still are.
    Sound { player: i32, item: String, sound: &'static str },
}

pub struct Powderkeg {
    pub cfg: Config,
    pub rng: Rng,
    pub now: u64,
    task: Option<u32>,
    pub due: Vec<(u64, Due)>,
    pub flying: Vec<Flyer>,
    pub smoke: Smoke,
    /// Smoke bombs that have gone off, and until when they smoke.
    pub clouds: Vec<(Location, u64)>,
    /// What burns already.
    pub lit: HashSet<BlockPos>,
    /// Where our guns stand in the land in play, as Flint tells (`on_followed_blocks`).
    pub guns: HashSet<BlockPos>,
    pub stands: HashMap<BlockPos, Stand>,
    pub crews: HashMap<i32, Crew>,
    pub hears: bool,
    /// When a player last clicked on a gun of a ship: one click can come twice.
    clicked: HashMap<i32, u64>,
}

/// Blocks that do something of their own when they are used.
fn has_a_use(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    let Some(id) = id.strip_prefix("minecraft:") else { return own(block).is_none() };
    ["chest", "barrel", "door", "gate", "button", "lever", "table", "furnace", "smoker", "anvil", "bed", "shulker_box", "hopper", "dispenser", "dropper", "crafter", "stand", "lectern", "grindstone", "loom", "stonecutter", "beacon", "bell", "jukebox", "sign"]
        .iter()
        .any(|w| id.ends_with(w))
}

/// Clicks matter with something of ours or a light in the hand, and with anything at all on a gun. While somebody aims
/// one, every click does (`all`): it is the trigger.
pub fn hear_clicks(all: bool) -> Result<(), String> {
    let guns: Vec<String> = if all { Vec::new() } else { gun_blocks() };
    server::hear_on("on_interact", &guns.iter().map(String::as_str).collect::<Vec<_>>())?;
    let ours = format!("{ID}:*");
    let mut with = vec![ours.as_str()];
    with.extend(LIGHTERS.iter().filter(|l| own(l).is_none()));
    server::hear_with("on_interact", if all { &[] } else { &with })
}

/// The blocks that are guns.
fn gun_blocks() -> Vec<String> {
    PIECES.iter().map(|p| format!("{ID}:{}", p.id)).collect()
}

fn slot_of(p: &Player, hand: Hand) -> u8 {
    if hand == Hand::OffHand { 40 } else { p.held_slot() as u8 }
}

/// The same gun, loaded or empty.
fn swapped(item: &ItemStack, to: &str, one_left: bool) -> ItemStack {
    let mut out = ItemStack { id: to.to_string(), ..item.clone() };
    out.lore.retain(|l| l != ONE_LEFT);
    if one_left {
        out.lore.push(ONE_LEFT.to_string());
    }
    out
}

impl Powderkeg {
    /// The timer runs only while there is something to do.
    pub fn wake(&mut self) {
        if self.task.is_none() {
            self.task = Some(server::schedule(1, 1));
        }
    }

    fn wet(&self, p: &Player) -> bool {
        server::get_fluid(p.eyes().block()).is_some_and(|f| f.id.contains("water"))
    }

    /// A player presses the button with an empty gun: whether they can load it.
    fn loads(&mut self, p: &Player, g: &'static crate::arms::Gun, item: &ItemStack) -> bool {
        let takes = format!("{ID}:{}", g.takes);
        let has = p.game_mode == GameMode::Creative || server::inventory(p.id).iter().flatten().any(|i| i.id == takes);
        let why = if self.wet(p) {
            "§7Not under water: the powder gets wet."
        } else if !has {
            let name = thing(&takes).map_or("", |t| t.name);
            &format!("§7Empty, and you have no {}s.", name.to_lowercase())
        } else {
            server::play_sound("powderkeg:load", p.location, 0.8, 1.0, None);
            let sound = |after: u32, sound: &'static str| (self.now + after as u64, Due::Sound { player: p.id, item: item.id.clone(), sound });
            let more = [sound(g.loads / 4, "powderkeg:ram"), sound(g.loads * 5 / 8, "powderkeg:ram")];
            self.due.extend(more.into_iter().take(if g.loads > 50 { 2 } else { 1 }));
            self.wake();
            return true;
        };
        p.send_action_bar(why);
        server::play_sound("powderkeg:dry", p.location, 0.7, 1.0, None);
        false
    }

    /// They have held the button long enough.
    fn loaded(&mut self, p: &Player, g: &'static crate::arms::Gun, item: &ItemStack, hand: Hand) {
        if p.game_mode != GameMode::Creative && item.enchantment("minecraft:infinity") == 0 && server::take_item(p.id, &format!("{ID}:{}", g.takes), 1) == 0 {
            return;
        }
        let to = g.item(true);
        if let Err(e) = server::set_slot(p.id, slot_of(p, hand), Some(&swapped(item, &to, false))) {
            flint_plugin::warn!("{to} cannot be put into a hand: {e}");
            return;
        }
        // (So that a finger that is still on the button does not fire it at once.)
        let _ = server::set_item_cooldown(p.id, &to, 12);
        server::play_sound("powderkeg:cock", p.location, 0.9, 1.0, None);
    }

    fn pulls(&mut self, p: &Player, g: &'static crate::arms::Gun, item: &ItemStack, hand: Hand, ticks: u32) {
        if self.wet(p) {
            p.send_action_bar("§7Can't fire underwater — powder is wet.");
            server::play_sound("powderkeg:dry", p.location, 0.7, 1.0, None);
            return;
        }
        let one_left = g.perk == Perk::Twice && !item.lore.iter().any(|l| l == ONE_LEFT);
        let to = if one_left { g.item(true) } else { g.item(false) };
        let slot = slot_of(p, hand);
        if let Err(e) = server::set_slot(p.id, slot, Some(&swapped(item, &to, one_left))) {
            flint_plugin::warn!("{to} cannot be put into a hand: {e}");
            return;
        }
        let _ = server::wear_item(p.id, hand, 1);
        let _ = server::set_item_cooldown(p.id, &to, 10);
        self.fires(p, g, item, ticks);
    }

    fn goes(&mut self, d: Due) {
        match d {
            Due::Keg { pos, by, row } => self.keg_goes(pos, by, row),
            Due::Trail { pos, by, row } => self.trail_burns(pos, by, row),
            Due::Tnt { pos } => {
                self.lit.remove(&pos);
                if server::get_block(pos).starts_with("minecraft:tnt") && server::set_block(pos, "minecraft:air").is_ok() {
                    let _ = server::spawn_entity("minecraft:tnt", pos.center().offset(0.0, -0.5, 0.0), Some("{fuse:60s}"));
                    server::play_sound("minecraft:entity.tnt.primed", pos.center(), 1.0, 1.0, None);
                }
            }
            Due::Fires { pos, by } => {
                self.lit.remove(&pos);
                self.shoots(pos, by);
            }
            Due::Rocket { pivot, aim, by, spare, i } => self.rocket_leaves(pivot, aim, by, spare, i),
            Due::Bare(pos) => {
                if self.stands.contains_key(&pos)
                    && let Err(e) = server::set_block_property(pos, "bare", "true")
                {
                    flint_plugin::warn!("a gun is there twice: {e}");
                }
            }
            Due::Gone(ids) => ids.into_iter().for_each(|i| _ = server::remove_entity(i)),
            Due::Rolls(pos) => self.rolls_back(pos),
            Due::Rests(pos) => self.lies_down(pos),
            Due::Sound { player, item, sound } => {
                if let Some(p) = server::get_player(player)
                    && server::item_in_use(player).is_some_and(|u| u.item.id == item)
                {
                    server::play_sound(sound, p.location, 0.8, 1.0, None);
                }
            }
        }
    }

    fn give(sender: &CommandSender, name: &str, count: Option<&str>, whom: Option<&str>) -> Result<String, String> {
        if !names().iter().any(|n| n == name) {
            return Err("Unknown item. Use tab-complete to list valid items.".into());
        }
        let p = match whom {
            Some(n) => server::online_players().into_iter().find(|p| p.name.eq_ignore_ascii_case(n)).ok_or("Player not found.")?,
            None => sender.player().cloned().ok_or("Specify a player: /powderkeg give <item> <count> <player>")?,
        };
        let count: u8 = count.map_or(Ok(1), |c| c.parse().ok().filter(|c| (1..=64).contains(c)).ok_or("Count must be between 1 and 64."))?;
        p.give_stack(&ItemStack::new(&format!("{ID}:{name}"), count))?;
        Ok(format!("Gave {count}x {name} to {}.", p.name))
    }
}

/// All that can be given.
fn names() -> Vec<String> {
    let guns = GUNS.iter().flat_map(|g| [g.id.to_string(), format!("{}_loaded", g.id)]);
    guns.chain(THINGS.iter().map(|t| t.id.to_string())).chain(PIECES.iter().map(|p| p.id.to_string())).chain(["powder_keg".into(), "powder_trail".into()]).collect()
}

impl Plugin for Powderkeg {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Powderkeg".into(), ..info }
    }

    fn content() -> Content {
        content::content(Config::load().map_or(1.0, |c| c.chests))
    }

    fn enable() -> Result<Powderkeg, String> {
        let cfg = Config::load()?;
        permission::declare(ADMIN, "Give Powderkeg items and reload configuration", 2)?;
        Command::new("powderkeg").description("Show Powderkeg usage or give items").usage("/powderkeg [give <item> [count] [player] | reload]").register()?;
        // What catches fire beside a keg sets it off.
        server::hear_changes(&[ChangeRule::after(["minecraft:fire", "minecraft:soul_fire"]).afterwards()])?;
        server::follow_blocks(&gun_blocks().iter().map(String::as_str).collect::<Vec<_>>(), false)?;
        for e in ["on_swing", "on_block_hit"] {
            server::hear(e, false)?;
        }
        hear_clicks(false)?;
        server::hear_with("on_item_release", &[&format!("{ID}:*")])?;
        server::publish("testbench:test", LOOK_TEST);
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        Ok(Powderkeg {
            cfg,
            rng,
            now: server::current_tick(),
            task: None,
            due: Vec::new(),
            flying: Vec::new(),
            smoke: Smoke::default(),
            clouds: Vec::new(),
            lit: HashSet::new(),
            guns: HashSet::new(),
            stands: HashMap::new(),
            crews: HashMap::new(),
            hears: false,
            clicked: HashMap::new(),
        })
    }

    fn disable(&mut self) {
        self.smoke.clear();
        for f in self.flying.drain(..) {
            f.look.map(server::remove_entity);
        }
    }

    // ---------- in the hand ----------

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        let id = item.as_ref().map_or("", |i| i.id.as_str());
        // (While somebody aims we hear of every click there is: most have nothing to do with us, and need no look at the world.)
        if own(id).is_none() && !LIGHTERS.contains(&id) && !block.is_some_and(|b| self.guns.contains(&b)) && !self.crews.contains_key(&player.id) {
            return Outcome::Allow;
        }
        self.now = server::current_tick();
        if let Some(pos) = block {
            let state = server::get_block(pos);
            if let Some(pc) = piece(&state) {
                // Sneaking, one builds against it.
                if player.sneaking && thing(id).is_none() {
                    return Outcome::Allow;
                }
                if hand == Hand::MainHand {
                    self.works(&player, pos, &state, pc);
                }
                return Outcome::Cancel;
            }
            if LIGHTERS.contains(&id) && self.light(pos, Some(Who::of(&player)), 12, 1) {
                return Outcome::Cancel;
            }
            if has_a_use(&state) && !player.sneaking {
                return Outcome::Allow;
            }
        }
        // Whoever aims a gun fires it, whatever they hold.
        if self.crews.contains_key(&player.id) {
            if hand == Hand::MainHand {
                self.trigger(&player);
            }
            return Outcome::Cancel;
        }
        let Some(item) = item else { return Outcome::Allow };
        if let Some((g, loaded)) = gun(&item.id) {
            if loaded || server::item_cooldown(player.id, &item.id) > 0 || self.loads(&player, g, &item) {
                return Outcome::Allow;
            }
            return Outcome::Cancel;
        }
        if thing(&item.id).is_some_and(|t| t.thrown.is_some()) {
            if self.wet(&player) {
                player.send_action_bar("§7It does not burn under water.");
                return Outcome::Cancel;
            }
            server::play_sound("powderkeg:fuse", player.location, 0.8, 1.1, None);
        }
        Outcome::Allow
    }

    fn on_item_release(&mut self, player: Player, item: ItemStack, hand: Hand, ticks: u32, finished: bool) -> Outcome {
        self.now = server::current_tick();
        if let Some((g, loaded)) = gun(&item.id) {
            match loaded {
                true => self.pulls(&player, g, &item, hand, ticks),
                false if finished => self.loaded(&player, g, &item, hand),
                false => {}
            }
            return Outcome::Allow;
        }
        let Some(t) = thing(&item.id).filter(|t| t.thrown.is_some()) else { return Outcome::Allow };
        if player.game_mode != GameMode::Creative && server::take_item(player.id, &item.id, 1) == 0 {
            return Outcome::Allow;
        }
        self.throws(&player, t.id, if finished { HAND_FUSE } else { ticks });
        if finished {
            // It goes off where they stand.
            if let Some(f) = self.flying.last_mut() {
                f.fuse = 1;
                f.at = player.eyes();
            }
            advancements::give(&player, "held");
        } else {
            advancements::give(&player, "grenade");
        }
        Outcome::Allow
    }

    /// Blows with a gun: the butt, or a bayonet.
    fn on_blow(&mut self, player: Player, swing: Blow) -> Outcome {
        if self.trigger(&player) {
            return Outcome::Cancel;
        }
        if let (Some((g, _)), Some(e)) = (player.held_item.as_ref().and_then(|i| gun(&i.id)), &swing.target)
            && swing.charge > 0.8
            && player.location.distance(&e.location) < 6.0
        {
            server::damage(e.id, 1.0 + g.blow, Some(player.id));
        }
        Outcome::Allow
    }

    fn on_swing(&mut self, player: Player, _item: Option<ItemStack>) -> Outcome {
        self.now = server::current_tick();
        self.trigger(&player);
        Outcome::Allow
    }

    fn on_block_hit(&mut self, player: Player, _pos: BlockPos, _block: String, _face: Direction) -> Outcome {
        self.now = server::current_tick();
        if self.trigger(&player) { Outcome::Cancel } else { Outcome::Allow }
    }

    // ---------- on the ground ----------

    fn on_redstone(&mut self, pos: BlockPos, block: String, power: u8, was: u8) -> Outcome {
        if power > 0 && was == 0 {
            self.now = server::current_tick();
            let keg = own(&block) == Some("powder_keg");
            self.light(pos, None, if keg { 12 } else { 1 }, 1);
        }
        Outcome::Allow
    }

    fn on_block_change(&mut self, pos: BlockPos, _old: String, _new: String, _cause: BlockCause) -> Outcome {
        self.now = server::current_tick();
        for d in [Direction::Down, Direction::Up, Direction::North, Direction::South, Direction::West, Direction::East] {
            self.light(pos.next(d), None, 16, 1);
        }
        Outcome::Allow
    }

    fn on_explode(&mut self, at: Location, power: f32, _source: Option<Entity>) -> ExplodeOutcome {
        self.now = server::current_tick();
        self.chain(at, power, None, 0);
        ExplodeOutcome::Allow
    }

    fn on_projectile_hit(&mut self, projectile: Entity, shooter: Option<i32>, hit: ProjectileHit) -> Outcome {
        // Fire arrows, and what blazes and ghasts throw.
        if let ProjectileHit::Block(pos) = hit
            && (server::fire_ticks(projectile.id) > 0 || projectile.kind.contains("fireball"))
        {
            self.now = server::current_tick();
            let by = shooter.and_then(server::get_player).map(|p| Who::of(&p));
            self.light(pos, by, 6, 1);
        }
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        self.now = server::current_tick();
        self.followed(blocks);
        Outcome::Allow
    }

    fn on_structure_click(&mut self, player: Player, click: StructureClick) -> Outcome {
        let Some(pc) = piece(&click.target.block) else { return Outcome::Allow };
        self.now = server::current_tick();
        if click.attack || click.hand != Hand::MainHand || self.clicked.get(&player.id).is_some_and(|t| t + 4 > self.now) {
            return Outcome::Allow;
        }
        self.clicked.insert(player.id, self.now);
        self.on_ship(&player, click.target.pos, &click.target.block, pc);
        Outcome::Cancel
    }

    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        match question.as_str() {
            "gun" | "shoot" | "fire" => {
                self.now = server::current_tick();
                let r = match question.as_str() {
                    "gun" => self.on_airship(&details),
                    "shoot" => self.mob_shoots(&details),
                    _ => self.mob_fires(&details),
                };
                r.map_or_else(Reply::Refuse, Reply::Answer)
            }
            _ => Reply::Pass,
        }
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            server::publish("testbench:test", LOOK_TEST);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.now = server::current_tick();
        self.lets_go(player.id);
        self.clicked.remove(&player.id);
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.now = server::current_tick();
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.due).into_iter().partition(|d| d.0 <= self.now);
        self.due = later;
        now.into_iter().for_each(|d| self.goes(d.1));
        self.fly();
        self.aims();
        self.drift();
        self.smoke.tick(self.now);
        if self.due.is_empty() && self.flying.is_empty() && self.crews.is_empty() && self.clouds.is_empty() && self.smoke.is_empty() {
            self.task.take().map(server::cancel_task);
        }
        Outcome::Allow
    }

    // ---------- commands ----------

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if args.is_empty() {
            for line in [
                "§6§lPowderkeg",
                "§eFirearms: §7Hold use to load, hold again to aim, release to fire.",
                "§eGrenades: §7Hold use to light the fuse, release to throw.",
                "§eCannons: §7Use ammo on it (with gunpowder in inventory), use empty-handed to aim, use or attack to fire, sneak to release.",
                "§eIgnition: §7Also fires with a linstock, flint and steel, powder trails, or redstone.",
            ] {
                server::reply(line);
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou don't have permission to use that subcommand. Run /powderkeg for usage.");
            return Outcome::Allow;
        }
        match args[..] {
            ["give", name] => said(Self::give(&sender, name, None, None)),
            ["give", name, n] => said(Self::give(&sender, name, Some(n), None)),
            ["give", name, n, whom] => said(Self::give(&sender, name, Some(n), Some(whom))),
            ["reload"] => said(Config::load().map(|c| {
                self.cfg = c;
                "Reloaded config.toml. Loot changes apply after restart.".into()
            })),
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            return Some(Vec::new());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (all, last) = match args[..] {
            [last] => (vec!["give".to_string(), "reload".to_string()], last),
            ["give", last] => (names(), last),
            ["give", _, last] => (["1", "16", "64"].map(String::from).to_vec(), last),
            ["give", _, _, last] => (server::online_players().into_iter().map(|p| p.name).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).collect())
    }
}

fn said(r: Result<String, String>) {
    match r {
        Ok(t) => server::reply(&t),
        Err(e) => server::reply(&format!("§c{e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gun_that_is_swapped_stays_the_same() {
        let was = ItemStack { damage: 40, ..ItemStack::new("powderkeg:last_word_loaded", 1).enchant("minecraft:power", 2) };
        let half = swapped(&was, "powderkeg:last_word_loaded", true);
        assert_eq!((half.damage, half.enchantment("minecraft:power"), half.lore.len()), (40, 2, 1));
        let empty = swapped(&half, "powderkeg:last_word", false);
        assert!(empty.lore.is_empty() && empty.id == "powderkeg:last_word");
    }

    #[test]
    fn names_are_all_different() {
        let all = names();
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
        assert_eq!(crate::arms::items().len(), GUNS.len() * 2 + THINGS.len());
        assert!(has_a_use("minecraft:chest[facing=north]") && !has_a_use("minecraft:stone") && has_a_use("create:depot"));
    }
}
