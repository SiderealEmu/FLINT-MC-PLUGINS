//! `/advancements`: what there is to achieve, in tabs as the game has them. Java has a screen for
//! this (the L key), Bedrock has none for what a server adds.

use crate::screens::{Act, At, Draft, Shown, icon, picture};
use flint_plugin::Advancement;
use flint_plugin::prelude::*;
use panels::{Body, Card, Tone};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

/// How long the list of all advancements is good for, in ticks. Only `/reload` changes it.
const GOOD_FOR: u64 = 200;

/// An advancement, and how far a player is with it.
#[derive(Clone, Copy, Debug)]
struct Entry<'a> {
    is: &'a Advancement,
    done: bool,
    /// The steps the player has.
    has: &'a [String],
}

impl Entry<'_> {
    /// How much of it is done. None: it has only one step.
    fn part(&self) -> Option<(usize, usize)> {
        Some((self.has.len(), self.is.criteria.len())).filter(|(_, all)| *all > 1 && !self.done)
    }
}

/// All advancements there are.
pub struct Tree {
    all: Vec<Advancement>,
    /// Those that follow on each, by its place in `all`.
    below: Vec<Vec<usize>>,
    /// The first ones.
    roots: Vec<usize>,
}

/// The plugin an advancement is from.
fn plugin(id: &str) -> &str {
    id.split(':').next().unwrap_or(id)
}

/// `walk_one_day` as words.
fn words(step: &str) -> String {
    let word = step.rsplit([':', '/']).next().unwrap_or(step).replace('_', " ");
    let mut c = word.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn tab_picture(root: &str) -> String {
    if plugin(root) == "minecraft" { icon("star") } else { picture(plugin(root)) }
}

impl Tree {
    fn new(mut all: Vec<Advancement>) -> Tree {
        all.sort_by(|a, b| a.id.cmp(&b.id));
        let place: HashMap<&str, usize> = all.iter().enumerate().map(|(n, a)| (a.id.as_str(), n)).collect();
        let (mut below, mut roots) = (vec![Vec::new(); all.len()], Vec::new());
        for (n, a) in all.iter().enumerate() {
            match &a.parent {
                None => roots.push(n),
                Some(parent) => place.get(parent.as_str()).into_iter().for_each(|p| below[*p].push(n)),
            }
        }
        Tree { all, below, roots }
    }
}

/// The tree as it was read last: the server takes long to tell all of it.
#[derive(Default)]
pub struct Shelf(Option<(u64, Rc<Tree>)>);

impl Shelf {
    pub fn tree(&mut self) -> Rc<Tree> {
        let now = server::current_tick();
        if let Some((read, tree)) = &self.0
            && now.saturating_sub(*read) < GOOD_FOR
        {
            return tree.clone();
        }
        let tree = Rc::new(Tree::new(server::advancements()));
        self.0 = Some((now, tree.clone()));
        tree
    }
}

/// All advancements for one player.
pub struct Book<'a> {
    tree: &'a Tree,
    /// How far the player is with each, asked for once a page needs it.
    far: Vec<OnceCell<(bool, Vec<String>)>>,
    ask: &'a dyn Fn(&str) -> (bool, Vec<String>),
}

/// Whether a player has done an advancement, and the steps they have.
pub fn how_far(p: &Player, id: &str) -> (bool, Vec<String>) {
    p.advancement(id).map(|f| (f.done, f.has)).unwrap_or_default()
}

impl<'a> Book<'a> {
    pub fn new(tree: &'a Tree, ask: &'a dyn Fn(&str) -> (bool, Vec<String>)) -> Book<'a> {
        Book { tree, far: vec![OnceCell::new(); tree.all.len()], ask }
    }

    fn entry(&self, n: usize) -> Entry<'_> {
        let is = &self.tree.all[n];
        let (done, has) = self.far[n].get_or_init(|| (self.ask)(&is.id));
        Entry { is, done: *done, has }
    }

    /// The first of each tab, the plugins' before the game's own.
    fn tabs(&self) -> Vec<&Advancement> {
        let mut tabs: Vec<&Advancement> = self.tree.roots.iter().map(|n| &self.tree.all[*n]).collect();
        tabs.sort_by_cached_key(|a| (plugin(&a.id) == "minecraft", a.title.to_lowercase()));
        tabs
    }

    /// A tab's advancements, each followed by those that follow on it, and whether the player
    /// may see it. That is as in the game's own screen: what they have and the way to it, and
    /// up to two steps further, but nothing hidden.
    fn tab(&self, root: &str) -> Vec<(Entry<'_>, bool)> {
        let mut out = Vec::new();
        if let Some(n) = self.tree.roots.iter().find(|n| self.tree.all[**n].id == root) {
            self.walk(*n, 3, &mut out);
        }
        out
    }

    /// `since`: how many steps ago the last one the player has was. True: they have one of these.
    fn walk<'b>(&'b self, n: usize, since: usize, out: &mut Vec<(Entry<'b>, bool)>) -> bool {
        let e = self.entry(n);
        let since = match (e.done, e.is.hidden) {
            (true, _) => 0,
            (_, true) => 3,
            _ => since + 1,
        };
        let here = out.len();
        out.push((e, since <= 2));
        let mut any = e.done;
        for child in &self.tree.below[n] {
            any |= self.walk(*child, since, out);
        }
        out[here].1 |= any;
        any
    }

    /// The page `at`; one that is gone leads back to the tabs.
    pub fn show(&self, at: &At) -> Shown {
        let shown = match at {
            At::Tab(root, turned_to) => self.list(root, turned_to),
            At::Advancement(root, id) => self.one(root, id),
            _ => None,
        };
        shown.unwrap_or_else(|| self.overview(if let At::Tab(root, _) = at { root } else { "" }))
    }

    fn overview(&self, turned_to: &str) -> Shown {
        let mut d = Draft::rows("ADVANCEMENTS", "§7Pick one to see what there is to do");
        // The first of a tab is there for everybody and does not count.
        let count = |root: &str| {
            let tab = self.tab(root);
            (tab.iter().skip(1).filter(|e| e.0.done).count(), tab.len() - 1)
        };
        let tabs: Vec<_> = self.tabs().into_iter().map(|a| (a, count(&a.id))).filter(|(_, (_, all))| *all > 0).collect();
        d.panel.right = format!("§f{}/{}", tabs.iter().map(|t| t.1.0).sum::<usize>(), tabs.iter().map(|t| t.1.1).sum::<usize>());
        d.row = tabs.iter().position(|(a, _)| a.id == turned_to).unwrap_or(0);
        for (a, (done, all)) in tabs {
            let card = Card::new(&tab_picture(&a.id), &a.title).value(&format!("§7{done} of {all}")).bar(done as f32 / all as f32);
            let card = card.about(&format!("§7{}", a.description)).tone(if done == all { Tone::Green } else { Tone::Grey });
            d.row(card, Act::Go(At::Tab(a.id.clone(), String::new())));
        }
        d.button(Card::new(&icon("home"), "Main menu"), Act::Go(At::Menu));
        d.done()
    }

    fn list(&self, root: &str, turned_to: &str) -> Option<Shown> {
        let tab = self.tab(root);
        let (first, rest) = tab.split_first()?;
        let (seen, unseen): (Vec<&(Entry, bool)>, Vec<_>) = rest.iter().partition(|e| e.1);
        let note = match unseen.len() {
            0 => format!("§7{}", first.0.is.description),
            1 => "§7One more shows up later".to_string(),
            n => format!("§7{n} more show up later"),
        };
        let mut d = Draft::rows(&first.0.is.title.to_uppercase(), &note);
        d.panel.right = format!("§f{}/{}", rest.iter().filter(|e| e.0.done).count(), rest.len());
        d.row = seen.iter().position(|e| e.0.is.id == turned_to).unwrap_or(0);
        for (e, _) in seen {
            let card = Card::new(&icon(if e.done { "star" } else { "lock" }), &e.is.title).value(&format!("§7{}", e.is.description));
            let card = match e.part() {
                Some((has, all)) => card.bar(has as f32 / all as f32),
                None => card,
            };
            d.row(card.tone(if e.done { Tone::Green } else { Tone::Grey }), Act::Go(At::Advancement(root.into(), e.is.id.clone())));
        }
        d.back(At::Advancements(root.into()));
        Some(d.done())
    }

    fn one(&self, root: &str, id: &str) -> Option<Shown> {
        let e = self.tab(root).into_iter().find(|e| e.1 && e.0.is.id == id)?.0;
        let mut d = Draft::new(&e.is.title.to_uppercase(), Body::Text(String::new()));
        d.say(&e.is.description);
        d.say(if e.done { "§aYou have done this.§r" } else { "§7Not done yet.§r" });
        // What is still missing is only counted: finding out is the fun of it.
        if let Some((has, all)) = e.part() {
            let mut lines = vec![format!("§6{has} of {all} steps§r")];
            lines.extend(e.has.iter().map(|s| format!("- {}", words(s))));
            d.say(&lines.join("\n"));
        }
        d.back(At::Tab(root.into(), id.into()));
        Some(d.done())
    }
}

/// Bedrock's game shows nothing when a player gets an advancement of a server, so they get a
/// toast from here. Not for the start of a tab, which everybody has, nor for a place that was
/// found, whose name the plugin itself puts on the screen.
pub fn tell(shelf: &mut Shelf, p: &Player, id: &str, title: &str) {
    if p.edition != Edition::Bedrock || plugin(id) == "minecraft" || id.contains(":found/") {
        return;
    }
    if shelf.tree().all.iter().any(|a| a.id == id && a.parent.is_some()) {
        let _ = p.show_toast(&Toast::new("§eAdvancement made!").message(title));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, parent: &str, done: bool, hidden: bool, steps: usize) -> (Advancement, bool) {
        let is = Advancement {
            id: id.into(),
            title: words(id),
            description: "Do it".into(),
            parent: Some(parent.to_string()).filter(|p| !p.is_empty()),
            criteria: (0..steps).map(|n| format!("minecraft:step_{n}")).collect(),
            hidden,
        };
        (is, done)
    }

    /// Calls `f` with a player's book, and tells what it asked about them.
    fn book(f: impl FnOnce(&Book)) -> Vec<String> {
        let all = vec![
            entry("a:root", "", true, false, 1),
            entry("a:one", "a:root", false, false, 3),
            entry("a:one_b", "a:one", false, false, 1),
            entry("a:one_c", "a:one_b", false, false, 1),
            entry("a:secret", "a:root", false, true, 1),
            entry("a:secret_b", "a:secret", false, false, 1),
            entry("a:found/way", "a:root", false, true, 1),
            entry("a:found/way/end", "a:found/way", true, false, 1),
            entry("minecraft:end/root", "", false, false, 1),
            entry("minecraft:end/kill", "minecraft:end/root", false, false, 1),
        ];
        let asked = std::cell::RefCell::default();
        let ask = |id: &str| {
            let (is, done) = all.iter().find(|a| a.0.id == id).unwrap();
            Vec::push(&mut asked.borrow_mut(), id.to_string());
            (*done, if *done || is.criteria.len() > 1 { vec!["minecraft:step_0".into()] } else { Vec::new() })
        };
        f(&Book::new(&Tree::new(all.iter().map(|a| a.0.clone()).collect()), &ask));
        asked.into_inner()
    }

    #[test]
    fn a_page_asks_only_for_what_it_shows() {
        let mut asked = book(|b| {
            b.show(&At::Tab("a:root".into(), String::new()));
            b.show(&At::Advancement("a:root".into(), "a:one".into()));
        });
        assert!(asked.len() == 8 && asked.iter().all(|id| id.starts_with("a:")), "{asked:?}");
        asked.sort();
        asked.dedup();
        assert_eq!(asked.len(), 8, "and once for each");
    }

    #[test]
    fn players_see_what_the_game_would_show() {
        book(|b| {
            let seen: Vec<&str> = b.tab("a:root").into_iter().filter(|e| e.1).map(|e| e.0.is.id.as_str()).collect();
            assert_eq!(seen, ["a:root", "a:found/way", "a:found/way/end", "a:one", "a:one_b"]);
            assert!(b.tab("minecraft:end/root").iter().all(|e| !e.1), "a tab nobody has begun");
        });
    }

    #[test]
    fn the_pages_lead_to_each_other() {
        book(|b| {
            let top = b.show(&At::Advancements(String::new()));
            let Body::Rows(rows) = &top.panel.body else { panic!("no list") };
            assert_eq!(rows.iter().map(|r| r.value.as_str()).collect::<Vec<_>>(), ["§71 of 7", "§70 of 1"]);
            assert_eq!(top.panel.right, "§f1/8");
            let Act::Go(at) = &top.acts[0].1 else { panic!("no page") };
            let tab = b.show(at);
            assert_eq!((tab.panel.title.as_str(), tab.panel.note.as_str()), ("§6ROOT", "§73 more show up later"));
            let one = b.show(&At::Advancement("a:root".into(), "a:one".into()));
            let Body::Text(text) = &one.panel.body else { panic!("no text") };
            assert!(text.contains("1 of 3 steps") && text.contains("- Step 0") && !text.contains("Step 1"), "{text}");
            assert_eq!(one.acts[0].1, Act::Go(At::Tab("a:root".into(), "a:one".into())));
            assert_eq!(b.show(one.acts.first().map(|a| if let Act::Go(at) = &a.1 { at } else { panic!() }).unwrap()).row, 2);
            // What a player may not see yet is not shown to whoever asks for it either.
            assert_eq!(b.show(&At::Advancement("a:root".into(), "a:secret".into())).panel.title, "§6ADVANCEMENTS");
        });
    }
}
