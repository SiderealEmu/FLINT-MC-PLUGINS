//! What players see: the list of places to go, and the settings of a stone. Java players
//! get item menus, Bedrock players forms, from the same pages.

use crate::content::{self, DYES, Part};
use crate::names;
use crate::plugin::{Waystones, use_up};
use crate::store::{Access, Known, Point, dim_name, pos};
use crate::travel::{Dest, Via};
use flint_plugin::prelude::*;
use flint_plugin::{FormField, TextField};
use std::collections::HashMap;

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
    pub page: usize,
    pub edit: bool,
    pub query: String,
    pub dim: Option<u8>,
}

impl View {
    pub fn new(via: Via, places: Places) -> View {
        View { via, places, page: 0, edit: false, query: String::new(), dim: None }
    }
}

/// What a button does.
#[derive(Clone, Debug)]
pub enum Act {
    Nothing,
    Close,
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

/// The page a player has open: what each slot (Java) or button (Bedrock) does.
pub struct Open {
    number: u32,
    menu: bool,
    acts: HashMap<u32, (Act, Option<Act>)>,
}

/// A question with text to fill in.
pub enum Ask {
    Search(View),
    Name { id: i64, first: bool },
    Tether { uuid: String, name: String },
}

struct Entry {
    icon: String,
    title: String,
    lore: Vec<String>,
    act: Act,
    /// What a right click does (Java).
    alt: Option<Act>,
}

fn entry(icon: &str, title: &str, act: Act) -> Entry {
    let icon = if icon.contains(':') { icon.to_string() } else { format!("minecraft:{icon}") };
    Entry { icon, title: title.to_string(), lore: Vec::new(), act, alt: None }
}

impl Entry {
    fn lore(mut self, line: impl Into<String>) -> Entry {
        self.lore.push(line.into());
        self
    }
}

struct Page {
    title: String,
    body: String,
    main: Vec<Entry>,
    /// Buttons in the last row.
    nav: Vec<Entry>,
}

const JAVA_PAGE: usize = 45;
const BEDROCK_PAGE: usize = 20;

impl Waystones {
    fn show(&mut self, p: &Player, page: Page) {
        let mut acts = HashMap::new();
        let menu = p.edition == Edition::Java;
        let shown = if menu {
            let rows = page.main.len().min(JAVA_PAGE).div_ceil(9).max(1);
            let mut m = ItemMenu::new(&page.title, rows as u8 + 1);
            let indent = (9 - page.nav.len().min(9)) as u32 / 2;
            let nav = page.nav.into_iter().take(9).enumerate().map(|(i, e)| (rows as u32 * 9 + indent + i as u32, e));
            for (slot, e) in page.main.into_iter().take(JAVA_PAGE).enumerate().map(|(i, e)| (i as u32, e)).chain(nav) {
                let mut s = ItemStack::new(&e.icon, 1).named(&format!("§r{}", e.title));
                for l in &e.lore {
                    s = s.lore(&format!("§r{l}"));
                }
                m = m.item(slot, s);
                acts.insert(slot, (e.act, e.alt));
            }
            p.show_menu(&m)
        } else {
            let mut f = Form::menu(&page.title, &page.body);
            for (i, e) in page.main.into_iter().take(BEDROCK_PAGE).chain(page.nav).enumerate() {
                let text = match e.lore.first() {
                    Some(l) => format!("{}\n{l}", e.title),
                    None => e.title,
                };
                f = f.button(&text);
                acts.insert(i as u32, (e.act, e.alt));
            }
            p.show_form(&f)
        };
        match shown {
            Ok(number) => {
                self.open.insert(p.id, Open { number, menu, acts });
            }
            Err(e) => flint_plugin::warn!("a page could not be shown: {e}"),
        }
    }

    /// A slot was clicked or a button pressed.
    pub fn pressed(&mut self, p: &Player, number: u32, menu: bool, slot: u32, alt: bool) {
        let Some(o) = self.open.get(&p.id).filter(|o| o.number == number && o.menu == menu) else { return };
        let Some((act, other)) = o.acts.get(&slot) else { return };
        let act = if alt { other.clone().unwrap_or(act.clone()) } else { act.clone() };
        if matches!(act, Act::Nothing) {
            return;
        }
        self.open.remove(&p.id);
        // A page that leads to another is replaced by it; anything else closes it.
        if menu && matches!(act, Act::Close | Act::Go(..) | Act::Search(_) | Act::Rename(_)) {
            p.close_menu();
        }
        self.act(p, act);
    }

    pub fn page_closed(&mut self, player: i32, number: u32, menu: bool) {
        if self.open.get(&player).is_some_and(|o| o.number == number && o.menu == menu) {
            self.open.remove(&player);
        }
    }

    fn act(&mut self, p: &Player, act: Act) {
        match act {
            Act::Nothing | Act::Close => {}
            Act::List(v) => self.show_list(p, v),
            Act::Go(dest, via) => {
                if let Via::Stone(s) = via {
                    // They may have walked off with the page open.
                    if p.location.distance(&pos(s).center()) > 9.0 {
                        p.send_message("§cYou are too far from the stone.");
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
                let f = Form::input("Find a place").text("Part of its name", "home", &v.query).submit("Search");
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
                    q.send_message(&format!("§7{} lets you use the waystone §b{}§7.", p.name, self.dest_name(&Dest::Point(id))));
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
            _ => p.send_message("§cThat is not yours to change."),
        }
    }

    // ----- the list of places -----

    pub fn show_list(&mut self, p: &Player, mut v: View) {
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

        let size = if p.edition == Edition::Java { JAVA_PAGE } else { BEDROCK_PAGE };
        let memorial = v.places == Places::Known && v.page == 0 && !v.edit && v.via != Via::PortalScroll && self.store.memorials.contains_key(&p.uuid);
        let pages = all.len().div_ceil(size - 1).max(1);
        v.page = v.page.min(pages - 1);
        let mut main = Vec::new();
        if memorial {
            main.push(
                entry(content::MEMORIAL_CHARM, "§dWhere you died", Act::Go(Dest::Memorial, v.via.clone())).lore("§7Free, and only once"),
            );
        }
        for (q, k) in all.iter().skip(v.page * (size - 1)).take(size - 1) {
            let dest = Dest::Point(q.id);
            let price = self.price(p, &dest, &v.via);
            let d = far(q);
            let away = if d.is_finite() { format!("{} blocks", d.round()) } else { "another dimension".into() };
            let mark = if k.favourite { "§e★ " } else { "" };
            let color = if k.hidden { "§8" } else if let Part::Share { color, .. } = q.part { DYES[color as usize].2 } else { "§b" };
            let detail = Act::Detail(q.id, v.clone());
            let mut e = entry(&q.part.id(), &format!("{mark}{color}{}", q.name), if v.edit { detail.clone() } else { Act::Go(dest, v.via.clone()) })
                .lore(format!("{} §8- §7{away} §8- §a{}", dim_name(q.at.0), self.price_text(price)))
                .lore(format!("§8{} {} {}", q.at.1, q.at.2, q.at.3));
            if q.access == Access::Global {
                e = e.lore("§bGlobal");
            }
            if k.hidden {
                e = e.lore("§8Hidden from your list");
            }
            if !v.edit {
                e = e.lore("§8Right-click for more");
            }
            e.alt = Some(detail);
            main.push(e);
        }
        let mut nav = Vec::new();
        if v.page > 0 {
            nav.push(entry("arrow", "§fPrevious page", Act::List(View { page: v.page - 1, ..v.clone() })));
        }
        if total > 1 {
            let by = ["by name", "nearest first", "last used first"][sort as usize];
            nav.push(entry("hopper", &format!("§fSorted {by}"), Act::Sort(View { page: 0, ..v.clone() })));
        }
        if dims.len() > 1 || v.dim.is_some() {
            let next = match v.dim {
                None => dims.first().copied(),
                Some(d) => dims.iter().copied().find(|&n| n > d),
            };
            nav.push(entry("compass", &format!("§fShowing: {}", v.dim.map_or("all dimensions".into(), dim_name)), Act::List(View { dim: next, page: 0, ..v.clone() })));
        }
        if total > 8 || !v.query.is_empty() {
            let title = if v.query.is_empty() { "§fSearch".to_string() } else { format!("§fSearch: \"{}\"", v.query) };
            nav.push(entry("name_tag", &title, Act::Search(View { page: 0, ..v.clone() })));
        }
        if total > 0 || v.edit {
            let title = if v.edit { "§aDone" } else { "§fEdit the list" };
            nav.push(entry("writable_book", title, Act::List(View { edit: !v.edit, page: 0, ..v.clone() })));
        }
        if let Some(id) = here.filter(|&id| self.may_edit(p, id)) {
            nav.push(entry("comparator", "§fThis stone's settings", Act::Settings(id)));
        }
        nav.push(entry("barrier", "§cClose", Act::Close));
        if v.page + 1 < pages {
            nav.push(entry("arrow", "§fNext page", Act::List(View { page: v.page + 1, ..v.clone() })));
        }
        let body = if total > 0 && !main.is_empty() {
            String::new()
        } else if total > 0 {
            "Nothing here has that name.".into()
        } else if let Places::Share(c) = v.places {
            format!("There is no other {} sharestone yet.", DYES[c as usize].1.to_lowercase())
        } else {
            "You have not found another waystone yet. They stand in villages and in the wild, or build one.".into()
        };
        if main.is_empty() {
            main.push(entry("paper", &format!("§7{body}"), Act::Nothing));
        }
        let title = match (&v.via, here) {
            _ if v.edit => "Your places".into(),
            (Via::PortalScroll, _) => "Open a portal to...".into(),
            (_, Some(id)) => self.store.points[&id].name.clone(),
            _ => "Where to?".into(),
        };
        self.show(p, Page { title, body, main, nav });
    }

    fn show_detail(&mut self, p: &Player, id: i64, v: View) {
        let Some(q) = self.store.points.get(&id).cloned() else { return self.show_list(p, v) };
        let k = self.store.known(&p.uuid, id).unwrap_or_default();
        let dest = Dest::Point(id);
        let price = self.price_text(self.price(p, &dest, &v.via));
        let mut main = vec![
            entry("ender_pearl", "§aGo there", Act::Go(dest, v.via.clone())).lore(format!("§7{price}")),
            entry("nether_star", if k.favourite { "§eNo longer a favourite" } else { "§eMake it a favourite" }, Act::Favourite(id, v.clone())).lore("§7Favourites come first"),
            entry("ender_eye", if k.hidden { "§fShow it in the list" } else { "§fHide it from the list" }, Act::Hide(id, v.clone())),
        ];
        if self.may_edit(p, id) {
            main.push(entry("comparator", "§fSettings", Act::Settings(id)));
        }
        let owner = if q.owner_name.is_empty() { "nobody".into() } else { q.owner_name.clone() };
        let body = format!("{} at {} {} {}\n§r{}: {owner}", dim_name(q.at.0), q.at.1, q.at.2, q.at.3, if q.natural { "Found by" } else { "Owner" });
        let mut about = entry("map", &format!("§b{}", q.name), Act::Nothing);
        about.lore = body.lines().map(|l| format!("§7{l}")).collect();
        if p.edition == Edition::Java {
            main.insert(0, about);
        }
        let nav = vec![entry("arrow", "§fBack", Act::List(v)), entry("barrier", "§cClose", Act::Close)];
        self.show(p, Page { title: q.name, body, main, nav });
    }

    /// The shards of a plate that lets its traveller pick.
    pub fn show_plate_choice(&mut self, p: &Player, plate: &Point) {
        let main = plate
            .shards
            .iter()
            .filter_map(|id| self.store.points.get(id).filter(|q| !q.packed))
            .map(|q| entry(&q.part.id(), &format!("§b{}", q.name), Act::Go(Dest::Point(q.id), Via::Plate(plate.at))).lore(dim_name(q.at.0)))
            .collect();
        self.show(p, Page { title: "Where to?".into(), body: String::new(), main, nav: vec![entry("barrier", "§cClose", Act::Close)] });
    }

    // ----- settings -----

    /// Whether a player may change a stone.
    pub fn may_edit(&self, p: &Player, id: i64) -> bool {
        self.store.points.get(&id).is_some_and(|s| s.owner.as_deref() == Some(&p.uuid)) || p.has_permission("waystones.admin")
    }

    pub fn show_settings(&mut self, p: &Player, id: i64) {
        let Some(s) = self.store.points.get(&id).cloned() else { return };
        if !self.may_edit(p, id) {
            p.send_message(&format!("§b{}§7 {}.", s.name, if s.natural { "belongs to nobody".into() } else { format!("belongs to {}", s.owner_name) }));
            return;
        }
        let mut main = vec![entry("name_tag", "§fRename", Act::Rename(id)).lore(format!("§b{}", s.name))];
        if matches!(s.part, Part::Way { .. }) {
            main.push(entry("spyglass", "§fWho may come here", Act::Access(id)).lore(s.access.title()));
            if s.access == Access::Private {
                let n = self.store.guests.get(&id).map_or(0, |g| g.len());
                main.push(entry("player_head", "§fInvited players", Act::Guests(id)).lore(format!("§7{n} invited")));
            }
        }
        if s.part == Part::Plate {
            main.push(entry("clock", "§fWith several shards", Act::PickMode(id)).lore(format!("§7{}", s.pick.title())));
            main.push(entry("redstone", "§fRedstone", Act::PowerMode(id)).lore(format!("§7{}", s.power.title())));
            for (n, to) in s.shards.iter().enumerate() {
                let to = self.dest_name(&Dest::Point(*to));
                main.push(entry(content::ATTUNED_SHARD, &format!("§dTo {to}"), Act::TakeShard(id, n)).lore("§7Take the shard out"));
            }
        }
        for (n, m) in s.mods.iter().enumerate() {
            let what = content::modifier(m).map_or("nothing", |m| m.1);
            main.push(entry(m, &format!("§a{what}§7 on arrival"), Act::TakeMod(id, n)).lore("§7Take it out"));
        }
        let mut body = String::from("Sneak and use an item on it to give everyone who arrives an effect: a feather for slow falling, sugar for speed and so on.");
        if s.part == Part::Plate {
            body += " Use an attuned shard on it to say where it leads.";
        }
        if p.edition == Edition::Java {
            let mut help = entry("knowledge_book", "§eItems in this stone", Act::Nothing);
            for l in wrap(&body, 40) {
                help = help.lore(format!("§7{l}"));
            }
            main.push(help);
        }
        self.show(p, Page { title: s.name, body, main, nav: vec![entry("barrier", "§cClose", Act::Close)] });
    }

    fn show_guests(&mut self, p: &Player, id: i64) {
        let Some(s) = self.store.points.get(&id).cloned() else { return };
        let mut main = Vec::new();
        let guests = self.store.guests.get(&id).cloned().unwrap_or_default();
        let mut list: Vec<(&String, &String)> = guests.iter().collect();
        list.sort_by_key(|(_, name)| name.to_lowercase());
        for (uuid, name) in list {
            main.push(entry("player_head", &format!("§a{name}"), Act::Guest(id, uuid.clone(), name.clone(), false)).lore("§7Take the invitation back"));
        }
        for q in server::online_players() {
            if s.owner.as_deref() != Some(&q.uuid) && !guests.contains_key(&q.uuid) {
                main.push(entry("skeleton_skull", &format!("§f{}", q.name), Act::Guest(id, q.uuid, q.name, true)).lore("§7Invite"));
            }
        }
        if main.is_empty() {
            main.push(entry("paper", "§7Nobody else is here to invite", Act::Nothing));
        }
        let nav = vec![entry("arrow", "§fBack", Act::Settings(id)), entry("barrier", "§cClose", Act::Close)];
        self.show(p, Page { title: "Invited players".into(), body: String::new(), main, nav });
    }

    // ----- questions -----

    fn ask(&mut self, p: &Player, form: &Form, what: Ask) {
        match p.show_form(form) {
            Ok(n) => {
                self.asks.insert(p.id, (n, what));
            }
            Err(e) => flint_plugin::warn!("a question could not be shown: {e}"),
        }
    }

    pub fn ask_name(&mut self, p: &Player, id: i64, first: bool) {
        let Some(s) = self.store.points.get(&id) else { return };
        let field = FormField::Text(TextField { label: "Name".into(), placeholder: "A name for this place".into(), initial: s.name.clone(), max_length: 32 });
        let mut form = Form::input(&s.part.title());
        if let Form::Input(f) = &mut form {
            f.fields.push(field);
        }
        self.ask(p, &form.submit("Save"), Ask::Name { id, first });
    }

    pub fn ask_tether(&mut self, to: &Player, from: &Player) {
        let f = Form::confirm("Tether Feather", &format!("{} offers to tie a feather between you. Each of you can then go to the other at any time.", from.name), "Accept", "Refuse");
        self.ask(to, &f, Ask::Tether { uuid: from.uuid.clone(), name: from.name.clone() });
    }

    pub fn answered(&mut self, p: &Player, number: u32, response: FormResponse) {
        if let FormResponse::Button(n) = response {
            return self.pressed(p, number, false, n, false);
        }
        if self.asks.get(&p.id).is_none_or(|a| a.0 != number) {
            return self.page_closed(p.id, number, false);
        }
        let (_, ask) = self.asks.remove(&p.id).unwrap();
        let text = match &response {
            FormResponse::Values(v) => v.iter().find_map(|v| if let FormValue::Text(t) = v { Some(t.clone()) } else { None }),
            _ => None,
        };
        match ask {
            Ask::Search(v) => {
                if let Some(t) = text {
                    self.show_list(p, View { query: names::clean(&t).unwrap_or_default(), page: 0, ..v });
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
                    p.send_message(&format!("§7This place is called §b{name}§7."));
                }
            }
            Ask::Tether { uuid, name } => {
                let Some(from) = server::player_by_uuid(&uuid) else {
                    p.send_message(&format!("§c{name} has left."));
                    return;
                };
                if !matches!(response, FormResponse::Confirmed(true)) {
                    from.send_message(&format!("§7{} does not want to be tied to you.", p.name));
                    return;
                }
                if !use_up(from.id, content::TETHER_FEATHER, Some(("ws_tether", crate::plugin::UNMARKED))) {
                    p.send_message(&format!("§c{name} no longer holds the feather."));
                    return;
                }
                match self.store.add_tether((&from.uuid, &from.name), (&p.uuid, &p.name)) {
                    Ok(id) => {
                        for (who, other) in [(&from, p), (p, &from)] {
                            let _ = who.give_stack(&crate::data::put(ItemStack::new(content::TETHER_FEATHER, 1), &[("ws_tether", id)]).lore(&format!("§7Leads to §b{}", other.name)));
                            who.send_message(&format!("§dYou and {} are tied. Use the feather to go to them.", other.name));
                        }
                    }
                    Err(e) => flint_plugin::error!("a tether could not be kept: {e}"),
                }
            }
        }
    }
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for w in text.split(' ') {
        let last = out.last_mut().unwrap();
        if last.len() + w.len() >= width && !last.is_empty() {
            out.push(w.to_string());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(w);
        }
    }
    out
}
