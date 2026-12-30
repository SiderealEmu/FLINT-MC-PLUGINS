//! The codex, with a page for each circle, and the pouch.

use crate::ID;
use crate::config::Config;
use crate::things::{Charm, ESSENCES, Kind, THINGS, charm_of, essence_of, icon_item, made_of, of, price};
use crate::wearer::{Known, SLOTS};
use panels::{Body, Card, Panel, Tone};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Circle(u8),
    Thing(usize),
    Pouch,
    Essences,
}

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Go(Page),
    Learn(usize),
    /// Take what is in this slot of the pouch out.
    Out(usize),
    /// Put this one of those they carry in.
    In(Charm),
    Nothing,
}

const NUMBERS: [&str; 4] = ["First", "Second", "Third", "Fourth"];

fn icon(name: &str) -> String {
    format!("flint_panels:{name}")
}

fn item(id: &str) -> String {
    format!("{ID}:{id}")
}

/// The tabs at the side: the four circles and the pouch.
fn tabs(known: &Known, page: Page) -> Vec<Card> {
    let here = match page {
        Page::Circle(c) => c as usize - 1,
        Page::Thing(t) => THINGS[t].circle as usize - 1,
        Page::Pouch => 4,
        Page::Essences => 9,
    };
    let open = known.circle() as usize;
    let mut all: Vec<Card> = ["roamer_chestplate", "briar_chestplate", "gale_chestplate", "aegis_chestplate"]
        .into_iter()
        .enumerate()
        .map(|(i, picture)| Card::new(&icon("star"), &format!("{} circle", NUMBERS[i])).item(&item(picture)).tone(if i == here { Tone::Gold } else if i < open { Tone::Grey } else { Tone::Dark }))
        .collect();
    all.push(Card::new(&icon("gear"), "Talismans").item(&item("gatherers_knot")).tone(if here == 4 { Tone::Gold } else { Tone::Grey }));
    all
}

pub fn tab(n: usize) -> Act {
    Act::Go(if n < 4 { Page::Circle(n as u8 + 1) } else { Page::Pouch })
}

fn kind_of(k: Kind) -> &'static str {
    match k {
        Kind::Set(_) => "Armor",
        Kind::Charm(_) => "Talisman",
        Kind::Staff => "Staff",
        Kind::Spell(_) => "Spell",
        Kind::Satchel(_) => "Bag",
    }
}

/// Why something cannot be learnt now, or nothing. `level` is the player's, `essences` how many
/// they carry of the one it takes.
pub fn hindrance(known: &Known, rules: &Config, thing: usize, level: i32, essences: u32) -> Option<String> {
    let t = &THINGS[thing];
    let levels = rules.levels(t.levels);
    if known.knows(thing) {
        return Some("You know this already.".into());
    }
    if !rules.learning.all_circles && t.circle > known.circle() {
        return Some(format!("The {} circle is not open yet.", NUMBERS[t.circle as usize - 1].to_lowercase()));
    }
    if matches!(t.kind, Kind::Spell(_)) && !known.knows(of(Kind::Staff)) {
        return Some("Learn the Runestaff first.".into());
    }
    if t.kind == Kind::Satchel(6) && !known.knows(of(Kind::Satchel(3))) {
        return Some("Learn the Satchel first.".into());
    }
    if level < levels {
        return Some(format!("It takes {levels} levels. You have {level}."));
    }
    if let Kind::Spell(s) = t.kind
        && let Some((e, n)) = price(s)
        && essences < n
    {
        return Some(format!("It takes {n} {e} essence. You have {essences}."));
    }
    None
}

/// What a page shows, and what each of its cards and buttons does.
pub struct Shown {
    pub panel: Panel,
    pub cards: Vec<Act>,
    pub foot: Vec<Act>,
}

pub struct Viewer<'a> {
    pub known: &'a Known,
    pub rules: &'a Config,
    pub level: i32,
    /// How many of an essence they carry, by its name.
    pub essences: &'a dyn Fn(&str) -> u32,
    /// The talismans they carry.
    pub carried: Vec<Charm>,
}

pub fn show(v: &Viewer, page: Page) -> Shown {
    let mut s = match page {
        Page::Circle(c) => circle(v, c),
        Page::Thing(t) => thing(v, t),
        Page::Pouch => pouch(v),
        Page::Essences => essences(v),
    };
    s.panel.tabs = tabs(v.known, page);
    s.panel.right = format!("§7Level {}", v.level);
    s
}

fn circle(v: &Viewer, c: u8) -> Shown {
    let open = v.rules.learning.all_circles || c <= v.known.circle();
    let (mut rows, mut cards) = (Vec::new(), Vec::new());
    if !open {
        for (what, far, done) in v.known.asks(c) {
            rows.push(Card::new(&icon(if done { "star" } else { "lock" }), what).tone(if done { Tone::Green } else { Tone::Red }).value(&far).about(what));
            cards.push(Act::Nothing);
        }
    }
    for (i, t) in THINGS.iter().enumerate().filter(|(_, t)| t.circle == c) {
        let essence = (v.essences)(essence_of(t));
        let (tone, value) = if v.known.knows(i) {
            (Tone::Green, "§aLearnt".to_string())
        } else if !open {
            (Tone::Dark, kind_of(t.kind).to_string())
        } else {
            let ready = hindrance(v.known, v.rules, i, v.level, essence).is_none();
            (if ready { Tone::Gold } else { Tone::Grey }, format!("{}, {} levels", kind_of(t.kind), v.rules.levels(t.levels)))
        };
        rows.push(Card::new(&icon("star"), t.name).item(&icon_item(t)).tone(tone).value(&value).about(t.about));
        cards.push(Act::Go(Page::Thing(i)));
    }
    let mut panel = Panel::new(&format!("§d{} circle", NUMBERS[c as usize - 1]), Body::Rows(rows));
    panel.note = if open { "Pick something to read about it and to learn it" } else { "What opens this circle, and what is in it" }.into();
    panel.foot = vec![Some(Card::new(&icon("info"), "Essences"))];
    Shown { panel, cards, foot: vec![Act::Go(Page::Essences)] }
}

fn thing(v: &Viewer, i: usize) -> Shown {
    let t = &THINGS[i];
    let e = essence_of(t);
    let levels = v.rules.levels(t.levels);
    let mut text = format!("{}\n\n", t.about);
    match t.kind {
        Kind::Spell(s) => {
            let (e, n) = price(s).unwrap_or(("wild", 0));
            text += &format!("To learn it: {levels} levels and {n} {e} essence.\n");
        }
        _ => text += &format!("To learn it: {levels} levels.\nTo make it: {} The recipe book shows how once you know it.\n", made_of(t)),
    }
    if let Some((_, name, from)) = ESSENCES.iter().find(|x| x.0 == e) {
        text += &format!("{name} comes from {from}. You carry {}.\n", (v.essences)(e));
    }
    let hinders = hindrance(v.known, v.rules, i, v.level, (v.essences)(e));
    let knows = v.known.knows(i);
    if let Some(why) = &hinders {
        text += &format!("\n{}{why}", if knows { "§a" } else { "§c" });
    }
    let mut panel = Panel::new(&format!("§d{}", t.name), Body::Text(text));
    let mut foot = vec![Act::Go(Page::Circle(t.circle))];
    panel.foot = vec![Some(Card::new(&icon("left"), "Back"))];
    if hinders.is_none() {
        panel.foot.push(Some(Card::new(&icon("plus"), "Learn").tone(Tone::Gold)));
        foot.push(Act::Learn(i));
    }
    Shown { panel, cards: Vec::new(), foot }
}

fn pouch(v: &Viewer) -> Shown {
    let open = v.known.circle() as usize;
    let open = if v.rules.learning.all_circles { SLOTS } else { open };
    let (mut rows, mut cards) = (Vec::new(), Vec::new());
    for slot in 0..SLOTS {
        let (card, act) = match v.known.pouch[slot] {
            Some(c) => {
                let t = &THINGS[of(Kind::Charm(c))];
                (Card::new(&icon("star"), t.name).item(&icon_item(t)).tone(Tone::Green).value("Worn. Pick it to take it out").about(t.about), Act::Out(slot))
            }
            None if slot < open => (Card::new(&icon("plus"), "Empty place").value("Pick a talisman below"), Act::Nothing),
            None => (Card::new(&icon("lock"), "Closed").tone(Tone::Dark).value(&format!("Opens with the {} circle", NUMBERS[slot].to_lowercase())), Act::Nothing),
        };
        rows.push(card);
        cards.push(act);
    }
    for c in &v.carried {
        let i = of(Kind::Charm(*c));
        let t = &THINGS[i];
        let card = Card::new(&icon("star"), t.name).item(&icon_item(t)).about(t.about);
        let (card, act) = if v.known.knows(i) { (card.tone(Tone::Gold).value("Pick it to wear it"), Act::In(*c)) } else { (card.tone(Tone::Dark).value("Learn it first"), Act::Go(Page::Thing(i))) };
        rows.push(card);
        cards.push(act);
    }
    let mut panel = Panel::new("§dTalismans", Body::Rows(rows));
    panel.note = "They work in the pouch, and stay there when you die".into();
    Shown { panel, cards, foot: Vec::new() }
}

fn essences(v: &Viewer) -> Shown {
    let rows: Vec<Card> = ESSENCES.iter().map(|(id, name, from)| Card::new(&icon("star"), &format!("{name}: {}", (v.essences)(id))).item(&item(&format!("{id}_essence"))).value(&format!("From {from}")).about(&format!("From {from}"))).collect();
    let cards = vec![Act::Nothing; rows.len()];
    let mut panel = Panel::new("§dEssences", Body::Rows(rows));
    panel.note = "Monsters leave them, great ones several".into();
    panel.foot = vec![Some(Card::new(&icon("left"), "Back"))];
    Shown { panel, cards, foot: vec![Act::Go(Page::Circle(1))] }
}

/// The talismans among some items, each kind once and none that is worn already.
pub fn carried<'a>(items: impl Iterator<Item = &'a str>, known: &Known) -> Vec<Charm> {
    let mut all: Vec<Charm> = Vec::new();
    for c in items.filter_map(charm_of) {
        if !all.contains(&c) && !known.wears(c) {
            all.push(c);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::index;

    fn viewer<'a>(known: &'a Known, rules: &'a Config, essences: &'a dyn Fn(&str) -> u32) -> Viewer<'a> {
        Viewer { known, rules, level: 40, essences, carried: vec![Charm::Knot, Charm::Idol] }
    }

    #[test]
    fn every_page_fits_and_every_card_does_something() {
        let rules = Config::default();
        let mut full = Known::default();
        (full.great, full.nether, full.end) = (3, true, true);
        (0..THINGS.len()).for_each(|i| full.learn(i));
        for known in [Known::default(), full] {
            let v = viewer(&known, &rules, &|_| 64);
            let pages = (1..=4).map(Page::Circle).chain((0..THINGS.len()).map(Page::Thing)).chain([Page::Pouch, Page::Essences]);
            for page in pages {
                let s = show(&v, page);
                assert_eq!(panels::too_long(&s.panel), [""; 0], "{page:?}");
                assert!(panels::whole(&s.panel), "{page:?}");
                assert_eq!(s.foot.len(), s.panel.foot.len());
                if let Body::Rows(r) = &s.panel.body {
                    assert_eq!(r.len(), s.cards.len());
                    assert!(r.len() <= 10, "{page:?} is on one page");
                }
            }
        }
    }

    #[test]
    fn learning_has_its_price() {
        let rules = Config::default();
        let mut k = Known::default();
        let at = |id| index(id).unwrap();
        assert!(hindrance(&k, &rules, at("roamer"), 5, 0).is_none());
        assert!(hindrance(&k, &rules, at("roamer"), 4, 0).unwrap().contains("5 levels"));
        assert!(hindrance(&k, &rules, at("mend"), 40, 64).unwrap().contains("second circle"));
        (0..5).for_each(|i| k.learn(i));
        k.nether = true;
        assert!(hindrance(&k, &rules, at("mend"), 40, 64).unwrap().contains("Runestaff"));
        k.learn(at("runestaff"));
        assert!(hindrance(&k, &rules, at("mend"), 40, 2).unwrap().contains("6 wild essence"));
        assert!(hindrance(&k, &rules, at("mend"), 40, 6).is_none());
    }
}
