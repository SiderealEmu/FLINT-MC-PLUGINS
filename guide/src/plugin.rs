//! The command, the answers players give, and what the owner's buttons set off.

use crate::folder::find;
use crate::hub;
use crate::pages::{self, Pages};
use crate::screens::{Act, At, Menu, Shown, Viewer, name};
use flint_plugin::prelude::*;
use flint_plugin::{CommandSpec, config_text, data_dir, storage, warn};
use serde::Deserialize;
use panels::{Panels, Press};
use std::collections::HashMap;

macro_rules! icons {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../assets/icons/", $name, ".png")) as &[u8])),*]
    };
}

/// A picture for each plugin with a page of ours, and one for the others.
/// `tools/gen_panel_icons.py` draws them.
const ICONS: [(&str, &[u8]); 20] = icons![
    "armsmaster" "biometitles" "compendium" "create" "daybreak" "emberdeep" "essentials" "guide" "horizons" "landmarks" "maps" "pangaea" "skills" "skywright"
    "tidewright" "uniquemobs" "waystones" "whatsit" "wildlands" "other"
];

const USE: &str = "guide.use";
const MANAGE: &str = "guide.manage";
/// The level `/plugins` asks for.
const OWNER: u8 = 4;
/// Where a player goes on in the menu once the plugins have been reloaded: when it was asked,
/// their uuid, and the plugin (nothing: the owner's page).
const GO_ON: &str = "go_on";
/// How long a reload may take for that, in ticks.
const GO_ON_FOR: u64 = 20 * 60;
/// How long after they join a player is told of the menu, in ticks.
const WELCOME_AFTER: u32 = 100;

#[derive(Deserialize)]
#[serde(default)]
struct Config {
    welcome: bool,
    item: bool,
    g_key: bool,
    spoilers: bool,
    hidden: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        Config { welcome: true, item: true, g_key: true, spoilers: true, hidden: Vec::new() }
    }
}

struct Guide {
    config: Config,
    pages: Pages,
    panels: Panels,
    /// What clicks on the page each player has open do.
    acts: HashMap<i32, Vec<(Press, Act)>>,
    /// The last tick each player used the menu's item: one click can arrive as several events.
    last_use: HashMap<i32, u64>,
    /// Players who dropped the menu's item, by the task that takes it from them.
    put_away: HashMap<u32, i32>,
    /// Players to tell of the menu, by the task that does it.
    welcomes: HashMap<u32, i32>,
    /// The task that asks the other plugins for their pages and opens the menu again.
    settled: u32,
    /// The task that notes for the next start what the G key opens.
    noted: u32,
}

fn config() -> Config {
    toml::from_str(&config_text(include_str!("../data/config.toml"))).unwrap_or_else(|e| {
        warn!("config.toml is not used: {}", e.message());
        Config::default()
    })
}

fn may_use(p: &Player, c: &CommandSpec) -> bool {
    match &c.permission {
        Some(node) => p.has_permission(node),
        None => p.op_level >= c.op_level,
    }
}

/// The owner's own pages, `pages/<plugin>.toml` in the plugin's folder.
fn owners_pages(pages: &mut Pages) {
    let dir = data_dir().join("pages");
    let _ = std::fs::create_dir_all(&dir);
    for file in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()) {
        let Some(id) = file.file_stem().and_then(|s| s.to_str()).filter(|_| file.extension().is_some_and(|e| e == "toml")) else { continue };
        match std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| pages::read(&t)) {
            Ok(page) => pages.set_owners(id, page),
            Err(e) => warn!("pages/{id}.toml is not used: {e}"),
        }
    }
}

impl Guide {
    /// Calls `f` with the menu as this player sees it.
    fn menu<R>(&self, p: &Player, f: impl FnOnce(&Menu) -> R) -> R {
        let viewer = Viewer { bedrock: p.edition == Edition::Bedrock, manages: p.has_permission(MANAGE), owner: p.op_level >= OWNER, spoilers: self.config.spoilers };
        let problems = if viewer.manages { server::plugin_problems() } else { Vec::new() };
        f(&Menu { all: &server::plugin_standings(), problems: &problems, pages: &self.pages, hidden: &self.config.hidden, viewer, g_key: self.config.g_key, may_use: &|c| may_use(p, c) })
    }

    fn show(&mut self, p: &Player, at: &At) {
        let Shown { panel, acts, row } = self.menu(p, |m| m.show(at));
        match self.panels.show_at(p, panel, row) {
            Ok(()) => {
                self.acts.insert(p.id, acts);
            }
            Err(e) => p.send_message(&format!("§cThe menu does not open: {e}")),
        }
    }

    /// Runs `/plugins` for a player who may manage the plugins: as themselves, so that Flint
    /// answers them, or as the console if it is this plugin's permission that lets them.
    fn plugins(p: &Player, line: &str) {
        let line = format!("plugins {line}");
        if p.op_level >= OWNER {
            server::run_command_as(p.id, &line);
        } else {
            server::run_command(&line);
        }
    }

    /// Reloads the plugins (this one too), to go on at a plugin's page or the owner's.
    fn reload(p: &Player, line: &str, plugin: &str) {
        let _ = storage::set(GO_ON, format!("{} {} {plugin}", server::game_time(), p.uuid));
        p.send_action_bar("§eThe plugins are starting anew...");
        Self::plugins(p, line);
    }

    fn act(&mut self, p: &Player, act: Act) {
        match act {
            Act::Go(at) => self.show(p, &at),
            Act::Run(command) => {
                // What it shows takes the menu's place, or it answers in the chat.
                self.panels.close(p);
                server::run_command_as(p.id, &command);
            }
            Act::Item => {
                self.panels.close(p);
                hub::hand_out(p);
            }
            // The permission may be gone since the button was shown.
            _ if !p.has_permission(MANAGE) => p.send_message("§cYou may not manage the plugins."),
            Act::Tell(what) => {
                self.panels.close(p); // The answer comes in the chat.
                Self::plugins(p, what);
            }
            Act::Reload => Self::reload(p, "reload", ""),
            Act::Switch(id, on) => Self::reload(p, &format!("{} {id}", if on { "on" } else { "off" }), &id),
        }
    }

    fn pressed(&mut self, p: &Player, press: Press) {
        let Some(acts) = self.acts.get(&p.id) else { return };
        if press == Press::Closed {
            self.acts.remove(&p.id);
        } else if let Some((_, act)) = acts.iter().find(|a| a.0 == press).cloned() {
            self.act(p, act);
        }
    }

    /// Opens the menu again for whoever had the plugins reloaded.
    fn go_on(&mut self) {
        let Some(saved) = storage::get(GO_ON) else { return };
        storage::delete(GO_ON);
        let mut words = saved.split(' ');
        let at = words.next().and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
        let p = words.next().and_then(server::player_by_uuid);
        let Some(p) = p.filter(|_| server::game_time().saturating_sub(at) <= GO_ON_FOR) else { return };
        match words.next() {
            Some(id) if !id.is_empty() => self.show(&p, &At::Plugin(id.to_string())),
            _ => self.show(&p, &At::Manage),
        }
    }

    /// Tells whoever is new of the menu, and gives everybody its item once.
    fn welcome(&self, id: i32) {
        let Some(p) = server::get_player(id).filter(|p| p.has_permission(USE)) else { return };
        if self.menu(&p, |m| m.seen().len()) == 0 {
            return;
        }
        let g = if p.edition == Edition::Java && self.config.g_key { " You can also press §eG§7." } else { "" };
        let known = format!("welcomed/{}", p.uuid);
        // (Without room for it, they get it another time.)
        if self.config.item && hub::never_had(&p) && hub::give(&p) {
            let _ = storage::set(&known, 1);
            p.send_message(&format!("§7The §eMenu§7 in your inventory opens skills, maps and all else the plugins here add: hold it and use it.{g} If you drop it, it is put away, and §e/menu item§7 brings it back."));
        } else if self.config.welcome && storage::get(&known).is_none() && storage::set(&known, 1).is_ok() {
            p.send_message(&format!("§7Type §e/menu§7 for skills, maps and all else the plugins here add.{g}"));
        }
    }

    fn on_menu_command(&mut self, p: &Player, args: &[String]) {
        match args {
            [] => self.show(p, &At::Menu),
            [word] if word == "item" => hub::hand_out(p),
            _ => p.send_message("§c/menu [item]"),
        }
    }
}

impl Plugin for Guide {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Guide")
    }

    fn content() -> Content {
        let content = panels::content(Content::new(), "guide", &ICONS).item(
            CustomItem::new("menu", "Menu", include_bytes!("../assets/menu.png")).max_stack(1),
        );
        if config().g_key { hub::on_the_g_key(content) } else { content }
    }

    fn enable() -> Result<Self, String> {
        permission::declare(USE, "Opening the guide to the plugins", 0)?;
        permission::declare(MANAGE, "Switching plugins on and off and reloading them in the guide", OWNER)?;
        Command::new("guide").description("See the server's plugins and what they add").usage("/guide [plugin]").alias("pl").permission(USE).register()?;
        Command::new("menu").description("Skills, maps and all else the plugins here add").usage("/menu [item]").permission(USE).register()?;
        let mut pages = Pages::new();
        owners_pages(&mut pages);
        Ok(Guide { config: config(), last_use: HashMap::new(), put_away: HashMap::new(), pages, panels: Panels::default(), acts: HashMap::new(), welcomes: HashMap::new(), settled: server::schedule(5, 0), noted: 0 })
    }

    fn on_command(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            server::reply("Players only. The console has /plugins");
            return Outcome::Allow;
        };
        if command == "menu" {
            self.on_menu_command(&p, &args);
            return Outcome::Allow;
        }
        let asked = args.join(" ");
        let at = if asked.trim().is_empty() {
            At::List(None)
        } else {
            let found = self.menu(&p, |m| {
                let seen: Vec<PluginStanding> = m.seen().into_iter().cloned().collect();
                find(&seen, |s| name(&self.pages, s), &asked).map(|s| s.info.id.clone())
            });
            match found {
                Some(id) => At::Plugin(id),
                None => {
                    p.send_message(&format!("§cThere is no plugin called {asked} here."));
                    At::List(None)
                }
            }
        };
        self.show(&p, &at);
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Option<Vec<String>> {
        let p = sender.player().filter(|_| args.len() <= 1)?;
        if command == "menu" {
            return Some(vec!["item".into()]);
        }
        Some(self.menu(&p, |m| m.seen().iter().map(|s| s.info.id.clone()).collect()))
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        if let Some(press) = self.panels.clicked(&player, menu, slot) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        if let Some(press) = self.panels.closed(&player, menu) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        if self.config.welcome || self.config.item {
            self.welcomes.insert(server::schedule(WELCOME_AFTER, 0), player.id);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.panels.forget(player.id);
        self.acts.remove(&player.id);
        self.last_use.remove(&player.id);
        Outcome::Allow
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        if task == self.settled {
            server::publish("guide:pages?", "");
            self.go_on();
            // (The other plugins' pages come a moment later.)
            self.noted = server::schedule(20, 0);
        } else if task == self.noted {
            let standings = server::plugin_standings();
            hub::note_buttons(&hub::buttons(&standings, &self.pages, &self.config.hidden, &|_| true));
        } else if let Some(p) = self.put_away.remove(&task).and_then(server::get_player) {
            hub::put_away(&p);
        } else if let Some(id) = self.welcomes.remove(&task) {
            self.welcome(id);
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, _hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if item.is_none_or(|i| i.id != hub::ITEM) || (!player.sneaking && block.is_some_and(|b| panels::answers_clicks(&server::get_block(b)))) {
            return Outcome::Allow;
        }
        let now = server::current_tick();
        if self.last_use.insert(player.id, now).is_none_or(|t| now - t >= 6) {
            if player.has_permission(USE) {
                self.show(&player, &At::Menu);
            } else {
                player.send_message("§cYou may not use the menu here.");
            }
        }
        Outcome::Cancel
    }

    fn on_drop_item(&mut self, player: Player, item: ItemStack) -> Outcome {
        if item.id != hub::ITEM {
            return Outcome::Allow;
        }
        // It goes back into the inventory first, and is taken from there.
        self.put_away.insert(server::schedule(1, 0), player.id);
        Outcome::Cancel
    }

    /// Nobody gets a second one.
    fn on_pickup_item(&mut self, player: Player, item: ItemStack, _entity: i32) -> Outcome {
        if item.id == hub::ITEM && hub::has(&player) { Outcome::Cancel } else { Outcome::Allow }
    }

    /// Whoever had it when they died has it again.
    fn on_respawn(&mut self, player: Player) -> Outcome {
        if hub::keeps(&player) {
            hub::give(&player);
        }
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if topic == "guide:page" {
            match pages::read(&payload) {
                Ok(page) => self.pages.tell(&from, page),
                Err(e) => warn!("the page {from} sent is not used: {e}"),
            }
            return Outcome::Allow;
        }
        Outcome::Unhandled
    }
}

flint_plugin::export!(Guide);
