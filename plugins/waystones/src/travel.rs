//! Getting a player, and who follows them, from one place to another: what a trip costs,
//! whether it may be made, where one lands, and the wait before an item works.

use crate::config::Config;
use crate::content::{self, Arrival};
use crate::cost;
use crate::data;
use crate::plugin::Waystones;
use crate::store::{Access, Point, Spot, dim_code, dim_name, pos, up};
use flint_plugin::prelude::*;

/// Where a trip goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Dest {
    Point(i64),
    /// Where the player last died, with a memorial charm.
    Memorial,
    /// Another player, by a tether.
    Player(String),
}

/// What makes a trip possible.
#[derive(Clone, Debug, PartialEq)]
pub enum Via {
    /// A waystone, sharestone or portstone at this block.
    Stone(Spot),
    WarpStone,
    WarpScroll,
    ReturnScroll,
    /// A scroll bound to a stone.
    Bound(i64),
    PortalScroll,
    Plate(Spot),
    Portal,
    /// The number of the tether.
    Tether(i64),
    Command,
}

impl Via {
    /// The item that is used, and the number it carries (to use the right one).
    pub fn item(&self) -> Option<(&'static str, Option<(&'static str, i64)>)> {
        Some(match self {
            Via::WarpStone => (content::WARP_STONE, None),
            Via::WarpScroll => (content::WARP_SCROLL, None),
            Via::ReturnScroll => (content::RETURN_SCROLL, None),
            Via::Bound(id) => (content::BOUND_SCROLL, Some(("ws_point", *id))),
            Via::PortalScroll => (content::PORTAL_SCROLL, None),
            Via::Tether(id) => (content::TETHER_FEATHER, Some(("ws_tether", *id))),
            _ => return None,
        })
    }

    fn free(&self) -> bool {
        matches!(self, Via::WarpScroll | Via::ReturnScroll | Via::Bound(_) | Via::PortalScroll | Via::Plate(_) | Via::Command)
    }
}

/// An item at work.
pub struct Charge {
    pub dest: Dest,
    pub via: Via,
    pub start: Location,
    pub left: u32,
    pub total: u32,
}

/// A trip into a dimension nobody was in: whether the stone still stands is seen there.
pub struct Landing {
    pub player: i32,
    pub point: i64,
    pub back: Location,
    pub paid: i32,
    pub due: u64,
}

/// Where one lands at a stone.
pub enum Spotted {
    Safe(Location),
    /// Its dimension is not running, so nothing there can be looked at yet.
    Unseen(Location),
    Gone,
    Blocked,
}

/// Nothing there stops a body or hurts it.
pub fn passable(block: &str) -> bool {
    let b = block.split('[').next().unwrap_or("").trim_start_matches("minecraft:");
    const EXACT: [&str; 40] = [
        "air", "cave_air", "void_air", "short_grass", "tall_grass", "short_dry_grass", "tall_dry_grass", "fern", "large_fern", "dead_bush", "bush", "firefly_bush", "leaf_litter",
        "wildflowers", "pink_petals", "dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "oxeye_daisy", "cornflower", "lily_of_the_valley", "torchflower", "sunflower", "lilac",
        "rose_bush", "peony", "brown_mushroom", "red_mushroom", "crimson_fungus", "warped_fungus", "crimson_roots", "warped_roots", "nether_sprouts", "snow", "vine", "torch", "lever",
        "tripwire",
    ];
    if b == "snow" {
        // A thin layer only.
        return ["layers=1", "layers=2"].iter().any(|l| block.contains(l)) || !block.contains('[');
    }
    EXACT.contains(&b) || ["_tulip", "_sapling", "_carpet", "_torch", "_sign", "_button", "_pressure_plate", "rail", "_banner"].iter().any(|s| b.ends_with(s))
}

/// One can stand on it without harm.
pub fn floor(block: &str) -> bool {
    let b = block.split('[').next().unwrap_or("").trim_start_matches("minecraft:");
    !passable(block)
        && !["lava", "water", "magma_block", "campfire", "cactus", "fire", "sweet_berry", "pointed_dripstone", "powder_snow", "cobweb", "bubble_column", "fence", "_wall", "portal"]
            .iter()
            .any(|s| b.contains(s))
}

fn stands(s: Spot) -> bool {
    floor(&server::get_block(pos(up(s, -1)))) && passable(&server::get_block(pos(s))) && passable(&server::get_block(pos(up(s, 1))))
}

/// The step one takes going a way (0 south, 1 west, 2 north, 3 east).
pub fn step(way: u8) -> (i32, i32) {
    [(0, 1), (-1, 0), (0, -1), (1, 0)][way as usize & 3]
}

/// Which of the four ways a yaw looks.
pub fn way_of(yaw: f32) -> u8 {
    (yaw / 90.0).round().rem_euclid(4.0) as u8 & 3
}

fn standing(s: Spot, yaw: f32) -> Location {
    Location { yaw, ..Location::in_dimension(crate::store::dim_of(s.0), s.1 as f64 + 0.5, s.2 as f64, s.3 as f64 + 0.5) }
}

/// A place to stand at a stone: before its front, then beside and around it. On a plate:
/// on top.
pub fn landing(p: &Point) -> Spotted {
    let yaw = p.front as f32 * 90.0;
    let (dx, dz) = step(p.front);
    let plate = p.part == content::Part::Plate;
    let front = if plate { up(p.at, 1) } else { (p.at.0, p.at.1 + dx, p.at.2, p.at.3 + dz) };
    let here = content::Part::parse(&server::get_block(pos(p.at)));
    if here != Some(p.part) {
        return if server::is_loaded(pos(p.at)) { Spotted::Gone } else { Spotted::Unseen(standing(front, yaw)) };
    }
    if plate {
        let clear = passable(&server::get_block(pos(front))) && passable(&server::get_block(pos(up(front, 1))));
        return if clear { Spotted::Safe(standing(front, yaw)) } else { Spotted::Blocked };
    }
    let mut around: Vec<(i32, i32)> = Vec::new();
    for reach in 1..=3i32 {
        for x in -reach..=reach {
            for z in -reach..=reach {
                if i32::max(x.abs(), z.abs()) == reach {
                    around.push((x, z));
                }
            }
        }
    }
    // The nearest first, and of those the ones before the front.
    around.sort_by_key(|&(x, z)| ((x * x + z * z) * 4 - (x * dx + z * dz), x, z));
    for (x, z) in around {
        for y in [0, 1, -1, 2, -2] {
            let s = (p.at.0, p.at.1 + x, p.at.2 + y, p.at.3 + z);
            if stands(s) {
                return Spotted::Safe(standing(s, yaw));
            }
        }
    }
    Spotted::Blocked
}

/// A safe place within a few blocks of a point.
pub fn safe_near(at: &Location, reach: i32) -> Option<Location> {
    let b = at.block();
    let c = crate::store::spot(b);
    let mut all = Vec::new();
    for x in -reach..=reach {
        for y in -reach..=reach {
            for z in -reach..=reach {
                all.push((x * x + y * y + z * z, x, y, z));
            }
        }
    }
    all.sort_unstable();
    all.into_iter().map(|(_, x, y, z)| (c.0, c.1 + x, c.2 + y, c.3 + z)).find(|&s| stands(s)).map(|s| standing(s, at.yaw))
}

/// Moves a mob or an item, to another dimension too (there it is made anew, as the game
/// does it). Its id there.
pub fn move_entity(e: &Entity, to: Location) -> Option<i32> {
    if e.location.dimension == to.dimension {
        server::teleport(e.id, to);
        return Some(e.id);
    }
    let saved = data::without(&server::entity_data(e.id)?, &["Pos", "UUID", "Motion", "Rotation", "Passengers", "id", "PortalCooldown"]);
    let id = server::spawn_entity(&e.kind, to, Some(&saved)).ok()?;
    server::remove_entity(e.id);
    Some(id)
}

/// Things that never travel by plate, portal or lead.
pub fn stays_put(kind: &str) -> bool {
    let k = kind.trim_start_matches("minecraft:");
    k.ends_with("_display") || matches!(k, "player" | "marker" | "interaction" | "wither" | "ender_dragon" | "end_crystal" | "painting" | "item_frame" | "glow_item_frame" | "leash_knot" | "lightning_bolt" | "fishing_bobber")
}

/// The mobs that go where a player goes: on a lead, and pets if the owner of the server
/// wants that.
fn companions(c: &Config, p: &Player) -> Vec<Entity> {
    let Some(me) = data::uuid_ints(&p.uuid).filter(|_| c.bring_leashed || c.bring_pets) else { return Vec::new() };
    let me = format!("[I;{me}]");
    server::entities_near(p.location, c.companion_radius as f64)
        .into_iter()
        .filter(|e| e.max_health > 0.0 && !stays_put(&e.kind))
        .filter(|e| {
            let Some(nbt) = server::entity_data(e.id) else { return false };
            let list = data::entries(&nbt);
            let has = |key: &str| list.iter().any(|(k, v)| *k == key && v.contains(&me));
            let sits = list.iter().any(|(k, v)| *k == "Sitting" && *v == "1b");
            c.bring_leashed && has("leash") || c.bring_pets && has("Owner") && !sits
        })
        .collect()
}

pub fn poof(at: Location, only: Option<i32>) {
    let _ = server::spawn_particle("minecraft:reverse_portal", at.offset(0.0, 1.0, 0.0), 40, Vec3::new(0.3, 0.6, 0.3), 0.05, only);
    server::play_sound("minecraft:entity.enderman.teleport", at, 0.8, 1.2, only);
}

impl Waystones {
    pub fn dest_name(&self, dest: &Dest) -> String {
        match dest {
            Dest::Point(id) => self.store.points.get(id).map_or("a lost stone".into(), |p| p.name.clone()),
            Dest::Memorial => "the place where you died".into(),
            Dest::Player(uuid) => server::player_by_uuid(uuid).map_or("someone who is not here".into(), |p| p.name),
        }
    }

    fn dest_at(&self, player: &Player, dest: &Dest) -> Option<Location> {
        match dest {
            Dest::Point(id) => self.store.points.get(id).map(|p| pos(p.at).center()),
            Dest::Memorial => self.store.memorials.get(&player.uuid).map(|m| m.at),
            Dest::Player(uuid) => server::player_by_uuid(uuid).map(|p| p.location),
        }
    }

    /// What a trip would cost this player.
    pub fn price(&self, player: &Player, dest: &Dest, via: &Via) -> i32 {
        if via.free() || *dest == Dest::Memorial || player.game_mode == GameMode::Creative || player.has_permission("waystones.free") {
            return 0;
        }
        if let Dest::Point(id) = dest {
            if self.store.points.get(id).is_some_and(|p| p.access == Access::Global) {
                return 0;
            }
        }
        let Some(at) = self.dest_at(player, dest) else { return 0 };
        let d = player.location.distance(&at);
        cost::price(&self.config, d.is_finite().then_some(d))
    }

    /// The experience a player has to spend, in the unit trips cost.
    pub fn purse(&self, player: &Player) -> i32 {
        if self.config.levels {
            return player.level;
        }
        let progress = server::entity_data(player.id).and_then(|d| data::float_at(&d, "XpP")).unwrap_or(0.0);
        cost::points(player.level, progress as f32)
    }

    pub fn price_text(&self, price: i32) -> String {
        match (price, self.config.levels) {
            (0, _) => "free".into(),
            (1, true) => "1 level".into(),
            (n, true) => format!("{n} levels"),
            (n, false) => format!("{n} XP"),
        }
    }

    fn charge_price(&self, player: &Player, price: i32) {
        if price == 0 {
            return;
        }
        if self.config.levels {
            let progress = server::entity_data(player.id).and_then(|d| data::float_at(&d, "XpP")).unwrap_or(0.0);
            server::set_experience(player.id, player.level - price, progress as f32);
        } else {
            server::give_experience(player.id, -price);
        }
    }

    /// Why this trip cannot be made, if it cannot.
    fn refusal(&self, player: &Player, dest: &Dest, via: &Via) -> Option<String> {
        let admin = player.has_permission("waystones.admin");
        if player.health <= 0.0 {
            return Some("You can't teleport while dead".into());
        }
        if !player.has_permission("waystones.use") {
            return Some("You don't have permission to use waystones".into());
        }
        if let Dest::Point(id) = dest {
            match self.store.points.get(id) {
                None => return Some("That waystone no longer exists".into()),
                Some(p) if p.packed => return Some(format!("{} is currently packed up", p.name)),
                Some(p) if !admin && !self.store.may_use(p, &player.uuid) => return Some(format!("{} is private", p.name)),
                _ => {}
            }
        }
        let Some(at) = self.dest_at(player, dest) else {
            return Some(match dest {
                Dest::Player(_) => "That player is offline".into(),
                _ => "Destination no longer exists".into(),
            });
        };
        let (from, to) = (dim_code(player.location.dimension), dim_code(at.dimension));
        if from != to && !self.config.cross_dimension {
            return Some("Cross-dimension travel is disabled".into());
        }
        if let Some(d) = [from, to].into_iter().find(|d| self.config.blocked.contains(d)) {
            return Some(format!("Waystone travel is disabled in {}§c", dim_name(d)));
        }
        let ready = match via {
            Via::WarpStone => self.stone_ready.get(&player.uuid),
            Via::Tether(_) => self.tether_ready.get(&player.uuid),
            _ => None,
        };
        if let Some(wait) = ready.and_then(|t| t.checked_sub(self.tick)).filter(|w| *w > 0) {
            return Some(format!("On cooldown for {}s", wait.div_ceil(20)));
        }
        if let Some((item, mark)) = via.item() {
            if crate::plugin::find_item(player.id, item, mark).is_none() {
                return Some("Required item is no longer in your inventory".into());
            }
        }
        if *via != Via::PortalScroll {
            let price = self.price(player, dest, via);
            if price > 0 {
                let have = self.purse(player);
                if have < price {
                    return Some(format!("Costs {}, but you only have {}", self.price_text(price), if have == 0 { "0".into() } else { self.price_text(have) }));
                }
            }
        }
        None
    }

    /// Starts a trip: at once from a stone, after a moment with an item.
    pub fn depart(&mut self, player: &Player, dest: Dest, via: Via) {
        if let Some(why) = self.refusal(player, &dest, &via) {
            player.send_message(&format!("§c{why}."));
            player.play_sound("minecraft:block.fire.extinguish");
            return;
        }
        let wait = self.config.warmup_ticks;
        if via.item().is_none() || wait == 0 {
            self.arrive(player, dest, via);
            return;
        }
        server::play_sound("minecraft:block.beacon.power_select", player.location, 0.6, 1.6, None);
        self.charging.insert(player.id, Charge { dest, via, start: player.location, left: wait, total: wait });
    }

    /// One tick of every item at work.
    pub fn tick_charges(&mut self) {
        if self.charging.is_empty() {
            return;
        }
        let ids: Vec<i32> = self.charging.keys().copied().collect();
        for id in ids {
            let Some(p) = server::get_player(id) else {
                self.charging.remove(&id);
                continue;
            };
            let c = self.charging.get_mut(&id).unwrap();
            let moved = (p.location.x - c.start.x).hypot(p.location.z - c.start.z) > 0.8 || p.location.dimension != c.start.dimension;
            if moved && self.config.cancel_on_move {
                self.charging.remove(&id);
                p.send_action_bar("§cTeleport cancelled — you moved.");
                continue;
            }
            c.left -= 1;
            let done = (c.total - c.left) as f64 / c.total as f64;
            if c.left % 2 == 0 {
                let a = done * std::f64::consts::TAU * 2.0;
                for side in [0.0, std::f64::consts::PI] {
                    let at = p.location.offset((a + side).cos() * 0.8, done * 2.0, (a + side).sin() * 0.8);
                    let _ = server::spawn_particle("minecraft:witch", at, 1, Vec3::new(0.0, 0.0, 0.0), 0.0, None);
                }
            }
            if c.left == 0 {
                let c = self.charging.remove(&id).unwrap();
                match self.refusal(&p, &c.dest, &c.via) {
                    Some(why) => p.send_message(&format!("§c{why}.")),
                    None => self.arrive(&p, c.dest, c.via),
                }
            } else if c.left % 4 == 0 {
                let full = (done * 10.0) as usize;
                p.send_action_bar(&format!("§d{}§8{}", "|".repeat(full * 2), "|".repeat(20 - full * 2)));
            }
        }
    }

    /// Uses up what a trip was made with.
    fn spend(&mut self, player: &Player, via: &Via) {
        let Some((item, mark)) = via.item() else { return };
        match via {
            Via::WarpStone => {
                let wait = self.config.warp_stone_cooldown as u64 * 20;
                self.stone_ready.insert(player.uuid.clone(), self.tick + wait);
                if self.config.warp_stone_uses > 0 && player.game_mode != GameMode::Creative {
                    self.wear_warp_stone(player);
                }
            }
            Via::Tether(_) => {
                self.tether_ready.insert(player.uuid.clone(), self.tick + self.config.tether_cooldown as u64 * 20);
            }
            _ if player.game_mode != GameMode::Creative => {
                crate::plugin::use_up(player.id, item, mark);
            }
            _ => {}
        }
    }

    fn wear_warp_stone(&self, player: &Player) {
        let Some((slot, stack)) = crate::plugin::find_item(player.id, content::WARP_STONE, None) else { return };
        let all = self.config.warp_stone_uses as i64;
        let left = data::get(&stack, "ws_uses").unwrap_or(all).min(all) - 1;
        if left <= 0 {
            let _ = server::set_slot(player.id, slot, None);
            player.play_sound("minecraft:entity.item.break");
            player.send_message("§7Your warp stone crumbles to dust.");
            return;
        }
        let mut worn = data::put(ItemStack::new(content::WARP_STONE, 1), &[("ws_uses", left)]).lore(&format!("§7{left}/{all} uses remaining"));
        worn.name = stack.name;
        let _ = server::set_slot(player.id, slot, Some(&worn));
    }

    /// The end of a trip's wait: the player goes (or their portal opens).
    fn arrive(&mut self, player: &Player, dest: Dest, via: Via) {
        if let (Via::PortalScroll, Dest::Point(id)) = (&via, &dest) {
            match self.open_portal(player, *id) {
                Ok(()) => self.spend(player, &via),
                Err(e) => player.send_message(&format!("§c{e}.")),
            }
            return;
        }
        let mut unseen = None;
        let to = match &dest {
            Dest::Point(id) => {
                let Some(p) = self.store.points.get(id).cloned() else { return };
                match landing(&p) {
                    Spotted::Safe(l) => l,
                    Spotted::Unseen(l) => {
                        unseen = Some(p.id);
                        l
                    }
                    Spotted::Gone => {
                        player.send_message(&format!("§c{} is no longer there.", p.name));
                        self.forget_point(p.id);
                        return;
                    }
                    Spotted::Blocked => {
                        player.send_message(&format!("§cThere is no room to stand at {}.", p.name));
                        return;
                    }
                }
            }
            Dest::Memorial => {
                let Some(m) = self.store.memorials.get(&player.uuid).cloned() else { return };
                // In a dimension that is not running nothing can be looked at beforehand.
                if server::get_block(m.at.block()) == "minecraft:air" && !server::is_loaded(m.at.block()) {
                    m.at
                } else {
                    match safe_near(&m.at, 6) {
                        Some(l) => l,
                        None => {
                            player.send_message("§cThere is no safe place to stand where you died.");
                            return;
                        }
                    }
                }
            }
            Dest::Player(uuid) => {
                let Some(p) = server::player_by_uuid(uuid) else { return };
                p.location
            }
        };
        let price = self.price(player, &dest, &via);
        let from = player.location;
        let friends = companions(&self.config, player);
        poof(from, None);
        player.teleport(to);
        crate::advancements::travelled(player, &from, &to, &dest, &via, friends.len());
        for f in friends {
            if move_entity(&f, to).is_none() {
                flint_plugin::warn!("{} could not bring their {} along", player.name, f.kind);
            }
        }
        self.charge_price(player, price);
        self.spend(player, &via);
        server::publish("saga:did", &format!("{} waystones:travelled 1", player.uuid));
        poof(to, None);
        if dest == Dest::Memorial {
            self.close_memorial(&player.uuid);
        }
        if let Dest::Point(id) = dest {
            if matches!(self.store.points.get(&id), Some(p) if p.part != content::Part::Plate) {
                self.store.visited(&player.uuid, id);
            }
            self.stay.insert(player.id, id);
            if let Some(point) = unseen {
                self.landings.push(Landing { player: player.id, point, back: from, paid: price, due: self.tick + 3 });
            } else {
                self.greet(player, id);
            }
        }
        let cost = if price > 0 { format!(" §8({})", self.price_text(price)) } else { String::new() };
        player.send_action_bar(&format!("§b{}{cost}", self.dest_name_after(&dest, player)));
    }

    fn dest_name_after(&self, dest: &Dest, _player: &Player) -> String {
        match dest {
            Dest::Memorial => "Where you died".into(),
            d => self.dest_name(d),
        }
    }

    /// What the items in a stone do to whoever arrives.
    fn greet(&self, player: &Player, id: i64) {
        let Some(p) = self.store.points.get(&id) else { return };
        for m in &p.mods {
            match content::modifier(m).map(|m| &m.2) {
                Some(Arrival::Give(effect, seconds, level)) => {
                    player.add_effect(effect, *seconds, *level);
                }
                Some(Arrival::Cleanse) => server::clear_effects(player.id),
                Some(Arrival::Feed) => server::set_food(player.id, 20),
                None => {}
            }
        }
    }

    /// Looks at the stones of trips into dimensions that were asleep, now that someone is
    /// there: a stone that is gone sends its traveller back, with what they paid.
    pub fn tick_landings(&mut self) {
        let due: Vec<Landing> = {
            let now = self.tick;
            let (due, wait) = std::mem::take(&mut self.landings).into_iter().partition(|l| l.due <= now);
            self.landings = wait;
            due
        };
        for l in due {
            let (Some(player), Some(p)) = (server::get_player(l.player), self.store.points.get(&l.point).cloned()) else { continue };
            match landing(&p) {
                Spotted::Safe(to) => {
                    if player.location.distance(&to) > 0.6 {
                        player.teleport(to);
                    }
                    self.greet(&player, p.id);
                }
                Spotted::Blocked => self.send_back(&player, &l, &format!("There is no room to stand at {}", p.name)),
                Spotted::Gone => {
                    self.send_back(&player, &l, &format!("{} is no longer there", p.name));
                    self.forget_point(p.id);
                }
                Spotted::Unseen(_) => {}
            }
        }
    }

    fn send_back(&self, player: &Player, l: &Landing, why: &str) {
        player.teleport(l.back);
        if l.paid > 0 {
            if self.config.levels {
                server::set_experience(player.id, player.level + l.paid, 0.0);
            } else {
                server::give_experience(player.id, l.paid);
            }
        }
        player.send_message(&format!("§c{why}: you are back where you were."));
    }

    /// The nearest waystone a player knows in the dimension they are in.
    pub fn nearest(&self, player: &Player) -> Option<i64> {
        let here = player.location;
        self.store
            .reachable(&player.uuid)
            .into_iter()
            .map(|(p, _)| (pos(p.at).center().distance(&here), p.id))
            .filter(|(d, _)| d.is_finite())
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_one_can_stand_in_and_on() {
        for b in ["minecraft:air", "minecraft:short_grass", "minecraft:white_carpet", "minecraft:snow[layers=1]", "minecraft:oak_wall_sign[facing=north]", "minecraft:powered_rail[shape=x]"] {
            assert!(passable(b) && !floor(b), "{b}");
        }
        for b in ["minecraft:grass_block[snowy=false]", "minecraft:stone", "waystones:warp_plate", "minecraft:snow_block", "minecraft:oak_slab[type=bottom]"] {
            assert!(!passable(b) && floor(b), "{b}");
        }
        for b in ["minecraft:lava[level=0]", "minecraft:water[level=0]", "minecraft:magma_block", "minecraft:fire", "minecraft:oak_fence", "minecraft:snow[layers=8]"] {
            assert!(!passable(b), "{b}");
        }
        assert!(!floor("minecraft:lava") && !floor("minecraft:cactus"));
    }

    #[test]
    fn ways() {
        assert_eq!([0.0, 90.0, 180.0, -180.0, -90.0, 359.0, 44.0].map(way_of), [0, 1, 2, 2, 3, 0, 0]);
    }
}
