//! Events: what stands where, clicks on it, and lamps that hear redstone.
//!
//! Seats, cabinets and pieces larger than a block are Flint's own doing (`content`). Flint tells of every table,
//! sofa and shelf in the land that is in play (`follow_blocks`), whoever put it there, so they join and show what is
//! on them without a clock: nothing runs while nothing changes.

use crate::config::{self, Config};
use crate::pieces::{self, COLOURS, Kind, WOODS};
use crate::shown::{self, Piece};
use crate::{content, id_of};
use flint_plugin::prelude::*;
use flint_plugin::{BlockNews, BlockPos, FollowedBlock};
use std::collections::{HashMap, HashSet};

const TEST: &str = include_str!("../data/test_furniture.toml");
/// Which way a thing on a table lies, kept with the table.
const TURN: &str = "turn";
/// Things that do something of their own wherever one clicks.
const NEVER_LAID: [&str; 2] = ["guide:", "testbench:"];
const LONG: usize = 6;

pub struct Joinery {
    cfg: Config,
    /// Every table, sofa and shelf in play.
    there: HashMap<BlockPos, String>,
    shown: HashMap<BlockPos, Vec<Piece>>,
    /// Wall lamps somebody is hanging up, and where their front has to be: away from the wall that was clicked.
    hung: HashMap<BlockPos, Direction>,
    /// In which tick somebody's hand did something, so that the other one does nothing with the same click.
    used: HashMap<i32, u64>,
    /// All there is to eat, once somebody has put something on a table.
    food: HashSet<String>,
}

fn followed() -> Vec<String> {
    let of_wood = WOODS.iter().flat_map(|(w, ..)| [Kind::Table, Kind::Shelf].map(|k| format!("joinery:{w}_{}", k.name())));
    of_wood.chain(COLOURS.iter().map(|(c, _)| format!("joinery:{c}_sofa"))).chain(["joinery:wall_lamp".to_string()]).collect()
}

fn sound(name: &str, at: BlockPos, volume: f32, pitch: f32) {
    server::play_sound(name, at.center(), volume, pitch, None);
}

/// Whether a click with it puts a block down, or what a bucket holds.
fn is_placed(item: &str) -> bool {
    server::get_block_info(item).is_some()
}

impl Joinery {
    // ---------- joining ----------

    /// Have a piece look as what stands beside it wants it.
    fn join(&self, at: BlockPos) {
        let Some(block) = self.there.get(&at) else { return };
        // Next to land that is not in play nobody can say what stands there. It looks as it was left.
        let round = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, z)| at.offset(x, 0, z));
        if round.iter().any(|p| (p.x >> 4, p.z >> 4) != (at.x >> 4, at.z >> 4) && !server::is_loaded(*p)) {
            return;
        }
        // (Not over the border of somebody's land, where what stands there is not ours to change.)
        let look = pieces::look(at, block, |p| self.there.get(&p).filter(|_| claims::machine(at, p) && claims::machine(p, at)).cloned());
        let Some(look) = look.filter(|l| !pieces::has(block, l)) else { return };
        for (name, value) in look {
            if let Err(e) = server::set_block_property(at, name, value) {
                return flint_plugin::warn!("{block} does not join: {e}");
            }
        }
    }

    fn joins(&self, at: BlockPos) -> bool {
        self.cfg.join && self.there.get(&at).and_then(|b| Kind::of(b)).is_some_and(Kind::joins)
    }

    /// How many tables of this kind are in a row with the place, which counts as one.
    fn row(&self, at: BlockPos, id: &str) -> usize {
        let on = |x: i32, z: i32| (1..LONG as i32).take_while(|n| self.there.get(&at.offset(x * n, 0, z * n)).is_some_and(|b| id_of(b) == id)).count();
        1 + (on(1, 0) + on(-1, 0)).max(on(0, 1) + on(0, -1))
    }

    // ---------- what is on them ----------

    fn show(&mut self, at: BlockPos) {
        let Some(block) = self.there.get(&at) else { return };
        let Some(kind) = Kind::of(block).filter(|k| matches!(k, Kind::Table | Kind::Shelf)) else { return };
        let slots = server::container(at).unwrap_or_default();
        let was = self.shown.remove(&at).unwrap_or_default();
        if slots.iter().all(Option::is_none) {
            return shown::clear(was);
        }
        let quarter = match kind {
            Kind::Table => at.data(TURN).and_then(|t| t.parse().ok()).unwrap_or(0),
            _ => Direction::facing(block).map_or(0, pieces::quarter),
        };
        let now = shown::lay_out(at, kind, quarter, &slots, was);
        self.shown.insert(at, now);
    }

    fn gone(&mut self, at: BlockPos) {
        self.there.remove(&at);
        shown::clear(self.shown.remove(&at).unwrap_or_default());
    }

    /// Changes places between the hand and a slot of a piece: `gives` goes in, what was there goes to the hand.
    fn swap(&mut self, p: &Player, at: BlockPos, slot: u32, gives: Option<ItemStack>, keeps: Option<ItemStack>) -> bool {
        let Some(slots) = server::container(at) else { return false };
        let takes = slots.get(slot as usize).cloned().flatten();
        let Some(hand) = server::held_slot(p.id) else { return false };
        // (What is left in the hand keeps its place. What comes off goes wherever there is room.)
        let (to_hand, to_bag) = if keeps.is_some() { (keeps, takes) } else { (takes, None) };
        if let Err(e) = server::set_container_slot(at, slot, gives.as_ref()) {
            flint_plugin::warn!("nothing can be put there: {e}");
            return false;
        }
        if let Err(e) = server::set_slot(p.id, hand as u8, to_hand.as_ref()) {
            flint_plugin::warn!("{} can't be given what was there: {e}", p.name);
            let _ = server::set_container_slot(at, slot, slots.get(slot as usize).and_then(Option::as_ref));
            return false;
        }
        if let Some(more) = to_bag {
            let _ = server::give_item(p.id, &more);
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        sound(if gives.is_some() { "minecraft:block.shelf.place_item" } else { "minecraft:block.shelf.take_item" }, at, 1.0, 1.0);
        self.show(at);
        true
    }

    fn is_food(&mut self, item: &str) -> bool {
        if self.food.is_empty() {
            self.food = server::items().into_iter().filter(|i| i.food.is_some()).map(|i| i.id).collect();
        }
        self.food.contains(item)
    }

    fn on_table(&mut self, p: &Player, at: BlockPos, item: Option<&ItemStack>) -> bool {
        if !self.cfg.set_tables || server::clicked().is_none_or(|c| c.face != Direction::Up) {
            return false;
        }
        let lies = server::container(at).is_some_and(|s| s.iter().any(Option::is_some));
        let Some(item) = item else { return lies && self.swap(p, at, 0, None, None) };
        if is_placed(&item.id) || NEVER_LAID.iter().any(|n| item.id.starts_with(n)) {
            return false;
        }
        let one = ItemStack { count: 1, ..item.clone() };
        let rest = (item.count > 1).then(|| ItemStack { count: item.count - 1, ..item.clone() });
        // Its foot to whoever puts it there.
        if let Err(e) = at.set_data(TURN, &pieces::quarter(p.facing().opposite()).to_string()) {
            flint_plugin::warn!("a table forgets: {e}");
        }
        let done = self.swap(p, at, 0, Some(one), rest);
        if done && self.is_food(&item.id) {
            feats::give(p, "joinery:set");
        }
        done
    }

    fn on_shelf(&mut self, p: &Player, at: BlockPos, block: &str, item: Option<&ItemStack>) -> bool {
        let Some(click) = server::clicked() else { return false };
        let quarter = Direction::facing(block).map_or(0, pieces::quarter);
        let slot = shown::slot(click.at, p.eyes().direction(), quarter);
        let slots = server::container(at).unwrap_or_default();
        if item.is_none() && slots.get(slot).is_none_or(Option::is_none) {
            return false;
        }
        let done = self.swap(p, at, slot as u32, item.cloned(), None);
        if done && item.is_some() {
            let ids: HashSet<String> = server::container(at).unwrap_or_default().into_iter().flatten().map(|s| s.id).collect();
            if ids.len() == content::ON_SHELF as usize {
                feats::give(p, "joinery:showcase");
            }
        }
        done
    }

    // ---------- the rest ----------

    fn switch(&self, at: BlockPos, lit: bool) {
        if server::set_block_property(at, "lit", if lit { "true" } else { "false" }).is_ok() {
            sound(if lit { "minecraft:block.copper_bulb.turn_on" } else { "minecraft:block.copper_bulb.turn_off" }, at, 0.8, 1.2);
        }
    }

    fn dye(&self, p: &Player, at: BlockPos, block: &str, item: Option<&ItemStack>) -> bool {
        let colour = item.and_then(|i| i.id.strip_prefix("minecraft:")?.strip_suffix("_dye")).filter(|c| COLOURS.iter().any(|(known, _)| known == c));
        let Some(colour) = colour else { return false };
        let new = format!("joinery:{colour}_sofa");
        if id_of(block) == new {
            return false;
        }
        if let Err(e) = server::set_block(at, &block.replacen(id_of(block), &new, 1)) {
            flint_plugin::warn!("{block} can't be dyed: {e}");
            return false;
        }
        if p.game_mode != GameMode::Creative {
            server::take_item(p.id, &format!("minecraft:{colour}_dye"), 1);
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        sound("minecraft:item.dye.use", at, 1.0, 1.0);
        feats::give(p, "joinery:dye");
        true
    }

    /// Whether the click did something, and is over with that.
    fn click(&mut self, p: &Player, at: BlockPos, item: Option<&ItemStack>) -> bool {
        let block = server::get_block(at);
        match Kind::of(&block) {
            Some(Kind::Table) => self.on_table(p, at, item),
            Some(Kind::Shelf) => self.on_shelf(p, at, &block, item),
            Some(Kind::Sofa) => self.dye(p, at, &block, item),
            Some(Kind::Cabinet) => {
                sound("minecraft:block.barrel.open", at, 0.5, 0.9);
                false
            }
            Some(kind) if kind.is_lamp() => {
                let lit = block_property(&block, "lit") != Some("true");
                self.switch(at, lit);
                if !lit {
                    feats::give(p, "joinery:dark");
                }
                true
            }
            _ => false,
        }
    }
}

impl Plugin for Joinery {
    fn content() -> Content {
        content::content()
    }

    fn enable() -> Result<Self, String> {
        let cfg = Config::read(&flint_plugin::config_text(config::DEFAULT))?;
        server::hear_on("on_interact", &["joinery:*"])?;
        let kinds = followed();
        server::follow_blocks(&kinds.iter().map(String::as_str).collect::<Vec<_>>(), true)?;
        server::publish("testbench:test", TEST);
        Ok(Joinery { cfg, there: HashMap::new(), shown: HashMap::new(), hung: HashMap::new(), used: HashMap::new(), food: HashSet::new() })
    }

    fn disable(&mut self) {
        self.shown.drain().for_each(|(_, pieces)| shown::clear(pieces));
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            server::publish("testbench:test", TEST);
        }
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        // (In the order they came, so that the same is done on every server.)
        let mut look: Vec<BlockPos> = Vec::new();
        let mut show: Vec<BlockPos> = Vec::new();
        for b in blocks {
            let round = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, z)| b.pos.offset(x, 0, z));
            match b.news {
                BlockNews::Here => {
                    if let Some(front) = self.hung.remove(&b.pos).filter(|f| Direction::facing(&b.block) != Some(*f))
                        && let Err(e) = server::set_block_property(b.pos, "facing", front.name()) {
                            flint_plugin::warn!("a lamp hangs askew: {e}");
                        }
                    self.there.insert(b.pos, b.block);
                    look.extend(round);
                    show.push(b.pos);
                }
                BlockNews::Turned => {
                    let known = self.there.insert(b.pos, b.block);
                    // Ours to do, or somebody's with a wrench or a command: seen to be right either way.
                    if known != self.there.get(&b.pos).cloned() {
                        look.extend(round);
                        show.push(b.pos);
                    }
                }
                BlockNews::Gone => {
                    self.gone(b.pos);
                    look.extend(round);
                }
                BlockNews::Away => self.gone(b.pos),
            }
        }
        let mut done: HashSet<BlockPos> = HashSet::new();
        for at in look {
            if done.insert(at) && self.joins(at) {
                self.join(at);
            }
        }
        for at in show {
            self.show(at);
        }
        Outcome::Allow
    }

    fn on_contents_change(&mut self, pos: BlockPos, block: String) -> Outcome {
        if matches!(Kind::of(&block), Some(Kind::Table | Kind::Shelf)) {
            self.show(pos);
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(at) = block else { return Outcome::Allow };
        let now = server::current_tick();
        if hand != Hand::MainHand {
            return Outcome::allow_if(self.used.get(&player.id) != Some(&now));
        }
        // Sneaking, a click does what it does on any other block.
        if player.sneaking || !self.click(&player, at, item.as_ref()) {
            return Outcome::Allow;
        }
        self.used.insert(player.id, now);
        Outcome::Cancel
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.used.remove(&player.id);
        Outcome::Allow
    }

    fn on_block_place(&mut self, player: Player, pos: BlockPos, block: String, face: Direction) -> Outcome {
        if let Some(kind) = Kind::of(&block) {
            if kind == Kind::WallLamp {
                if matches!(face, Direction::Up | Direction::Down) {
                    return Outcome::Cancel;
                }
                self.hung.insert(pos, face);
            }
            feats::step(&player, "joinery:every", kind.name());
            if kind == Kind::Table && self.cfg.join && self.row(pos, id_of(&block)) >= LONG {
                feats::give(&player, "joinery:long");
            }
        }
        Outcome::Allow
    }

    fn on_mount(&mut self, rider: Entity, vehicle: Entity) -> Outcome {
        // (Who sits on a piece of furniture rides something nobody sees that is in the block.)
        if rider.kind == "minecraft:player" && vehicle.kind == "minecraft:interaction" {
            let on = server::get_block(vehicle.location.block());
            if let Some(p) = server::get_player(rider.id).filter(|_| Kind::of(&on).is_some_and(Kind::is_seat)) {
                feats::give(&p, "joinery:seat");
            }
        }
        Outcome::Allow
    }

    fn on_redstone(&mut self, pos: BlockPos, block: String, power: u8, was: u8) -> Outcome {
        let lit = power > 0;
        if Kind::of(&block).is_some_and(Kind::is_lamp) && lit != (was > 0) && (block_property(&block, "lit") == Some("true")) != lit {
            self.switch(pos, lit);
        }
        Outcome::Allow
    }
}
