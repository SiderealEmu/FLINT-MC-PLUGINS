//! The field notes: who has met which animal, and a page for each.

use crate::land;
use crate::species::*;
use crate::species::Rarity;
use crate::world::did;
use flint_plugin::prelude::*;
use flint_plugin::storage;
use panels::{Body, Card, Panel, Panels, Press, Tone};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

thread_local! {
    /// What players who are here have met, read once.
    static MET: RefCell<HashMap<String, HashSet<String>>> = RefCell::default();
}

fn key(uuid: &str) -> String {
    format!("met/{uuid}")
}

fn met<T>(uuid: &str, f: impl FnOnce(&mut HashSet<String>) -> T) -> T {
    MET.with_borrow_mut(|all| f(all.entry(uuid.to_string()).or_insert_with(|| storage::get(&key(uuid)).map(|t| t.split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect()).unwrap_or_default())))
}

/// A player met this one. The first time it goes into the notes.
pub fn saw(p: &Player, sp: &Species) {
    let all = met(&p.uuid, |m| m.insert(sp.id.to_string()).then(|| m.iter().map(String::as_str).collect::<Vec<_>>().join(" ")));
    let Some(all) = all else { return };
    if let Err(e) = storage::set(&key(&p.uuid), all) {
        flint_plugin::warn!("the field notes of {} can't be kept: {e}", p.name);
    }
    server::give_experience(p.id, if sp.is_myth() { 30 } else { 5 });
    p.play_sound("minecraft:item.book.page_turn");
    p.send_action_bar(&format!("§6Logged in Field Notes: §e{}", sp.name));
    feats::give(p, "wilderkin:met");
    if sp.rarity == Rarity::Myth {
        feats::step(p, "wilderkin:legends", sp.id);
        did(&p.uuid, "legend");
    } else if !sp.is_myth() {
        feats::step(p, "wilderkin:every", sp.id);
    }
    did(&p.uuid, "met");
}

pub fn has(uuid: &str, id: &str) -> bool {
    met(uuid, |m| m.contains(id))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    List(usize),
    /// One animal by its number, and the list it was opened from.
    One(usize, usize),
}

/// The five lists: a picture, a name, and the first and last of them in the table.
const LISTS: [(&str, &str, &str, &str); 5] = [
    ("wilderkin:tree", "Woodlands", "doe", "lynx"),
    ("wilderkin:sun", "Savanna & Jungle", "zebra", "iguana"),
    ("wilderkin:snow", "Desert & Peaks", "coyote", "walrus"),
    ("wilderkin:bird", "Birds", "robin", "roadrun"),
    ("wilderkin:horn", "Legends", "unicorn", "voidmoth"),
];

fn list(n: usize) -> std::ops::RangeInclusive<usize> {
    let at = |id: &str| SPECIES.iter().position(|s| s.id == id).expect("it is in the table");
    at(LISTS[n].2)..=at(LISTS[n].3)
}

#[derive(Default)]
pub struct Notes {
    pub panels: Panels,
    open: HashMap<i32, Page>,
}

impl Notes {
    pub fn begin(&mut self, p: &Player) {
        self.show(p, Page::List(0));
    }

    /// The page of one animal, for whoever holds the notes out to it.
    pub fn about(&mut self, p: &Player, sp: &Species) {
        let n = sp.number();
        self.show(p, Page::One(n, (0..LISTS.len()).find(|l| list(*l).contains(&n)).unwrap_or(0)));
    }

    fn show(&mut self, p: &Player, page: Page) {
        let mut panel = match page {
            Page::List(n) => {
                let cards = SPECIES[list(n)].iter().map(|s| Some(card(p, s))).collect();
                let mut panel = Panel::new("Field Notes", Body::Cards(cards));
                panel.right = format!("{} of {}", met(&p.uuid, |m| m.len()), SPECIES.len());
                panel.tabs = LISTS.iter().enumerate().map(|(i, t)| Card::new(t.0, t.1).tone(if i == n { Tone::Gold } else { Tone::Grey })).collect();
                panel
            }
            Page::One(n, from) => {
                let mut panel = Panel::new("Field Notes", Body::Text(words(&SPECIES[n])));
                panel.foot = vec![Some(Card::new("flint_panels:left", "Back").about(LISTS[from].1))];
                panel
            }
        };
        if let Page::List(4) = page {
            panel.note = "Rare creatures whispered of in old tales.".into();
        }
        match self.panels.show(p, panel) {
            Ok(()) => _ = self.open.insert(p.id, page),
            Err(e) => flint_plugin::warn!("the field notes can't be shown: {e}"),
        }
    }

    pub fn pressed(&mut self, p: &Player, press: Press) {
        let Some(page) = self.open.remove(&p.id) else { return };
        let next = match (press, page) {
            (Press::Closed, _) => return self.panels.close(p),
            (Press::Tab(n), _) if n < LISTS.len() => Page::List(n),
            (Press::Foot(0), Page::One(_, from)) => Page::List(from),
            (Press::Card(k), Page::List(n)) => match list(n).nth(k) {
                Some(i) if has(&p.uuid, SPECIES[i].id) => Page::One(i, n),
                _ => page,
            },
            _ => page,
        };
        self.show(p, next);
    }

    pub fn forget(&mut self, p: &Player) {
        self.panels.forget(p.id);
        self.open.remove(&p.id);
        MET.with_borrow_mut(|all| all.remove(&p.uuid));
    }
}

fn card(p: &Player, s: &Species) -> Card {
    if has(&p.uuid, s.id) {
        return Card::new("wilderkin:paw", s.name).item(&format!("wilderkin:{}_spawn_egg", s.id)).picture(&format!("items/wilderkin/{}_spawn_egg", s.id)).tone(Tone::Green).about(&format!("§7Habitat: §f{}", land::names(s.lands))).about("§eClick for details");
    }
    let c = Card::new("wilderkin:paw", if s.is_myth() { "???" } else { s.name }).tone(Tone::Dark).about("§8Undiscovered");
    if s.is_myth() { c } else { c.about(&format!("§7Found in: §f{}", land::names(s.lands))) }
}

/// All there is to know of one.
fn words(s: &Species) -> String {
    let mut lines = vec![format!("§l{}§r", s.name), String::new(), s.about.to_string(), String::new()];
    lines.push(format!("Habitat: {}{}", land::names(s.lands), if s.is(BANK) { ", near water" } else { "" }));
    let mut met = s.rarity.name().to_string();
    match s.when {
        When::Day => met += ", active by day",
        When::Night => met += ", nocturnal",
        When::Always => {}
    }
    if s.is(NO_WINTER) {
        met += ", absent in winter";
    }
    lines.push(format!("Sightings: {met}"));
    lines.push(format!(
        "Temperament: {}",
        match s.nature {
            Nature::Calm => "docile",
            Nature::Shy(_) => "skittish; sneak or hold food to approach",
            Nature::Bold => "peaceful unless provoked",
            Nature::Proud(_) => "territorial; warns intruders before charging",
            Nature::Hunter(_, When::Night) => "nocturnal predator; deterred by fire and torches",
            Nature::Hunter(..) => "predator; deterred by fire and torches",
        }
    ));
    lines.push(format!("Diet: {}", s.diet.name()));
    lines.push(format!("Taming: {} feedings (Animal Treats count double)", s.meals()));
    lines.push(String::new());
    lines.push("§lCompanion Traits§r".into());
    let mut can: Vec<String> = Vec::new();
    if s.is(RIDES) {
        can.push(if s.is(SOARS) { "can be ridden and flies (hold Jump)".into() } else { "can be ridden with a saddle".into() });
    }
    if s.is(MILK) {
        can.push("produces milk".into());
    }
    if s.guards() {
        can.push("defends you in combat".into());
    }
    if s.is(SMALL) {
        can.push("fits in a carrying basket".into());
    }
    if s.coat.is_some() {
        can.push("can be brushed for materials".into());
    }
    can.push(format!("performs a trick for a stick ({})", s.trick.replace('_', " ")));
    can.push("occasionally brings gifts".into());
    let all = can.join(", ");
    lines.push(all[..1].to_uppercase() + &all[1..] + ".");
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_animal_is_on_one_page() {
        let on: Vec<usize> = (0..LISTS.len()).flat_map(list).collect();
        assert_eq!(on, (0..SPECIES.len()).collect::<Vec<_>>());
        for n in 0..LISTS.len() {
            assert!(list(n).count() <= panels::CARDS, "{}", LISTS[n].1);
        }
        for s in SPECIES {
            assert!(words(s).len() < 2000);
        }
    }
}
