//! The main menu: a button for each thing the plugins can show. And the ways to it besides the
//! command: an item, and on Java the G key and the Escape menu.

use crate::folder::runs;
use crate::pages::{Open, Pages};
use crate::screens::{Act, At, Draft, Menu, Shown, icon, picture};
use flint_plugin::prelude::*;
use flint_plugin::{CommandSpec, data_dir, storage, warn};
use panels::{Body, Card, Press, Tone};
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const ITEM: &str = "guide:menu";
/// The last slot of the hotbar, where the item goes if it is free.
const SLOT: u8 = 8;

/// The buttons whose commands are there and allowed, by name, each with its plugin's id.
pub fn buttons(
    all: &[PluginStanding],
    pages: &Pages,
    hidden: &[String],
    may_use: &dyn Fn(&CommandSpec) -> bool,
) -> Vec<(String, Open)> {
    let mut out = Vec::new();
    for p in all
        .iter()
        .filter(|p| runs(p) && !hidden.contains(&p.info.id))
    {
        for o in pages.get(&p.info.id).iter().flat_map(|page| &page.open) {
            let word = o.command.split(' ').next().unwrap_or("");
            if p.commands
                .iter()
                .any(|c| (c.name == word || c.aliases.iter().any(|a| a == word)) && may_use(c))
            {
                out.push((p.info.id.clone(), o.clone()));
            }
        }
    }
    out.sort_by_key(|(id, o)| (o.name.to_lowercase(), id.clone()));
    out
}

impl Menu<'_> {
    pub fn main(&self) -> Shown {
        let list: Vec<_> = buttons(self.all, self.pages, self.hidden, self.may_use)
            .into_iter()
            .map(|(id, o)| {
                let card = Card::new(&o.icon.unwrap_or_else(|| picture(&id)), &o.name);
                (
                    if o.about.is_empty() {
                        card
                    } else {
                        card.about(&format!("§7{}", o.about))
                    },
                    Act::Run(o.command),
                )
            })
            .collect();
        let (cards, acts): (Vec<Card>, Vec<Act>) = list.into_iter().unzip();
        let mut d = Draft::new("MENU", Body::Wide(cards));
        d.acts = acts
            .into_iter()
            .enumerate()
            .map(|(n, a)| (Press::Card(n), a))
            .collect();
        d.button(
            Card::new(&icon("book"), "All plugins").about("§7What each of them adds"),
            Act::Go(At::List(None)),
        );
        if !self.taught().is_empty() {
            d.button(
                Card::new(&icon("eye"), "Tutorials")
                    .about("§7Moving pictures of how things work")
                    .tone(Tone::Gold),
                Act::Go(At::AllTutorials),
            );
        }
        d.button(
            Card::new(&icon("info"), "Shortcuts").about("§7Quicker ways to this menu"),
            Act::Go(At::Ways),
        );
        d.done()
    }

    pub fn ways(&self) -> Shown {
        let mut d = Draft::text("SHORTCUTS");
        d.say("§6The Menu item§r\nHold it and use it. If you drop it, it is put away.");
        if !self.viewer.bedrock && self.g_key {
            d.say("§6The G key§r\nIt opens a list of the same things. So does a button in the Escape menu. You can choose another key in the game's controls: Quick Actions.");
        }
        match self.emote {
            Some(true) => d.say("§6An emote§r\nAny emote opens it. If you would rather emote without the menu, switch that off below."),
            Some(false) => d.say("§6An emote§r\nAny emote can open it. You have switched that off."),
            None => {}
        }
        d.say("§6Commands§r\n/menu opens this menu, and /menu item gives you the item.");
        d.back(At::Menu);
        d.button(
            Card::new(&icon("plus"), "Get the item").tone(Tone::Gold),
            Act::Item,
        );
        match self.emote {
            Some(true) => d.button(Card::new(&icon("minus"), "Emote off"), Act::Emote(false)),
            Some(false) => d.button(Card::new(&icon("plus"), "Emote on"), Act::Emote(true)),
            None => {}
        }
        d.done()
    }
}

/// Whether a player has the item and wants to keep it: 1, or 0 once they put it away.
fn note(p: &Player) -> String {
    format!("item/{}", p.uuid)
}

pub fn never_had(p: &Player) -> bool {
    storage::get(&note(p)).is_none()
}

pub fn keeps(p: &Player) -> bool {
    storage::get(&note(p)).as_deref() == Some("1")
}

pub fn has(p: &Player) -> bool {
    server::inventory(p.id)
        .iter()
        .flatten()
        .any(|i| i.id == ITEM)
}

/// Gives a player the item, unless they have it. False: there is no room for it.
pub fn give(p: &Player) -> bool {
    let item = ItemStack::new(ITEM, 1).lore("§7Hold it and use it to open the menu");
    let slots = server::inventory(p.id);
    let there = has(p)
        || match slots.get(usize::from(SLOT)) {
            Some(None) => server::set_slot(p.id, SLOT, Some(&item)).is_ok(),
            _ => slots.iter().take(36).any(Option::is_none) && p.give_stack(&item).is_ok(),
        };
    if there && !keeps(p) {
        let _ = storage::set(&note(p), 1);
    }
    there
}

/// The same for whoever asks for it, with an answer.
pub fn hand_out(p: &Player) {
    p.send_message(match (has(p), give(p)) {
        (true, _) => "§7You have the Menu item already.",
        (_, true) => "§7Here is the §eMenu§7 item. Hold it and use it.",
        _ => "§cYour inventory is full.",
    });
}

/// Takes the item from whoever dropped it.
pub fn put_away(p: &Player) {
    for (n, slot) in server::inventory(p.id).iter().enumerate() {
        if slot.as_ref().is_some_and(|i| i.id == ITEM) {
            let _ = server::set_slot(p.id, n as u8, None);
        }
    }
    let _ = storage::set(&note(p), 0);
    p.send_message("§7The Menu item is put away. §e/menu item§7 brings it back.");
}

fn emote_note(p: &Player) -> String {
    format!("emote/{}", p.uuid)
}

/// Whether an emote opens the menu for this player: it does until they switch that off.
pub fn emote_opens(p: &Player) -> bool {
    storage::get(&emote_note(p)).as_deref() != Some("0")
}

/// Whether they have not opened it so before.
pub fn first_emote(p: &Player) -> bool {
    storage::get(&emote_note(p)).is_none()
}

pub fn set_emote(p: &Player, on: bool) {
    let _ = storage::set(&emote_note(p), u8::from(on));
}

/// What the G key opens has to be known before any plugin runs, so it is what was there the
/// last time; at the very first start, all that the official plugins have.
#[derive(Default, Serialize, Deserialize)]
struct Noted {
    open: Vec<Open>,
}

fn noted_file() -> std::path::PathBuf {
    data_dir().join("g_key.toml")
}

pub fn note_buttons(buttons: &[(String, Open)]) {
    let noted = Noted {
        open: buttons.iter().map(|b| b.1.clone()).collect(),
    };
    let text = toml::to_string(&noted)
        .map(|t| {
            format!(
                "# Written by the Guide itself: what the G key lists from the next start on.\n{t}"
            )
        })
        .unwrap_or_default();
    if std::fs::read_to_string(noted_file()).is_ok_and(|was| was == text) {
        return;
    }
    if let Err(e) = std::fs::write(noted_file(), text) {
        warn!("g_key.toml is not written: {e}");
    }
}

/// The list as Java's game draws it by itself: a dialog, which the tag `quick_actions` puts on
/// the G key and `pause_screen_additions` into the Escape menu.
fn dialog(open: &[Open]) -> serde_json::Value {
    let button = |name: &str, about: &str, command: &str| json!({"label": name, "tooltip": about, "width": 150, "action": {"type": "minecraft:run_command", "command": format!("/{command}")}});
    let mut actions: Vec<_> = open
        .iter()
        .map(|o| button(&o.name, &o.about, &o.command))
        .collect();
    actions.push(button("All plugins", "What each of them adds", "guide"));
    json!({
        "type": "minecraft:multi_action", "title": "Menu", "external_title": "Server Menu", "columns": 2, "pause": false, "after_action": "close",
        "actions": actions, "exit_action": {"label": {"translate": "gui.done"}, "width": 200},
    })
}

pub fn on_the_g_key(content: Content) -> Content {
    let noted = std::fs::read_to_string(noted_file())
        .ok()
        .and_then(|t| toml::from_str::<Noted>(&t).ok())
        .map(|n| n.open);
    let open = noted.unwrap_or_else(|| Pages::new().all_open());
    let tag = json!({"values": ["guide:menu"]}).to_string();
    content
        .world_file("guide/dialog/menu.json", dialog(&open).to_string())
        .world_file("minecraft/tags/dialog/quick_actions.json", tag.clone())
        .world_file("minecraft/tags/dialog/pause_screen_additions.json", tag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::plugin;
    use crate::screens::Viewer;
    use flint_plugin::PluginState;

    fn command(name: &str, op_level: u8) -> CommandSpec {
        CommandSpec {
            name: name.into(),
            description: String::new(),
            usage: String::new(),
            aliases: vec!["lookup".into()],
            op_level,
            permission: None,
        }
    }

    #[test]
    fn the_menu_has_what_runs_and_is_allowed() {
        let mut all: Vec<_> = ["skills", "maps", "whatsit", "compendium"]
            .iter()
            .map(|id| plugin(id, PluginState::Running, &[], &[]))
            .collect();
        all[0].commands = vec![command("skills", 0)];
        all[1].commands = vec![command("minimap", 0), command("map", 2)];
        all[2].commands = vec![command("whatsit", 0)];
        all[3].commands = vec![command("compendium", 0)];
        all[3].state = PluginState::Off;
        let pages = Pages::new();
        let viewer = Viewer {
            bedrock: true,
            manages: false,
            owner: false,
            spoilers: true,
        };
        let tutorials = crate::tutorials::Tutorials::new();
        let menu = |hidden: &[String]| {
            Menu {
                all: &all,
                problems: &[],
                pages: &pages,
                tutorials: &tutorials,
                hidden,
                viewer,
                g_key: true,
                emote: None,
                may_use: &|c| c.op_level == 0,
            }
            .show(&At::Menu)
        };
        let shown = menu(&[]);
        let Body::Wide(cards) = &shown.panel.body else {
            panic!("not cards")
        };
        assert_eq!(
            cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["Minimap", "Skills", "Whatsit"]
        );
        assert_eq!(
            shown.acts[0],
            (Press::Card(0), Act::Run("minimap settings".into()))
        );
        assert_eq!(menu(&["skills".into()]).acts.len(), shown.acts.len() - 1);
    }

    #[test]
    fn the_emote_is_told_where_it_works() {
        let pages = Pages::new();
        let viewer = Viewer {
            bedrock: true,
            manages: false,
            owner: false,
            spoilers: true,
        };
        let tutorials = crate::tutorials::Tutorials::new();
        let ways = |emote| {
            Menu {
                all: &[],
                problems: &[],
                pages: &pages,
                tutorials: &tutorials,
                hidden: &[],
                viewer,
                g_key: true,
                emote,
                may_use: &|_| true,
            }
            .show(&At::Ways)
        };
        let switch = |emote| {
            ways(emote).acts.into_iter().find_map(|(_, a)| {
                if let Act::Emote(on) = a {
                    Some(on)
                } else {
                    None
                }
            })
        };
        assert_eq!(
            [switch(None), switch(Some(true)), switch(Some(false))],
            [None, Some(false), Some(true)]
        );
    }

    #[test]
    fn all_of_ours_fit() {
        let open = Pages::new().all_open();
        assert!(panels::whole(&panels::Panel::new(
            "§6MENU",
            Body::Wide(open.iter().map(|o| Card::new("a:b", &o.name)).collect())
        )));
        assert!((10..=panels::CARDS).contains(&open.len()), "{}", open.len());
        assert_eq!(
            dialog(&open)["actions"].as_array().unwrap().len(),
            open.len() + 1
        );
        let mut names: Vec<_> = open.iter().map(|o| &o.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), open.len(), "no two have one name");
        let text = toml::to_string(&Noted { open: open.clone() }).unwrap();
        assert_eq!(toml::from_str::<Noted>(&text).unwrap().open, open);
    }
}
