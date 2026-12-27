//! Screens of their own for plugins, the same on Java and Bedrock: a drawn panel with a title,
//! up to twenty cards (or a list of rows), four buttons below and five tabs at the side. A
//! plugin says what is on it ([`Panel`]); how it is drawn is each edition's own affair.
//!
//! Its look is there for the game's own screens too: [`show_form`] for forms and [`show_menu`] for
//! chest screens with items in them.
//!
//! - [`java`]: a chest screen whose title is a line of letters of a font of ours, and those
//!   letters are the panel. The slots hold the pictures, and show more words under the mouse.
//! - [`bedrock`]: a form, which `ui/server_form.json` in the pack draws as a panel.
//!
//! Both need the server's resource pack ([`content`] adds what they need to it). [`drawn`] says
//! whether a player can see panels. Every plugin that uses panels brings the same files, and
//! the server keeps the first copy.
//! `tools/gen_panels.py` and `tools/gen_panel_screen.py` make them.

mod bedrock;
mod java;
mod scene;

pub use scene::Scene;

use flint_plugin::FormField;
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
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// Up to [`CARDS`], line by line; a `None` leaves its place empty.
    Cards(Vec<Option<Card>>),
    /// Buttons with their names on them. Java shows them in two columns, ten at a time, with room
    /// for about eleven letters, and Bedrock as cards. Longer ones have pages, as rows do.
    Wide(Vec<Card>),
    /// A list. Java shows five at a time and Bedrock [`CARDS`], and the third and fourth button
    /// below turn the page of a longer one: such a list has only the first two for itself.
    Rows(Vec<Card>),
    /// Words to read, up to 4096 letters. On Java this is a dialog, with the buttons below and the
    /// tabs under each other, so have few of them.
    Text(String),
    /// A looping animation (the name of a [`Scene`] given to [`scenes`]) with words below it: up
    /// to three lines on Java, of about 38 letters. [`whole`] says whether they fit.
    Scene { name: String, words: String },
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
            Body::Rows(r) | Body::Wide(r) => r.get(n),
            Body::Text(_) | Body::Scene { .. } => None,
        }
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
    /// The cross, Escape, or another screen in its place.
    Closed,
}

struct Open {
    number: u32,
    panel: Panel,
    /// The page of a long list.
    page: usize,
    /// It is a form, not a menu; on Java, with what its buttons are.
    form: bool,
    presses: Vec<Press>,
}

/// The panels on players' screens. Hand it what `on_menu_click`, `on_menu_close` and
/// `on_form_response` say, and `forget` who leaves.
#[derive(Default)]
pub struct Panels {
    open: HashMap<i32, Open>,
}

/// Icons every plugin has, by the name `flint_panels:<name>`.
const ICONS: [(&str, &[u8]); 22] = icons![
    "close" "left" "right" "star" "list" "people" "book" "lock" "gear" "find" "info" "eye" "hide" "compass" "sort" "tag" "home" "plus" "minus" "warn" "power" "scroll"
];

/// The files panels need in the packs, and a plugin's icons: PNG, 16 by 16, with their names
/// (small letters, digits and `_`). `plugin` is the plugin's id; both together have at most 23
/// letters.
pub fn content(content: Content, plugin: &str, icons: &[(&str, &[u8])]) -> Content {
    let content = bedrock::files(java::files(content));
    let add = |c, plugin: &str, (name, png): &(&str, &[u8])| bedrock::icon(java::icon(c, plugin, name, png), plugin, name, png);
    let content = ICONS.iter().fold(content, |c, i| add(c, "flint_panels", i));
    icons.iter().fold(content, |c, i| add(c, plugin, i))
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
    match p.edition {
        Edition::Bedrock => p.show_form(&fitted(bedrock::plain_form(form))),
        Edition::Java if drawn(p) => p.show_form(&fitted(java::form(&fitted(form.clone())))),
        Edition::Java => p.show_form(&fitted(form.clone())),
    }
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
        Edition::Java if drawn(p) => java::box_title(text, rows),
        Edition::Java => text.into(),
    }
}

/// Shows an item menu in our look.
pub fn show_menu(p: &Player, menu: &ItemMenu) -> Result<u32, String> {
    p.show_menu(&ItemMenu { title: clip(&title(p, &menu.title, menu.rows), LINE), ..menu.clone() })
}

/// How many rows a player sees at once.
fn per_page(p: &Player, panel: &Panel) -> usize {
    if p.edition == Edition::Java && drawn(p) { java::per_page(panel) } else { CARDS }
}

/// How many pages a list has with `per` rows on each.
fn pages(p: &Panel, per: usize) -> usize {
    match &p.body {
        Body::Rows(r) | Body::Wide(r) => r.len().div_ceil(per).max(1),
        _ => 1,
    }
}

/// The buttons below, with those that turn the pages of a long list.
fn below(p: &Panel, page: usize, per: usize) -> [Option<Card>; FOOT] {
    let mut foot: [Option<Card>; FOOT] = std::array::from_fn(|n| p.foot.get(n).cloned().flatten());
    let of = pages(p, per);
    if of > 1 {
        for (n, icon, name, there) in [(2, "left", "Previous page", page > 0), (3, "right", "Next page", page + 1 < of)] {
            foot[n] = there.then(|| Card::new(&format!("flint_panels:{icon}"), name).about(&format!("§7Page {} of {of}", page + 1)));
        }
    }
    foot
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

/// Whether all of the panel's words fit on Java's screen. (A list's second lines are cut if not,
/// and are whole under the mouse; a text is shown in the game's letters.) For tests.
pub fn whole(panel: &Panel) -> bool {
    if let Body::Text(t) = &panel.body {
        return java::on_sheet(t).is_some();
    }
    java::whole(panel)
}

impl Panels {
    /// Puts a panel on a player's screen, in place of what is there. A Java player who did not
    /// take the pack gets its words and buttons as a list of the game's own.
    pub fn show(&mut self, p: &Player, panel: Panel) -> Result<(), String> {
        self.show_at(p, panel, 0)
    }

    /// The same, with a long list turned to the page this row is on.
    pub fn show_at(&mut self, p: &Player, panel: Panel, row: usize) -> Result<(), String> {
        let per = per_page(p, &panel);
        let page = (row / per).min(pages(&panel, per) - 1);
        self.show_page(p, panel, page)
    }

    /// Takes the panel off the screen. (A Bedrock form is gone once it is answered.)
    pub fn close(&mut self, p: &Player) {
        if self.open.remove(&p.id).is_some_and(|o| !o.form) {
            p.close_menu();
        }
    }

    fn show_page(&mut self, p: &Player, panel: Panel, page: usize) -> Result<(), String> {
        // What closes now was ours, and is not the player's doing.
        self.open.remove(&p.id);
        let (number, form, presses) = match &panel.body {
            _ if p.edition == Edition::Bedrock => (p.show_form(&fitted(bedrock::form(&panel, page)))?, true, Vec::new()),
            _ if !drawn(p) => {
                let (form, presses) = java::list_page(&panel, page);
                p.close_menu();
                (p.show_form(&fitted(form))?, true, presses)
            }
            Body::Text(t) => {
                let (form, presses) = java::text_page(&panel, t);
                p.close_menu(); // (A dialog would leave it open behind it.)
                (p.show_form(&fitted(form))?, true, presses)
            }
            _ => (p.show_menu(&java::menu(&panel, page))?, false, Vec::new()),
        };
        self.open.insert(p.id, Open { number, panel, page, form, presses });
        Ok(())
    }

    /// For `on_menu_click`. None: not a panel, or nothing to do.
    pub fn clicked(&mut self, p: &Player, menu: u32, slot: u32) -> Option<Press> {
        let o = self.open.get(&p.id).filter(|o| o.number == menu && !o.form)?;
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
        self.open.get(&p.id).filter(|o| o.number == menu && !o.form)?;
        self.open.remove(&p.id);
        Some(Press::Closed)
    }

    /// For `on_form_response`.
    pub fn answered(&mut self, p: &Player, form: u32, response: &FormResponse) -> Option<Press> {
        self.open.get(&p.id).filter(|o| o.number == form && o.form)?;
        let o = self.open.remove(&p.id)?;
        let FormResponse::Button(n) = response else { return Some(Press::Closed) };
        let press = match p.edition {
            Edition::Java => o.presses.get(*n as usize).copied(),
            Edition::Bedrock => bedrock::press(&o.panel, o.page, *n as usize),
        };
        let turned = match press {
            Some(Press::Foot(2)) if pages(&o.panel, CARDS) > 1 => o.page.checked_sub(1),
            Some(Press::Foot(3)) if pages(&o.panel, CARDS) > 1 => Some(o.page + 1),
            _ => return Some(press.unwrap_or(Press::Closed)),
        };
        let _ = self.show_page(p, o.panel, turned.unwrap_or(0));
        None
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
    let mut forms: Vec<Form> = (0..pages(panel, CARDS)).flat_map(|n| [bedrock::form(panel, n), java::list_page(panel, n).0]).collect();
    let mut out = Vec::new();
    match &panel.body {
        Body::Text(t) => forms.push(java::text_page(panel, t).0),
        _ => out.extend((0..pages(panel, java::per_page(panel))).map(|n| java::menu(panel, n).title)),
    }
    for f in forms {
        let Form::Buttons(b) = f else { continue };
        out.extend(b.buttons.into_iter().chain([b.title]));
        if b.body.chars().count() > BODY {
            return vec![b.body];
        }
    }
    out.retain(|t| t.chars().count() > LINE);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(f: Form) {
        let Form::Buttons(b) = fitted(f) else { panic!("not a menu") };
        assert!(b.buttons.iter().chain([&b.title]).all(|t| t.chars().count() <= LINE && !t.trim_end_matches("...").ends_with('§')));
        assert!(b.body.chars().count() <= BODY);
    }

    #[test]
    fn no_words_are_too_long_for_a_screen() {
        let long = "§aÄ word ".repeat(700);
        let card = Card::new("a:b", &long).value(&long).about(&long);
        let bodies = [
            Body::Cards(vec![Some(card.clone()); CARDS]),
            Body::Wide(vec![card.clone(); 45]),
            Body::Rows(vec![card.clone(); 45]),
            Body::Text(long.clone()),
            Body::Scene { name: "a".into(), words: long.clone() },
        ];
        for body in bodies {
            let mut p = Panel::new(&long, body);
            (p.right, p.note, p.heads) = (long.clone(), long.clone(), std::array::from_fn(|_| long.clone()));
            p.foot = vec![Some(card.clone()); FOOT];
            p.tabs = vec![card.clone(); TABS];
            for page in 0..pages(&p, CARDS) {
                check(bedrock::form(&p, page));
                check(java::list_page(&p, page).0);
            }
            check(java::text_page(&p, &long).0);
            for page in 0..pages(&p, java::per_page(&p)) {
                assert!(java::menu(&p, page).title.chars().count() <= LINE);
            }
        }
    }

    #[test]
    fn plain_forms_are_cut_too() {
        let long = "word ".repeat(1000);
        let f = Form::menu(&long, &long).button(&long);
        check(f.clone());
        check(java::form(&fitted(f)));
        assert_eq!(clip(&"a".repeat(256), LINE).len(), 256);
        assert_eq!(clip("ab§cdef", 6), "ab...");
    }
}
