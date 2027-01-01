//! The plugin itself: who is online, the events, the clock, and what every command needs.

use crate::commands::{self, Cmd};
use crate::config::{self, Config, Respawn, cents};
use crate::store::{self, Loc, Place, User, now};
use crate::teleport::{Pending, Settle, Random, Request};
use crate::text::{color, fill, money, plain};
use crate::{items, signs, world};
use flint_plugin::prelude::*;
use flint_plugin::{color as c, info, warn};
use std::collections::{BTreeMap, HashMap};

/// How a command went wrong.
pub enum Fail {
    /// Say this.
    Say(String),
    /// Show how the command is used.
    Usage,
}

impl From<String> for Fail {
    fn from(s: String) -> Fail {
        Fail::Say(s)
    }
}

impl From<&str> for Fail {
    fn from(s: &str) -> Fail {
        Fail::Say(s.into())
    }
}

pub type Res<T = ()> = Result<T, Fail>;

/// Whoever runs a command.
#[derive(Clone)]
pub struct Ctx {
    pub who: Option<Player>,
}

impl Ctx {
    pub fn player(p: &Player) -> Ctx {
        Ctx { who: Some(p.clone()) }
    }

    /// The player, for commands the console cannot use.
    pub fn me(&self) -> Res<&Player> {
        self.who.as_ref().ok_or_else(|| "Only players can run this command; specify a player.".into())
    }

    pub fn may(&self, node: &str) -> bool {
        self.who.as_ref().is_none_or(|p| p.has_permission(&format!("essentials.{node}")))
    }

    pub fn need(&self, node: &str) -> Res {
        if self.may(node) { Ok(()) } else { Err("You don't have permission to do that.".into()) }
    }

    /// The name that goes into records.
    pub fn name(&self) -> &str {
        self.who.as_ref().map_or("Console", |p| &p.name)
    }

    pub fn uuid(&self) -> &str {
        self.who.as_ref().map_or("console", |p| &p.uuid)
    }

    pub fn say(&self, msg: impl AsRef<str>) {
        match &self.who {
            Some(p) => p.send_message(msg.as_ref()),
            None => server::reply(msg.as_ref()),
        }
    }

    /// Whether they know that a player is here: not of someone who vanished.
    pub fn sees(&self, p: &Player) -> bool {
        self.who.as_ref().is_none_or(|w| w.uuid == p.uuid || w.can_see(p))
    }

    pub fn is(&self, p: &Player) -> bool {
        self.who.as_ref().is_some_and(|w| w.uuid == p.uuid)
    }
}

/// A page someone has open.
pub enum Menu {
    Kits(Vec<String>),
    Kit(String),
}

/// What decides a player's name in the player list, besides the config and their own name.
#[derive(PartialEq)]
struct ListedFrom {
    rank: Option<usize>,
    hidden: bool,
    away: bool,
    nick: Option<String>,
}

/// A player who is online.
pub struct Session {
    pub id: i32,
    pub user: User,
    pub last: Location,
    /// Second of the plugin's clock they last did something.
    pub active: u64,
    pub afk: Option<String>,
    pub requests: Vec<Request>,
    /// Who /r answers: a UUID or "console".
    pub reply_to: Option<String>,
    /// Command name to when it may be used again.
    pub cooldowns: HashMap<String, i64>,
    /// A command that waits to be typed again.
    pub confirm: Option<(String, i64)>,
    pub menu: Option<Menu>,
    pub joined: i64,
    /// Their name in the player list, where it is not the game's own.
    pub listed: Option<String>,
    /// What that name was made from.
    listed_from: Option<ListedFrom>,
    /// A sign's text to paste (/editsign copy).
    pub sign_copy: Vec<String>,
}

pub struct Essentials {
    pub cfg: Config,
    pub online: HashMap<String, Session>,
    pub warps: BTreeMap<String, Place>,
    pub jails: BTreeMap<String, Place>,
    pub spawns: BTreeMap<String, Place>,
    pub kits: BTreeMap<String, commands::kits::Kit>,
    pub panels: panels::Panels,
    /// The permission of each rank in the config.
    pub rank_nodes: Vec<String>,
    /// Item id to cents.
    pub worth: HashMap<String, i64>,
    pub signs: HashMap<store::SignPos, store::Sign>,
    pub pending: Vec<Pending>,
    pub settling: Vec<Settle>,
    pub random: Vec<Random>,
    /// Things to do at a tick.
    pub later: Vec<(u64, Later)>,
    /// What the game's own commands were asked for, and in which tick (see `games_own`).
    handed_on: (u64, Vec<String>),
    /// Every name and alias to the command it is.
    names: HashMap<String, usize>,
    table: Vec<Cmd>,
    /// Addresses of players who are logging in.
    logins: HashMap<String, String>,
    pub seconds: u64,
    beats: u64,
    announced: usize,
    pub tps: Tps,
}

/// How fast the server ticks: the world's own count of ticks against the clock. (`current_tick` is no help: Flint works it
/// out from the clock, 50 ms each, so it goes on at 20 a second however slow the server is.)
#[derive(Default)]
pub struct Tps {
    marks: std::collections::VecDeque<(std::time::Instant, u64)>,
}

impl Tps {
    fn mark(&mut self, now: std::time::Instant, ticks: u64) {
        self.marks.push_back((now, ticks));
        if self.marks.len() > 61 {
            self.marks.pop_front();
        }
    }

    /// Ticks a second over the last minute at most. None: nothing to go by yet.
    pub fn rate(&self) -> Option<f64> {
        let (a, b) = (self.marks.front()?, self.marks.back()?);
        let secs = b.0.duration_since(a.0).as_secs_f64();
        (secs > 0.0).then(|| (b.1.saturating_sub(a.1) as f64 / secs).min(20.0))
    }
}

pub enum Later {
    /// Send a player somewhere, without asking.
    Teleport(String, Location),
    /// Give back an item that never runs out.
    Refill(String, String),
    Explode(i32, f32),
    Welcome(String),
}

/// The clock ticks four times a second.
const BEAT: u32 = 5;

impl Essentials {
    fn load_config() -> Result<Config, String> {
        Config::parse(&flint_plugin::config_text(config::DEFAULT))
    }

    /// Everything the config decides, at start and after /essentials reload.
    pub fn apply_config(&mut self) -> Result<(), String> {
        let declare = |node: String, what: String, level: u8| permission::declare(&format!("essentials.{node}"), &what, level);
        for (node, what, level) in commands::NODES {
            declare(node.to_string(), what.to_string(), *level)?;
        }
        for (name, n) in &self.cfg.homes.limits {
            if name != "default" {
                declare(format!("homes.{name}"), format!("Up to {n} homes"), 4)?;
            }
        }
        for r in &self.cfg.chat.ranks {
            declare(format!("rank.{}", r.name), format!("Chat rank: {}", r.name), r.level)?;
        }
        self.rank_nodes = self.cfg.chat.ranks.iter().map(|r| format!("essentials.rank.{}", r.name)).collect();
        for s in self.online.values_mut() {
            s.listed_from = None;
        }
        self.kits.clear();
        for (name, k) in &self.cfg.kits {
            let kit = commands::kits::Kit::from_config(k).map_err(|e| format!("config.toml: kit {name}: {e}"))?;
            declare(format!("kits.{name}"), format!("Access to kit {name}"), k.level)?;
            self.kits.insert(name.clone(), kit);
        }
        for (name, cooldown, stacks) in store::kits()? {
            declare(format!("kits.{name}"), format!("Access to kit {name}"), 2)?;
            self.kits.insert(name, commands::kits::Kit::from_game(cooldown, &stacks));
        }
        self.worth.clear();
        for (id, price) in &self.cfg.worth {
            let id = items::item_id(id).ok_or_else(|| format!("config.toml: worth: unknown item '{id}'"))?;
            self.worth.insert(id, cents(*price));
        }
        self.worth.extend(store::worth()?);
        self.hear_changes()
    }

    pub fn reload(&mut self) -> Result<(), String> {
        let new = Self::load_config()?;
        let old = std::mem::replace(&mut self.cfg, new);
        if let Err(e) = self.apply_config() {
            self.cfg = old;
            self.apply_config()?;
            return Err(e);
        }
        Ok(())
    }

    fn register(&mut self) -> Result<(), String> {
        let off = |n: &str| self.cfg.general.disabled_commands.iter().any(|d| d == n);
        for (i, cmd) in self.table.iter().enumerate() {
            if off(cmd.name) {
                continue;
            }
            let mut b = Command::new(cmd.name).description(cmd.about).usage(&format!("/{} {}", cmd.name, cmd.usage)).op_level(cmd.level).permission(&cmd.node());
            for a in cmd.aliases.iter().filter(|a| !off(a)) {
                b = b.alias(a);
                self.names.insert(a.to_string(), i);
            }
            b.register()?;
            self.names.insert(cmd.name.to_string(), i);
        }
        for name in self.cfg.messages.commands.keys() {
            if self.names.contains_key(name) {
                return Err(format!("config.toml: messages.commands: /{name} already exists"));
            }
            Command::new(name).description("Display custom server info").usage(&format!("/{name}")).register()?;
        }
        Ok(())
    }

    /// The command a typed name stands for.
    pub fn command_name<'a>(&'a self, typed: &'a str) -> &'a str {
        self.names.get(typed).map_or(typed, |&i| self.table[i].name)
    }

    pub fn table(&self) -> &[Cmd] {
        &self.table
    }

    // ----- players -----

    /// Whether to hand something on to the game's own command of the same name, with
    /// `execute run`. Newer servers give even that to this plugin, in the same tick: when it
    /// comes back the answer is false, or it would go round until the server crashes.
    pub fn games_own(&mut self, what: &str) -> bool {
        let tick = server::current_tick();
        if self.handed_on.0 != tick {
            self.handed_on = (tick, Vec::new());
        }
        let new = !self.handed_on.1.iter().any(|x| x == what);
        if new {
            self.handed_on.1.push(what.into());
        }
        new
    }

    pub fn session(&mut self, uuid: &str) -> Option<&mut Session> {
        self.online.get_mut(uuid)
    }

    pub fn player(&self, uuid: &str) -> Option<Player> {
        self.online.get(uuid).and_then(|s| server::get_player(s.id))
    }

    /// The record of a player who may be offline.
    pub fn user(&self, uuid: &str) -> Result<Option<User>, String> {
        match self.online.get(uuid) {
            Some(s) => Ok(Some(s.user.clone())),
            None => store::user(uuid),
        }
    }

    /// The record of a player by name, online or not. Someone's whole name counts before the
    /// start of another's: `/ban Al` is about Al, even while only Alice is here.
    pub fn find_user(&self, name: &str) -> Res<User> {
        if server::find_player(name).is_none() {
            if let Some(u) = store::user_named(name)?.filter(|u| u.name.eq_ignore_ascii_case(name)) {
                return self.user(&u.uuid)?.ok_or_else(|| "Player not found.".into());
            }
        }
        if let Some(p) = self.find_online(name) {
            if let Some(s) = self.online.get(&p.uuid) {
                return Ok(s.user.clone());
            }
        }
        store::user_named(name.trim_start_matches(self.cfg.general.nick_prefix.as_str()))?.ok_or_else(|| format!("Player {} has never joined this server.", plain(name)).into())
    }

    /// Change a player's record, online or not, and save it.
    pub fn edit<T>(&mut self, uuid: &str, f: impl FnOnce(&mut User) -> T) -> Result<T, String> {
        let start = cents(self.cfg.economy.starting_balance);
        if let Some(s) = self.online.get_mut(uuid) {
            let r = f(&mut s.user);
            store::save_user(&s.user, start)?;
            return Ok(r);
        }
        let mut u = store::user(uuid)?.ok_or("Player not found.")?;
        let r = f(&mut u);
        store::save_user(&u, start)?;
        Ok(r)
    }

    /// Someone online by name, nickname or the start of either.
    pub fn find_online(&self, name: &str) -> Option<Player> {
        if let Some(p) = server::find_player(name) {
            return Some(p);
        }
        let typed = name.trim_start_matches(self.cfg.general.nick_prefix.as_str()).to_lowercase();
        if typed.is_empty() {
            return None;
        }
        let nick = |s: &Session| s.user.nick.as_deref().map(|n| plain(n).to_lowercase());
        let exact = self.online.values().find(|s| nick(s).is_some_and(|n| n == typed));
        let mut starts: Vec<&Session> =
            self.online.values().filter(|s| s.user.name.to_lowercase().starts_with(&typed) || nick(s).is_some_and(|n| n.starts_with(&typed))).collect();
        starts.sort_by_key(|s| s.user.name.len());
        exact.or(starts.first().copied()).and_then(|s| server::get_player(s.id))
    }

    pub fn target(&self, ctx: &Ctx, name: &str) -> Res<Player> {
        self.find_online(name).filter(|p| ctx.sees(p)).ok_or_else(|| format!("Player {} is not online.", plain(name)).into())
    }

    /// Who a command is about: the named player (`*` for everyone), if the sender has
    /// `essentials.<node>.others`, else the sender.
    pub fn targets(&self, ctx: &Ctx, arg: Option<&String>, node: &str) -> Res<Vec<Player>> {
        match arg.map(String::as_str) {
            None | Some("@s") => Ok(vec![ctx.me()?.clone()]),
            Some("*" | "@a") => {
                ctx.need(&format!("{node}.others"))?;
                let all = server::online_players();
                if all.is_empty() { Err("No players are online.".into()) } else { Ok(all) }
            }
            Some(name) => {
                let p = self.target(ctx, name)?;
                if !ctx.is(&p) {
                    ctx.need(&format!("{node}.others"))?;
                }
                Ok(vec![p])
            }
        }
    }

    /// The name others see: the nickname, or the name.
    pub fn shown(&self, u: &User) -> String {
        match &u.nick {
            Some(n) => format!("{}{n}§r", self.cfg.general.nick_prefix),
            None => u.name.clone(),
        }
    }

    pub fn display(&self, p: &Player) -> String {
        self.online.get(&p.uuid).map_or_else(|| p.name.clone(), |s| self.shown(&s.user))
    }

    pub fn display_of(&self, ctx: &Ctx) -> String {
        ctx.who.as_ref().map_or_else(|| "Console".into(), |p| self.display(p))
    }

    /// Tell everyone online who has a permission.
    pub fn notify(&self, node: &str, msg: &str) {
        info!("{}", plain(msg));
        let node = format!("essentials.{node}");
        for p in server::online_players() {
            if p.has_permission(&node) {
                p.send_message(msg);
            }
        }
    }

    pub fn money(&self, cents: i64) -> String {
        money(cents, &self.cfg.economy.symbol)
    }

    /// Text from the config, its placeholders filled for a player.
    pub fn filled(&self, template: &str, p: Option<&Player>) -> String {
        let (name, display, world, balance) = match p {
            Some(p) => (p.name.clone(), self.display(p), world::dim_title(p.location.dimension), self.money(store::balance(&p.uuid).unwrap_or(0))),
            None => ("Console".into(), "Console".into(), "Overworld", self.money(0)),
        };
        let online = self.online.values().filter(|s| s.user.vanished.is_none()).count().to_string();
        let max = server::get_server_info().max_players.to_string();
        fill(
            &color(template),
            &[("PLAYER", &name), ("DISPLAYNAME", &display), ("WORLD", world), ("BALANCE", &balance), ("ONLINE", &online), ("MAX", &max)],
        )
    }

    pub fn show_lines(&self, ctx: &Ctx, lines: &[String]) {
        for l in lines {
            ctx.say(self.filled(l, ctx.who.as_ref()));
        }
    }

    /// Take money from a player, or say they have too little.
    pub fn charge(&self, uuid: &str, amount: i64) -> Res {
        if amount > 0 && !store::add_money(uuid, -amount, cents(self.cfg.economy.min_balance), 0)? {
            return Err(format!("You need {} to do that.", self.money(amount)).into());
        }
        Ok(())
    }

    /// Give a player money. False when they would have more than anyone may.
    pub fn pay_in(&self, uuid: &str, amount: i64) -> Result<bool, String> {
        store::add_money(uuid, amount, 0, cents(self.cfg.economy.max_balance))
    }

    pub fn jailed(&self, uuid: &str) -> bool {
        self.online.get(uuid).is_some_and(|s| s.user.jail.is_some())
    }

    /// The mute someone is under, if it still holds.
    pub fn muted(&self, uuid: &str) -> Option<&store::Sentence> {
        self.online.get(uuid)?.user.mute.as_ref().filter(|m| !m.over())
    }

    // ----- joining and leaving -----

    fn open_session(&mut self, p: &Player) -> Result<bool, String> {
        let known = store::user(&p.uuid)?;
        let first = known.is_none();
        let mut u = known.unwrap_or_default();
        u.uuid = p.uuid.clone();
        u.name = p.name.clone();
        if let Some(ip) = self.logins.remove(&p.uuid) {
            u.ip = Some(ip);
        }
        if first {
            u.first_join = now();
        }
        // Nobody learns from /seen that someone hidden came.
        if u.vanished.is_none() {
            u.last_join = now();
        }
        store::save_user(&u, cents(self.cfg.economy.starting_balance))?;
        let s = Session {
            id: p.id,
            user: u,
            last: p.location,
            active: self.seconds,
            afk: None,
            requests: Vec::new(),
            reply_to: None,
            cooldowns: HashMap::new(),
            confirm: None,
            menu: None,
            joined: now(),
            listed: None,
            listed_from: None,
            sign_copy: Vec::new(),
        };
        self.online.insert(p.uuid.clone(), s);
        Ok(first)
    }

    /// What a player had switched on when they left: flying, its speed, and being hidden.
    fn restore(&mut self, p: &Player) {
        let Some(s) = self.online.get(&p.uuid) else { return };
        let (fly, speed, hidden) = (s.user.fly && p.has_permission("essentials.fly"), s.user.fly_speed, s.user.vanished.is_some());
        if fly || speed.is_some() {
            // Whoever left in the air is still in the air.
            let l = p.location;
            let below = BlockPos { dimension: l.dimension, x: l.x.floor() as i32, y: (l.y - 0.1).floor() as i32, z: l.z.floor() as i32 };
            let flying = p.flight().flying || fly && world::name(&server::get_block(below)) == "air";
            p.set_flight(Flight { allowed: fly, flying, speed: speed.unwrap_or(1.0) });
        }
        if hidden && self.stays_hidden(p) {
            p.send_message("§6You are still vanished. Use §e/vanish§6 to become visible.");
        }
    }

    /// Hide someone who had vanished. Who may not vanish any more is seen again.
    fn stays_hidden(&mut self, p: &Player) -> bool {
        if p.has_permission("essentials.vanish") {
            p.hide(Some("essentials.vanish.see"));
            return true;
        }
        if let Err(e) = self.edit(&p.uuid, |u| u.vanished = None) {
            warn!("{e}");
        }
        p.show();
        false
    }

    pub fn hidden(&self, uuid: &str) -> bool {
        self.online.get(uuid).is_some_and(|s| s.user.vanished.is_some())
    }

    /// The line everyone reads when a player joins, leaves or dies.
    fn announcement(&mut self, p: &Player, kind: Announcement, message: &str) -> ChatOutcome {
        // A player who joins has no session yet.
        let user = match self.user(&p.uuid) {
            Ok(u) => u.unwrap_or_default(),
            Err(e) => {
                warn!("{e}");
                Default::default()
            }
        };
        if user.vanished.is_some() && (kind != Announcement::Join || self.stays_hidden(p)) {
            return ChatOutcome::Cancel;
        }
        let m = &self.cfg.messages;
        let line = match kind {
            Announcement::Join => &m.join,
            Announcement::Quit => &m.quit,
            Announcement::Death => &m.death,
        };
        if line == "{MESSAGE}" {
            return ChatOutcome::Allow;
        }
        if line.is_empty() {
            return ChatOutcome::Cancel;
        }
        let display = if user.uuid.is_empty() { p.name.clone() } else { self.shown(&user) };
        ChatOutcome::Rewrite(fill(
            &color(line),
            &[("PLAYER", &p.name), ("DISPLAYNAME", &display), ("PREFIX", &self.prefix(p)), ("WORLD", world::dim_title(p.location.dimension)), ("MESSAGE", message)],
        ))
    }

    /// Keep a player's name in Java's player list as the config has it.
    fn list_name(&mut self, p: &Player) {
        let rank = if self.cfg.chat.player_list.is_empty() { None } else { self.rank(p) };
        let Some(s) = self.online.get(&p.uuid) else { return };
        let (hidden, away, nick) = (s.user.vanished.is_some(), s.afk.is_some(), &s.user.nick);
        if s.listed_from.as_ref().is_some_and(|f| f.rank == rank && f.hidden == hidden && f.away == away && f.nick == *nick) {
            return;
        }
        let from = ListedFrom { rank, hidden, away, nick: nick.clone() };
        let line = &self.cfg.chat.player_list;
        let name = (!line.is_empty()).then(|| {
            let state = if hidden {
                "§8[Vanished] "
            } else if away {
                "§7[AFK] "
            } else {
                ""
            };
            fill(&color(line), &[("PLAYER", &p.name), ("DISPLAYNAME", &self.shown(&s.user)), ("PREFIX", &self.rank_prefix(rank)), ("STATE", state)])
        });
        if name != s.listed {
            p.set_list_name(name.as_deref());
        }
        if let Some(s) = self.online.get_mut(&p.uuid) {
            s.listed = name;
            s.listed_from = Some(from);
        }
    }

    fn welcome(&mut self, uuid: &str) {
        let Some(p) = self.player(uuid) else { return };
        signs::hand_back(self, &p);
        let ctx = Ctx::player(&p);
        self.show_lines(&ctx, &self.cfg.messages.motd);
        match store::unread(uuid) {
            Ok(0) => {}
            Ok(n) => p.send_message(&format!("§6You have §e{}§6. Use §e/mail read§6 to view.", crate::text::plural(n as usize, "unread message"))),
            Err(e) => warn!("{e}"),
        }
    }

    /// Where a dead player comes back, when it is up to the plugin.
    fn respawn_place(&self, p: &Player) -> Option<Location> {
        if let Some(j) = self.online.get(&p.uuid).and_then(|s| s.user.jail.as_ref()) {
            return self.jails.get(&j.jail.to_lowercase()).map(|p| p.loc.into());
        }
        let bed = || server::entity_data(p.id).and_then(|d| crate::snbt::Value::parse(&d)).is_some_and(|v| v.get("respawn").is_some());
        match self.cfg.spawn.respawn {
            Respawn::Vanilla => None,
            Respawn::Bed if bed() => None,
            _ => self.spawns.get("default").map(|p| p.loc.into()),
        }
    }

    // ----- the clock -----

    fn beat(&mut self) {
        self.beats += 1;
        let tick = server::current_tick();
        let mut due = Vec::new();
        self.later.retain_mut(|(at, l)| {
            if *at > tick {
                return true;
            }
            due.push(std::mem::replace(l, Later::Explode(0, 0.0)));
            false
        });
        for l in due {
            match l {
                Later::Teleport(uuid, to) => {
                    if let Some(p) = self.player(&uuid) {
                        p.teleport(to);
                    }
                }
                Later::Refill(uuid, item) => {
                    if let Some(p) = self.player(&uuid) {
                        let _ = p.give(&item, 1);
                    }
                }
                Later::Explode(id, power) => {
                    if let Some(e) = server::get_entity(id) {
                        server::remove_entity(id);
                        server::explode(e.location, power, false, false);
                    }
                }
                Later::Welcome(uuid) => self.welcome(&uuid),
            }
        }
        self.run_pending();
        self.run_settling();
        self.run_random();
        if self.beats % (20 / BEAT as u64) == 0 {
            self.second();
        }
    }

    fn second(&mut self) {
        self.seconds += 1;
        let players = server::online_players();
        if players.is_empty() {
            // An empty server sleeps, which is not slowness.
            self.tps = Tps::default();
        } else {
            self.tps.mark(std::time::Instant::now(), server::game_time());
        }
        for p in players {
            let Some(s) = self.online.get_mut(&p.uuid) else { continue };
            let (a, b) = (s.last, p.location);
            let turned = a.yaw != b.yaw || a.pitch != b.pitch;
            s.last = b;
            if turned {
                self.active(&p.uuid);
            } else {
                self.check_idle(&p);
            }
            self.check_sentences(&p);
            self.list_name(&p);
            if self.hidden(&p.uuid) && self.seconds % 2 == 0 {
                p.send_action_bar("§7Vanished");
            }
        }
        if self.seconds % 10 == 0 {
            signs::sweep(self);
        }
        let every = self.cfg.messages.announcement_interval.max(1) as u64;
        if self.seconds % every == 0 && !self.cfg.messages.announcements.is_empty() && !self.online.is_empty() {
            let text = self.cfg.messages.announcements[self.announced % self.cfg.messages.announcements.len()].clone();
            self.announced += 1;
            for p in server::online_players() {
                p.send_message(&self.filled(&text, Some(&p)));
            }
        }
        // A crash loses a minute of play time at most. Each player has their own second of the
        // minute, so that a full server is not written down all at once.
        let turn = (self.seconds % 60) as i32;
        for uuid in self.online.iter().filter(|(_, s)| s.id.rem_euclid(60) == turn).map(|(uuid, _)| uuid.clone()).collect::<Vec<_>>() {
            self.save_time(&uuid);
        }
    }

    fn save_time(&mut self, uuid: &str) {
        let r = self.edit_session(uuid, |s| {
            let t = now();
            s.user.playtime += (t - s.joined).max(0);
            s.joined = t;
            s.user.loc = Some(s.last.into());
        });
        if let Err(e) = r {
            warn!("{e}");
        }
    }

    fn edit_session(&mut self, uuid: &str, f: impl FnOnce(&mut Session)) -> Result<(), String> {
        if let Some(s) = self.online.get_mut(uuid) {
            f(s);
            store::save_user(&s.user, 0)?;
        }
        Ok(())
    }

    /// A player did something: they are not away.
    pub fn active(&mut self, uuid: &str) {
        let now = self.seconds;
        let Some(s) = self.online.get_mut(uuid) else { return };
        s.active = now;
        if s.afk.take().is_some() {
            let name = self.shown(&self.online[uuid].user);
            self.afk_said(uuid, &format!("§7* {name} §7is no longer AFK."));
        }
    }

    pub fn afk_said(&self, uuid: &str, msg: &str) {
        if self.cfg.afk.announce && !self.hidden(uuid) {
            crate::text::broadcast(msg);
        } else if let Some(p) = self.player(uuid) {
            p.send_message(msg);
        }
    }

    fn check_idle(&mut self, p: &Player) {
        let (after, kick) = (self.cfg.afk.after, self.cfg.afk.kick_after);
        let Some(s) = self.online.get_mut(&p.uuid) else { return };
        let idle = (self.seconds - s.active) as i64;
        if after > 0 && idle >= after && s.afk.is_none() {
            s.afk = Some(String::new());
            let name = self.display(p);
            self.afk_said(&p.uuid, &format!("§7* {name} §7is now AFK."));
        }
        if kick > 0 && idle >= kick && !p.has_permission("essentials.afk.kickexempt") {
            crate::text::kick(&p, &format!("Kicked for being AFK for {}.", crate::text::duration(kick)));
        }
    }

    /// End mutes and jail time that are over, and keep prisoners in.
    fn check_sentences(&mut self, p: &Player) {
        let Some(s) = self.online.get(&p.uuid) else { return };
        if s.user.mute.as_ref().is_some_and(|m| m.over()) {
            let _ = self.edit(&p.uuid, |u| u.mute = None);
            p.send_message("§aYour mute has expired.");
        }
        let Some(j) = self.online.get(&p.uuid).and_then(|s| s.user.jail.clone()) else { return };
        if j.over() {
            self.release(p);
            return;
        }
        if let Some(jail) = self.jails.get(&j.jail.to_lowercase()) {
            let to: Location = jail.loc.into();
            if to.dimension != p.location.dimension || to.distance(&p.location) > self.cfg.moderation.jail_radius {
                p.teleport(to);
            }
        }
    }

    /// Let a prisoner go: to the spawn, or where they were.
    pub fn release(&mut self, p: &Player) {
        let back = self.edit(&p.uuid, |u| {
            u.jail = None;
            u.back.take()
        });
        let spawn = server::spawn_location();
        let to = back.ok().flatten().map(Location::from).or_else(|| self.spawns.get("default").map(|p| p.loc.into())).unwrap_or(spawn);
        p.teleport(to);
        p.send_message("§aYou have been released from jail.");
    }

    fn run(&mut self, ctx: &Ctx, command: &str, args: &[String]) -> Res {
        if let Some(lines) = self.cfg.messages.commands.get(command) {
            self.show_lines(ctx, lines);
            return Ok(());
        }
        let Some(&i) = self.names.get(command) else { return Err("Command not registered. Try /plugins reload.".into()) };
        let (run, name) = (self.table[i].run, self.table[i].name);
        let Some(p) = &ctx.who else { return run(self, ctx, args) };
        let free = |what: &str| p.has_permission(&format!("essentials.bypass.{what}"));
        let wait = self.cfg.commands.cooldown.get(name).copied().unwrap_or(0);
        if wait > 0 && !free("cooldown") {
            let left = self.online.get(&p.uuid).and_then(|s| s.cooldowns.get(name)).map_or(0, |t| t - now());
            if left > 0 {
                return Err(format!("You must wait {} before using /{name} again.", crate::text::duration(left)).into());
            }
        }
        let cost = self.cfg.commands.cost.get(name).map_or(0, |c| cents(*c));
        let pays = cost > 0 && !free("cost");
        if pays && store::balance(&p.uuid)? - cost < cents(self.cfg.economy.min_balance) {
            return Err(format!("You need {} to use /{name}.", self.money(cost)).into());
        }
        run(self, ctx, args)?;
        if pays {
            self.charge(&p.uuid, cost)?;
            p.send_message(&format!("§7Charged {} for /{name}.", self.money(cost)));
        }
        if wait > 0 {
            if let Some(s) = self.online.get_mut(&p.uuid) {
                s.cooldowns.insert(name.into(), now() + wait);
            }
        }
        Ok(())
    }

    pub fn fail(ctx: &Ctx, f: Fail, usage: &str) {
        match f {
            Fail::Say(s) => ctx.say(format!("{}{s}", c::RED)),
            Fail::Usage => ctx.say(format!("{}{usage}", c::RED)),
        }
    }

    /// Post to Discord, if the owner set a webhook.
    pub fn discord(&self, text: &str) {
        let url = &self.cfg.discord.webhook;
        if url.is_empty() {
            return;
        }
        let text: String = plain(text).chars().take(1900).collect();
        // Nobody can ping a Discord channel from the game.
        let body = serde_json::json!({ "content": text, "allowed_mentions": { "parse": [] } });
        if let Err(e) = HttpRequest::post(url).json(&body.to_string()).send() {
            warn!("Discord: {e}");
        }
    }

    fn sentence_allows(&self, p: &Player, line: &str) -> Result<(), String> {
        let typed = line.trim_start_matches('/').split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        let name = self.command_name(typed.strip_prefix("minecraft:").unwrap_or(&typed));
        let listed = |l: &[String]| l.iter().any(|x| self.command_name(x) == name);
        if let Some(m) = self.muted(&p.uuid) {
            if listed(&self.cfg.moderation.muted_commands) {
                return Err(commands::moderation::muted_text(m));
            }
        }
        if self.jailed(&p.uuid) && !listed(&self.cfg.moderation.jail_commands) {
            return Err("You can't use that command while in jail.".into());
        }
        Ok(())
    }
}

impl Plugin for Essentials {
    fn content() -> Content {
        panels::content(Content::new(), "essentials", &[], &panels::looks::CRATE)
    }

    fn enable() -> Result<Self, String> {
        let world = worlds::tables(&["homes", "places", "signs"])?;
        db::batch(store::SCHEMA)?;
        if world != worlds::World::Same {
            store::forget_spots()?;
        }
        let mut e = Essentials {
            cfg: Self::load_config()?,
            online: HashMap::new(),
            warps: store::places("warp")?,
            jails: store::places("jail")?,
            spawns: store::places("spawn")?,
            kits: BTreeMap::new(),
            panels: panels::Panels::default(),
            rank_nodes: Vec::new(),
            worth: HashMap::new(),
            signs: store::signs()?.into_iter().collect(),
            pending: Vec::new(),
            settling: Vec::new(),
            random: Vec::new(),
            later: Vec::new(),
            handed_on: (0, Vec::new()),
            names: HashMap::new(),
            table: commands::table(),
            logins: HashMap::new(),
            seconds: 0,
            beats: 0,
            announced: 0,
            tps: Tps::default(),
        };
        e.apply_config()?;
        e.register()?;
        for p in server::online_players() {
            e.open_session(&p)?;
            e.restore(&p);
        }
        if !e.cfg.discord.webhook.is_empty() && !http::allowed(&e.cfg.discord.webhook) {
            warn!("Discord is not allowed yet: add  essentials = [\"discord.com\"]  under [plugins.network] in flint.toml");
        }
        server::schedule(BEAT, BEAT);
        info!("{} commands, {} warps, {} kits", e.table.len(), e.warps.len(), e.kits.len());
        Ok(e)
    }

    fn disable(&mut self) {
        for uuid in self.online.keys().cloned().collect::<Vec<_>>() {
            self.save_time(&uuid);
        }
    }

    fn on_login(&mut self, name: String, uuid: String, _edition: Edition, address: Option<String>) -> LoginOutcome {
        let ban = store::ban("player", &uuid).and_then(|b| match (&b, &address) {
            (None, Some(ip)) => store::ban("ip", ip),
            _ => Ok(b),
        });
        match ban {
            Ok(Some(b)) => return LoginOutcome::Deny(crate::text::without_emoji(&commands::moderation::ban_text(&b))),
            Ok(None) => {}
            Err(e) => warn!("could not look up bans for {name}: {e}"),
        }
        if let Some(ip) = address {
            if self.logins.len() > 1000 {
                self.logins.clear();
            }
            self.logins.insert(uuid, ip);
        }
        LoginOutcome::Allow
    }

    fn on_join(&mut self, p: Player) -> Outcome {
        let first = match self.open_session(&p) {
            Ok(f) => f,
            Err(e) => {
                warn!("could not load {}: {e}", p.name);
                crate::text::kick(&p, "Failed to load your player data. Please reconnect or contact an admin if this persists.");
                return Outcome::Allow;
            }
        };
        self.restore(&p);
        let soon = server::current_tick() + 5;
        if first {
            if !self.cfg.newcomers.announce.is_empty() {
                crate::text::broadcast(&self.filled(&self.cfg.newcomers.announce, Some(&p)));
            }
            let kit = self.cfg.newcomers.kit.clone();
            if !kit.is_empty() {
                if let Err(Fail::Say(e)) = commands::kits::hand_out(self, &p, &kit) {
                    warn!("the newcomers' kit: {e}");
                }
            }
        }
        let place = if first { self.spawns.get("newcomers").or(self.spawns.get("default")) } else { self.spawns.get("default") };
        if let Some(place) = place.filter(|_| first || self.cfg.spawn.on_join) {
            self.later.push((soon, Later::Teleport(p.uuid.clone(), place.loc.into())));
        }
        self.later.push((soon, Later::Welcome(p.uuid.clone())));
        if self.cfg.discord.joins && !self.hidden(&p.uuid) {
            self.discord(&format!("➡️ {} joined", p.name));
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, p: Player) -> Outcome {
        self.panels.forget(p.id);
        if let Some(s) = self.online.get_mut(&p.uuid) {
            s.last = p.location;
            if s.user.vanished.is_none() {
                s.user.last_quit = now();
            }
            s.user.exempt = p.has_permission("essentials.punish.exempt");
        }
        let hidden = self.hidden(&p.uuid);
        self.save_time(&p.uuid);
        self.online.remove(&p.uuid);
        self.pending.retain(|x| x.uuid != p.uuid);
        self.drop_random(&p.uuid);
        for s in self.online.values_mut() {
            s.requests.retain(|r| r.from != p.uuid);
        }
        if self.cfg.discord.joins && !hidden {
            self.discord(&format!("⬅️ {} left", p.name));
        }
        Outcome::Allow
    }

    fn on_announce(&mut self, p: Player, kind: Announcement, message: String) -> ChatOutcome {
        self.announcement(&p, kind, &message)
    }

    fn on_chat(&mut self, p: Player, message: String) -> ChatOutcome {
        self.chat(&p, &message)
    }

    fn on_command(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Outcome {
        let ctx = Ctx { who: sender.player().cloned() };
        if command != "afk" {
            self.active(ctx.uuid());
        }
        match self.run(&ctx, &command, &args) {
            Ok(()) => Outcome::Allow,
            Err(Fail::Usage) => Outcome::Cancel,
            Err(f) => {
                Self::fail(&ctx, f, "");
                Outcome::Allow
            }
        }
    }

    fn on_complete(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Option<Vec<String>> {
        let ctx = Ctx { who: sender.player().cloned() };
        let last = args.last().map(|a| a.to_lowercase()).unwrap_or_default();
        let Some(&i) = self.names.get(&command) else { return Some(Vec::new()) };
        let kind = self.table[i].args.get(args.len().saturating_sub(1)).or(self.table[i].args.last().filter(|k| matches!(k, commands::Arg::Many(_)))).copied();
        let mut out = kind.map(|k| commands::complete(self, &ctx, k, &last)).unwrap_or_default();
        out.retain(|s| s.to_lowercase().starts_with(&last));
        out.truncate(200);
        // Flint matches letter for letter, so answer in the case that was typed.
        let typed = args.last().cloned().unwrap_or_default();
        Some(out.into_iter().map(|s| if s.starts_with(&typed) { s } else { typed.clone() + &s.chars().skip(typed.chars().count()).collect::<String>() }).collect())
    }

    fn on_player_command(&mut self, p: Player, line: String) -> Outcome {
        if let Err(e) = self.sentence_allows(&p, &line) {
            p.send_message(&format!("§c{e}"));
            return Outcome::Cancel;
        }
        self.spy(&p, &line);
        // Vanilla's teleports remember where /back goes, too.
        if matches!(line.split_whitespace().next(), Some("tp" | "teleport" | "spreadplayers")) && p.has_permission("minecraft.command.teleport") {
            if let Some(s) = self.online.get_mut(&p.uuid) {
                s.user.back = Some(p.location.into());
            }
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, p: Player, pos: BlockPos, block: String) -> Outcome {
        if !self.may_build(&p, &block, true) {
            return Outcome::Cancel;
        }
        signs::broken(self, &p, pos)
    }

    fn on_block_place(&mut self, p: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        if !self.may_build(&p, &block, false) {
            return Outcome::Cancel;
        }
        signs::forget(self, pos);
        if p.game_mode != GameMode::Creative {
            if let Some(held) = &p.held_item {
                if self.online.get(&p.uuid).is_some_and(|s| s.user.unlimited.contains(&held.id)) {
                    self.later.push((server::current_tick() + 1, Later::Refill(p.uuid.clone(), held.id.clone())));
                }
            }
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, p: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        self.active(&p.uuid);
        if self.jailed(&p.uuid) {
            return Outcome::Cancel;
        }
        if let Some(pos) = block {
            if signs::is_ours(self, pos) {
                if hand == Hand::MainHand {
                    signs::used(self, &p, pos);
                }
                return Outcome::Cancel;
            }
        }
        let Some(item) = item else { return Outcome::Allow };
        if !self.may_use(&p, &item.id) {
            return Outcome::Cancel;
        }
        if hand == Hand::MainHand && self.powertool(&p, &item.id, None) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_interact_entity(&mut self, p: Player, entity: Entity, hand: Hand) -> Outcome {
        self.active(&p.uuid);
        if self.jailed(&p.uuid) {
            return Outcome::Cancel;
        }
        let Some(item) = &p.held_item else { return Outcome::Allow };
        let who = entity.is_player().then(|| entity.name.clone()).flatten();
        if hand == Hand::MainHand && self.powertool(&p, &item.id, who.as_deref()) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_drop_item(&mut self, p: Player, _item: ItemStack) -> Outcome {
        self.active(&p.uuid);
        Outcome::Allow
    }

    fn on_pickup_item(&mut self, p: Player, _item: ItemStack, _entity: i32) -> Outcome {
        // Things that vanish into thin air would give a hidden player away.
        if self.hidden(&p.uuid) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_damage(&mut self, p: Player, _amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.damage(&p, &cause, attacker).into()
    }

    fn on_death(&mut self, p: Player, message: String) -> Outcome {
        if self.cfg.teleport.back_on_death && p.has_permission("essentials.back.death") && !self.jailed(&p.uuid) {
            let at: Loc = p.location.into();
            if self.edit(&p.uuid, |u| u.back = Some(at)).is_ok() {
                p.send_message("§7Use §e/back§7 to return to your death location.");
            }
        }
        if self.cfg.discord.deaths && !self.hidden(&p.uuid) {
            self.discord(&format!("💀 {message}"));
        }
        Outcome::Allow
    }

    fn on_respawn(&mut self, p: Player) -> Outcome {
        if let Some(to) = self.respawn_place(&p) {
            self.later.push((server::current_tick() + 1, Later::Teleport(p.uuid, to)));
        }
        Outcome::Allow
    }

    fn on_sign_change(&mut self, p: Player, pos: BlockPos, front: bool, lines: Vec<String>) -> SignOutcome {
        self.active(&p.uuid);
        signs::written(self, &p, pos, front, lines)
    }

    fn on_form_response(&mut self, p: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&p, form, &response)
            && let Err(f) = commands::kits::pressed(self, &p, press)
        {
            Essentials::fail(&Ctx::player(&p), f, "");
        }
        Outcome::Allow
    }

    fn on_explode(&mut self, _at: Location, _power: f32, source: Option<Entity>) -> ExplodeOutcome {
        self.explosion(source.as_ref())
    }

    fn on_block_change(&mut self, _pos: BlockPos, old: String, new: String, cause: BlockCause) -> Outcome {
        self.block_change(&old, &new, cause)
    }

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        self.spawning(&entity.kind)
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat();
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        commands::economy::asked(self, &from, &topic, &payload);
        Outcome::Allow
    }

    fn on_http_response(&mut self, _request: u32, response: Result<HttpResponse, String>) -> Outcome {
        match response {
            Ok(r) if !r.ok() => warn!("Discord answered {}: {}", r.status, r.text()),
            Err(e) => warn!("Discord did not answer: {e}"),
            _ => {}
        }
        Outcome::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_slow_server_is_said_to_be_slow() {
        let (mut t, start) = (Tps::default(), Instant::now());
        t.mark(start, 7000);
        assert_eq!(t.rate(), None);
        for s in 1..=60 {
            t.mark(start + Duration::from_secs(s), 7000 + s * 8);
        }
        assert_eq!(t.rate(), Some(8.0));
        // A minute later nothing of that is left.
        for s in 61..=121 {
            t.mark(start + Duration::from_secs(s), 7480 + (s - 60) * 20);
        }
        assert_eq!(t.rate(), Some(20.0));
    }
}
