//! What players say to each other: the public chat, and the staff who listen in.

use crate::commands::moderation::muted_text;
use crate::plugin::Essentials;
use crate::text::{Codes, color, color_with, fill, plain};
use crate::world;
use flint_plugin::prelude::*;
use flint_plugin::info;

/// The `&` codes a player may use somewhere (`chat`, `signs`, `nick`, `msg`...).
pub fn codes(p: &Player, place: &str) -> Codes {
    let may = |what: &str| p.has_permission(&format!("essentials.{place}.{what}"));
    Codes { color: may("color"), format: may("format"), magic: may("magic") }
}

/// Commands whose text is private already told to spies in full, or a password to someone.
const PRIVATE: [&str; 6] = ["login", "register", "msg", "r", "mail", "helpop"];

impl Essentials {
    pub fn ignores(&self, listener: &str, speaker: &str) -> bool {
        self.online.get(listener).is_some_and(|s| s.user.ignores.contains(speaker))
    }

    pub fn chat(&mut self, p: &Player, message: &str) -> ChatOutcome {
        self.active(&p.uuid);
        if let Some(m) = self.muted(&p.uuid) {
            p.send_message(&format!("§c{}", muted_text(m)));
            return ChatOutcome::Cancel;
        }
        let c = &self.cfg.chat;
        if !c.enabled {
            return ChatOutcome::Allow;
        }
        let mut msg = message.replace('§', "");
        let shout = c.radius > 0.0 && msg.starts_with('!') && msg.len() > 1 && p.has_permission("essentials.chat.shout");
        if shout {
            msg.remove(0);
        }
        let near = (c.radius > 0.0 && !shout).then_some(c.radius);
        let msg = color_with(msg.trim(), codes(p, "chat"));
        if plain(&msg).trim().is_empty() {
            return ChatOutcome::Cancel;
        }
        let line = self.chat_line(p, &msg);
        info!("{}", plain(&line));
        let mut heard = 0;
        for o in server::online_players() {
            let far = near.is_some_and(|r| o.location.dimension != p.location.dimension || o.location.distance(&p.location) > r);
            if self.ignores(&o.uuid, &p.uuid) && !p.has_permission("essentials.chat.ignoreexempt") {
                continue;
            }
            if !far {
                heard += (o.uuid != p.uuid) as u32;
                o.send_message(&line);
            } else if self.online.get(&o.uuid).is_some_and(|s| s.user.socialspy) {
                o.send_message(&format!("§8[far] {line}"));
            }
        }
        if near.is_some() && heard == 0 {
            p.send_action_bar("§7Nobody is near enough to hear you");
        }
        if near.is_none() && self.cfg.discord.chat {
            self.discord(&format!("**{}**: {}", p.name, plain(&msg)));
        }
        ChatOutcome::Cancel
    }

    pub fn prefix(&self, p: &Player) -> String {
        self.rank_prefix(self.rank(p))
    }

    /// The first rank in the config that a player has.
    pub fn rank(&self, p: &Player) -> Option<usize> {
        self.rank_nodes.iter().position(|node| p.has_permission(node))
    }

    pub fn rank_prefix(&self, rank: Option<usize>) -> String {
        rank.map(|n| color(&self.cfg.chat.ranks[n].prefix)).unwrap_or_default()
    }

    fn chat_line(&self, p: &Player, msg: &str) -> String {
        fill(
            &color(&self.cfg.chat.format),
            &[
                ("PREFIX", &self.prefix(p)),
                ("DISPLAYNAME", &self.display(p)),
                ("PLAYER", &p.name),
                ("WORLD", world::dim_title(p.location.dimension)),
                ("MESSAGE", msg),
            ],
        )
    }

    /// Show staff who asked for it (/socialspy) what a player typed.
    pub fn spy(&self, p: &Player, line: &str) {
        let name = self.command_name(line.split_whitespace().next().unwrap_or(""));
        if PRIVATE.contains(&name) {
            return;
        }
        for (uuid, s) in &self.online {
            if s.user.socialspy && *uuid != p.uuid {
                if let Some(o) = server::get_player(s.id).filter(|o| o.has_permission("essentials.socialspy.commands")) {
                    o.send_message(&format!("§8{}: /{line}", p.name));
                }
            }
        }
    }

    /// Show spies a private message neither they sent nor got.
    pub fn spy_message(&self, from: &str, to: &str, line: &str) {
        for (uuid, s) in &self.online {
            if s.user.socialspy && uuid != from && uuid != to {
                server::send_message(s.id, line);
            }
        }
    }

    /// Run the commands of a powertool. False when the item is none.
    pub fn powertool(&mut self, p: &Player, item: &str, clicked: Option<&str>) -> bool {
        let Some(s) = self.online.get(&p.uuid) else { return false };
        if s.user.powertools_off || s.user.powertools.is_empty() || !p.has_permission("essentials.powertool") {
            return false;
        }
        let Some(lines) = s.user.powertools.get(item).cloned() else { return false };
        for l in lines {
            if l.contains("{player}") && clicked.is_none() {
                continue;
            }
            let l = l.replace("{player}", clicked.unwrap_or_default());
            match l.strip_prefix("c:") {
                Some(text) => {
                    if let ChatOutcome::Allow = self.chat(p, text) {
                        crate::text::broadcast(&format!("<{}> {text}", p.name));
                    }
                }
                None => server::run_command_as(p.id, l.trim_start_matches('/')),
            }
        }
        true
    }
}
