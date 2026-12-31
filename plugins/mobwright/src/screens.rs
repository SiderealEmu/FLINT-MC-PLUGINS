//! The workshop: mobs made and changed on a screen in the game. Every change goes into the mob's file at
//! once, and the owner's own notes there stay as they are.

use crate::places::dimension_named;
use crate::acts::{ACTS, Act, Field, act};
use crate::def::{Ability, BARS, SLOTS, WHENS, full, plain, title};
use crate::places::Place;
use crate::plugin::{ADMIN, Mobwright};
use crate::store::{self, File, num, put};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use panels::{Body, Card, Panel, Panels, Press, Tone};
use std::collections::HashMap;
use toml_edit::{Table, Value};

#[derive(Clone, Debug, PartialEq)]
enum Page {
    Home,
    Mob(String),
    Gear(String),
    Drops(String),
    Abilities(String),
    /// Which act the new ability is.
    Pick(String),
    Phases(String),
    Spawns(String),
    Places,
}

/// What a form asks. A number is which of a list, none a new one.
#[derive(Clone, Debug)]
enum Question {
    New,
    Copy(String),
    Delete(String),
    Strengths(String),
    Nature(String),
    Drop(String, usize),
    Ability(String, Option<usize>, &'static Act),
    Phase(String, Option<usize>),
    Spawn(String, Option<usize>),
    PlaceHere(String),
    Place(u32),
}

#[derive(Default)]
pub struct Screens {
    panels: Panels,
    pages: HashMap<i32, Page>,
    questions: HashMap<i32, (u32, Question)>,
}

impl Screens {
    pub fn forget(&mut self, player: i32) {
        self.panels.forget(player);
        self.pages.remove(&player);
        self.questions.remove(&player);
    }
}

pub fn content(c: Content) -> Content {
    panels::content(c, "mobwright", &[], &panels::looks::LAIR)
}

fn icon(name: &str) -> String {
    format!("flint_panels:{name}")
}

fn row(i: &str, name: &str, value: &str) -> Card {
    Card::new(&icon(i), name).value(value)
}

fn shorten(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most { text.into() } else { text.chars().take(most - 2).chain("..".chars()).collect() }
}

/// A number as one writes it: `8`, `0.35`.
fn plainly(n: f64) -> String {
    let n = (n * 100.0).round() / 100.0;
    format!("{n}")
}

/// What an ability does and when, in a line.
fn told(a: &Ability) -> String {
    let when = match a.when {
        crate::def::When::Every => format!("every {} s", plainly(a.every)),
        w => WHENS.iter().find(|x| x.1 == w).map_or("", |x| x.0).to_string(),
    };
    let mut t = format!("§7{when}");
    if a.chance < 1.0 {
        t += &format!(", {:.0}%", a.chance * 100.0);
    }
    if a.below < 100.0 {
        t += &format!(", below {:.0}% health", a.below);
    }
    if a.steps.len() > 1 {
        t += &format!(", +{}", a.steps.len() - 1);
    }
    t
}

fn text(v: &FormValue) -> &str {
    if let FormValue::Text(t) = v { t.trim() } else { "" }
}

fn on(v: &FormValue) -> bool {
    matches!(v, FormValue::Toggle(true))
}

fn slid(v: &FormValue) -> f64 {
    if let FormValue::Number(n) = v { *n as f64 } else { 0.0 }
}

fn chosen(v: &FormValue) -> usize {
    if let FormValue::Choice(n) = v { *n as usize } else { 0 }
}

/// A number somebody typed; nothing typed is none.
fn typed(v: &FormValue, what: &str) -> Result<Option<Value>, String> {
    match text(v) {
        "" => Ok(None),
        t => t.replace(',', ".").parse::<f64>().map(|n| Some(num(n))).map_err(|_| format!("{what}: \"{t}\" is no number")),
    }
}

/// Words of a list with commas between them.
fn words(v: &FormValue) -> toml_edit::Array {
    text(v).split([',', ' ']).map(str::trim).filter(|w| !w.is_empty()).collect()
}

/// The value unless it is the usual one, which needs no line in the file.
fn unless(n: f64, usual: f64) -> Option<Value> {
    ((n - usual).abs() > 1e-4).then(|| num(n))
}

impl Mobwright {
    pub fn home(&mut self, p: &Player) {
        self.open(p, Page::Home);
    }

    fn open(&mut self, p: &Player, page: Page) {
        let panel = match self.panel(&page) {
            Ok(panel) => panel,
            Err(e) => {
                p.send_message(&format!("§c{e}"));
                if page == Page::Home {
                    return;
                }
                return self.open(p, Page::Home);
            }
        };
        self.screens.pages.insert(p.id, page);
        if let Err(e) = self.screens.panels.show(p, panel) {
            warn!("cannot show {} the screen: {e}", p.name);
        }
    }

    // ---------- the pages ----------

    fn panel(&self, page: &Page) -> Result<Panel, String> {
        let back = || Some(Card::new(&icon("left"), "Back"));
        let list = |title: &str, note: &str, rows: Vec<Card>, foot: Vec<Option<Card>>| {
            let mut panel = Panel::new(title, Body::Rows(rows));
            panel.note = note.into();
            panel.foot = foot;
            panel
        };
        let new = |name: &str| Some(Card::new(&icon("plus"), name).tone(Tone::Green));
        Ok(match page {
            Page::Home => {
                let mut rows: Vec<Card> = self.mobs.iter().map(|m| {
                    let here = self.herd.live.values().filter(|l| l.mob.id == m.id).count();
                    let health = m.health.map_or(String::new(), |h| format!(", {} health", plainly(h)));
                    let many = if here > 0 { format!(" ({here})") } else { String::new() };
                    row(if m.boss { "star" } else { "people" }, &(cut(&plain(&m.name), 20) + &many), &format!("§7{}{health}", title(&m.kind)))
                        .tone(if m.boss { Tone::Gold } else { Tone::Grey })
                        .about(&format!("§7{} abilities, {} phases, {} drops. {here} near players", m.abilities.len(), m.phases.len(), m.drops.len()))
                }).collect();
                rows.extend(self.problems.iter().map(|e| row("warn", &cut(e.split(':').next().unwrap_or(e), 24), "§7Has a mistake in it").tone(Tone::Red).about(&format!("§c{}", cut(e, 200)))));
                list("Mobs and bosses", "§7Click one to change it or to call it", rows, vec![new("New mob"), Some(Card::new(&icon("compass"), "Places"))])
            }
            Page::Mob(id) => {
                let m = self.mob(id)?;
                let card = |i: &str, name: &str, value: String, tone: Tone, about: &str| Some(Card::new(&icon(i), name).value(&value).tone(tone).about(&format!("§7{about}")));
                let n = |n: usize| n.to_string();
                let places = self.places.0.values().filter(|p| p.mob == *id).count();
                let gear = m.gear.pieces().iter().flatten().count();
                let cards = vec![
                    card("power", "Call one", String::new(), Tone::Gold, "One comes a few steps ahead of you"),
                    card("tag", "Spawn egg", String::new(), Tone::Gold, "For your hand, a dispenser or a spawner"),
                    card("home", "Place here", n(places), Tone::Gold, "One lives where you stand, and comes back"),
                    card("minus", "Send away", String::new(), Tone::Dark, "All of them that are near anybody"),
                    card("star", "Strengths", m.health.map_or(String::new(), plainly), Tone::Grey, "Health, damage, speed, size"),
                    card("eye", "Nature", String::new(), Tone::Grey, "Its name, what is under it, boss or not"),
                    card("lock", "Gear", n(gear), Tone::Grey, "What it holds and wears"),
                    card("sort", "Drops", n(m.drops.len()), Tone::Grey, "What it leaves behind"),
                    card("list", "Abilities", n(m.abilities.len()), Tone::Blue, "What it does in a fight"),
                    card("scroll", "Phases", n(m.phases.len()), Tone::Blue, "How it changes when it is weak"),
                    card("compass", "Turns up", n(m.spawns.len()), Tone::Blue, "In place of the game's mobs"),
                    None,
                    card("plus", "Copy", String::new(), Tone::Green, "A new one like it"),
                    card("close", "Delete", String::new(), Tone::Red, "Its file is set aside"),
                ];
                let mut panel = Panel::new(&m.name, Body::Cards(cards));
                panel.right = format!("mobs/{id}.toml");
                panel.foot = vec![back()];
                panel
            }
            Page::Gear(id) => {
                let m = self.mob(id)?;
                let mut rows: Vec<Card> = SLOTS.iter().zip(m.gear.pieces()).map(|((_, name, _), item)| match item {
                    Some(i) => row("lock", name, &format!("§f{}", title(&i.id()))).item(&i.id()).tone(Tone::Blue).about("§7Click to take it away"),
                    None => row("minus", name, "§7Nothing").tone(Tone::Dark),
                }).collect();
                rows.push(row("sort", "Left behind", &format!("§f{:.0}% §7of the time", m.gear.chance * 100.0)).about("§7Click for more, and from 100% back to 0"));
                list(&format!("{}§r: gear", m.name), "§7Put on what it is to wear, then press the button below", rows, vec![new("Take mine"), back()])
            }
            Page::Drops(id) => {
                let m = self.mob(id)?;
                let rows = m.drops.iter().map(|d| {
                    let many = if d.min == d.max { d.max.to_string() } else { format!("{} to {}", d.min, d.max) };
                    let name = d.name.as_deref().map_or_else(|| title(&d.item), plain);
                    row("sort", &cut(&name, 24), &format!("§f{many}§7, {}%{}", plainly(d.chance * 100.0), if d.each { ", for everybody" } else { "" })).item(&full(&d.item))
                }).collect();
                list(&format!("{}§r: drops", m.name), "§7Hold something and press the button below to add it", rows, vec![new("Add mine"), back()])
            }
            Page::Abilities(id) => {
                let m = self.mob(id)?;
                let rows = m.abilities.iter().map(|a| row("power", a.steps[0].act.name, &told(a)).tone(Tone::Blue).about(&format!("§7{}", a.steps[0].act.about))).collect();
                list(&format!("{}§r: abilities", m.name), "§7Click one to change it or to take it out", rows, vec![new("New ability"), back()])
            }
            Page::Pick(id) => {
                let m = self.mob(id)?;
                let rows = picks().map(|a| row("power", a.name, &format!("§7{}", a.about))).collect();
                list(&format!("{}§r: a new ability", m.name), "§7What is it to do?", rows, vec![back()])
            }
            Page::Phases(id) => {
                let m = self.mob(id)?;
                let rows = m.phases.iter().map(|p| row("scroll", &format!("Below {:.0}% health", p.below), &format!("§7damage x{}, speed x{}", plainly(p.damage), plainly(p.speed)))).collect();
                list(&format!("{}§r: phases", m.name), "§7An ability can wait for a phase too: give it the same health", rows, vec![new("New phase"), back()])
            }
            Page::Spawns(id) => {
                let m = self.mob(id)?;
                let rows = m.spawns.iter().map(|s| row("compass", &cut(&s.instead_of.join(", "), 24), &format!("§7in place of {}% of them", plainly(s.chance * 100.0)))).collect();
                list(&format!("{}§r: turns up", m.name), "§7It takes the place of some of the game's mobs", rows, vec![new("Add"), back()])
            }
            Page::Places => {
                let rows = self.places.0.values().map(|p| {
                    let name = self.mob(&p.mob).map_or_else(|_| p.mob.clone(), |m| plain(&m.name));
                    row("home", &cut(&name, 24), &format!("§7{:.0} {:.0} {:.0}, every {} s", p.at.x, p.at.y, p.at.z, p.every)).about(&format!("§7{}", title(&p.at.dimension.id())))
                }).collect();
                list("Places", "§7Where they come back. Click one to change it or to take it away", rows, vec![back()])
            }
        })
    }

    // ---------- what is clicked ----------

    pub fn answered(&mut self, p: &Player, form: u32, response: FormResponse) {
        // (They may not be an operator any more.)
        let may = p.has_permission(ADMIN);
        if let Some(press) = self.screens.panels.answered(p, form, &response) {
            if let Some(page) = self.screens.pages.remove(&p.id).filter(|_| may) {
                self.pressed(p, page, press);
            }
            return;
        }
        let Some((_, q)) = self.screens.questions.remove(&p.id).filter(|q| q.0 == form && may) else { return };
        let next = self.after(&q);
        let done = match response {
            FormResponse::Values(v) => self.filled_in(p, q, &v),
            ref r if panels::confirmed(r) => self.filled_in(p, q, &[]),
            _ => Ok(None),
        };
        match done {
            Ok(Some(page)) => self.open(p, page),
            Ok(None) => self.open(p, next),
            Err(e) => {
                p.send_message(&format!("§cNothing changed. {e}"));
                self.open(p, next);
            }
        }
    }

    /// The page a form came from.
    fn after(&self, q: &Question) -> Page {
        match q {
            Question::New => Page::Home,
            Question::Copy(id) | Question::Delete(id) | Question::Strengths(id) | Question::Nature(id) | Question::PlaceHere(id) => Page::Mob(id.clone()),
            Question::Drop(id, _) => Page::Drops(id.clone()),
            Question::Ability(id, ..) => Page::Abilities(id.clone()),
            Question::Phase(id, _) => Page::Phases(id.clone()),
            Question::Spawn(id, _) => Page::Spawns(id.clone()),
            Question::Place(_) => Page::Places,
        }
    }

    fn pressed(&mut self, p: &Player, page: Page, press: Press) {
        let said = |p: &Player, r: Result<String, String>| match r {
            Ok(w) => p.send_message(&w),
            Err(e) => p.send_message(&format!("§c{e}")),
        };
        match (page, press) {
            (_, Press::Closed) => {}
            (Page::Home, Press::Card(n)) => match self.mobs.get(n).map(|m| m.id.clone()) {
                Some(id) => self.open(p, Page::Mob(id)),
                None => {
                    if let Some(e) = self.problems.get(n - self.mobs.len()) {
                        p.send_message(&format!("§c{e}"));
                    }
                }
            },
            (Page::Home, Press::Foot(0)) => self.ask(p, Question::New),
            (Page::Home, Press::Foot(1)) => self.open(p, Page::Places),
            (Page::Mob(id), Press::Card(n)) => {
                let Ok(m) = self.mob(&id) else { return self.open(p, Page::Home) };
                match n {
                    0 => {
                        let r = self.call_near(p, &m, 1);
                        said(p, r);
                    }
                    1 => said(p, self.egg(p, &m)),
                    2 => self.ask(p, Question::PlaceHere(id)),
                    3 => {
                        let n = self.herd.clear(Some(&id));
                        p.send_message(&format!("§7{n} sent away."));
                        self.open(p, Page::Mob(id));
                    }
                    4 => self.ask(p, Question::Strengths(id)),
                    5 => self.ask(p, Question::Nature(id)),
                    6 => self.open(p, Page::Gear(id)),
                    7 => self.open(p, Page::Drops(id)),
                    8 => self.open(p, Page::Abilities(id)),
                    9 => self.open(p, Page::Phases(id)),
                    10 => self.open(p, Page::Spawns(id)),
                    12 => self.ask(p, Question::Copy(id)),
                    13 => self.ask(p, Question::Delete(id)),
                    _ => self.open(p, Page::Mob(id)),
                }
            }
            (Page::Mob(_) | Page::Places, Press::Foot(_)) => self.open(p, Page::Home),
            (Page::Gear(id), Press::Foot(0)) => {
                let wears = server::inventory(p.id);
                // The slots of an inventory: 36 to 39 are the feet up to the head, 40 the other hand.
                let held = server::held_slot(p.id).unwrap_or(0) as usize;
                let slots = [held, 40, 39, 38, 37, 36];
                self.change(p, &id, |f| {
                    let t = f.table("gear");
                    for ((key, ..), slot) in SLOTS.iter().zip(slots) {
                        t.remove(key);
                        if let Some(Some(s)) = wears.get(slot) {
                            let mut i = Table::new();
                            store::item(s, &mut i);
                            t.insert(key, toml_edit::value(i.into_inline_table()));
                        }
                    }
                    Ok(())
                });
                self.open(p, Page::Gear(id));
            }
            (Page::Gear(id), Press::Card(n)) => {
                let chance = self.mob(&id).map_or(0.0, |m| m.gear.chance);
                self.change(p, &id, |f| {
                    let t = f.table("gear");
                    match SLOTS.get(n) {
                        Some(s) => drop(t.remove(s.0)),
                        None => put(t, "chance", Some(num(if chance >= 1.0 { 0.0 } else { ((chance * 10.0).floor() + 1.0) / 10.0 }))),
                    }
                    Ok(())
                });
                self.open(p, Page::Gear(id));
            }
            (Page::Drops(id), Press::Foot(0)) => {
                let held = server::held_slot(p.id).and_then(|n| server::inventory(p.id).into_iter().nth(n as usize).flatten());
                match held {
                    Some(s) => self.change(p, &id, |f| {
                        let mut t = Table::new();
                        store::item(&s, &mut t);
                        if s.count > 1 {
                            put(&mut t, "min", Some(num(s.count as f64)));
                            put(&mut t, "max", Some(num(s.count as f64)));
                        }
                        f.list("drops").push(t);
                        Ok(())
                    }),
                    None => p.send_message("§eHold what it is to leave behind, then press the button."),
                }
                self.open(p, Page::Drops(id));
            }
            (Page::Drops(id), Press::Card(n)) => self.ask(p, Question::Drop(id, n)),
            (Page::Abilities(id), Press::Foot(0)) => self.open(p, Page::Pick(id)),
            (Page::Abilities(id), Press::Card(n)) => match self.mob(&id).ok().and_then(|m| m.abilities.get(n).map(|a| a.steps[0].act)) {
                Some(a) => self.ask(p, Question::Ability(id, Some(n), a)),
                None => self.open(p, Page::Abilities(id)),
            },
            (Page::Pick(id), Press::Card(n)) => match picks().nth(n) {
                Some(a) => self.ask(p, Question::Ability(id, None, a)),
                None => self.open(p, Page::Abilities(id)),
            },
            (Page::Pick(id), Press::Foot(_)) => self.open(p, Page::Abilities(id)),
            (Page::Phases(id), Press::Foot(0)) => self.ask(p, Question::Phase(id, None)),
            (Page::Phases(id), Press::Card(n)) => self.ask(p, Question::Phase(id, Some(n))),
            (Page::Spawns(id), Press::Foot(0)) => self.ask(p, Question::Spawn(id, None)),
            (Page::Spawns(id), Press::Card(n)) => self.ask(p, Question::Spawn(id, Some(n))),
            (Page::Places, Press::Card(n)) => match self.places.0.keys().nth(n).copied() {
                Some(n) => self.ask(p, Question::Place(n)),
                None => self.open(p, Page::Places),
            },
            (Page::Gear(id) | Page::Drops(id) | Page::Abilities(id) | Page::Phases(id) | Page::Spawns(id), Press::Foot(_)) => self.open(p, Page::Mob(id)),
            (page, _) => self.open(p, page),
        }
    }

    // ---------- the forms ----------

    fn ask(&mut self, p: &Player, q: Question) {
        let form = match self.form(&q) {
            Ok(f) => f,
            Err(e) => {
                p.send_message(&format!("§c{e}"));
                let page = self.after(&q);
                return self.open(p, page);
            }
        };
        match panels::show_form(p, &form) {
            Ok(n) => drop(self.screens.questions.insert(p.id, (n, q))),
            Err(e) => warn!("cannot ask {}: {e}", p.name),
        }
    }

    fn form(&self, q: &Question) -> Result<Form, String> {
        let some = |n: Option<f64>| n.map(plainly).unwrap_or_default();
        let slider = |f: Form, label: &str, from: f64, to: f64, step: f64, is: f64| f.slider(label, from as f32, to as f32, step as f32, is.clamp(from, to) as f32);
        let bars: Vec<&str> = BARS.iter().map(|b| b.0).collect();
        Ok(match q {
            Question::New => Form::input("New mob").text("Its id: letters, digits, _", "frost_king", "").text("Its name", "§bFrost King", "").text("Under it: any mob", "zombie", "zombie").submit("Make it"),
            Question::Copy(id) => Form::input("Copy").text(&format!("The id of the new one like {id}"), &format!("{id}2"), "").submit("Copy it"),
            Question::Delete(id) => Form::confirm("Delete?", &format!("{id} goes with all of them that are near and all its places. Its file is kept as mobs/{id}.deleted."), "Delete", "Keep"),
            Question::Strengths(id) => {
                let m = self.mob(id)?;
                let f = Form::input("Strengths").text("Health (a player has 20)", "as usual", &some(m.health)).text("Damage without a weapon", "as usual", &some(m.damage)).text("Armour, 0 to 30", "as usual", &some(m.armor));
                let f = slider(f, "Speed, times the usual", 0.1, 3.0, 0.1, m.speed);
                let f = slider(f, "Size, times the usual", 0.2, 6.0, 0.1, m.size);
                slider(f, "Not pushed (percent)", 0.0, 100.0, 5.0, m.steady.unwrap_or(0.0) * 100.0).text("Sight (blocks)", "as usual", &some(m.sight)).text("Experience it gives", "as usual", &m.experience.map(|e| e.to_string()).unwrap_or_default()).submit("Save")
            }
            Question::Nature(id) => {
                let m = self.mob(id)?;
                Form::input("Nature")
                    .text("Its name", "Frost King", &m.name)
                    .text("Under it: any mob", "zombie", shorten(&m.kind))
                    .toggle("A boss, with a bar", m.boss)
                    .dropdown("The colour of the bar", &bars, BARS.iter().position(|b| b.1 == m.bar).unwrap_or(0) as u32)
                    .toggle("Its name always shows", m.show_name)
                    .toggle("Burns in daylight", m.burns)
                    .toggle("Glows through walls", m.glows)
                    .toggle("Usual drops too", m.usual_drops)
                    .text("Told when it comes", "The ground shakes...", &m.arrives)
                    .text("Told when it is beaten", "{player} has beaten {mob}", &m.falls)
                    .submit("Save")
            }
            Question::Drop(id, n) => {
                let m = self.mob(id)?;
                let d = m.drops.get(*n).ok_or("It is gone already.")?;
                let f = Form::input("Drop").label(&format!("§f{}", d.name.clone().unwrap_or_else(|| title(&d.item))));
                let f = slider(f, "At least", 1.0, 64.0, 1.0, d.min as f64);
                slider(f, "At most", 1.0, 64.0, 1.0, d.max as f64).text("Chance (percent)", "100", &plainly(d.chance * 100.0)).toggle("One for all who helped", d.each).toggle("Take it out", false).submit("Save")
            }
            Question::Ability(id, n, act) => {
                let m = self.mob(id)?;
                let a = n.and_then(|n| m.abilities.get(n));
                let usual = Ability::try_from(toml::Table::from_iter([("do".to_string(), toml::Value::from("blink"))]))?;
                let is = a.unwrap_or(&usual);
                let whens: Vec<&str> = WHENS.iter().map(|w| w.2).collect();
                let f = Form::input(act.name).label(&format!("§7{}", act.about)).dropdown("When", &whens, WHENS.iter().position(|w| w.1 == is.when).unwrap_or(0) as u32);
                let f = slider(f, "Pause (seconds)", 0.0, 120.0, 1.0, is.every);
                let f = slider(f, "Chance then (percent)", 5.0, 100.0, 5.0, is.chance * 100.0);
                let f = slider(f, "Health at most (percent)", 5.0, 100.0, 5.0, is.below);
                let mut f = slider(f, "Target within (blocks)", 1.0, 64.0, 1.0, is.within);
                for field in act.fields {
                    let step = a.map(|a| &a.steps[0]);
                    f = match field {
                        Field::Num(k, label, from, to, by, usual) => slider(f, label, *from, *to, *by, step.map_or(*usual, |s| s.num(k))),
                        Field::Word(k, label, usual) => f.text(label, usual, step.map_or(usual, |s| s.word(k))),
                    };
                }
                if n.is_some() { f.toggle("Take it out", false).submit("Save") } else { f.submit("Add") }
            }
            Question::Phase(id, n) => {
                let m = self.mob(id)?;
                let p = n.and_then(|n| m.phases.get(n)).cloned().unwrap_or_default();
                let f = slider(Form::input("Phase"), "Below health (percent)", 5.0, 95.0, 5.0, p.below).text("What it says then", "Now I am angry!", &p.say);
                let f = slider(f, "Damage, times the first", 0.1, 5.0, 0.1, p.damage);
                let f = slider(f, "Speed, times the first", 0.1, 3.0, 0.1, p.speed);
                let mut colours = vec!["as before"];
                colours.extend(&bars);
                let f = slider(f, "Size, times the first", 0.1, 3.0, 0.1, p.size).dropdown("The colour of its bar", &colours, p.bar.and_then(|b| BARS.iter().position(|x| x.1 == b)).map_or(0, |n| n as u32 + 1));
                if n.is_some() { f.toggle("Take it out", false).submit("Save") } else { f.submit("Add") }
            }
            Question::Spawn(id, n) => {
                let m = self.mob(id)?;
                let s = n.and_then(|n| m.spawns.get(n)).cloned().unwrap_or_default();
                let f = Form::input("Turns up")
                    .text("In place of which mobs", "zombie, husk", &s.instead_of.join(", "))
                    .text("Of how many (percent)", "1", &plainly(s.chance * 100.0))
                    .text("Biomes (none: all)", "#is_forest, plains", &s.biomes.join(", "))
                    .text("In which dimension", "overworld", &s.dimension)
                    .dropdown("When", &["Always", "By day", "At night", "Under a red moon (Nightfall)"], ["", "day", "night", "red"].iter().position(|t| *t == s.time).unwrap_or(0) as u32);
                let f = slider(f, "At most near each other", 1.0, 16.0, 1.0, s.most as f64).text("Blocks from the spawn", "0", &plainly(s.away));
                if n.is_some() { f.toggle("Take it out", false).submit("Save") } else { f.submit("Add") }
            }
            Question::PlaceHere(_) => place_form("Place here", 300, 1, 40.0).submit("Place it"),
            Question::Place(n) => {
                let p = self.places.0.get(n).ok_or("That place is gone.")?;
                place_form("Place", p.every, p.most, p.leash).toggle("Take it away", false).submit("Save")
            }
        })
    }

    /// Changes a mob's file and reads it again. What is wrong with it is told, and then nothing changed.
    fn try_change(&mut self, id: &str, how: impl FnOnce(&mut File) -> Result<(), String>) -> Result<(), String> {
        let mut f = File::open(id)?;
        how(&mut f)?;
        f.save()?;
        self.read_files();
        Ok(())
    }

    fn change(&mut self, p: &Player, id: &str, how: impl FnOnce(&mut File) -> Result<(), String>) {
        if let Err(e) = self.try_change(id, how) {
            p.send_message(&format!("§cNothing changed. {e}"));
        }
    }

    /// A form was filled in. Where to go next, if not back to where it came from.
    fn filled_in(&mut self, p: &Player, q: Question, v: &[FormValue]) -> Result<Option<Page>, String> {
        let get = |n: usize| v.get(n).ok_or("The form is not whole.".to_string());
        match q {
            Question::New => {
                let id = text(get(0)?).to_lowercase().replace(' ', "_");
                let mut f = File::new(&id)?;
                kind_there(text(get(2)?))?;
                let name = text(get(1)?);
                f.set("name", Some(Value::from(if name.is_empty() { title(&id) } else { name.to_string() })));
                f.set("kind", Some(Value::from(text(get(2)?))));
                f.save()?;
                self.read_files();
                return Ok(Some(Page::Mob(id)));
            }
            Question::Copy(from) => {
                let id = text(get(0)?).to_lowercase().replace(' ', "_");
                File::open(&from)?.copy(&id)?.save()?;
                self.read_files();
                return Ok(Some(Page::Mob(id)));
            }
            Question::Delete(id) => {
                store::remove(&id)?;
                self.herd.clear(Some(&id));
                let theirs: Vec<u32> = self.places.0.iter().filter(|(_, p)| p.mob == id).map(|(n, _)| *n).collect();
                for n in theirs {
                    self.unplace(n)?;
                }
                self.read_files();
                return Ok(Some(Page::Home));
            }
            Question::Strengths(id) => {
                let (health, damage, armour, sight, xp) = (typed(get(0)?, "Health")?, typed(get(1)?, "Damage")?, typed(get(2)?, "Armour")?, typed(get(6)?, "Sight")?, typed(get(7)?, "Experience")?);
                let (speed, size, steady) = (slid(get(3)?), slid(get(4)?), slid(get(5)?) / 100.0);
                self.try_change(&id, |f| {
                    for (key, v) in [("health", health), ("damage", damage), ("armor", armour), ("speed", unless(speed, 1.0)), ("size", unless(size, 1.0)), ("steady", unless(steady, 0.0)), ("sight", sight), ("experience", xp)] {
                        f.set(key, v);
                    }
                    Ok(())
                })?;
            }
            Question::Nature(id) => {
                kind_there(text(get(1)?))?;
                let said = |n: usize| get(n).map(|v| Some(text(v)).filter(|t| !t.is_empty()).map(Value::from));
                let usual = |n: usize, usual: bool| get(n).map(|v| Some(on(v)).filter(|x| *x != usual).map(Value::from));
                let bar = BARS.get(chosen(get(3)?)).map_or("red", |b| b.0);
                let all = [("name", said(0)?), ("kind", said(1)?), ("boss", usual(2, false)?), ("bar", Some(Value::from(bar)).filter(|_| bar != "red")), ("show_name", usual(4, false)?), ("burns", usual(5, false)?), ("glows", usual(6, false)?), ("usual_drops", usual(7, true)?), ("arrives", said(8)?), ("falls", said(9)?)];
                self.try_change(&id, |f| {
                    all.into_iter().for_each(|(key, v)| f.set(key, v));
                    Ok(())
                })?;
            }
            Question::Drop(id, n) => {
                let (min, max, each) = (slid(get(1)?), slid(get(2)?), on(get(4)?));
                let chance = typed(get(3)?, "How often")?.and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64))).unwrap_or(100.0) / 100.0;
                let out = on(get(5)?);
                self.try_change(&id, |f| {
                    if out {
                        f.take_out("drops", n);
                        return Ok(());
                    }
                    let t = f.list("drops").get_mut(n).ok_or("It is gone already.")?;
                    put(t, "min", unless(min.min(max), 1.0));
                    put(t, "max", unless(min.max(max), 1.0));
                    put(t, "chance", unless(chance, 1.0));
                    put(t, "each", each.then(|| Value::from(true)));
                    Ok(())
                })?;
            }
            Question::Ability(id, n, act) => {
                let (when, every, chance, below, within) = (WHENS.get(chosen(get(1)?)).map_or("every", |w| w.0), slid(get(2)?), slid(get(3)?) / 100.0, slid(get(4)?), slid(get(5)?));
                let out = n.is_some() && on(get(6 + act.fields.len())?);
                let mut said: Vec<(&str, Option<Value>)> = vec![
                    ("when", Some(when).filter(|w| *w != "every").map(Value::from)),
                    // (Said always: what is usual is another for each `when`.)
                    ("every", Some(num(if when == "every" { every.max(1.0) } else { every }))),
                    ("chance", unless(chance, 1.0)),
                    ("below", unless(below, 100.0)),
                    ("within", unless(within, 32.0)),
                ];
                for (i, field) in act.fields.iter().enumerate() {
                    let v = get(6 + i)?;
                    said.push(match field {
                        Field::Num(k, .., usual) => (k, unless(slid(v), *usual)),
                        Field::Word(k, label, usual) => match text(v) {
                            "" if usual.is_empty() => return Err(format!("{label}? It needs that.")),
                            w => (k, Some(w).filter(|w| !w.is_empty() && w != usual).map(Value::from)),
                        },
                    });
                }
                self.try_change(&id, |f| {
                    let Some(n) = n else {
                        let mut t = Table::new();
                        t.insert("do", toml_edit::value(act.id));
                        said.into_iter().for_each(|(k, v)| put(&mut t, k, v));
                        f.list("abilities").push(t);
                        return Ok(());
                    };
                    if out {
                        f.take_out("abilities", n);
                        return Ok(());
                    }
                    let t = f.list("abilities").get_mut(n).ok_or("It is gone already.")?;
                    said.into_iter().for_each(|(k, v)| put(t, k, v));
                    Ok(())
                })?;
            }
            Question::Phase(id, n) => {
                let bar = chosen(get(5)?).checked_sub(1).and_then(|n| BARS.get(n)).map(|b| Value::from(b.0));
                let said = [("below", Some(num(slid(get(0)?)))), ("say", Some(text(get(1)?)).filter(|t| !t.is_empty()).map(Value::from)), ("damage", unless(slid(get(2)?), 1.0)), ("speed", unless(slid(get(3)?), 1.0)), ("size", unless(slid(get(4)?), 1.0)), ("bar", bar)];
                let out = n.is_some() && on(get(6)?);
                // (On the screen they are in the order they come in, in the file in any.)
                let n = n.and_then(|n| self.mob(&id).ok().and_then(|m| m.phases.get(n).map(|p| p.below)));
                self.try_change(&id, |f| {
                    let list = f.list("phases");
                    let at = n.and_then(|b| list.iter().position(|t| (t.get("below").and_then(|i| i.as_float().or(i.as_integer().map(|i| i as f64))).unwrap_or(50.0) - b).abs() < 1e-6));
                    match at {
                        Some(at) if out => f.take_out("phases", at),
                        Some(at) => said.into_iter().for_each(|(k, v)| put(list.get_mut(at).expect("it was just found"), k, v)),
                        None => {
                            let mut t = Table::new();
                            said.into_iter().for_each(|(k, v)| put(&mut t, k, v));
                            list.push(t);
                        }
                    }
                    Ok(())
                })?;
            }
            Question::Spawn(id, n) => {
                let chance = typed(get(1)?, "How many")?.and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64))).unwrap_or(1.0) / 100.0;
                let (biomes, dimension) = (words(get(2)?), text(get(3)?).to_string());
                if !dimension.is_empty() && dimension_named(&full(&dimension)).is_none() {
                    return Err(format!("There is no dimension \"{dimension}\"."));
                }
                let said = [
                    ("instead_of", Some(Value::from(words(get(0)?)))),
                    ("chance", Some(num_fine(chance))),
                    ("biomes", Some(biomes).filter(|b| !b.is_empty()).map(Value::from)),
                    ("dimension", Some(dimension).filter(|d| !d.is_empty() && d != "overworld").map(Value::from)),
                    ("time", [None, Some("day"), Some("night"), Some("red")][chosen(get(4)?).min(3)].map(Value::from)),
                    ("most", unless(slid(get(5)?), 2.0)),
                    ("away", typed(get(6)?, "Blocks from the spawn")?.filter(|v| v.as_integer() != Some(0))),
                ];
                let out = n.is_some() && on(get(7)?);
                self.try_change(&id, |f| {
                    match n {
                        Some(n) if out => f.take_out("spawns", n),
                        Some(n) => {
                            let t = f.list("spawns").get_mut(n).ok_or("It is gone already.")?;
                            said.into_iter().for_each(|(k, v)| put(t, k, v));
                        }
                        None => {
                            let mut t = Table::new();
                            said.into_iter().for_each(|(k, v)| put(&mut t, k, v));
                            f.list("spawns").push(t);
                        }
                    }
                    Ok(())
                })?;
            }
            Question::PlaceHere(id) => {
                let m = self.mob(&id)?;
                let n = self.place(p, &m, seconds(get(0)?)?, slid(get(1)?) as usize, slid(get(2)?));
                p.send_message(&format!("{}§r§7 lives here now (place {n}).", m.name));
            }
            Question::Place(n) => {
                if on(get(3)?) {
                    self.unplace(n)?;
                } else if let Some(p) = self.places.0.get(&n).cloned() {
                    self.places.set(n, Place { every: seconds(get(0)?)?, most: slid(get(1)?) as usize, leash: slid(get(2)?), ..p });
                }
            }
        }
        Ok(None)
    }
}

/// The acts one can pick on the screen. (A command is the owner's own business, in the file.)
fn picks() -> impl Iterator<Item = &'static Act> {
    let command = act("command");
    ACTS.iter().filter(move |a| Some(*a) != command)
}

fn place_form(title: &str, every: u64, most: usize, leash: f64) -> Form {
    Form::input(title).text("Back after (seconds)", "300", &every.to_string()).slider("How many at most", 1.0, 16.0, 1.0, most as f32).slider("How far they go (0: any)", 0.0, 128.0, 4.0, leash as f32)
}

fn seconds(v: &FormValue) -> Result<u64, String> {
    text(v).parse().ok().filter(|n| (5..=604_800).contains(n)).ok_or_else(|| "The time is a number of seconds, 5 at least.".into())
}

/// A chance, which may be very small.
fn num_fine(n: f64) -> Value {
    Value::from((n * 1e6).round() / 1e6)
}

/// Whether there is such a mob to put under one of ours.
fn kind_there(kind: &str) -> Result<(), String> {
    let kind = full(kind);
    let known = server::registry("entity_type").unwrap_or_default();
    if known.is_empty() || known.contains(&kind) || !kind.starts_with("minecraft:") { Ok(()) } else { Err(format!("There is no mob \"{}\".", shorten(&kind))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ability_in_a_line() {
        let m = crate::def::Mob::read("x", "[[abilities]]\ndo = \"slam\"\nevery = 12\nbelow = 50\nchance = 0.4\n[[abilities]]\nwhen = \"hit\"\ndo = \"push\"\nthen = [{ do = \"blink\" }]").unwrap();
        assert_eq!(m.abilities.iter().map(told).collect::<Vec<_>>(), ["§7every 12 s, 40%, below 50% health", "§7hit, +1"]);
    }

    #[test]
    fn numbers_people_type() {
        let t = |s: &str| typed(&FormValue::Text(s.into()), "Health").map(|v| v.map(|v| v.to_string()));
        assert_eq!((t(" 20 "), t("1,5"), t("")), (Ok(Some("20".into())), Ok(Some("1.5".into())), Ok(None)));
        assert!(t("lots").unwrap_err().contains("lots"));
        assert_eq!(words(&FormValue::Text("zombie, husk ,#is_forest".into())).len(), 3);
    }

    #[test]
    fn commands_are_for_files() {
        assert!(picks().all(|a| a.id != "command") && picks().count() == ACTS.len() - 1);
    }
}
