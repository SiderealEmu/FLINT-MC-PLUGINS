//! What each page of the book shows, and what a press on it does. The book lies open: on the left is
//! what one can pick from, a table of contents or many items, and on the right the item that was
//! picked and how it is made.

use crate::index::Index;
use crate::machines::{Made, Thing};
use flint_plugin::{ItemStack, RecipeInfo, RecipePlace};
use panels::{Body, Book, Card, Opened, Panel, Part, Press, Tone};
use std::collections::HashMap;

/// The two sides of an item's page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    /// How it is made.
    Made,
    /// What it goes into.
    Used,
}

/// What the left page lists.
#[derive(Debug, Clone, PartialEq)]
pub enum List {
    /// The categories.
    Home,
    /// A category: its groups, or its items when it has few.
    Category(usize),
    Group { category: usize, name: &'static str },
    Found(String),
    /// The things that will do for an ingredient.
    Choice(Vec<String>),
}

/// An item on the right page.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub id: String,
    pub side: Side,
    /// Which of its recipes.
    pub nth: usize,
}

impl Picked {
    pub fn new(id: &str) -> Picked {
        Picked { id: id.into(), side: Side::Made, nth: 0 }
    }
}

/// Where in the book a player is.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub list: List,
    /// Of the list.
    pub page: usize,
    pub item: Option<Picked>,
}

impl Page {
    pub fn new(list: List) -> Page {
        Page { list, page: 0, item: None }
    }

    /// The list turned to another page.
    fn turned(&self, page: usize) -> Page {
        Page { page, ..self.clone() }
    }

    fn with(&self, item: Picked) -> Page {
        Page { item: Some(item), ..self.clone() }
    }
}

/// What a press does.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Open a page, to come back from.
    Open(Page),
    /// Go to another page in place of this one.
    Turn(Page),
    Back,
    /// Go to the categories, with nothing to go back to.
    Home,
    Search,
    Take(String, u8),
}

/// A page as the player sees it. A press that is not in `acts` changes nothing.
pub struct Shown {
    pub panel: Panel,
    pub acts: HashMap<Press, Act>,
}

/// A recipe on an item's page, of the server's or of a plugin's machine.
pub enum Way {
    Recipe(RecipeInfo),
    Machine(Made),
}

/// How many items the left page has, and how many lines both pages of a table of contents.
const ITEMS: usize = 48;
const LINES: usize = 12;

/// What a list has: lines that lead to other lists, or items.
enum Has<'a> {
    Lists(Vec<(&'a str, &'a str, usize, List)>),
    Items(Vec<&'a str>),
}

fn has<'a>(index: &'a Index, list: &'a List) -> Has<'a> {
    match list {
        // (Room for any number: these have pages too.)
        List::Home => Has::Lists(index.categories.iter().enumerate().filter(|(_, c)| !c.items.is_empty()).map(|(n, c)| (&*c.icon, &*c.name, c.items.len(), List::Category(n))).collect()),
        List::Category(category) => {
            let groups = index.groups(*category);
            if groups.is_empty() {
                return Has::Items(index.categories.get(*category).map_or(Vec::new(), |c| index.ids(&c.items)));
            }
            Has::Lists(groups.iter().map(|(name, things)| (&*index.entries[things[0]].id, *name, things.len(), List::Group { category: *category, name })).collect())
        }
        List::Group { category, name } => Has::Items(index.groups(*category).iter().find(|g| g.0 == *name).map_or(Vec::new(), |g| index.ids(&g.1))),
        List::Found(text) => Has::Items(index.ids(&index.search(text))),
        List::Choice(ids) => Has::Items(ids.iter().map(String::as_str).collect()),
    }
}

/// The page with an item on the right if there is one to show: a list of items opens at its first.
pub fn settled(index: &Index, page: &Page) -> Page {
    let first = match has(index, &page.list) {
        Has::Items(ids) => ids.get(page.page * ITEMS).or(ids.first()).map(|id| Picked::new(id)),
        Has::Lists(_) => None,
    };
    let item = if first.is_none() { None } else { page.item.clone().or(first) };
    Page { item, ..page.clone() }
}

/// Where in the book an item is: in its category's list, turned to the page with it.
pub fn of_item(index: &Index, id: &str) -> Page {
    let item = Some(Picked::new(id));
    let Some(category) = index.get(id).and_then(|e| e.category) else { return Page { item, ..Page::new(List::Choice(vec![id.into()])) } };
    let lists = index.groups(category).iter().map(|g| List::Group { category, name: g.0 }).chain([List::Category(category)]);
    for list in lists {
        let at = if let Has::Items(ids) = has(index, &list) { ids.iter().position(|i| *i == id) } else { None };
        if let Some(at) = at {
            return Page { list, page: at / ITEMS, item };
        }
    }
    Page { item, ..Page::new(List::Choice(vec![id.into()])) }
}

struct Maker<'a> {
    index: &'a Index,
    page: Page,
    acts: HashMap<Press, Act>,
}

impl Maker<'_> {
    /// A card with an item's picture.
    fn card(&self, id: &str, name: &str) -> Card {
        Card::new("flint_panels:tag", name).item(id).picture(self.index.picture(id))
    }

    /// A card for an item, with its category under the mouse.
    fn item(&self, id: &str) -> Card {
        let Some(e) = self.index.get(id) else { return Card::new("flint_panels:tag", id).item(id) };
        let card = self.card(id, &e.name);
        match self.index.category_of(e) {
            Some(c) => card.about(&format!("§9{c}")),
            None => card,
        }
    }

    fn act(&mut self, part: Part, act: Act) {
        self.acts.insert(Press::In(part), act);
    }

    /// Another item on the right page.
    fn picks(&mut self, press: Press, id: &str) {
        self.acts.insert(press, Act::Open(self.page.with(Picked::new(id))));
    }
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// `page` is a [`settled`] one, and `ways` are the recipes of its item. `takes`: the player may take
/// items out. `back`: there is a page to go back to.
pub fn show(index: &Index, page: &Page, ways: &[Way], takes: bool, back: bool) -> Shown {
    let mut out = Maker { index, page: page.clone(), acts: HashMap::new() };
    let title = match &page.list {
        List::Home => "Compendium".into(),
        List::Category(c) => index.categories.get(*c).map_or(String::new(), |c| c.name.clone()),
        List::Group { name, .. } => name.to_string(),
        List::Found(_) => "Search".into(),
        List::Choice(_) => "Any of these".into(),
    };
    let mut book = Book::default();
    if let List::Found(text) = &page.list {
        book.search = text.clone();
    }
    let right;
    match has(index, &page.list) {
        Has::Lists(lists) => {
            let of = lists.len().div_ceil(LINES).max(1);
            book.page = (page.page.min(of - 1), of);
            right = String::new();
            for (n, (icon, name, things, list)) in lists.into_iter().skip(book.page.0 * LINES).take(LINES).enumerate() {
                book.list.push(out.card(icon, name).value(&things.to_string()));
                out.acts.insert(Press::Card(n), Act::Open(Page::new(list)));
            }
        }
        Has::Items(ids) => {
            let of = ids.len().div_ceil(ITEMS).max(1);
            book.page = (page.page.min(of - 1), of);
            right = if ids.is_empty() { String::new() } else { count(ids.len(), "item") };
            for (n, id) in ids.iter().skip(book.page.0 * ITEMS).take(ITEMS).enumerate() {
                book.list.push(out.item(id));
                out.picks(Press::Card(n), id);
            }
        }
    }
    let (at, of) = book.page;
    if at > 0 {
        out.act(Part::Before, Act::Turn(page.turned(at - 1)));
    }
    if at + 1 < of {
        out.act(Part::After, Act::Turn(page.turned(at + 1)));
    }
    out.act(Part::Search, Act::Search);
    book.item = page.item.as_ref().map(|item| opened(&mut out, item, ways, takes));
    let empty = book.list.is_empty();
    let mut panel = Panel::new(&title, Body::Book(Box::new(book)));
    panel.right = right;
    if empty {
        panel.note = "No matching items found".into();
    } else if page.list == List::Home {
        panel.note = "Select a category or search".into();
    }
    panel.tabs = vec![Card::new("flint_panels:home", "All Categories").tone(if page.list == List::Home { Tone::Gold } else { Tone::Red })];
    if page.list != List::Home {
        out.acts.insert(Press::Tab(0), Act::Home);
    }
    if back {
        panel.tabs.push(Card::new("flint_panels:left", "Back").tone(Tone::Blue));
        out.acts.insert(Press::Tab(1), Act::Back);
    }
    Shown { panel, acts: out.acts }
}

/// The places of what goes in that are used for one thing alone.
const MIDDLE: usize = 4;
/// So many things that come out are shown.
const RESULTS: usize = 4;

fn place(p: RecipePlace) -> (&'static str, &'static str) {
    match p {
        RecipePlace::Crafting => ("minecraft:crafting_table", "Crafting Table"),
        RecipePlace::Furnace => ("minecraft:furnace", "Furnace"),
        RecipePlace::BlastFurnace => ("minecraft:blast_furnace", "Blast Furnace"),
        RecipePlace::Smoker => ("minecraft:smoker", "Smoker"),
        RecipePlace::Campfire => ("minecraft:campfire", "Campfire"),
        RecipePlace::Stonecutter => ("minecraft:stonecutter", "Stonecutter"),
        RecipePlace::SmithingTable => ("minecraft:smithing_table", "Smithing Table"),
        RecipePlace::BrewingStand => ("minecraft:brewing_stand", "Brewing Stand"),
    }
}

/// The right page.
fn opened(out: &mut Maker, item: &Picked, ways: &[Way], takes: bool) -> Opened {
    let nth = item.nth.min(ways.len().saturating_sub(1));
    let page = out.page.clone();
    let to = |side, nth| page.with(Picked { id: item.id.clone(), side, nth });
    let entry = out.index.get(&item.id);
    let category = entry.and_then(|e| out.index.category_of(e)).unwrap_or_default();
    let mut open = Opened { card: out.item(&item.id).value(category), made: item.side == Side::Made, nth: (nth, ways.len()), ..Opened::default() };
    let other = if open.made { (Part::Used, Side::Used) } else { (Part::Made, Side::Made) };
    out.act(other.0, Act::Turn(to(other.1, 0)));
    if takes {
        let most = entry.map_or(1, |e| e.max_stack);
        open.give = if most > 1 { vec![1, most] } else { vec![1] };
        for (n, count) in open.give.iter().enumerate() {
            out.act(Part::Give(n), Act::Take(item.id.clone(), *count));
        }
    }
    if nth > 0 {
        out.act(Part::Earlier, Act::Turn(to(item.side, nth - 1)));
    }
    if nth + 1 < ways.len() {
        out.act(Part::Later, Act::Turn(to(item.side, nth + 1)));
    }
    match ways.get(nth) {
        None => open.note = if open.made { "No recipes found" } else { "No uses found" }.into(),
        Some(Way::Recipe(r)) => recipe(out, &mut open, r),
        Some(Way::Machine(m)) => machine(out, &mut open, m),
    }
    open
}

fn times(n: u8) -> String {
    if n > 1 { format!("x{n}") } else { String::new() }
}

/// Puts an ingredient in its place: the first thing that will do, and the others by name.
fn ingredient(out: &mut Maker, open: &mut Opened, at: usize, any: &[ItemStack]) {
    let Some(first) = any.first() else { return };
    let mut ids: Vec<String> = any.iter().map(|s| s.id.clone()).collect();
    ids.dedup();
    let mut card = out.item(&first.id).value(&times(first.count));
    if first.count > 1 {
        card = card.about(&format!("§7Count: {}", first.count));
    }
    if ids.len() == 1 {
        out.picks(Press::In(Part::Takes(at)), &first.id);
        open.takes[at] = Some(card);
        return;
    }
    card = card.about("§7Any of:");
    for id in ids.iter().take(6) {
        card = card.about(&format!("§8- {}", out.index.name_of(id)));
    }
    if ids.len() > 6 {
        card = card.about(&format!("§8+{} more", ids.len() - 6));
    }
    open.takes[at] = Some(card);
    out.act(Part::Takes(at), Act::Open(Page::new(List::Choice(ids))));
}

fn result(out: &mut Maker, open: &mut Opened, id: &str, value: &str) {
    let mut card = out.item(id).value(value);
    if !value.is_empty() {
        card.about.insert(0, format!("§7{value}"));
    }
    out.picks(Press::In(Part::Makes(open.makes.len())), id);
    open.makes.push(card);
}

fn made_at(out: &mut Maker, open: &mut Opened, icon: &str, name: &str) {
    open.place = Some(out.card(icon, name));
    out.picks(Press::In(Part::Place), icon);
}

fn recipe(out: &mut Maker, open: &mut Opened, r: &RecipeInfo) {
    let (icon, name) = place(r.place);
    let cells: Vec<usize> = match (r.width, r.place) {
        (Some(w), _) => (0..r.ingredients.len()).map(|i| i / w.max(1) as usize * 3 + i % w.max(1) as usize).filter(|n| *n < 9).collect(),
        (None, RecipePlace::Crafting) => (0..9).collect(),
        (None, RecipePlace::SmithingTable) => vec![3, 4, 5],
        (None, RecipePlace::BrewingStand) => vec![4, 1],
        _ => vec![MIDDLE],
    };
    for (at, any) in cells.into_iter().zip(&r.ingredients) {
        ingredient(out, open, at, any);
    }
    made_at(out, open, icon, name);
    result(out, open, &r.makes.id, &times(r.makes.count));
    open.note = match (r.width, r.place) {
        _ if r.cook_ticks > 0 => format!("Cook time: {}s", r.cook_ticks as f32 / 20.0),
        (None, RecipePlace::Crafting) => "Shapeless recipe".into(),
        _ => String::new(),
    };
}

fn machine(out: &mut Maker, open: &mut Opened, m: &Made) {
    let stacks = |t: &Thing| t.ids.iter().map(|id| ItemStack::new(id, t.count)).collect::<Vec<_>>();
    // (A single ingredient lies in the middle.)
    let first = if m.takes.len() == 1 { MIDDLE } else { 0 };
    for (n, t) in m.takes.iter().take(9).enumerate() {
        ingredient(out, open, first + n, &stacks(t));
    }
    made_at(out, open, &m.icon, &m.machine);
    for t in m.makes.iter().take(RESULTS) {
        let value = match t.chance {
            Some(c) => format!("{} {c}%", times(t.count)),
            None => times(t.count),
        };
        result(out, open, &t.ids[0], value.trim());
    }
    open.note = match m.makes.len().saturating_sub(RESULTS) {
        0 => m.note.clone(),
        more => if m.note.is_empty() { format!("+{more} more outputs") } else { format!("{} (+{more} more)", m.note) },
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::index;

    fn book(s: &Shown) -> &Book {
        let Body::Book(b) = &s.panel.body else { panic!("not a book") };
        b
    }

    fn open(s: &Shown) -> &Opened {
        book(s).item.as_ref().unwrap()
    }

    fn at(index: &Index, page: &Page, ways: &[Way], takes: bool) -> Shown {
        show(index, &settled(index, page), ways, takes, false)
    }

    fn act(s: &Shown, part: Part) -> Option<&Act> {
        s.acts.get(&Press::In(part))
    }

    fn shaped(width: u8, cells: &[&[&str]]) -> Way {
        let ingredients = cells.iter().map(|any| any.iter().map(|id| ItemStack::new(id, 1)).collect()).collect();
        Way::Recipe(RecipeInfo { id: "x:y".into(), place: RecipePlace::Crafting, width: Some(width), ingredients, makes: ItemStack::new("minecraft:stick", 4), cook_ticks: 0 })
    }

    fn stick(nth: usize) -> Page {
        Page { item: Some(Picked { nth, ..Picked::new("minecraft:stick") }), ..Page::new(List::Choice(vec!["minecraft:stick".into()])) }
    }

    #[test]
    fn home_leads_to_the_categories() {
        let s = at(&index(), &Page::new(List::Home), &[], false);
        // (Two of the game's are empty in the test.)
        assert_eq!((book(&s).list.len(), book(&s).item.is_none()), (4, true));
        assert_eq!(s.acts.get(&Press::Card(2)), Some(&Act::Open(Page::new(List::Category(4)))));
        assert!(!s.acts.contains_key(&Press::Tab(0)));
        assert_eq!(act(&s, Part::Search), Some(&Act::Search));
    }

    #[test]
    fn long_lists_have_pages() {
        let list = List::Choice((0..130).map(|i| format!("a:{i}")).collect());
        let on = |page| at(&index(), &Page { page, ..Page::new(list.clone()) }, &[], false);
        let (first, last) = (on(0), on(2));
        assert_eq!((book(&first).list.len(), book(&last).list.len()), (48, 34));
        assert_eq!(first.acts.get(&Press::Tab(0)), Some(&Act::Home));
        assert!(act(&first, Part::Before).is_none() && act(&last, Part::After).is_none() && act(&last, Part::Before).is_some());
        assert!(matches!(act(&first, Part::After), Some(Act::Turn(Page { page: 1, .. }))));
        // A list opens with its first item on the right page, and a page past the end is the last one.
        assert_eq!((open(&first).card.name.as_str(), open(&last).card.name.as_str()), ("a:0", "a:96"));
        assert_eq!(book(&on(9)).list, book(&last).list);
        // An item leaves the list as it is.
        let Some(Act::Open(p)) = last.acts.get(&Press::Card(3)) else { panic!("no item") };
        assert_eq!((p.page, p.item.as_ref().unwrap().id.as_str()), (2, "a:99"));
    }

    #[test]
    fn big_categories_have_groups() {
        let items = (0..90).map(|n| flint_plugin::ItemInfo { id: format!("a:x{n}{}", if n < 30 { "_stairs" } else { "" }), name: format!("X{n}"), max_stack: 64, food: None, tab: None }).collect();
        let index = Index::new(items, &[]);
        let s = at(&index, &Page::new(List::Category(4)), &[], false);
        assert_eq!((book(&s).list.len(), book(&s).list[0].name.as_str(), book(&s).list[0].value.as_str()), (2, "Stairs", "30"));
        let Some(Act::Open(group)) = s.acts.get(&Press::Card(1)) else { panic!("no group") };
        let s = at(&index, group, &[], false);
        assert_eq!((book(&s).list.len(), book(&s).list[0].name.as_str(), s.panel.right.as_str(), book(&s).page), (48, "X30", "60 items", (0, 2)));
        // An item that was searched for is shown among those beside it.
        let p = of_item(&index, "a:x85");
        assert_eq!((p.page, p.list), (1, group.list.clone()));
    }

    #[test]
    fn recipes_keep_their_shape() {
        let ways = [shaped(1, &[&["minecraft:oak_planks", "minecraft:birch_planks"], &["minecraft:oak_planks"]]), shaped(2, &[&["a:b"], &[], &[], &["a:c"]])];
        let s = at(&index(), &stick(0), &ways, false);
        // One above the other, and the one with a choice leads to the choice.
        assert!(matches!(act(&s, Part::Takes(0)), Some(Act::Open(Page { list: List::Choice(ids), .. })) if ids.len() == 2));
        assert!(matches!(act(&s, Part::Takes(3)), Some(Act::Open(Page { item: Some(i), .. })) if i.id == "minecraft:oak_planks"));
        assert!(open(&s).takes[1].is_none() && open(&s).give.is_empty());
        assert_eq!(open(&s).makes[0].value, "x4");
        assert_eq!(act(&s, Part::Later), Some(&Act::Turn(stick(1))));
        let s = at(&index(), &stick(1), &ways, true);
        let there: Vec<usize> = (0..9).filter(|n| open(&s).takes[*n].is_some()).collect();
        assert_eq!(there, [0, 4]);
        assert_eq!(act(&s, Part::Give(1)), Some(&Act::Take("minecraft:stick".into(), 64)));
    }

    #[test]
    fn machines_show_what_comes_out() {
        let m = crate::machines::read("Millstone\tcreate:millstone\tcreate:flour*2 minecraft:wheat_seeds@25\tminecraft:wheat").unwrap();
        let s = at(&index(), &Page::new(List::Choice(vec!["create:flour".into()])), &[Way::Machine(m)], false);
        assert_eq!(open(&s).takes[MIDDLE].as_ref().unwrap().item.as_deref(), Some("minecraft:wheat"));
        assert_eq!((open(&s).makes[0].value.as_str(), open(&s).makes[1].value.as_str()), ("x2", "25%"));
        assert_eq!(open(&s).place.as_ref().unwrap().name, "Millstone");
    }

    #[test]
    fn the_server_takes_every_page() {
        let all = |n: usize| (0..n).map(|_| &["minecraft:oak_planks", "minecraft:birch_planks"][..]).collect::<Vec<_>>();
        assert!(panels::too_long(&at(&index(), &stick(1), &[shaped(3, &all(9)), shaped(3, &all(9)), shaped(3, &all(9))], true).panel).is_empty());
        let nothing = at(&index(), &Page::new(List::Found("zzz".into())), &[], true);
        assert!(book(&nothing).item.is_none() && nothing.panel.note == "No matching items found");
    }
}
