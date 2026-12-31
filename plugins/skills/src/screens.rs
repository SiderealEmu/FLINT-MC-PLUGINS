//! The skill screens: a drawn panel (`panels`) with a page for everything, for both editions.
//! Who did not take the server's pack, or does not want it, gets the plain menu of `ui`.

use crate::data::{Ability, Group, PERKS, Skill};
use crate::plugin::Skills;
use crate::store;
use crate::ui::Toggle;
use crate::util::group;
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use panels::{Body, CARDS, Card, Panel, Panels, Press, Tone};
use std::collections::HashMap;

macro_rules! icons {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../assets/icons/", $name, ".png")) as &[u8])),*]
    };
}

/// `tools/gen_panel_icons.py` draws them. Every skill has one with its own name.
const ICONS: [(&str, &[u8]); 34] = icons![
    "acrobatics" "alchemy" "archery" "axes" "crossbows" "excavation" "fishing" "herbalism" "maces" "mining" "repair" "salvage" "smelting" "spears"
    "swords" "taming" "tridents" "unarmed" "woodcutting" "star" "bolt" "trophy" "people" "book" "bars" "list" "bell" "lock" "gem" "gold" "silver"
    "bronze" "left" "right"
];

pub fn content(content: Content) -> Content {
    panels::content(content, "skills", &ICONS, &panels::looks::STARS)
}

/// How many of the best players are on their page.
const BEST: u32 = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Skills,
    Skill(Skill),
    Abilities,
    Best(Option<Skill>),
    Party,
    Help,
}

/// What a player is asked with a form.
#[derive(Clone, PartialEq)]
enum Question {
    PartyName,
    Invite(Vec<String>),
    Leave,
}

#[derive(Default)]
pub struct Screens {
    panels: Panels,
    pages: HashMap<i32, Page>,
    questions: HashMap<i32, (u32, Question)>,
}

impl Screens {
    pub fn forget(&mut self, id: i32) {
        self.panels.forget(id);
        self.pages.remove(&id);
        self.questions.remove(&id);
    }
}

fn icon(name: &str) -> String {
    format!("skills:{name}")
}

fn tone(g: Group) -> Tone {
    match g {
        Group::Combat => Tone::Red,
        Group::Gathering => Tone::Green,
        Group::Other => Tone::Blue,
    }
}

fn plain_key(uuid: &str) -> String {
    format!("plain/{uuid}")
}

/// Which skill is on which card: fighting in the first two columns, gathering in the third,
/// the rest in the last.
fn places() -> Vec<Option<Skill>> {
    let mut at = vec![None; CARDS];
    for (g, column) in [(Group::Combat, 0), (Group::Gathering, 2), (Group::Other, 3)] {
        for (n, s) in Skill::ALL.into_iter().filter(|s| s.group() == g).enumerate() {
            at[n % 5 * 4 + column + n / 5] = Some(s);
        }
    }
    at
}

fn tabs(page: Page) -> Vec<Card> {
    let on = |here: bool| if here { Tone::Gold } else { Tone::Grey };
    vec![
        Card::new(&icon("star"), "Skills").tone(on(matches!(page, Page::Skills | Page::Skill(_)))),
        Card::new(&icon("bolt"), "Abilities").tone(on(page == Page::Abilities)),
        Card::new(&icon("trophy"), "Leaderboard").tone(on(matches!(page, Page::Best(_)))),
        Card::new(&icon("people"), "Party").tone(on(page == Page::Party)),
        Card::new(&icon("book"), "Help").tone(on(page == Page::Help)),
    ]
}

/// A page of rows.
fn list(title: &str, note: &str, rows: Vec<Card>) -> Panel {
    let mut p = Panel::new(&format!("§6{title}"), Body::Rows(rows));
    p.note = note.into();
    p
}

fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The word on a button for Java, which has no room for the button's name.
fn short(p: &Player, word: &str) -> String {
    if p.edition == Edition::Bedrock { String::new() } else { word.into() }
}

fn back() -> Option<Card> {
    Some(Card::new(&icon("left"), "Back"))
}

impl Skills {
    /// Whether a player gets the drawn screens.
    fn draws(&self, p: &Player) -> bool {
        self.cfg.drawn && panels::drawn(p) && storage::get(&plain_key(&p.uuid)).is_none()
    }

    /// `/skills plain`: between the drawn screens and the plain menu.
    pub fn switch_plain(&mut self, p: &Player) {
        let key = plain_key(&p.uuid);
        if storage::get(&key).is_some() {
            storage::delete(&key);
            p.send_message("§aSwitched back to the visual skill menu.");
        } else {
            if let Err(e) = storage::set(&key, "1") {
                warn!("cannot save what {} wants: {e}", p.name);
            }
            p.send_message("§aSwitched to the simple skill menu. Run §7/skills plain §ato switch back.");
        }
        self.open_page(p, Page::Skills);
    }

    pub fn open_page(&mut self, p: &Player, page: Page) {
        if !self.draws(p) {
            return self.open_menu(p);
        }
        let Some(mut panel) = self.panel(p, page) else { return };
        panel.tabs = tabs(page);
        self.screens.pages.insert(p.id, page);
        if let Err(e) = self.screens.panels.show(p, panel) {
            warn!("cannot show {} the skill screen: {e}", p.name);
            self.open_menu(p);
        }
    }

    fn panel(&mut self, p: &Player, page: Page) -> Option<Panel> {
        Some(match page {
            Page::Skills => self.skills_panel(p)?,
            Page::Skill(s) => self.skill_panel(p, s)?,
            Page::Abilities => self.abilities_panel(p)?,
            Page::Best(skill) => self.best_panel(p, skill),
            Page::Party => self.party_panel(p),
            Page::Help => help_panel(),
        })
    }

    fn skills_panel(&self, p: &Player) -> Option<Panel> {
        let o = self.players.get(&p.id)?;
        let level = |l: u32| if p.edition == Edition::Bedrock { format!("Level §f{l}") } else { l.to_string() };
        let card = |s: Skill| {
            let l = o.prof.levels[s.i()];
            let (xp, need) = (o.prof.xp[s.i()], self.cfg.needed(l));
            let on = self.cfg.skill_on[s.i()];
            Card::new(&icon(&s.key()), s.name())
                .tone(if on { tone(s.group()) } else { Tone::Dark })
                .value(&if on { level(l) } else { "§8Off".into() })
                .bar((xp / need) as f32)
                .about(&format!("§7Level §a{l}"))
                .about(&format!("§7{} / {} XP", group(xp), group(need)))
                .about(&format!("§7{}", s.how()))
                .about(if on { "§eClick to view perks" } else { "§cDisabled on this server" })
        };
        let mut panel = Panel::new("§6Skills", Body::Cards(places().into_iter().map(|s| s.map(card)).collect()));
        panel.right = format!("§7Power §f{}", o.prof.power());
        panel.heads = ["§cCOMBAT".into(), String::new(), "§aGATHER".into(), "§9OTHER".into()];
        let switch = |name: &str, t: Toggle, on: bool, about: &str| {
            Some(Card::new(&icon(name), t.name()).tone(if on { Tone::Grey } else { Tone::Dark }).value(if on { "§aOn" } else { "§8Off" }).about(about).about("§eClick to toggle"))
        };
        panel.foot = vec![
            switch("bars", Toggle::Bars, o.prof.bars, "§7Show XP bar when gaining skill XP"),
            switch("bolt", Toggle::Abilities, o.prof.abilities, "§7Right-click to ready tool abilities"),
            switch("list", Toggle::Sidebar, o.prof.sidebar, "§7Show your top skills in the sidebar"),
            switch("bell", Toggle::Notices, o.prof.notices, "§7Show ability status messages"),
        ];
        Some(panel)
    }

    fn skill_panel(&self, p: &Player, s: Skill) -> Option<Panel> {
        let o = self.players.get(&p.id)?;
        let l = o.prof.levels[s.i()];
        let level = self.cfg.eff(l);
        let mut rows = vec![Card::new(&icon(&s.key()), "How to Level").tone(tone(s.group())).value(s.how())];
        rows.extend(PERKS.iter().filter(|i| i.skill == s).map(|i| {
            let known = i.perk.rank(level) > 0;
            let ability = Ability::ALL.iter().any(|a| a.perk() == i.perk);
            let picture = match (known, ability) {
                (false, _) => "lock",
                (true, true) => "bolt",
                (true, false) => "gem",
            };
            let mut card = Card::new(&icon(picture), i.name).tone(if known { Tone::Grey } else { Tone::Dark }).value(&self.perk_does(i, level));
            card = card.about(&format!("§7{}", i.about)).about(&self.perk_does(i, level));
            match self.perk_next(i, level) {
                Some(n) => card.about(&format!("§8Upgrades at level {n}")),
                None => card,
            }
        }));
        let note = format!("§7{} / {} XP to level {}", group(o.prof.xp[s.i()]), group(self.cfg.needed(l)), l + 1);
        let mut panel = list(s.name(), &note, rows);
        panel.right = format!("§7Level §f{l}");
        panel.foot = vec![back(), Some(Card::new(&icon("trophy"), "Leaderboard").about(&format!("§7Top {} players", s.name())))];
        Some(panel)
    }

    fn abilities_panel(&self, p: &Player) -> Option<Panel> {
        let o = self.players.get(&p.id)?;
        let rows = Ability::ALL.into_iter().map(|a| {
            let i = a.perk().info();
            let (tone, state) = match (self.can_use(p.id, a), self.cooldown_left(p.id, a)) {
                (true, 0) => (Tone::Green, "§aReady".to_string()),
                (true, s) => (Tone::Grey, format!("§eCooldown: {s}s")),
                (false, _) if !self.cfg.ability_on[a.i()] => (Tone::Dark, "§8Disabled on this server".into()),
                (false, _) if a.perk().rank(self.cfg.eff(o.prof.levels[i.skill.i()])) == 0 => (Tone::Dark, self.perk_now(i, 0.0)),
                (false, _) => (Tone::Dark, "§8No permission".into()),
            };
            let about = capital(i.about.strip_prefix("Ability: ").unwrap_or(i.about));
            Card::new(&icon(&i.skill.key()), a.name()).tone(tone).value(&state).about(&format!("§7{about}")).about(&format!("§eClick to view {}", i.skill.name()))
        });
        Some(list("Abilities", if p.edition == Edition::Bedrock { "§7Use or double-sneak to ready tools" } else { "§7Right-click a tool to ready its ability" }, rows.collect()))
    }

    fn best_panel(&mut self, p: &Player, skill: Option<Skill>) -> Panel {
        self.save_all();
        let rows: Vec<Card> = store::top(skill, 1, BEST)
            .into_iter()
            .enumerate()
            .map(|(n, (name, level))| {
                let picture = ["gold", "silver", "bronze"].get(n).copied().unwrap_or("star");
                let what = if skill.is_some() { "Level" } else { "Power" };
                Card::new(&icon(picture), &format!("{}. {name}", n + 1)).tone(if name == p.name { Tone::Gold } else { Tone::Grey }).value(&format!("{what} §f{level}"))
            })
            .collect();
        let empty = rows.is_empty();
        let mut panel = list("Leaderboard", &format!("§7{}", skill.map_or("Power Level (All Skills)", |s| s.name())), rows);
        panel.right = match store::place(&p.uuid, skill) {
            Some(n) => format!("§7Rank: §f#{n}"),
            None => String::new(),
        };
        if empty {
            panel.body = Body::Rows(vec![Card::new(&icon("star"), "No rankings yet").value("Level up a skill to claim #1")]);
        }
        panel.foot = vec![skill.and_then(|_| back())];
        panel
    }

    fn party_panel(&self, p: &Player) -> Panel {
        let Some(party) = self.parties.of(&p.uuid) else {
            let mut rows = vec![
                Card::new(&icon("people"), "Play Together").tone(Tone::Blue).value("Shared XP & no friendly fire").about("§7Nearby party members share skill XP, can't hurt each other, and can teleport to each other."),
                Card::new(&icon("book"), "Join a Party").value("/party join <name>").about("§7Accept an invite or join an open party. Run /party help for all commands."),
            ];
            let mut foot = vec![Some(Card::new(&icon("star"), "Create Party").tone(Tone::Green).value(&short(p, "New")))];
            if let Some(name) = self.parties.invited(&p.uuid) {
                rows.insert(0, Card::new(&icon("bell"), &format!("Invited to {name}")).tone(Tone::Gold).value("Click Accept below to join"));
                foot.push(Some(Card::new(&icon("people"), "Accept Invite").tone(Tone::Gold).value(&short(p, "Join")).about(&format!("§7Join {name}"))));
            }
            let mut panel = list("Party", "§7Not in a party", rows);
            panel.foot = foot;
            return panel;
        };
        let rows = party.members.iter().enumerate().map(|(n, (uuid, name))| {
            let here = server::player_by_uuid(uuid).is_some();
            let state = format!("{}{}", if here { "§aOnline" } else { "§8Offline" }, if n == 0 { " §6(Leader)" } else { "" });
            Card::new(&icon(if n == 0 { "star" } else { "people" }), name).tone(if here { Tone::Blue } else { Tone::Dark }).value(&state)
        });
        let mut panel = list("Party", &format!("§7XP Sharing: {}", if party.share { "§aOn" } else { "§7Off" }), rows.collect());
        panel.right = format!("§f{} §7{}/{}", party.name, party.members.len(), self.cfg.party_max);
        panel.foot = vec![
            Some(Card::new(&icon("star"), "Invite").tone(Tone::Green).value(&short(p, "Invite")).about("§7Invite a player to your party")),
            Some(Card::new(&icon("left"), "Leave").tone(Tone::Red).value(&short(p, "Leave")).about("§7Leave this party")),
        ];
        panel
    }

    // ----- what clicks do -----

    fn pressed(&mut self, p: &Player, press: Press) {
        let page = self.screens.pages.get(&p.id).copied().unwrap_or(Page::Skills);
        let next = match (page, press) {
            (_, Press::Closed) => {
                self.screens.pages.remove(&p.id);
                return;
            }
            (_, Press::Tab(n)) => [Page::Skills, Page::Abilities, Page::Best(None), Page::Party, Page::Help][n.min(4)],
            (Page::Skills, Press::Card(n)) => match places().get(n).copied().flatten() {
                Some(s) if self.cfg.skill_on[s.i()] => Page::Skill(s),
                _ => page,
            },
            (Page::Skills, Press::Foot(n)) => {
                self.toggle(p, [Toggle::Bars, Toggle::Abilities, Toggle::Sidebar, Toggle::Notices][n.min(3)]);
                page
            }
            (Page::Skill(_), Press::Foot(0)) => Page::Skills,
            (Page::Skill(s), Press::Foot(_)) => Page::Best(Some(s)),
            (Page::Abilities, Press::Card(n)) => Ability::ALL.get(n).map_or(page, |a| Page::Skill(a.perk().info().skill)),
            (Page::Best(Some(s)), Press::Foot(_)) => Page::Skill(s),
            (Page::Party, Press::Foot(n)) => return self.party_button(p, n),
            _ => page,
        };
        self.open_page(p, next);
    }

    fn party_button(&mut self, p: &Player, n: usize) {
        let (form, question) = match (self.parties.of(&p.uuid).is_some(), n) {
            (false, 0) => (Form::input("Create a Party").text("Party name (2-16 chars: letters, numbers, - or _)", "", "").submit("Create"), Question::PartyName),
            (false, _) => {
                self.party_command(p, &["accept".into()]);
                return self.open_page(p, Page::Party);
            }
            (true, 0) => {
                let party = self.parties.of(&p.uuid);
                let others: Vec<String> = server::online_players().into_iter().filter(|o| party.is_none_or(|x| x.members.iter().all(|m| m.0 != o.uuid))).map(|o| o.name).take(64).collect();
                if others.is_empty() {
                    p.send_message("§eNo other players are online.");
                    return self.open_page(p, Page::Party);
                }
                let names: Vec<&str> = others.iter().map(String::as_str).collect();
                (Form::input("Invite Player").dropdown("Select a player", &names, 0).submit("Invite"), Question::Invite(others.clone()))
            }
            (true, _) => (Form::confirm("Leave Party?", "You'll need an invite to rejoin if the party is locked.", "Leave", "Cancel"), Question::Leave),
        };
        match panels::show_form(p, &form) {
            Ok(n) => {
                self.screens.questions.insert(p.id, (n, question));
            }
            Err(e) => warn!("cannot ask {}: {e}", p.name),
        }
    }

    // ----- what the server tells -----

    pub fn form_answered(&mut self, p: &Player, form: u32, response: FormResponse) {
        if let Some(press) = self.screens.panels.answered(p, form, &response) {
            return self.pressed(p, press);
        }
        let Some((_, question)) = self.screens.questions.remove(&p.id).filter(|q| q.0 == form) else { return };
        let words: Option<Vec<String>> = match (question, response) {
            (Question::PartyName, FormResponse::Values(v)) => match v.first() {
                Some(FormValue::Text(name)) => Some(vec!["create".into(), name.trim().into()]),
                _ => None,
            },
            (Question::Invite(names), FormResponse::Values(v)) => match v.first() {
                Some(FormValue::Choice(n)) => names.get(*n as usize).map(|n| vec!["invite".into(), n.clone()]),
                _ => None,
            },
            (Question::Leave, r) if panels::confirmed(&r) => Some(vec!["leave".into()]),
            _ => None,
        };
        if let Some(words) = words {
            self.party_command(p, &words);
        }
        self.open_page(p, Page::Party);
    }
}

fn help_panel() -> Panel {
    let row = |picture: &str, name: &str, value: &str, about: &str| Card::new(&icon(picture), name).value(value).about(&format!("§7{about}"));
    list(
        "Help",
        "§7Level up skills as you play",
        vec![
            row("star", "Leveling", "Earn XP by using skills", "Click any skill card to see how to earn XP and unlock perks."),
            row("gem", "Perks", "Passive bonuses", "Open a skill page to see your current perk stats and next upgrades."),
            row("bolt", "Abilities", "Right-click to ready a tool", "Use the tool within 4 seconds to activate. On Bedrock, you can also double-sneak while standing still."),
            row("repair", "Repair & Salvage", "Iron and gold blocks", "Right-click an Iron Block with damaged gear to repair it, or a Gold Block to salvage materials."),
            row("people", "Parties", "Share XP with friends", "Nearby members share XP. Use /p <msg> for party chat and /ptp <player> to teleport."),
            row("list", "Commands", "/skills stats, /mining", "Run /skills help for a full list of commands."),
            row("book", "Simple Menu", "/skills plain", "Switch to a standard chest menu if custom screens don't render properly."),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_has_a_place_and_an_icon() {
        let at = places();
        assert_eq!(at.iter().flatten().count(), Skill::ALL.len());
        for s in Skill::ALL {
            assert!(at.contains(&Some(s)) && ICONS.iter().any(|i| i.0 == s.key()), "{}", s.name());
        }
        assert_eq!(at[2].map(Skill::group), Some(Group::Gathering));
    }

    #[test]
    fn the_help_is_not_cut() {
        let mut p = help_panel();
        p.tabs = tabs(Page::Help);
        assert!(panels::whole(&p));
    }

    #[test]
    fn a_skill_page_fits() {
        for s in Skill::ALL {
            assert!(PERKS.iter().filter(|i| i.skill == s).count() < CARDS, "{}", s.name());
        }
    }
}
