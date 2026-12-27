//! Parties: friends who share experience, talk among themselves and do not hurt each other.

use crate::plugin::Skills;
use crate::util::unix;
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Party {
    pub name: String,
    /// (uuid, name); the first is the leader.
    pub members: Vec<(String, String)>,
    /// Whether joining takes an invitation (or the password).
    pub locked: bool,
    pub password: String,
    pub share: bool,
}

#[derive(Default)]
pub struct Parties {
    list: Vec<Party>,
    /// Who invited whom: invited uuid -> party name.
    invites: HashMap<String, String>,
    /// Teleports waiting for a yes: who is asked (uuid) -> who asks (uuid), until when.
    asks: HashMap<String, (String, u64)>,
    last_teleport: HashMap<String, u64>,
}

impl Party {
    fn to_text(&self) -> String {
        let mut t = format!("locked={}\nshare={}\npassword={}\n", self.locked, self.share, self.password);
        for (u, n) in &self.members {
            t.push_str(&format!("member={u} {n}\n"));
        }
        t
    }

    fn from_text(name: &str, text: &str) -> Party {
        let mut p = Party { name: name.to_string(), ..Party::default() };
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "locked" => p.locked = v == "true",
                "share" => p.share = v == "true",
                "password" => p.password = v.to_string(),
                "member" => {
                    if let Some((u, n)) = v.split_once(' ') {
                        p.members.push((u.to_string(), n.to_string()));
                    }
                }
                _ => {}
            }
        }
        p
    }

    fn save(&self) {
        let key = format!("party/{}", self.name);
        if self.members.is_empty() {
            storage::delete(&key);
        } else if let Err(e) = storage::set(&key, self.to_text()) {
            warn!("cannot save the party {}: {e}", self.name);
        }
    }

    fn tell(&self, message: &str) {
        for (u, _) in &self.members {
            if let Some(p) = server::player_by_uuid(u) {
                p.send_message(message);
            }
        }
    }

    fn leads(&self, uuid: &str) -> bool {
        self.members.first().is_some_and(|m| m.0 == uuid)
    }
}

impl Parties {
    pub fn load() -> Parties {
        let list = storage::keys("party/")
            .iter()
            .filter_map(|k| Some(Party::from_text(k.strip_prefix("party/")?, &storage::get(k)?)))
            .filter(|p| !p.members.is_empty())
            .collect();
        Parties { list, ..Parties::default() }
    }

    fn at(&self, uuid: &str) -> Option<usize> {
        self.list.iter().position(|p| p.members.iter().any(|m| m.0 == uuid))
    }

    pub fn of(&self, uuid: &str) -> Option<&Party> {
        self.at(uuid).map(|i| &self.list[i])
    }

    /// The party that asked them to join.
    pub fn invited(&self, uuid: &str) -> Option<&str> {
        self.invites.get(uuid).map(String::as_str)
    }

    pub fn together(&self, a: &str, b: &str) -> bool {
        self.of(a).is_some_and(|p| p.members.iter().any(|m| m.0 == b))
    }

    /// The other members near enough to share a player's experience.
    pub fn sharers(&self, p: &Player, range: f64) -> Vec<i32> {
        let Some(party) = self.of(&p.uuid).filter(|p| p.share) else { return Vec::new() };
        party
            .members
            .iter()
            .filter(|m| m.0 != p.uuid)
            .filter_map(|m| server::player_by_uuid(&m.0))
            .filter(|o| o.location.dimension == p.location.dimension && o.location.distance(&p.location) <= range)
            .map(|o| o.id)
            .collect()
    }

    pub fn left(&mut self, uuid: &str) {
        self.invites.remove(uuid);
        self.asks.remove(uuid);
        self.asks.retain(|_, a| a.0 != uuid);
    }
}

fn good_name(n: &str) -> bool {
    (2..=16).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

const HELP: &[&str] = &[
    "§6§lParties",
    "§e/party create <name> [password] §7start a party",
    "§e/party invite <player> §7- §e/party accept §7ask someone in, or say yes",
    "§e/party join <party> [password] §7- §e/party leave",
    "§e/party info §7who is in it",
    "§e/party chat §7talk to your party only; §e/p <message> §7once",
    "§e/ptp <player> §7ask to teleport to a member; §e/ptp accept",
    "§7Leaders: §e/party kick|owner <player>§7, §eshare§7, §elock§7, §eunlock§7, §epassword <word>§7, §edisband",
];

impl Skills {
    /// Says something to the player's party. False when they have none.
    pub fn party_say(&mut self, p: &Player, message: &str) -> bool {
        let Some(party) = self.parties.of(&p.uuid) else {
            if let Some(o) = self.players.get_mut(&p.id) {
                o.party_chat = false;
            }
            return false;
        };
        party.tell(&format!("§a({}) §f{}§7: §f{}", party.name, p.name, message));
        true
    }

    fn join_party(&mut self, p: &Player, i: usize) {
        if self.parties.at(&p.uuid).is_some() {
            return p.send_message("§cYou are in a party already. §7/party leave");
        }
        if self.parties.list[i].members.len() >= self.cfg.party_max {
            return p.send_message("§cThat party is full.");
        }
        self.parties.invites.remove(&p.uuid);
        let party = &mut self.parties.list[i];
        party.members.push((p.uuid.clone(), p.name.clone()));
        party.save();
        party.tell(&format!("§a{} joined the party.", p.name));
        for member in party.members.iter().filter_map(|(uuid, _)| server::player_by_uuid(uuid)) {
            feats::give(&member, "skills:party");
        }
    }

    fn leave_party(&mut self, uuid: &str, how: &str) {
        let Some(i) = self.parties.at(uuid) else { return };
        let party = &mut self.parties.list[i];
        let Some(m) = party.members.iter().position(|m| m.0 == uuid) else { return };
        party.tell(&format!("§e{} {how}.", party.members[m].1));
        party.members.remove(m);
        party.save();
        if let (0, Some(next)) = (m, party.members.first()) {
            party.tell(&format!("§e{} leads the party now.", next.1));
        }
        if party.members.is_empty() {
            self.parties.list.remove(i);
        }
        if let Some(o) = self.players.values_mut().find(|o| o.uuid == uuid) {
            o.party_chat = false;
        }
    }

    pub fn party_command(&mut self, p: &Player, args: &[String]) -> Outcome {
        let sub = args.first().map(|s| s.to_lowercase()).unwrap_or_default();
        let arg = args.get(1).map(String::as_str);
        let mine = self.parties.at(&p.uuid);
        match (sub.as_str(), arg) {
            ("" | "info", _) if mine.is_some() => {
                let party = &self.parties.list[mine.unwrap()];
                p.send_message(&format!("§6§l{} §7({} of {})", party.name, party.members.len(), self.cfg.party_max));
                let names: Vec<String> = party
                    .members
                    .iter()
                    .enumerate()
                    .map(|(i, (u, n))| format!("{}{n}{}", if server::player_by_uuid(u).is_some() { "§a" } else { "§8" }, if i == 0 { " §6(leader)" } else { "" }))
                    .collect();
                p.send_message(&names.join("§7, "));
                p.send_message(&format!("§7Shares experience: §f{}§7. Locked: §f{}§7.", yes(party.share), yes(party.locked)));
            }
            ("" | "help" | "?", _) => HELP.iter().for_each(|l| p.send_message(l)),
            ("create", Some(name)) => {
                if mine.is_some() {
                    p.send_message("§cYou are in a party already. §7/party leave");
                } else if !good_name(name) {
                    p.send_message("§cA party's name has 2 to 16 letters, digits, - or _.");
                } else if self.parties.list.iter().any(|x| x.name.eq_ignore_ascii_case(name)) {
                    p.send_message("§cThere is a party with that name.");
                } else {
                    let party = Party {
                        name: name.to_string(),
                        members: vec![(p.uuid.clone(), p.name.clone())],
                        locked: true,
                        password: args.get(2).cloned().unwrap_or_default(),
                        share: true,
                    };
                    party.save();
                    self.parties.list.push(party);
                    p.send_message(&format!("§aYou started the party §e{name}§a. §7/party invite <player>"));
                }
            }
            ("join", Some(name)) => {
                let Some(i) = self.parties.list.iter().position(|x| x.name.eq_ignore_ascii_case(name)) else {
                    p.send_message("§cThere is no such party.");
                    return Outcome::Allow;
                };
                let party = &self.parties.list[i];
                let word = args.get(2).map(String::as_str).unwrap_or("");
                let invited = self.parties.invites.get(&p.uuid) == Some(&party.name);
                if invited || !party.locked || !party.password.is_empty() && party.password == word {
                    self.join_party(p, i);
                } else {
                    p.send_message("§cYou need an invitation or the password.");
                }
            }
            ("accept", _) => match self.parties.invites.get(&p.uuid).and_then(|n| self.parties.list.iter().position(|x| x.name == *n)) {
                Some(i) => self.join_party(p, i),
                None => p.send_message("§cNobody invited you."),
            },
            ("create" | "join", None) => return Outcome::Cancel,
            _ if mine.is_none() => p.send_message("§cYou are not in a party. §7/party help"),
            ("leave" | "quit", _) => {
                self.leave_party(&p.uuid, "left the party");
                p.send_message("§eYou left the party.");
            }
            ("chat", _) => {
                if let Some(o) = self.players.get_mut(&p.id) {
                    o.party_chat = !o.party_chat;
                    p.send_message(if o.party_chat { "§aOnly your party hears you now." } else { "§aEveryone hears you again." });
                }
            }
            ("invite", Some(name)) => match server::find_player(name) {
                Some(o) if o.id != p.id => {
                    let party = &self.parties.list[mine.unwrap()];
                    if party.members.iter().any(|m| m.0 == o.uuid) {
                        p.send_message("§eThey are in your party already.");
                    } else {
                        o.send_message(&format!("§a{} invites you to the party §e{}§a. §7/party accept", p.name, party.name));
                        p.send_message(&format!("§aYou invited {}.", o.name));
                        self.parties.invites.insert(o.uuid, party.name.clone());
                    }
                }
                Some(_) => p.send_message("§eYou are here already."),
                None => p.send_message("§cNo such player is online."),
            },
            (cmd @ ("kick" | "owner" | "share" | "lock" | "unlock" | "password" | "disband"), _) => {
                let i = mine.unwrap();
                if !self.parties.list[i].leads(&p.uuid) {
                    p.send_message("§cOnly the leader can do that.");
                    return Outcome::Allow;
                }
                self.lead(p, i, cmd, arg);
            }
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn lead(&mut self, p: &Player, i: usize, cmd: &str, arg: Option<&str>) {
        let party = &mut self.parties.list[i];
        match cmd {
            "share" => {
                party.share = !party.share;
                party.tell(if party.share { "§aThe party shares experience." } else { "§eThe party no longer shares experience." });
            }
            "lock" | "unlock" => {
                party.locked = cmd == "lock";
                p.send_message(if party.locked { "§aJoining takes an invitation now." } else { "§aAnyone can join now." });
            }
            "password" => {
                party.password = arg.unwrap_or("").to_string();
                p.send_message(if arg.is_some() { "§aThe password is set." } else { "§aThe password is gone." });
            }
            "disband" => {
                party.tell("§eThe party is over.");
                let gone = self.parties.list.remove(i);
                Party { members: Vec::new(), ..gone.clone() }.save();
                for o in self.players.values_mut().filter(|o| gone.members.iter().any(|m| m.0 == o.uuid)) {
                    o.party_chat = false;
                }
                return;
            }
            _ => {
                let Some(m) = arg.and_then(|n| party.members.iter().position(|m| m.1.eq_ignore_ascii_case(n))) else {
                    return p.send_message("§cThey are not in your party.");
                };
                if m == 0 {
                    return p.send_message("§cThat is you. §7/party leave");
                }
                if cmd == "kick" {
                    let uuid = party.members[m].0.clone();
                    return self.leave_party(&uuid, "was sent away");
                }
                party.members.swap(0, m);
                party.tell(&format!("§e{} leads the party now.", party.members[0].1));
            }
        }
        self.parties.list[i].save();
    }

    /// `/ptp <player>` and `/ptp accept`.
    pub fn party_teleport(&mut self, p: &Player, arg: Option<&str>) -> Outcome {
        let Some(arg) = arg else { return Outcome::Cancel };
        let t = unix();
        if arg.eq_ignore_ascii_case("accept") {
            let ask = self.parties.asks.remove(&p.uuid).filter(|a| a.1 > t);
            match ask.and_then(|a| server::player_by_uuid(&a.0)).filter(|o| self.parties.together(&o.uuid, &p.uuid)) {
                Some(o) => {
                    o.teleport(p.location);
                    o.send_message(&format!("§aYou are with {}.", p.name));
                    self.parties.last_teleport.insert(o.uuid, t);
                }
                None => p.send_message("§cNobody asked to come to you."),
            }
            return Outcome::Allow;
        }
        let left = (self.parties.last_teleport.get(&p.uuid).copied().unwrap_or(0) + self.cfg.party_teleport_cooldown as u64).saturating_sub(t);
        match server::find_player(arg) {
            Some(o) if o.id != p.id && self.parties.together(&o.uuid, &p.uuid) => {
                if left > 0 {
                    p.send_message(&format!("§cYou can teleport again in §e{left}s§c."));
                } else {
                    o.send_message(&format!("§a{} wants to teleport to you. §7/ptp accept", p.name));
                    p.send_message(&format!("§aYou asked {}.", o.name));
                    self.parties.asks.insert(o.uuid, (p.uuid.clone(), t + 60));
                }
            }
            _ => p.send_message("§cNo such member of your party is online."),
        }
        Outcome::Allow
    }
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parties_survive_a_restart() {
        let p = Party {
            name: "Moles".into(),
            members: vec![("u-1".into(), "Alex".into()), ("u-2".into(), "Steve with a space".into())],
            locked: true,
            password: "a=b c".into(),
            share: false,
        };
        assert_eq!(Party::from_text("Moles", &p.to_text()), p);
        assert!(p.leads("u-1") && !p.leads("u-2"));
        assert!(good_name("Moles") && !good_name("a") && !good_name("no/slash"));
    }
}
