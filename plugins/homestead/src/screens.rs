//! The pages of `/claim`.

use crate::land::{Area, Level, SERVER};
use crate::plugin::{CLAIM, FAR, Homestead};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use panels::{Body, Card, Panel, Panels, Press, Tone};
use std::collections::HashMap;

/// What a click leads to.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Nothing,
    Here,
    Mine,
    Help,
    Claim,
    Land(u32),
    Show(u32),
    People(u32),
    Person(u32, String),
    Add(u32),
    Rename(u32),
    Edges(u32),
    GiveUp(u32),
    Explosions(u32),
    Fire(u32),
    Peace(u32),
}

/// A form that waits for its answer.
enum Asked {
    Claim,
    Rename(u32),
    Edges(u32, Area),
    /// The names to choose from.
    Add(u32, Vec<String>),
    Person(u32, String),
    GiveUp(u32),
}

#[derive(Default)]
struct Page {
    rows: Vec<Act>,
    foot: Vec<Act>,
    tabs: Vec<Act>,
}

#[derive(Default)]
pub struct Screens {
    panels: Panels,
    pages: HashMap<i32, Page>,
    asked: HashMap<i32, (u32, Asked)>,
}

impl Screens {
    pub fn forget(&mut self, player: i32) {
        self.panels.forget(player);
        self.pages.remove(&player);
        self.asked.remove(&player);
    }
}

const HELP: &str = "\
§lLand of your own§r
Nobody else can build, dig, open chests or harm animals on your land, not with TNT, water or pistons from next door either. It goes from the bottom of the world to the top.

§lMore land§r
Take a golden shovel and click on two corners across from each other. To make a claim larger or smaller, click on one of its corners, then where that corner should be.
You get more land the longer you play.

§lFriends§r
Under People you say who may do what: visitors open doors, helpers use chests and animals, builders do everything.";

fn icon(name: &str, title: &str) -> Card {
    Card::new(&format!("flint_panels:{name}"), title)
}

fn size(a: &Area) -> String {
    let (x, z) = a.sides();
    format!("{x} by {z}")
}

fn world(d: Dimension) -> String {
    match d {
        Dimension::Overworld => String::new(),
        Dimension::Nether => ", Nether".into(),
        Dimension::TheEnd => ", End".into(),
        Dimension::Other(_) => format!(", {}", d.id().split(':').next_back().unwrap_or_default().replace('_', " ")),
    }
}

/// The choices of `Level` in a form; the last one is nothing.
fn levels() -> Vec<String> {
    Level::ALL.iter().map(|l| format!("{}: {}", l.name(), l.about().to_lowercase())).collect()
}

/// A claim's borders with each edge moved out so far (in, if less than 0).
fn moved(a: &Area, [north, east, south, west]: [i32; 4]) -> Option<Area> {
    let b = Area { north: a.north - north, east: a.east + east, south: a.south + south, west: a.west - west, ..*a };
    (b.west <= b.east && b.north <= b.south).then_some(b)
}

impl Homestead {
    /// The first page: the land one stands on.
    pub fn open(&mut self, p: &Player) {
        self.go(p, Act::Here);
    }

    fn put(&mut self, p: &Player, mut panel: Panel, rows: Vec<Act>, foot: Vec<Act>, tab: usize) {
        let tabs = [("home", "This land"), ("list", "My land"), ("info", "How it works")];
        panel.tabs = tabs.iter().enumerate().map(|(i, (i_name, name))| icon(i_name, name).tone(if i == tab { Tone::Gold } else { Tone::Grey })).collect();
        self.screens.pages.insert(p.id, Page { rows, foot, tabs: vec![Act::Here, Act::Mine, Act::Help] });
        if let Err(e) = self.screens.panels.show(p, panel) {
            warn!("cannot show {} the screen: {e}", p.name);
        }
    }

    fn ask(&mut self, p: &Player, form: Form, asked: Asked) {
        match panels::show_form(p, &form) {
            Ok(number) => drop(self.screens.asked.insert(p.id, (number, asked))),
            Err(e) => warn!("cannot ask {}: {e}", p.name),
        }
    }

    fn left(&mut self, p: &Player) -> (i64, i64) {
        let most = self.allowed(&p.uuid);
        ((most - self.lands.blocks_of(&p.uuid)).max(0), most)
    }

    fn here(&mut self, p: &Player) {
        match self.lands.at(p.block_pos()).map(|c| c.id) {
            Some(id) => self.land(p, id),
            None => {
                let (left, _) = self.left(p);
                let mut rows = Vec::new();
                let mut acts = Vec::new();
                if p.has_permission(CLAIM) {
                    rows.push(icon("plus", "Claim this place").tone(Tone::Green).value("The land around you"));
                    acts.push(Act::Claim);
                }
                rows.push(icon("info", "How it works").value("And the golden shovel"));
                acts.push(Act::Help);
                let mut panel = Panel::new("Nobody's land", Body::Rows(rows));
                panel.note = format!("You can claim {left} more blocks");
                self.put(p, panel, acts, vec![], 0);
            }
        }
    }

    fn land(&mut self, p: &Player, id: u32) {
        let Some(c) = self.lands.get(id) else { return self.here(p) };
        let mut rows = vec![icon("eye", "Show the border").value("For twenty seconds")];
        let mut acts = vec![Act::Show(id)];
        let mut panel = Panel::new(&c.title(), Body::Rows(vec![]));
        panel.right = size(&c.area);
        let tab = if c.area.holds(p.block_pos()) { 0 } else { 1 };
        if self.owns(p, id) {
            let switch = |name: &str, on: bool, about: [&str; 2]| icon("power", name).tone(if on { Tone::Green } else { Tone::Dark }).value(about[on as usize]);
            let people = c.friends.len() + c.everybody.is_some() as usize;
            rows.extend([
                icon("people", "People").value(&match people {
                    0 => "Only you".into(),
                    1 => "You and 1 more".into(),
                    n => format!("You and {n} more"),
                }),
                icon("tag", "Name").value("What others read here"),
                icon("compass", "Move the edges").value("Larger or smaller"),
                switch("Explosions", c.explosions, ["Off. Nothing breaks", "On. TNT breaks blocks"]),
                switch("Fire", c.fire, ["Off. It does not spread", "On. It spreads"]),
                switch("Peace", c.peace, ["Off. Players can fight", "On. Nobody can fight"]),
                icon("warn", "Give this land up").tone(Tone::Red).value("It is nobody's then"),
            ]);
            acts.extend([Act::People(id), Act::Rename(id), Act::Edges(id), Act::Explosions(id), Act::Fire(id), Act::Peace(id), Act::GiveUp(id)]);
            panel.note = if c.owner == SERVER { "The server's own".into() } else { "Nobody else can change anything here".into() };
        } else {
            panel.note = match Level::ALL.into_iter().rfind(|l| c.lets(&p.uuid, *l)) {
                Some(l) => format!("You are a {} here. {}", l.name().to_lowercase(), l.about()),
                None => "You cannot change anything here".into(),
            };
        }
        panel.body = Body::Rows(rows);
        self.put(p, panel, acts, vec![], tab);
    }

    fn all_mine(&mut self, p: &Player) {
        let (left, most) = self.left(p);
        let mine = self.lands.of(&p.uuid);
        let rows: Vec<Card> = mine
            .iter()
            .map(|c| {
                let (x, z) = c.area.middle();
                icon("home", &c.title()).value(&format!("{} at {x}, {z}{}", size(&c.area), world(c.area.dimension)))
            })
            .collect();
        let acts = mine.iter().map(|c| Act::Land(c.id)).collect();
        let mut panel = Panel::new("My land", if rows.is_empty() { Body::Text("You have no land yet.\n\nTake a golden shovel and click on two corners, or go where you want to live and open this again.".into()) } else { Body::Rows(rows) });
        panel.note = format!("{left} of {most} blocks left. {} more for every hour you play", self.cfg.per_hour);
        self.put(p, panel, acts, vec![], 1);
    }

    fn people(&mut self, p: &Player, id: u32) {
        let Some(c) = self.lands.get(id).filter(|_| self.owns(p, id)) else { return self.here(p) };
        let word = |l: Option<Level>| l.map_or("Nothing".to_string(), |l| format!("{}. {}", l.name(), l.about()));
        let mut rows = vec![icon("plus", "Add somebody").tone(Tone::Green).value("Who has been on this server")];
        rows.push(icon("people", "Everybody").tone(if c.everybody.is_some() { Tone::Gold } else { Tone::Grey }).value(&word(c.everybody)));
        rows.extend(c.friends.iter().map(|f| icon("people", &f.name).value(&word(Some(f.level)))));
        let mut acts = vec![Act::Add(id), Act::Person(id, "everybody".into())];
        acts.extend(c.friends.iter().map(|f| Act::Person(id, f.uuid.clone())));
        let mut panel = Panel::new("People", Body::Rows(rows));
        panel.right = c.title();
        panel.note = "Click on somebody to change what they may do".into();
        panel.foot = vec![Some(icon("left", "Back"))];
        self.put(p, panel, acts, vec![Act::Land(id)], if c_here(self, p, id) { 0 } else { 1 });
    }

    fn go(&mut self, p: &Player, act: Act) {
        match act {
            Act::Nothing => {}
            Act::Here => self.here(p),
            Act::Mine => self.all_mine(p),
            Act::Help => {
                let panel = Panel::new("Land", Body::Text(HELP.into()));
                self.put(p, panel, vec![], vec![], 2);
            }
            Act::Claim => {
                let (left, _) = self.left(p);
                // (The widest square there is land left for.)
                let most = (((left as f64).sqrt() as i32 - 1) / 2).clamp(0, FAR);
                let least = self.cfg.shortest_side / 2;
                if most < least.max(1) {
                    return p.send_message(&format!("§cYou have {left} blocks left. You get {} more for every hour you play", self.cfg.per_hour));
                }
                let form = Form::input("Claim this place").slider("Blocks each way from where you stand", least.max(1) as f32, most as f32, 1.0, most.min(8) as f32).submit("Claim it");
                self.ask(p, form, Asked::Claim);
            }
            Act::Land(id) => self.land(p, id),
            Act::Show(id) => {
                self.show(p, id);
                let far = self.lands.get(id).is_some_and(|c| !c.area.holds(p.block_pos()));
                p.send_action_bar(if far { "§7Its border is drawn over there" } else { "§aThis is the border" });
            }
            Act::People(id) => self.people(p, id),
            Act::Person(id, who) => {
                let Some(c) = self.lands.get(id) else { return };
                let name = c.friends.iter().find(|f| f.uuid == who).map_or("Everybody", |f| &f.name);
                let mut form = Form::menu(name, &format!("What may they do on {}?", c.title()));
                for l in Level::ALL {
                    form = form.button(&format!("{}\n{}", l.name(), l.about()));
                }
                let form = form.button("Nothing");
                self.ask(p, form, Asked::Person(id, who));
            }
            Act::Add(id) => {
                let here = |uuid: &str| self.lands.get(id).is_some_and(|c| c.owner == uuid || c.friends.iter().any(|f| f.uuid == uuid));
                let names: Vec<String> = server::online_players().into_iter().filter(|o| !here(&o.uuid)).map(|o| o.name).collect();
                let mut shown = vec!["Somebody else"];
                shown.extend(names.iter().map(String::as_str));
                let levels = levels();
                let form = Form::input("Add somebody")
                    .dropdown("Who is online", &shown, if names.is_empty() { 0 } else { 1 })
                    .text("Or their name", "", "")
                    .dropdown("What they may do", &levels.iter().map(String::as_str).collect::<Vec<_>>(), 2)
                    .submit("Add them");
                let names = shown.iter().map(|s| s.to_string()).collect();
                self.ask(p, form, Asked::Add(id, names));
            }
            Act::Rename(id) => {
                let Some(c) = self.lands.get(id) else { return };
                let form = Form::input("Name").text("What is this land called?", "Nothing: your name", &c.name).submit("Save");
                self.ask(p, form, Asked::Rename(id));
            }
            Act::Edges(id) => {
                let Some(area) = self.lands.get(id).map(|c| c.area) else { return };
                let form = ["North", "East", "South", "West"].iter().fold(Form::input("Move the edges"), |f, side| f.slider(&format!("{side}: blocks out, or in below 0"), -20.0, 20.0, 1.0, 0.0));
                self.ask(p, form.submit("Move them"), Asked::Edges(id, area));
            }
            Act::GiveUp(id) => {
                let Some(c) = self.lands.get(id) else { return };
                let form = Form::confirm("Give this land up", &format!("{} is nobody's then, and everybody can change what stands there.", c.title()), "Give it up", "Keep it");
                self.ask(p, form, Asked::GiveUp(id));
            }
            Act::Explosions(id) | Act::Fire(id) | Act::Peace(id) => {
                if !self.owns(p, id) {
                    return;
                }
                let Some(c) = self.lands.get_mut(id) else { return };
                match act {
                    Act::Explosions(_) => c.explosions = !c.explosions,
                    Act::Fire(_) => c.fire = !c.fire,
                    _ => c.peace = !c.peace,
                }
                self.changed(id);
                self.land(p, id);
            }
        }
    }

    pub fn answered(&mut self, p: &Player, form: u32, response: FormResponse) {
        let Some((form, response)) = panels::filled(p, form, response) else { return };
        if let Some(press) = self.screens.panels.answered(p, form, &response) {
            let act = self.screens.pages.get(&p.id).and_then(|page| match press {
                Press::Card(n) => page.rows.get(n),
                Press::Foot(n) => page.foot.get(n),
                Press::Tab(n) => page.tabs.get(n),
                _ => None,
            });
            return self.go(p, act.cloned().unwrap_or(Act::Nothing));
        }
        if self.screens.asked.get(&p.id).is_none_or(|a| a.0 != form) {
            return;
        }
        let Some((_, asked)) = self.screens.asked.remove(&p.id) else { return };
        if response == FormResponse::Closed {
            return;
        }
        let numbers: Vec<i32> = match &response {
            FormResponse::Values(v) => v.iter().map(|v| if let FormValue::Number(n) = v { n.round() as i32 } else { 0 }).collect(),
            _ => Vec::new(),
        };
        let done = match (asked, response) {
            (Asked::Claim, _) => numbers.first().ok_or(String::new()).and_then(|r| self.claim(p, Area::round(p.block_pos(), *r))).map(|said| (said, None)),
            (Asked::Rename(id), FormResponse::Values(v)) => {
                let Some(FormValue::Text(name)) = v.first() else { return };
                self.rename(p, id, name).map(|()| (String::new(), Some(Act::Land(id))))
            }
            (Asked::Edges(id, was), _) => {
                let [n, e, s, w] = numbers[..] else { return };
                match moved(&was, [n, e, s, w]) {
                    Some(to) if to == was => return self.land(p, id),
                    Some(to) => self.resize(p, id, to).map(|said| (said, None)),
                    None => Err("Nothing would be left of it".into()),
                }
            }
            (Asked::Add(id, names), FormResponse::Values(v)) => {
                let [FormValue::Choice(who), FormValue::Text(other), FormValue::Choice(level)] = &v[..] else { return };
                let other = other.trim();
                let who = if other.is_empty() { names.get(*who as usize).filter(|_| *who > 0).map(String::as_str) } else { Some(other) };
                let level = Level::ALL.get(*level as usize).copied();
                match who {
                    Some(who) => self.trust(p, id, who, level).map(|said| (said, Some(Act::People(id)))),
                    None => Err("Choose somebody, or write their name".into()),
                }
            }
            (Asked::Person(id, who), FormResponse::Button(n)) => match self.trust(p, id, &who, Level::ALL.get(n as usize).copied()) {
                Ok(said) => Ok((said, Some(Act::People(id)))),
                Err(why) => Err(why),
            },
            (Asked::GiveUp(id), response) => match panels::confirmed(&response) {
                true => self.give_up(p, id).map(|said| (said, None)),
                false => return self.land(p, id),
            },
            _ => return,
        };
        match done {
            Ok((said, next)) => {
                if !said.is_empty() {
                    p.send_message(&format!("§a{said}"));
                }
                if let Some(next) = next {
                    self.go(p, next);
                }
            }
            Err(why) => p.send_message(&format!("§c{why}")),
        }
    }
}

fn c_here(h: &Homestead, p: &Player, id: u32) -> bool {
    h.lands.get(id).is_some_and(|c| c.area.holds(p.block_pos()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_go_out_and_in() {
        let a = Area::round(BlockPos::new(0, 64, 0), 4);
        assert_eq!(moved(&a, [1, 2, 3, 4]), Some(Area { north: -5, east: 6, south: 7, west: -8, ..a }));
        assert_eq!(moved(&a, [-5, 0, -4, 0]), None);
    }

    #[test]
    fn the_help_fits_two_pages() {
        let panel = Panel::new("Land", Body::Text(HELP.into()));
        assert!(panels::too_long(&panel).is_empty());
    }
}
