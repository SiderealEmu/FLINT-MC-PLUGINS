//! `/advancements`: what there is to achieve, in tabs as the game has them. Java has a screen for
//! this (the L key), Bedrock has none for what a server adds.

use crate::screens::{Act, At, Draft, Shown, icon, picture};
use flint_plugin::Advancement;
use flint_plugin::prelude::*;
use panels::{Body, Card, Tone};
use std::collections::HashMap;

/// An advancement, and how far a player is with it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub is: Advancement,
    pub done: bool,
    /// The steps the player has.
    pub has: Vec<String>,
}

impl Entry {
    /// How much of it is done. None: it has only one step.
    fn part(&self) -> Option<(usize, usize)> {
        Some((self.has.len(), self.is.criteria.len())).filter(|(_, all)| *all > 1 && !self.done)
    }
}

/// All advancements for one player.
pub struct Book {
    all: Vec<Entry>,
    /// Those that follow on each, and the first ones under nothing.
    below: HashMap<Option<String>, Vec<usize>>,
}

/// The plugin an advancement is from.
fn plugin(id: &str) -> &str {
    id.split(':').next().unwrap_or(id)
}

/// `walk_one_day` as words.
fn words(step: &str) -> String {
    let word = step
        .rsplit([':', '/'])
        .next()
        .unwrap_or(step)
        .replace('_', " ");
    let mut c = word.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn tab_picture(root: &str) -> String {
    if plugin(root) == "minecraft" {
        icon("star")
    } else {
        picture(plugin(root))
    }
}

impl Book {
    pub fn of(p: &Player) -> Book {
        Book::new(
            server::advancements()
                .into_iter()
                .map(|is| {
                    let far = p.advancement(&is.id).ok();
                    Entry {
                        done: far.as_ref().is_some_and(|f| f.done),
                        has: far.map(|f| f.has).unwrap_or_default(),
                        is,
                    }
                })
                .collect(),
        )
    }

    fn new(mut all: Vec<Entry>) -> Book {
        all.sort_by(|a, b| a.is.id.cmp(&b.is.id));
        let mut below: HashMap<Option<String>, Vec<usize>> = HashMap::new();
        for (n, e) in all.iter().enumerate() {
            below.entry(e.is.parent.clone()).or_default().push(n);
        }
        Book { all, below }
    }

    fn under(&self, id: &str) -> &[usize] {
        self.below
            .get(&Some(id.to_string()))
            .map_or(&[], Vec::as_slice)
    }

    /// The first of each tab, the plugins' before the game's own.
    fn tabs(&self) -> Vec<&Entry> {
        let mut tabs: Vec<&Entry> = self
            .below
            .get(&None)
            .into_iter()
            .flatten()
            .map(|n| &self.all[*n])
            .collect();
        tabs.sort_by_key(|e| (plugin(&e.is.id) == "minecraft", e.is.title.to_lowercase()));
        tabs
    }

    /// A tab's advancements, each followed by those that follow on it, and whether the player
    /// may see it. That is as in the game's own screen: what they have and the way to it, and
    /// up to two steps further, but nothing hidden.
    fn tab(&self, root: &str) -> Vec<(&Entry, bool)> {
        let mut out = Vec::new();
        if let Some(n) = self
            .below
            .get(&None)
            .and_then(|r| r.iter().find(|n| self.all[**n].is.id == root))
        {
            self.walk(*n, 3, &mut out);
        }
        out
    }

    /// `since`: how many steps ago the last one the player has was. True: they have one of these.
    fn walk<'a>(&'a self, n: usize, since: usize, out: &mut Vec<(&'a Entry, bool)>) -> bool {
        let e = &self.all[n];
        let since = match (e.done, e.is.hidden) {
            (true, _) => 0,
            (_, true) => 3,
            _ => since + 1,
        };
        let here = out.len();
        out.push((e, since <= 2));
        let mut any = e.done;
        for child in self.under(&e.is.id) {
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
            (
                tab.iter().skip(1).filter(|e| e.0.done).count(),
                tab.len() - 1,
            )
        };
        let tabs: Vec<_> = self
            .tabs()
            .into_iter()
            .map(|e| (e, count(&e.is.id)))
            .filter(|(_, (_, all))| *all > 0)
            .collect();
        d.panel.right = format!(
            "§f{}/{}",
            tabs.iter().map(|t| t.1.0).sum::<usize>(),
            tabs.iter().map(|t| t.1.1).sum::<usize>()
        );
        d.row = tabs
            .iter()
            .position(|(e, _)| e.is.id == turned_to)
            .unwrap_or(0);
        for (e, (done, all)) in tabs {
            let card = Card::new(&tab_picture(&e.is.id), &e.is.title)
                .value(&format!("§7{done} of {all}"))
                .bar(done as f32 / all as f32);
            let card = card
                .about(&format!("§7{}", e.is.description))
                .tone(if done == all { Tone::Green } else { Tone::Grey });
            d.row(card, Act::Go(At::Tab(e.is.id.clone(), String::new())));
        }
        d.button(Card::new(&icon("home"), "Main menu"), Act::Go(At::Menu));
        d.done()
    }

    fn list(&self, root: &str, turned_to: &str) -> Option<Shown> {
        let tab = self.tab(root);
        let (first, rest) = tab.split_first()?;
        let (seen, unseen): (Vec<&(&Entry, bool)>, Vec<_>) = rest.iter().partition(|e| e.1);
        let note = match unseen.len() {
            0 => format!("§7{}", first.0.is.description),
            1 => "§7One more shows up later".to_string(),
            n => format!("§7{n} more show up later"),
        };
        let mut d = Draft::rows(&first.0.is.title.to_uppercase(), &note);
        d.panel.right = format!(
            "§f{}/{}",
            rest.iter().filter(|e| e.0.done).count(),
            rest.len()
        );
        d.row = seen
            .iter()
            .position(|e| e.0.is.id == turned_to)
            .unwrap_or(0);
        for (e, _) in seen {
            let card = Card::new(&icon(if e.done { "star" } else { "lock" }), &e.is.title)
                .value(&format!("§7{}", e.is.description));
            let card = match e.part() {
                Some((has, all)) => card.bar(has as f32 / all as f32),
                None => card,
            };
            d.row(
                card.tone(if e.done { Tone::Green } else { Tone::Grey }),
                Act::Go(At::Advancement(root.into(), e.is.id.clone())),
            );
        }
        d.back(At::Advancements(root.into()));
        Some(d.done())
    }

    fn one(&self, root: &str, id: &str) -> Option<Shown> {
        let e = self
            .tab(root)
            .into_iter()
            .find(|e| e.1 && e.0.is.id == id)?
            .0;
        let mut d = Draft::new(&e.is.title.to_uppercase(), Body::Text(String::new()));
        d.say(&e.is.description);
        d.say(if e.done {
            "§aYou have done this.§r"
        } else {
            "§7Not done yet.§r"
        });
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
pub fn tell(p: &Player, id: &str, title: &str) {
    if p.edition != Edition::Bedrock || plugin(id) == "minecraft" || id.contains(":found/") {
        return;
    }
    if server::advancements()
        .iter()
        .any(|a| a.id == id && a.parent.is_some())
    {
        let _ = p.show_toast(&Toast::new("§eAdvancement made!").message(title));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, parent: &str, done: bool, hidden: bool, steps: usize) -> Entry {
        let is = Advancement {
            id: id.into(),
            title: words(id),
            description: "Do it".into(),
            parent: Some(parent.to_string()).filter(|p| !p.is_empty()),
            criteria: (0..steps).map(|n| format!("minecraft:step_{n}")).collect(),
            hidden,
        };
        Entry {
            is,
            done,
            has: if done || steps > 1 {
                vec!["minecraft:step_0".into()]
            } else {
                Vec::new()
            },
        }
    }

    fn book() -> Book {
        Book::new(vec![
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
        ])
    }

    #[test]
    fn players_see_what_the_game_would_show() {
        let b = book();
        let seen: Vec<&str> = b
            .tab("a:root")
            .into_iter()
            .filter(|e| e.1)
            .map(|e| e.0.is.id.as_str())
            .collect();
        assert_eq!(
            seen,
            [
                "a:root",
                "a:found/way",
                "a:found/way/end",
                "a:one",
                "a:one_b"
            ]
        );
        assert!(
            b.tab("minecraft:end/root").iter().all(|e| !e.1),
            "a tab nobody has begun"
        );
    }

    #[test]
    fn the_pages_lead_to_each_other() {
        let b = book();
        let top = b.show(&At::Advancements(String::new()));
        let Body::Rows(rows) = &top.panel.body else {
            panic!("no list")
        };
        assert_eq!(
            rows.iter().map(|r| r.value.as_str()).collect::<Vec<_>>(),
            ["§71 of 7", "§70 of 1"]
        );
        assert_eq!(top.panel.right, "§f1/8");
        let Act::Go(at) = &top.acts[0].1 else {
            panic!("no page")
        };
        let tab = b.show(at);
        assert_eq!(
            (tab.panel.title.as_str(), tab.panel.note.as_str()),
            ("§6ROOT", "§73 more show up later")
        );
        let one = b.show(&At::Advancement("a:root".into(), "a:one".into()));
        let Body::Text(text) = &one.panel.body else {
            panic!("no text")
        };
        assert!(
            text.contains("1 of 3 steps") && text.contains("- Step 0") && !text.contains("Step 1"),
            "{text}"
        );
        assert_eq!(
            one.acts[0].1,
            Act::Go(At::Tab("a:root".into(), "a:one".into()))
        );
        assert_eq!(
            b.show(
                one.acts
                    .first()
                    .map(|a| if let Act::Go(at) = &a.1 { at } else { panic!() })
                    .unwrap()
            )
            .row,
            2
        );
        // What a player may not see yet is not shown to whoever asks for it either.
        assert_eq!(
            b.show(&At::Advancement("a:root".into(), "a:secret".into()))
                .panel
                .title,
            "§6ADVANCEMENTS"
        );
    }
}
