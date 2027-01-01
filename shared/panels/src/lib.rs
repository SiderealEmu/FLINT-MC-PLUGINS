//! Screens of their own for plugins, the same on Java and Bedrock: a title, up to twenty cards (or a
//! list, or words to read), four buttons below and five tabs at the side. A plugin says what is on
//! it ([`Panel`]) and what it all looks like ([`looks`]): a captain's log, a star chart, a steel plate. A
//! book ([`Book`]), a blackboard ([`Body::Scene`]) and a dial ([`Body::Dial`]) have their own places
//! for things.
//!
//! - [`layout`] has the places (written by `tools/panel_layout.py`), [`sheet`] puts a panel into them.
//! - [`java`] draws that with letters of our own fonts, in a dialog of the game's.
//! - [`bedrock`] tells it to `ui/server_form.json` in the pack, which draws it.
//! - [`fill`] makes screens of forms with fields, for Java.
//! - [`dress`] gives the game's own chest screens and forms with fields our colours.
//!
//! All need the server's resource pack ([`content`] adds what they need to it). [`drawn`] says
//! whether a player can see panels. Every plugin that uses panels brings the same files, and
//! the server keeps the first copy; a look is brought by those that use it.

mod bedrock;
mod dress;
mod fill;
mod java;
mod layout;
mod look;
pub mod looks;
mod scene;
mod sheet;

pub use look::Look;
pub use scene::Scene;

use flint_plugin::FormField;
use flint_plugin::prelude::*;
use sheet::{Hit, Sheet};
use std::cell::{Cell, RefCell};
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

/// The tones, as Bedrock's files are called.
const TONES: [(Tone, &str); 6] = [(Tone::Grey, "grey"), (Tone::Red, "red"), (Tone::Green, "green"), (Tone::Blue, "blue"), (Tone::Gold, "gold"), (Tone::Dark, "dark")];

/// A picture with words that can be clicked: a card, a row, a button or a tab.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    /// The name of one of the icons given to [`content`], with the plugin's id: `skills:mining`.
    pub icon: String,
    /// An item that Java shows in the icon's place, by its id.
    pub item: Option<String>,
    /// A picture that Bedrock shows in the icon's place, on cards: its path under `textures/` in
    /// the packs, the game's own too (`items/apple`), at most 64 small letters. With a `|` behind
    /// it, it is a strip of several, and the first is shown.
    pub picture: String,
    pub tone: Tone,
    pub name: String,
    /// A few letters that say the most: a level, `On`. On a row, a line below the name.
    pub value: String,
    /// How full its bar is, 0 to 1 (cards only).
    pub bar: Option<f32>,
    /// More about it. Java shows this under the mouse; a Bedrock row shows the first line.
    pub about: Vec<String>,
    /// On a [`Body::Dial`]: where it lies from the middle, to the east and to the south. The edge
    /// is 1 away.
    pub lies: Option<(f32, f32)>,
    /// On a [`Body::Dial`]: it has a small wheel beside it, which is [`Press::More`].
    pub more: bool,
}

impl Card {
    pub fn new(icon: &str, name: &str) -> Card {
        Card { icon: icon.into(), name: name.into(), ..Card::default() }
    }
    pub fn item(mut self, id: &str) -> Card {
        self.item = Some(id.into());
        self
    }
    pub fn picture(mut self, path: &str) -> Card {
        self.picture = path.into();
        self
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
    pub fn lies(mut self, east: f32, south: f32) -> Card {
        self.lies = Some((east, south));
        self
    }
    pub fn more(mut self) -> Card {
        self.more = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// Up to [`CARDS`], line by line; a `None` leaves its place empty.
    Cards(Vec<Option<Card>>),
    /// Buttons with their names on them, in two columns. Longer ones have pages, as rows do.
    Wide(Vec<Card>),
    /// A list. Java shows it in two columns, ten at a time, with all of a row's words under the mouse,
    /// and Bedrock one under the other. The third and fourth button below turn the page of a longer
    /// one: such a list has only the first two for itself.
    Rows(Vec<Card>),
    /// Words to read, up to 4096 letters. On Java a long one has pages, turned by buttons below, so
    /// leave it one or two of them.
    Text(String),
    /// A blackboard: a looping animation (the name of a [`Scene`] given to [`scenes`]) with words
    /// below it, up to three lines of about 38 letters ([`whole`] says whether they fit), and beside
    /// it the lessons there are. The golden one is shown. `step`: which of how many this is.
    Scene { name: String, words: String, lessons: Vec<Card>, step: (usize, usize) },
    /// Stones with places to go, five at a time, and a dial that shows where each lies
    /// ([`Card::lies`]). It has room for three tabs and two buttons below.
    Dial(Vec<Card>),
    /// An open book of items (its look is [`looks::BOOK`]).
    Book(Box<Book>),
}

/// The left page has what one can pick, and the right one what was picked. Three tabs, no buttons
/// below.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Book {
    /// Up to 48 items; without `item`, up to 12 lines of a table of contents on both pages.
    pub list: Vec<Card>,
    /// Which page of the list this is, and how many there are.
    pub page: (usize, usize),
    /// What was searched for.
    pub search: String,
    pub item: Option<Opened>,
}

/// An item and one way to make it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opened {
    /// The item, with its category as the value.
    pub card: Card,
    /// How many of it can be taken (up to two buttons).
    pub give: Vec<u8>,
    /// How it is made, or else what it is used for.
    pub made: bool,
    pub takes: [Option<Card>; 9],
    pub place: Option<Card>,
    /// Up to four. The first is the largest.
    pub makes: Vec<Card>,
    pub note: String,
    /// Which way this is, and how many there are.
    pub nth: (usize, usize),
}

/// What was clicked in a [`Book`]. (What was picked on the left is a [`Press::Card`].)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Search,
    /// The page of the list before this one, and the one after.
    Before,
    After,
    Give(usize),
    Made,
    Used,
    Takes(usize),
    Place,
    Makes(usize),
    /// Another way to make it.
    Earlier,
    Later,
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
    /// Another look than the plugin's own.
    pub look: Option<&'static Look>,
}

impl Panel {
    pub fn new(title: &str, body: Body) -> Panel {
        Panel { title: title.into(), right: String::new(), heads: Default::default(), note: String::new(), body, foot: Vec::new(), tabs: Vec::new(), look: None }
    }
}

macro_rules! icons {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../assets/icons/", $name, ".png")) as &[u8])),*]
    };
}

/// What a player clicked. A Bedrock form is gone from the screen then, so show the next page,
/// or the same one again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Press {
    /// A card or a row, counted from 0.
    Card(usize),
    Foot(usize),
    Tab(usize),
    /// The wheel beside a stone.
    More(usize),
    In(Part),
    /// The cross, Escape, or another screen in its place.
    Closed,
}

struct Open {
    number: u32,
    panel: Panel,
    /// What each button of the form does.
    hits: Vec<Option<Hit>>,
}

/// The panels on players' screens. Hand it what `on_form_response` says, and `forget` who leaves.
#[derive(Default)]
pub struct Panels {
    open: HashMap<i32, Open>,
}

thread_local! {
    static LOOK: Cell<&'static Look> = const { Cell::new(&looks::PLAIN) };
    static PLUGIN: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Says what this plugin's screens look like. [`content`] does it too, so this is only for a plugin
/// with several looks.
pub fn wear(look: &'static Look) {
    LOOK.set(look);
}

fn worn() -> &'static Look {
    LOOK.get()
}

/// Icons every plugin has, by the name `flint_panels:<name>`.
const ICONS: [(&str, &[u8]); 22] = icons![
    "close" "left" "right" "star" "list" "people" "book" "lock" "gear" "find" "info" "eye" "hide" "compass" "sort" "tag" "home" "plus" "minus" "warn" "power" "scroll"
];

/// The files panels need in the packs, and a plugin's icons: PNG, 16 by 16, with their names
/// (small letters, digits and `_`); `tools/icon_edges.py` has to have seen them. `plugin` is the
/// plugin's id; both together have at most 23 letters. `look`: what its screens look like.
pub fn content(content: Content, plugin: &str, icons: &[(&str, &[u8])], look: &'static Look) -> Content {
    wear(look);
    PLUGIN.with_borrow_mut(|p| *p = plugin.into());
    let content = bedrock::files(java::files(dress::files(content), look), look);
    let add = |c, plugin: &str, (name, png): &(&str, &[u8])| bedrock::icon(java::icon(c, plugin, name, png), plugin, name, png);
    let content = ICONS.iter().fold(content, |c, i| add(c, "flint_panels", i));
    icons.iter().fold(content, |c, i| add(c, plugin, i))
}

/// Brings one more look, for a plugin that has several.
pub fn also(content: Content, look: &Look) -> Content {
    java::look(look.bedrock(content), look)
}

/// Adds looping animations, for [`Body::Scene`].
pub fn scenes(content: Content, scenes: &[Scene]) -> Content {
    scenes.iter().fold(content, |c, s| s.files(c))
}

/// The most letters the server takes for a title, a button or a field's name, and for a text. One
/// letter more, and it shows nothing at all.
const LINE: usize = 256;
const BODY: usize = 4096;

/// The text, cut to so many letters.
fn clip(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.into();
    }
    let kept: String = text.chars().take(most.saturating_sub(3)).collect();
    // (Half a `§` code would show.)
    format!("{}...", kept.trim_end_matches([' ', '\n', '§']))
}

/// The form with every text cut to what the server takes: words with their end missing are better
/// than a screen that does not open.
fn fitted(mut f: Form) -> Form {
    let line = |t: &mut String| *t = clip(t, LINE);
    match &mut f {
        Form::Buttons(b) => {
            line(&mut b.title);
            b.body = clip(&b.body, BODY);
            b.buttons.iter_mut().for_each(line);
        }
        Form::Confirm(c) => {
            c.body = clip(&c.body, BODY);
            [&mut c.title, &mut c.yes, &mut c.no].into_iter().for_each(line);
        }
        Form::Input(i) => {
            line(&mut i.title);
            line(&mut i.submit);
            for field in &mut i.fields {
                match field {
                    FormField::Label(l) => *l = clip(l, BODY),
                    FormField::Text(t) => {
                        [&mut t.label, &mut t.placeholder].into_iter().for_each(line);
                        t.initial = t.initial.chars().take(t.max_length as usize).collect();
                    }
                    FormField::Toggle(t) => line(&mut t.label),
                    FormField::Dropdown(d) => {
                        line(&mut d.label);
                        d.options.iter_mut().for_each(line);
                    }
                    FormField::Slider(s) => line(&mut s.label),
                }
            }
        }
    }
    f
}

/// Shows a form in our look. (`p.show_form` with the same answer, but see [`confirmed`].)
pub fn show_form(p: &Player, form: &Form) -> Result<u32, String> {
    let form = fitted(form.clone());
    match p.edition {
        Edition::Bedrock => Ok(p.show_form(&fitted(bedrock::plain_form(&form)))?),
        Edition::Java if !drawn(p) => Ok(p.show_form(&form)?),
        Edition::Java => {
            if let Form::Input(f) = &form
                && let Some(shown) = fill::show(p, f, worn())
            {
                return shown;
            }
            Ok(p.show_form(&fitted(asked(&form).unwrap_or_else(|| dress::form(&form))))?)
        }
    }
}

/// A form with switches, choices or numbers is filled in click by click on Java. Hand this what
/// `on_form_response` gets before anything else: None is such a click, else it is the answer, with
/// the number [`show_form`] gave.
///
/// ```ignore
/// let Some((form, response)) = panels::filled(&player, form, response) else { return Outcome::Allow };
/// ```
pub fn filled(p: &Player, form: u32, response: FormResponse) -> Option<(u32, FormResponse)> {
    fill::filled(p, form, response)
}

/// A short question, or a menu with few buttons, on a screen of ours.
fn asked(form: &Form) -> Option<Form> {
    let (title, body, buttons) = match form {
        Form::Buttons(b) if b.pictures.is_empty() => (&b.title, &b.body, b.buttons.clone()),
        Form::Confirm(c) => (&c.title, &c.body, vec![c.yes.clone(), c.no.clone()]),
        _ => return None,
    };
    let sheet = Sheet::ask(worn(), title, body, &buttons)?;
    Some(java::draw(&sheet, "").0)
}

/// Whether a [`Form::confirm`] shown with [`show_form`] was answered with yes.
pub fn confirmed(response: &FormResponse) -> bool {
    matches!(response, FormResponse::Confirmed(true) | FormResponse::Button(0))
}

/// The title that gives a chest screen of so many rows our look, for the screens that are not an
/// [`ItemMenu`] too.
pub fn title(p: &Player, text: &str, rows: u8) -> String {
    match p.edition {
        Edition::Bedrock => bedrock::box_title(text),
        Edition::Java if drawn(p) => dress::box_title(text, rows),
        Edition::Java => text.into(),
    }
}

/// Shows an item menu in our look.
pub fn show_menu(p: &Player, menu: &ItemMenu) -> Result<u32, String> {
    Ok(p.show_menu(&ItemMenu { title: clip(&title(p, &menu.title, menu.rows), LINE), ..menu.clone() })?)
}

/// Blocks that open or switch when clicked: an item of a plugin's in the hand waits for them.
pub fn answers_clicks(block: &str) -> bool {
    let b = block.split('[').next().unwrap_or("");
    [
        "chest", "barrel", "furnace", "smoker", "door", "gate", "button", "lever", "table", "anvil", "_bed", "shulker_box", "hopper", "dispenser", "dropper", "grindstone", "loom",
        "stonecutter", "beacon", "brewing_stand", "crafter", "lectern", "sign", "repeater", "comparator", "note_block", "jukebox", "bell", "cauldron", "composter", "shelf",
    ]
    .iter()
    .any(|s| b.contains(s))
}

/// Whether the player's game can draw panels. Nobody knows of a Bedrock player whether they took
/// the pack, so a plugin should let players say that they want something plainer.
pub fn drawn(p: &Player) -> bool {
    p.edition == Edition::Bedrock || server::can_show_pictures(p.id)
}

/// Whether the words below an animation fit on Java's blackboard. (All others have pages, or are
/// whole under the mouse.) For tests.
pub fn whole(panel: &Panel) -> bool {
    let (Body::Scene { words, .. }, Some([_, _, wide, most])) = (&panel.body, layout::LESSON.text) else { return true };
    java::wrap(words, wide).len() <= most as usize
}

impl Panels {
    /// Puts a panel on a player's screen, in place of what is there. A Java player who did not
    /// take the pack gets its words and buttons as a list of the game's own. A click takes it off the
    /// screen, so show the next page after it, or the same one again.
    pub fn show(&mut self, p: &Player, panel: Panel) -> Result<(), String> {
        self.show_at(p, panel, 0)
    }

    /// The same, with a long list turned to the page this row is on.
    pub fn show_at(&mut self, p: &Player, panel: Panel, row: usize) -> Result<(), String> {
        let java = p.edition == Edition::Java;
        // (How many pages words have takes breaking all of them into lines.)
        let page = match row / sheet::per_page(&panel.body, java) {
            0 => 0,
            page => page.min(sheet::pages(&panel, java) - 1),
        };
        self.show_page(p, panel, page)
    }

    /// Takes the panel off the screen. (It is gone once it is answered with no other in its place.)
    pub fn close(&mut self, p: &Player) {
        self.open.remove(&p.id);
    }

    fn show_page(&mut self, p: &Player, panel: Panel, page: usize) -> Result<(), String> {
        self.open.remove(&p.id);
        let sheet = sheet::lay(&panel, panel.look.unwrap_or(worn()), page, p.edition);
        let (form, hits) = match p.edition {
            Edition::Bedrock => bedrock::form(&sheet),
            Edition::Java => {
                // (Who did not take the pack gets only the words and the buttons.)
                let (form, hits) = PLUGIN.with_borrow(|plugin| java::draw(&sheet, plugin));
                (form, hits.into_iter().map(Some).collect())
            }
        };
        let number = p.show_form(&fitted(form))?;
        self.open.insert(p.id, Open { number, panel, hits });
        Ok(())
    }

    /// For `on_form_response`. None: not a panel, or it turned its own page.
    pub fn answered(&mut self, p: &Player, form: u32, response: &FormResponse) -> Option<Press> {
        self.open.get(&p.id).filter(|o| o.number == form)?;
        let o = self.open.remove(&p.id)?;
        let FormResponse::Button(n) = response else { return Some(Press::Closed) };
        match o.hits.get(*n as usize).copied().flatten() {
            Some(Hit::Press(press)) => Some(press),
            Some(Hit::Page(page)) => {
                let _ = self.show_page(p, o.panel, page);
                None
            }
            None => Some(Press::Closed),
        }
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

/// The words of the panel that [`Panels::show`] has to cut so that the server takes them, on any
/// page and either edition: titles and texts. (The second line of a Bedrock row or card is cut
/// where it is drawn, as its end would not be seen.) For tests.
pub fn too_long(panel: &Panel) -> Vec<String> {
    let mut out = Vec::new();
    for edition in [Edition::Java, Edition::Bedrock] {
        for page in 0..sheet::pages(panel, edition == Edition::Java) {
            let sheet = sheet::lay(panel, worn(), page, edition);
            let form = if edition == Edition::Java { java::draw(&sheet, "x").0 } else { bedrock::form(&sheet).0 };
            let Form::Buttons(b) = form else { continue };
            if b.body.chars().count() > BODY {
                return vec![b.body];
            }
            out.extend(b.buttons.into_iter().chain([b.title]));
        }
    }
    out.retain(|t| t.chars().count() > LINE);
    out
}

#[cfg(test)]
mod tests;
