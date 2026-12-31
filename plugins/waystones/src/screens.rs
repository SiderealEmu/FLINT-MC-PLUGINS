//! What players see: the list of places to go, and the settings of a stone, as drawn panels
//! (`panels`), the same for both editions.

use crate::content::{self, DYES, Part};
use crate::names;
use crate::plugin::{Waystones, use_up};
use crate::store::{Access, Known, Point, dim_name, pos};
use crate::travel::{Dest, Via};
use flint_plugin::prelude::*;
use flint_plugin::{FormField, TextField};
use panels::{Body, Card, Panel, Press, Tone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Near,
    Recent,
}

/// Which places a list holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Places {
    Known,
    Share(u8),
}

/// A list of places as a player looks at it.
#[derive(Clone, Debug)]
pub struct View {
    pub via: Via,
    pub places: Places,
    /// The place the list is turned to.
    pub row: usize,
    pub edit: bool,
    pub query: String,
    pub dim: Option<u8>,
}

impl View {
    pub fn new(via: Via, places: Places) -> View {
        View { via, places, row: 0, edit: false, query: String::new(), dim: None }
    }
}

/// What a button does.
#[derive(Clone, Debug)]
pub enum Act {
    Nothing,
    List(View),
    Go(Dest, Via),
    Sort(View),
    Search(View),
    Detail(i64, View),
    Favourite(i64, View),
    Hide(i64, View),
    Settings(i64),
    Rename(i64),
    Access(i64),
    Guests(i64),
    Guest(i64, String, String, bool),
    TakeMod(i64, usize),
    TakeShard(i64, usize),
    PickMode(i64),
    PowerMode(i64),
}

/// The page a player has open. It is shown again when a click on it does nothing, because it is
/// gone then.
pub struct Open {
    page: Page,
    /// The row its list is turned to.
    row: usize,
}

/// A question with text to fill in.
pub enum Ask {
    Search(View),
    Name { id: i64, first: bool },
    Tether { uuid: String, name: String },
}

/// Something to click: how it looks, what a click does and what its small wheel does.
#[derive(Clone)]
struct Entry {
    card: Card,
    act: Act,
    alt: Option<Act>,
}

/// `icon`: one of the plugin's own, or one every plugin has.
fn entry(icon: &str, name: &str, act: Act) -> Entry {
    let own = content::ICONS.iter().any(|i| i.0 == icon);
    Entry { card: Card::new(&format!("{}:{icon}", if own { "waystones" } else { "flint_panels" }), name), act, alt: None }
}

impl Entry {
    fn value(mut self, value: &str) -> Entry {
        self.card = self.card.value(value);
        self
    }
    fn about(mut self, line: &str) -> Entry {
        self.card = self.card.about(line);
        self
    }
    fn tone(mut self, tone: Tone) -> Entry {
        self.card = self.card.tone(tone);
        self
    }
    /// The item Java shows in place of the icon.
    fn item(mut self, id: &str) -> Entry {
        self.card = self.card.item(id);
        self
    }
}

/// A place in a list: its block, or the plugin's picture of it.
fn place(q: &Point, name: &str, act: Act) -> Entry {
    let icon = match q.part {
        Part::Way { .. } => "waystone",
        Part::Share { .. } => "sharestone",
        Part::Port(_) => "portstone",
        Part::Plate => "plate",
    };
    entry(icon, name, act).item(&q.part.id())
}

#[derive(Clone, Default)]
struct Page {
    title: String,
    /// Places to go, on stones beside a dial, instead of a list.
    dial: bool,
    /// A line over the list.
    note: String,
    rows: Vec<Entry>,
    /// Up to two buttons below: a long list needs the other two to turn its pages.
    foot: Vec<Entry>,
    tabs: Vec<Entry>,
}

impl Page {
    fn panel(&self) -> Panel {
        let cards = |e: &[Entry]| e.iter().map(|e| e.card.clone()).collect::<Vec<_>>();
        let mut panel = Panel::new(&format!("§6{}", self.title), if self.dial { Body::Dial(cards(&self.rows)) } else { Body::Rows(cards(&self.rows)) });
        panel.note = self.note.clone();
        panel.foot = cards(&self.foot).into_iter().map(Some).collect();
        panel.tabs = cards(&self.tabs);
        panel
    }
}

impl Waystones {
    fn show(&mut self, p: &Player, page: Page) {
        self.show_at(p, page, 0);
    }

    fn show_at(&mut self, p: &Player, page: Page, row: usize) {
        match self.panels.show_at(p, page.panel(), row) {
            Ok(()) => {
                self.open.insert(p.id, Open { page, row });
            }
            Err(e) => flint_plugin::warn!("a page could not be shown: {e}"),
        }
    }

    /// Something on the page was clicked.
    pub fn pressed(&mut self, p: &Player, press: Press) {
        let Some(o) = self.open.get(&p.id) else { return };
        let entry = match press {
            Press::Card(n) | Press::More(n) => o.page.rows.get(n),
            Press::Foot(n) => o.page.foot.get(n),
            Press::Tab(n) => o.page.tabs.get(n),
            Press::In(_) | Press::Closed => {
                self.open.remove(&p.id);
                return;
            }
        };
        let act = entry.map_or(Act::Nothing, |e| e.alt.clone().filter(|_| matches!(press, Press::More(_))).unwrap_or(e.act.clone()));
        if matches!(act, Act::Nothing) {
            let (page, row) = (o.page.clone(), o.row);
            return self.show_at(p, page, row);
        }
        self.open.remove(&p.id);
        // A long page of settings stays turned to where it was clicked.
        self.row = if let Press::Card(n) = press { n } else { 0 };
        self.act(p, act);
        self.row = 0;
    }

    fn act(&mut self, p: &Player, act: Act) {
        match act {
            Act::Nothing => {}
            Act::List(v) => self.show_list(p, v),
            Act::Go(dest, via) => {
                if let Via::Stone(s) = via {
                    // They may have walked off with the page open.
                    if p.location.distance(&pos(s).center()) > 9.0 {
                        p.send_message("§cYou're too far from the waystone.");
                        return;
                    }
                }
                self.depart(p, dest, via);
            }
            Act::Sort(v) => {
                let s = self.sorts.entry(p.uuid.clone()).or_insert(Sort::Name);
                *s = match s {
                    Sort::Name => Sort::Near,
                    Sort::Near => Sort::Recent,
                    Sort::Recent => Sort::Name,
                };
                self.show_list(p, v);
            }
            Act::Search(v) => {
                let f = Form::input("Search Waystones").text("Name", "home", &v.query).submit("Search");
                self.ask(p, &f, Ask::Search(v));
            }
            Act::Detail(id, v) => self.show_detail(p, id, v),
            Act::Favourite(id, v) => {
                let k = self.store.known(&p.uuid, id).unwrap_or_default();
                self.store.set_known(&p.uuid, id, Known { favourite: !k.favourite, ..k });
                self.show_detail(p, id, v);
            }
            Act::Hide(id, v) => {
                let k = self.store.known(&p.uuid, id).unwrap_or_default();
                self.store.set_known(&p.uuid, id, Known { hidden: !k.hidden, ..k });
                self.show_list(p, v);
            }
            Act::Settings(id) => self.show_settings(p, id),
            Act::Rename(id) if self.may_edit(p, id) => self.ask_name(p, id, false),
            Act::Access(id) if self.may_edit(p, id) => {
                let global = p.has_permission("waystones.global");
                self.store.change(id, |s| {
                    s.access = match s.access {
                        Access::Found if s.owner.is_some() => Access::Private,
                        Access::Found | Access::Private if global => Access::Global,
                        _ => Access::Found,
                    }
                });
                self.announce(id, false);
                self.show_settings(p, id);
            }
            Act::Guests(id) => self.show_guests(p, id),
            Act::Guest(id, uuid, name, welcome) if self.may_edit(p, id) => {
                self.store.set_guest(id, &uuid, &name, welcome);
                if let Some(q) = server::player_by_uuid(&uuid).filter(|_| welcome) {
                    q.send_message(&format!("§7{} granted you access to waystone §b{}§7.", p.name, self.dest_name(&Dest::Point(id))));
                }
                self.show_guests(p, id);
            }
            Act::TakeMod(id, n) if self.may_edit(p, id) => {
                let item = self.store.points.get(&id).and_then(|s| s.mods.get(n).cloned());
                if let Some(item) = item {
                    self.store.change(id, |s| {
                        s.mods.remove(n);
                    });
                    let _ = p.give(&item, 1);
                }
                self.show_settings(p, id);
            }
            Act::TakeShard(id, n) if self.may_edit(p, id) => {
                let to = self.store.points.get(&id).and_then(|s| s.shards.get(n).copied());
                if let Some(to) = to {
                    self.store.change(id, |s| {
                        s.shards.remove(n);
                    });
                    let _ = p.give_stack(&self.attuned(to));
                }
                self.show_settings(p, id);
            }
            Act::PickMode(id) if self.may_edit(p, id) => {
                self.store.change(id, |s| s.pick = s.pick.next());
                self.show_settings(p, id);
            }
            Act::PowerMode(id) if self.may_edit(p, id) => {
                self.store.change(id, |s| s.power = s.power.next());
                self.show_settings(p, id);
            }
            _ => p.send_message("§cYou don't have permission to edit this waystone."),
        }
    }

    // ----- the list of places -----

    pub fn show_list(&mut self, p: &Player, v: View) {
        let sort = self.sorts.get(&p.uuid).copied().unwrap_or(Sort::Name);
        let here = match v.via {
            Via::Stone(s) => self.store.at(s).map(|p| p.id),
            _ => None,
        };
        let mut all: Vec<(&Point, Known)> = match v.places {
            Places::Known => self.store.reachable(&p.uuid),
            Places::Share(c) => self
                .store
                .points
                .values()
                .filter(|q| q.part == Part::Share { color: c, top: false } && !q.packed)
                .map(|q| (q, self.store.known(&p.uuid, q.id).unwrap_or_default()))
                .collect(),
        };
        all.retain(|(q, k)| Some(q.id) != here && (v.edit || !k.hidden));
        let mut dims: Vec<u8> = all.iter().map(|(q, _)| q.at.0).collect();
        dims.sort_unstable();
        dims.dedup();
        let total = all.len();
        let query = v.query.to_lowercase();
        all.retain(|(q, _)| v.dim.is_none_or(|d| d == q.at.0) && q.name.to_lowercase().contains(&query));
        let far = |q: &Point| pos(q.at).center().distance(&p.location);
        all.sort_by(|(a, ka), (b, kb)| {
            kb.favourite.cmp(&ka.favourite).then_with(|| match sort {
                Sort::Name => std::cmp::Ordering::Equal,
                Sort::Near => far(a).total_cmp(&far(b)),
                Sort::Recent => kb.last.cmp(&ka.last),
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then(a.id.cmp(&b.id))
        });

        // The farthest place is at the edge of the dial, and near ones have more room than far ones.
        let edge = all.iter().map(|(q, _)| far(q)).filter(|d| d.is_finite()).fold(1.0, f64::max);
        let mut page = Page { dial: true, ..Page::default() };
        if v.places == Places::Known && !v.edit && v.via != Via::PortalScroll && self.store.memorials.contains_key(&p.uuid) {
            page.rows.push(entry("soul", "§dDeath Location", Act::Go(Dest::Memorial, v.via.clone())).item(content::MEMORIAL_CHARM).value("§7Free, one-time use"));
        }
        for (q, k) in &all {
            let dest = Dest::Point(q.id);
            let price = self.price(p, &dest, &v.via);
            let d = far(q);
            let away = if d.is_finite() { format!("{}m", d.round()) } else { dim_name(q.at.0).to_string() };
            let mark = if k.favourite { "§e* " } else { "" };
            let color = if k.hidden { "§8" } else if let Part::Share { color, .. } = q.part { DYES[color as usize].2 } else { "§b" };
            let detail = Act::Detail(q.id, View { row: page.rows.len(), ..v.clone() });
            let mut e = place(q, &format!("{mark}{color}{}", q.name), if v.edit { detail.clone() } else { Act::Go(dest, v.via.clone()) })
                .value(&format!("§a{} §8- §7{away}", self.price_text(price)));
            e.card.tone = if k.favourite { Tone::Gold } else if k.hidden { Tone::Dark } else { Tone::Grey };
            if d.is_finite() {
                let (to, out) = (pos(q.at).center(), (d / edge).sqrt() / d.max(1.0));
                e.card = e.card.lies(((to.x - p.location.x) * out) as f32, ((to.z - p.location.z) * out) as f32);
            }
            if !v.edit {
                e.card = e.card.more();
            }
            // Bedrock has room for two lines.
            if p.edition == Edition::Java {
                e = e.about(&format!("§7{} §8{} {} {}", dim_name(q.at.0), q.at.1, q.at.2, q.at.3));
                if q.access == Access::Global {
                    e = e.about("§bGlobal");
                }
                if k.hidden {
                    e = e.about("§8Hidden");
                }
            }
            e.alt = Some(detail);
            page.rows.push(e);
        }
        let by = ["A–Z", "Nearest", "Recent"][sort as usize];
        if total > 0 || v.edit {
            let e = if v.edit { entry("right", "Done", Act::List(View { edit: false, row: 0, ..v.clone() })).tone(Tone::Green) } else { entry("list", "Edit List", Act::List(View { edit: true, row: 0, ..v.clone() })) };
            page.foot.push(e.about("§7Manage favorites and hidden waystones"));
        }
        if let Some(id) = here.filter(|&id| self.may_edit(p, id)) {
            page.foot.push(entry("gear", "Settings", Act::Settings(id)).about("§7Configure this waystone"));
        }
        if total > 1 {
            page.tabs.push(entry("sort", "Sort", Act::Sort(View { row: 0, ..v.clone() })).about(&format!("§7Sort: {by}")));
        }
        if dims.len() > 1 || v.dim.is_some() {
            let next = match v.dim {
                None => dims.first().copied(),
                Some(d) => dims.iter().copied().find(|&n| n > d),
            };
            let e = entry("compass", "Dimension", Act::List(View { dim: next, row: 0, ..v.clone() }));
            page.tabs.push(e.tone(if v.dim.is_some() { Tone::Blue } else { Tone::Grey }));
        }
        if total > 8 || !v.query.is_empty() {
            let e = entry("find", "Search", Act::Search(View { row: 0, ..v.clone() }));
            page.tabs.push(e.tone(if v.query.is_empty() { Tone::Grey } else { Tone::Blue }));
        }
        if page.rows.is_empty() {
            let (title, more) = if total > 0 {
                ("No matching waystones".into(), "Try another search")
            } else if let Places::Share(c) = v.places {
                (format!("No other {} sharestones", DYES[c as usize].1.to_lowercase()), "Place a second one to link them")
            } else {
                ("No waystones discovered".into(), "Explore villages or craft one")
            };
            page.rows.push(entry("info", &format!("§f{title}"), Act::Nothing).value(&format!("§7{more}")).tone(Tone::Dark));
        }
        let shown = v.dim.map_or("All dimensions", dim_name);
        page.note = match (total, v.query.as_str()) {
            (0, _) => String::new(),
            (_, "") => format!("§7{shown} · {by}"),
            (_, q) => format!("§7Search: §f{q}"),
        };
        page.title = match (&v.via, here) {
            _ if v.edit => "EDIT WAYSTONES".into(),
            (Via::PortalScroll, _) => "OPEN PORTAL TO".into(),
            (_, Some(id)) => self.store.points[&id].name.clone(),
            _ => "WAYSTONES".into(),
        };
        self.show_at(p, page, v.row);
    }

    fn show_detail(&mut self, p: &Player, id: i64, v: View) {
        let Some(q) = self.store.points.get(&id).cloned() else { return self.show_list(p, v) };
        let k = self.store.known(&p.uuid, id).unwrap_or_default();
        let dest = Dest::Point(id);
        let price = self.price_text(self.price(p, &dest, &v.via));
        let owner = if q.owner_name.is_empty() { "None" } else { &q.owner_name };
        let mut rows = vec![
            entry("go", "Teleport", Act::Go(dest, v.via.clone())).value(&format!("§7{price}")).tone(Tone::Green),
            entry("star", if k.favourite { "Remove Favorite" } else { "Add Favorite" }, Act::Favourite(id, v.clone()))
                .value("§7Pinned to top of list")
                .tone(if k.favourite { Tone::Gold } else { Tone::Grey }),
            entry(if k.hidden { "eye" } else { "hide" }, if k.hidden { "Unhide" } else { "Hide" }, Act::Hide(id, v.clone())).value("§7Only affects your list"),
        ];
        if self.may_edit(p, id) {
            rows.push(entry("gear", "Settings", Act::Settings(id)).value("§7Name, access, and effects"));
        }
        rows.push(entry("people", &format!("{} {owner}", if q.natural { "Discovered by" } else { "Owner:" }), Act::Nothing).value(&format!("§7{}, {}, {}", q.at.1, q.at.2, q.at.3)).tone(Tone::Dark));
        self.show(p, Page { title: q.name, note: format!("§7{}", dim_name(q.at.0)), rows, foot: vec![entry("left", "Back", Act::List(v))], ..Page::default() });
    }

    /// The shards of a plate that lets its traveller pick.
    pub fn show_plate_choice(&mut self, p: &Player, plate: &Point) {
        let rows = plate
            .shards
            .iter()
            .filter_map(|id| self.store.points.get(id).filter(|q| !q.packed))
            .map(|q| place(q, &format!("§b{}", q.name), Act::Go(Dest::Point(q.id), Via::Plate(plate.at))).value(&format!("§7{}", dim_name(q.at.0))))
            .collect();
        self.show(p, Page { title: "CHOOSE DESTINATION".into(), dial: true, rows, ..Page::default() });
    }

    // ----- settings -----

    /// Whether a player may change a stone.
    pub fn may_edit(&self, p: &Player, id: i64) -> bool {
        self.store.points.get(&id).is_some_and(|s| s.owner.as_deref() == Some(&p.uuid)) || p.has_permission("waystones.admin")
    }

    pub fn show_settings(&mut self, p: &Player, id: i64) {
        let Some(s) = self.store.points.get(&id).cloned() else { return };
        if !self.may_edit(p, id) {
            p.send_message(&format!("§b{}§7 {}.", s.name, if s.natural { "has no owner".into() } else { format!("is owned by {}", s.owner_name) }));
            return;
        }
        let mut rows = vec![entry("tag", "Rename", Act::Rename(id)).value(&format!("§b{}", s.name))];
        if matches!(s.part, Part::Way { .. }) {
            rows.push(entry("lock", "Access", Act::Access(id)).value(s.access.title()));
            if s.access == Access::Private {
                let n = self.store.guests.get(&id).map_or(0, |g| g.len());
                rows.push(entry("people", "Invited Players", Act::Guests(id)).value(&format!("§7{n} invited")));
            }
        }
        if s.part == Part::Plate {
            rows.push(entry("list", "Selection Mode", Act::PickMode(id)).value(&format!("§7{}", s.pick.title())));
            rows.push(entry("power", "Redstone", Act::PowerMode(id)).value(&format!("§7{}", s.power.title())));
            for (n, to) in s.shards.iter().enumerate() {
                let to = self.dest_name(&Dest::Point(*to));
                rows.push(entry("go", &format!("§dTo {to}"), Act::TakeShard(id, n)).item(content::ATTUNED_SHARD).value("§7Click to remove shard"));
            }
        }
        for (n, m) in s.mods.iter().enumerate() {
            let what = content::modifier(m).map_or("none", |m| m.1);
            rows.push(entry("star", &format!("§a{what}§7 on arrival"), Act::TakeMod(id, n)).item(m).value("§7Click to remove"));
        }
        let help = |rows: &mut Vec<Entry>, title: &str, short: &str, long: &[&str]| {
            let e = entry("info", title, Act::Nothing).value(&format!("§7{short}")).tone(Tone::Dark);
            rows.push(if p.edition == Edition::Java { long.iter().fold(e, |e, l| e.about(&format!("§7{l}"))) } else { e });
        };
        if s.part == Part::Plate {
            help(&mut rows, "Add Destination", "Use an Attuned Shard on this plate", &[]);
        }
        help(&mut rows, "Arrival Effects", "Sneak-use a modifier item on it", &["Feather: Slow Falling", "Sugar: Speed, and more"]);
        self.show_at(p, Page { title: s.name, note: format!("§7{}", s.part.title()), rows, ..Page::default() }, self.row);
    }

    fn show_guests(&mut self, p: &Player, id: i64) {
        let Some(s) = self.store.points.get(&id).cloned() else { return };
        let mut rows = Vec::new();
        let guests = self.store.guests.get(&id).cloned().unwrap_or_default();
        let mut list: Vec<(&String, &String)> = guests.iter().collect();
        list.sort_by_key(|(_, name)| name.to_lowercase());
        for (uuid, name) in list {
            rows.push(entry("people", &format!("§a{name}"), Act::Guest(id, uuid.clone(), name.clone(), false)).value("§7Click to revoke access").tone(Tone::Green));
        }
        for q in server::online_players() {
            if s.owner.as_deref() != Some(&q.uuid) && !guests.contains_key(&q.uuid) {
                rows.push(entry("plus", &format!("§f{}", q.name), Act::Guest(id, q.uuid, q.name, true)).value("§7Click to invite"));
            }
        }
        if rows.is_empty() {
            rows.push(entry("info", "No players to invite", Act::Nothing).value("§7No other players online").tone(Tone::Dark));
        }
        let page = Page { title: "INVITED PLAYERS".into(), note: format!("§7{}", s.name), rows, foot: vec![entry("left", "Back", Act::Settings(id))], ..Page::default() };
        self.show_at(p, page, self.row);
    }

    // ----- questions -----

    fn ask(&mut self, p: &Player, form: &Form, what: Ask) {
        match panels::show_form(p, form) {
            Ok(n) => {
                self.asks.insert(p.id, (n, what));
            }
            Err(e) => flint_plugin::warn!("a question could not be shown: {e}"),
        }
    }

    pub fn ask_name(&mut self, p: &Player, id: i64, first: bool) {
        let Some(s) = self.store.points.get(&id) else { return };
        let field = FormField::Text(TextField { label: "Name".into(), placeholder: "Enter waystone name".into(), initial: s.name.clone(), max_length: 32 });
        let mut form = Form::input(&s.part.title());
        if let Form::Input(f) = &mut form {
            f.fields.push(field);
        }
        self.ask(p, &form.submit("Save"), Ask::Name { id, first });
    }

    pub fn ask_tether(&mut self, to: &Player, from: &Player) {
        let f = Form::confirm("Tether Feather", &format!("{} wants to link a Tether Feather with you. Either of you will be able to teleport to the other at any time.", from.name), "Accept", "Decline");
        self.ask(to, &f, Ask::Tether { uuid: from.uuid.clone(), name: from.name.clone() });
    }

    pub fn answered(&mut self, p: &Player, number: u32, response: FormResponse) {
        if let Some(press) = self.panels.answered(p, number, &response) {
            return self.pressed(p, press);
        }
        if self.asks.get(&p.id).is_none_or(|a| a.0 != number) {
            return;
        }
        let (_, ask) = self.asks.remove(&p.id).unwrap();
        let text = match &response {
            FormResponse::Values(v) => v.iter().find_map(|v| if let FormValue::Text(t) = v { Some(t.clone()) } else { None }),
            _ => None,
        };
        match ask {
            Ask::Search(v) => {
                if let Some(t) = text {
                    self.show_list(p, View { query: names::clean(&t).unwrap_or_default(), row: 0, ..v });
                }
            }
            Ask::Name { id, first } => {
                if !first && !self.may_edit(p, id) {
                    return;
                }
                let Some(old) = self.store.points.get(&id).map(|s| s.name.clone()) else { return };
                let name = text.and_then(|t| names::clean(&t)).unwrap_or(old.clone());
                if name != old {
                    self.store.change(id, |s| s.name = name.clone());
                    self.announce(id, false);
                }
                if name != old || first {
                    p.send_message(&format!("§7Waystone named §b{name}§7."));
                }
            }
            Ask::Tether { uuid, name } => {
                let Some(from) = server::player_by_uuid(&uuid) else {
                    p.send_message(&format!("§c{name} is no longer online."));
                    return;
                };
                if !panels::confirmed(&response) {
                    from.send_message(&format!("§7{} declined your tether request.", p.name));
                    return;
                }
                if !use_up(from.id, content::TETHER_FEATHER, Some(("ws_tether", crate::plugin::UNMARKED))) {
                    p.send_message(&format!("§c{name} no longer has the Tether Feather."));
                    return;
                }
                match self.store.add_tether((&from.uuid, &from.name), (&p.uuid, &p.name)) {
                    Ok(id) => {
                        for (who, other) in [(&from, p), (p, &from)] {
                            let _ = who.give_stack(&crate::data::put(ItemStack::new(content::TETHER_FEATHER, 1), &[("ws_tether", id)]).lore(&format!("§7Linked to §b{}", other.name)));
                            who.send_message(&format!("§dTether linked with {}. Use the feather to teleport to them.", other.name));
                        }
                    }
                    Err(e) => flint_plugin::error!("a tether could not be kept: {e}"),
                }
            }
        }
    }
}
