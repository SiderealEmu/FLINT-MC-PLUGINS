//! What each page of the book shows, and what a press on it does. Every page is a panel of cards:
//! five lines of four, four buttons below, and a tab that leads to the first page.

use crate::groups;
use crate::index::Index;
use crate::machines::{Made, Thing};
use flint_plugin::{ItemStack, RecipeInfo, RecipePlace};
use panels::{Body, CARDS, Card, Panel, Press, Tone};
use std::collections::HashMap;

/// A category with more items than this is shown by its groups first.
const MANY: usize = 2 * CARDS;

/// The two sides of an item's page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    /// How it is made.
    Made,
    /// What it goes into.
    Used,
}

/// Where in the book a player is.
#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    /// The categories.
    Home,
    /// A category: its groups, or its items when it has few.
    Category { category: usize, page: usize },
    Group { category: usize, name: &'static str, page: usize },
    Found { text: String, page: usize },
    /// The things that will do for an ingredient.
    Choice { ids: Vec<String>, page: usize },
    Item { id: String, side: Side, nth: usize },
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

const PREVIOUS: usize = 2;
const NEXT: usize = 3;

struct Maker<'a> {
    index: &'a Index,
    cards: Vec<Option<Card>>,
    /// The few cards have their names on them on Java too.
    wide: bool,
    acts: HashMap<Press, Act>,
}

impl Maker<'_> {
    fn put(&mut self, at: usize, card: Card, act: Option<Act>) {
        self.cards[at] = Some(card);
        if let Some(act) = act {
            self.acts.insert(Press::Card(at), act);
        }
    }

    /// A card with an item's picture.
    fn card(&self, id: &str, name: &str) -> Card {
        Card::new("flint_panels:tag", name).item(id).picture(self.index.picture(id))
    }

    /// A card for an item, with its category under the mouse.
    fn item(&self, id: &str) -> Card {
        let card = self.card(id, self.index.name_of(id));
        match self.index.category_of(id) {
            Some(c) => card.about(&format!("§9{c}")),
            None => card,
        }
    }

    /// The page with its buttons. `turns`: the pages before and after this one.
    fn done(mut self, title: &str, right: String, head: String, home: bool, turns: [Option<Page>; 2]) -> Shown {
        let body = if self.wide { Body::Wide(self.cards.into_iter().flatten().collect()) } else { Body::Cards(self.cards) };
        let mut panel = Panel::new(&format!("§6{title}"), body);
        panel.right = right;
        panel.note = head.clone();
        panel.heads[0] = head;
        let mut button = |at: usize, icon: &str, name: &str, act: Act| {
            self.acts.insert(Press::Foot(at), act);
            Some(Card::new(&format!("flint_panels:{icon}"), name))
        };
        let [previous, next] = turns;
        panel.foot = vec![
            if home { None } else { button(0, "left", "Back", Act::Back) },
            button(1, "find", "Search", Act::Search),
            previous.and_then(|p| button(PREVIOUS, "left", "Previous page", Act::Turn(p))),
            next.and_then(|p| button(NEXT, "right", "Next page", Act::Turn(p))),
        ];
        panel.tabs = vec![Card::new("flint_panels:home", "All categories").tone(if home { Tone::Gold } else { Tone::Grey })];
        if !home {
            self.acts.insert(Press::Tab(0), Act::Home);
        }
        Shown { panel, acts: self.acts }
    }
}

/// How many pages so many things fill (at least one).
fn pages(things: usize) -> usize {
    things.div_ceil(CARDS).max(1)
}

/// The page before and the one after, of so many.
fn turns(at: usize, of: usize, page: impl Fn(usize) -> Page) -> [Option<Page>; 2] {
    [at.checked_sub(1).map(&page), (at + 1 < of).then(|| page(at + 1))]
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// The end of a list's title: which of its pages this is.
fn where_in(at: usize, of: usize) -> String {
    if of > 1 { format!("§7{} of {of}", at + 1) } else { String::new() }
}

/// `ways` are the recipes of an item's page. `takes`: the player may take items out.
pub fn show(index: &Index, page: &Page, ways: &[Way], takes: bool) -> Shown {
    let mut out = Maker { index, cards: vec![None; CARDS], wide: false, acts: HashMap::new() };
    match page {
        Page::Home => {
            out.wide = true;
            // (Room for any number: these turn their own pages.)
            let filled: Vec<_> = index.categories.iter().enumerate().filter(|(_, c)| !c.items.is_empty()).collect();
            out.cards = vec![None; filled.len()];
            for (n, (category, c)) in filled.into_iter().enumerate() {
                let card = out.card(&c.icon, &c.name).about(&format!("§7{}", count(c.items.len(), "item")));
                out.put(n, card, Some(Act::Open(Page::Category { category, page: 0 })));
            }
            out.done("COMPENDIUM", String::new(), "§7Pick a category, or search".into(), true, [None, None])
        }
        Page::Category { category, page } => {
            let Some(c) = index.categories.get(*category) else { return show(index, &Page::Home, ways, takes) };
            let ids = index.ids(&c.items);
            let again = |page| Page::Category { category: *category, page };
            let groups = if ids.len() > MANY { groups::divide(&ids, CARDS) } else { Vec::new() };
            if groups.len() < 2 {
                return list(out, &c.name, &ids, *page, again);
            }
            out.wide = true;
            for (n, (name, things)) in groups.into_iter().enumerate() {
                let card = out.card(ids[things[0]], name).about(&format!("§7{}", count(things.len(), "item")));
                out.put(n, card, Some(Act::Open(Page::Group { category: *category, name, page: 0 })));
            }
            out.done(&c.name.to_uppercase(), String::new(), format!("§7{}", count(ids.len(), "item")), false, [None, None])
        }
        Page::Group { category, name, page } => {
            let ids = index.categories.get(*category).map_or(Vec::new(), |c| index.ids(&c.items));
            let group = groups::divide(&ids, CARDS).into_iter().find(|g| g.0 == *name).map_or(Vec::new(), |g| g.1);
            let ids: Vec<&str> = group.into_iter().map(|n| ids[n]).collect();
            list(out, name, &ids, *page, |page| Page::Group { category: *category, name, page })
        }
        Page::Found { text, page } => {
            let ids = index.ids(&index.search(text));
            // (The title has room for so much.)
            let short: String = text.chars().take(14).collect();
            list(out, &format!("\"{short}\""), &ids, *page, |page| Page::Found { text: text.clone(), page })
        }
        Page::Choice { ids, page } => {
            let all: Vec<&str> = ids.iter().map(String::as_str).collect();
            list(out, "Any of these", &all, *page, |page| Page::Choice { ids: ids.clone(), page })
        }
        Page::Item { id, side, nth } => item(out, id, *side, *nth, ways, takes),
    }
}

fn list(mut out: Maker, title: &str, ids: &[&str], page: usize, again: impl Fn(usize) -> Page) -> Shown {
    let of = pages(ids.len());
    let at = page.min(of - 1);
    for (n, id) in ids.iter().skip(at * CARDS).take(CARDS).enumerate() {
        out.put(n, out.item(id), Some(Act::Open(Page::Item { id: id.to_string(), side: Side::Made, nth: 0 })));
    }
    let head = if ids.is_empty() { "§7Nothing has that name".into() } else { format!("§7{}", count(ids.len(), "item")) };
    out.done(&title.to_uppercase(), where_in(at, of), head, false, turns(at, of, again))
}

const TOP: usize = 0;
const MADE: usize = 1;
const USED: usize = 2;
/// Where it is made.
const PLACE: usize = 3;
/// The nine cells of what goes in, and the cells of what comes out.
const CELLS: [usize; 9] = [4, 5, 6, 8, 9, 10, 12, 13, 14];
const RESULTS: [usize; 5] = [11, 7, 15, 19, 18];
const TAKE_ONE: usize = 16;
const TAKE_STACK: usize = 17;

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

fn item(mut out: Maker, id: &str, side: Side, nth: usize, ways: &[Way], takes: bool) -> Shown {
    let index = out.index;
    let nth = nth.min(ways.len().saturating_sub(1));
    let to = |side, nth| Page::Item { id: id.to_string(), side, nth };
    out.put(TOP, out.item(id).tone(Tone::Gold), None);
    for (at, this, icon, name) in [(MADE, Side::Made, "minecraft:crafting_table", "How to make it"), (USED, Side::Used, "minecraft:hopper", "What it makes")] {
        let on = side == this;
        out.put(at, out.card(icon, name).tone(if on { Tone::Green } else { Tone::Dark }), (!on).then(|| Act::Turn(to(this, 0))));
    }
    if takes {
        let most = index.get(id).map_or(1, |e| e.max_stack);
        for (at, n) in [(TAKE_ONE, 1), (TAKE_STACK, most)].into_iter().take(if most > 1 { 2 } else { 1 }) {
            out.put(at, Card::new("flint_panels:plus", &format!("Take {n}")).tone(Tone::Blue), Some(Act::Take(id.to_string(), n)));
        }
    }
    let Some(way) = ways.get(nth) else {
        let none = if side == Side::Made { "§7No recipe makes this" } else { "§7No recipe uses this" };
        return out.done("ITEM", String::new(), none.into(), false, [None, None]);
    };
    let note = match way {
        Way::Recipe(r) => recipe(&mut out, r),
        Way::Machine(m) => machine(&mut out, m),
    };
    let right = format!("§7Recipe {} of {}", nth + 1, ways.len());
    let head = if note.is_empty() { String::new() } else { format!("§7{note}") };
    let mut shown = out.done("ITEM", right, head, false, turns(nth, ways.len(), |n| to(side, n)));
    for (at, name) in [(PREVIOUS, "Previous recipe"), (NEXT, "Next recipe")] {
        if let Some(c) = &mut shown.panel.foot[at] {
            c.name = name.into();
        }
    }
    shown
}

fn times(n: u8) -> String {
    if n > 1 { format!("x{n}") } else { String::new() }
}

/// Puts an ingredient in its cell: the first thing that will do, and the others by name.
fn ingredient(out: &mut Maker, at: usize, any: &[ItemStack]) {
    let Some(first) = any.first() else { return };
    let mut ids: Vec<String> = any.iter().map(|s| s.id.clone()).collect();
    ids.dedup();
    let mut card = out.item(&first.id).value(&times(first.count));
    if ids.len() == 1 {
        out.put(at, card, Some(Act::Open(Page::Item { id: first.id.clone(), side: Side::Made, nth: 0 })));
        return;
    }
    card = card.about("§7Any of these will do:");
    for id in ids.iter().take(6) {
        card = card.about(&format!("§8- {}", out.index.name_of(id)));
    }
    if ids.len() > 6 {
        card = card.about(&format!("§8and {} more", ids.len() - 6));
    }
    if card.value.is_empty() {
        card.value = "any".into();
    } else {
        card.value += " any";
    }
    out.put(at, card, Some(Act::Open(Page::Choice { ids, page: 0 })));
}

fn result(out: &mut Maker, at: usize, id: &str, value: &str) {
    let card = out.item(id).tone(Tone::Green).value(value);
    out.put(at, card, Some(Act::Open(Page::Item { id: id.into(), side: Side::Made, nth: 0 })));
}

/// What there is to say about the recipe besides what is on the cards.
fn recipe(out: &mut Maker, r: &RecipeInfo) -> String {
    let (icon, name) = place(r.place);
    let cells: Vec<usize> = match (r.width, r.place) {
        (Some(w), _) => (0..r.ingredients.len()).filter_map(|i| CELLS.get(i / w.max(1) as usize * 3 + i % w.max(1) as usize).copied()).collect(),
        (None, RecipePlace::Crafting) => CELLS.to_vec(),
        (None, RecipePlace::SmithingTable) => CELLS[3..6].to_vec(),
        (None, RecipePlace::BrewingStand) => vec![CELLS[4], CELLS[1]],
        _ => vec![CELLS[4]],
    };
    for (at, any) in cells.into_iter().zip(&r.ingredients) {
        ingredient(out, at, any);
    }
    let card = out.card(icon, name).tone(Tone::Blue);
    out.put(PLACE, card, Some(Act::Open(Page::Item { id: icon.into(), side: Side::Made, nth: 0 })));
    result(out, RESULTS[0], &r.makes.id, &times(r.makes.count));
    match (r.width, r.place) {
        _ if r.cook_ticks > 0 => format!("Takes {} seconds", r.cook_ticks as f32 / 20.0),
        (None, RecipePlace::Crafting) => "In any order".into(),
        _ => String::new(),
    }
}

fn machine(out: &mut Maker, m: &Made) -> String {
    let stacks = |t: &Thing| t.ids.iter().map(|id| ItemStack::new(id, t.count)).collect::<Vec<_>>();
    // (A single ingredient lies in the middle.)
    let cells = if m.takes.len() == 1 { &CELLS[4..5] } else { &CELLS[..] };
    for (at, t) in cells.iter().zip(&m.takes) {
        ingredient(out, *at, &stacks(t));
    }
    let card = out.card(&m.icon, &m.machine).tone(Tone::Blue);
    out.put(PLACE, card, Some(Act::Open(Page::Item { id: m.icon.clone(), side: Side::Made, nth: 0 })));
    for (at, t) in RESULTS.iter().zip(&m.makes) {
        let value = match t.chance {
            Some(c) => format!("{} {c}%", times(t.count)),
            None => times(t.count),
        };
        result(out, *at, &t.ids[0], value.trim());
    }
    match m.makes.len().saturating_sub(RESULTS.len()) {
        0 => m.note.clone(),
        more => format!("{} And {more} more things", m.note).trim().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::index;

    fn card(s: &Shown, at: usize) -> Option<&Card> {
        match &s.panel.body {
            Body::Cards(cards) => cards.get(at)?.as_ref(),
            Body::Wide(cards) => cards.get(at),
            _ => panic!("not cards"),
        }
    }

    fn filled(s: &Shown) -> usize {
        (0..CARDS).filter(|&n| card(s, n).is_some()).count()
    }

    fn shaped(width: u8, cells: &[&[&str]]) -> Way {
        let ingredients = cells.iter().map(|any| any.iter().map(|id| ItemStack::new(id, 1)).collect()).collect();
        Way::Recipe(RecipeInfo { id: "x:y".into(), place: RecipePlace::Crafting, width: Some(width), ingredients, makes: ItemStack::new("minecraft:stick", 4), cook_ticks: 0 })
    }

    #[test]
    fn home_leads_to_the_categories() {
        let s = show(&index(), &Page::Home, &[], false);
        // (Two of the game's are empty in the test.)
        assert_eq!(filled(&s), 4);
        assert_eq!(s.acts.get(&Press::Card(2)), Some(&Act::Open(Page::Category { category: 4, page: 0 })));
        assert!(!s.acts.contains_key(&Press::Foot(0)) && !s.acts.contains_key(&Press::Tab(0)));
        assert_eq!(s.acts.get(&Press::Foot(1)), Some(&Act::Search));
    }

    #[test]
    fn long_lists_have_pages() {
        let ids: Vec<String> = (0..50).map(|i| format!("a:{i}")).collect();
        let at = |page| show(&index(), &Page::Choice { ids: ids.clone(), page }, &[], false);
        let (first, last) = (at(0), at(2));
        assert_eq!((filled(&first), filled(&last)), (20, 10));
        assert_eq!(first.acts.get(&Press::Tab(0)), Some(&Act::Home));
        assert!(!first.acts.contains_key(&Press::Foot(PREVIOUS)) && !last.acts.contains_key(&Press::Foot(NEXT)));
        assert!(matches!(first.acts.get(&Press::Foot(NEXT)), Some(Act::Turn(Page::Choice { page: 1, .. }))));
        assert!(last.acts.contains_key(&Press::Foot(PREVIOUS)));
        // (A page past the end is the last one.)
        assert_eq!(at(9).panel, last.panel);
    }

    #[test]
    fn big_categories_have_groups() {
        let items = (0..90).map(|n| flint_plugin::ItemInfo { id: format!("a:x{n}{}", if n < 30 { "_stairs" } else { "" }), name: format!("X{n}"), max_stack: 64, tab: None }).collect();
        let index = Index::new(items, &[]);
        let page = Page::Category { category: 4, page: 0 };
        let s = show(&index, &page, &[], false);
        assert_eq!((filled(&s), card(&s, 0).unwrap().name.as_str()), (2, "Stairs"));
        let Some(Act::Open(group)) = s.acts.get(&Press::Card(1)) else { panic!("no group") };
        let s = show(&index, group, &[], false);
        assert_eq!((filled(&s), card(&s, 0).unwrap().name.as_str(), s.panel.right.as_str()), (20, "X30", "§71 of 3"));
    }

    #[test]
    fn recipes_keep_their_shape() {
        let page = |nth| Page::Item { id: "minecraft:stick".into(), side: Side::Made, nth };
        let ways = [shaped(1, &[&["minecraft:oak_planks", "minecraft:birch_planks"], &["minecraft:oak_planks"]]), shaped(2, &[&["a:b"], &[], &[], &["a:c"]])];
        let s = show(&index(), &page(0), &ways, false);
        // One above the other, and the one with a choice leads to the choice.
        assert!(matches!(s.acts.get(&Press::Card(4)), Some(Act::Open(Page::Choice { ids, .. })) if ids.len() == 2));
        assert_eq!(s.acts.get(&Press::Card(8)), Some(&Act::Open(Page::Item { id: "minecraft:oak_planks".into(), side: Side::Made, nth: 0 })));
        assert!(card(&s, 5).is_none() && card(&s, TAKE_ONE).is_none());
        assert_eq!(card(&s, RESULTS[0]).unwrap().value, "x4");
        assert_eq!(s.acts.get(&Press::Foot(NEXT)), Some(&Act::Turn(page(1))));
        let s = show(&index(), &page(1), &ways, true);
        assert!(card(&s, 4).is_some() && card(&s, 9).is_some() && card(&s, 5).is_none() && card(&s, 8).is_none());
        assert_eq!(s.acts.get(&Press::Card(TAKE_STACK)), Some(&Act::Take("minecraft:stick".into(), 64)));
    }

    #[test]
    fn machines_show_what_comes_out() {
        let m = crate::machines::read("Millstone\tcreate:millstone\tcreate:flour*2 minecraft:wheat_seeds@25\tminecraft:wheat").unwrap();
        let s = show(&index(), &Page::Item { id: "create:flour".into(), side: Side::Made, nth: 0 }, &[Way::Machine(m)], false);
        assert_eq!(card(&s, CELLS[4]).unwrap().item.as_deref(), Some("minecraft:wheat"));
        assert_eq!((card(&s, RESULTS[0]).unwrap().value.as_str(), card(&s, RESULTS[1]).unwrap().value.as_str()), ("x2", "25%"));
        assert_eq!(card(&s, PLACE).unwrap().name, "Millstone");
    }

    #[test]
    fn everything_fits_on_javas_screen() {
        let all = |n: usize| (0..n).map(|_| &["minecraft:oak_planks", "minecraft:birch_planks"][..]).collect::<Vec<_>>();
        let s = show(&index(), &Page::Item { id: "minecraft:stick".into(), side: Side::Used, nth: 1 }, &[shaped(3, &all(9)), shaped(3, &all(9)), shaped(3, &all(9))], true);
        assert!(panels::whole(&s.panel));
        let ids: Vec<String> = (0..500).map(|i| format!("a:{i}")).collect();
        assert!(panels::whole(&show(&index(), &Page::Choice { ids, page: 11 }, &[], true).panel));
    }
}
