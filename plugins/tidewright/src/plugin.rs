//! The plugin: casting ships off, clicks and keys aboard, and docking.

use crate::advancements;
use crate::blocks::{self, id};
use crate::content;
use crate::hull::{self, Cell, Hull, Trouble};
use crate::known::Known;
use crate::power::{self, Power};
use crate::sea::{self, Rig};
use crate::ship::{self, Obstacle, Ship};
use crate::store::{self, Saved};
use flint_plugin::prelude::*;
use flint_plugin::{info, storage, warn};
use std::collections::{HashMap, HashSet};

const SAIL: &str = "tidewright.sail";
const GIVE: &str = "tidewright.give";
/// How long Create has to answer, in ticks. No answer: it is not on this server.
const PATIENCE: u64 = 10;
const NO_SAIL: &str = "§cYou don't have permission to sail ships (requires tidewright.sail).";

/// What a form was about.
enum Asked {
    CastOff(BlockPos),
    Berth(BlockPos),
    Aboard(String),
    Rename(String),
}

/// A ship that is about to cast off.
#[derive(Clone)]
struct Plan {
    who: i32,
    helm: BlockPos,
    /// The block she will turn round.
    middle: BlockPos,
    /// Counted from there.
    blocks: Vec<(Cell, String)>,
    /// Blocks that only touch her with an edge.
    left: usize,
    /// She only wants to know what she is like.
    ask: bool,
    power: Power,
    /// Heights at which the sea stands round her.
    wet: HashSet<i32>,
}

/// What another plugin (Create) has been asked.
enum Pending {
    Plant(Plan),
    Lift(Plan),
    Land(Landing),
}

struct Landing {
    entity: i32,
    who: Option<i32>,
    /// Places that must be dry when she lies there.
    dry: Vec<BlockPos>,
    helm: BlockPos,
    /// Who was aboard, and where they stand then.
    crew: Vec<(i32, Location)>,
}

/// A chest aboard that somebody looks into.
struct Open {
    menu: u32,
    ship: i32,
    at: Cell,
    slots: usize,
    /// The server's tick when it was opened.
    since: u64,
}

/// A click on a chest whose menu was opened less than this many ticks ago is the same click still:
/// a button that is held down clicks again before the menu is on the screen.
const STILL_OPENING: u64 = 20;
/// Whoever is farther from a chest than this (in blocks) does not look into it any more.
const REACH: f64 = 10.0;

/// Whose a chest aboard is when somebody clicks on it.
#[derive(Debug, PartialEq)]
enum Chest {
    Free,
    /// They have just opened it.
    Opening,
    /// Somebody else looks into it.
    Taken(i32),
}

/// (Nobody can click on a block with a menu before them. So whoever has had this chest open for a
/// while, and clicks on it, does not see it, and it is opened anew.)
fn chest_for(chests: &HashMap<i32, Open>, who: i32, ship: i32, at: Cell, now: u64) -> Chest {
    let here = |o: &Open| o.ship == ship && o.at == at;
    if let Some((other, _)) = chests.iter().find(|(p, o)| **p != who && here(o)) {
        return Chest::Taken(*other);
    }
    match chests.get(&who) {
        Some(o) if here(o) && now < o.since + STILL_OPENING => Chest::Opening,
        _ => Chest::Free,
    }
}

#[derive(Default)]
pub struct Tidewright {
    ships: Vec<Ship>,
    /// Structures that are no ships.
    others: HashSet<i32>,
    forms: HashMap<u32, Asked>,
    pending: HashMap<u32, (u64, Pending)>,
    next: u32,
    chests: HashMap<i32, Open>,
    last_use: HashMap<i32, u64>,
    known: Known,
    /// Players who left while they were on a ship: the ship, where on her, and until when she
    /// may turn up.
    returning: Vec<(i32, String, [f64; 3], u64)>,
    contacts: HashMap<i32, usize>,
    /// The wind of the plugin Tempest, if it is there.
    winds: winds::Winds,
    tick: u64,
}

fn berth_key(helm: &BlockPos) -> String {
    format!("berth/{},{},{},{}", dims::code(helm.dimension), helm.x, helm.y, helm.z)
}

fn list(cells: impl Iterator<Item = [i32; 3]>) -> String {
    let v: Vec<String> = cells.map(|c| format!("{},{},{}", c[0], c[1], c[2])).collect();
    if v.is_empty() { "-".into() } else { v.join(";") }
}

/// Tells quests (the Saga plugin, if there is one) what a player did: `cast_off` 1, `sailed`
/// and `dived` in blocks, `docked` 1.
fn did(who: &str, what: &str, amount: u32) {
    server::publish("saga:did", &format!("{who} tidewright:{what} {amount}"));
}

/// What a ship can do, in a few lines.
fn report(hull: &Hull, rig: &Rig, power: &Power) -> String {
    let mut s = format!("Blocks: {}\nWeight: {:.0} / {:.0} max buoyancy\n", hull.blocks.len(), rig.weight, rig.most_lift());
    match rig.floats(rig.weight) {
        None => s += "\n§cToo heavy to float.§r Enclose the hull to trap air inside, or use lighter blocks.\n",
        Some(up) => {
            // Whether the sea comes in where she lies at rest.
            let mut h = hull.clone();
            for _ in 0..4000 {
                if !h.seep(sea::line(up), 1.0) && h.water() == 0.0 {
                    break;
                }
            }
            if h.water() > 0.0 && rig.floats(rig.weight + h.water()).is_none() {
                s += "\n§cWater would flood over the sides and sink this ship.§r Build the sides higher or seal any hull openings below the waterline.\n";
            } else {
                s += &format!("Floats {:.1} blocks deep in the water.\n", up - hull.lo[1] as f64 + 0.5);
                if h.water() >= 1.0 {
                    s += "§6Leak detected:§r there is a hole below the waterline or a side is too low.\n";
                }
            }
        }
    }
    if rig.dives() {
        s += "§3Submarine-capable.§r";
        if let Some((d, of)) = sea::depth_limit(hull) {
            s += &format!(" Max depth: {d:.0} blocks ({of}).");
        }
        s += "\n";
    } else if rig.tanks > 0.0 {
        s += &format!("§6Needs {:.0} more Ballast Tanks to dive.§r\n", rig.tanks_missing());
    }
    let mut drives = Vec::new();
    if !rig.screws.is_empty() {
        let turning: Vec<f64> = rig.screws.iter().map(|(c, _)| power.rpm(c).abs()).filter(|r| *r > 0.0).collect();
        match turning.len() {
            0 => s += "\n§6Screws have no power.§r Connect a Create shaft to the back of each screw. Windmills, water wheels, and cranks only work ashore; use steam engines or motors onboard.\n",
            n => drives.push(format!("{n}/{} screws at {:.0} RPM", rig.screws.len(), turning.iter().sum::<f64>() / n as f64)),
        }
    }
    if rig.idle > 0 {
        s += &format!("§6{} screws are facing sideways.§r Screws must align with the Ship's Wheel.\n", rig.idle);
    }
    if !rig.oars.is_empty() {
        drives.push(format!("{} oars", rig.oars.len()));
    }
    if !rig.canvas.is_empty() {
        drives.push(format!("{} sail blocks", rig.canvas.len()));
    }
    if drives.is_empty() {
        s += "\n§6No propulsion.§r Add screws, oars, or sails.";
    } else {
        s += &format!("Propulsion: {}.", drives.join(", "));
    }
    if power.needs_fuel() {
        let left = (power.fuel / power.burners as f64 / 20.0) as u64;
        s += &format!("\nBurner fuel: {}:{:02} remaining (refills from onboard chests).", left / 60, left % 60);
    }
    s
}

impl Tidewright {
    fn first_use(&mut self, player: i32) -> bool {
        let now = server::current_tick();
        self.last_use.insert(player, now) != Some(now)
    }

    fn wait(&mut self, p: Pending) -> u32 {
        self.next += 1;
        self.pending.insert(self.next, (self.tick + PATIENCE, p));
        self.next
    }

    fn aboard(&self, p: &Player) -> Option<usize> {
        self.ships.iter().position(|s| s.aboard(&p.location).is_some())
    }

    // ---------- casting off ----------

    fn survey(&mut self, who: i32, helm: BlockPos, ask: bool) -> Result<(), String> {
        if id(&server::get_block(helm)) != blocks::HELM {
            return Err("The Ship's Wheel is missing.".into());
        }
        let found = hull::gather(|c| server::get_block(helm.offset(c[0], c[1], c[2]))).map_err(|t| match t {
            Trouble::TooBig => format!("Too many connected blocks (limit: {}). Place bollards where the ship touches the dock.", hull::MAX_BLOCKS),
            Trouble::TooWide => format!("Ship extends more than {} blocks from the wheel. Place bollards where the ship touches the dock.", hull::REACH),
            Trouble::TwoHelms => "This ship has more than one Ship's Wheel. Remove the extra one.".to_string(),
        })?;
        if found.len() < 2 {
            return Err("§7This wheel isn't attached to a ship yet. Build a hull around it.".into());
        }
        if found.iter().any(|(c, _)| !server::is_loaded(helm.offset(c[0], c[1], c[2]))) {
            return Err("Part of the ship is in unloaded chunks.".into());
        }
        let uuid = server::get_player(who).map(|p| p.uuid).unwrap_or_default();
        if found.iter().any(|(c, _)| !claims::player(&uuid, helm.offset(c[0], c[1], c[2]))) {
            return Err("Part of this ship is on someone else's claimed land. You need build permission from the owner.".into());
        }
        let left = hull::left_behind(&found, |c| server::get_block(helm.offset(c[0], c[1], c[2])));
        let mid: Cell = std::array::from_fn(|i| {
            let (lo, hi) = found.iter().fold((i32::MAX, i32::MIN), |(a, b), (c, _)| (a.min(c[i]), b.max(c[i])));
            (lo + hi).div_euclid(2)
        });
        let middle = helm.offset(mid[0], mid[1], mid[2]);
        let blocks: Vec<(Cell, String)> = found.into_iter().map(|(c, s)| (std::array::from_fn(|i| c[i] - mid[i]), s)).collect();
        // The ship they make: her screws fill their places at sea.
        let blocks: Vec<(Cell, String)> =
            blocks.into_iter().map(|(c, s)| (c, if id(&s) == blocks::SCREW { blocks::renamed(&s, blocks::SCREW_HOUSING) } else { s })).collect();
        let world = |c: &Cell| [middle.x + c[0], middle.y + c[1], middle.z + c[2]];
        let of = |f: fn(&str) -> bool| list(blocks.iter().filter(|(_, s)| f(s)).map(|(c, _)| world(c)));
        let (screws, burners) = (of(blocks::is_screw), of(blocks::is_burner));
        let plan = Plan { who, helm, middle, blocks, left, ask, power: Power::default(), wet: HashSet::new() };
        let t = self.wait(Pending::Plant(plan));
        server::publish("create:plant?", &format!("{t} {} {screws} {burners}", dims::code(helm.dimension)));
        Ok(())
    }

    /// She has been looked over, and `power` is what Create says of her engine.
    fn surveyed(&mut self, mut plan: Plan, power: Option<Power>) {
        let create = power.is_some();
        plan.power = power.unwrap_or_default();
        let Some(p) = server::get_player(plan.who) else { return };
        if plan.ask {
            let hull = Hull::of(plan.blocks.iter().cloned());
            let mut about = report(&hull, &Rig::of(&hull), &plan.power);
            if plan.left > 0 {
                about += &format!("\n§6{} blocks only touch diagonally and will be left behind.§r Connect them face-to-face.", plan.left);
            }
            let form = Form::menu("Ready to cast off?", &about).button("Cast Off").button("Name Ship").button("Cancel");
            if let Ok(f) = panels::show_form(&p, &form) {
                self.forms.insert(f, Asked::CastOff(plan.helm));
            }
            return;
        }
        let (hull, middle) = (Hull::of(plan.blocks.iter().cloned()), plan.middle);
        // Where the sea stands round her it closes over the place she leaves.
        for y in hull.lo[1]..=hull.hi[1] {
            let (mut water, mut open) = (0, 0);
            let (lo, hi) = (hull.lo, hull.hi);
            for x in lo[0] - 1..=hi[0] + 1 {
                for z in lo[2] - 1..=hi[2] + 1 {
                    if x < lo[0] || x > hi[0] || z < lo[2] || z > hi[2] {
                        let s = server::get_block(middle.offset(x, y, z));
                        water += blocks::is_water(&s) as i32;
                        open += blocks::is_open(&s) as i32;
                    }
                }
            }
            if water * 2 > open {
                plan.wet.insert(y);
            }
        }
        if !create {
            let places: Vec<BlockPos> = plan.blocks.iter().map(|(c, _)| middle.offset(c[0], c[1], c[2])).collect();
            match server::lift_structure(&places, middle) {
                Ok(id) => self.cast_off(plan, id),
                Err(e) => p.send_message(&format!("§cFailed to launch ship: {e}")),
            }
            return;
        }
        let cells = list(plan.blocks.iter().map(|(c, _)| [middle.x + c[0], middle.y + c[1], middle.z + c[2]]));
        let ask = format!("{} {},{},{} {cells}", dims::code(middle.dimension), middle.x, middle.y, middle.z);
        let t = self.wait(Pending::Lift(plan));
        server::publish("create:lift?", &format!("{t} {ask}"));
    }

    /// She is a moving structure now.
    fn cast_off(&mut self, plan: Plan, entity: i32) {
        let p = server::get_player(plan.who);
        let key = berth_key(&plan.helm);
        let name = storage::get(&key).unwrap_or_else(|| p.as_ref().map_or("Unnamed Ship".into(), |p| format!("{}'s Ship", p.name)));
        let known = Saved { name, power: plan.power, ..Saved::default() };
        let Some(mut ship) = Ship::take_on(entity, Some(known)) else {
            warn!("a ship was lost as she cast off");
            return;
        };
        storage::delete(&key);
        let inside = ship.hull.rooms.iter().flat_map(|r| r.cells.iter());
        let mut fill: Vec<Cell> = ship.hull.blocks.keys().chain(inside).filter(|c| plan.wet.contains(&c[1])).copied().collect();
        fill.sort_unstable_by_key(|c| (c[1], c[0], c[2]));
        fill.dedup();
        for c in fill {
            let at = plan.middle.offset(c[0], c[1], c[2]);
            if blocks::is_air(&server::get_block(at)) {
                if let Err(e) = server::set_block(at, "minecraft:water") {
                    warn!("the sea does not close behind {}: {e}", ship.name);
                }
            }
        }
        ship.launched();
        ship.save();
        ship.look_round(&server::online_players(), self.tick);
        if let Some(p) = &p {
            ship.take_helm(p);
            did(&p.uuid, "cast_off", 1);
            advancements::cast_off(p, &ship);
            let dives = if ship.rig.dives() { ", Jump to ascend, Sprint to dive" } else { "" };
            p.send_message(&format!("§3Cast off! §7Move forward/back to throttle, left/right to steer{dives}. Sneak to leave the wheel; right-click it to take control or open the helm menu."));
        }
        server::play_sound("minecraft:item.armor.equip_leather", ship.location(), 1.0, 0.6, None);
        server::play_sound("minecraft:ambient.underwater.exit", ship.location(), 1.0, 0.8, None);
        self.known.clear();
        self.ships.push(ship);
    }

    // ---------- docking ----------

    /// Puts a ship back into the world as blocks, square to it, at the nearest place she fits.
    fn dock(&mut self, i: usize, who: Option<i32>) -> Result<(), String> {
        let s = &self.ships[i];
        if s.docking {
            return Ok(());
        }
        let square = (s.m.yaw / 90.0).round() * 90.0;
        let near = |v: f64| (v - 0.5).round() + 0.5;
        let bounds = dims::heights(s.dimension, (-64, 319));
        let world = |m: &sea::Motion, c: &Cell| {
            let [x, y, z] = sea::place(m, c.map(|v| v as f64)).map(|v| v.floor() as i32);
            BlockPos::in_dimension(s.dimension, x, y, z)
        };
        let fits = |m: &sea::Motion| {
            s.hull.blocks.keys().all(|c| {
                let p = world(m, c);
                p.y >= bounds.0 && p.y <= bounds.1 && server::is_loaded(p) && blocks::is_open(&server::get_block(p))
            })
        };
        let spots = [0.0, 1.0, -1.0].into_iter().flat_map(|y| [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].map(|[x, z]| [x, y, z]));
        let at = spots
            .map(|o| sea::Motion { pos: std::array::from_fn(|n| near(s.m.pos[n]) + o[n]), yaw: square, ..Default::default() })
            .find(fits)
            .ok_or("Not enough room to dock here. Docking aligns the ship to the block grid, so make sure there is clear space around the hull.")?;
        let uuid = who.and_then(server::get_player).map(|p| p.uuid).unwrap_or_default();
        if s.hull.blocks.keys().any(|c| !claims::player(&uuid, world(&at, c))) {
            return Err("This area is claimed by someone else. You need build permission from the owner.".into());
        }
        let crew: Vec<(i32, Location)> = server::online_players()
            .iter()
            .filter_map(|p| {
                let on = s.place_of(p)?;
                let [x, y, z] = sea::place(&at, on);
                Some((p.id, Location { x, y: y + 0.08, z, ..p.location }))
            })
            .collect();
        let landing = Landing { entity: s.id, who, dry: s.hull.dry().iter().map(|c| world(&at, c)).collect(), helm: world(&at, &s.helm_at), crew };

        let s = &mut self.ships[i];
        s.docking = true;
        s.rest();
        s.clear_holes();
        s.save();
        let screws: Vec<(Cell, String)> = s.hull.blocks.iter().filter(|(_, b)| id(b) == blocks::SCREW_HOUSING).map(|(c, b)| (*c, blocks::renamed(b, blocks::SCREW))).collect();
        for (c, b) in screws {
            if let Err(e) = s.pos(c).set_block(&b) {
                warn!("a screw of {} stays a housing: {e}", s.name);
            }
        }
        let (entity, fuel) = (s.id, s.power.left());
        let to = Vec3::new(at.pos[0], at.pos[1], at.pos[2]);
        if let Err(e) = server::move_structure(entity, to, Turn::about(Direction::Up, -square), 0) {
            self.stay(entity);
            return Err(e);
        }
        let menus: Vec<i32> = self.chests.iter().filter(|(_, o)| o.ship == entity).map(|(p, _)| *p).collect();
        for p in menus {
            server::close_menu(p);
        }
        let t = self.wait(Pending::Land(landing));
        server::publish("create:land?", &format!("{t} {entity} {fuel}"));
        Ok(())
    }

    /// She could not be put down and goes on as she was.
    fn stay(&mut self, entity: i32) {
        let Some(i) = self.ships.iter().position(|s| s.id == entity) else { return };
        let uuid = self.ships[i].uuid.clone();
        if let Some(s) = Ship::take_on(entity, store::load(&uuid)) {
            self.ships[i] = s;
        }
    }

    fn docked(&mut self, l: Landing, by_create: Option<bool>) {
        let done = by_create.unwrap_or_else(|| server::land_structure(l.entity).map_err(|e| warn!("a ship cannot be put down: {e}")).is_ok());
        let tell = |s: &str| {
            if let Some(p) = l.who.and_then(server::get_player) {
                p.send_message(s);
            }
        };
        if !done {
            self.stay(l.entity);
            return tell("§cSomething is blocking the dock area. Move a little further away and try again.");
        }
        let Some(i) = self.ships.iter().position(|s| s.id == l.entity) else { return };
        let ship = self.ships.remove(i);
        store::forget(&ship.uuid);
        if let Err(e) = storage::set(&berth_key(&l.helm), ship.name.clone()) {
            warn!("the name of {} is lost: {e}", ship.name);
        }
        for at in l.dry {
            let s = server::get_block(at);
            let r = if blocks::is_water(&s) {
                server::set_block(at, "minecraft:air")
            } else if blocks::prop(&s, "waterlogged") == Some("true") {
                server::set_block_property(at, "waterlogged", "false")
            } else {
                continue;
            };
            if let Err(e) = r {
                warn!("{} stays wet: {e}", ship.name);
            }
        }
        for (who, at) in l.crew {
            if let Some(now) = server::get_player(who) {
                server::teleport(who, Location { yaw: now.location.yaw, pitch: now.location.pitch, ..at });
            }
        }
        server::play_sound("minecraft:block.wood.place", ship.location(), 1.0, 0.7, None);
        self.known.clear();
        if let Some(p) = l.who.and_then(server::get_player) {
            did(&p.uuid, "docked", 1);
            advancements::give(&p, "docked");
        }
        tell(&format!("§3{} docked. §7It is now solid blocks again and ready to edit.", ship.name));
    }

    // ---------- the sea ----------

    /// Ships that came into the loaded world, and ones that left it.
    fn muster(&mut self, players: &[Player]) {
        let there: HashSet<i32> = server::structures().into_iter().collect();
        self.others.retain(|e| there.contains(e));
        let gone: Vec<usize> = (0..self.ships.len()).rev().filter(|i| !there.contains(&self.ships[*i].id)).collect();
        for i in gone {
            self.lost(i);
        }
        let mut new = false;
        for e in there {
            if self.others.contains(&e) || self.ships.iter().any(|s| s.id == e) || self.pending.values().any(|(_, p)| matches!(p, Pending::Lift(_))) {
                continue;
            }
            match Ship::take_on(e, None) {
                Some(s) => {
                    new = true;
                    self.ships.push(s);
                }
                None => {
                    self.others.insert(e);
                }
            }
        }
        if new {
            self.sweep();
        }
        for s in &mut self.ships {
            if !s.docking {
                s.look_round(players, self.tick);
            }
        }
    }

    /// Blades and seats that a crash left behind near a ship.
    fn sweep(&self) {
        for s in &self.ships {
            for e in server::entities_near(s.location(), 64.0) {
                let model = matches!(e.kind.as_str(), "minecraft:item_display" | "minecraft:block_display" | "minecraft:text_display");
                if model && !self.ships.iter().any(|s| s.owns(e.id)) && server::entity_data(e.id).is_some_and(|d| d.contains(&format!("\"{}\"", ship::TAG))) {
                    server::remove_entity(e.id);
                }
            }
        }
    }

    fn lost(&mut self, i: usize) {
        let mut s = self.ships.remove(i);
        s.let_go();
        s.hide_blades();
        s.lift_veil();
        if s.unsaved && !s.docking {
            s.save();
        }
    }

    fn sail(&mut self) {
        // Everybody counts only when ships look round and care for who is aboard (every tenth tick
        // is one of the fifth). In between only who steers one does.
        let players = if self.tick % 20 == 1 || (self.tick % 5 == 0 && !self.ships.is_empty()) {
            server::online_players()
        } else {
            self.ships.iter().filter_map(|s| s.pilot).filter_map(server::get_player).collect()
        };
        self.known.fade(self.tick, |d, since| {
            let news = server::changed_chunks(dims::from_code(d), since);
            (news.chunks.iter().map(|c| [c.x, c.z]).collect(), news.upto)
        });
        if self.tick % 20 == 1 {
            self.muster(&players);
        } else if self.tick % 5 == 0 {
            for s in self.ships.iter_mut().filter(|s| !s.docking) {
                s.look_round(&players, self.tick);
            }
        }
        self.bring_back();
        if !self.ships.iter().any(|s| s.awake) {
            return;
        }
        // (Only canvas feels it. Tempest's wind is another one at each place.)
        let own = if self.ships.iter().any(|s| s.awake && !s.rig.canvas.is_empty()) {
            sea::wind(server::game_time() as f64, server::get_weather() != Weather::Clear)
        } else {
            [0.0; 2]
        };
        // Only ships near each other can touch.
        let hulls: Vec<Obstacle> = if self.ships.iter().filter(|s| s.awake).count() > 1 { self.ships.iter().map(Ship::obstacle).collect() } else { Vec::new() };
        let mut gone = Vec::new();
        for (i, s) in self.ships.iter_mut().enumerate().filter(|(_, s)| s.awake && !s.docking) {
            let blows = match s.dimension {
                Dimension::Overworld if s.rig.canvas.is_empty() => [0.0; 2],
                Dimension::Overworld => self.winds.at(s.m.pos[0], s.m.pos[2], self.tick).map_or(own, sea::breeze),
                _ => [0.0; 2],
            };
            if !s.sail(self.tick, &players, &mut self.known, &hulls, blows) {
                gone.push(i);
                continue;
            }
            if self.tick % 10 == 0 {
                s.care(self.tick, &players);
                if s.rig.sounders > 0 && self.tick % 40 == 0 {
                    self.contacts.insert(s.id, s.sound(&players));
                }
                if let Some(p) = s.pilot.and_then(|w| players.iter().find(|p| p.id == w)) {
                    if self.tick % 100 == 0 {
                        let (far, deep) = s.logged();
                        for (what, n) in [("sailed", far), ("dived", deep)] {
                            if n > 0 {
                                did(&p.uuid, what, n);
                            }
                        }
                        if far > 0 {
                            feats::add(p, "sailed", far, &advancements::SAILED);
                        }
                        advancements::dived(p, deep);
                    }
                    p.send_action_bar(&s.gauges(blows, self.contacts.get(&s.id).copied().unwrap_or(0)));
                }
            }
            if self.tick % 200 == 0 && s.unsaved {
                s.save();
            }
        }
        for i in gone.into_iter().rev() {
            self.lost(i);
        }
    }

    /// Players who left aboard a ship come back aboard, wherever she has gone since.
    fn bring_back(&mut self) {
        let (ships, tick) = (&self.ships, self.tick);
        self.returning.retain(|(who, uuid, at, until)| {
            let Some(s) = ships.iter().find(|s| s.uuid == *uuid) else { return tick < *until };
            if let Some(p) = server::get_player(*who) {
                let to = s.spot(*at);
                server::teleport(*who, Location { yaw: p.location.yaw, pitch: p.location.pitch, y: to.y + 0.08, ..to });
            }
            false
        });
    }

    fn remember(&self, p: &Player) {
        let key = format!("aboard/{}", p.uuid);
        match self.ships.iter().find_map(|s| Some((s, s.place_of(p)?))) {
            Some((s, at)) => {
                if let Err(e) = storage::set(&key, format!("{} {:.2} {:.2} {:.2}", s.uuid, at[0], at[1], at[2])) {
                    warn!("where {} was aboard is lost: {e}", p.name);
                }
            }
            None => {
                storage::delete(&key);
            }
        }
    }

    // ---------- aboard ----------

    fn click(&mut self, p: &Player, i: usize, at: Cell, state: &str) {
        let s = &mut self.ships[i];
        if s.docking {
            return;
        }
        if id(state) == blocks::HELM {
            if s.pilot == Some(p.id) {
                let ship = s.uuid.clone();
                let form = Form::menu(&s.name, &report(&s.hull, &s.rig, &s.power)).button("Dock Here").button("Rename").button("Close");
                if let Ok(f) = panels::show_form(p, &form) {
                    self.forms.insert(f, Asked::Aboard(ship));
                }
            } else if !p.has_permission(SAIL) {
                p.send_message(NO_SAIL);
            } else if s.has_crew(self.tick) {
                p.send_action_bar("§7The crew is currently at the wheel.");
            } else if s.pilot.is_some() {
                p.send_action_bar("§7Someone else is already at the wheel.");
            } else {
                s.take_helm(p);
                p.send_action_bar("§3Steering ship. §7Sneak to release the wheel, or right-click it to dock.");
            }
            return;
        }
        // Planks beside a hole mend it.
        let with = p.held_item.as_ref().map(|i| i.id.clone()).filter(|i| i.ends_with("_planks") || i == blocks::PLATING);
        if let (false, Some(with)) = (s.holes.is_empty(), with) {
            if s.mend(at, 1, Some(&with)) {
                if p.game_mode != GameMode::Creative {
                    server::take_item(p.id, &with, 1);
                }
                let left = s.holes.len();
                p.send_action_bar(&if left == 0 {
                    "§aHull fully repaired.".to_string()
                } else {
                    format!("§6{left} hull {} remaining", if left == 1 { "breach" } else { "breaches" })
                });
                return;
            }
        }
        if state.starts_with("create:") && blocks::is_hatch(state) {
            // Create opens its own doors.
            for dy in [-1, 0, 1] {
                let c = [at[0], at[1] + dy, at[2]];
                if s.hull.blocks.get(&c).is_some_and(|b| id(b) == id(state)) {
                    s.recheck.push(c);
                }
            }
            return;
        }
        if blocks::is_hatch(state) || id(state).ends_with("_gate") {
            let open = blocks::prop(state, "open") != Some("true");
            let v = if open { "true" } else { "false" };
            let other = match blocks::prop(state, "half") {
                Some("lower") => 1,
                Some("upper") => -1,
                _ => 0,
            };
            for dy in if other == 0 { vec![0] } else { vec![0, other] } {
                let c = [at[0], at[1] + dy, at[2]];
                let Some(b) = s.pos(c).block().filter(|b| id(b) == id(state)) else { continue };
                let b = blocks::with(&b, "open", v);
                match s.pos(c).set_block(&b) {
                    Ok(()) => s.hatch(c, &b),
                    Err(e) => warn!("a door of {} is stuck: {e}", s.name),
                }
            }
            let what = if id(state).contains("trapdoor") { "wooden_trapdoor" } else { "wooden_door" };
            let l = s.spot(at.map(|v| v as f64));
            server::play_sound(&format!("minecraft:block.{what}.{}", if open { "open" } else { "close" }), l, 1.0, 1.0, None);
            return;
        }
        if blocks::is_burner(state) {
            let item = p.held_item.as_ref().map(|i| i.id.clone()).unwrap_or_default();
            if s.power.fuel < 0.0 || !s.power.needs_fuel() {
                return p.send_action_bar("§7This burner doesn't need fuel.");
            }
            match power::fuel(&item) {
                Some(worth) if p.game_mode == GameMode::Creative || server::take_item(p.id, &item, 1) > 0 => {
                    s.power.stoke(worth);
                    s.unsaved = true;
                    server::play_sound("minecraft:item.firecharge.use", p.location, 0.5, 1.3, None);
                }
                _ => {}
            }
            let left = (s.power.fuel / s.power.burners.max(1) as f64 / 20.0) as u64;
            return p.send_action_bar(&format!("§6Fuel remaining: {}:{:02} at full speed", left / 60, left % 60));
        }
        if let Some(st) = ship::station(state) {
            if let Err(e) = server::open_workstation(p.id, st) {
                warn!("{} cannot use the {} aboard: {e}", p.name, blocks::name(state));
            }
            return;
        }
        if ship::is_store(state) {
            let entity = s.id;
            let now = server::current_tick();
            match chest_for(&self.chests, p.id, entity, at, now) {
                Chest::Free => {}
                Chest::Opening => return,
                Chest::Taken(other) => {
                    let l = s.spot(at.map(|v| v as f64));
                    let near = |o: Player| o.location.dimension == l.dimension && (o.location.x - l.x).hypot(o.location.z - l.z).hypot(o.location.y - l.y) < REACH;
                    if server::get_player(other).is_some_and(near) {
                        return p.send_action_bar("§7Someone else is already using this chest.");
                    }
                    // (What they moved in it is written down already.)
                    self.chests.remove(&other);
                    server::close_menu(other);
                }
            }
            let Some(items) = s.pos(at).items() else { return };
            let slots = items.len().min(54);
            let mut menu = ItemMenu::new(&blocks::name(state), slots.div_ceil(9) as u8).open(0..slots as u32).hand_over();
            for (n, item) in items.into_iter().enumerate().take(slots) {
                if let Some(item) = item {
                    menu = menu.item(n as u32, item);
                }
            }
            match panels::show_menu(p, &menu) {
                Ok(menu) => {
                    self.chests.insert(p.id, Open { menu, ship: entity, at, slots, since: now });
                }
                Err(e) => warn!("a chest of a ship does not open: {e}"),
            }
        }
    }

    /// Writes down what a chest aboard holds now.
    fn stow(&self, o: &Open, items: &[MenuItem]) {
        let at = StructurePos::new(o.ship, o.at[0], o.at[1], o.at[2]);
        for n in 0..o.slots as u32 {
            let item = items.iter().find(|i| i.slot == n).map(|i| i.item.clone());
            if let Err(e) = server::set_structure_slot(at, n, item.as_ref()) {
                warn!("a chest aboard does not take slot {n}: {e}");
                if let Some(l) = at.center().zip(server::get_structure(o.ship)) {
                    if let Some(item) = item {
                        let _ = server::drop_item(&item, Location::in_dimension(l.1.at.dimension, l.0.x, l.0.y + 0.6, l.0.z));
                    }
                }
            }
        }
    }

    fn rename(&mut self, i: usize, name: &str) {
        let name: String = name.trim().chars().filter(|c| !c.is_control() && *c != '§').take(40).collect();
        if !name.is_empty() {
            self.ships[i].name = name;
            self.ships[i].save();
        }
    }

    fn ask_name(&mut self, p: &Player, was: &str, about: Asked) {
        let f = Form::input("Name Ship").text("Name", "The Sea Otter", was).submit("Save");
        if let Ok(f) = panels::show_form(p, &f) {
            self.forms.insert(f, about);
        }
    }

    fn answer(&mut self, topic: &str, payload: &str) {
        let Some((t, rest)) = payload.split_once(' ') else { return };
        let Some(t) = t.parse::<u32>().ok() else { return };
        let fits = |p: &Pending| {
            matches!((topic, p), ("create:plant", Pending::Plant(_)) | ("create:lifted", Pending::Lift(_)) | ("create:landed", Pending::Land(_)))
        };
        if !self.pending.get(&t).is_some_and(|(_, p)| fits(p)) {
            return;
        }
        match self.pending.remove(&t).map(|(_, p)| p) {
            Some(Pending::Plant(plan)) => {
                let burners = plan.blocks.iter().filter(|(_, s)| blocks::is_burner(s)).count();
                let power = Power::read(rest, burners, [plan.middle.x, plan.middle.y, plan.middle.z]);
                self.surveyed(plan, Some(power.unwrap_or_default()));
            }
            Some(Pending::Lift(plan)) => match rest.parse::<i32>() {
                Ok(id) => self.cast_off(plan, id),
                Err(_) => {
                    if let Some(p) = server::get_player(plan.who) {
                        p.send_message(&format!("§cFailed to launch ship: {}", rest.trim_start_matches("! ")));
                    }
                }
            },
            Some(Pending::Land(l)) => self.docked(l, Some(rest == "ok")),
            None => {}
        }
    }

    /// Questions nobody answered: there is no Create here.
    fn unanswered(&mut self) {
        let late: Vec<u32> = self.pending.iter().filter(|(_, (until, _))| self.tick > *until).map(|(t, _)| *t).collect();
        for t in late {
            match self.pending.remove(&t).map(|(_, p)| p) {
                Some(Pending::Plant(plan)) => self.surveyed(plan, None),
                Some(Pending::Lift(_)) => warn!("Create did not lift a ship"),
                Some(Pending::Land(l)) => self.docked(l, None),
                None => {}
            }
        }
    }
}

impl Plugin for Tidewright {
    fn content() -> Content {
        feats::content(content::content(), "tidewright", "minecraft:block/prismarine_bricks", &advancements::all())
    }

    fn enable() -> Result<Self, String> {
        worlds::storage(&["ship/", "berth/", "aboard/"]);
        permission::declare(SAIL, "Launch, steer, and dock ships", 0)?;
        permission::declare(GIVE, "Receive Tidewright parts with /vessel give", 2)?;
        Command::new("vessel")
            .description("Inspect, rename, or dock your ship")
            .usage("/vessel [info|dock|name <name>|list|give]")
            .register()?;
        // Everybody clicks on and digs up things all the time, and only a wheel ashore is of any interest here.
        for event in ["on_interact", "on_block_break"] {
            server::hear_on(event, &[blocks::HELM])?;
        }
        server::schedule(1, 1);
        server::publish(winds::ASK, "");
        info!("Tidewright is ready");
        Ok(Tidewright::default())
    }

    fn disable(&mut self) {
        for p in server::online_players() {
            self.remember(&p);
        }
        for s in &mut self.ships {
            s.rest();
            s.save();
        }
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick += 1;
        self.unanswered();
        self.sail();
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if from == "create" {
            self.answer(&topic, &payload);
        }
        if from == "tempest" && topic == winds::TOPIC {
            if let Err(e) = self.winds.hear(&payload, self.tick) {
                warn!("{topic}: {e}");
            }
        }
        if from == "groundswell" && topic == "groundswell:lift" {
            let mut words = payload.split(' ');
            let (id, lift) = (words.next().and_then(|w| w.parse::<i32>().ok()), words.next().and_then(|w| w.parse::<f64>().ok()));
            if let (Some(id), Some(lift)) = (id, lift) {
                if let Some(s) = self.ships.iter_mut().find(|s| s.id == id) {
                    s.heave = lift.clamp(-8.0, 8.0);
                }
            }
        }
        match topic.as_str() {
            // `<structure> <x> <y> <z> <power> <who>`: Powderkeg's guns hit something that moves.
            "powderkeg:hull" => {
                let n: Vec<f64> = payload.split(' ').take(5).filter_map(|w| w.parse().ok()).collect();
                if let [ship, x, y, z, power] = n[..] {
                    let tick = self.tick;
                    if let Some(s) = self.ships.iter_mut().find(|s| s.id == ship as i32) {
                        s.struck([x, y, z].map(|v| v as i32), power.clamp(0.0, 4.0), tick);
                    }
                }
            }
            // `<structure> <name>`: another plugin put a ship to sea.
            "tidewright:launch" => {
                if let Some((ship, name)) = payload.split_once(' ') {
                    if let Some(ship) = ship.parse::<i32>().ok().filter(|e| !self.ships.iter().any(|s| s.id == *e)) {
                        self.others.remove(&ship);
                        if let Some(mut s) = Ship::take_on(ship, Some(Saved { name: name.to_string(), ..Saved::default() })) {
                            s.launched();
                            s.look_round(&server::online_players(), self.tick);
                            self.ships.push(s);
                        }
                    }
                }
            }
            // `<structure> <throttle> <turn>`: what her crew does at the wheel. It counts for three seconds.
            "tidewright:steer" => {
                let n: Vec<f64> = payload.split(' ').filter_map(|w| w.parse().ok()).collect();
                if let [ship, throttle, turn] = n[..] {
                    let tick = self.tick;
                    if let Some(s) = self.ships.iter_mut().find(|s| s.id == ship as i32) {
                        s.ordered(throttle, turn, tick);
                    }
                }
            }
            // `<structure>`: the plugin that launched her takes her out of the world again.
            "tidewright:scuttle" => {
                if let Some(i) = payload.parse::<i32>().ok().and_then(|e| self.ships.iter().position(|s| s.id == e)) {
                    let mut s = self.ships.remove(i);
                    s.unsaved = false;
                    s.rest();
                    store::forget(&s.uuid);
                    server::remove_entity(s.id);
                }
            }
            // `<structure>`: her crew mends a hole.
            "tidewright:mend" => {
                if let Some(s) = payload.parse::<i32>().ok().and_then(|e| self.ships.iter_mut().find(|s| s.id == e)) {
                    s.mend(s.helm_at, i32::MAX, None);
                }
            }
            _ => {}
        }
        Outcome::Allow
    }

    /// `ship` `<structure>`: how a ship is.
    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        if question != "ship" {
            return Reply::Pass;
        }
        match details.parse::<i32>().ok().and_then(|e| self.ships.iter().find(|s| s.id == e)) {
            Some(s) => Reply::Answer(s.told()),
            None => Reply::Refuse("that is no ship".into()),
        }
    }

    fn on_interact(&mut self, player: Player, hand: Hand, _item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(pos) = block else { return Outcome::Allow };
        // Sneaking builds onto the wheel instead of using it.
        if hand != Hand::MainHand || player.sneaking || id(&server::get_block(pos)) != blocks::HELM {
            return Outcome::Allow;
        }
        if self.first_use(player.id) {
            if !player.has_permission(SAIL) {
                player.send_message(NO_SAIL);
            } else if let Err(e) = self.survey(player.id, pos, true) {
                player.send_message(&format!("§c{e}"));
            }
        }
        Outcome::Cancel
    }

    fn on_block_break(&mut self, _player: Player, pos: BlockPos, block: String) -> Outcome {
        if id(&block) == blocks::HELM {
            storage::delete(&berth_key(&pos));
        }
        Outcome::Allow
    }

    fn on_structure_click(&mut self, player: Player, click: StructureClick) -> Outcome {
        let at = click.target.pos;
        let Some(i) = self.ships.iter().position(|s| s.id == at.structure) else { return Outcome::Allow };
        if click.attack || click.hand != Hand::MainHand || !self.first_use(player.id) {
            return Outcome::Allow;
        }
        self.click(&player, i, [at.x, at.y, at.z], &click.target.block);
        Outcome::Allow
    }

    fn on_menu_change(&mut self, player: Player, menu: u32, _slots: Vec<u32>) -> Outcome {
        if let Some(o) = self.chests.get(&player.id).filter(|o| o.menu == menu) {
            self.stow(o, &server::menu_items(player.id));
        }
        Outcome::Allow
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, items: Vec<MenuItem>) -> Outcome {
        if self.chests.get(&player.id).is_some_and(|o| o.menu == menu) {
            if let Some(o) = self.chests.remove(&player.id) {
                self.stow(&o, &items);
            }
        }
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        let Some(asked) = self.forms.remove(&form) else { return Outcome::Allow };
        let steers = |me: &Self, uuid: &str| me.ships.iter().position(|s| s.uuid == uuid && s.pilot == Some(player.id));
        let text = |r: &FormResponse| match r {
            FormResponse::Values(v) => match v.first() {
                Some(FormValue::Text(t)) => Some(t.clone()),
                _ => None,
            },
            _ => None,
        };
        match (asked, &response) {
            (Asked::CastOff(helm), FormResponse::Button(n @ 0..=1)) => {
                if player.location.dimension != helm.dimension || player.location.distance(&helm.center()) > 10.0 {
                    player.send_message("§cYou are too far from the wheel.");
                } else if *n == 1 {
                    let was = storage::get(&berth_key(&helm)).unwrap_or_default();
                    self.ask_name(&player, &was, Asked::Berth(helm));
                } else if let Err(e) = self.survey(player.id, helm, false) {
                    player.send_message(&format!("§c{e}"));
                }
            }
            (Asked::Berth(helm), r) => {
                if let Some(name) = text(r) {
                    let name: String = name.trim().chars().filter(|c| !c.is_control() && *c != '§').take(40).collect();
                    if !name.is_empty() && id(&server::get_block(helm)) == blocks::HELM {
                        let _ = storage::set(&berth_key(&helm), name);
                    }
                    if let Err(e) = self.survey(player.id, helm, true) {
                        player.send_message(&format!("§c{e}"));
                    }
                }
            }
            (Asked::Aboard(uuid), FormResponse::Button(0)) => {
                if let Some(i) = steers(self, &uuid) {
                    if let Err(e) = self.dock(i, Some(player.id)) {
                        player.send_message(&format!("§c{e}"));
                    }
                }
            }
            (Asked::Aboard(uuid), FormResponse::Button(1)) => {
                if let Some(i) = steers(self, &uuid) {
                    let was = self.ships[i].name.clone();
                    self.ask_name(&player, &was, Asked::Rename(uuid));
                }
            }
            (Asked::Rename(uuid), r) => {
                if let (Some(i), Some(name)) = (steers(self, &uuid), text(r)) {
                    self.rename(i, &name);
                }
            }
            _ => {}
        }
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        let key = format!("aboard/{}", player.uuid);
        if let Some(was) = storage::get(&key) {
            storage::delete(&key);
            let w: Vec<&str> = was.split(' ').collect();
            if let [uuid, x, y, z] = w[..] {
                let at = [x, y, z].map(|v| v.parse().unwrap_or(0.0));
                self.returning.push((player.id, uuid.to_string(), at, self.tick + 200));
            }
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.remember(&player);
        for s in self.ships.iter_mut().filter(|s| s.pilot == Some(player.id)) {
            s.let_go();
        }
        self.chests.remove(&player.id);
        self.last_use.remove(&player.id);
        self.returning.retain(|r| r.0 != player.id);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let all = |me: &Self| {
            for s in &me.ships {
                let p = s.m.pos;
                server::reply(&format!("§e{}§7: {} blocks at {:.1}, {:.1}, {:.1} (yaw {:.0}°){}", s.name, s.hull.blocks.len(), p[0], p[1], p[2], s.m.yaw, if s.awake { "" } else { " (idle)" }));
            }
            server::reply(&format!("§7{} active ships in loaded chunks", me.ships.len()));
        };
        let CommandSender::Player(p) = sender else {
            all(self);
            return Outcome::Allow;
        };
        let steering = self.ships.iter().position(|s| s.pilot == Some(p.id));
        match args.first().map(String::as_str) {
            None | Some("info") => match self.aboard(&p) {
                Some(i) => {
                    let s = &self.ships[i];
                    server::reply(&format!("§e{}\n§r{}", s.name, report(&s.hull, &s.rig, &s.power)));
                    if let Some(t) = s.trouble() {
                        server::reply(&t);
                    }
                }
                None => server::reply("§7You're not aboard a ship. Build a hull around a Ship's Wheel and right-click it."),
            },
            Some("dock") => match steering {
                Some(i) => {
                    if let Err(e) = self.dock(i, Some(p.id)) {
                        server::reply(&format!("§c{e}"));
                    }
                }
                None => server::reply("§cYou must be at the wheel to dock the ship."),
            },
            Some("name") if args.len() > 1 => match steering {
                Some(i) => self.rename(i, &args[1..].join(" ")),
                None => server::reply("§cYou must be at the wheel to rename the ship."),
            },
            Some("list") if p.op_level >= 2 => all(self),
            Some("give") => {
                if !p.has_permission(GIVE) {
                    server::reply("§cYou don't have permission to spawn ship parts (requires tidewright.give).");
                    return Outcome::Allow;
                }
                for (item, n) in [
                    ("helm", 1),
                    ("screw", 4),
                    ("rudder", 4),
                    ("oar", 8),
                    ("canvas", 64),
                    ("ballast_tank", 16),
                    ("bilge_pump", 2),
                    ("deep_lamp", 4),
                    ("sounder", 1),
                    ("bollard", 8),
                    ("plating", 64),
                    ("plating", 64),
                    ("plating", 64),
                ] {
                    let _ = p.give(&format!("tidewright:{item}"), n);
                }
                server::reply("§3Ship parts added to your inventory. §7Place the Ship's Wheel on a hull and right-click it to launch.");
            }
            Some(_) => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let last = args.last().map(String::as_str).unwrap_or("");
        (args.len() <= 1).then(|| ["info", "dock", "name", "list", "give"].iter().filter(|o| o.starts_with(last)).map(|o| o.to_string()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chest_is_taken_by_others_alone() {
        let open = |at, since| Open { menu: 1, ship: 7, at, slots: 27, since };
        let mut chests = HashMap::from([(1, open([0, 1, 2], 100))]);
        // The click that opened it goes on, or comes again.
        assert_eq!(chest_for(&chests, 1, 7, [0, 1, 2], 100), Chest::Opening);
        assert_eq!(chest_for(&chests, 1, 7, [0, 1, 2], 119), Chest::Opening);
        // They do not see it.
        assert_eq!(chest_for(&chests, 1, 7, [0, 1, 2], 120), Chest::Free);
        // Another chest, and another ship's.
        assert_eq!(chest_for(&chests, 1, 7, [0, 1, 3], 101), Chest::Free);
        assert_eq!(chest_for(&chests, 2, 8, [0, 1, 2], 101), Chest::Free);
        assert_eq!(chest_for(&chests, 2, 7, [0, 1, 2], 500), Chest::Taken(1));
        chests.remove(&1);
        assert_eq!(chest_for(&chests, 2, 7, [0, 1, 2], 500), Chest::Free);
    }
}
