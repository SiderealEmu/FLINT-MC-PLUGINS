//! Every item there is, by category, and the search.

use crate::groups;
use flint_plugin::{CreativeTab, ItemInfo};
use panels::CARDS;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// A category with more items than this is shown by its groups first.
const MANY: usize = 48;

/// How many searches are remembered.
const SEARCHES: usize = 64;

/// A group's name, and its items as places in `Index::entries`.
pub type Group = (&'static str, Vec<usize>);

/// One item of the book.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub max_stack: u8,
    /// Its picture for a card, empty for an item nobody made a list entry for.
    pub picture: &'static str,
    /// Its category (an index into `Index::categories`); none for what is in no tab of the
    /// creative inventory, which the book does not list.
    pub category: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub name: String,
    /// The item that stands for it.
    pub icon: String,
    /// Its items, as places in `Index::entries`.
    pub items: Vec<usize>,
    /// What `Index::groups` found when it was first asked.
    groups: OnceCell<Vec<Group>>,
}

impl Category {
    fn new(name: String, icon: String) -> Category {
        Category { name, icon, items: Vec::new(), groups: OnceCell::new() }
    }
}

#[derive(Debug, Default)]
pub struct Index {
    pub entries: Vec<Entry>,
    pub categories: Vec<Category>,
    /// Where each id is in `entries`.
    places: HashMap<String, usize>,
    /// What a search looks through, in small letters: a line for each item in the book, with its
    /// name, its id and its category's name. One long text is much quicker to search than many.
    text: String,
    lines: Vec<Line>,
    /// The last searches and what they found: the pages of a list all ask for it again, and many
    /// players look for the same things.
    searched: RefCell<HashMap<String, Rc<[usize]>>>,
}

/// A line of `Index::text`.
#[derive(Debug)]
struct Line {
    start: usize,
    /// Where the name ends that it begins with.
    name_end: usize,
    /// Its item's place in `Index::entries`.
    entry: usize,
}

/// The game's own categories, with the item that stands for each.
const VANILLA: [(CreativeTab, &str, &str); 4] = [
    (CreativeTab::Construction, "Building Blocks", "minecraft:bricks"),
    (CreativeTab::Nature, "Nature", "minecraft:grass_block"),
    (CreativeTab::Equipment, "Equipment", "minecraft:iron_sword"),
    (CreativeTab::Items, "Items", "minecraft:lantern"),
];

/// A name for a plugin that gives none but its id: "Warp Gates" for `warp-gates`.
fn spelled(id: &str) -> String {
    let mut out = String::new();
    for word in id.split(['-', '_']).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        let mut letters = word.chars();
        out.extend(letters.next().into_iter().flat_map(char::to_uppercase));
        out.push_str(letters.as_str());
    }
    out
}

impl Index {
    /// `plugins`: the id and the name of each plugin.
    pub fn new(items: Vec<ItemInfo>, plugins: &[(String, String)]) -> Index {
        // Where each item's picture is in the game's packs, for Bedrock (`tools/gen_item_pictures.py`).
        let pictures: HashMap<&str, &'static str> = include_str!("../assets/pictures.txt").lines().filter_map(|l| l.split_once(' ')).collect();
        let mut out = Index::default();
        for (_, name, icon) in VANILLA {
            out.categories.push(Category::new(name.into(), icon.into()));
        }
        let mut of_plugin: Vec<(String, usize)> = Vec::new();
        for it in items {
            let space = it.id.split(':').next().unwrap_or_default();
            let category = if space == "minecraft" {
                it.tab.and_then(|tab| VANILLA.iter().position(|v| v.0 == tab))
            } else if let Some((_, at)) = of_plugin.iter().find(|(p, _)| p == space) {
                Some(*at)
            } else {
                let name = plugins.iter().find(|(id, name)| id == space && name != id).map(|(_, name)| name.clone());
                out.categories.push(Category::new(name.unwrap_or_else(|| spelled(space)), it.id.clone()));
                of_plugin.push((space.to_string(), out.categories.len() - 1));
                Some(out.categories.len() - 1)
            };
            if let Some(c) = category {
                out.categories[c].items.push(out.entries.len());
                let start = out.text.len();
                out.text += &it.name.to_lowercase();
                out.lines.push(Line { start, name_end: out.text.len(), entry: out.entries.len() });
                out.text += &format!(" {} {}\n", it.id, out.categories[c].name.to_lowercase());
            }
            out.places.entry(it.id.clone()).or_insert(out.entries.len());
            let picture = pictures.get(it.id.as_str()).copied().unwrap_or_default();
            out.entries.push(Entry { id: it.id, name: it.name, max_stack: it.max_stack, picture, category });
        }
        out
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.places.get(id).map(|&i| &self.entries[i])
    }

    /// An item's picture for a card; nothing for an item nobody made a list entry for.
    pub fn picture(&self, id: &str) -> &'static str {
        self.get(id).map_or("", |e| e.picture)
    }

    /// The items in the book that have no picture.
    pub fn without_picture(&self) -> Vec<&str> {
        self.entries.iter().filter(|e| e.category.is_some() && e.picture.is_empty()).map(|e| e.id.as_str()).collect()
    }

    /// The ids of items by their places.
    pub fn ids(&self, places: &[usize]) -> Vec<&str> {
        places.iter().map(|&i| self.entries[i].id.as_str()).collect()
    }

    pub fn name_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.get(id).map_or(id, |e| &e.name)
    }

    /// The name of an item's category.
    pub fn category_of(&self, e: &Entry) -> Option<&str> {
        e.category.map(|c| self.categories[c].name.as_str())
    }

    /// The groups of a category that has many items; none for one that is a single list.
    pub fn groups(&self, category: usize) -> &[Group] {
        let Some(c) = self.categories.get(category).filter(|c| c.items.len() > MANY) else { return &[] };
        c.groups.get_or_init(|| {
            let groups = groups::divide(&self.ids(&c.items), CARDS);
            if groups.len() < 2 {
                return Vec::new();
            }
            groups.into_iter().map(|(name, things)| (name, things.into_iter().map(|n| c.items[n]).collect())).collect()
        })
    }

    /// The items whose name, id or category has every word of the text, the best first: the
    /// name itself, names that start with the text, names with a word that does, names that
    /// have it anywhere, and then what only matches by its id or category.
    pub fn search(&self, text: &str) -> Rc<[usize]> {
        let mut searched = self.searched.borrow_mut();
        if let Some(found) = searched.get(text) {
            return found.clone();
        }
        if searched.len() >= SEARCHES {
            searched.clear();
        }
        let found: Rc<[usize]> = self.look_for(text).into();
        searched.insert(text.to_string(), found.clone());
        found
    }

    fn look_for(&self, text: &str) -> Vec<usize> {
        let text = text.trim().to_lowercase();
        let words: Vec<&str> = text.split_whitespace().collect();
        let Some(longest) = words.iter().max_by_key(|w| w.len()) else { return Vec::new() };
        let mut found: Vec<(u8, usize)> = Vec::new();
        let mut from = 0;
        // From one line with the longest word to the next.
        while let Some(at) = self.text[from..].find(longest) {
            let n = self.lines.partition_point(|l| l.start <= from + at) - 1;
            let Line { start, name_end, entry } = self.lines[n];
            from = self.lines.get(n + 1).map_or(self.text.len(), |l| l.start);
            if !words.iter().all(|w| self.text[start..from].contains(w)) {
                continue;
            }
            let name = &self.text[start..name_end];
            let rank = if name == text {
                0
            } else if name.starts_with(&text) {
                1
            } else if words.iter().all(|w| name.split(' ').any(|n| n.starts_with(w))) {
                2
            } else if words.iter().all(|w| name.contains(w)) {
                3
            } else {
                4
            };
            found.push((rank, entry));
        }
        found.sort();
        found.into_iter().map(|(_, i)| i).collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn index() -> Index {
        let it = |id: &str, name: &str, tab| ItemInfo { id: id.into(), name: name.into(), max_stack: 64, tab, food: None };
        let items = vec![
            it("minecraft:oak_planks", "Oak Planks", Some(CreativeTab::Construction)),
            it("minecraft:stick", "Stick", Some(CreativeTab::Items)),
            it("minecraft:sticky_piston", "Sticky Piston", Some(CreativeTab::Items)),
            it("minecraft:joystick_thing", "Joystick", Some(CreativeTab::Items)),
            it("minecraft:barrier", "Barrier", None),
            it("create:cogwheel", "Cogwheel", Some(CreativeTab::Construction)),
            it("create:wrench", "Wrench", Some(CreativeTab::Items)),
            it("warp-gates:gate", "Gate", Some(CreativeTab::Construction)),
        ];
        Index::new(items, &[("create".into(), "Create".into()), ("warp-gates".into(), "warp-gates".into())])
    }

    #[test]
    fn plugins_have_a_category_each() {
        let i = index();
        let names: Vec<(&str, usize)> = i.categories.iter().map(|c| (c.name.as_str(), c.items.len())).collect();
        assert_eq!(names, [("Building Blocks", 1), ("Nature", 0), ("Equipment", 0), ("Items", 3), ("Create", 2), ("Warp Gates", 1)]);
        assert_eq!(i.categories[4].icon, "create:cogwheel");
        let category = |id: &str| i.category_of(i.get(id).unwrap());
        assert_eq!((category("create:wrench"), category("minecraft:barrier")), (Some("Create"), None));
    }

    #[test]
    fn the_best_match_comes_first() {
        let i = index();
        let found = |t: &str| i.search(t).iter().map(|&n| i.entries[n].name.as_str()).collect::<Vec<_>>();
        assert_eq!(found("stick"), ["Stick", "Sticky Piston", "Joystick"]);
        assert_eq!(found(" PLANKS oak "), ["Oak Planks"]);
        assert_eq!(found("create"), ["Cogwheel", "Wrench"]);
        assert_eq!(found("create wre"), ["Wrench"]);
        assert_eq!(found("minecraft: stick"), ["Stick", "Sticky Piston", "Joystick"]);
        assert_eq!(found("gate"), ["Gate"]);
        // (Not from the end of one item to the start of the next.)
        assert!(found("blocks stick").is_empty() && found("gates\n").len() == 1);
        // (The same again, also after so many others that it was forgotten.)
        for n in 0..SEARCHES {
            assert_eq!(found("gate"), ["Gate"]);
            assert!(found(&format!("nothing {n}")).is_empty());
        }
        assert!(i.searched.borrow().len() <= SEARCHES);
        assert!(found("barrier").is_empty() && found("  ").is_empty() && found("zzz").is_empty());
    }
}
