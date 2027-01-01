//! The log: a page for each chapter, one for each fish, the tackle box and the records.

use crate::ID;
use crate::content::UNKNOWN;
use crate::fish::{CHAPTERS, Chapter, FISH, Fish, Rarity, Style};
use crate::gear::{BAITS, Bait, PARTS, PLACES, Place};
use crate::log::{Choice, GIFTS, Log, Records};
use panels::{Body, Card, Panel, Tone};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Chapter(Chapter),
    Fish(usize),
    Tackle,
    Records,
}

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Go(Page),
    /// Take the part in this place off the rod.
    Off(Place),
    /// Fit this part, which they carry.
    Fit(usize),
    Bait(Choice),
    Nothing,
}

pub struct Shown {
    pub panel: Panel,
    pub cards: Vec<Act>,
    pub foot: Vec<Act>,
}

pub struct Viewer<'a> {
    pub log: &'a Log,
    pub records: &'a Records,
    /// How many of an item they carry.
    pub carries: &'a dyn Fn(&str) -> u32,
}

fn icon(name: &str) -> String {
    format!("flint_panels:{name}")
}

/// A card with an item's picture, on both editions.
fn pictured(item: &str, name: &str) -> Card {
    let picture = match item.split_once(':') {
        Some((ID, id)) => format!("items/{ID}/{id}"),
        _ => match item {
            "minecraft:cod" => "items/fish_raw",
            "minecraft:salmon" => "items/fish_salmon_raw",
            "minecraft:tropical_fish" => "items/fish_clownfish_raw",
            "minecraft:pufferfish" => "items/fish_pufferfish_raw",
            _ => "items/fishing_rod_uncast",
        }
        .to_string(),
    };
    Card::new(&icon("star"), name).item(item).picture(&picture)
}

pub fn length(cm: u16) -> String {
    if cm < 100 { format!("{cm} cm") } else { format!("{:.2} m", cm as f64 / 100.0) }
}

pub fn weight(kg: f64) -> String {
    match kg {
        k if k < 1.0 => format!("{:.0} g", (k * 1000.0).max(1.0)),
        k if k < 10.0 => format!("{k:.1} kg"),
        k => format!("{k:.0} kg"),
    }
}

/// How it fights, in words.
fn fights(s: Style) -> &'static str {
    match s {
        Style::Runner => "long runs",
        Style::Diver => "dives away",
        Style::Leaper => "leaps",
        Style::Sulker => "slow and heavy",
        Style::Dasher => "turns a lot",
    }
}

pub fn tab(n: usize) -> Act {
    CHAPTERS.get(n).map_or(Act::Nothing, |c| Act::Go(Page::Chapter(*c)))
}

fn of_chapter(c: Chapter) -> impl Iterator<Item = (usize, &'static Fish)> {
    FISH.iter().enumerate().filter(move |f| f.1.chapter == c)
}

pub fn show(v: &Viewer, page: Page) -> Shown {
    let mut s = match page {
        Page::Chapter(c) => chapter(v, c),
        Page::Fish(i) => fish(v, i),
        Page::Tackle => tackle(v),
        Page::Records => records(v),
    };
    let here = match page {
        Page::Chapter(c) => Some(c),
        Page::Fish(i) => Some(FISH[i].chapter),
        _ => None,
    };
    s.panel.tabs = CHAPTERS
        .iter()
        .zip(["creel:rainbow_trout", "creel:perch", "creel:snapper", "creel:blue_marlin", "creel:sculk_eel"])
        .map(|(c, item)| pictured(item, c.name()).tone(if here == Some(*c) { Tone::Gold } else { Tone::Grey }))
        .collect();
    s.panel.right = format!("{} of {} kinds", v.log.kinds(), FISH.len());
    s
}

fn chapter(v: &Viewer, c: Chapter) -> Shown {
    let (mut rows, mut cards) = (Vec::new(), Vec::new());
    let mut known = 0;
    for (i, f) in of_chapter(c) {
        let card = match v.log.fish.get(&i) {
            Some(had) => {
                known += 1;
                let trophy = f.is_trophy(had.best);
                let card = pictured(&f.item(), f.name).tone(if trophy { Tone::Gold } else { Tone::Green }).value(&length(had.best)).about(&format!("§7Caught: §f{}", had.count));
                if trophy { card.about("§6Trophy") } else { card }
            }
            None => pictured(UNKNOWN, "???").tone(Tone::Dark).value(f.rarity.name()),
        };
        rows.push(Some(f.places().iter().chain(&f.times()).fold(card, |c, h| c.about(&format!("§7{h}")))));
        cards.push(Act::Go(Page::Fish(i)));
    }
    let mut panel = Panel::new(&format!("{}: {known} of {}", c.name(), rows.len()), Body::Cards(rows));
    panel.foot = vec![Some(Card::new(&icon("gear"), "Tackle")), Some(Card::new(&icon("star"), "Records"))];
    Shown { panel, cards, foot: vec![Act::Go(Page::Tackle), Act::Go(Page::Records)] }
}

fn fish(v: &Viewer, i: usize) -> Shown {
    let f = &FISH[i];
    let had = v.log.fish.get(&i);
    let (place, times) = (f.places().join(". "), f.times());
    let when = if times.is_empty() { "At any time".to_string() } else { times.join(". ") };
    let fight = if f.power > 1 { format!("Strength {} of 10, {}", f.power, fights(f.style)) } else { "None, it is too small".to_string() };
    let mut rows = vec![
        Card::new(&icon("compass"), "Where").item("minecraft:water_bucket").value(&place).about(&place),
        Card::new(&icon("sort"), "When").item("minecraft:clock").value(&when).about(&when),
        pictured(&format!("{ID}:{}", f.bait.id()), "Likes").value(f.bait.name()).about(f.bait.about()),
        pictured("minecraft:fishing_rod", "Fight").value(&fight).about(&fight),
    ];
    if let Some(had) = had {
        let yours = format!("{} caught, best {}, {}", had.count, length(had.best), weight(f.weight(had.best)));
        rows.push(pictured(&f.item(), "Yours").tone(Tone::Green).value(&yours).about(&yours));
        let size = format!("From {} to {}", length(f.size.0), length(f.size.1));
        rows.push(Card::new(&icon("info"), "Length").item("minecraft:spyglass").value(&size).about(&size));
    }
    if let Some((cm, who)) = v.records.of(i) {
        let record = format!("{} by {who}", length(*cm));
        rows.push(Card::new(&icon("star"), "Record here").item("minecraft:gold_ingot").tone(Tone::Gold).value(&record).about(&record));
    }
    let cards = vec![Act::Nothing; rows.len()];
    let name = if had.is_some() { f.name } else { "???" };
    let mut panel = Panel::new(&format!("{name} ({})", f.rarity.name().to_lowercase()), Body::Rows(rows));
    panel.note = if had.is_some() { f.about } else { "You have not caught this one yet" }.into();
    panel.foot = vec![Some(Card::new(&icon("left"), "Back"))];
    Shown { panel, cards, foot: vec![Act::Go(Page::Chapter(f.chapter))] }
}

/// The best part for a place among those they carry.
fn carried(v: &Viewer, place: Place) -> Option<usize> {
    (0..PARTS.len()).rev().find(|i| PARTS[*i].place == place && (v.carries)(&format!("{ID}:{}", PARTS[*i].id)) > 0)
}

/// Ten rows, which is one page.
fn tackle(v: &Viewer) -> Shown {
    let (mut rows, mut cards) = (Vec::new(), Vec::new());
    for place in PLACES {
        let (card, act) = match (v.log.fitted[place as usize], carried(v, place)) {
            (Some(i), _) => {
                let p = &PARTS[i];
                (pictured(&format!("{ID}:{}", p.id), p.name).tone(Tone::Green).value(p.about).about(p.about).about("§ePick it to take it off"), Act::Off(place))
            }
            (None, Some(i)) => {
                let p = &PARTS[i];
                (pictured(&format!("{ID}:{}", p.id), &format!("Fit your {}", p.name)).tone(Tone::Gold).value(p.about).about(p.about), Act::Fit(i))
            }
            (None, None) => {
                let about = match place {
                    Place::Line => "A better line holds more",
                    Place::Reel => "A better reel is faster",
                    Place::Hook => "A better hook slips less",
                };
                (Card::new(&icon("plus"), &format!("No {} fitted", place.name().to_lowercase())).tone(Tone::Dark).value(about).about(about), Act::Nothing)
            }
        };
        rows.push(card);
        cards.push(act);
    }
    let mark = |on: bool| if on { Tone::Green } else { Tone::Grey };
    let (any, none) = (Card::new(&icon("star"), "Any bait").value("The first one you carry"), Card::new(&icon("close"), "No bait").value("You save your bait"));
    match v.log.bait {
        Choice::First => rows.push(any.tone(Tone::Green).about("Takes the first bait you carry").about("§ePick it to fish without bait")),
        Choice::None => rows.push(none.tone(Tone::Green).about("You fish without bait").about("§ePick it to use any bait")),
        Choice::Only(_) => rows.push(any.tone(Tone::Grey).about("Takes the first bait you carry")),
    }
    cards.push(Act::Bait(if v.log.bait == Choice::First { Choice::None } else { Choice::First }));
    for b in BAITS {
        let id = format!("{ID}:{}", b.id());
        let n = (v.carries)(&id);
        rows.push(pictured(&id, &format!("{}: {n}", b.name())).tone(mark(v.log.bait == Choice::Only(b))).value(b.about()).about(b.about()));
        cards.push(Act::Bait(Choice::Only(b)));
    }
    let mut panel = Panel::new("Tackle and bait", Body::Rows(rows));
    panel.note = next_gift(v.log);
    panel.foot = vec![Some(Card::new(&icon("left"), "Back"))];
    Shown { panel, cards, foot: vec![Act::Go(Page::Chapter(Chapter::Rivers))] }
}

/// What more kinds bring.
fn next_gift(log: &Log) -> String {
    match GIFTS.get(log.gifts) {
        Some((n, what)) => {
            let what = PARTS.iter().find(|p| what.ends_with(p.id)).map_or("a fine rod", |p| p.name);
            format!("Your gift for {n} kinds: {what}")
        }
        None => "You have had all the gifts there are".into(),
    }
}

fn records(v: &Viewer) -> Shown {
    let mut all = v.records.all();
    // The rarest first.
    all.sort_by_key(|r| (std::cmp::Reverse(FISH[r.0].rarity), r.0));
    let (mut rows, mut cards) = (Vec::new(), Vec::new());
    for (i, cm, who) in all {
        let f = &FISH[i];
        // (What one has not caught oneself stays a riddle.)
        let known = v.log.fish.contains_key(&i);
        let card = if known { pictured(&f.item(), f.name) } else { pictured(UNKNOWN, "???") };
        let line = format!("{}, {} by {who}", length(cm), weight(f.weight(cm)));
        rows.push(card.tone(if f.rarity == Rarity::Legendary { Tone::Gold } else { Tone::Grey }).value(&line).about(&line));
        cards.push(Act::Go(Page::Fish(i)));
    }
    let empty = rows.is_empty();
    let body = if empty { Body::Text("Nobody has caught anything here yet. The longest of each kind will stand here, with the name of whoever landed it.".into()) } else { Body::Rows(rows) };
    let mut panel = Panel::new("Records of this server", body);
    if !empty {
        panel.note = "The longest of each kind, and who landed it".into();
    }
    panel.foot = vec![Some(Card::new(&icon("left"), "Back"))];
    Shown { panel, cards, foot: vec![Act::Go(Page::Chapter(Chapter::Rivers))] }
}

/// The choice of bait in words.
pub fn bait_words(c: Choice) -> String {
    match c {
        Choice::First => "You use any bait you carry".into(),
        Choice::None => "You fish without bait".into(),
        Choice::Only(b) => format!("You fish with: {}", Bait::name(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::part;

    #[test]
    fn every_page_fits_and_every_card_does_something() {
        let mut full = Log { fitted: [part("silk_line"), part("iron_reel"), None], ..Log::default() };
        let mut records = Records::default();
        for i in 0..FISH.len() {
            full.add(i, FISH[i].size.1);
            records.add(i, FISH[i].size.1, "Sixteen_Letters_");
        }
        for (log, carries) in [(Log::default(), 0), (full, 64)] {
            let v = Viewer { log: &log, records: &records, carries: &|_| carries };
            let pages = CHAPTERS.iter().map(|c| Page::Chapter(*c)).chain((0..FISH.len()).map(Page::Fish)).chain([Page::Tackle, Page::Records]);
            for page in pages {
                let s = show(&v, page);
                assert_eq!(panels::too_long(&s.panel), [""; 0], "{page:?}");
                assert!(panels::whole(&s.panel), "{page:?}");
                assert_eq!(s.foot.len(), s.panel.foot.len());
                let n = match &s.panel.body {
                    Body::Rows(r) => r.len(),
                    Body::Cards(c) => c.len(),
                    _ => 0,
                };
                assert_eq!(n, s.cards.len());
                assert!(n <= 10 || matches!(page, Page::Chapter(_) | Page::Records), "{page:?} is on one page");
            }
        }
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!((length(99), length(180)), ("99 cm".into(), "1.80 m".into()));
        assert_eq!((weight(0.0421), weight(4.26), weight(213.4)), ("42 g".into(), "4.3 kg".into(), "213 kg".into()));
    }
}
