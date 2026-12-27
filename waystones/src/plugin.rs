//! The plugin itself: the events, and what a click on a stone or with an item does.

use crate::config::{self, Config};
use crate::content::{self, Part};
use crate::data;
use crate::plates::{Breaking, Placing};
use crate::screens::{Ask, Open, Places, Sort, View};
use crate::store::{Access, Point, Spot, Store, dim_code, dim_name, dim_of, pos, spot, up};
use crate::travel::{Charge, Dest, Landing, Via, passable, way_of};
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

pub struct Waystones {
    pub store: Store,
    /// Where blocks of this plugin's stand in the land that is in play, as Flint tells of them.
    blocks: HashSet<Spot>,
    /// Where warp plates are in play. One that is gone without the plugin's doing stays here for as long as
    /// its point is kept.
    pub plates_in_play: HashSet<Spot>,
    pub config: Config,
    pub seed: i64,
    pub tick: u64,
    /// The last tick each player used something: one click can arrive as several events.
    last_use: HashMap<i32, u64>,
    pub panels: panels::Panels,
    pub open: HashMap<i32, Open>,
    /// The row that was clicked, while its click is answered.
    pub row: usize,
    pub asks: HashMap<i32, (u32, Ask)>,
    pub sorts: HashMap<String, Sort>,
    pub charging: HashMap<i32, Charge>,
    pub landings: Vec<Landing>,
    pub placing: Vec<Placing>,
    /// Whether the server tells of blocks being placed: only from a click with one of the plugin's to the next tick.
    pub hears_places: bool,
    pub breaking: Vec<Breaking>,
    /// When each player's warp stone and feather work again.
    pub stone_ready: HashMap<String, u64>,
    pub tether_ready: HashMap<String, u64>,
    /// How often each plate that takes turns has been used.
    pub turns: HashMap<i64, usize>,
    /// Players on a plate: which one, for how many ticks.
    pub standing: HashMap<i32, (i64, u32)>,
    /// Players who must step off a plate before it takes them again.
    pub stay: HashMap<i32, i64>,
    /// Mobs and items on plates, as `standing` (`u32::MAX`: they came by one).
    pub waiting: HashMap<i32, (i64, u32)>,
    /// Players inside a portal that has taken them already.
    pub passed: HashMap<i32, i64>,
    /// Players to tell of their memorial when they are back.
    pub mourning: HashSet<String>,
}

/// With more blocks than this about, each one clicked is asked for again: Flint stops telling of them at 100,000.
const MANY_BLOCKS: usize = 50_000;

/// All blocks, or all items, of this plugin's.
const OURS: &str = "waystones:*";

/// As a mark: the stack must not carry that number at all.
pub const UNMARKED: i64 = i64::MIN;

fn matches(s: &ItemStack, id: &str, mark: Option<(&str, i64)>) -> bool {
    s.id == id
        && match mark {
            None => true,
            Some((key, UNMARKED)) => data::get(s, key).is_none(),
            Some((key, n)) => data::get(s, key) == Some(n),
        }
}

/// The slot holding an item (the offhand first, then what is in the hotbar).
pub fn find_item(player: i32, id: &str, mark: Option<(&str, i64)>) -> Option<(u8, ItemStack)> {
    let held = server::get_player(player)?.held_item;
    let all = server::inventory(player);
    let fits: Vec<(u8, ItemStack)> = all.into_iter().enumerate().filter_map(|(i, s)| s.filter(|s| matches(s, id, mark)).map(|s| (i as u8, s))).collect();
    // The one in the hand, if it is one of them.
    let same = |s: &ItemStack| held.as_ref().is_some_and(|h| h.id == s.id && h.count == s.count && h.components == s.components);
    fits.iter().find(|(_, s)| same(s)).or(fits.first()).cloned()
}

/// Takes one of an item from a player. False when they have none.
pub fn use_up(player: i32, id: &str, mark: Option<(&str, i64)>) -> bool {
    let Some((slot, s)) = find_item(player, id, mark) else { return false };
    let left = (s.count > 1).then(|| ItemStack { count: s.count - 1, ..s });
    server::set_slot(player, slot, left.as_ref()).is_ok()
}

/// What a click hit.
enum Hit {
    Stone(i64),
    Port(Spot, Option<u8>),
}

fn load_config() -> Config {
    let (c, problems) = Config::parse(&flint_plugin::config_text(config::DEFAULT));
    for p in problems {
        flint_plugin::warn!("config.toml, {p}");
    }
    c
}

fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl Waystones {
    /// Tells other plugins (a map, say) that a stone is there, changed or gone. Private
    /// stones are told as gone.
    pub fn announce(&self, id: i64, gone: bool) {
        let Some(p) = self.store.points.get(&id) else { return };
        let kind = match p.part {
            Part::Way { .. } => "waystone",
            Part::Share { .. } => "sharestone",
            _ => return,
        };
        let gone = gone || p.packed || p.access == Access::Private;
        let dim = dims::id(dim_of(p.at.0));
        let body = format!(
            "{{\"id\":{id},\"kind\":\"{kind}\",\"block\":{},\"name\":{},\"dimension\":\"{dim}\",\"x\":{},\"y\":{},\"z\":{},\"global\":{},\"gone\":{gone}}}",
            json(&p.part.id()),
            json(&p.name),
            p.at.1,
            p.at.2,
            p.at.3,
            p.access == Access::Global
        );
        server::publish("waystones:stone", &body);
    }

    /// The shard that leads to a stone.
    pub fn attuned(&self, to: i64) -> ItemStack {
        data::put(ItemStack::new(content::ATTUNED_SHARD, 1), &[("ws_point", to)]).lore(&format!("§7Leads to §b{}", self.dest_name(&Dest::Point(to))))
    }

    /// Hear of placed blocks, or no longer. All that others build would cost as much as the rest of the plugin.
    pub fn listen_for_places(&mut self, on: bool) {
        if self.hears_places != on && server::hear("on_block_place", on).is_ok() {
            self.hears_places = on;
        }
    }

    /// Flint may have stopped telling of blocks.
    pub fn follows_too_many(&self) -> bool {
        self.blocks.len() >= MANY_BLOCKS
    }

    fn hit(&mut self, at: BlockPos) -> Option<Hit> {
        if let Some(p) = self.store.at(spot(at)) {
            return Some(Hit::Stone(p.id));
        }
        // An item of the plugin's used on another block. (Flint tells of what was put down in this tick only in the next one.)
        if !self.follows_too_many() && !self.blocks.contains(&spot(at)) && !self.placing.iter().any(|p| p.at == spot(at)) {
            return None;
        }
        let part = Part::parse(&server::get_block(at))?;
        if let Part::Port(c) = part {
            return Some(Hit::Port(spot(at), c));
        }
        // A stone nobody placed (a command put it there): it is taken in as the world's.
        let base = if part.is_top() { up(spot(at), -1) } else { spot(at) };
        if part.is_top() && Part::parse(&server::get_block(pos(base))) != Some(part.half(false)) {
            return None;
        }
        let name = self.store.free_name(crate::names::hash(&[self.seed, base.0 as i64, base.1 as i64, base.2 as i64, base.3 as i64]));
        self.adopt(base, part.half(false), 0, name).ok().map(Hit::Stone)
    }

    /// A right-click on a stone. False lets the game go on with the click.
    fn use_stone(&mut self, p: &Player, id: i64, item: Option<&ItemStack>) -> bool {
        let Some(s) = self.store.points.get(&id).cloned() else { return false };
        let held = item.map_or("", |i| i.id.as_str());
        let mine = self.may_edit(p, id);
        if p.sneaking && content::modifier(held).is_some() && s.part != Part::Plate || p.sneaking && content::modifier(held).is_some() && mine {
            if !mine {
                p.send_message("§cThat is not yours to change.");
            } else if s.mods.len() >= 5 {
                p.send_message("§cIt holds five items already.");
            } else if s.mods.iter().any(|m| m == held) {
                p.send_message("§cIt holds one of those already.");
            } else if p.game_mode == GameMode::Creative || use_up(p.id, held, None) {
                self.store.change(id, |s| s.mods.push(held.to_string()));
                p.send_message(&format!("§a{}§7 for everyone who arrives at §b{}§7.", content::modifier(held).unwrap().1, s.name));
                p.play_sound("minecraft:block.amethyst_block.chime");
            }
            return true;
        }
        // Sneaking with anything else in the hand builds against the stone.
        if p.sneaking && item.is_some() && !held.starts_with("waystones:") {
            return false;
        }
        if !mine && !self.store.may_use(&s, &p.uuid) {
            p.send_message(&format!("§b{}§c is private.", s.name));
            return true;
        }
        match held {
            content::BLANK_SCROLL if s.part != Part::Plate => {
                if use_up(p.id, content::BLANK_SCROLL, None) {
                    let scroll = data::put(ItemStack::new(content::BOUND_SCROLL, 1), &[("ws_point", id)]).lore(&format!("§7Leads to §b{}", s.name));
                    let _ = p.give_stack(&scroll);
                    p.send_message(&format!("§7The scroll now leads to §b{}§7.", s.name));
                    p.play_sound("minecraft:item.book.page_turn");
                }
                return true;
            }
            content::DORMANT_SHARD => {
                if use_up(p.id, content::DORMANT_SHARD, None) {
                    let _ = p.give_stack(&self.attuned(id));
                    p.send_message(&format!("§7The shard now leads to §b{}§7. Put it into a warp plate.", s.name));
                    p.play_sound("minecraft:block.amethyst_block.chime");
                }
                return true;
            }
            content::ATTUNED_SHARD if s.part == Part::Plate => {
                let to = item.and_then(|i| data::get(i, "ws_point"));
                match to {
                    _ if !mine => p.send_message("§cThat plate is not yours."),
                    None => p.send_message("§cThis shard leads nowhere."),
                    Some(to) if to == id => p.send_message("§cThe shard leads to this very plate."),
                    Some(to) if s.shards.contains(&to) => p.send_message("§cThe plate leads there already."),
                    Some(_) if s.shards.len() >= 5 => p.send_message("§cThe plate holds five shards already."),
                    Some(to) if !self.store.points.contains_key(&to) => p.send_message("§cWhat this shard led to is gone."),
                    Some(to) => {
                        if use_up(p.id, content::ATTUNED_SHARD, Some(("ws_point", to))) {
                            self.store.change(id, |s| s.shards.push(to));
                            // Not at once, if they stand on it.
                            self.stay.insert(p.id, id);
                            p.send_message(&format!("§7This plate now leads to §b{}§7.", self.dest_name(&Dest::Point(to))));
                            p.play_sound("minecraft:block.respawn_anchor.charge");
                        }
                    }
                }
                return true;
            }
            _ => {}
        }
        if s.part == Part::Plate || p.sneaking {
            self.show_settings(p, id);
            return true;
        }
        if !p.has_permission("waystones.use") {
            p.send_message("§cYou may not use waystones here.");
            return true;
        }
        if let Part::Share { color, .. } = s.part {
            self.show_list(p, View::new(Via::Stone(s.at), Places::Share(color)));
            return true;
        }
        if self.store.known(&p.uuid, id).is_none() {
            self.find(p, &s);
            return true;
        }
        self.show_list(p, View::new(Via::Stone(s.at), Places::Known));
        true
    }

    /// A player touches a waystone for the first time.
    fn find(&mut self, p: &Player, s: &Point) {
        self.store.set_known(&p.uuid, s.id, Default::default());
        crate::advancements::known(p, self.store.knows(&p.uuid));
        if !titles::show(p, &format!("§b{}", s.name), "§7Waystone found") {
            p.send_title("", &format!("§b{}", s.name));
        }
        p.send_message(&format!("§7You have found the waystone §b{}§7. You can travel here from any other waystone.", s.name));
        let _ = p.show_toast(&Toast::new("§bWaystone found").message(&s.name).icon(&s.part.id()));
        server::publish("saga:did", &format!("{} waystones:found 1", p.uuid));
        let at = pos(up(s.at, 1)).center();
        server::play_sound("minecraft:block.beacon.activate", at, 0.8, 1.5, None);
        let _ = server::spawn_particle("minecraft:end_rod", at.offset(0.0, 1.0, 0.0), 30, Vec3::new(0.4, 0.6, 0.4), 0.05, None);
        if s.natural && s.owner_name.is_empty() {
            // Whoever finds one of the world's stones first may name it.
            self.store.change(s.id, |q| q.owner_name = p.name.clone());
            self.ask_name(p, s.id, true);
        }
    }

    /// An item of the plugin's is used in the air. False when it does nothing.
    fn use_item(&mut self, p: &Player, item: &ItemStack) -> bool {
        if self.charging.contains_key(&p.id) {
            return true;
        }
        match item.id.as_str() {
            content::WARP_STONE => self.show_list(p, View::new(Via::WarpStone, Places::Known)),
            content::WARP_SCROLL => self.show_list(p, View::new(Via::WarpScroll, Places::Known)),
            content::PORTAL_SCROLL => self.show_list(p, View::new(Via::PortalScroll, Places::Known)),
            content::RETURN_SCROLL => match self.nearest(p) {
                Some(id) => self.depart(p, Dest::Point(id), Via::ReturnScroll),
                None => p.send_message("§cYou know no waystone in this dimension."),
            },
            content::BOUND_SCROLL => match data::get(item, "ws_point") {
                Some(id) => self.depart(p, Dest::Point(id), Via::Bound(id)),
                None => p.send_message("§cThis scroll leads nowhere."),
            },
            content::BLANK_SCROLL => p.send_message("§7Use it on a waystone or sharestone to bind it to that stone."),
            content::DORMANT_SHARD => p.send_message("§7Use it on a warp plate or a stone to tie it to that place."),
            content::ATTUNED_SHARD => p.send_message("§7Use it on a warp plate to make the plate lead there."),
            content::TETHER_FEATHER => match data::get(item, "ws_tether") {
                None => p.send_message("§7Use it on another player to offer them a tie."),
                Some(id) => {
                    let other = self.store.tethers.get(&id).and_then(|t| t.iter().find(|q| q.0 != p.uuid)).cloned();
                    match other {
                        None => p.send_message("§cThis tie has been cut."),
                        Some((uuid, _)) if server::player_by_uuid(&uuid).is_some() => self.depart(p, Dest::Player(uuid), Via::Tether(id)),
                        Some((_, name)) => p.send_message(&format!("§c{name} is not on the server.")),
                    }
                }
            },
            content::MEMORIAL_CHARM => p.send_message("§7Carry it: where you die, it marks the place, and you can go back once from any waystone."),
            _ => return false,
        }
        true
    }

    // ----- commands -----

    fn command(&mut self, sender: &CommandSender, args: &[&str]) -> Result<bool, String> {
        let admin = sender.player().is_none_or(|p| p.has_permission("waystones.admin"));
        let need = |ok: bool| if ok { Ok(()) } else { Err("You may not do that".to_string()) };
        match args {
            [] | ["list"] => {
                let p = sender.player().ok_or("Only a player has waystones; try /waystones all")?;
                if args.is_empty() && p.has_permission("waystones.anywhere") {
                    self.show_list(p, View::new(Via::Command, Places::Known));
                    return Ok(true);
                }
                let mut list = self.store.reachable(&p.uuid);
                list.sort_by_key(|(q, _)| q.name.to_lowercase());
                server::reply(&format!("§7You know {} waystones:", list.len()));
                for (q, _) in list.iter().take(50) {
                    server::reply(&format!("§b{}§7: {}§7 at {} {} {}", q.name, dim_name(q.at.0), q.at.1, q.at.2, q.at.3));
                }
            }
            ["go", name @ ..] if !name.is_empty() => {
                let p = sender.player().ok_or("Only a player can travel")?;
                need(p.has_permission("waystones.anywhere"))?;
                let name = name.join(" ").to_lowercase();
                let id = self.store.reachable(&p.uuid).iter().find(|(q, _)| q.name.to_lowercase() == name).map(|(q, _)| q.id);
                self.depart(p, Dest::Point(id.ok_or("You know no waystone of that name")?), Via::Command);
            }
            ["untether"] => {
                let p = sender.player().ok_or("Only a player has tethers")?;
                let n = self.store.cut_tethers(&p.uuid);
                server::reply(&format!("§7{n} tethers cut."));
            }
            ["give", item, rest @ ..] => {
                need(admin)?;
                let id = format!("waystones:{}", item.trim_start_matches("waystones:"));
                if !content::ITEMS.contains(&id.trim_start_matches("waystones:")) && !Part::parse(&id).is_some_and(|p| !p.is_top()) {
                    return Err(format!("There is no item called {item}"));
                }
                let to = match rest.first() {
                    Some(name) => server::find_player(name).ok_or(format!("{name} is not here"))?,
                    None => sender.player().cloned().ok_or("Name a player")?,
                };
                let count = rest.get(1).map_or(Ok(1), |n| n.parse::<u8>().map_err(|_| format!("{n} is not a number from 1 to 64")))?.clamp(1, 64);
                to.give(&id, count)?;
                server::reply(&format!("§7Gave {count} {id} to {}.", to.name));
            }
            ["all"] => {
                need(admin)?;
                let standing = self.store.points.values().filter(|p| !p.packed);
                server::reply(&format!("§7{} stones stand:", standing.clone().count()));
                for q in standing.take(100) {
                    let whose = if q.natural { "the world's".to_string() } else { q.owner_name.clone() };
                    let what = q.part.title();
                    server::reply(&format!("§8#{} §b{}§7 ({what}, {whose}): {}§7 at {} {} {}", q.id, q.name, dim_name(q.at.0), q.at.1, q.at.2, q.at.3));
                }
            }
            ["info"] | ["info", _] => {
                need(admin)?;
                let id = match args.get(1) {
                    Some(n) => n.trim_start_matches('#').parse().map_err(|_| "Give its number, from /waystones all")?,
                    None => {
                        let p = sender.player().ok_or("Give its number, from /waystones all")?;
                        let at = pos_near(p);
                        self.store.points.values().filter(|q| !q.packed).map(|q| (pos(q.at).center().distance(&at), q.id)).filter(|(d, _)| *d < 8.0).min_by(|a, b| a.0.total_cmp(&b.0)).ok_or("No stone is near you")?.1
                    }
                };
                let q = self.store.points.get(&id).ok_or("There is no stone with that number")?;
                let finders = self.store.known.values().filter(|k| k.contains_key(&id)).count();
                server::reply(&format!(
                    "§8#{id} §b{}§7: {}, {}, owner {}, access {:?}, known to {finders}, items {:?}, shards {:?}{}",
                    q.name,
                    q.part.title(),
                    if q.natural { "natural" } else { "built" },
                    if q.owner_name.is_empty() { "none" } else { &q.owner_name },
                    q.access,
                    q.mods,
                    q.shards,
                    if q.packed { ", picked up" } else { "" }
                ));
            }
            ["remove", n] => {
                need(admin)?;
                let id: i64 = n.trim_start_matches('#').parse().map_err(|_| "Give its number, from /waystones all")?;
                let q = self.store.points.get(&id).cloned().ok_or("There is no stone with that number")?;
                if !q.packed && Part::parse(&server::get_block(pos(q.at))) != Some(q.part) && !server::is_loaded(pos(q.at)) {
                    return Err("Its dimension is not running: go there first".into());
                }
                if q.packed { self.store.remove(id) } else { self.forget_point(id) }
                server::reply(&format!("§7{} is gone.", q.name));
            }
            ["reload"] => {
                need(admin)?;
                self.config = load_config();
                server::reply("§7Settings read again.");
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn pos_near(p: &Player) -> Location {
    p.location.offset(0.0, 0.5, 0.0)
}

impl Plugin for Waystones {
    fn content() -> Content {
        content::content()
    }

    fn enable() -> Result<Self, String> {
        for (node, what, level) in [
            ("waystones.use", "Travel with waystones, plates and scrolls", 0),
            ("waystones.place", "Put up waystones, sharestones and plates", 0),
            ("waystones.anywhere", "Travel with /waystones, without a stone", 2),
            ("waystones.free", "Travel without paying", 4),
            ("waystones.global", "Make waystones global", 2),
            ("waystones.admin", "Change, break and list everyone's stones", 3),
        ] {
            permission::declare(node, what, level)?;
        }
        Command::new("waystones")
            .alias("ws")
            .description("Your waystones, and running them")
            .usage("/waystones [list | go <name> | untether | give <item> [player] [count] | all | info [number] | remove <number> | reload]")
            .register()?;
        worlds::tables(&["points", "known", "guests", "portals", "memorials", "tethers", "leftovers"])?;
        let store = Store::open()?;
        let standing = store.points.values().filter(|p| !p.packed).count();
        let blocks: Vec<String> = Part::every().into_iter().flat_map(|p| if p.tall() { vec![p.id(), p.half(true).id()] } else { vec![p.id()] }).collect();
        server::follow_blocks(&blocks.iter().map(String::as_str).collect::<Vec<_>>(), false)?;
        // Only clicks on a block of the plugin's or with one of its items matter, and only its own blocks when dug.
        server::hear_on("on_interact", &[OURS])?;
        server::hear_with("on_interact", &[OURS])?;
        server::hear_on("on_block_break", &[OURS])?;
        server::hear("on_block_place", false)?;
        server::schedule(1, 1);
        flint_plugin::info!("{standing} stones stand");
        let w = Waystones {
            store,
            blocks: HashSet::new(),
            plates_in_play: HashSet::new(),
            config: load_config(),
            seed: server::get_server_info().seed,
            tick: 0,
            last_use: HashMap::new(),
            panels: panels::Panels::default(),
            open: HashMap::new(),
            row: 0,
            asks: HashMap::new(),
            sorts: HashMap::new(),
            charging: HashMap::new(),
            landings: Vec::new(),
            placing: Vec::new(),
            hears_places: false,
            breaking: Vec::new(),
            stone_ready: HashMap::new(),
            tether_ready: HashMap::new(),
            turns: HashMap::new(),
            standing: HashMap::new(),
            stay: HashMap::new(),
            waiting: HashMap::new(),
            passed: HashMap::new(),
            mourning: HashSet::new(),
        };
        Ok(w)
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick();
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        for b in blocks {
            if Part::parse(&b.block) == Some(Part::Plate) {
                self.plate_news(spot(b.pos), b.news);
            }
            match b.news {
                BlockNews::Here | BlockNews::Turned => self.blocks.insert(spot(b.pos)),
                BlockNews::Gone | BlockNews::Away => self.blocks.remove(&spot(b.pos)),
            };
        }
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        // For stones found before there were advancements.
        crate::advancements::known(&player, self.store.knows(&player.uuid));
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        let id = player.id;
        self.panels.forget(id);
        self.open.remove(&id);
        self.asks.remove(&id);
        self.charging.remove(&id);
        self.standing.remove(&id);
        self.stay.remove(&id);
        self.passed.remove(&id);
        self.last_use.remove(&id);
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, _hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        // A block is placed by a click with it, right after this.
        if item.as_ref().is_some_and(|i| Part::parse(&i.id).is_some()) {
            self.listen_for_places(true);
        }
        let hit = block.and_then(|b| self.hit(b));
        let ours = item.as_ref().filter(|i| i.id.starts_with("waystones:"));
        if hit.is_none() && ours.is_none_or(|i| Part::parse(&i.id).is_some()) {
            return Outcome::Allow;
        }
        // A click comes as a click on the block, then with the item, then with the other
        // hand; a button held down repeats it. Only the first counts.
        let last = self.last_use.insert(player.id, self.tick);
        let again = last.is_some_and(|t| self.tick - t < 6);
        match (hit, ours) {
            (Some(Hit::Stone(id)), _) => {
                if again || self.use_stone(&player, id, item.as_ref()) { Outcome::Cancel } else { Outcome::Allow }
            }
            (Some(Hit::Port(at, color)), _) => {
                if player.sneaking && item.is_some() {
                    return Outcome::Allow;
                }
                if !again {
                    if player.has_permission("waystones.use") {
                        let places = color.map_or(Places::Known, Places::Share);
                        self.show_list(&player, View::new(Via::Stone(at), places));
                    } else {
                        player.send_message("§cYou may not use waystones here.");
                    }
                }
                Outcome::Cancel
            }
            (None, Some(item)) => {
                if block.is_some_and(|b| panels::answers_clicks(&server::get_block(b)) && !player.sneaking) {
                    return Outcome::Allow;
                }
                if again || self.use_item(&player, item) { Outcome::Cancel } else { Outcome::Allow }
            }
            _ => Outcome::Allow,
        }
    }

    /// An unbound feather used on a player offers them a tie.
    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        let feather = player.held_item.as_ref().filter(|i| hand == Hand::MainHand && i.id == content::TETHER_FEATHER);
        let (Some(item), true) = (feather, entity.is_player()) else { return Outcome::Allow };
        if data::get(item, "ws_tether").is_some() {
            return Outcome::Allow;
        }
        // The click that hit the player is not also a use of the feather.
        if self.last_use.insert(player.id, self.tick).is_some_and(|t| self.tick - t < 6) {
            return Outcome::Cancel;
        }
        if let Some(other) = server::get_player(entity.id) {
            player.send_message(&format!("§7You offer {} a tie.", other.name));
            self.ask_tether(&other, &player);
        }
        Outcome::Cancel
    }

    fn on_block_place(&mut self, player: Player, at: BlockPos, block: String, _face: Direction) -> Outcome {
        let Some(part) = Part::parse(&block) else { return Outcome::Allow };
        let no = |why: &str| {
            player.send_message(&format!("§c{why}."));
            Outcome::Cancel
        };
        if part.is_top() {
            return no("That is only the upper half of a stone");
        }
        if !player.has_permission("waystones.place") {
            return no("You may not put up stones here");
        }
        if matches!(part, Part::Port(_)) {
            return Outcome::Allow;
        }
        let s = spot(at);
        if part.tall() {
            let above = pos(up(s, 1));
            if !passable(&server::get_block(above)) {
                return no("A stone needs two blocks of room");
            }
            if server::online_players().iter().any(|p| p.block_pos().x == above.x && p.block_pos().z == above.z && p.block_pos().y == above.y && dim_code(p.location.dimension) == s.0) {
                return no("Someone is standing there");
            }
            let most = self.config.max_per_player as usize;
            if most > 0 && self.store.owned(&player.uuid) >= most && !player.has_permission("waystones.admin") {
                return no(&format!("You have {most} stones already"));
            }
        }
        let placed = |i: &&ItemStack| i.id == block.split('[').next().unwrap_or("");
        let off = server::inventory(player.id).into_iter().nth(40).flatten();
        let before = player.held_item.as_ref().filter(placed).or(off.as_ref().filter(placed)).and_then(|i| data::get(i, "ws_point"));
        // The front looks at whoever puts it up.
        let front = (way_of(player.location.yaw) + 2) % 4;
        self.placing.push(Placing { player, at: s, part, front, before });
        Outcome::Allow
    }

    fn on_block_break(&mut self, player: Player, at: BlockPos, block: String) -> Outcome {
        if !block.starts_with("waystones:") {
            return Outcome::Allow;
        }
        let Some(p) = self.store.at(spot(at)) else { return Outcome::Allow };
        let mine = p.owner.as_deref() == Some(&player.uuid) || player.has_permission("waystones.admin");
        let ok = mine || if p.natural { self.config.break_natural } else { !self.config.protect };
        if !ok {
            let whose = if p.natural { "This stone belongs to the world".into() } else { format!("This stone belongs to {}", p.owner_name) };
            player.send_action_bar(&format!("§c{whose}"));
            return Outcome::Cancel;
        }
        self.breaking.push(Breaking { point: p.id, hit: spot(at), player });
        Outcome::Allow
    }

    /// Pistons do not move stones.
    fn on_piston(&mut self, _pos: BlockPos, _direction: Direction, _extending: bool, blocks: Vec<BlockPos>) -> Outcome {
        if blocks.iter().any(|b| self.store.at(spot(*b)).is_some()) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_damage(&mut self, player: Player, _amount: f32, _cause: String, _attacker: Option<i32>) -> DamageOutcome {
        if self.config.cancel_on_damage && self.charging.remove(&player.id).is_some() {
            player.send_action_bar("§cYou were hurt: the trip is off");
        }
        DamageOutcome::Allow
    }

    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        self.charging.remove(&player.id);
        self.died(&player);
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        if self.mourning.remove(&player.uuid) {
            player.send_message(&format!(
                "§dYour charm marks where you died. §7For {} minutes you can go back there once, for free, from any waystone or with a warp stone or scroll.",
                self.config.memorial_minutes
            ));
        }
        Outcome::Allow
    }

    fn on_chunk_load(&mut self, chunk: ChunkPos, new: bool) -> Outcome {
        if new {
            // Stones that are said to stand in land made only now were lost with the land.
            self.chunk_lost(dim_code(chunk.dimension), chunk.x, chunk.z);
            self.new_chunk(chunk);
        } else {
            self.chunk_back(dim_code(chunk.dimension), chunk.x, chunk.z);
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, click: MenuClick) -> Outcome {
        if let Some(press) = self.panels.clicked(&player, menu, slot) {
            self.pressed(&player, press, click == MenuClick::Secondary);
        }
        Outcome::Allow
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        if let Some(press) = self.panels.closed(&player, menu) {
            self.pressed(&player, press, false);
        }
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        self.answered(&player, form, response);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match self.command(&sender, &args) {
            Ok(true) => Outcome::Allow,
            Ok(false) => Outcome::Cancel,
            Err(e) => {
                server::reply(&format!("§c{e}."));
                Outcome::Allow
            }
        }
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = sender.player().is_none_or(|p| p.has_permission("waystones.admin"));
        let list: Vec<String> = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            [_] => {
                let mut l = vec!["list", "go", "untether"];
                if admin {
                    l.extend(["give", "all", "info", "remove", "reload"]);
                }
                l.into_iter().map(str::to_string).collect()
            }
            ["go", _] => sender.player().map(|p| self.store.reachable(&p.uuid).iter().map(|(q, _)| q.name.clone()).collect()).unwrap_or_default(),
            ["give", _] if admin => {
                let blocks = Part::every().into_iter().map(|p| p.id().trim_start_matches("waystones:").to_string());
                content::ITEMS.iter().map(|i| i.to_string()).chain(blocks).collect()
            }
            ["give", _, _] if admin => server::online_players().into_iter().map(|p| p.name).collect(),
            _ => Vec::new(),
        };
        let last = args.last().map(|a| a.to_lowercase()).unwrap_or_default();
        Some(list.into_iter().filter(|w| w.to_lowercase().starts_with(&last)).collect())
    }

    /// `raise` with `<dimension> <x> <y> <z> <name>`: a stone of the world's own there, with its
    /// foot in that block. The answer is its number.
    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        if question != "raise" {
            return Reply::Pass;
        }
        match self.raise(&details) {
            Ok(id) => Reply::Answer(id.to_string()),
            Err(e) => Reply::Refuse(e),
        }
    }

    /// `waystones:list` from another plugin: every stone is announced to it again.
    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "waystones:list" {
            for id in self.store.points.keys().copied().collect::<Vec<_>>() {
                if self.store.points[&id].access != Access::Private && !self.store.points[&id].packed {
                    self.announce(id, false);
                }
            }
        }
        Outcome::Allow
    }
}
