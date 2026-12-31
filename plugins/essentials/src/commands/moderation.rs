//! Kicks, bans, mutes and jails.

use super::page;
use super::places::good_name;
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::store::{self, Ban, Loc, Place, Sentence, User, now};
use crate::text::{color, duration, parse_duration};
use flint_plugin::prelude::*;

fn left(until: i64) -> String {
    if until == 0 { "permanently".into() } else { format!("for {}", duration(until - now())) }
}

pub fn ban_text(b: &Ban) -> String {
    let end = if b.until == 0 { String::new() } else { format!("\n§7Expires in {}", duration(b.until - now())) };
    format!("§cYou are banned from this server\n§f{}{end}", b.reason)
}

pub fn muted_text(m: &Sentence) -> String {
    let why = if m.reason.is_empty() { String::new() } else { format!(": {}", m.reason) };
    if m.until == 0 { format!("You are muted{why}") } else { format!("You are muted for {}{why}", duration(m.until - now())) }
}

/// The words after a command as a reason.
fn reason(a: &[String], from: usize, default: &str) -> String {
    let r = color(&a.get(from..).unwrap_or_default().join(" "));
    if r.is_empty() { default.into() } else { r }
}

/// `[time] [reason]` from a word on: when it ends (0: never) and why.
fn term(a: &[String], from: usize) -> (i64, String) {
    match a.get(from).and_then(|t| parse_duration(t)) {
        Some(d) => (now() + d, reason(a, from + 1, "")),
        None => (0, reason(a, from, "")),
    }
}

/// Players may not punish those who are exempt; the console may.
fn may_punish(e: &Essentials, ctx: &Ctx, uuid: &str) -> Res {
    let exempt = match e.player(uuid) {
        Some(p) => p.has_permission("essentials.punish.exempt"),
        None => e.user(uuid)?.is_some_and(|u| u.exempt),
    };
    if ctx.who.is_some() && exempt && ctx.uuid() != uuid { Err("That player is exempt from punishments".into()) } else { Ok(()) }
}

fn announce(e: &Essentials, ctx: &Ctx, msg: &str) {
    if e.cfg.moderation.notify {
        e.notify("notify", &format!("§6{msg}"));
    }
    if !ctx.may("notify") || ctx.who.is_none() || !e.cfg.moderation.notify {
        ctx.say(format!("§6{msg}"));
    }
    if e.cfg.discord.moderation {
        e.discord(&format!("🔨 {msg}"));
    }
}

pub fn kick(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = e.target(ctx, a.first().ok_or(Fail::Usage)?)?;
    may_punish(e, ctx, &p.uuid)?;
    let why = reason(a, 1, "Kicked from the server");
    crate::text::kick(&p, &why);
    store::record(&p.uuid, "kick", ctx.name(), &why, 0)?;
    announce(e, ctx, &format!("{} kicked {}: §f{why}", ctx.name(), p.name));
    Ok(())
}

pub fn kickall(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let why = reason(a, 0, "Kicked from the server");
    let mut n = 0;
    for p in server::online_players().into_iter().filter(|p| !ctx.is(p)) {
        crate::text::kick(&p, &why);
        n += 1;
    }
    announce(e, ctx, &format!("{} kicked {}", ctx.name(), crate::text::plural(n, "player")));
    Ok(())
}

fn ban_player(e: &mut Essentials, ctx: &Ctx, u: &User, until: i64, why: String) -> Res {
    may_punish(e, ctx, &u.uuid)?;
    let b = Ban { target: u.uuid.clone(), name: u.name.clone(), by: ctx.name().into(), reason: why.clone(), at: now(), until };
    store::set_ban("player", &b)?;
    store::record(&u.uuid, "ban", ctx.name(), &why, until)?;
    if let Some(p) = e.player(&u.uuid) {
        crate::text::kick(&p, &ban_text(&b));
    }
    announce(e, ctx, &format!("{} banned {} {}: §f{why}", ctx.name(), u.name, left(until)));
    Ok(())
}

pub fn ban(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let u = e.find_user(a.first().ok_or(Fail::Usage)?)?;
    ban_player(e, ctx, &u, 0, reason(a, 1, "Banned by an operator"))
}

pub fn tempban(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let u = e.find_user(a.first().ok_or(Fail::Usage)?)?;
    let d = a.get(1).and_then(|t| parse_duration(t)).filter(|d| *d > 0).ok_or(Fail::Usage)?;
    ban_player(e, ctx, &u, now() + d, reason(a, 2, "Banned by an operator"))
}

/// The address someone means: one they typed, or a player's.
fn address(e: &Essentials, typed: &str) -> Res<String> {
    if let Ok(ip) = typed.parse::<std::net::IpAddr>() {
        return Ok(ip.to_string());
    }
    let u = e.find_user(typed)?;
    u.ip.ok_or_else(|| format!("No IP address on record for {}", u.name).into())
}

fn ban_address(e: &mut Essentials, ctx: &Ctx, typed: &str, until: i64, why: String) -> Res {
    let ip = address(e, typed)?;
    let here: Vec<String> = e.online.values().filter(|s| s.user.ip.as_deref() == Some(&ip)).map(|s| s.user.uuid.clone()).collect();
    if here.iter().any(|u| u == ctx.uuid()) {
        return Err("You can't ban your own IP address".into());
    }
    for u in &here {
        may_punish(e, ctx, u)?;
    }
    let b = Ban { target: ip.clone(), name: typed.into(), by: ctx.name().into(), reason: why.clone(), at: now(), until };
    store::set_ban("ip", &b)?;
    for u in here {
        if let Some(p) = e.player(&u) {
            crate::text::kick(&p, &ban_text(&b));
        }
    }
    announce(e, ctx, &format!("{} banned IP {ip} {}: §f{why}", ctx.name(), left(until)));
    Ok(())
}

pub fn banip(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    ban_address(e, ctx, a.first().ok_or(Fail::Usage)?, 0, reason(a, 1, "Banned by an operator"))
}

pub fn tempbanip(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let d = a.get(1).and_then(|t| parse_duration(t)).filter(|d| *d > 0).ok_or(Fail::Usage)?;
    ban_address(e, ctx, &a[0], now() + d, reason(a, 2, "Banned by an operator"))
}

/// Lift a ban here and in the game's own list (bans from before this plugin).
fn lift(e: &mut Essentials, ctx: &Ctx, kind: &str, targets: &[&str], command: &str) -> Res {
    if !e.games_own(&format!("{command} {}", targets[0])) {
        // It came back to us: whoever asked first has their answer.
        return Ok(());
    }
    let mut found = false;
    for t in targets {
        found |= store::unban(kind, t)?;
        let safe = !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c));
        if safe {
            let out = server::run_command(&format!("execute run {command} {t}"));
            found |= out.iter().any(|l| l.contains("Unbanned"));
        }
    }
    if !found {
        return Err("That player or IP is not banned".into());
    }
    announce(e, ctx, &format!("{} unbanned {}", ctx.name(), targets[0]));
    Ok(())
}

pub fn unban(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?;
    match e.find_user(typed) {
        // By UUID here: they may have been banned under another name.
        Ok(u) => {
            let had = store::unban("player", &u.uuid)?;
            match lift(e, ctx, "player", &[&u.name], "pardon") {
                Err(_) if had => {
                    announce(e, ctx, &format!("{} unbanned {}", ctx.name(), u.name));
                    Ok(())
                }
                r => r,
            }
        }
        Err(_) => lift(e, ctx, "player", &[typed], "pardon"),
    }
}

pub fn unbanip(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?;
    let ip = address(e, typed).unwrap_or_else(|_| typed.clone());
    lift(e, ctx, "ip", &[&ip, typed], "pardon-ip")
}

pub fn banlist(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let mut lines = Vec::new();
    for kind in ["player", "ip"] {
        for b in store::bans(kind)? {
            let who = if kind == "ip" { &b.target } else { &b.name };
            lines.push(format!("§e{who}§7 {} by {}: §f{}", left(b.until), b.by, b.reason));
        }
    }
    if lines.is_empty() {
        ctx.say("§6No active bans");
        return Ok(());
    }
    page(ctx, &format!("Bans ({})", lines.len()), &lines, a.first(), "bans")
}

pub fn mute(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let u = e.find_user(a.first().ok_or(Fail::Usage)?)?;
    if u.mute.as_ref().is_some_and(|m| !m.over()) && a.len() == 1 {
        e.edit(&u.uuid, |u| u.mute = None)?;
        if let Some(p) = e.player(&u.uuid) {
            p.send_message("§aYou have been unmuted");
        }
        announce(e, ctx, &format!("{} unmuted {}", ctx.name(), u.name));
        return Ok(());
    }
    may_punish(e, ctx, &u.uuid)?;
    let (until, why) = term(a, 1);
    let m = Sentence { until, reason: why.clone(), by: ctx.name().into(), jail: String::new() };
    let told = muted_text(&m);
    e.edit(&u.uuid, |u| u.mute = Some(m))?;
    store::record(&u.uuid, "mute", ctx.name(), &why, until)?;
    if let Some(p) = e.player(&u.uuid) {
        p.send_message(&format!("§c{told}"));
    }
    announce(e, ctx, &format!("{} muted {} {}{}", ctx.name(), u.name, left(until), if why.is_empty() { String::new() } else { format!(": §f{why}") }));
    Ok(())
}

pub fn jail(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let u = e.find_user(a.first().ok_or(Fail::Usage)?)?;
    if u.jail.is_some() && a.len() == 1 {
        match e.player(&u.uuid) {
            Some(p) => e.release(&p),
            // They would wake up in the cell, so it ends the moment they join.
            None => e.edit(&u.uuid, |u| {
                if let Some(j) = &mut u.jail {
                    j.until = 1;
                }
            })?,
        }
        announce(e, ctx, &format!("{} released {} from jail", ctx.name(), u.name));
        return Ok(());
    }
    if e.jails.is_empty() {
        return Err("No jails configured. Create one with /setjail".into());
    }
    may_punish(e, ctx, &u.uuid)?;
    // The jail's name may be left out: then it is the first one.
    let named = a.get(1).and_then(|n| e.jails.get(&n.to_lowercase()));
    let from = if named.is_some() { 2 } else { 1 };
    let place = named.or_else(|| e.jails.values().next()).unwrap().clone();
    let (until, why) = term(a, from);
    let s = Sentence { until, reason: why.clone(), by: ctx.name().into(), jail: place.name.clone() };
    let online = e.player(&u.uuid);
    let was = online.as_ref().map(|p| Loc::from(p.location));
    let again = u.jail.is_some();
    e.edit(&u.uuid, |u| {
        u.jail = Some(s);
        // Where they go when they are let out.
        if !again {
            u.back = was.or(u.loc);
        }
    })?;
    e.pending.retain(|x| x.uuid != u.uuid);
    e.drop_random(&u.uuid);
    store::record(&u.uuid, "jail", ctx.name(), &why, until)?;
    if let Some(p) = online {
        p.teleport(place.loc.into());
        p.send_message(&format!("§cYou have been jailed {}{}", left(until), if why.is_empty() { String::new() } else { format!(": {why}") }));
    }
    announce(e, ctx, &format!("{} jailed {} in {} {}{}", ctx.name(), u.name, place.name, left(until), if why.is_empty() { String::new() } else { format!(": §f{why}") }));
    Ok(())
}

pub fn jails(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    if e.jails.is_empty() {
        return Err("No jails configured. Create one with /setjail".into());
    }
    let list: Vec<&str> = e.jails.values().map(|j| j.name.as_str()).collect();
    ctx.say(format!("§6Jails: §f{}", list.join("§7, §f")));
    Ok(())
}

pub fn jailedplayers(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let mut n = 0;
    for s in e.online.values() {
        if let Some(j) = &s.user.jail {
            n += 1;
            ctx.say(format!("§e{}§7 in {} {}", s.user.name, j.jail, left(j.until)));
        }
    }
    if n == 0 {
        ctx.say("§6No online players are jailed");
    }
    Ok(())
}

pub fn setjail(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let name = good_name(a.first().ok_or(Fail::Usage)?)?;
    let j = Place { name: name.into(), loc: ctx.me()?.location.into(), by: ctx.name().into(), at: now() };
    store::set_place("jail", &j)?;
    e.jails.insert(name.to_lowercase(), j);
    ctx.say(format!("§aJail §e{name}§a created"));
    Ok(())
}

pub fn deljail(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let name = a.first().ok_or(Fail::Usage)?.to_lowercase();
    e.jails.remove(&name).ok_or("No jail found with that name")?;
    store::delete_place("jail", &name)?;
    ctx.say(format!("§aJail §e{name}§a deleted"));
    Ok(())
}

pub fn history(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let u = e.find_user(a.first().ok_or(Fail::Usage)?)?;
    let lines: Vec<String> = store::history(&u.uuid)?
        .into_iter()
        .map(|(what, by, why, at, until)| {
            let term = if until > 0 { format!(" for {}", duration(until - at)) } else { String::new() };
            format!("§e{what}{term}§7 by {by}, {} ago{}", duration(now() - at), if why.is_empty() { String::new() } else { format!(": §f{why}") })
        })
        .collect();
    if lines.is_empty() {
        ctx.say(format!("§6{} has no punishment history", u.name));
        return Ok(());
    }
    page(ctx, &format!("{}'s punishment history", u.name), &lines, a.get(1), &format!("history {}", u.name))
}

pub fn sudo(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (who, rest) = a.split_first().ok_or(Fail::Usage)?;
    if rest.is_empty() {
        return Err(Fail::Usage);
    }
    let line = rest.join(" ");
    let all = if who == "*" { server::online_players().into_iter().filter(|p| !ctx.is(p)).collect() } else { vec![e.target(ctx, who)?] };
    for p in all {
        may_punish(e, ctx, &p.uuid)?;
        match line.strip_prefix("c:") {
            Some(text) => {
                if let ChatOutcome::Allow = e.chat(&p, text.trim()) {
                    crate::text::broadcast(&format!("<{}> {}", p.name, text.trim()));
                }
            }
            None => server::run_command_as(p.id, line.trim_start_matches('/')),
        }
        ctx.say(format!("§6Forced {} to run: §f{line}", p.name));
    }
    Ok(())
}
