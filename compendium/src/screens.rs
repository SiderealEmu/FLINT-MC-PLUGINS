//! What each page of the book shows, and what its slots do. A page is six rows of nine: five
//! rows of things and a row of buttons.

use crate::index::Index;
use crate::machines::{Made, Thing};
use flint_plugin::{ItemStack, RecipeInfo, RecipePlace};
use std::collections::BTreeMap;

pub const SLOTS: usize = 54;
/// How many things a page of a list has.
pub const PER_PAGE: usize = 45;
const BACK: u32 = 45;
const PREVIOUS: u32 = 48;
const ABOUT: u32 = 49;
const NEXT: u32 = 50;
const SEARCH: u32 = 52;
const CLOSE: u32 = 53;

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
    Home,
    Category { category: usize, page: usize },
    Found { text: String, page: usize },
    /// The things that will do for an ingredient.
    Choice { ids: Vec<String>, page: usize },
    Item { id: String, side: Side, nth: usize },
}

/// What a click does.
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
    Close,
    Take(String, u8),
}

/// A page as the player sees it.
#[derive(Default)]
pub struct Shown {
    pub slots: BTreeMap<u32, (ItemStack, Option<Act>)>,
}

impl Shown {
    fn put(&mut self, slot: u32, item: ItemStack, act: Option<Act>) {
        self.slots.insert(slot, (item, act));
    }
}

/// A recipe on an item's page, of the server's or of a plugin's machine.
pub enum Way {
    Recipe(RecipeInfo),
    Machine(Made),
}

fn button(item: &str, name: &str) -> ItemStack {
    ItemStack::new(item, 1).named(name)
}

/// An item as the book shows it, with its category under it.
fn listed(index: &Index, id: &str) -> ItemStack {
    let s = ItemStack::new(id, 1);
    match index.category_of(id) {
        Some(c) => s.lore(&format!("§9{c}")),
        None => s,
    }
}

fn name_of<'a>(index: &'a Index, id: &'a str) -> &'a str {
    index.get(id).map_or(id, |e| &e.name)
}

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

/// How many pages so many things fill (at least one).
pub fn pages(things: usize) -> usize {
    things.div_ceil(PER_PAGE).max(1)
}

/// The row of buttons. `turns`: the pages before and after this one.
fn buttons(out: &mut Shown, home: bool, about: ItemStack, turns: [Option<Page>; 2]) {
    if !home {
        out.put(BACK, button("minecraft:arrow", "§fBack"), Some(Act::Back));
    }
    let [previous, next] = turns;
    if let Some(p) = previous {
        out.put(PREVIOUS, button("minecraft:spectral_arrow", "§fPrevious page"), Some(Act::Turn(p)));
    }
    if home {
        out.put(ABOUT, about, None);
    } else {
        out.put(ABOUT, about.lore("§8Click for all categories"), Some(Act::Home));
    }
    if let Some(p) = next {
        out.put(NEXT, button("minecraft:spectral_arrow", "§fNext page"), Some(Act::Turn(p)));
    }
    out.put(SEARCH, button("minecraft:spyglass", "§fSearch"), Some(Act::Search));
    out.put(CLOSE, button("minecraft:barrier", "§cClose"), Some(Act::Close));
}

/// The page before and the one after, of so many.
fn turns(at: usize, of: usize, page: impl Fn(usize) -> Page) -> [Option<Page>; 2] {
    [at.checked_sub(1).map(&page), (at + 1 < of).then(|| page(at + 1))]
}

/// `ways` are the recipes of an item's page. `takes`: the player may take items out.
pub fn show(index: &Index, page: &Page, ways: &[Way], takes: bool) -> Shown {
    let mut out = Shown::default();
    let list = |out: &mut Shown, title: &str, ids: Vec<&str>, at: usize, page: &dyn Fn(usize) -> Page| {
        let of = pages(ids.len());
        let at = at.min(of - 1);
        for (slot, id) in ids.iter().skip(at * PER_PAGE).take(PER_PAGE).enumerate() {
            out.put(slot as u32, listed(index, id), Some(Act::Open(Page::Item { id: id.to_string(), side: Side::Made, nth: 0 })));
        }
        let about = button("minecraft:book", &format!("§e{title}")).lore(&format!("§7{} item{}", ids.len(), if ids.len() == 1 { "" } else { "s" })).lore(&format!("§7Page {} of {of}", at + 1));
        buttons(out, false, about, turns(at, of, page));
    };
    match page {
        Page::Home => {
            let filled = index.categories.iter().enumerate().filter(|(_, c)| !c.items.is_empty());
            for (slot, (n, c)) in filled.take(PER_PAGE).enumerate() {
                let icon = button(&c.icon, &format!("§e{}", c.name)).lore(&format!("§7{} item{}", c.items.len(), if c.items.len() == 1 { "" } else { "s" }));
                out.put(slot as u32, icon, Some(Act::Open(Page::Category { category: n, page: 0 })));
            }
            let about = button("minecraft:book", "§eCompendium").lore("§7Pick a category, or search.").lore("§7Pick an item for its recipes.");
            buttons(&mut out, true, about, [None, None]);
        }
        Page::Category { category, page } => {
            if let Some(c) = index.categories.get(*category) {
                let ids = c.items.iter().map(|&i| index.entries[i].id.as_str()).collect();
                list(&mut out, &c.name, ids, *page, &|page| Page::Category { category: *category, page });
            }
        }
        Page::Found { text, page } => {
            let ids: Vec<&str> = index.search(text).into_iter().map(|i| index.entries[i].id.as_str()).collect();
            list(&mut out, &format!("Search: {text}"), ids, *page, &|page| Page::Found { text: text.clone(), page });
        }
        Page::Choice { ids, page } => {
            list(&mut out, "Any of these will do", ids.iter().map(String::as_str).collect(), *page, &|page| Page::Choice { ids: ids.clone(), page });
        }
        Page::Item { id, side, nth } => item(&mut out, index, id, *side, *nth, ways, takes),
    }
    out
}

const TOP: u32 = 4;
const TAB_MADE: u32 = 2;
const TAB_USED: u32 = 6;
/// The nine cells of what goes in, where it is made, and the cells of what comes out.
const CELLS: [u32; 9] = [10, 11, 12, 19, 20, 21, 28, 29, 30];
const PLACE: u32 = 23;
const RESULTS: [u32; 9] = [25, 24, 26, 34, 33, 35, 16, 15, 17];
const TAKE_ONE: u32 = 39;
const TAKE_STACK: u32 = 41;

fn item(out: &mut Shown, index: &Index, id: &str, side: Side, nth: usize, ways: &[Way], takes: bool) {
    let nth = nth.min(ways.len().saturating_sub(1));
    let to = |side, nth| Page::Item { id: id.to_string(), side, nth };
    out.put(TOP, listed(index, id), None);
    let tab = |on: bool, item: &str, name: &str| button(item, &format!("{}{name}", if on { "§a" } else { "§f" })).lore(if on { "§7Shown now" } else { "§7Show" });
    out.put(TAB_MADE, tab(side == Side::Made, "minecraft:crafting_table", "How to make it"), Some(Act::Turn(to(Side::Made, 0))));
    out.put(TAB_USED, tab(side == Side::Used, "minecraft:hopper", "What it is used for"), Some(Act::Turn(to(Side::Used, 0))));
    if takes {
        out.put(TAKE_ONE, button("minecraft:chest", "§bTake one"), Some(Act::Take(id.to_string(), 1)));
        let most = index.get(id).map_or(1, |e| e.max_stack);
        if most > 1 {
            out.put(TAKE_STACK, button("minecraft:ender_chest", &format!("§bTake {most}")), Some(Act::Take(id.to_string(), most)));
        }
    }
    let what = if side == Side::Made { "§eHow to make it" } else { "§eWhat it is used for" };
    let about = button("minecraft:book", what);
    match ways.get(nth) {
        None => {
            let none = if side == Side::Made { "§7No recipe makes this" } else { "§7No recipe uses this" };
            out.put(PLACE - 1, button("minecraft:gray_dye", none), None);
            buttons(out, false, about, [None, None]);
        }
        Some(way) => {
            match way {
                Way::Recipe(r) => recipe(out, index, r),
                Way::Machine(m) => machine(out, index, m),
            }
            buttons(out, false, about.lore(&format!("§7Recipe {} of {}", nth + 1, ways.len())), turns(nth, ways.len(), |n| to(side, n)));
        }
    }
}

/// Puts an ingredient in its cell: the first thing that will do, and the others by name.
fn ingredient(out: &mut Shown, index: &Index, slot: u32, any: &[ItemStack]) {
    let Some(first) = any.first() else { return };
    let mut ids: Vec<String> = any.iter().map(|s| s.id.clone()).collect();
    ids.dedup();
    let mut s = first.clone();
    if ids.len() > 1 {
        s = s.lore("§7Any of these will do:");
        for id in ids.iter().take(6) {
            s = s.lore(&format!("§8- {}", name_of(index, id)));
        }
        if ids.len() > 6 {
            s = s.lore(&format!("§8and {} more", ids.len() - 6));
        }
    }
    let page = if ids.len() > 1 { Page::Choice { ids, page: 0 } } else { Page::Item { id: first.id.clone(), side: Side::Made, nth: 0 } };
    out.put(slot, s, Some(Act::Open(page)));
}

fn result(out: &mut Shown, slot: u32, s: ItemStack) {
    let page = Page::Item { id: s.id.clone(), side: Side::Made, nth: 0 };
    out.put(slot, s, Some(Act::Open(page)));
}

fn recipe(out: &mut Shown, index: &Index, r: &RecipeInfo) {
    let (icon, name) = place(r.place);
    let mut at = button(icon, &format!("§f{name}"));
    let cells: Vec<u32> = match (r.width, r.place) {
        (Some(w), _) => (0..r.ingredients.len()).filter_map(|i| CELLS.get(i / w.max(1) as usize * 3 + i % w.max(1) as usize).copied()).collect(),
        (None, RecipePlace::Crafting) => {
            at = at.lore("§7The order does not matter");
            CELLS.to_vec()
        }
        (None, RecipePlace::SmithingTable) => CELLS[3..6].to_vec(),
        (None, RecipePlace::BrewingStand) => vec![CELLS[4], CELLS[1]],
        _ => vec![CELLS[4]],
    };
    if r.cook_ticks > 0 {
        at = at.lore(&format!("§7Takes {} seconds", r.cook_ticks as f32 / 20.0));
    }
    for (slot, any) in cells.into_iter().zip(&r.ingredients) {
        ingredient(out, index, slot, any);
    }
    out.put(PLACE, at, None);
    result(out, RESULTS[0], r.makes.clone());
}

fn machine(out: &mut Shown, index: &Index, m: &Made) {
    let stacks = |t: &Thing| t.ids.iter().map(|id| ItemStack::new(id, t.count)).collect::<Vec<_>>();
    // (A single ingredient lies in the middle.)
    let cells = if m.takes.len() == 1 { &CELLS[4..5] } else { &CELLS[..] };
    for (slot, t) in cells.iter().zip(&m.takes) {
        ingredient(out, index, *slot, &stacks(t));
    }
    let mut at = button(&m.icon, &format!("§f{}", m.machine));
    if !m.note.is_empty() {
        at = at.lore(&format!("§7{}", m.note));
    }
    out.put(PLACE, at, Some(Act::Open(Page::Item { id: m.icon.clone(), side: Side::Made, nth: 0 })));
    for (slot, t) in RESULTS.iter().zip(&m.makes) {
        let s = stacks(t).swap_remove(0);
        let s = match t.chance {
            Some(c) => s.lore(&format!("§7{c}% chance")),
            None => s,
        };
        result(out, *slot, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::index;

    fn act(s: &Shown, slot: u32) -> Option<&Act> {
        s.slots.get(&slot)?.1.as_ref()
    }

    fn shaped(width: u8, cells: &[&[&str]]) -> Way {
        let ingredients = cells.iter().map(|any| any.iter().map(|id| ItemStack::new(id, 1)).collect()).collect();
        Way::Recipe(RecipeInfo { id: "x:y".into(), place: RecipePlace::Crafting, width: Some(width), ingredients, makes: ItemStack::new("minecraft:stick", 4), cook_ticks: 0 })
    }

    #[test]
    fn home_leads_to_the_categories() {
        let s = show(&index(), &Page::Home, &[], false);
        // (Two of the game's are empty in the test.)
        assert_eq!(s.slots.keys().filter(|&&k| k < 45).count(), 4);
        assert_eq!(act(&s, 2), Some(&Act::Open(Page::Category { category: 4, page: 0 })));
        assert!(act(&s, BACK).is_none() && act(&s, ABOUT).is_none());
        assert_eq!(act(&s, SEARCH), Some(&Act::Search));
    }

    #[test]
    fn long_lists_have_pages() {
        let ids: Vec<String> = (0..100).map(|i| format!("a:{i}")).collect();
        let at = |page| show(&index(), &Page::Choice { ids: ids.clone(), page }, &[], false);
        let (first, last) = (at(0), at(2));
        assert_eq!(first.slots.keys().filter(|&&k| k < 45).count(), 45);
        assert!(act(&first, PREVIOUS).is_none());
        assert_eq!(act(&first, ABOUT), Some(&Act::Home));
        assert!(matches!(act(&first, NEXT), Some(Act::Turn(Page::Choice { page: 1, .. }))));
        assert_eq!(last.slots.keys().filter(|&&k| k < 45).count(), 10);
        assert!(act(&last, NEXT).is_none() && act(&last, PREVIOUS).is_some());
        // (A page past the end is the last one.)
        assert_eq!(at(9).slots.len(), last.slots.len());
    }

    #[test]
    fn recipes_keep_their_shape() {
        let page = Page::Item { id: "minecraft:stick".into(), side: Side::Made, nth: 0 };
        let ways = [shaped(1, &[&["minecraft:oak_planks", "minecraft:birch_planks"], &["minecraft:oak_planks"]]), shaped(2, &[&["a:b"], &[], &[], &["a:c"]])];
        let s = show(&index(), &page, &ways, false);
        // One above the other, and the one with a choice leads to the choice.
        assert!(matches!(act(&s, 10), Some(Act::Open(Page::Choice { ids, .. })) if ids.len() == 2));
        assert_eq!(act(&s, 19), Some(&Act::Open(Page::Item { id: "minecraft:oak_planks".into(), side: Side::Made, nth: 0 })));
        assert!(!s.slots.contains_key(&11));
        assert_eq!(s.slots[&25].0.count, 4);
        assert_eq!(act(&s, NEXT), Some(&Act::Turn(Page::Item { id: "minecraft:stick".into(), side: Side::Made, nth: 1 })));
        assert!(act(&s, TAKE_ONE).is_none());
        let second = Page::Item { id: "minecraft:stick".into(), side: Side::Made, nth: 1 };
        let s = show(&index(), &second, &ways, true);
        assert!(s.slots.contains_key(&10) && s.slots.contains_key(&20) && !s.slots.contains_key(&11) && !s.slots.contains_key(&19));
        assert_eq!(act(&s, TAKE_STACK), Some(&Act::Take("minecraft:stick".into(), 64)));
    }

    #[test]
    fn machines_show_what_comes_out() {
        let m = crate::machines::read("Millstone\tcreate:millstone\tcreate:flour*2 minecraft:wheat_seeds@25\tminecraft:wheat").unwrap();
        let s = show(&index(), &Page::Item { id: "create:flour".into(), side: Side::Made, nth: 0 }, &[Way::Machine(m)], false);
        assert_eq!(s.slots[&20].0.id, "minecraft:wheat");
        assert_eq!((s.slots[&25].0.count, s.slots[&24].0.lore.as_slice()), (2, &["§725% chance".to_string()][..]));
        assert_eq!(s.slots[&PLACE].0.name.as_deref(), Some("§fMillstone"));
    }
}
