//! What players do about land, and what is stopped on it.

use crate::advancements;
use crate::config::{self, Config, listed};
use crate::guard;
use crate::land::{Area, Claim, Friend, Lands, Level, SERVER};
use crate::screens::Screens;
use flint_plugin::prelude::*;
use flint_plugin::{Given, config_text, storage, warn};
use std::collections::{HashMap, HashSet};

const LOOK_TEST: &str = include_str!("../testbench/homestead.toml");
/// Who may claim, and who may change what is not theirs.
pub const CLAIM: &str = "homestead.claim";
pub const ADMIN: &str = "homestead.admin";
/// How far `/claim <radius>` goes at most.
pub const FAR: i32 = 100;
/// How often it is seen who walks onto which land, and how often time played is counted, in ticks.
const LOOK: u32 = 10;
const COUNT: u64 = 5 * 60 * 20;
/// How long a border is drawn, and how long a first corner is remembered.
const SHOWN: u32 = 20 * 20;
const REMEMBERED: u64 = 5 * 60 * 20;
/// Saga's village belongs to everybody: no claims so many blocks round it.
const HEARTH: i32 = 96;
/// Those whose work on blocks harms nobody: they open doors, tend fields, lay eggs.
const HARMLESS: [&str; 3] = ["minecraft:villager", "minecraft:bee", "minecraft:turtle"];
/// What kills cattle without anybody's hand in it, in the names of damage.
const HARM: [&str; 4] = ["explosion", "fireball", "skull", "lightning"];
/// What need not be heard as long as nobody has land.
const GUARDS: [&str; 15] = [
    "on_block_break", "on_block_hit", "on_interact_entity", "on_plate_press", "on_mount", "on_entity_damage", "on_damage", "on_push", "on_projectile_hit", "on_lightning", "on_portal_open", "on_piston",
    "on_dispense", "on_tree_grow", "on_hopper_move",
];

/// The first corner somebody clicked.
struct Corner {
    at: BlockPos,
    when: u64,
    /// The claim whose corner it is, and the corner across, which stays.
    moves: Option<(u32, BlockPos)>,
}

/// What a player has earned.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Earned {
    minutes: u32,
    /// Given (or taken) by an admin.
    extra: i64,
}

pub struct Homestead {
    pub cfg: Config,
    pub lands: Lands,
    pub screens: Screens,
    corners: HashMap<i32, Corner>,
    earned: HashMap<String, Earned>,
    /// Admins who may do everything everywhere until they say otherwise.
    pub free: HashSet<i32>,
    /// On which claim each player was seen last.
    on: HashMap<i32, Option<u32>>,
    /// Where each player was when time was counted last.
    stood: HashMap<i32, Location>,
    counted: u64,
    look: u32,
    /// Chests that were just put down by somebody without land, by the task that looks at them.
    chests: HashMap<u32, (i32, BlockPos)>,
    /// Another number whenever a claim, or who may do everything, changes.
    stamp: u64,
}

fn said(p: &Player, done: Result<String, String>) {
    match done {
        Ok(done) => {
            p.play_sound("minecraft:block.amethyst_block.chime");
            p.send_message(&format!("§a{done}"));
        }
        Err(why) => p.send_message(&format!("§c{why}")),
    }
}

impl Homestead {
    // ---------- who may what ----------

    /// Whether a player may do something here. If not, they are told whose land it is.
    fn may(&self, p: &Player, at: BlockPos, level: Level) -> bool {
        let ok = self.lets(p, at, level);
        if !ok && let Some(c) = self.lands.at(at) {
            p.send_action_bar(&format!("§6This is {}", c.whose()));
        }
        ok
    }
    fn lets(&self, p: &Player, at: BlockPos, level: Level) -> bool {
        self.lands.at(at).is_none_or(|c| c.lets(&p.uuid, level)) || self.free.contains(&p.id)
    }
    /// The same for a block that may have another half: a bed across the border, a large chest.
    fn may_both(&self, p: &Player, at: BlockPos, block: &str, level: Level) -> bool {
        self.may(p, at, level) && server::other_half(at, block).is_none_or(|o| self.may(p, o, level))
    }
    /// The same for an entity that may be a player. Mobs do as they like, but for the blocks (`on_block_change`).
    fn may_by(&self, who: Option<i32>, at: BlockPos, level: Level) -> bool {
        self.lands.at(at).is_none() || who.and_then(server::get_player).is_none_or(|p| self.may(&p, at, level))
    }
    /// Whether what comes from there may do something here. None: nobody knows where it comes from.
    fn may_come(&self, from: &Origin, at: BlockPos) -> Option<bool> {
        match from.entity.as_ref().and_then(|e| server::get_player(e.id)) {
            Some(player) => Some(self.may(&player, at, Level::Build)),
            None => from.block.map(|b| self.lands.reaches(b, at)),
        }
    }

    /// Has the server ask about what happens on somebody's land, and about nothing else.
    fn listen(&self) -> Result<(), String> {
        let any = !self.lands.is_empty();
        let rule = self.lands.all().fold(ChangeRule::any().with_turns(), |rule, c| {
            let corner = |x, y, z| BlockPos::in_dimension(c.area.dimension, x, y, z);
            rule.within(corner(c.area.west, i32::MIN, c.area.north), corner(c.area.east, i32::MAX, c.area.south))
        });
        // (A rule without a place would be about every place.)
        server::hear_changes(if any { std::slice::from_ref(&rule) } else { &[] })?;
        for event in GUARDS {
            server::hear(event, any)?;
        }
        let tool = [self.cfg.tool.as_str()];
        server::hear_with("on_interact", if any { &[] } else { &tool })
    }

    // ---------- keeping it ----------

    fn save(&self, id: u32) {
        let Some(c) = self.lands.get(id) else { return };
        if let Err(e) = storage::set(&format!("claim/{id}"), c.saved(c.area.dimension.id())) {
            warn!("{} is not saved: {e}", c.title());
        }
    }

    /// After a claim's rules, name or people changed.
    pub fn changed(&mut self, id: u32) {
        self.save(id);
        self.map(id);
        self.stamp += 1;
        server::publish("homestead:changed", "");
        self.spare();
    }
    /// Volcanoes and storms leave claimed land alone (Caldera, Tempest).
    fn spare(&self) {
        let lines: Vec<String> = self.lands.all().map(|c| c.area.spare()).collect();
        server::publish("caldera:spare", &lines.join("\n"));
    }
    /// All claims for the crate `claims`, with which other plugins ask before they change blocks: a line for each.
    fn told(&self, known: &str) -> String {
        let stamp = self.stamp.to_string();
        if known == stamp {
            return stamp;
        }
        let free: String = self.free.iter().filter_map(|id| server::get_player(*id)).map(|p| format!(" {}", p.uuid)).collect();
        let lines: String = self.lands.all().map(Claim::line).collect();
        format!("{stamp}\nfree{free}\n{lines}")
    }
    /// After land came, went or has other borders.
    fn moved(&mut self, id: u32) {
        self.changed(id);
        if let Err(e) = self.listen() {
            warn!("claims are not guarded as they should be: {e}");
        }
    }

    /// Shows a claim on the maps of the plugin Maps, or takes it away there.
    fn map(&self, id: u32) {
        if !self.cfg.on_map {
            return;
        }
        let body = match self.lands.get(id) {
            Some(c) => {
                let a = &c.area;
                let (e, s) = (a.east + 1, a.south + 1);
                let color = if c.owner == SERVER { "#d9a441" } else { "#5fae57" };
                serde_json::json!({"id": format!("claim-{id}"), "name": c.title(), "world": a.dimension.id(), "color": color,
                    "points": [[a.west, a.north], [e, a.north], [e, s], [a.west, s]]})
            }
            None => serde_json::json!({"id": format!("claim-{id}"), "remove": true}),
        };
        server::publish("maps:area", &body.to_string());
    }

    fn earned(&mut self, uuid: &str) -> &mut Earned {
        self.earned.entry(uuid.into()).or_insert_with(|| {
            let text = storage::get(&format!("player/{uuid}")).unwrap_or_default();
            let mut n = text.split(' ');
            Earned { minutes: n.next().and_then(|n| n.parse().ok()).unwrap_or(0), extra: n.next().and_then(|n| n.parse().ok()).unwrap_or(0) }
        })
    }
    fn keep_earned(&mut self, uuid: &str) {
        let e = *self.earned(uuid);
        if let Err(why) = storage::set(&format!("player/{uuid}"), format!("{} {}", e.minutes, e.extra)) {
            warn!("the land of {uuid} is not saved: {why}");
        }
    }
    /// How much land a player may have in all.
    pub fn allowed(&mut self, uuid: &str) -> i64 {
        let e = *self.earned(uuid);
        allowance(&self.cfg, e.minutes, e.extra)
    }

    // ---------- claiming ----------

    /// Whether this land can be a player's. `but`: the claim that is to have these borders.
    fn fits(&mut self, p: &Player, a: &Area, but: Option<u32>, server: bool) -> Result<(), String> {
        let c = &self.cfg;
        if c.not_in.iter().any(|d| *d == a.dimension.id()) {
            return Err("There are no claims in this world".into());
        }
        let ((x, z), least) = (a.sides(), c.shortest_side);
        if x < least || z < least {
            return Err(format!("That is {x} by {z} blocks. Each side has to be {least} or more"));
        }
        if let Some(near) = self.lands.in_the_way(a, but) {
            let whose = if near.owner == p.uuid { "your own land".into() } else { near.whose() };
            return Err(format!("Some of this is {whose} already"));
        }
        if server {
            return Ok(());
        }
        if but.is_none() && self.lands.of(&p.uuid).len() >= c.most_claims {
            return Err(format!("You have {} claims, and no more are allowed", c.most_claims));
        }
        let had = but.and_then(|id| self.lands.get(id)).map_or(0, |c| c.area.blocks());
        let left = self.allowed(&p.uuid) - self.lands.blocks_of(&p.uuid) + had;
        if a.blocks() > left.max(had) {
            return Err(format!("That is {} blocks, and you have {} left. You get {} more for every hour you play", a.blocks(), left.max(0), self.cfg.per_hour));
        }
        if let Ok(Some(at)) = server::ask("saga", "hearth", "")
            && let [d, x, _, z] = at.split(' ').collect::<Vec<_>>()[..]
            && let (Ok(x), Ok(z)) = (x.parse::<f64>(), z.parse::<f64>())
            && Dimension::named(d) == Some(a.dimension)
            && a.meets(&Area::round(BlockPos::in_dimension(a.dimension, x as i32, 0, z as i32), HEARTH))
        {
            return Err("The Hearth belongs to everybody. Look for land a little further away".into());
        }
        Ok(())
    }

    pub fn claim(&mut self, p: &Player, area: Area) -> Result<String, String> {
        if !p.has_permission(CLAIM) {
            return Err("You may not claim land here".into());
        }
        self.fits(p, &area, None, false)?;
        // (A number is not used again: the maps and other plugins know claims by it.)
        let id = self.lands.next_id().max(storage::get_as("next").unwrap_or(1));
        storage::set("next", id + 1)?;
        self.lands.put(Claim::new(id, area, &p.uuid, &p.name));
        self.moved(id);
        self.on.insert(p.id, self.lands.at(p.block_pos()).map(|c| c.id));
        self.show(p, id);
        advancements::give(p, "first");
        self.grown(p);
        let (x, z) = area.sides();
        Ok(format!("This is your land now, {x} by {z} blocks. /claim has all there is to it"))
    }

    fn grown(&self, p: &Player) {
        if self.lands.blocks_of(&p.uuid) >= 5000 {
            advancements::give(p, "large");
        }
    }

    pub fn resize(&mut self, p: &Player, id: u32, area: Area) -> Result<String, String> {
        let c = self.lands.get(id).ok_or("This land is nobody's any more")?;
        let server = c.owner == SERVER;
        if !self.owns(p, id) {
            return Err("This is not your land".into());
        }
        self.fits(p, &area, Some(id), server)?;
        let mut c = self.lands.remove(id).ok_or("This land is nobody's any more")?;
        c.area = area;
        self.lands.put(c);
        self.moved(id);
        self.show(p, id);
        self.grown(p);
        let (x, z) = area.sides();
        Ok(format!("Your land is {x} by {z} blocks now"))
    }

    pub fn give_up(&mut self, p: &Player, id: u32) -> Result<String, String> {
        if !self.owns(p, id) {
            return Err("This is not your land".into());
        }
        self.lands.remove(id);
        storage::delete(&format!("claim/{id}"));
        self.moved(id);
        p.erase_all();
        Ok("This is nobody's land again".into())
    }

    /// Whether somebody may decide about a claim: its owner, or an admin who said `/claimadmin ignore`.
    pub fn owns(&self, p: &Player, id: u32) -> bool {
        self.free.contains(&p.id) || self.lands.get(id).is_some_and(|c| c.owner == p.uuid)
    }

    fn mine(&self, p: &Player) -> Result<u32, String> {
        let here = self.lands.at(p.block_pos()).map(|c| c.id);
        here.filter(|id| self.owns(p, *id)).ok_or("This is not your land".into())
    }

    /// Draws the border for one player: green where they may do things, red where they may not.
    pub fn show(&self, p: &Player, id: u32) {
        let Some(c) = self.lands.get(id) else { return };
        let y = p.block_pos().y;
        let corner = |x, y, z| BlockPos::in_dimension(c.area.dimension, x, y, z);
        let color = if self.lets(p, corner(c.area.west, y, c.area.north), Level::Build) { 0x55ff55 } else { 0xff5555 };
        let border = Drawing::blocks("border", corner(c.area.west, y, c.area.north), corner(c.area.east, y + 2, c.area.south));
        p.erase(&["corner"]);
        if let Err(e) = p.draw(&[border.color(color).through_blocks().lasts(SHOWN)]) {
            warn!("{} does not see the border: {e}", p.name);
        }
    }

    fn show_here(&self, p: &Player) -> Result<String, String> {
        let c = self.lands.at(p.block_pos()).ok_or("This is nobody's land")?;
        self.show(p, c.id);
        let (x, z) = c.area.sides();
        Ok(format!("This is {}, {x} by {z} blocks", c.whose()))
    }

    // ---------- people ----------

    /// `level` None: they may do nothing there any more. `who` can be `everybody`.
    pub fn trust(&mut self, p: &Player, id: u32, who: &str, level: Option<Level>) -> Result<String, String> {
        if !self.owns(p, id) {
            return Err("This is not your land".into());
        }
        let known = if who.eq_ignore_ascii_case("everybody") { None } else { Some(server::get_known_player(who)) };
        let c = self.lands.get_mut(id).ok_or("This land is nobody's any more")?;
        let name = match known {
            None => {
                c.everybody = level;
                "Everybody".to_string()
            }
            Some(known) => {
                let old = c.friends.iter().position(|f| f.uuid == who || f.name.eq_ignore_ascii_case(who) || known.as_ref().is_some_and(|k| k.uuid == f.uuid));
                match (level, old) {
                    (None, None) => return Err(format!("{who} may do nothing here as it is")),
                    (None, Some(i)) => c.friends.remove(i).name,
                    (Some(level), Some(i)) => {
                        c.friends[i].level = level;
                        c.friends[i].name.clone()
                    }
                    (Some(level), None) => {
                        let k = known.ok_or(format!("Nobody called {who} has been on this server"))?;
                        if k.uuid == c.owner {
                            return Err("This land is theirs already".into());
                        }
                        c.friends.push(Friend { uuid: k.uuid, name: k.name.clone(), level });
                        k.name
                    }
                }
            }
        };
        let title = c.whose();
        self.changed(id);
        Ok(match level {
            Some(level) => {
                advancements::give(p, "trust");
                format!("{name} may do things on this land now. {}: {}", level.name(), level.about().to_lowercase())
            }
            None => format!("{name} may not do things on {title} any more"),
        })
    }

    pub fn rename(&mut self, p: &Player, id: u32, name: &str) -> Result<(), String> {
        if !self.owns(p, id) {
            return Err("This is not your land".into());
        }
        let c = self.lands.get_mut(id).ok_or("This land is nobody's any more")?;
        c.name = clean(name);
        self.changed(id);
        Ok(())
    }

    // ---------- the shovel ----------

    /// Somebody clicked on a block with the tool.
    fn corner(&mut self, p: &Player, at: BlockPos) {
        let now = server::current_tick();
        let picked = self.corners.remove(&p.id).filter(|c| c.at.dimension == at.dimension && now.saturating_sub(c.when) < REMEMBERED);
        if let Some(c) = picked {
            if c.at == at {
                // (A finger or a button held down clicks again and again.)
                if now.saturating_sub(c.when) < 15 {
                    self.corners.insert(p.id, Corner { when: now, ..c });
                } else {
                    p.erase(&["corner"]);
                    p.send_action_bar("§7Corner forgotten");
                }
                return;
            }
            p.erase(&["corner"]);
            let done = match c.moves {
                Some((id, across)) => self.resize(p, id, Area::between(across, at)),
                None => self.claim(p, Area::between(c.at, at)),
            };
            return said(p, done);
        }
        let mut moves = None;
        if let Some(c) = self.lands.at(at) {
            let across = c.area.across(at).filter(|_| self.owns(p, c.id));
            let Some(across) = across else {
                let more = if self.owns(p, c.id) { ". Click on one of its corners to move that corner" } else { "" };
                p.send_message(&format!("§6This is {}{more}", c.whose()));
                return self.show(p, c.id);
            };
            moves = Some((c.id, across));
        } else if !p.has_permission(CLAIM) {
            return p.send_message("§cYou may not claim land here");
        }
        let mark = Drawing::blocks("corner", at, at).color(0xffd54a).through_blocks().lasts(REMEMBERED as u32);
        if let Err(e) = p.draw(&[mark]) {
            warn!("{} does not see the corner: {e}", p.name);
        }
        p.play_sound("minecraft:block.amethyst_block.hit");
        p.send_message(if moves.is_some() { "§eNow click where this corner should be" } else { "§eThat is one corner. Now click the one across from it" });
        self.corners.insert(p.id, Corner { at, when: now, moves });
    }

    /// The land around the first chest of somebody who has none.
    fn first_chest(&mut self, id: i32, at: BlockPos) {
        let Some(p) = server::get_player(id) else { return };
        let b = server::get_block(at);
        if !(b.starts_with("minecraft:chest") || b.starts_with("minecraft:barrel")) || !self.lands.of(&p.uuid).is_empty() {
            return;
        }
        // (If it does not fit there, nothing is lost: they have not asked for it.)
        if self.claim(&p, Area::round(at, self.cfg.first_chest)).is_ok() {
            p.play_sound("minecraft:block.amethyst_block.chime");
            let n = 2 * self.cfg.first_chest + 1;
            p.send_message(&format!("§aThe land around your chest is yours now, {n} by {n} blocks. Nobody else can change it or open the chest."));
            p.send_message("§7For more land, click two corners with a golden shovel. /claim has everything else.");
        }
    }

    // ---------- walking about ----------

    fn look(&mut self) {
        let players = server::online_players();
        if !self.lands.is_empty() {
            for p in &players {
                let here = self.lands.at(p.block_pos());
                let id = here.map(|c| c.id);
                let was = self.on.insert(p.id, id).flatten();
                if was != id {
                    match here {
                        Some(c) => p.send_action_bar(&format!("§6{}", c.title())),
                        None => p.send_action_bar("§7Nobody's land"),
                    }
                }
            }
        }
        let now = server::current_tick();
        if now.saturating_sub(self.counted) >= COUNT {
            self.counted = now;
            for p in &players {
                let still = self.stood.insert(p.id, p.location).is_some_and(|l| (l.x, l.z, l.yaw) == (p.location.x, p.location.z, p.location.yaw));
                if !still {
                    self.earned(&p.uuid).minutes += (COUNT / 1200) as u32;
                    self.keep_earned(&p.uuid);
                }
            }
        }
    }

    // ---------- the command ----------

    fn command(&mut self, p: &Player, given: &Given) -> Result<Option<String>, String> {
        let level = given.text("level").and_then(Level::named);
        if let Some(radius) = given.whole("radius") {
            return self.claim(p, Area::round(p.block_pos(), radius as i32)).map(Some);
        }
        if let Some(who) = given.text("player") {
            if let Some(blocks) = given.whole("blocks") {
                let k = server::get_known_player(who).ok_or(format!("Nobody called {who} has been on this server"))?;
                self.earned(&k.uuid).extra += blocks as i64;
                self.keep_earned(&k.uuid);
                return Ok(Some(format!("{} may have {} blocks of land now", k.name, self.allowed(&k.uuid))));
            }
            let level = if given.has("untrust") { None } else { Some(level.unwrap_or(Level::Build)) };
            let id = self.mine(p)?;
            return self.trust(p, id, who, level).map(Some);
        }
        if given.has("show") {
            return self.show_here(p).map(Some);
        }
        if given.has("remove") {
            let id = self.mine(p)?;
            return self.give_up(p, id).map(Some);
        }
        if given.has("ignore") {
            let on = self.free.insert(p.id) || !self.free.remove(&p.id);
            self.stamp += 1;
            return Ok(Some(if on { "You may do everything on everybody's land now. /claimadmin ignore again ends that" } else { "Other people's land is closed to you again" }.into()));
        }
        if given.has("server") {
            let id = self.mine(p)?;
            let c = self.lands.get_mut(id).ok_or("This is nobody's land")?;
            (c.owner, c.owner_name) = (SERVER.into(), "The server".into());
            self.changed(id);
            return Ok(Some("This land is the server's now, and takes nothing from yours".into()));
        }
        self.open(p);
        Ok(None)
    }
}

/// What a player calls their land, without colours and not too long.
fn clean(name: &str) -> String {
    let mut out = String::new();
    let mut chars = name.trim().chars();
    while let Some(c) = chars.next() {
        match c {
            '§' => drop(chars.next()),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.chars().take(32).collect::<String>().trim().into()
}

fn allowance(c: &Config, minutes: u32, extra: i64) -> i64 {
    let earned = c.start as i64 + minutes as i64 * c.per_hour as i64 / 60;
    (earned.min(c.most.max(c.start) as i64) + extra).max(0)
}

/// `<dimension> <x> <y> <z>`
fn place(w: &[&str]) -> Option<BlockPos> {
    let [d, x, y, z] = w else { return None };
    Some(BlockPos::in_dimension(Dimension::named(d)?, x.parse().ok()?, y.parse().ok()?, z.parse().ok()?))
}

// (An event that is once answered with `Unhandled` is not told again, so all end with `Allow`.)
impl Plugin for Homestead {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Homestead").offers("claims").asked_first()
    }

    fn content() -> Content {
        feats::content(panels::content(Content::new(), "homestead", &[], &panels::looks::DEED), "homestead", "minecraft:block/moss_block", &advancements::all())
    }

    fn enable() -> Result<Self, String> {
        worlds::storage(&["claim/"]);
        let cfg = config::parse(&config_text(config::DEFAULT)).unwrap_or_else(|e| {
            warn!("config.toml: {e}. Going on with the usual settings.");
            Config::default()
        });
        permission::declare(CLAIM, "Claim land", 0)?;
        permission::declare(ADMIN, "Change everybody's land (/claimadmin ignore), and give land to the server", 2)?;
        let level = || part::choice("level", &Level::ALL.map(Level::word));
        let admin = |c: Command| c.permission(ADMIN).op_level(2);
        Command::new("claim")
            .description("Land of your own")
            .form([])
            .form([part::whole("radius", 1..=FAR)])
            .form([part::word("show")])
            .form([part::word("remove")])
            .form([part::word("trust"), part::text("player")])
            .form([part::word("trust"), part::text("player"), level()])
            .form([part::word("untrust"), part::text("player")])
            .register()?;
        admin(Command::new("claimadmin"))
            .description("Everybody's land")
            .form([part::word("ignore")])
            .form([part::word("server")])
            .form([part::word("give"), part::text("player"), part::whole("blocks", -1_000_000..=1_000_000)])
            .register()?;
        let dimensions = server::dimensions();
        let named = |id: &str| dimensions.iter().find(|d| d.id == id).map(|d| d.dimension);
        let mut all = Vec::new();
        for key in storage::keys("claim/") {
            let read = key[6..].parse().ok().and_then(|id| Claim::read(id, &storage::get(&key)?, named));
            match read {
                Some(c) => all.push(c),
                None => warn!("{key} cannot be read, or its world is not there. It is kept as it is."),
            }
        }
        let me = Homestead {
            cfg,
            lands: Lands::new(all),
            screens: Screens::default(),
            corners: HashMap::new(),
            earned: HashMap::new(),
            free: HashSet::new(),
            on: HashMap::new(),
            stood: HashMap::new(),
            counted: server::current_tick(),
            look: server::schedule(LOOK, LOOK),
            chests: HashMap::new(),
            // (Another one than before a reload.)
            stamp: server::game_time() << 16,
        };
        me.listen()?;
        me.lands.all().for_each(|c| me.map(c.id));
        server::publish("testbench:test", LOOK_TEST);
        server::publish("homestead:changed", "");
        me.spare();
        Ok(me)
    }

    fn on_quit(&mut self, p: Player) -> Outcome {
        self.corners.remove(&p.id);
        self.stamp += self.free.remove(&p.id) as u64;
        self.on.remove(&p.id);
        self.stood.remove(&p.id);
        self.earned.remove(&p.uuid);
        self.screens.forget(p.id);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, _args: Vec<String>) -> Outcome {
        let given = Command::given();
        let done = match sender.player() {
            Some(p) => self.command(p, &given),
            None => Err("Only players have land".into()),
        };
        match done {
            Ok(Some(done)) => server::reply(&format!("§a{done}")),
            Ok(None) => {}
            Err(why) => server::refuse(&why),
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        if task == self.look {
            self.look();
        } else if let Some((id, at)) = self.chests.remove(&task) {
            self.first_chest(id, at);
        }
        Outcome::Allow
    }

    fn on_form_response(&mut self, p: Player, form: u32, response: FormResponse) -> Outcome {
        self.answered(&p, form, response);
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, _payload: String) -> Outcome {
        match topic.as_str() {
            "maps:ready" if from == "maps" => self.lands.all().for_each(|c| self.map(c.id)),
            "caldera:spare?" => self.spare(),
            "testbench:tests?" => server::publish("testbench:test", LOOK_TEST),
            _ => {}
        }
        Outcome::Allow
    }

    /// What other plugins ask, see README.md.
    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        let w: Vec<&str> = details.split(' ').collect();
        let yes = |is: bool| Reply::Answer(if is { "yes" } else { "no" }.into());
        match (question.as_str(), &w[..]) {
            ("may", [uuid, at @ .., level]) if Level::named(level).is_some() => match (place(at), Level::named(level)) {
                (Some(at), Some(level)) => yes(self.lands.at(at).is_none_or(|c| c.lets(uuid, level)) || self.free.iter().any(|id| server::get_player(*id).is_some_and(|p| p.uuid == *uuid))),
                _ => Reply::Refuse("<uuid> <dimension> <x> <y> <z> <use|chests|build>".into()),
            },
            ("may", _) => Reply::Refuse("<uuid> <dimension> <x> <y> <z> <use|chests|build>".into()),
            ("land", _) => Reply::Answer(self.told(&details)),
            ("areas", _) => {
                let all = self.lands.all().map(|c| {
                    let a = &c.area;
                    let builders: Vec<&str> = c.friends.iter().filter(|f| f.level == Level::Build).map(|f| f.uuid.as_str()).collect();
                    serde_json::json!({"id": c.id, "dimension": a.dimension.id(), "area": [a.west, a.north, a.east, a.south], "owner": c.owner, "name": c.title(),
                        "builders": builders, "everybody": c.everybody == Some(Level::Build)})
                });
                Reply::Answer(serde_json::Value::from(all.collect::<Vec<_>>()).to_string())
            }
            _ => Reply::Pass,
        }
    }

    // ---------- what players do with their hands ----------

    fn on_block_break(&mut self, p: Player, at: BlockPos, block: String) -> Outcome {
        Outcome::allow_if(!self.lands.near(at) || self.may_both(&p, at, &block, Level::Build))
    }
    fn on_block_hit(&mut self, p: Player, at: BlockPos, _block: String, _face: Direction) -> Outcome {
        Outcome::allow_if(self.may(&p, at, Level::Build))
    }
    fn on_block_place(&mut self, p: Player, at: BlockPos, block: String, _face: Direction) -> Outcome {
        if self.lands.near(at) && !self.may_both(&p, at, &block, Level::Build) {
            return Outcome::Cancel;
        }
        let chest = block.starts_with("minecraft:chest") || block.starts_with("minecraft:barrel");
        if chest && self.cfg.first_chest > 0 && p.game_mode == GameMode::Survival && self.lands.of(&p.uuid).is_empty() {
            // (Another plugin may still say no to the chest.)
            self.chests.insert(server::schedule(1, 0), (p.id, at));
        }
        Outcome::Allow
    }
    fn on_interact(&mut self, p: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if item.as_ref().is_some_and(|i| i.id == self.cfg.tool) && let Some(at) = block {
            if hand == Hand::MainHand {
                self.corner(&p, at);
            }
            return Outcome::Cancel;
        }
        // What is put against a block outside may stand inside: a boat, a painting, fire.
        let next = item.as_ref().and_then(|_| server::clicked()).map(|c| c.pos.next(c.face));
        if ![block, next].iter().flatten().any(|b| self.lands.near(*b)) {
            return Outcome::Allow;
        }
        let mut need = Level::Build;
        if let Some(at) = block {
            let state = server::get_block(at);
            if guard::open_to_all(&self.cfg, &state, item.as_ref()) {
                return Outcome::Allow;
            }
            if !(p.sneaking && item.is_some()) {
                need = guard::to_use(&state);
            }
            if !self.may_both(&p, at, &state, need) {
                return Outcome::Cancel;
            }
        }
        // (A door or a chest takes the click, so nothing is put beside it.)
        Outcome::allow_if(need != Level::Build || next.is_none_or(|n| self.may(&p, n, Level::Build)))
    }
    fn on_sign_change(&mut self, p: Player, at: BlockPos, _front: bool, _lines: Vec<String>) -> SignOutcome {
        if self.may(&p, at, Level::Build) { SignOutcome::Allow } else { SignOutcome::Cancel }
    }
    fn on_interact_entity(&mut self, p: Player, e: Entity, _hand: Hand) -> Outcome {
        let at = e.location.block();
        // (Whose dog runs onto the land of somebody else may call it off.)
        Outcome::allow_if(self.lands.at(at).is_none() || !guard::belongs(&self.cfg, &e.kind) || e.belongs_to(&p) || self.may(&p, at, guard::to_click(&e.kind)))
    }
    fn on_plate_press(&mut self, at: BlockPos, _block: String, by: Entity) -> Outcome {
        Outcome::allow_if(self.may_by(Some(by.id), at, Level::Use))
    }
    fn on_mount(&mut self, rider: Entity, vehicle: Entity) -> Outcome {
        let at = vehicle.location.block();
        if self.lands.at(at).is_none() || !guard::belongs(&self.cfg, &vehicle.kind) {
            return Outcome::Allow;
        }
        let own = server::get_player(rider.id).is_some_and(|p| vehicle.belongs_to(&p));
        Outcome::allow_if(own || self.may_by(Some(rider.id), at, guard::to_click(&vehicle.kind)))
    }

    // ---------- what they do from afar, and to each other ----------

    fn on_entity_damage(&mut self, e: Entity, _amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let at = e.location.block();
        let Some(c) = self.lands.at(at).filter(|_| guard::belongs(&self.cfg, &e.kind)) else { return DamageOutcome::Allow };
        // (Magic of nobody's: the skull of a wither that is gone, for one.)
        let harm = !c.explosions && (cause == "minecraft:magic" || HARM.iter().any(|h| cause.contains(h)));
        if harm || !self.may_by(attacker, at, guard::to_hit(&e.kind)) { DamageOutcome::Cancel } else { DamageOutcome::Allow }
    }
    fn on_damage(&mut self, p: Player, _amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        let peace = |at: BlockPos| self.lands.at(at).is_some_and(|c| c.peace);
        match attacker.filter(|a| *a != p.id).and_then(server::get_player) {
            Some(a) if peace(p.block_pos()) || peace(a.block_pos()) => {
                a.send_action_bar("§6There is peace on this land");
                DamageOutcome::Cancel
            }
            _ => DamageOutcome::Allow,
        }
    }
    fn on_push(&mut self, e: Entity, _push: Vec3, _blast: Location) -> Outcome {
        let at = e.location.block();
        let stays = self.lands.at(at).is_some() && guard::belongs(&self.cfg, &e.kind);
        Outcome::allow_if(!stays || self.may_come(&server::get_origin(), at).unwrap_or(false))
    }
    fn on_projectile_hit(&mut self, shot: Entity, shooter: Option<i32>, hit: ProjectileHit) -> Outcome {
        let (at, level) = match hit {
            ProjectileHit::Block(at) => (at, Level::Build),
            ProjectileHit::Entity(e) if guard::belongs(&self.cfg, &e.kind) => (e.location.block(), guard::to_hit(&e.kind)),
            // (An arrow in a zombie or in another player harms no land. What bursts there may.)
            ProjectileHit::Entity(e) => match shot.kind.ends_with("arrow") || shot.kind.ends_with(":trident") || shot.kind.ends_with(":snowball") || !shot.kind.starts_with("minecraft:") {
                true => return Outcome::Allow,
                false => (e.location.block(), Level::Build),
            },
        };
        Outcome::allow_if(self.may_by(shooter, at, level))
    }

    // ---------- what the world does ----------

    fn on_block_change(&mut self, at: BlockPos, old: String, new: String, cause: BlockCause) -> Outcome {
        let Some(c) = self.lands.at(at) else { return Outcome::Allow };
        let from = server::get_origin();
        if cause == BlockCause::Explosion {
            // (A creeper is nobody's, so where explosions are allowed, it is as well.)
            return Outcome::allow_if(c.explosions && self.may_come(&from, at).unwrap_or(true));
        }
        // Fire does not get about, not even from one block of the claim to the next.
        if !c.fire && new.starts_with("minecraft:fire") && !guard::burns(&old) && from.block.is_some_and(|b| guard::burns(&server::get_block(b))) {
            return Outcome::Cancel;
        }
        // Water stays on its side of the border, and so does whatever else spreads. Nor may a stranger jump on
        // the crops or use bone meal.
        Outcome::allow_if(self.may_come(&from, at).unwrap_or_else(|| {
            // Sand that lands where it fell from, but not what somebody shoots over the border, and no
            // endermen, ravagers, silverfish.
            let straight = |l: &Location| l.x.rem_euclid(1.0) == 0.5 && l.z.rem_euclid(1.0) == 0.5;
            let harmless = |e: &Entity| HARMLESS.contains(&e.kind.as_str()) || listed(&self.cfg.animals, &e.kind) || e.kind == "minecraft:falling_block" && straight(&e.location);
            cause != BlockCause::Entity || from.entity.is_some_and(|e| harmless(&e))
        }))
    }
    fn on_lightning(&mut self, at: Location, _cause: BoltCause, by: Option<Entity>) -> Outcome {
        // A storm turns villagers to witches and pigs to worse. What a rod draws is as somebody wants it.
        let at = at.block();
        if self.lands.at(at).is_none() {
            return Outcome::Allow;
        }
        let rod = [at, at.offset(0, -1, 0)].iter().any(|b| server::get_block(*b).contains("lightning_rod"));
        Outcome::allow_if(match by {
            Some(by) => self.may_by(Some(by.id), at, Level::Build),
            None => rod,
        })
    }
    fn on_portal_open(&mut self, _way: PortalWay, blocks: Vec<BlockPos>) -> Outcome {
        let from = server::get_origin();
        Outcome::allow_if(blocks.iter().all(|b| self.lands.at(*b).is_none() || self.may_come(&from, *b).unwrap_or(false)))
    }
    fn on_piston(&mut self, at: BlockPos, direction: Direction, extending: bool, blocks: Vec<BlockPos>) -> Outcome {
        let to = if extending { direction } else { direction.opposite() };
        // (Its own head comes out as well, also when there is nothing to push.)
        let l = &self.lands;
        Outcome::allow_if(l.reaches(at, at.next(direction)) && blocks.iter().all(|b| l.reaches(at, *b) && l.reaches(at, b.next(to))))
    }
    fn on_dispense(&mut self, at: BlockPos, _item: ItemStack) -> Outcome {
        if !self.lands.near(at) {
            return Outcome::Allow;
        }
        let block = server::get_block(at);
        let front = [Direction::Down, Direction::Up, Direction::North, Direction::South, Direction::West, Direction::East].into_iter().find(|d| block.contains(&format!("facing={}", d.name())));
        Outcome::allow_if(front.is_none_or(|f| self.lands.reaches(at, at.next(f))))
    }
    fn on_hopper_move(&mut self, from: DataHolder, to: DataHolder, _item: ItemStack) -> Outcome {
        let place = |h: DataHolder| match h {
            DataHolder::Block(at) => Some(at),
            DataHolder::Entity(id) => server::get_entity(id).map(|e| e.location.block()),
            DataHolder::Structure(_) => None,
        };
        // (Neither out of somebody's chest nor into it.)
        Outcome::allow_if(place(from).zip(place(to)).is_none_or(|(a, b)| self.lands.reaches(a, b) && self.lands.reaches(b, a)))
    }
    fn on_tree_grow(&mut self, _player: Option<Player>, at: BlockPos, _block: String, blocks: Vec<BlockPos>) -> Outcome {
        Outcome::allow_if(blocks.iter().all(|b| self.lands.reaches(at, *b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_plain_and_short() {
        assert_eq!(clean("  §cRed\n §lBarn "), "Red Barn");
        assert_eq!(clean(&"x".repeat(50)).len(), 32);
    }

    #[test]
    fn land_grows_with_time_up_to_the_most() {
        let c = Config::default();
        assert_eq!([0, 5, 60, 600, 10_000_000].map(|m| allowance(&c, m, 0)), [1000, 1016, 1200, 3000, 50000]);
        assert_eq!((allowance(&c, 0, 500), allowance(&c, 0, -5000), allowance(&c, 10_000_000, 7)), (1500, 0, 50007));
    }
}
