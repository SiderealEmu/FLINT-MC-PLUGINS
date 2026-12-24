//! What each page of the menu says and what its buttons do. Every page is a drawn panel
//! (`panels`), the same for both editions.

use crate::folder::{goes_with, runs};
use crate::pages::{BUNDLED, Page, Pages};
use crate::tutorials::Tutorials;
use flint_plugin::{CommandSpec, PluginStanding, PluginState};
use panels::{Body, Card, Panel, Press, Tone};

/// The most characters a text can have.
const BODY: usize = 4096;

/// Where in the menu a player is.
#[derive(Clone, Debug, PartialEq)]
pub enum At {
    /// The main menu, and the page about the ways to open it.
    Menu,
    Ways,
    /// The list, turned to where a plugin is.
    List(Option<String>),
    Plugin(String),
    Commands(String, usize),
    /// The question before the spoilers, and the spoilers' titles.
    Warning(String),
    Spoilers(String),
    Spoiler(String, usize),
    /// The tutorials (`tutorials`): of all plugins, a plugin's lessons turned to one of them, and
    /// a step of a lesson.
    AllTutorials,
    Tutorials(String, usize),
    Lesson(String, usize, usize),
    /// The owner's pages.
    Manage,
    AskSwitch(String, bool),
    AskReload,
    /// What there is to achieve (`advancements`): the tabs, turned to one of them; a tab, turned
    /// to one of its advancements; and one advancement of a tab.
    Advancements(String),
    Tab(String, String),
    Advancement(String, String),
}

/// What a button does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Go(At),
    /// Runs a plugin's command for the player.
    Run(String),
    /// Hands out the item that opens the main menu.
    Item,
    /// Whether their emotes open the menu.
    Emote(bool),
    Switch(String, bool),
    Reload,
    /// `/plugins check` or `/plugins stopped`, whose answers come in the chat.
    Tell(&'static str),
}

/// Who looks.
#[derive(Clone, Copy, Debug)]
pub struct Viewer {
    pub bedrock: bool,
    /// May manage the plugins.
    pub manages: bool,
    /// Has the level Flint asks for `/plugins`, so its answers come to them.
    pub owner: bool,
    pub spoilers: bool,
}

pub struct Menu<'a> {
    pub all: &'a [PluginStanding],
    pub problems: &'a [String],
    pub pages: &'a Pages,
    pub tutorials: &'a Tutorials,
    pub hidden: &'a [String],
    pub viewer: Viewer,
    /// Java's G key opens the main menu.
    pub g_key: bool,
    /// Whether an emote opens the menu for this player. None: it can't, for anyone or on Java.
    pub emote: Option<bool>,
    /// Whether the player may use a command.
    pub may_use: &'a dyn Fn(&CommandSpec) -> bool,
}

/// A panel, and what clicks on it do.
pub struct Shown {
    pub panel: Panel,
    pub acts: Vec<(Press, Act)>,
    /// The row a list is turned to.
    pub row: usize,
}

pub fn icon(name: &str) -> String {
    format!("flint_panels:{name}")
}

/// A page as it is put together.
pub struct Draft {
    pub panel: Panel,
    pub acts: Vec<(Press, Act)>,
    pub row: usize,
}

impl Draft {
    pub fn new(title: &str, body: Body) -> Draft {
        Draft {
            panel: Panel::new(&format!("§6{title}"), body),
            acts: Vec::new(),
            row: 0,
        }
    }
    pub fn text(title: &str) -> Draft {
        Draft::new(title, Body::Text(String::new()))
    }
    pub fn rows(title: &str, note: &str) -> Draft {
        let mut d = Draft::new(title, Body::Rows(Vec::new()));
        d.panel.note = note.into();
        d
    }
    /// A paragraph, with an empty line before it.
    pub fn say(&mut self, text: &str) {
        let Body::Text(body) = &mut self.panel.body else {
            return;
        };
        let text = text.trim();
        if !text.is_empty() {
            if !body.is_empty() {
                body.push_str("\n\n");
            }
            body.push_str(text);
        }
    }
    pub fn row(&mut self, card: Card, act: Act) {
        let Body::Rows(rows) = &mut self.panel.body else {
            return;
        };
        self.acts.push((Press::Card(rows.len()), act));
        rows.push(card);
    }
    /// The next button below.
    pub fn button(&mut self, card: Card, act: Act) {
        self.acts.push((Press::Foot(self.panel.foot.len()), act));
        self.panel.foot.push(Some(card));
    }
    pub fn back(&mut self, at: At) {
        self.button(Card::new(&icon("left"), "Back"), Act::Go(at));
    }
    fn tab(&mut self, card: Card, act: Act) {
        self.acts.push((Press::Tab(self.panel.tabs.len()), act));
        self.panel.tabs.push(card);
    }
    pub fn done(mut self) -> Shown {
        if let Body::Text(t) = &mut self.panel.body {
            *t = cut(t, BODY);
        }
        Shown {
            panel: self.panel,
            acts: self.acts,
            row: self.row,
        }
    }
}

/// A plugin's picture.
pub fn picture(id: &str) -> String {
    format!(
        "guide:{}",
        if BUNDLED.iter().any(|b| b.0 == id) {
            id
        } else {
            "other"
        }
    )
}

/// Text cut to so many characters, with dots where it was cut.
fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    text.chars().take(most - 1).chain(['…']).collect()
}

/// `skywright` as a name: `Skywright`.
fn as_name(id: &str) -> String {
    let mut c = id.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The name people know a plugin by.
pub fn name(pages: &Pages, p: &PluginStanding) -> String {
    match pages.get(&p.info.id) {
        Some(page) if !page.name.is_empty() => page.name.clone(),
        _ if p.info.name != p.info.id => p.info.name.clone(),
        _ => as_name(&p.info.id),
    }
}

impl Menu<'_> {
    /// The plugins this player sees, by name. Players see what runs, and managers all.
    pub fn seen(&self) -> Vec<&PluginStanding> {
        let v = self.viewer;
        let mut seen: Vec<_> = self
            .all
            .iter()
            .filter(|p| v.manages || (runs(p) && !self.hidden.contains(&p.info.id)))
            .collect();
        seen.sort_by_key(|p| (name(self.pages, p).to_lowercase(), p.info.id.clone()));
        seen
    }

    pub fn name(&self, p: &PluginStanding) -> String {
        name(self.pages, p)
    }

    fn name_of(&self, id: &str) -> String {
        self.all
            .iter()
            .find(|p| p.info.id == id)
            .map_or_else(|| as_name(id), |p| self.name(p))
    }

    fn state(p: &PluginStanding) -> (&'static str, Tone) {
        match &p.state {
            PluginState::Running => ("§aOn", Tone::Grey),
            PluginState::Off => ("§7Off", Tone::Dark),
            PluginState::Stopped(_) => ("§cNot running", Tone::Red),
        }
    }

    /// The page `at`. One the player may not see, or that is gone, leads back to the list.
    pub fn show(&self, at: &At) -> Shown {
        let plugin = |id: &str| self.seen().into_iter().find(|p| p.info.id == id);
        let page = |p: &PluginStanding| self.pages.get(&p.info.id).cloned().unwrap_or_default();
        let spoilers = |id: &str| {
            plugin(id)
                .filter(|_| self.viewer.spoilers)
                .map(|p| (p, page(p)))
                .filter(|(_, g)| !g.spoilers.is_empty())
        };
        let shown = match at {
            At::Menu => Some(self.main()),
            At::Ways => Some(self.ways()),
            At::List(id) => Some(self.list(id.as_deref())),
            At::Plugin(id) => plugin(id).map(|p| self.plugin(p, &page(p))),
            At::Commands(id, n) => plugin(id).map(|p| self.commands(p, *n)),
            At::Warning(id) => spoilers(id).map(|(p, _)| self.warning(p)),
            At::Spoilers(id) => spoilers(id).map(|(p, g)| self.spoilers(p, &g)),
            At::Spoiler(id, n) => spoilers(id).and_then(|(p, g)| self.spoiler(p, &g, *n)),
            At::AllTutorials => Some(self.all_tutorials()),
            At::Tutorials(id, n) => plugin(id).map(|p| self.tutorials(p, *n)),
            At::Lesson(id, n, step) => plugin(id).and_then(|p| self.lesson(p, *n, *step)),
            At::Manage if self.viewer.manages => Some(self.manage()),
            At::AskSwitch(id, on) if self.viewer.manages => {
                plugin(id).map(|p| self.ask_switch(p, &page(p), *on))
            }
            At::AskReload if self.viewer.manages => Some(self.ask_reload()),
            _ => None,
        };
        shown.unwrap_or_else(|| self.list(None))
    }

    /// The owner's way between the list and their own page.
    fn tabs(&self, d: &mut Draft, managing: bool) {
        if self.viewer.manages {
            let on = |here: bool| if here { Tone::Gold } else { Tone::Grey };
            d.tab(
                Card::new(&icon("book"), "Plugins").tone(on(!managing)),
                Act::Go(At::List(None)),
            );
            d.tab(
                Card::new(&icon("gear"), "Manage plugins").tone(on(managing)),
                Act::Go(At::Manage),
            );
        }
    }

    fn list(&self, turned_to: Option<&str>) -> Shown {
        let seen = self.seen();
        let count =
            |f: &dyn Fn(&PluginState) -> bool| self.all.iter().filter(|p| f(&p.state)).count();
        let (down, off) = (
            count(&|s| matches!(s, PluginState::Stopped(_))),
            count(&|s| matches!(s, PluginState::Off)),
        );
        let note = match seen.len() {
            0 => "§7There are no plugins to show.".to_string(),
            _ if self.viewer.manages && down + off > 0 => {
                format!("§e{down} not running, {off} switched off")
            }
            _ => "§7Pick one to read what it does".to_string(),
        };
        let mut d = Draft::rows("PLUGINS", &note);
        d.panel.right = format!("§f{}", seen.len());
        d.row = seen
            .iter()
            .position(|p| Some(p.info.id.as_str()) == turned_to)
            .unwrap_or(0);
        for p in seen {
            let summary = self
                .pages
                .get(&p.info.id)
                .map(|g| g.summary.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&p.info.description);
            let summary = cut(summary.lines().next().unwrap_or(""), 60);
            let card = Card::new(&picture(&p.info.id), &self.name(p));
            let card = if self.viewer.manages {
                let (state, tone) = Self::state(p);
                card.value(state).tone(tone).about(&format!("§7{summary}"))
            } else {
                card.value(&format!("§7{summary}"))
            };
            d.row(card, Act::Go(At::Plugin(p.info.id.clone())));
        }
        d.button(Card::new(&icon("home"), "Main menu"), Act::Go(At::Menu));
        self.tabs(&mut d, false);
        d.done()
    }

    pub fn usable<'p>(&self, p: &'p PluginStanding) -> Vec<&'p CommandSpec> {
        p.commands.iter().filter(|c| (self.may_use)(c)).collect()
    }

    fn plugin(&self, p: &PluginStanding, page: &Page) -> Shown {
        let id = &p.info.id;
        let mut d = Draft::text(&self.name(p).to_uppercase());
        if self.viewer.manages {
            d.say(&self.standing(p));
        }
        d.say(if page.about.is_empty() {
            &p.info.description
        } else {
            &page.about
        });
        if !page.adds.is_empty() {
            let lines: Vec<String> = page.adds.iter().map(|a| format!("- {a}")).collect();
            d.say(&format!("§6What it adds§r\n{}", lines.join("\n")));
        }
        if !page.start.trim().is_empty() {
            d.say(&format!("§6How to begin§r\n{}", page.start.trim()));
        }
        d.back(At::List(Some(id.clone())));
        let commands = self.usable(p).len();
        let spoilers = self.viewer.spoilers && !page.spoilers.is_empty();
        let taught = !self.tutorials.of(id).is_empty() && (runs(p) || !self.viewer.manages);
        if taught {
            d.button(
                Card::new(&icon("eye"), "Tutorials").tone(Tone::Gold),
                Act::Go(At::Tutorials(id.clone(), 0)),
            );
        }
        if commands > 0 {
            let card = Card::new(&icon("scroll"), &format!("Commands ({commands})"));
            let act = Act::Go(At::Commands(id.clone(), 0));
            // There is room for four buttons below.
            if taught && spoilers && self.viewer.manages {
                d.tab(card, act)
            } else {
                d.button(card, act)
            }
        }
        if spoilers {
            d.button(
                Card::new(
                    &icon("lock"),
                    &format!("Spoilers ({})", page.spoilers.len()),
                ),
                Act::Go(At::Warning(id.clone())),
            );
        }
        if self.viewer.manages {
            let on = matches!(p.state, PluginState::Off);
            d.button(
                Card::new(&icon("power"), if on { "Switch on" } else { "Switch off" }),
                Act::Go(At::AskSwitch(id.clone(), on)),
            );
        }
        d.done()
    }

    /// What an owner wants to know about a plugin.
    fn standing(&self, p: &PluginStanding) -> String {
        let i = &p.info;
        let mut lines = vec![match &p.state {
            PluginState::Running => "§aOn§r".to_string(),
            PluginState::Off => "§7Switched off§r".to_string(),
            PluginState::Stopped(why) => format!("§cNot running:§r {why}"),
        }];
        let by = if i.authors.is_empty() {
            String::new()
        } else {
            format!(" by {}", i.authors.join(", "))
        };
        lines.push(format!("Version {}{by}, from {}", i.version, p.file));
        let needs: Vec<String> = i
            .needs
            .iter()
            .filter(|n| !n.optional)
            .map(|n| self.name_of(&n.id))
            .collect();
        if !needs.is_empty() {
            lines.push(format!("Needs: {}", needs.join(", ")));
        }
        let users: Vec<String> = goes_with(self.all, &i.id)
            .iter()
            .map(|u| self.name_of(u))
            .collect();
        if runs(p) && !users.is_empty() {
            lines.push(format!("Needed by: {}", users.join(", ")));
        }
        lines.join("\n")
    }

    /// `n`: the command the list is turned to.
    fn commands(&self, p: &PluginStanding, n: usize) -> Shown {
        let id = &p.info.id;
        let mut list = self.usable(p);
        list.sort_by(|a, b| a.name.cmp(&b.name));
        let note = if list.is_empty() {
            "§7It has no commands you can use"
        } else {
            "§7The commands you can use"
        };
        let mut d = Draft::rows(&self.name(p).to_uppercase(), note);
        d.row = n;
        for (i, c) in list.into_iter().enumerate() {
            let usage = if c.usage.is_empty() {
                format!("/{}", c.name)
            } else {
                c.usage.clone()
            };
            // Bedrock takes 256 letters for a row.
            let card = Card::new(&icon("scroll"), &format!("§e{}", cut(&usage, 90)))
                .value(&format!("§7{}", cut(&c.description, 100)));
            let card = if usage.chars().count() > 20 {
                card.about(&format!("§e{}", cut(&usage, 200)))
            } else {
                card
            };
            d.row(card, Act::Go(At::Commands(id.clone(), i)));
        }
        d.back(At::Plugin(id.clone()));
        d.done()
    }

    fn warning(&self, p: &PluginStanding) -> Shown {
        let (id, name) = (&p.info.id, self.name(p));
        let mut d = Draft::text("SPOILERS");
        d.say(&format!("These pages tell what {name} hides: things that are more fun to find out by yourself. You see only the titles first."));
        d.back(At::Plugin(id.clone()));
        d.button(
            Card::new(&icon("eye"), "Show me").tone(Tone::Gold),
            Act::Go(At::Spoilers(id.clone())),
        );
        d.done()
    }

    fn spoilers(&self, p: &PluginStanding, page: &Page) -> Shown {
        let id = &p.info.id;
        let mut d = Draft::rows("SPOILERS", "§7Pick what you want to know");
        for (n, s) in page.spoilers.iter().enumerate() {
            d.row(
                Card::new(&icon("lock"), &s.title).value("§8Click to read it"),
                Act::Go(At::Spoiler(id.clone(), n)),
            );
        }
        d.back(At::Plugin(id.clone()));
        d.done()
    }

    fn spoiler(&self, p: &PluginStanding, page: &Page, n: usize) -> Option<Shown> {
        let s = page.spoilers.get(n)?;
        let mut d = Draft::text("SPOILERS");
        d.say(&format!("§6{}§r", s.title));
        d.say(&s.text);
        d.back(At::Spoilers(p.info.id.clone()));
        d.button(
            Card::new(&icon("book"), &self.name(p)),
            Act::Go(At::Plugin(p.info.id.clone())),
        );
        Some(d.done())
    }

    fn manage(&self) -> Shown {
        let mut d = Draft::text("MANAGE PLUGINS");
        let n = |f: &dyn Fn(&PluginState) -> bool| self.all.iter().filter(|p| f(&p.state)).count();
        d.say(&format!(
            "{} on, {} switched off, {} not running.",
            n(&|s| matches!(s, PluginState::Running)),
            n(&|s| matches!(s, PluginState::Off)),
            n(&|s| matches!(s, PluginState::Stopped(_)))
        ));
        d.say("To switch one on or off, pick it from the list.");
        let stopped = self.all.iter().filter_map(|p| match &p.state {
            PluginState::Stopped(why) => Some(format!("§c{}:§r {why}", self.name(p))),
            _ => None,
        });
        let problems: Vec<String> = stopped
            .chain(self.problems.iter().map(|l| format!("§e-§r {l}")))
            .collect();
        match problems.len() {
            0 => d.say("§aNo problems.§r"),
            1 => d.say(&format!("§61 thing to look at§r\n{}", problems[0])),
            n => d.say(&format!(
                "§6{n} things to look at§r\n{}",
                problems.join("\n")
            )),
        }
        d.button(
            Card::new(&icon("power"), "Reload all"),
            Act::Go(At::AskReload),
        );
        if self.viewer.owner {
            d.button(
                Card::new(&icon("find"), "Check changes").about("§7What would a reload change?"),
                Act::Tell("check"),
            );
            d.button(
                Card::new(&icon("lock"), "See blocked").about("§7What have plugins blocked?"),
                Act::Tell("stopped"),
            );
        }
        self.tabs(&mut d, true);
        d.done()
    }

    fn ask_switch(&self, p: &PluginStanding, page: &Page, on: bool) -> Shown {
        let (id, name) = (&p.info.id, self.name(p));
        let mut d = Draft::text(&format!(
            "SWITCH {} {}?",
            name.to_uppercase(),
            if on { "ON" } else { "OFF" }
        ));
        if !on {
            let users: Vec<String> = goes_with(self.all, id)
                .iter()
                .map(|u| self.name_of(u))
                .collect();
            if !users.is_empty() {
                let what = if users.len() == 1 {
                    "stops too:§r it needs"
                } else {
                    "stop too:§r they need"
                };
                d.say(&format!("§e{} {what} {name}.", users.join(", ")));
            }
            d.say(&page.owner);
            if id == "guide" {
                d.say("§eThis menu goes away with it.§r /plugins on guide brings it back.");
            }
        }
        d.say("All plugins start anew, which takes a moment. If it adds items, blocks or land, restart the server afterwards to finish the change.");
        d.button(
            Card::new(&icon("left"), "Cancel"),
            Act::Go(At::Plugin(id.clone())),
        );
        let (word, tone) = if on {
            ("Switch on", Tone::Green)
        } else {
            ("Switch off", Tone::Red)
        };
        d.button(
            Card::new(&icon("power"), word).tone(tone),
            Act::Switch(id.clone(), on),
        );
        d.done()
    }

    fn ask_reload(&self) -> Shown {
        let mut d = Draft::text("RELOAD ALL PLUGINS?");
        d.say("All plugins start anew with the files that are in the plugins folder now, and with their settings as they are now. It takes a moment, and everybody can go on playing.");
        d.button(Card::new(&icon("left"), "Cancel"), Act::Go(At::Manage));
        d.button(
            Card::new(&icon("power"), "Reload").tone(Tone::Red),
            Act::Reload,
        );
        d.done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::plugin;

    const PLAYER: Viewer = Viewer {
        bedrock: true,
        manages: false,
        owner: false,
        spoilers: true,
    };
    const OWNER: Viewer = Viewer {
        bedrock: false,
        manages: true,
        owner: true,
        spoilers: true,
    };

    fn command(name: &str, op_level: u8) -> CommandSpec {
        CommandSpec {
            name: name.into(),
            description: "Does it".into(),
            usage: format!("/{name}"),
            aliases: vec![],
            op_level,
            permission: None,
        }
    }

    fn folder() -> Vec<PluginStanding> {
        let mut create = plugin("create", PluginState::Running, &[], &[]);
        create.commands = vec![command("create", 2), command("gears", 0)];
        vec![
            create,
            plugin("maps", PluginState::Off, &[], &[]),
            plugin("bank", PluginState::Running, &[], &["economy"]),
            plugin("shop", PluginState::Running, &["economy"], &[]),
            plugin(
                "old",
                PluginState::Stopped("it needs tea".into()),
                &["tea"],
                &[],
            ),
        ]
    }

    fn with<R>(viewer: Viewer, hidden: &[&str], f: impl FnOnce(Menu) -> R) -> R {
        let (all, pages, tutorials) = (folder(), Pages::new(), Tutorials::new());
        let hidden: Vec<String> = hidden.iter().map(|h| h.to_string()).collect();
        let may_use = |c: &CommandSpec| viewer.manages || c.op_level == 0;
        f(Menu {
            all: &all,
            problems: &["junk.wasm is not used".into()],
            pages: &pages,
            tutorials: &tutorials,
            hidden: &hidden,
            viewer,
            g_key: true,
            emote: None,
            may_use: &may_use,
        })
    }

    /// The words of a page (a list's note), and the names of what can be clicked.
    fn text(s: &Shown) -> (String, Vec<String>) {
        let (body, mut names) = match &s.panel.body {
            Body::Text(t) => (t.clone(), Vec::new()),
            Body::Rows(r) => (
                s.panel.note.clone(),
                r.iter().map(|c| c.name.clone()).collect(),
            ),
            Body::Cards(_) | Body::Wide(_) | Body::Scene { .. } => unreachable!(),
        };
        names.extend(
            s.panel
                .foot
                .iter()
                .flatten()
                .chain(&s.panel.tabs)
                .map(|c| c.name.clone()),
        );
        assert_eq!(names.len(), s.acts.len());
        assert!(body.chars().count() <= BODY && s.panel.foot.len() <= panels::FOOT);
        (body, names)
    }

    #[test]
    fn players_see_what_runs_and_no_switches() {
        with(PLAYER, &["bank"], |m| {
            let shown = m.show(&At::List(None));
            assert_eq!(text(&shown).1, ["Create", "Shop", "Main menu"]);
            let Body::Rows(rows) = &shown.panel.body else {
                panic!("not a list")
            };
            assert_eq!(
                (
                    rows[0].value.as_str(),
                    rows[0].icon.as_str(),
                    rows[1].icon.as_str()
                ),
                (
                    "§7Machines that run on rotating shafts",
                    "guide:create",
                    "guide:other"
                )
            );
            let (body, buttons) = text(&m.show(&At::Plugin("create".into())));
            assert!(
                body.contains("What it adds") && !body.contains("create.wasm"),
                "{body}"
            );
            assert_eq!(
                buttons,
                ["Back", "Tutorials", "Commands (1)", "Spoilers (2)"]
            );
            assert_eq!(
                text(&m.show(&At::Commands("create".into(), 0))).1,
                ["§e/gears", "Back"]
            );
            // Nobody gets to an owner's page, or a hidden plugin's, by knowing it is there.
            for at in [
                At::Manage,
                At::AskReload,
                At::AskSwitch("create".into(), false),
                At::Plugin("bank".into()),
                At::Plugin("maps".into()),
            ] {
                assert_eq!(m.show(&at).panel.title, "§6PLUGINS", "{at:?}");
            }
        });
    }

    #[test]
    fn spoilers_come_after_a_warning_and_can_be_off() {
        with(PLAYER, &[], |m| {
            let warning = m.show(&At::Warning("create".into()));
            assert_eq!(
                warning.acts,
                [
                    (Press::Foot(0), Act::Go(At::Plugin("create".into()))),
                    (Press::Foot(1), Act::Go(At::Spoilers("create".into())))
                ]
            );
            let titles = m.show(&At::Spoilers("create".into()));
            assert!(!format!("{:?}", titles.panel).contains("explosion"));
            assert!(
                text(&m.show(&At::Spoiler("create".into(), 0)))
                    .0
                    .contains("explosion")
            );
        });
        with(
            Viewer {
                spoilers: false,
                ..PLAYER
            },
            &[],
            |m| {
                assert_eq!(
                    text(&m.show(&At::Plugin("create".into()))).1,
                    ["Back", "Tutorials", "Commands (1)"]
                );
                assert_eq!(
                    m.show(&At::Spoiler("create".into(), 0)).panel.title,
                    "§6PLUGINS"
                );
            },
        );
    }

    #[test]
    fn owners_see_everything_and_what_a_switch_does() {
        with(OWNER, &["bank"], |m| {
            let shown = m.show(&At::List(Some("old".into())));
            let (note, buttons) = text(&shown);
            assert!(note.contains("1 not running, 1 switched off"), "{note}");
            assert_eq!(
                buttons,
                [
                    "Bank",
                    "Create",
                    "Maps",
                    "Old",
                    "Shop",
                    "Main menu",
                    "Plugins",
                    "Manage plugins"
                ]
            );
            assert_eq!(shown.row, 3);
            let Body::Rows(rows) = &shown.panel.body else {
                panic!("not a list")
            };
            assert_eq!(
                rows.iter().map(|r| r.value.as_str()).collect::<Vec<_>>(),
                ["§aOn", "§aOn", "§7Off", "§cNot running", "§aOn"]
            );
            let (body, buttons) = text(&m.show(&At::Plugin("bank".into())));
            assert!(
                body.contains("from bank.wasm") && body.contains("Needed by: Shop"),
                "{body}"
            );
            assert!(buttons.contains(&"Switch off".into()));
            assert!(
                text(&m.show(&At::Plugin("maps".into())))
                    .1
                    .contains(&"Switch on".into())
            );
            let ask = m.show(&At::AskSwitch("bank".into(), false));
            assert!(
                text(&ask).0.contains("Shop stops too:§r it needs Bank."),
                "{}",
                text(&ask).0
            );
            assert_eq!(
                ask.acts[1],
                (Press::Foot(1), Act::Switch("bank".into(), false))
            );
            let (body, _) = text(&m.show(&At::Manage));
            assert!(
                body.contains("2 things to look at")
                    && body.contains("it needs tea")
                    && body.contains("junk.wasm"),
                "{body}"
            );
        });
    }

    #[test]
    fn every_page_of_the_official_plugins_fits() {
        let all: Vec<_> = crate::pages::BUNDLED
            .iter()
            .map(|(id, _)| plugin(id, PluginState::Running, &[], &[]))
            .collect();
        let (pages, may_use) = (Pages::new(), |_: &CommandSpec| true);
        let tutorials = Tutorials::new();
        let m = Menu {
            all: &all,
            problems: &[],
            pages: &pages,
            tutorials: &tutorials,
            hidden: &[],
            viewer: OWNER,
            g_key: true,
            emote: None,
            may_use: &may_use,
        };
        for (id, _) in crate::pages::BUNDLED {
            let id = id.to_string();
            let spoilers = pages.get(&id).unwrap().spoilers.len();
            let ats = [At::Plugin(id.clone()), At::AskSwitch(id.clone(), false)]
                .into_iter()
                .chain((0..spoilers).map(|n| At::Spoiler(id.clone(), n)));
            for at in ats {
                let shown = m.show(&at);
                assert!(
                    !text(&shown).0.ends_with('…') && panels::whole(&shown.panel),
                    "{at:?} is cut"
                );
            }
        }
    }
}
