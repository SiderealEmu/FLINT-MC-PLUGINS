//! Private messages, mail, announcements, nicknames, being away.

use super::{on_off, page, switch};
use crate::chat::codes;
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::store::{self, now};
use crate::text::{color, color_with, duration, parse_duration, plain};
use crate::world::{dim_named, dim_title};
use flint_plugin::prelude::*;
use flint_plugin::info;

/// Words typed as a message, with the colours the sender may use.
fn words(ctx: &Ctx, a: &[String]) -> Res<String> {
    let text = a.join(" ").replace('§', "");
    let text = match &ctx.who {
        Some(p) => color_with(&text, codes(p, "msg")),
        None => color(&text),
    };
    if plain(&text).trim().is_empty() { Err(Fail::Usage) } else { Ok(text) }
}

fn send(e: &mut Essentials, ctx: &Ctx, to: &Player, text: &str) -> Res {
    let (from, name) = (e.display_of(ctx), e.display(to));
    let Some(s) = e.online.get_mut(&to.uuid) else { return Err("That player is not online.".into()) };
    if s.user.msg_off && !ctx.may("msgtoggle.exempt") {
        return Err(format!("{name}§c has private messages disabled.").into());
    }
    let ignored = s.user.ignores.contains(ctx.uuid());
    let away = s.afk.clone();
    ctx.say(format!("§7[me -> {name}§7] §f{text}"));
    // The sender is not told that they are ignored.
    if !ignored {
        if !s.user.reply_last_sender || s.reply_to.is_none() {
            s.reply_to = Some(ctx.uuid().to_string());
        }
        to.send_message(&format!("§7[{from}§7 -> me] §f{text}"));
        if let Some(why) = away {
            ctx.say(format!("§7{name}§7 is AFK{}", if why.is_empty() { String::new() } else { format!(": {why}") }));
        }
    }
    if let Some(p) = &ctx.who {
        if let Some(s) = e.online.get_mut(&p.uuid) {
            s.reply_to = Some(to.uuid.clone());
        }
    }
    e.spy_message(ctx.uuid(), &to.uuid, &format!("§8[{} -> {}] {}", ctx.name(), to.name, plain(text)));
    Ok(())
}

pub fn msg(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (who, rest) = a.split_first().ok_or(Fail::Usage)?;
    let text = words(ctx, rest)?;
    let to = e.target(ctx, who)?;
    send(e, ctx, &to, &text)
}

pub fn reply(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let text = words(ctx, a)?;
    let to = e.session(&ctx.me()?.uuid).and_then(|s| s.reply_to.clone()).ok_or("You have nobody to reply to.")?;
    if to == "console" {
        info!("[{} -> Console] {}", ctx.name(), plain(&text));
        ctx.say(format!("§7[me -> Console] §f{text}"));
        return Ok(());
    }
    let to = e.player(&to).ok_or("That player is no longer online.")?;
    send(e, ctx, &to, &text)
}

pub fn rtoggle(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let now = e.session(&p.uuid).is_some_and(|s| !s.user.reply_last_sender);
    let on = switch(a.first(), now)?;
    e.edit(&p.uuid, |u| u.reply_last_sender = !on)?;
    ctx.say(if on { "§6/r now replies to the last player who messaged you." } else { "§6/r now stays locked to your last conversation." });
    Ok(())
}

pub fn msgtoggle(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    for p in e.targets(ctx, a.get(1), "msgtoggle")? {
        let taking = e.session(&p.uuid).is_some_and(|s| !s.user.msg_off);
        let on = switch(a.first(), taking)?;
        e.edit(&p.uuid, |u| u.msg_off = !on)?;
        p.send_message(&format!("§6Private messages: {}", on_off(on)));
        if !ctx.is(&p) {
            ctx.say(format!("§6{}'s private messages: {}", p.name, on_off(on)));
        }
    }
    Ok(())
}

pub fn me(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let text = words(ctx, a)?;
    let line = format!("§5* {}§5 {text}", e.display_of(ctx));
    info!("{}", plain(&line));
    for p in server::online_players() {
        if !e.ignores(&p.uuid, ctx.uuid()) {
            p.send_message(&line);
        }
    }
    Ok(())
}

pub fn ignore(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.uuid.clone();
    let Some(name) = a.first() else {
        let list = e.user(&me)?.map(|u| u.ignores).unwrap_or_default();
        let names: Vec<String> = list.iter().filter_map(|u| e.user(u).ok()?.map(|u| u.name)).collect();
        ctx.say(if names.is_empty() { "§6You aren't ignoring any players.".to_string() } else { format!("§6Ignored players: §f{}", names.join(", ")) });
        return Ok(());
    };
    let u = e.find_user(name)?;
    if u.uuid == me {
        return Err("You can't ignore yourself.".into());
    }
    let ignoring = e.edit(&me, |m| {
        if m.ignores.remove(&u.uuid) {
            false
        } else {
            m.ignores.insert(u.uuid.clone());
            true
        }
    })?;
    ctx.say(if ignoring { format!("§6Now ignoring §e{}§6.", u.name) } else { format!("§6No longer ignoring §e{}§6.", u.name) });
    Ok(())
}

pub fn mail(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    match a.first().map(String::as_str) {
        None | Some("read") => {
            let me = ctx.me()?;
            let mails = store::mail(&me.uuid)?;
            if mails.is_empty() {
                ctx.say("§6You have no mail.");
                return Ok(());
            }
            let lines: Vec<String> = mails
                .iter()
                .map(|m| format!("{}{}§7 ({} ago): §f{}", if m.seen { "§7" } else { "§a* §e" }, m.from, duration(now() - m.at), m.text))
                .collect();
            page(ctx, "Mail", &lines, a.get(1), "mail read")?;
            store::read_mail(&me.uuid)?;
            ctx.say("§7Use §e/mail clear§7 to delete your mail.");
        }
        Some("clear") => {
            let n = store::clear_mail(&ctx.me()?.uuid)?;
            ctx.say(format!("§aCleared {} from your mailbox.", crate::text::plural(n as usize, "message")));
        }
        Some(how @ ("send" | "sendtemp")) => {
            ctx.need("mail.send")?;
            let u = e.find_user(a.get(1).ok_or(Fail::Usage)?)?;
            let (until, from) = if how == "sendtemp" { (now() + a.get(2).and_then(|t| parse_duration(t)).ok_or(Fail::Usage)?, 3) } else { (0, 2) };
            let text = words(ctx, a.get(from..).unwrap_or_default())?;
            if !u.ignores.contains(ctx.uuid()) {
                store::send_mail(&u.uuid, ctx.name(), &text, until)?;
                if let Some(p) = e.player(&u.uuid) {
                    p.send_message(&format!("§6New mail from §e{}§6. Use §e/mail read§6 to view.", ctx.name()));
                }
            }
            ctx.say(format!("§aMail sent to §e{}§a.", u.name));
        }
        Some("sendall") => {
            ctx.need("mail.sendall")?;
            let n = store::send_mail_all(ctx.name(), &words(ctx, &a[1..])?)?;
            for p in server::online_players() {
                p.send_message("§6You have new mail. Use §e/mail read§6 to view.");
            }
            ctx.say(format!("§aMail sent to {}.", crate::text::plural(n as usize, "player")));
        }
        Some(_) => return Err(Fail::Usage),
    }
    Ok(())
}

pub fn helpop(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let text = words(ctx, a)?;
    e.notify("helpop.receive", &format!("§4[HelpOp] §c{}§f: {text}", e.display_of(ctx)));
    ctx.say("§aYour message has been sent to online staff.");
    Ok(())
}

pub fn broadcast(_e: &mut Essentials, _ctx: &Ctx, a: &[String]) -> Res {
    if a.is_empty() {
        return Err(Fail::Usage);
    }
    crate::text::broadcast(&format!("§6[§4Broadcast§6] §a{}", color(&a.join(" "))));
    Ok(())
}

pub fn broadcastworld(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let named = a.first().and_then(|w| dim_named(w));
    let (d, rest) = match named {
        Some(d) => (d, &a[1..]),
        None => (ctx.me()?.location.dimension, a),
    };
    if rest.is_empty() {
        return Err(Fail::Usage);
    }
    let line = format!("§6[§4{}§6] §a{}", dim_title(d), color(&rest.join(" ")));
    info!("{}", plain(&line));
    for p in server::online_players().into_iter().filter(|p| p.location.dimension == d) {
        p.send_message(&line);
    }
    Ok(())
}

pub fn socialspy(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let now = e.session(&p.uuid).is_some_and(|s| s.user.socialspy);
    let on = switch(a.first(), now)?;
    e.edit(&p.uuid, |u| u.socialspy = on)?;
    ctx.say(format!("§6SocialSpy: {}", on_off(on)));
    Ok(())
}

pub fn nick(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (p, nick) = match a {
        [n] => (ctx.me()?.clone(), n),
        [who, n] => {
            let p = e.target(ctx, who)?;
            if !ctx.is(&p) {
                ctx.need("nick.others")?;
            }
            (p, n)
        }
        _ => return Err(Fail::Usage),
    };
    if nick == "off" {
        e.edit(&p.uuid, |u| u.nick = None)?;
        p.send_message("§6Your nickname has been reset.");
        if !ctx.is(&p) {
            ctx.say(format!("§6Reset {}'s nickname.", p.name));
        }
        return Ok(());
    }
    let new = match &ctx.who {
        Some(by) => color_with(nick, codes(by, "nick")),
        None => color(nick),
    };
    let bare = plain(&new);
    if bare.is_empty() || bare.chars().count() > e.cfg.general.nick_max_length || !bare.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(format!("Nicknames must be 1-{} characters (letters, digits, and '_').", e.cfg.general.nick_max_length).into());
    }
    // Nobody may pass for someone else.
    if store::user_named(&bare)?.is_some_and(|u| u.uuid != p.uuid) {
        return Err("That nickname is already in use.".into());
    }
    e.edit(&p.uuid, |u| u.nick = Some(new))?;
    let shown = e.display(&p);
    p.send_message(&format!("§6Your nickname is now §f{shown}§6."));
    if !ctx.is(&p) {
        ctx.say(format!("§6Set {}'s nickname to §f{shown}§6.", p.name));
    }
    Ok(())
}

pub fn realname(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?;
    let u = e.find_user(typed)?;
    ctx.say(format!("§f{}§6's real name is §e{}§6.", e.shown(&u), u.name));
    Ok(())
}

pub fn afk(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let why = if e.muted(&p.uuid).is_some() { String::new() } else { plain(&a.join(" ")) };
    let Some(s) = e.session(&p.uuid) else { return Ok(()) };
    if s.afk.is_some() && a.is_empty() {
        e.active(&p.uuid);
        return Ok(());
    }
    s.afk = Some(why.clone());
    let line = format!("§7* {} §7is now AFK{}", e.display(&p), if why.is_empty() { ".".to_string() } else { format!(": {why}") });
    e.afk_said(&p.uuid, &line);
    Ok(())
}
