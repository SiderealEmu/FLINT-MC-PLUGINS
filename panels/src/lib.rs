//! Screens of their own for plugins, the same on Java and Bedrock: a drawn panel with a title,
//! up to twenty cards (or a list of rows), four buttons below and five tabs at the side. A
//! plugin says what is on it ([`Panel`]); how it is drawn is each edition's own affair.
//!
//! - [`java`]: a chest screen whose title is a line of letters of a font of ours, and those
//!   letters are the panel. The slots hold the pictures, and show more words under the mouse.
//! - [`bedrock`]: a form, which `ui/server_form.json` in the pack draws as a panel.
//!
//! Both need the server's resource pack ([`content`] adds what they need to it). [`drawn`] says
//! whether a player can see panels. Every plugin that uses panels brings the same files, and
//! the server keeps the first copy (Flint warns about the others for now).
//! `tools/gen_panels.py` and `tools/gen_panel_screen.py` make them.

mod bedrock;
mod java;

use flint_plugin::prelude::*;
use std::collections::HashMap;

/// How many cards a panel has room for: five lines of four.
pub const CARDS: usize = 20;
pub const FOOT: usize = 4;
pub const TABS: usize = 5;

/// What a card or a button looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Grey,
    Red,
    Green,
    Blue,
    Gold,
    /// Darker than the others, for what is off or locked.
    Dark,
}

/// A picture with words that can be clicked: a card, a row, a button or a tab.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    /// The name of one of the icons given to [`content`], with the plugin's id: `skills:mining`.
    pub icon: String,
    pub tone: Tone,
    pub name: String,
    /// A few letters that say the most: a level, `On`. On a row, a line below the name.
    pub value: String,
    /// How full its bar is, 0 to 1 (cards only).
    pub bar: Option<f32>,
    /// More about it. Java shows this under the mouse; a Bedrock row shows the first line.
    pub about: Vec<String>,
}

impl Card {
    pub fn new(icon: &str, name: &str) -> Card {
        Card { icon: icon.into(), name: name.into(), ..Card::default() }
    }
    pub fn tone(mut self, tone: Tone) -> Card {
        self.tone = tone;
        self
    }
    pub fn value(mut self, value: &str) -> Card {
        self.value = value.into();
        self
    }
    pub fn bar(mut self, full: f32) -> Card {
        self.bar = Some(full.clamp(0.0, 1.0));
        self
    }
    pub fn about(mut self, line: &str) -> Card {
        self.about.push(line.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// Up to [`CARDS`], line by line; a `None` leaves its place empty.
    Cards(Vec<Option<Card>>),
    /// A list, at most [`CARDS`] long. Java shows five at a time and turns the page with the
    /// third and fourth button below, so a longer list has only the first two for itself.
    Rows(Vec<Card>),
}

/// What is on the screen. Texts may have `§` codes.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub title: String,
    /// At the right end of the title's line.
    pub right: String,
    /// The words over each of the four columns of cards.
    pub heads: [String; 4],
    /// A line over the rows of a list.
    pub note: String,
    pub body: Body,
    pub foot: Vec<Option<Card>>,
    pub tabs: Vec<Card>,
}

impl Panel {
    pub fn new(title: &str, body: Body) -> Panel {
        Panel { title: title.into(), right: String::new(), heads: Default::default(), note: String::new(), body, foot: Vec::new(), tabs: Vec::new() }
    }

    fn cell(&self, n: usize) -> Option<&Card> {
        match &self.body {
            Body::Cards(c) => c.get(n)?.as_ref(),
            Body::Rows(r) => r.get(n),
        }
    }
}

/// What a player clicked. A Bedrock form is gone from the screen then, so show the next page,
/// or the same one again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// A card or a row, counted from 0.
    Card(usize),
    Foot(usize),
    Tab(usize),
    /// The cross, Escape, or another screen in its place.
    Closed,
}

struct Open {
    number: u32,
    panel: Panel,
    /// The page of a long list (Java).
    page: usize,
}

/// The panels on players' screens. Hand it what `on_menu_click`, `on_menu_close` and
/// `on_form_response` say, and `forget` who leaves.
#[derive(Default)]
pub struct Panels {
    open: HashMap<i32, Open>,
}

/// The files panels need in the packs, and a plugin's icons: PNG, 16 by 16, with their names
/// (small letters, digits and `_`). `plugin` is the plugin's id; both together have at most 23
/// letters.
pub fn content(content: Content, plugin: &str, icons: &[(&str, &[u8])]) -> Content {
    let content = bedrock::files(java::files(content));
    icons.iter().fold(content, |c, (name, png)| bedrock::icon(java::icon(c, plugin, name, png), plugin, name, png))
}

/// Whether the player's game can draw panels. Nobody knows of a Bedrock player whether they took
/// the pack, so a plugin should let players say that they want something plainer.
pub fn drawn(p: &Player) -> bool {
    p.edition == Edition::Bedrock || server::can_show_pictures(p.id)
}

/// Whether all of the panel's words fit on Java's screen. (A list's second lines are cut if not,
/// and are whole under the mouse.) For tests.
pub fn whole(panel: &Panel) -> bool {
    java::whole(panel)
}

impl Panels {
    /// Puts a panel on a player's screen, in place of what is there.
    pub fn show(&mut self, p: &Player, panel: Panel) -> Result<(), String> {
        self.show_page(p, panel, 0)
    }

    fn show_page(&mut self, p: &Player, panel: Panel, page: usize) -> Result<(), String> {
        // What closes now was ours, and is not the player's doing.
        self.open.remove(&p.id);
        let number = if p.edition == Edition::Bedrock { p.show_form(&bedrock::form(&panel))? } else { p.show_menu(&java::menu(&panel, page))? };
        self.open.insert(p.id, Open { number, panel, page });
        Ok(())
    }

    /// For `on_menu_click`. None: not a panel, or nothing to do.
    pub fn clicked(&mut self, p: &Player, menu: u32, slot: u32) -> Option<Press> {
        let o = self.open.get(&p.id).filter(|o| o.number == menu && p.edition == Edition::Java)?;
        match java::press(&o.panel, o.page, slot)? {
            java::Click::Press(Press::Closed) => {
                self.open.remove(&p.id);
                p.close_menu();
                Some(Press::Closed)
            }
            java::Click::Press(press) => Some(press),
            java::Click::Page(page) => {
                let panel = o.panel.clone();
                let _ = self.show_page(p, panel, page);
                None
            }
        }
    }

    /// For `on_menu_close`.
    pub fn closed(&mut self, p: &Player, menu: u32) -> Option<Press> {
        self.open.get(&p.id).filter(|o| o.number == menu && p.edition == Edition::Java)?;
        self.open.remove(&p.id);
        Some(Press::Closed)
    }

    /// For `on_form_response`.
    pub fn answered(&mut self, p: &Player, form: u32, response: &FormResponse) -> Option<Press> {
        self.open.get(&p.id).filter(|o| o.number == form && p.edition == Edition::Bedrock)?;
        let o = self.open.remove(&p.id)?;
        Some(match response {
            FormResponse::Button(n) => bedrock::press(&o.panel, *n as usize).unwrap_or(Press::Closed),
            _ => Press::Closed,
        })
    }

    pub fn forget(&mut self, player: i32) {
        self.open.remove(&player);
    }
}

/// The text without its `§` codes.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}
