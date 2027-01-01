//! Events, the command and its menu.

use crate::config::{self, Choice, Numbers};
use crate::gear::{self, Thing};
use crate::sheet;
use corner::{Corner, Place};
use flint_plugin::prelude::*;
use flint_plugin::{config_text, storage, warn};
use panels::{Body, Card, Panel, Panels, Press, Tone};
use std::collections::HashMap;

const LOOK_TEST: &str = include_str!("../testbench/bulwark.toml");
/// Ticks between two looks at whose things changed.
const EVERY: u32 = 2;
/// So many looks later everybody is looked at again: for the icons of effects, which move us where there is no minimap, and for
/// those whose resource pack was still on its way.
const ALL: u32 = 10;
const NUMBERS: &str = "numbers";

/// What is known of a player who is here.
struct Known {
    choice: Choice,
    /// Their things are others than before, or may be.
    news: bool,
    /// Where their minimap is.
    map: Option<Place>,
    /// Where we stand without one.
    home: Place,
    /// What is on their screen, and how it was laid out.
    shown: Option<(Vec<Thing>, Option<Place>, Place, Numbers)>,
    /// How many items that is.
    items: usize,
}

pub struct Bulwark {
    /// For those who have not chosen.
    usual: Choice,
    players: HashMap<i32, Known>,
    /// Where minimaps are, of players we have not met yet.
    maps: HashMap<i32, Place>,
    panels: Panels,
    looks: u32,
}

fn key(p: &Player) -> String {
    format!("choice/{}", p.uuid)
}

/// The corner without a minimap, clear of the icons of effects.
fn home(p: &Player) -> Place {
    let effects = server::effects(p.id);
    let (x, y) = corner::away(Corner::Right, p.edition == Edition::Bedrock, effects.iter().map(|e| e.id.as_str()));
    Place { corner: Corner::Right, x, y: y.into(), width: 0, height: 0 }
}

fn name(i: usize) -> String {
    format!("item{i}")
}

impl Known {
    fn hide(&mut self, p: &Player) {
        if self.shown.take().is_some() {
            (0..self.items).for_each(|i| _ = server::hide_picture(p.id, &name(i)));
            _ = server::hide_picture(p.id, NUMBERS);
            self.items = 0;
        }
    }

    fn look(&mut self, p: &Player) {
        let sees = self.choice.on && p.health > 0.0 && p.game_mode != GameMode::Spectator && server::can_show_pictures(p.id);
        let things = if sees { gear::of(&server::inventory(p.id), p.held_item.as_ref(), self.choice.hands, &mut server::item_durability) } else { Vec::new() };
        if things.is_empty() {
            return self.hide(p);
        }
        // (With a minimap it does not matter where home is.)
        let home = if self.map.is_some() { Place { corner: Corner::Right, x: 0, y: 0, width: 0, height: 0 } } else { self.home };
        let now = Some((things, self.map, home, self.choice.numbers));
        if self.shown == now {
            return;
        }
        let Some((things, ..)) = &now else { return };
        let s = sheet::sheet(things, self.map, home, self.choice.numbers);
        for (i, (thing, (x, y))) in things.iter().zip(&s.items).enumerate() {
            if let Err(e) = server::show_item(p.id, &name(i), &thing.item, s.corner, *x, *y) {
                warn!("{} cannot be shown to {}: {e}", thing.item.id, p.name);
            }
        }
        (things.len()..self.items).for_each(|i| _ = server::hide_picture(p.id, &name(i)));
        let numbers = s.numbers.map_or_else(|| server::hide_picture(p.id, NUMBERS), |n| server::show_picture(p.id, NUMBERS, &n));
        if let Err(e) = numbers {
            warn!("the numbers cannot be shown to {}: {e}", p.name);
        }
        self.items = things.len();
        self.shown = now;
    }
}

impl Bulwark {
    fn known(&mut self, p: &Player) -> &mut Known {
        let (usual, maps) = (self.usual, &mut self.maps);
        self.players.entry(p.id).or_insert_with(|| {
            let choice = storage::get(&key(p)).and_then(|t| Choice::read(&t)).unwrap_or(usual);
            Known { choice, news: true, map: maps.remove(&p.id), home: home(p), shown: None, items: 0 }
        })
    }

    fn news(&mut self, p: &Player) {
        self.known(p).news = true;
    }

    fn choose(&mut self, p: &Player, f: impl FnOnce(&mut Choice)) -> Choice {
        let k = self.known(p);
        f(&mut k.choice);
        k.news = true;
        let c = k.choice;
        if let Err(e) = storage::set(&key(p), &c.saved()) {
            warn!("cannot save what {} chose: {e}", p.name);
        }
        c
    }

    // ---------- the screen ----------

    fn show(&mut self, p: &Player) {
        let c = self.known(p).choice;
        let switch = |icon: &str, name: &str, on: bool, about: &str| {
            Card::new(&format!("flint_panels:{icon}"), name).tone(if on { Tone::Green } else { Tone::Dark }).value(&format!("{} §7- {about}", if on { "§aOn" } else { "§8Off" }))
        };
        let numbers = match c.numbers {
            Numbers::Left => "Uses left",
            Numbers::Percent => "Percent",
            Numbers::Bar => "Bar only",
        };
        let rows = vec![
            switch("eye", "Armor Display", c.on, "Under the minimap"),
            switch("star", "Tools and Weapons", c.hands, "Hands and arrows"),
            Card::new("flint_panels:list", "Durability").tone(Tone::Gold).value(&format!("§f{numbers} §7- Press to change")),
        ];
        let mut panel = Panel::new("§6Armor Display", Body::Rows(rows));
        panel.note = "§7Click an option to change it".into();
        if let Err(e) = self.panels.show(p, panel) {
            warn!("cannot show {} the screen: {e}", p.name);
        }
    }
}

impl Plugin for Bulwark {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Bulwark")
    }

    fn content() -> Content {
        panels::content(Content::new().pictures(), "bulwark", &[], &panels::looks::STEEL)
    }

    fn enable() -> Result<Self, String> {
        let usual = config::parse(&config_text(config::DEFAULT)).unwrap_or_else(|e| {
            warn!("config.toml: {e}. Using default settings.");
            Choice::default()
        });
        Command::new("armorhud").description("Toggle or customize the armor display").usage("/armorhud [on | off | menu]").register()?;
        server::schedule(EVERY, EVERY);
        let _ = server::publish("testbench:test", LOOK_TEST);
        Ok(Bulwark { usual, players: HashMap::new(), maps: HashMap::new(), panels: Panels::default(), looks: 0 })
    }

    fn on_timer(&mut self, _task: u32) {
        if self.looks == 0 {
            // Now that every plugin is there.
            let _ = server::publish(corner::ASK, "");
        }
        self.looks = self.looks.wrapping_add(1).max(1);
        let all = self.looks % ALL == 1;
        if all {
            for p in server::online_players() {
                let k = self.known(&p);
                if k.choice.on && k.map.is_none() {
                    k.home = home(&p);
                }
                k.news = true;
            }
        }
        for (id, k) in self.players.iter_mut().filter(|(_, k)| k.news) {
            k.news = false;
            if let Some(p) = server::get_player(*id) {
                k.look(&p);
            }
        }
    }

    fn on_inventory_change(&mut self, p: Player, _changes: Vec<InventoryChange>) {
        self.news(&p);
    }

    fn on_hold_slot(&mut self, p: Player, _slot: u32, _was: u32) {
        self.news(&p);
    }

    fn on_quit(&mut self, p: Player) {
        self.players.remove(&p.id);
        self.maps.remove(&p.id);
        self.panels.forget(p.id);
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) {
        if topic == corner::PLACE
            && from == "maps"
            && let Some((id, place)) = corner::read(&payload)
        {
            match (self.players.get_mut(&id), place) {
                (Some(k), _) => (k.map, k.news) = (place, true),
                (None, Some(place)) => _ = self.maps.insert(id, place),
                (None, None) => _ = self.maps.remove(&id),
            }
        }
        if topic == "testbench:tests?" {
            let _ = server::publish("testbench:test", LOOK_TEST);
        }
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            server::reply("Only players can use this command.");
            return Outcome::Allow;
        };
        match args.first().map(String::as_str) {
            None | Some("menu") => self.show(&p),
            Some(word @ ("on" | "off")) => {
                let on = self.choose(&p, |c| c.on = word == "on").on;
                server::reply(if on && !server::can_show_pictures(p.id) {
                    "Armor display enabled, but it needs the server's resource pack."
                } else if on {
                    "Armor display enabled."
                } else {
                    "Armor display disabled."
                });
            }
            Some(_) => server::refuse("Usage: /armorhud [on | off | menu]"),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let typed = args.last().map_or("", String::as_str);
        (args.len() <= 1).then(|| ["on", "off", "menu"].into_iter().filter(|o| o.starts_with(typed)).map(String::from).collect())
    }

    fn on_form_response(&mut self, p: Player, form: u32, response: FormResponse) {
        if let Some(Press::Card(n)) = self.panels.answered(&p, form, &response) {
            self.choose(&p, |c| match n {
                0 => c.on = !c.on,
                1 => c.hands = !c.hands,
                _ => c.numbers = c.numbers.next(),
            });
            self.show(&p);
        }
    }
}
