//! What each page of the menu says and what its buttons do. Every page is a form, which a
//! Bedrock player sees as the game's own menu and a Java player as a dialog.

use crate::folder::{goes_with, runs};
use crate::pages::{Page, Pages};
use flint_plugin::{CommandSpec, Form, PluginStanding, PluginState};

/// Plugins on one page of the list, and commands on one page of theirs.
const PER_LIST: usize = 20;
const PER_COMMANDS: usize = 20;
/// The most characters a form's text and a button can have.
const BODY: usize = 4096;
const BUTTON: usize = 256;

/// Where in the menu a player is.
#[derive(Clone, Debug, PartialEq)]
pub enum At {
    List(usize),
    Plugin(String),
    Commands(String, usize),
    /// The question before the spoilers, and the spoilers' titles.
    Warning(String),
    Spoilers(String),
    Spoiler(String, usize),
    /// The owner's pages.
    Manage,
    AskSwitch(String, bool),
    AskReload,
}

/// What a button does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Go(At),
    Switch(String, bool),
    Reload,
    /// `/plugins check` or `/plugins stopped`, whose answers come in the chat.
    Tell(&'static str),
    Close,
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
    pub hidden: &'a [String],
    pub viewer: Viewer,
    /// Whether the player may use a command.
    pub may_use: &'a dyn Fn(&CommandSpec) -> bool,
}

/// A form, and what each of its answers does: one for each button, or yes and no.
pub struct Shown {
    pub form: Form,
    pub acts: Vec<Act>,
}

struct Buttons {
    title: String,
    body: String,
    buttons: Vec<(String, Act)>,
}

impl Buttons {
    fn new(title: &str) -> Buttons {
        Buttons { title: title.to_string(), body: String::new(), buttons: Vec::new() }
    }
    /// A paragraph, with an empty line before it.
    fn say(&mut self, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            if !self.body.is_empty() {
                self.body.push_str("\n\n");
            }
            self.body.push_str(text);
        }
    }
    fn button(&mut self, text: impl Into<String>, act: Act) {
        self.buttons.push((text.into(), act));
    }
    fn done(self) -> Shown {
        let form = Form::menu(&cut(&self.title, BUTTON), &cut(&self.body, BODY));
        let form = self.buttons.iter().fold(form, |f, (text, _)| f.button(&cut(text, BUTTON)));
        Shown { form, acts: self.buttons.into_iter().map(|(_, a)| a).collect() }
    }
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
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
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
        let mut seen: Vec<_> = self.all.iter().filter(|p| v.manages || (runs(p) && !self.hidden.contains(&p.info.id))).collect();
        seen.sort_by_key(|p| (name(self.pages, p).to_lowercase(), p.info.id.clone()));
        seen
    }

    fn name(&self, p: &PluginStanding) -> String {
        name(self.pages, p)
    }

    fn name_of(&self, id: &str) -> String {
        self.all.iter().find(|p| p.info.id == id).map_or_else(|| as_name(id), |p| self.name(p))
    }

    /// Bedrock's buttons are light and Java's dark, so each has its own shades.
    fn state(&self, p: &PluginStanding) -> &'static str {
        match (&p.state, self.viewer.bedrock) {
            (PluginState::Running, true) => "§2On",
            (PluginState::Running, false) => "§aOn",
            (PluginState::Off, true) => "§8Off",
            (PluginState::Off, false) => "§7Off",
            (PluginState::Stopped(_), true) => "§4Not running",
            (PluginState::Stopped(_), false) => "§cNot running",
        }
    }

    /// The page `at`. One the player may not see, or that is gone, leads back to the list.
    pub fn show(&self, at: &At) -> Shown {
        let plugin = |id: &str| self.seen().into_iter().find(|p| p.info.id == id);
        let page = |p: &PluginStanding| self.pages.get(&p.info.id).cloned().unwrap_or_default();
        let spoilers = |id: &str| plugin(id).filter(|_| self.viewer.spoilers).map(|p| (p, page(p))).filter(|(_, g)| !g.spoilers.is_empty());
        let shown = match at {
            At::List(n) => Some(self.list(*n)),
            At::Plugin(id) => plugin(id).map(|p| self.plugin(p, &page(p))),
            At::Commands(id, n) => plugin(id).map(|p| self.commands(p, *n)),
            At::Warning(id) => spoilers(id).map(|(p, _)| self.warning(p)),
            At::Spoilers(id) => spoilers(id).map(|(p, g)| self.spoilers(p, &g)),
            At::Spoiler(id, n) => spoilers(id).and_then(|(p, g)| self.spoiler(p, &g, *n)),
            At::Manage if self.viewer.manages => Some(self.manage()),
            At::AskSwitch(id, on) if self.viewer.manages => plugin(id).map(|p| self.ask_switch(p, &page(p), *on)),
            At::AskReload if self.viewer.manages => Some(self.ask_reload()),
            _ => None,
        };
        shown.unwrap_or_else(|| self.list(0))
    }

    fn list(&self, n: usize) -> Shown {
        let seen = self.seen();
        let of = seen.len().div_ceil(PER_LIST).max(1);
        let n = n.min(of - 1);
        let v = self.viewer;
        let mut b = Buttons::new("Plugins on this server");
        b.say(&match seen.len() {
            0 => "There are no plugins to show.".to_string(),
            1 => "One plugin adds to the game here. Pick it to read what it does.".to_string(),
            many => format!("{many} plugins add to the game here. Pick one to read what it does."),
        });
        if of > 1 {
            b.say(&format!("Page {} of {of}", n + 1));
        }
        if v.manages {
            let down = self.all.iter().filter(|p| matches!(p.state, PluginState::Stopped(_))).count();
            let off = self.all.iter().filter(|p| matches!(p.state, PluginState::Off)).count();
            if down + off > 0 {
                b.say(&format!("§e{down} not running, {off} switched off."));
            }
            b.button("Manage plugins", Act::Go(At::Manage));
        }
        let shade = if v.bedrock { "§8" } else { "§7" };
        for p in seen.into_iter().skip(n * PER_LIST).take(PER_LIST) {
            let mut text = self.name(p);
            if v.manages {
                text += &format!("§r: {}", self.state(p));
            }
            // A Java button has one line.
            if v.bedrock {
                let summary = self.pages.get(&p.info.id).map(|g| g.summary.as_str()).filter(|s| !s.is_empty()).unwrap_or(&p.info.description);
                text += &format!("\n§r{shade}{}", cut(summary.lines().next().unwrap_or(""), 60));
            }
            b.button(text, Act::Go(At::Plugin(p.info.id.clone())));
        }
        if n > 0 {
            b.button("Previous page", Act::Go(At::List(n - 1)));
        }
        if n + 1 < of {
            b.button("Next page", Act::Go(At::List(n + 1)));
        }
        b.button("Close", Act::Close);
        b.done()
    }

    fn usable<'p>(&self, p: &'p PluginStanding) -> Vec<&'p CommandSpec> {
        p.commands.iter().filter(|c| (self.may_use)(c)).collect()
    }

    fn plugin(&self, p: &PluginStanding, page: &Page) -> Shown {
        let id = &p.info.id;
        let mut b = Buttons::new(&self.name(p));
        if self.viewer.manages {
            b.say(&self.standing(p));
        }
        b.say(if page.about.is_empty() { &p.info.description } else { &page.about });
        if !page.adds.is_empty() {
            let lines: Vec<String> = page.adds.iter().map(|a| format!("- {a}")).collect();
            b.say(&format!("§lWhat it adds§r\n{}", lines.join("\n")));
        }
        if !page.start.trim().is_empty() {
            b.say(&format!("§lHow to begin§r\n{}", page.start.trim()));
        }
        let commands = self.usable(p).len();
        if commands > 0 {
            b.button(format!("Commands ({commands})"), Act::Go(At::Commands(id.clone(), 0)));
        }
        if self.viewer.spoilers && !page.spoilers.is_empty() {
            b.button(format!("Spoilers ({})", page.spoilers.len()), Act::Go(At::Warning(id.clone())));
        }
        if self.viewer.manages {
            let on = matches!(p.state, PluginState::Off);
            b.button(if on { "Switch on" } else { "Switch off" }, Act::Go(At::AskSwitch(id.clone(), on)));
        }
        b.button("Back", Act::Go(At::List(self.list_page(id))));
        b.done()
    }

    /// The page of the list a plugin is on.
    fn list_page(&self, id: &str) -> usize {
        self.seen().iter().position(|p| p.info.id == id).unwrap_or(0) / PER_LIST
    }

    /// What an owner wants to know about a plugin.
    fn standing(&self, p: &PluginStanding) -> String {
        let i = &p.info;
        let mut lines = vec![match &p.state {
            PluginState::Running => "§aOn§r".to_string(),
            PluginState::Off => "§7Switched off§r".to_string(),
            PluginState::Stopped(why) => format!("§cNot running:§r {why}"),
        }];
        let by = if i.authors.is_empty() { String::new() } else { format!(" by {}", i.authors.join(", ")) };
        lines.push(format!("Version {}{by}, from {}", i.version, p.file));
        let needs: Vec<String> = i.needs.iter().filter(|n| !n.optional).map(|n| self.name_of(&n.id)).collect();
        if !needs.is_empty() {
            lines.push(format!("Needs: {}", needs.join(", ")));
        }
        let users: Vec<String> = goes_with(self.all, &i.id).iter().map(|u| self.name_of(u)).collect();
        if runs(p) && !users.is_empty() {
            lines.push(format!("Needed by: {}", users.join(", ")));
        }
        lines.join("\n")
    }

    fn commands(&self, p: &PluginStanding, n: usize) -> Shown {
        let id = &p.info.id;
        let mut list = self.usable(p);
        list.sort_by(|a, b| a.name.cmp(&b.name));
        let of = list.len().div_ceil(PER_COMMANDS).max(1);
        let n = n.min(of - 1);
        let mut b = Buttons::new(&format!("{}: commands", self.name(p)));
        b.say(if list.is_empty() { "It has no commands you can use." } else { "The commands you can use." });
        if of > 1 {
            b.say(&format!("Page {} of {of}", n + 1));
        }
        let lines: Vec<String> = list
            .iter()
            .skip(n * PER_COMMANDS)
            .take(PER_COMMANDS)
            .map(|c| {
                let usage = if c.usage.is_empty() { format!("/{}", c.name) } else { c.usage.clone() };
                // (So that a page never has to be cut.)
                format!("§e{}§r {}", cut(&usage, 90), cut(&c.description, 90))
            })
            .collect();
        b.say(&lines.join("\n"));
        if n > 0 {
            b.button("Previous page", Act::Go(At::Commands(id.clone(), n - 1)));
        }
        if n + 1 < of {
            b.button("Next page", Act::Go(At::Commands(id.clone(), n + 1)));
        }
        b.button("Back", Act::Go(At::Plugin(id.clone())));
        b.done()
    }

    fn confirm(title: &str, body: &str, yes: &str, no: &str, acts: [Act; 2]) -> Shown {
        Shown { form: Form::confirm(&cut(title, BUTTON), &cut(body, BODY), yes, no), acts: acts.to_vec() }
    }

    fn warning(&self, p: &PluginStanding) -> Shown {
        let (id, name) = (&p.info.id, self.name(p));
        let body = format!("These pages tell what {name} hides: things that are more fun to find out by yourself. You see only the titles first.");
        Self::confirm(&format!("{name}: spoilers"), &body, "Show me", "Back", [Act::Go(At::Spoilers(id.clone())), Act::Go(At::Plugin(id.clone()))])
    }

    fn spoilers(&self, p: &PluginStanding, page: &Page) -> Shown {
        let id = &p.info.id;
        let mut b = Buttons::new(&format!("{}: spoilers", self.name(p)));
        b.say("Pick what you want to know. Nothing else is given away.");
        for (n, s) in page.spoilers.iter().enumerate().take(30) {
            b.button(s.title.clone(), Act::Go(At::Spoiler(id.clone(), n)));
        }
        b.button("Back", Act::Go(At::Plugin(id.clone())));
        b.done()
    }

    fn spoiler(&self, p: &PluginStanding, page: &Page, n: usize) -> Option<Shown> {
        let s = page.spoilers.get(n)?;
        let mut b = Buttons::new(&s.title);
        b.say(&s.text);
        b.button("Back to the titles", Act::Go(At::Spoilers(p.info.id.clone())));
        b.button(format!("Back to {}", self.name(p)), Act::Go(At::Plugin(p.info.id.clone())));
        Some(b.done())
    }

    fn manage(&self) -> Shown {
        let mut b = Buttons::new("Manage plugins");
        let n = |f: &dyn Fn(&PluginState) -> bool| self.all.iter().filter(|p| f(&p.state)).count();
        b.say(&format!("{} on, {} switched off, {} not running.", n(&|s| matches!(s, PluginState::Running)), n(&|s| matches!(s, PluginState::Off)), n(&|s| matches!(s, PluginState::Stopped(_)))));
        b.say("To switch one on or off, pick it from the list.");
        let stopped = self.all.iter().filter_map(|p| match &p.state {
            PluginState::Stopped(why) => Some(format!("§c{}:§r {why}", self.name(p))),
            _ => None,
        });
        let problems: Vec<String> = stopped.chain(self.problems.iter().map(|l| format!("§e-§r {l}"))).collect();
        match problems.len() {
            0 => b.say("§aNo problems.§r"),
            1 => b.say(&format!("§l1 thing to look at§r\n{}", problems[0])),
            n => b.say(&format!("§l{n} things to look at§r\n{}", problems.join("\n"))),
        }
        b.button("Reload all plugins", Act::Go(At::AskReload));
        if self.viewer.owner {
            b.button("What would a reload change?", Act::Tell("check"));
            b.button("What have plugins blocked?", Act::Tell("stopped"));
        }
        b.button("Back", Act::Go(At::List(0)));
        b.done()
    }

    fn ask_switch(&self, p: &PluginStanding, page: &Page, on: bool) -> Shown {
        let (id, name) = (&p.info.id, self.name(p));
        let mut body = Buttons::new("");
        if !on {
            let users: Vec<String> = goes_with(self.all, id).iter().map(|u| self.name_of(u)).collect();
            if !users.is_empty() {
                let what = if users.len() == 1 { "stops too:§r it needs" } else { "stop too:§r they need" };
                body.say(&format!("§e{} {what} {name}.", users.join(", ")));
            }
            body.say(&page.owner);
            if id == "guide" {
                body.say("§eThis menu goes away with it.§r /plugins on guide brings it back.");
            }
        }
        body.say("All plugins start anew, which takes a moment. If it adds items, blocks or land, restart the server afterwards to finish the change.");
        let (title, yes) = if on { (format!("Switch {name} on?"), "Switch on") } else { (format!("Switch {name} off?"), "Switch off") };
        Self::confirm(&title, &body.body, yes, "Cancel", [Act::Switch(id.clone(), on), Act::Go(At::Plugin(id.clone()))])
    }

    fn ask_reload(&self) -> Shown {
        let body = "All plugins start anew with the files that are in the plugins folder now, and with their settings as they are now. It takes a moment, and everybody can go on playing.";
        Self::confirm("Reload all plugins?", body, "Reload", "Cancel", [Act::Reload, Act::Go(At::Manage)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::plugin;

    const PLAYER: Viewer = Viewer { bedrock: true, manages: false, owner: false, spoilers: true };
    const OWNER: Viewer = Viewer { bedrock: false, manages: true, owner: true, spoilers: true };

    fn command(name: &str, op_level: u8) -> CommandSpec {
        CommandSpec { name: name.into(), description: "Does it".into(), usage: format!("/{name}"), aliases: vec![], op_level, permission: None }
    }

    fn folder() -> Vec<PluginStanding> {
        let mut create = plugin("create", PluginState::Running, &[], &[]);
        create.commands = vec![command("create", 2), command("gears", 0)];
        vec![
            create,
            plugin("maps", PluginState::Off, &[], &[]),
            plugin("bank", PluginState::Running, &[], &["economy"]),
            plugin("shop", PluginState::Running, &["economy"], &[]),
            plugin("old", PluginState::Stopped("it needs tea".into()), &["tea"], &[]),
        ]
    }

    fn with<R>(viewer: Viewer, hidden: &[&str], f: impl FnOnce(Menu) -> R) -> R {
        let (all, pages) = (folder(), Pages::new());
        let hidden: Vec<String> = hidden.iter().map(|h| h.to_string()).collect();
        let may_use = |c: &CommandSpec| viewer.manages || c.op_level == 0;
        f(Menu { all: &all, problems: &["junk.wasm is not used".into()], pages: &pages, hidden: &hidden, viewer, may_use: &may_use })
    }

    fn text(s: &Shown) -> (String, Vec<String>) {
        match &s.form {
            Form::Buttons(b) => {
                assert_eq!(b.buttons.len(), s.acts.len());
                assert!((1..=32).contains(&b.buttons.len()) && b.body.chars().count() <= BODY);
                (b.body.clone(), b.buttons.clone())
            }
            Form::Confirm(c) => {
                assert_eq!(s.acts.len(), 2);
                (c.body.clone(), vec![c.yes.clone(), c.no.clone()])
            }
            Form::Input(_) => unreachable!(),
        }
    }

    #[test]
    fn players_see_what_runs_and_no_switches() {
        with(PLAYER, &["bank"], |m| {
            let (_, buttons) = text(&m.show(&At::List(0)));
            assert_eq!(buttons, ["Create\n§r§8Machines that run on rotating shafts", "Shop\n§r§8What shop does", "Close"]);
            let (body, buttons) = text(&m.show(&At::Plugin("create".into())));
            assert!(body.contains("What it adds") && !body.contains("create.wasm"), "{body}");
            assert_eq!(buttons, ["Commands (1)", "Spoilers (2)", "Back"]);
            assert!(!text(&m.show(&At::Commands("create".into(), 0))).0.contains("/create"));
            // Nobody gets to an owner's page, or a hidden plugin's, by knowing it is there.
            for at in [At::Manage, At::AskReload, At::AskSwitch("create".into(), false), At::Plugin("bank".into()), At::Plugin("maps".into())] {
                assert_eq!(text(&m.show(&at)).1.last().unwrap(), "Close", "{at:?}");
            }
        });
    }

    #[test]
    fn spoilers_come_after_a_warning_and_can_be_off() {
        with(PLAYER, &[], |m| {
            let warning = m.show(&At::Warning("create".into()));
            assert_eq!(warning.acts, [Act::Go(At::Spoilers("create".into())), Act::Go(At::Plugin("create".into()))]);
            assert!(!text(&m.show(&At::Spoilers("create".into()))).0.contains("explosion"));
            assert!(text(&m.show(&At::Spoiler("create".into(), 0))).0.contains("explosion"));
        });
        with(Viewer { spoilers: false, ..PLAYER }, &[], |m| {
            assert_eq!(text(&m.show(&At::Plugin("create".into()))).1, ["Commands (1)", "Back"]);
            assert_eq!(text(&m.show(&At::Spoiler("create".into(), 0))).1.last().unwrap(), "Close");
        });
    }

    #[test]
    fn owners_see_everything_and_what_a_switch_does() {
        with(OWNER, &["bank"], |m| {
            let (body, buttons) = text(&m.show(&At::List(0)));
            assert!(body.contains("1 not running, 1 switched off"), "{body}");
            assert_eq!(buttons, ["Manage plugins", "Bank§r: §aOn", "Create§r: §aOn", "Maps§r: §7Off", "Old§r: §cNot running", "Shop§r: §aOn", "Close"]);
            let (body, buttons) = text(&m.show(&At::Plugin("bank".into())));
            assert!(body.contains("from bank.wasm") && body.contains("Needed by: Shop"), "{body}");
            assert!(buttons.contains(&"Switch off".into()));
            assert!(text(&m.show(&At::Plugin("maps".into()))).1.contains(&"Switch on".into()));
            let ask = m.show(&At::AskSwitch("bank".into(), false));
            assert!(text(&ask).0.contains("Shop stops too:§r it needs Bank."), "{}", text(&ask).0);
            assert_eq!(ask.acts[0], Act::Switch("bank".into(), false));
            let (body, _) = text(&m.show(&At::Manage));
            assert!(body.contains("2 things to look at") && body.contains("it needs tea") && body.contains("junk.wasm"), "{body}");
        });
    }

    #[test]
    fn long_lists_turn_pages() {
        let all: Vec<_> = (0..45).map(|i| plugin(&format!("p{i:02}"), PluginState::Running, &[], &[])).collect();
        let mut big = plugin("big", PluginState::Running, &[], &[]);
        big.commands = (0..155).map(|i| CommandSpec { description: "x".repeat(300), usage: "y".repeat(300), ..command(&format!("c{i:03}"), 0) }).collect();
        let all = [all, vec![big]].concat();
        let (pages, may_use) = (Pages::new(), |_: &CommandSpec| true);
        for viewer in [PLAYER, OWNER] {
            let m = Menu { all: &all, problems: &[], pages: &pages, hidden: &[], viewer, may_use: &may_use };
            assert_eq!(m.show(&At::List(1)).acts.iter().filter(|a| matches!(a, Act::Go(At::Plugin(_)))).count(), 20);
            assert_eq!(m.show(&At::List(99)).acts.iter().filter(|a| matches!(a, Act::Go(At::Plugin(_)))).count(), 6);
            assert!(m.show(&At::Plugin("p44".into())).acts.contains(&Act::Go(At::List(2))), "back to where it was");
            let (body, _) = text(&m.show(&At::Commands("big".into(), 7)));
            assert!(body.contains("Page 8 of 8"), "{body}");
            assert!(text(&m.show(&At::Commands("big".into(), 0))).0.chars().count() < BODY, "nothing is cut off the end");
        }
    }

    #[test]
    fn every_page_of_the_official_plugins_fits() {
        let all: Vec<_> = crate::pages::BUNDLED.iter().map(|(id, _)| plugin(id, PluginState::Running, &[], &[])).collect();
        let (pages, may_use) = (Pages::new(), |_: &CommandSpec| true);
        let m = Menu { all: &all, problems: &[], pages: &pages, hidden: &[], viewer: OWNER, may_use: &may_use };
        for (id, _) in crate::pages::BUNDLED {
            let id = id.to_string();
            let spoilers = pages.get(&id).unwrap().spoilers.len();
            let ats = [At::Plugin(id.clone()), At::AskSwitch(id.clone(), false)].into_iter().chain((0..spoilers).map(|n| At::Spoiler(id.clone(), n)));
            for at in ats {
                assert!(!text(&m.show(&at)).0.ends_with('…'), "{at:?} is cut");
            }
        }
    }
}
