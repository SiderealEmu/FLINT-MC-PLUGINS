//! Events and commands.

use crate::config::Config;
use crate::content::{self, STONE};
use crate::place::Spot;
use crate::store::{self, Grave, Kept};
use crate::{advancements, place};
use flint_plugin::prelude::*;
use flint_plugin::{permission, warn};
use std::collections::HashMap;

pub const ADMIN: &str = "gravestones.admin";
const LOOK_TEST: &str = include_str!("../testbench/gravestones.toml");
/// Graves this near to somebody are looked after.
const NEAR: f64 = 64.0;
/// How near somebody is when clicks are listened to: each click of any player costs the server a little until then.
const REACH: f64 = 24.0;
/// From here on the words over a stone show.
const READABLE: f64 = 16.0;
/// Who sneaks this near to their grave opens it.
const BESIDE: f64 = 2.6;
/// So many graves of a player are marked, the newest.
const MARKED: usize = 5;
/// Clicks matter only where a grave is near, and cost nothing elsewhere.
const CLICKS: [&str; 3] = ["on_interact", "on_block_hit", "on_block_break"];
/// The last slot of the pack, before what one wears.
const PACK: usize = 36;

pub struct Gravestones {
    cfg: Config,
    graves: Vec<Grave>,
    /// The words over a stone: by the grave's number, the display's.
    labels: HashMap<i64, i32>,
    /// Where each player stood last, by their number.
    ground: HashMap<i32, Location>,
    /// The grave somebody just got, until they are back.
    fresh: HashMap<String, i64>,
    /// Where they came back.
    woke: HashMap<String, Location>,
    /// Who was told how to open the grave they stand at.
    hinted: HashMap<i32, i64>,
    hears: bool,
}

/// Points of experience for so many levels, as the game counts them.
fn points(level: i32) -> u32 {
    let l = f64::from(level.max(0));
    let p = if l <= 16.0 {
        l * l + 6.0 * l
    } else if l <= 31.0 {
        2.5 * l * l - 40.5 * l + 360.0
    } else {
        4.5 * l * l - 162.5 * l + 2220.0
    };
    p as u32
}

/// Which way something is: x goes to the east, z to the south.
fn way(dx: f64, dz: f64) -> &'static str {
    let n = (dx.atan2(-dz).to_degrees() / 45.0).round().rem_euclid(8.0) as usize;
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][n % 8]
}

fn world(d: Dimension) -> String {
    match d {
        Dimension::Overworld => "the Overworld".into(),
        Dimension::Nether => "the Nether".into(),
        Dimension::TheEnd => "the End".into(),
        d => d.id(),
    }
}

/// Where a grave is, for somebody who stands at `from`.
fn whereabouts(at: BlockPos, from: &Location) -> String {
    let place = format!("§f{} {} {}§7", at.x, at.y, at.z);
    if at.dimension != from.dimension {
        return format!("{place} in {}", world(at.dimension));
    }
    let to = at.center();
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let far = dx.hypot(dz);
    if far < 3.0 { format!("{place}, right here") } else { format!("{place}, {} blocks {}", far.round(), way(dx, dz)) }
}

/// The message of a death without the name it begins with.
fn how(message: &str, name: &str) -> String {
    let m = message.trim();
    m.strip_prefix(name).map_or(m, str::trim_start).to_string()
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

impl Gravestones {
    fn listen(&mut self, hears: bool) {
        if self.hears != hears {
            self.hears = hears;
            for e in CLICKS {
                if let Err(e) = server::hear(e, hears) {
                    warn!("{e}");
                }
            }
        }
    }

    fn may_open(&self, g: &Grave, p: &Player) -> bool {
        let minutes = self.cfg.others_after_minutes;
        g.uuid == p.uuid || minutes > 0 && server::game_time() as i64 >= g.died + minutes as i64 * 1200 || p.sneaking && p.has_permission(ADMIN)
    }

    // ---------- where the graves are ----------

    /// Shows a player the way to their graves, on the bar and on their map.
    fn mark(&self, p: &Player) {
        for g in self.graves.iter().rev().filter(|g| g.uuid == p.uuid).take(MARKED) {
            if self.cfg.marks
                && let Err(e) = p.set_mark(&format!("grave{}", g.id), &Mark::at(g.at).icon("gravestones:grave"))
            {
                warn!("no mark for a grave of {}: {e}", p.name);
            }
            let body = serde_json::json!({"id": format!("grave-{}", g.id), "name": "Your grave", "world": g.at.dimension.id(), "x": g.at.x, "y": g.at.y, "z": g.at.z, "icon": "skull", "color": "white", "for": p.uuid});
            server::publish("maps:marker", &body.to_string());
        }
    }

    fn unmark(&self, g: &Grave) {
        if let Some(p) = server::player_by_uuid(&g.uuid) {
            p.remove_mark(&format!("grave{}", g.id));
        }
        server::publish("maps:marker", &serde_json::json!({"id": format!("grave-{}", g.id), "remove": true}).to_string());
    }

    // ---------- the stone ----------

    /// Puts a stone up for `g`, near where it says, and says there where that is.
    fn put_up(&self, g: &mut Grave, p: Option<&Player>) -> Result<(), String> {
        let d = g.at.dimension;
        let info = d.info().ok_or("there is no such world")?;
        let (low, high) = (info.lowest, info.highest);
        let see = |(x, y, z): (i32, i32, i32)| place::spot(BlockPos::in_dimension(d, x, y, z));
        let at = (g.at.x, g.at.y, g.at.z);
        // (One that stood before stands in the same place again if it is free, also where the ground has gone.)
        let again = g.id != 0 && matches!(see(at), Spot::Open | Spot::Water);
        let mut found = if again { Some(at) } else { place::find(at, low, high, &see) };
        // Lost in the void: where they last stood.
        if found.is_none()
            && let Some(l) = p.and_then(|p| self.ground.get(&p.id)).filter(|l| l.dimension == d)
        {
            let b = l.block();
            found = place::find((b.x, b.y, b.z), low, high, &see);
        }
        // Nowhere at all: in the air, where one can build to.
        let (x, y, z) = found.unwrap_or((g.at.x, g.at.y.clamp(low + 64, high), g.at.z));
        g.at = BlockPos::in_dimension(d, x, y, z);
        g.was = server::get_block(g.at);
        if g.look.is_empty() {
            g.look = content::look_for(&server::get_block(g.at.offset(0, -1, 0)), &d.id(), y).into();
        }
        server::set_block(g.at, &format!("{STONE}[facing={},look={}]", g.facing, g.look))
    }

    /// A stone that is gone (a command, a rolled back world) is put up again: what it stands for is still there.
    fn look_after(&mut self, i: usize) {
        let g = &self.graves[i];
        if !server::is_loaded(g.at) || server::get_block(g.at).starts_with(STONE) {
            return;
        }
        let mut g = g.clone();
        match self.put_up(&mut g, None).and_then(|()| store::moved(&g)) {
            Ok(()) => {
                self.unlabel(g.id);
                self.graves[i] = g;
                if let Some(p) = server::player_by_uuid(&self.graves[i].uuid) {
                    self.mark(&p);
                }
            }
            Err(e) => warn!("the stone of grave {} cannot be put up again: {e}", g.id),
        }
    }

    fn label(&mut self, i: usize) {
        let g = &self.graves[i];
        if self.labels.get(&g.id).is_some_and(|id| server::get_entity(*id).is_some()) {
            return;
        }
        let how = if g.how.is_empty() { String::new() } else { format!("\n§7{}", g.how) };
        let data = format!(
            "{{Tags:[\"gravestones\"],text:{{text:{}}},billboard:\"vertical\",line_width:160,background:0,shadow:1b,transformation:{{translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],scale:[0.6f,0.6f,0.6f],right_rotation:[0f,0f,0f,1f]}}}}",
            quoted(&format!("§f{}{how}", g.name))
        );
        let c = g.at.center();
        let at = Location { y: f64::from(g.at.y) + 1.2, yaw: 0.0, pitch: 0.0, ..c };
        match server::spawn_entity("minecraft:text_display", at, Some(&data)) {
            Ok(id) => {
                let _ = server::set_saved(id, false);
                self.labels.insert(g.id, id);
            }
            Err(e) => warn!("no words over grave {}: {e}", g.id),
        }
    }

    fn unlabel(&mut self, id: i64) {
        if let Some(e) = self.labels.remove(&id) {
            server::remove_entity(e);
        }
    }

    // ---------- into the grave ----------

    /// What a dying player had goes into a grave: true if there is one now.
    fn bury(&mut self, p: &Player, items: &[ItemStack], experience: u32) -> Result<(), String> {
        let kept = store::with_slots(items, &server::inventory(p.id));
        let mut g = Grave {
            id: 0,
            uuid: p.uuid.clone(),
            name: p.name.clone(),
            at: p.location.block(),
            facing: p.facing().name().into(),
            look: String::new(),
            was: "minecraft:air".into(),
            died: server::game_time() as i64,
            experience,
            how: String::new(),
        };
        self.put_up(&mut g, Some(p))?;
        if let Err(e) = store::add(&mut g, &kept) {
            let _ = server::set_block(g.at, &g.was);
            return Err(e);
        }
        self.fresh.insert(p.uuid.clone(), g.id);
        self.graves.push(g);
        self.listen(true);
        self.mark(p);
        Ok(())
    }

    // ---------- and out of it ----------

    /// Gives a player what is in a grave: each thing back into its slot, the rest where there is room.
    fn take(&mut self, i: usize, p: &Player) {
        let g = self.graves[i].clone();
        let own = g.uuid == p.uuid;
        let items = match store::items(g.id) {
            Ok(items) => items,
            Err(e) => {
                warn!("grave {} cannot be read: {e}", g.id);
                p.send_message("§cThe grave does not open. Tell an operator.");
                return;
            }
        };
        let count = items.len();
        let left = give(p, items, own);
        // (Written down in the same moment, so that nothing is handed out twice.)
        let saved = if left.is_empty() { store::opened(g.id) } else { store::left(g.id, &left) };
        if let Err(e) = saved {
            warn!("grave {} was opened, but that cannot be saved: {e}", g.id);
        }
        if g.experience > 0 {
            server::give_experience(p.id, g.experience as i32);
        }
        let at = g.at.center();
        if !left.is_empty() {
            self.graves[i].experience = 0;
            if left.len() < count || g.experience > 0 {
                server::play_sound("minecraft:item.armor.equip_generic", at, 1.0, 0.8, None);
            }
            p.send_action_bar(&format!("§eYour pack is full. {} still in the grave.", if left.len() == 1 { "One thing is".into() } else { format!("{} things are", left.len()) }));
            return;
        }
        self.gone(i);
        server::play_sound("minecraft:block.gravel.break", at, 1.0, 0.7, None);
        server::play_sound("minecraft:particle.soul_escape", at, 2.0, 1.0, None);
        let _ = server::spawn_particle("minecraft:soul", at.offset(0.0, 0.3, 0.0), 12, Vec3::new(0.3, 0.3, 0.3), 0.04, None);
        if !own {
            p.send_action_bar(&format!("§7You have emptied the grave of §f{}§7.", g.name));
            if let Some(o) = server::player_by_uuid(&g.uuid) {
                o.send_message(&format!("§7Your grave at {} was opened by §f{}§7.", whereabouts(g.at, &o.location), p.name));
            }
            return;
        }
        p.send_action_bar("§aYou have everything back.");
        advancements::give(p, "back");
        if server::game_time() as i64 - g.died <= 1200 {
            advancements::give(p, "quick");
        }
        if self.woke.get(&p.uuid).is_some_and(|w| w.dimension == g.at.dimension && w.distance(&at) >= 2000.0) {
            advancements::give(p, "far");
        }
    }

    /// The stone goes, and what was there before is there again.
    fn gone(&mut self, i: usize) {
        let g = self.graves.remove(i);
        self.unmark(&g);
        self.unlabel(g.id);
        self.fresh.retain(|_, id| *id != g.id);
        if server::get_block(g.at).starts_with(STONE)
            && let Err(e) = server::set_block(g.at, &g.was).or_else(|_| server::set_block(g.at, "minecraft:air"))
        {
            warn!("the stone of grave {} cannot be taken away: {e}", g.id);
        }
    }

    /// Somebody touches a block. False if it is no grave.
    fn touched(&mut self, p: &Player, pos: BlockPos) -> bool {
        let Some(i) = self.graves.iter().position(|g| g.at == pos) else { return false };
        if p.game_mode == GameMode::Spectator {
            return true;
        }
        if self.may_open(&self.graves[i], p) {
            self.take(i, p);
            return true;
        }
        let g = &self.graves[i];
        let more = if p.has_permission(ADMIN) {
            " §8Sneak and click to open it.".into()
        } else if self.cfg.others_after_minutes > 0 {
            let left = (g.died + self.cfg.others_after_minutes as i64 * 1200 - server::game_time() as i64) / 1200 + 1;
            format!(" Only they can open it for {left} more minute{}.", if left == 1 { "" } else { "s" })
        } else {
            " Only they can open it.".into()
        };
        p.send_action_bar(&format!("§7Here lies §f{}§7.{more}", g.name));
        true
    }

    // ---------- commands ----------

    fn command(&mut self, sender: &CommandSender, args: &[&str]) -> Result<(), String> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let number = |t: &str| t.trim_start_matches('#').parse::<i64>().map_err(|_| "Give the number of a grave, as /graves of <player> shows it".to_string());
        match args {
            [] => {
                let p = sender.player().ok_or("Say whose: /graves of <player>")?;
                let own: Vec<&Grave> = self.graves.iter().rev().filter(|g| g.uuid == p.uuid).collect();
                if own.is_empty() {
                    server::reply("§7You have no grave. May it stay that way.");
                    return Ok(());
                }
                server::reply(&format!("§7You have {} grave{}:", own.len(), if own.len() == 1 { "" } else { "s" }));
                for g in own.iter().take(10) {
                    server::reply(&format!("§7- {}", whereabouts(g.at, &p.location)));
                }
                self.mark(p);
            }
            ["of", name] if admin => {
                let from = sender.player().map_or_else(server::spawn_location, |p| p.location);
                let mut any = false;
                for g in self.graves.iter().rev().filter(|g| g.name.eq_ignore_ascii_case(name)).take(10) {
                    server::reply(&format!("§f#{}§7 {}: {}", g.id, whereabouts(g.at, &from), g.how));
                    any = true;
                }
                for g in store::opened_of(name)? {
                    server::reply(&format!("§8#{} (opened) {}: {}", g.id, whereabouts(g.at, &from), g.how));
                    any = true;
                }
                if !any {
                    return Err(format!("{name} has no graves"));
                }
            }
            ["go", n] if admin => {
                let (g, _) = store::find(number(n)?)?.ok_or("There is no such grave")?;
                let p = sender.player().ok_or("Only players can go there")?;
                server::teleport(p.id, g.at.offset(0, 1, 0).center());
            }
            // For what went wrong: the grave stands again with all that was in it.
            ["restore", n] if admin => {
                let (mut g, open) = store::find(number(n)?)?.ok_or("There is no such grave")?;
                if !open {
                    return Err("That grave still stands".into());
                }
                store::close(g.id)?;
                g.look.clear();
                if server::is_loaded(g.at) {
                    self.put_up(&mut g, None)?;
                    store::moved(&g)?;
                }
                server::reply(&format!("§aGrave #{} of {} stands again at {} {} {}. Whoever has the things from it already gets them twice.", g.id, g.name, g.at.x, g.at.y, g.at.z));
                let owner = server::player_by_uuid(&g.uuid);
                self.graves.push(g);
                self.graves.sort_by_key(|g| g.id);
                self.listen(true);
                if let Some(p) = owner {
                    self.mark(&p);
                }
            }
            ["remove", n] if admin => {
                let n = number(n)?;
                let i = self.graves.iter().position(|g| g.id == n).ok_or("There is no such grave")?;
                store::opened(n)?;
                self.gone(i);
                server::reply(&format!("§aGrave #{n} is gone, with what was in it. For a week /graves restore {n} brings it back."));
            }
            ["reload"] if admin => {
                self.cfg = Config::load()?;
                server::reply("§aGravestones has read its settings again.");
            }
            _ if admin => return Err("/graves [of <player> | go <number> | restore <number> | remove <number> | reload]".into()),
            _ => return Err("/graves shows where your graves are".into()),
        }
        Ok(())
    }
}

/// Puts things into a player's slots: first those that have their own free, then the others. What finds no room comes back.
fn give(p: &Player, items: Vec<Kept>, own: bool) -> Vec<Kept> {
    let mut free: Vec<bool> = server::inventory(p.id).iter().map(Option::is_none).collect();
    let put = |slot: usize, k: &Kept, free: &mut Vec<bool>| {
        let done = free.get(slot) == Some(&true) && server::set_slot(p.id, slot as u8, Some(&k.item())).inspect_err(|e| warn!("a thing stays in its grave: {e}")).is_ok();
        if done {
            free[slot] = false;
        }
        done
    };
    let homeless: Vec<Kept> = items.into_iter().filter(|k| !(own && k.slot().is_some_and(|s| put(s.into(), k, &mut free)))).collect();
    homeless
        .into_iter()
        .filter(|k| {
            let room = free.iter().take(PACK).position(|f| *f);
            !room.is_some_and(|s| put(s, k, &mut free))
        })
        .collect()
}

impl Plugin for Gravestones {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Gravestones".into(), ..info }
    }

    fn content() -> Content {
        content::content()
    }

    fn enable() -> Result<Gravestones, String> {
        let graves = store::open()?;
        let cfg = Config::load()?;
        permission::declare(ADMIN, "Open, find, restore and remove the graves of others, change the plugin's settings", 2)?;
        Command::new("graves").description("Where your graves are").usage("/graves").register()?;
        server::publish("testbench:test", LOOK_TEST);
        server::schedule(20, 20);
        for e in CLICKS {
            server::hear(e, false)?;
        }
        let g = Gravestones { cfg, graves, labels: HashMap::new(), ground: HashMap::new(), fresh: HashMap::new(), woke: HashMap::new(), hinted: HashMap::new(), hears: false };
        server::online_players().iter().for_each(|p| g.mark(p));
        Ok(g)
    }

    fn disable(&mut self) {
        for (_, id) in self.labels.drain() {
            server::remove_entity(id);
        }
    }

    fn on_player_drops(&mut self, player: Player, mut drops: PlayerDrops) -> PlayerDropsOutcome {
        if self.cfg.not_in.contains(&player.location.dimension.id()) {
            return PlayerDropsOutcome::Allow;
        }
        // (Nothing falls where the game rule lets them keep it all.)
        let (keep, leave) = (&self.cfg.keep, &self.cfg.leave);
        let (stay, items): (Vec<ItemStack>, Vec<ItemStack>) = std::mem::take(&mut drops.items).into_iter().partition(|i| keep.contains(&i.id) || leave.contains(&i.id));
        let (stay, on_ground): (Vec<ItemStack>, Vec<ItemStack>) = stay.into_iter().partition(|i| keep.contains(&i.id));
        if items.is_empty() {
            if stay.is_empty() {
                return PlayerDropsOutcome::Allow;
            }
        } else {
            let experience = if self.cfg.all_experience && !drops.keep_levels { points(player.level) } else { drops.experience };
            match self.bury(&player, &items, experience) {
                Ok(()) => drops.experience = 0,
                Err(e) => {
                    // Then it all falls, as it always did.
                    warn!("no grave for {}: {e}", player.name);
                    drops.items = items;
                }
            }
        }
        drops.keep.extend(stay);
        drops.items.extend(on_ground);
        PlayerDropsOutcome::Change(drops)
    }

    fn on_death(&mut self, player: Player, message: String) -> Outcome {
        self.woke.remove(&player.uuid);
        if let Some(id) = self.fresh.get(&player.uuid)
            && let Some(g) = self.graves.iter_mut().find(|g| g.id == *id)
        {
            g.how = how(&message, &player.name);
            if let Err(e) = store::told(g.id, &g.how) {
                warn!("{e}");
            }
            advancements::give(&player, "first");
            if self.graves.iter().filter(|g| g.uuid == player.uuid).count() >= 3 {
                advancements::give(&player, "three");
            }
        }
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        self.ground.remove(&player.id);
        self.woke.insert(player.uuid.clone(), player.location);
        if let Some(id) = self.fresh.remove(&player.uuid)
            && let Some(g) = self.graves.iter().find(|g| g.id == id)
        {
            player.send_message(&format!("§7A gravestone keeps your things at {}. Click it to have them back.", whereabouts(g.at, &player.location)));
        }
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        self.mark(&player);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.ground.remove(&player.id);
        self.hinted.remove(&player.id);
        self.woke.remove(&player.uuid);
        for g in self.graves.iter().filter(|g| g.uuid == player.uuid) {
            server::publish("maps:marker", &serde_json::json!({"id": format!("grave-{}", g.id), "remove": true}).to_string());
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, _item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(pos) = block else { return Outcome::Allow };
        if hand == Hand::OffHand {
            return if self.graves.iter().any(|g| g.at == pos) { Outcome::Cancel } else { Outcome::Allow };
        }
        if self.touched(&player, pos) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_block_hit(&mut self, player: Player, pos: BlockPos, _block: String, _face: Direction) -> Outcome {
        if self.touched(&player, pos) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_block_break(&mut self, _player: Player, pos: BlockPos, _block: String) -> Outcome {
        if self.graves.iter().any(|g| g.at == pos) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let players = server::online_players();
        for p in &players {
            if p.health > 0.0 && server::on_ground(p.id) {
                self.ground.insert(p.id, p.location);
            }
        }
        if self.graves.is_empty() {
            self.listen(false);
            return Outcome::Allow;
        }
        // How far the nearest player is from each grave, and its owner if they are near.
        let mut near: Vec<(i64, f64, Option<(&Player, f64)>)> = Vec::new();
        for g in &self.graves {
            let at = g.at.center();
            let far = |p: &Player| if p.location.dimension == g.at.dimension { p.location.distance(&at) } else { f64::MAX };
            let first = players.iter().map(far).fold(f64::MAX, f64::min);
            if first <= NEAR {
                let owner = players.iter().find(|p| p.uuid == g.uuid).map(|p| (p, far(p))).filter(|o| o.1 <= NEAR);
                near.push((g.id, first, owner));
            }
        }
        self.listen(near.iter().any(|n| n.1 <= REACH));
        let off: Vec<i64> = self.labels.keys().copied().filter(|id| !near.iter().any(|n| n.0 == *id && n.1 <= READABLE)).collect();
        off.into_iter().for_each(|id| self.unlabel(id));
        for (id, first, owner) in near {
            let Some(i) = self.graves.iter().position(|g| g.id == id) else { continue };
            self.look_after(i);
            if first <= READABLE {
                self.label(i);
            }
            let Some((p, far)) = owner.filter(|o| o.0.health > 0.0 && o.0.game_mode != GameMode::Spectator) else { continue };
            let at = self.graves[i].at.center();
            if self.cfg.wisps && far <= 32.0 {
                let _ = server::spawn_particle("minecraft:soul_fire_flame", at.offset(0.0, 1.0, 0.0), 5, Vec3::new(0.12, 0.7, 0.12), 0.01, Some(p.id));
            }
            if far <= BESIDE && p.sneaking {
                // (Also where a click is not heard, as within the server's spawn protection.)
                self.take(i, p);
            } else if far <= 5.0 && self.hinted.insert(p.id, id) != Some(id) {
                p.send_action_bar("§7Click the stone, or sneak beside it, to have your things back");
            }
        }
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, _payload: String) -> Outcome {
        match topic.as_str() {
            "maps:ready" if from == "maps" => server::online_players().iter().for_each(|p| self.mark(p)),
            "testbench:tests?" => server::publish("testbench:test", LOOK_TEST),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = self.command(&sender, &args) {
            server::refuse(&e);
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            return Some(Vec::new());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut words: Vec<String> = match args[..] {
            [_] => ["of", "go", "restore", "remove", "reload"].map(String::from).to_vec(),
            ["of", _] => server::online_players().into_iter().map(|p| p.name).chain(self.graves.iter().map(|g| g.name.clone())).collect(),
            ["go" | "remove", _] => self.graves.iter().rev().take(20).map(|g| g.id.to_string()).collect(),
            _ => Vec::new(),
        };
        words.sort();
        words.dedup();
        let last = args.last().map(|a| a.to_lowercase()).unwrap_or_default();
        words.retain(|w| w.to_lowercase().starts_with(&last));
        Some(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_as_the_game_counts_them() {
        assert_eq!([0, 1, 16, 17, 30, 31, 32, 50].map(points), [0, 7, 352, 394, 1395, 1507, 1628, 5345]);
    }

    #[test]
    fn ways() {
        assert_eq!([way(0.0, -5.0), way(5.0, 0.0), way(-5.0, 5.0), way(0.1, 9.0)], ["north", "east", "south-west", "south"]);
    }

    #[test]
    fn epitaphs() {
        assert_eq!(how("Wilson was slain by Zombie", "Wilson"), "was slain by Zombie");
        assert_eq!(how("Something else", "Wilson"), "Something else");
    }
}
