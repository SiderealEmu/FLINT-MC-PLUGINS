//! A panel laid out: what is in which place of its kind of screen (`tools/panel_layout.py` has the
//! places). Both editions draw it from this.

use crate::java::{Kind, Style, wrap};
use crate::layout::{self, DIAL};
use crate::look::Look;
use crate::{Body, CARDS, Card, FOOT, Opened, Panel, Part, Press, TABS, Tone, plain};
use flint_plugin::Edition;

/// What a click on a place does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Press(Press),
    /// Go to this page of the list.
    Page(usize),
}

pub struct Spot {
    pub card: Card,
    pub hit: Option<Hit>,
}

pub struct Sheet {
    pub kind: &'static Kind,
    pub look: &'static Look,
    pub title: String,
    pub right: String,
    pub note: String,
    /// Words to read, whole, and the lines of them that are shown (Java).
    pub text: String,
    pub lines: Vec<String>,
    /// One for each place, or none.
    pub spots: Vec<Option<Spot>>,
    pub scene: Option<String>,
    /// Stones on the dial: their colour, and where they are from its middle.
    pub dots: Vec<(usize, [i32; 2])>,
}

/// How many cells of a panel are on one page.
pub fn per_page(body: &Body, java: bool) -> usize {
    match body {
        Body::Rows(_) | Body::Wide(_) if java => layout::ROWS.places.len() - TABS - FOOT,
        Body::Text(_) | Body::Scene { .. } => 1,
        Body::Dial(_) => 5,
        _ => CARDS,
    }
}

fn lines_of(kind: &Kind, text: &str) -> Vec<String> {
    let mut lines = kind.text.map_or(Vec::new(), |t| wrap(text, t[2]));
    while lines.last().is_some_and(|l| plain(l).trim().is_empty()) {
        lines.pop();
    }
    lines
}

/// How many pages it has.
pub fn pages(p: &Panel, java: bool) -> usize {
    match &p.body {
        Body::Rows(r) | Body::Wide(r) | Body::Dial(r) => r.len().div_ceil(per_page(&p.body, java)).max(1),
        Body::Text(t) if java => text_pages(&lines_of(&layout::TEXT, t)),
        _ => 1,
    }
}

fn text_pages(lines: &[String]) -> usize {
    lines.len().div_ceil(text_lines(&layout::TEXT)).max(1)
}

fn text_lines(kind: &Kind) -> usize {
    kind.text.map_or(1, |t| t[3] as usize)
}

/// The buttons below, with those that turn the pages of a long list.
pub fn below(p: &Panel, page: usize, of: usize) -> [Option<Spot>; FOOT] {
    let mut foot: [Option<Spot>; FOOT] = std::array::from_fn(|n| p.foot.get(n).cloned().flatten().map(|card| Spot { card, hit: Some(Hit::Press(Press::Foot(n))) }));
    if of > 1 {
        let mut turn = |at: usize, icon: &str, name: &str, to: Option<usize>| {
            // (Where there is nothing to turn to, a button of the page's own keeps its place.)
            let Some(to) = to else { return };
            foot[at] = Some(Spot { card: Card::new(&format!("flint_panels:{icon}"), name).about(&format!("§7Page {} of {of}", page + 1)), hit: Some(Hit::Page(to)) });
        };
        turn(2, "left", "Previous", page.checked_sub(1));
        turn(3, "right", "Next", (page + 1 < of).then_some(page + 1));
    }
    foot
}

fn pressed(card: &Card, press: Press) -> Option<Spot> {
    Some(Spot { card: card.clone(), hit: Some(Hit::Press(press)) })
}

fn word(name: &str, hit: Option<Hit>) -> Option<Spot> {
    Some(Spot { card: Card::new("", name), hit })
}

impl Sheet {
    /// What is on the screen, in the words of a plain form.
    pub fn said(&self) -> String {
        if self.text.is_empty() { self.note.clone() } else { self.text.clone() }
    }

    pub fn new(kind: &'static Kind, look: &'static Look, title: &str) -> Sheet {
        Sheet { kind, look, title: title.into(), right: String::new(), note: String::new(), text: String::new(), lines: Vec::new(), spots: Vec::new(), scene: None, dots: Vec::new() }
    }

    /// A question or a short menu: its buttons are at the lower end.
    pub fn ask(look: &'static Look, title: &str, text: &str, buttons: &[String]) -> Option<Sheet> {
        let mut out = Sheet::new(&layout::ASK, look, title);
        let places = layout::ASK.places.len();
        let rows = buttons.len().div_ceil(2);
        out.text = text.into();
        out.lines = lines_of(out.kind, text);
        // Words have what the buttons leave free.
        let room = 1 + (21 * (places / 2 - rows.min(places / 2)) as i32) / 9;
        if buttons.is_empty() || buttons.len() > places || out.lines.len() as i32 > room {
            return None;
        }
        out.spots = (0..places).map(|_| None).collect();
        for (n, b) in buttons.iter().enumerate() {
            let mut lines = b.lines();
            let card = Card::new("", lines.next().unwrap_or("")).value(lines.next().unwrap_or(""));
            out.spots[places - 2 * rows + n] = Some(Spot { card, hit: Some(Hit::Press(Press::Card(n))) });
        }
        Some(out)
    }
}

/// A panel in its places. `page`: of a long list or text.
pub fn lay(p: &Panel, look: &'static Look, page: usize, edition: Edition) -> Sheet {
    let java = edition == Edition::Java;
    // (Words are broken into lines below, and that tells how many pages there are.)
    let of = if matches!(p.body, Body::Text(_)) { 1 } else { pages(p, java) };
    let mut out = Sheet::new(&layout::CARDS, look, &p.title);
    (out.right, out.note) = (p.right.clone(), p.note.clone());
    let per = per_page(&p.body, java);
    let tabs = |n: usize| -> Vec<Option<Spot>> { (0..n).map(|n| p.tabs.get(n).and_then(|c| pressed(c, Press::Tab(n)))).collect() };
    let cells = |cards: &[Card]| -> Vec<Option<Spot>> { (page * per..(page + 1) * per).map(|n| cards.get(n).and_then(|c| pressed(c, Press::Card(n)))).collect() };
    match &p.body {
        Body::Cards(cards) => {
            out.spots = (0..CARDS).map(|n| cards.get(n)?.as_ref().and_then(|c| pressed(c, Press::Card(n)))).collect();
            out.spots.extend(tabs(TABS));
            out.spots.extend(below(p, page, of));
            out.spots.extend(p.heads[1..].iter().map(|h| if h.is_empty() { None } else { word(h, None) }));
            if out.note.is_empty() {
                out.note = p.heads[0].clone();
            }
        }
        Body::Rows(cards) | Body::Wide(cards) => {
            out.kind = if java { &layout::ROWS } else { &layout::LIST };
            out.spots = cells(cards);
            out.spots.extend(tabs(TABS));
            out.spots.extend(below(p, page, of));
        }
        Body::Text(text) => {
            out.kind = &layout::TEXT;
            out.text = text.clone();
            let most = text_lines(out.kind);
            let lines = lines_of(out.kind, text);
            let of = if java { text_pages(&lines) } else { 1 };
            out.lines = lines.into_iter().skip(page * most).take(most).collect();
            out.spots = tabs(TABS);
            out.spots.extend(below(p, page, 1));
            // (The buttons below are its own, so its pages are turned beside the title.)
            let link = |name: &str, to: Option<usize>| if of > 1 { word(name, to.map(Hit::Page)) } else { None };
            out.spots.push(link("<", page.checked_sub(1)));
            out.spots.push(link(&format!("{}/{of}", page + 1), None));
            out.spots.push(link(">", (page + 1 < of).then_some(page + 1)));
        }
        Body::Scene { name, words, lessons, step } => {
            out.kind = &layout::LESSON;
            out.scene = Some(name.clone());
            out.text = words.clone();
            out.lines = lines_of(out.kind, words).into_iter().take(text_lines(out.kind)).collect();
            if step.1 > 1 {
                out.right = format!("{}/{}", step.0 + 1, step.1);
            }
            // The six around the one that is shown.
            let shown = layout::LESSON.places.iter().filter(|p| p.style == Style::Line).count();
            let at = lessons.iter().position(|l| l.tone == Tone::Gold).unwrap_or(0);
            let first = at.saturating_sub(shown / 2).min(lessons.len().saturating_sub(shown));
            out.spots = (first..first + shown).map(|n| lessons.get(n).and_then(|c| pressed(c, Press::Card(n)))).collect();
            out.spots.extend(below(p, page, 1));
        }
        Body::Dial(stones) => {
            out.kind = &layout::STONES;
            out.spots = cells(stones);
            let shown = stones.iter().enumerate().skip(page * per).take(per);
            out.spots.extend((page * per..(page + 1) * per).map(|n| {
                stones.get(n).filter(|s| s.more).map(|_| Spot { card: Card::new("flint_panels:gear", "Options").about("§7Favorite, hide, settings"), hit: Some(Hit::Press(Press::More(n))) })
            }));
            for (n, s) in shown {
                if let Some((east, south)) = s.lies {
                    // The nearest are not on top of the player, and the farthest are still on it.
                    let far = f32::hypot(east, south).max(0.001);
                    let away = far.clamp(0.22, 1.0) * 47.0 / far;
                    out.dots.push((n % per % 6, [(east * away).round() as i32, (south * away).round() as i32]));
                }
            }
            out.spots.extend(tabs(3));
            out.spots.extend((0..2).map(|n| p.foot.get(n).cloned().flatten().and_then(|c| pressed(&c, Press::Foot(n)))));
            for (name, to) in [("<", page.checked_sub(1)), (">", (page + 1 < of).then_some(page + 1))] {
                out.spots.push(if of > 1 { word(name, to.map(Hit::Page)) } else { None });
            }
            out.spots.push(if of > 1 { word(&format!("Page {} of {of}", page + 1), None) } else { None });
            debug_assert!(DIAL[0] > 47);
        }
        Body::Book(b) => {
            let part = |p: Part| Some(Hit::Press(Press::In(p)));
            out.right = p.right.clone();
            if b.item.is_some() {
                out.kind = &layout::SPREAD;
            } else {
                out.kind = &layout::PAGES;
            }
            let count = if b.item.is_some() { 48 } else { 12 };
            out.spots = (0..count).map(|n| b.list.get(n).and_then(|c| pressed(c, Press::Card(n)))).collect();
            if let Some(i) = &b.item {
                opened(&mut out.spots, i);
            }
            out.spots.extend(tabs(3));
            let search = if b.search.is_empty() { Card::new("", "Search...") } else { Card::new("", &b.search).value("x") };
            out.spots.push(Some(Spot { card: search, hit: part(Part::Search) }));
            let (at, of) = b.page;
            for (name, there, to) in [("<", at > 0, Part::Before), (">", at + 1 < of, Part::After)] {
                out.spots.push(if of > 1 { word(name, if there { part(to) } else { None }) } else { None });
            }
            out.spots.push(if of > 1 { word(&format!("{}/{of}", at + 1), None) } else { None });
            if let Some(i) = &b.item {
                let (at, of) = i.nth;
                for (name, there, to) in [("<", at > 0, Part::Earlier), (">", at + 1 < of, Part::Later)] {
                    out.spots.push(if of > 1 { word(name, if there { part(to) } else { None }) } else { None });
                }
                out.spots.push(if of > 1 { word(&format!("{} of {of}", at + 1), None) } else { None });
                let say = |t: &str| if t.is_empty() { None } else { word(t, None) };
                out.spots.push(say(&i.card.name));
                out.spots.push(say(&i.card.value));
                out.spots.push(i.place.as_ref().and_then(|p| say(&p.name)));
                out.spots.push(say(&i.note));
                out.spots.push(i.makes.first().and_then(|m| say(&m.value)));
            }
        }
    }
    debug_assert_eq!(out.spots.len(), out.kind.places.len(), "{}", out.kind.name);
    out
}

/// The right page: what is known of an item.
fn opened(spots: &mut Vec<Option<Spot>>, i: &Opened) {
    let part = |card: &Card, p: Part| pressed(card, Press::In(p));
    spots.extend((0..9).map(|n| i.takes.get(n)?.as_ref().and_then(|c| part(c, Part::Takes(n)))));
    spots.push(i.place.as_ref().and_then(|c| part(c, Part::Place)));
    spots.extend((0..4).map(|n| i.makes.get(n).and_then(|c| part(c, Part::Makes(n)))));
    spots.push(Some(Spot { card: i.card.clone(), hit: None }));
    spots.extend((0..2).map(|n| i.give.get(n).and_then(|count| part(&Card::new("", &format!("Take {count}")).tone(Tone::Green), Part::Give(n)))));
    for (name, open, p) in [("Recipes", i.made, Part::Made), ("Uses", !i.made, Part::Used)] {
        let card = Card::new("", name).tone(if open { Tone::Gold } else { Tone::Dark });
        spots.push(Some(Spot { card, hit: (!open).then_some(Hit::Press(Press::In(p))) }));
    }
}
