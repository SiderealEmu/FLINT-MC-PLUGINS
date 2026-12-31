//! The commands.

use crate::config::Config;
use crate::data::{Ability, Skill};
use crate::plugin::{Skills, Source};
use crate::screens::Page;
use crate::store::{self, Profile};
use crate::ui::Toggle;
use flint_plugin::prelude::*;

const REPAIRING: &str = "repairing";

/// Lines on a page of the leaderboard.
const PAGE: u32 = 10;

struct Spec {
    name: &'static str,
    aliases: &'static [&'static str],
    about: &'static str,
    usage: &'static str,
    /// The permission it needs, and the operator level that has it by default.
    needs: Option<(&'static str, u8)>,
}

const COMMANDS: &[Spec] = &[
    Spec { name: "skills", aliases: &["mcstats", "mcmmo"], about: "View your skills and perks", usage: "/skills [help|stats|plain|reload|<skill>]", needs: None },
    Spec { name: "skilltop", aliases: &["mctop"], about: "View skill leaderboards", usage: "/skilltop [skill] [page]", needs: Some(("skills.command.top", 0)) },
    Spec { name: "skillrank", aliases: &["mcrank"], about: "View a player's leaderboard ranks", usage: "/skillrank [player]", needs: Some(("skills.command.rank", 0)) },
    Spec { name: "inspect", aliases: &["mcinspect"], about: "Inspect another player's skills", usage: "/inspect <player>", needs: Some(("skills.command.inspect", 0)) },
    Spec { name: "skillcooldowns", aliases: &["mccooldown"], about: "Check your ability cooldowns", usage: "/skillcooldowns", needs: None },
    Spec { name: "skillability", aliases: &["mcability"], about: "Toggle tool ability activation", usage: "/skillability", needs: None },
    Spec { name: "xpbar", aliases: &["mcxpbar"], about: "Toggle skill XP bars", usage: "/xpbar", needs: None },
    Spec { name: "skillboard", aliases: &["mcscoreboard"], about: "Toggle the skills sidebar", usage: "/skillboard", needs: None },
    Spec { name: "skillnotify", aliases: &["mcnotify"], about: "Toggle ability notifications", usage: "/skillnotify", needs: None },
    Spec { name: "party", aliases: &[], about: "Create or manage a party", usage: "/party help", needs: Some(("skills.party", 0)) },
    Spec { name: "p", aliases: &["pc"], about: "Send a message to your party", usage: "/p <message>", needs: Some(("skills.party", 0)) },
    Spec { name: "ptp", aliases: &[], about: "Teleport to a party member", usage: "/ptp <player|accept>", needs: Some(("skills.party.teleport", 0)) },
    Spec { name: "addlevels", aliases: &[], about: "Add skill levels to a player", usage: "/addlevels <player> <skill|all> <levels>", needs: Some(("skills.admin.levels", 2)) },
    Spec { name: "addskillxp", aliases: &["addxp"], about: "Give skill XP to a player", usage: "/addskillxp <player> <skill|all> <amount>", needs: Some(("skills.admin.levels", 2)) },
    Spec { name: "setlevel", aliases: &["mmoedit"], about: "Set a player's skill level", usage: "/setlevel <player> <skill|all> <level>", needs: Some(("skills.admin.levels", 2)) },
    Spec { name: "skillreset", aliases: &[], about: "Reset a player's skill level", usage: "/skillreset <player> <skill|all>", needs: Some(("skills.admin.levels", 2)) },
    Spec { name: "skillrefresh", aliases: &["mcrefresh"], about: "Reset a player's ability cooldowns", usage: "/skillrefresh [player]", needs: Some(("skills.admin.refresh", 2)) },
    Spec { name: "xprate", aliases: &[], about: "Set a temporary XP multiplier event", usage: "/xprate <number|reset>", needs: Some(("skills.admin.rate", 3)) },
    Spec { name: "skillgod", aliases: &["mcgod"], about: "Toggle invulnerability", usage: "/skillgod", needs: Some(("skills.admin.god", 3)) },
    Spec { name: "skillremove", aliases: &["mcremove"], about: "Remove a player's skill data", usage: "/skillremove <player>", needs: Some(("skills.admin.remove", 4)) },
];

pub fn register() -> Result<(), String> {
    for (node, about, level) in [
        ("skills.command.top", "View skill leaderboards", 0),
        ("skills.command.rank", "View player leaderboard ranks", 0),
        ("skills.command.inspect", "Inspect other players' skills", 0),
        ("skills.party", "Use parties", 0),
        ("skills.party.teleport", "Teleport to party members", 0),
        ("skills.admin.levels", "Modify player skill levels", 2),
        ("skills.admin.refresh", "Reset ability cooldowns", 2),
        ("skills.admin.rate", "Manage server XP rate events", 3),
        ("skills.admin.god", "Toggle god mode", 3),
        ("skills.admin.reload", "Reload Skills config", 3),
        ("skills.admin.remove", "Delete player skill records", 4),
        // Everyone has these, operators too. Refuse one to lift the limit for a player or
        // a group: /perm group vip add -skills.limits.cooldown
        ("skills.limits.cooldown", "Subject to ability cooldowns", 0),
        ("skills.limits.death", "Subject to death level loss", 0),
    ] {
        declare(node, about, level)?;
    }
    for s in Skill::ALL {
        declare(&format!("skills.skill.{}", s.key()), &format!("Use {}", s.name()), 0)?;
    }
    for a in Ability::ALL {
        declare(&format!("skills.ability.{}", a.key()), &format!("Use {}", a.name()), 0)?;
    }
    for c in COMMANDS {
        let mut cmd = Command::new(c.name).description(c.about).usage(c.usage);
        for a in c.aliases {
            cmd = cmd.alias(a);
        }
        if let Some((node, level)) = c.needs {
            cmd = cmd.op_level(level).permission(node);
        }
        if let Err(e) = cmd.register() {
            // Another plugin may have the name: the others still work.
            flint_plugin::warn!("no /{}: {e}", c.name);
        }
    }
    for s in Skill::ALL {
        let key = s.key();
        // /repair is what admins expect of Essentials: it repairs an item.
        let name = if s == Skill::Repair { REPAIRING } else { &key };
        let cmd = Command::new(name).description(&format!("View {} level and perks", s.name())).usage(&format!("/{name} [player]"));
        if let Err(e) = cmd.register() {
            flint_plugin::warn!("no /{name}: {e}");
        }
    }
    Ok(())
}

fn declare(node: &str, about: &str, level: u8) -> Result<(), String> {
    permission::declare(node, about, level)
}

fn say(lines: impl IntoIterator<Item = String>) {
    for l in lines {
        server::reply(&l);
    }
}

/// Where an administrator's change goes: a player who is here, or one in the database.
enum Who {
    Here(i32),
    Away(String, String, Profile),
}

impl Skills {
    fn may_command(sender: &CommandSender, node: &str) -> bool {
        sender.player().is_none_or(|p| p.has_permission(node))
    }

    fn who(&self, name: &str) -> Option<Who> {
        if let Some(p) = server::find_player(name).filter(|p| self.players.contains_key(&p.id)) {
            return Some(Who::Here(p.id));
        }
        let (uuid, name) = store::find(name)?;
        let prof = Profile::load(&uuid).ok()??;
        Some(Who::Away(uuid, name, prof))
    }

    /// A copy of someone's levels and how their name is written.
    fn look_up(&self, name: &str) -> Option<(String, String, Profile)> {
        Some(match self.who(name)? {
            Who::Here(id) => {
                let o = &self.players[&id];
                (o.uuid.clone(), o.name.clone(), o.prof.clone())
            }
            Who::Away(u, n, p) => (u, n, p),
        })
    }

    /// Changes someone's levels, here or not.
    fn edit(&mut self, name: &str, change: impl FnOnce(&Config, &mut Profile)) -> Option<String> {
        match self.who(name)? {
            Who::Here(id) => {
                let o = self.players.get_mut(&id)?;
                change(&self.cfg, &mut o.prof);
                let (uuid, name) = (o.uuid.clone(), o.name.clone());
                o.prof.save(&uuid, &name);
                Some(name)
            }
            Who::Away(uuid, name, mut prof) => {
                change(&self.cfg, &mut prof);
                prof.save(&uuid, &name);
                Some(name)
            }
        }
    }

    fn overview(&self, name: &str, prof: &Profile) -> Vec<String> {
        let mut out = vec![format!("§6§l{name}'s Skills")];
        for g in [crate::data::Group::Combat, crate::data::Group::Gathering, crate::data::Group::Other] {
            let line: Vec<String> = Skill::ALL.into_iter().filter(|s| s.group() == g).map(|s| format!("§e{} §a{}", s.name(), prof.levels[s.i()])).collect();
            out.push(line.join("§7, "));
        }
        out.push(format!("§6Power Level: §a{}", prof.power()));
        out
    }

    pub fn command(&mut self, sender: CommandSender, command: &str, args: &[String]) -> Outcome {
        let me = sender.player().cloned();
        // An alias comes as it was typed.
        let name = COMMANDS.iter().find(|c| c.name == command || c.aliases.contains(&command)).map_or(command, |c| c.name);
        if let Some(s) = Skill::ALL.into_iter().find(|s| s.key() == name || *s == Skill::Repair && name == REPAIRING) {
            return self.skill_command(me.as_ref(), s, args.first());
        }
        let first = args.first().map(String::as_str);
        match name {
            "skills" => match first {
                None => match &me {
                    Some(p) => self.open_page(p, Page::Skills),
                    None => return Outcome::Cancel,
                },
                Some("stats") => {
                    let Some(o) = me.as_ref().and_then(|p| self.players.get(&p.id)) else { return Outcome::Cancel };
                    say(self.overview(&o.name, &o.prof));
                }
                Some("plain") => match &me {
                    Some(p) => self.switch_plain(p),
                    None => return players_only(),
                },
                Some("help") => say(HELP.iter().map(|l| l.to_string())),
                Some("reload") if Self::may_command(&sender, "skills.admin.reload") => {
                    let problems = self.reload_config();
                    if problems.is_empty() {
                        server::reply("§aSkills config reloaded.");
                    }
                    say(problems.into_iter().map(|p| format!("§c{p}")));
                }
                Some(s) => match Skill::parse(s) {
                    Some(s) => return self.skill_command(me.as_ref(), s, args.get(1)),
                    None => return Outcome::Cancel,
                },
            },
            "skilltop" => return self.top(args),
            "skillrank" => {
                let Some(name) = first.map(str::to_string).or(me.map(|p| p.name)) else { return Outcome::Cancel };
                self.save_all();
                let Some((uuid, name, _)) = self.look_up(&name) else { return unknown() };
                say([format!("§6§l{name}'s Ranks")]);
                let mut any = false;
                for s in Skill::ALL {
                    if let Some(n) = store::place(&uuid, Some(s)) {
                        say([format!("§e{}: §a#{n}", s.name())]);
                        any = true;
                    }
                }
                match store::place(&uuid, None) {
                    Some(n) => say([format!("§6Overall: §a#{n}")]),
                    None if !any => server::reply("§7No levels yet."),
                    None => {}
                }
            }
            "inspect" => {
                let Some(name) = first else { return Outcome::Cancel };
                let Some((_, name, prof)) = self.look_up(name) else { return unknown() };
                say(self.overview(&name, &prof));
            }
            "skillcooldowns" => {
                let Some(p) = me else { return players_only() };
                say(["§6§lAbility Cooldowns".to_string()]);
                for a in Ability::ALL {
                    let state = match (self.can_use(p.id, a), self.cooldown_left(p.id, a)) {
                        (false, _) => "§8Locked".to_string(),
                        (true, 0) => "§aReady".to_string(),
                        (true, s) => format!("§e{s}s"),
                    };
                    say([format!("§f{}: {state}", a.name())]);
                }
            }
            "skillability" | "xpbar" | "skillboard" | "skillnotify" | "skillgod" => {
                let Some(p) = me else { return players_only() };
                self.toggle(
                    &p,
                    match name {
                        "skillability" => Toggle::Abilities,
                        "xpbar" => Toggle::Bars,
                        "skillboard" => Toggle::Sidebar,
                        "skillnotify" => Toggle::Notices,
                        _ => Toggle::God,
                    },
                );
            }
            "party" => {
                let Some(p) = me else { return players_only() };
                return self.party_command(&p, args);
            }
            "p" => {
                let Some(p) = me else { return players_only() };
                if args.is_empty() {
                    return Outcome::Cancel;
                }
                if !self.party_say(&p, &args.join(" ")) {
                    server::reply("§cYou aren't in a party. §7Run /party help for commands.");
                }
            }
            "ptp" => {
                let Some(p) = me else { return players_only() };
                return self.party_teleport(&p, first);
            }
            "addlevels" | "addskillxp" | "setlevel" | "skillreset" => return self.change(name, args),
            "skillrefresh" => {
                let Some(name) = first.map(str::to_string).or(me.map(|p| p.name)) else { return Outcome::Cancel };
                match self.edit(&name, |_, p| p.cooldowns = Default::default()) {
                    Some(n) => server::reply(&format!("§aReset all ability cooldowns for {n}.")),
                    None => return unknown(),
                }
            }
            "xprate" => match first {
                None => server::reply(&format!("§eCurrent XP rate: §a{}x§e.", self.event_rate.unwrap_or(1.0))),
                Some("reset") => {
                    self.event_rate = None;
                    server::broadcast("§eThe XP event has ended. Skill XP rates are back to normal.");
                }
                Some(n) => match n.parse::<f64>() {
                    Ok(n) if n.is_finite() && (0.0..=1000.0).contains(&n) => {
                        self.event_rate = Some(n);
                        server::broadcast(&format!("§6§lXP Event! §eAll skills now earn §a{n}x §eXP!"));
                    }
                    _ => return Outcome::Cancel,
                },
            },
            "skillremove" => {
                let Some(name) = first else { return Outcome::Cancel };
                let Some((uuid, name, _)) = self.look_up(name) else { return unknown() };
                if let Some(o) = self.players.values_mut().find(|o| o.uuid == uuid) {
                    o.prof = Profile::default();
                }
                match store::forget(&uuid) {
                    Ok(()) => server::reply(&format!("§aRemoved skill data for {name}.")),
                    Err(e) => server::reply(&format!("§cFailed to remove player data: {e}")),
                }
            }
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn skill_command(&self, me: Option<&Player>, s: Skill, other: Option<&String>) -> Outcome {
        let Some(name) = other.cloned().or(me.map(|p| p.name.clone())) else { return Outcome::Cancel };
        if other.is_some() && me.is_some_and(|p| !p.has_permission("skills.command.inspect")) {
            server::reply("§cYou don't have permission to inspect other players' skills.");
            return Outcome::Allow;
        }
        let Some((_, name, prof)) = self.look_up(&name) else { return unknown() };
        say(self.skill_page(&name, &prof, s));
        Outcome::Allow
    }

    fn top(&mut self, args: &[String]) -> Outcome {
        let (mut skill, mut page) = (None, 1);
        for a in args {
            if let Ok(n) = a.parse::<u32>() {
                page = n.clamp(1, 1_000_000);
            } else if let Some(s) = Skill::parse(a) {
                skill = Some(s);
            } else {
                return Outcome::Cancel;
            }
        }
        self.save_all();
        let list = store::top(skill, page, PAGE);
        say([format!("§6§l{} Leaderboard §r§7(Page {page})", skill.map_or("Overall".to_string(), |s| s.name().to_string()))]);
        if list.is_empty() {
            server::reply("§7No entries on this page.");
        }
        for (i, (name, level)) in list.iter().enumerate() {
            say([format!("§e{}. §f{name} §7- §a{level}", (page - 1) * PAGE + i as u32 + 1)]);
        }
        Outcome::Allow
    }

    /// `/addlevels`, `/addskillxp`, `/setlevel` and `/skillreset`.
    fn change(&mut self, command: &str, args: &[String]) -> Outcome {
        let (Some(name), Some(what)) = (args.first(), args.get(1)) else { return Outcome::Cancel };
        let skills: Vec<Skill> = if what.eq_ignore_ascii_case("all") {
            Skill::ALL.to_vec()
        } else {
            match Skill::parse(what) {
                Some(s) => vec![s],
                None => {
                    server::reply("§cUnknown skill.");
                    return Outcome::Allow;
                }
            }
        };
        let n = match (command, args.get(2).and_then(|n| n.parse::<u32>().ok())) {
            ("skillreset", _) => 0,
            (_, Some(n)) if n <= 1_000_000_000 => n,
            _ => return Outcome::Cancel,
        };
        let label = if skills.len() > 1 { "all skills".to_string() } else { skills[0].name().to_string() };
        // Someone who is here sees experience arrive the usual way.
        if let ("addskillxp", Some(Who::Here(id))) = (command, self.who(name)) {
            for s in skills {
                self.gain(id, s, n as f64, Source::Command);
            }
            server::reply(&format!("§aAdded {n} XP in {label}."));
            return Outcome::Allow;
        }
        const MOST: u32 = 1_000_000;
        let done = self.edit(name, |cfg, p| {
            for s in skills {
                let i = s.i();
                match command {
                    "addlevels" => p.levels[i] = p.levels[i].saturating_add(n).min(MOST),
                    "addskillxp" => {
                        p.xp[i] += n as f64;
                        while p.xp[i] >= cfg.needed(p.levels[i]) {
                            p.xp[i] -= cfg.needed(p.levels[i]);
                            p.levels[i] += 1;
                        }
                    }
                    _ => {
                        p.levels[i] = n.min(MOST);
                        p.xp[i] = 0.0;
                    }
                }
                if cfg.cap > 0 {
                    p.levels[i] = p.levels[i].min(cfg.cap);
                }
            }
        });
        let Some(name) = done else { return unknown() };
        let text = match command {
            "addlevels" => format!("Added {n} level(s) in {label} for {name}."),
            "addskillxp" => format!("Added {n} XP in {label} for {name}."),
            "setlevel" => format!("Set {name}'s {label} level to {n}."),
            _ => format!("Reset {name}'s {label} level."),
        };
        server::reply(&format!("§a{text}"));
        if let Some(p) = server::find_player(&name) {
            p.send_message("§eYour skill levels were updated. §7(/skills)");
        }
        Outcome::Allow
    }

    pub fn complete(&self, _sender: CommandSender, command: &str, args: &[String]) -> Vec<String> {
        let name = COMMANDS.iter().find(|c| c.name == command || c.aliases.contains(&command)).map_or(command, |c| c.name);
        let players = || server::online_players().into_iter().map(|p| p.name).collect::<Vec<_>>();
        let skills = |all: bool| Skill::ALL.iter().map(|s| s.key()).chain(all.then(|| "all".to_string())).collect::<Vec<_>>();
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let list = match (name, args.len()) {
            ("skills", 1) => [skills(false), words(&["stats", "help", "plain", "reload"])].concat(),
            ("skilltop", 1) => skills(false),
            ("skillrank" | "inspect" | "skillrefresh" | "skillremove", 1) => players(),
            ("addlevels" | "addskillxp" | "setlevel" | "skillreset", 1) => players(),
            ("addlevels" | "addskillxp" | "setlevel" | "skillreset", 2) => skills(true),
            ("xprate", 1) => words(&["2", "3", "reset"]),
            ("ptp", 1) => [players(), words(&["accept"])].concat(),
            ("party", 1) => words(&["create", "invite", "accept", "join", "leave", "info", "chat", "kick", "owner", "share", "lock", "unlock", "password", "disband", "help"]),
            ("party", 2) if matches!(args[0].as_str(), "invite" | "kick" | "owner") => players(),
            (s, 1) if Skill::ALL.iter().any(|k| k.key() == s) => players(),
            _ => Vec::new(),
        };
        let start = args.last().map(|s| s.to_lowercase()).unwrap_or_default();
        list.into_iter().filter(|w| w.to_lowercase().starts_with(&start)).collect()
    }
}

fn unknown() -> Outcome {
    server::reply("§cPlayer not found.");
    Outcome::Allow
}

fn players_only() -> Outcome {
    server::reply("Only players can use this command.");
    Outcome::Allow
}

const HELP: &[&str] = &[
    "§6§lSkills Help",
    "§7Level up skills as you play to unlock passive perks and active abilities.",
    "§7Abilities: right-click a tool to ready it, then use it. (Bedrock: double-sneak while standing still.)",
    "§e/skills §7open menu  §e/skills stats §7chat overview  §e/skills plain §7simple menu  §e/<skill> §7skill info",
    "§e/skilltop [skill] §7- §e/skillrank [player] §7- §e/inspect <player>",
    "§e/skillcooldowns §7- §e/skillability §7- §e/xpbar §7- §e/skillboard §7- §e/skillnotify",
    "§e/party help §7party commands and XP sharing",
];
