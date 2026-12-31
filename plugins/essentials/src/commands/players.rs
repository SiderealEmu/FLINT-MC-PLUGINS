//! Players themselves: health, game mode, effects, and who they are.

use super::switch;
use crate::items;
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::store::{self, now};
use crate::text::duration;
use crate::world;
use flint_plugin::prelude::*;

/// Tell the player and, if it was someone else, who did it.
fn told(e: &Essentials, ctx: &Ctx, p: &Player, them: &str, other: &str) {
    p.send_message(&format!("§6{them}"));
    if !ctx.is(p) {
        ctx.say(format!("§6{} {other}", e.display(p)));
    }
}

pub fn heal(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    for p in e.targets(ctx, a.first(), "heal")? {
        if p.health <= 0.0 {
            return Err("That player is dead".into());
        }
        server::set_health(p.id, p.max_health);
        server::set_food(p.id, 20);
        for x in server::effects(p.id) {
            if BAD.contains(&items::short(&x.id)) {
                server::remove_effect(p.id, &x.id);
            }
        }
        told(e, ctx, &p, "You have been healed", "has been healed");
    }
    Ok(())
}

const BAD: [&str; 19] = [
    "slowness", "mining_fatigue", "nausea", "blindness", "hunger", "weakness", "poison", "wither", "levitation", "unluck", "darkness", "bad_omen", "trial_omen",
    "raid_omen", "wind_charged", "weaving", "oozing", "infested", "freezing",
];

pub fn feed(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    for p in e.targets(ctx, a.first(), "feed")? {
        server::set_food(p.id, 20);
        told(e, ctx, &p, "Hunger restored", "has been fed");
    }
    Ok(())
}

pub fn god(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    // `/god on` is about oneself.
    let alone = matches!(a.first().map(String::as_str), Some("on" | "off"));
    let (who, how) = if alone { (None, a.first()) } else { (a.first(), a.get(1)) };
    for p in e.targets(ctx, who, "god")? {
        let now = e.session(&p.uuid).is_some_and(|s| s.user.god);
        let on = switch(how, now)?;
        e.edit(&p.uuid, |u| u.god = on)?;
        if on {
            server::set_food(p.id, 20);
        }
        let s = super::on_off(on);
        told(e, ctx, &p, &format!("God mode: {s}"), &format!("god mode: {s}"));
    }
    Ok(())
}

pub fn fly(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let alone = matches!(a.first().map(String::as_str), Some("on" | "off"));
    let (who, how) = if alone { (None, a.first()) } else { (a.first(), a.get(1)) };
    for p in e.targets(ctx, who, "fly")? {
        let f = p.flight();
        let on = switch(how, f.allowed)?;
        e.edit(&p.uuid, |u| u.fly = on)?;
        p.set_flight(Flight { allowed: on, ..f });
        let s = super::on_off(on);
        told(e, ctx, &p, &format!("Flight: {s}"), &format!("flight: {s}"));
    }
    Ok(())
}

pub fn speed(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let kind = match a.first().ok_or(Fail::Usage)?.to_lowercase().as_str() {
        "fly" | "flying" | "f" => Some(true),
        "walk" | "walking" | "run" | "w" => Some(false),
        _ => None,
    };
    let rest = &a[kind.is_some() as usize..];
    let n = rest.first().and_then(|n| n.parse::<f32>().ok()).filter(|n| (0.0..=10.0).contains(n)).ok_or(Fail::Usage)?;
    for p in e.targets(ctx, rest.get(1), "speed")? {
        // Without a kind it is about what they do now.
        let f = p.flight();
        let what = if kind.unwrap_or(f.flying) {
            e.edit(&p.uuid, |u| u.fly_speed = (n != 1.0).then_some(n))?;
            p.set_flight(Flight { speed: n, ..f });
            "Fly"
        } else {
            server::run_command(&format!("attribute {} minecraft:movement_speed base set {}", p.name, n as f64 / 10.0));
            "Walk"
        };
        told(e, ctx, &p, &format!("{what} speed set to §e{n}"), &format!("{} speed set to §e{n}", what.to_lowercase()));
    }
    Ok(())
}

pub fn vanish(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let alone = matches!(a.first().map(String::as_str), Some("on" | "off"));
    let (who, how) = if alone { (None, a.first()) } else { (a.first(), a.get(1)) };
    for p in e.targets(ctx, who, "vanish")? {
        let was = e.hidden(&p.uuid);
        let on = switch(how, was)?;
        if on != was {
            // For /seen they left, or come, just now.
            e.edit(&p.uuid, |u| {
                u.vanished = on.then(now);
                *(if on { &mut u.last_quit } else { &mut u.last_join }) = now();
            })?;
            if on { p.hide(Some("essentials.vanish.see")) } else { p.show() }
        }
        if on {
            told(e, ctx, &p, "Vanish enabled (visible to staff only)", "is now vanished");
        } else {
            told(e, ctx, &p, "Vanish disabled (visible to everyone)", "is now visible");
        }
    }
    Ok(())
}

pub fn ping(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = match a.first() {
        Some(n) => e.target(ctx, n)?,
        None => ctx.me()?.clone(),
    };
    let whose = if ctx.is(&p) { "Your ping".into() } else { format!("{}§6's ping", e.display(&p)) };
    ctx.say(match p.ping() {
        Some(ms) => format!("§6{whose}: §e{ms} ms"),
        None => format!("§6{whose} is not available yet"),
    });
    Ok(())
}

pub fn burn(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = e.target(ctx, a.first().ok_or(Fail::Usage)?)?;
    let secs = a.get(1).and_then(|s| crate::text::parse_duration(s)).filter(|s| (1..=3600).contains(s)).ok_or(Fail::Usage)?;
    server::set_on_fire(p.id, secs as u32 * 20);
    ctx.say(format!("§6Set {} on fire for {}", e.display(&p), duration(secs)));
    Ok(())
}

pub fn ext(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    for p in e.targets(ctx, a.first(), "ext")? {
        server::set_on_fire(p.id, 0);
        told(e, ctx, &p, "You have been extinguished", "has been extinguished");
    }
    Ok(())
}

pub fn ice(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    for p in e.targets(ctx, a.first(), "ice")? {
        // It hurts from 140 on, and thaws by two a tick: ten seconds.
        server::set_frozen_ticks(p.id, 540);
        told(e, ctx, &p, "You have been frozen", "has been frozen");
    }
    Ok(())
}

fn mode_name(m: GameMode) -> &'static str {
    match m {
        GameMode::Survival => "survival",
        GameMode::Creative => "creative",
        GameMode::Adventure => "adventure",
        GameMode::Spectator => "spectator",
    }
}

fn mode(e: &mut Essentials, ctx: &Ctx, m: GameMode, who: Option<&String>) -> Res {
    let name = mode_name(m);
    for p in e.targets(ctx, who, "gamemode")? {
        p.set_game_mode(m);
        told(e, ctx, &p, &format!("Game mode set to {name}"), &format!("game mode set to {name}"));
    }
    Ok(())
}

pub fn gm(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let m = match a.first().ok_or(Fail::Usage)?.to_lowercase().as_str() {
        "0" | "s" | "survival" => GameMode::Survival,
        "1" | "c" | "creative" => GameMode::Creative,
        "2" | "a" | "adventure" => GameMode::Adventure,
        "3" | "sp" | "spectator" => GameMode::Spectator,
        _ => return Err(Fail::Usage),
    };
    mode(e, ctx, m, a.get(1))
}

pub fn gms(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    mode(e, ctx, GameMode::Survival, a.first())
}

pub fn gmc(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    mode(e, ctx, GameMode::Creative, a.first())
}

pub fn gma(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    mode(e, ctx, GameMode::Adventure, a.first())
}

pub fn gmsp(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    mode(e, ctx, GameMode::Spectator, a.first())
}

pub fn exp(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let what = a.first().map_or("show", String::as_str);
    let who = if what == "show" || what == "reset" || a.len() > 2 { a.get(1) } else { None };
    let amount = if a.len() > 2 { a.get(2) } else { a.get(1) };
    let number = || -> Res<(i32, bool)> {
        let s = amount.ok_or(Fail::Usage)?;
        let levels = s.ends_with(['l', 'L']);
        let n = s.trim_end_matches(['l', 'L']).parse::<i32>().map_err(|_| Fail::Usage)?;
        if n.abs() > 1_000_000_000 { Err(Fail::Usage) } else { Ok((n, levels)) }
    };
    for p in e.targets(ctx, who, "exp")? {
        match what {
            "show" => {}
            "give" => match number()? {
                (n, true) => server::set_experience(p.id, p.level.saturating_add(n).max(0), 0.0),
                (n, false) => server::give_experience(p.id, n),
            },
            "set" => {
                let (n, levels) = number()?;
                server::set_experience(p.id, if levels { n.max(0) } else { 0 }, 0.0);
                if !levels {
                    server::give_experience(p.id, n.max(0));
                }
            }
            "reset" => server::set_experience(p.id, 0, 0.0),
            _ => return Err(Fail::Usage),
        }
        let level = server::get_player(p.id).map_or(0, |p| p.level);
        ctx.say(format!("§6{} is at level §e{level}", e.display(&p)));
    }
    Ok(())
}

pub fn potion(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let what = a.first().ok_or(Fail::Usage)?.to_lowercase();
    if what == "clear" {
        for p in e.targets(ctx, a.get(1), "potion")? {
            server::clear_effects(p.id);
            told(e, ctx, &p, "Cleared all potion effects", "had all potion effects cleared");
        }
        return Ok(());
    }
    let id = items::effect(&what).ok_or_else(|| format!("Unknown effect: {what}"))?;
    let secs = a.get(1).map_or(Some(60), |s| crate::text::parse_duration(s)).filter(|s| (1..=1_000_000).contains(s)).ok_or(Fail::Usage)?;
    let level = a.get(2).map_or(Some(1), |s| s.parse::<u8>().ok()).filter(|l| *l > 0).ok_or(Fail::Usage)?;
    for p in e.targets(ctx, a.get(3), "potion")? {
        p.add_effect(&format!("minecraft:{id}"), secs as u32, level - 1);
        let name = items::title(id);
        told(e, ctx, &p, &format!("Applied {name} {level} for {}", duration(secs)), &format!("received {name} {level} for {}", duration(secs)));
    }
    Ok(())
}

pub fn suicide(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let p = ctx.me()?;
    if e.jailed(&p.uuid) {
        return Err("You can't use /suicide while in jail".into());
    }
    server::set_health(p.id, 0.0);
    Ok(())
}

pub fn whois(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let u = e.find_user(a.first().ok_or(Fail::Usage)?)?;
    let yes = |b: bool| if b { "yes" } else { "no" };
    ctx.say(format!("§6{} §7({})", u.name, u.uuid));
    if let Some(n) = &u.nick {
        ctx.say(format!("§7Nickname: §f{n}"));
    }
    if let Some(p) = e.player(&u.uuid).filter(|p| ctx.sees(p)) {
        ctx.say(format!("§7Health: §f{:.0}/{:.0}§7, hunger: §f{}§7, level: §f{}", p.health, p.max_health, p.food, p.level));
        let l = store::Loc::from(p.location);
        ctx.say(format!("§7Location: §f{l}§7, mode: §f{}§7, edition: §f{}", mode_name(p.game_mode), if p.edition == Edition::Bedrock { "Bedrock" } else { "Java" }));
        ctx.say(format!("§7Op level: §f{}§7, god mode: §f{}§7, AFK: §f{}", p.op_level, yes(u.god), yes(e.online.get(&u.uuid).is_some_and(|s| s.afk.is_some()))));
        let f = p.flight();
        let ping = p.ping().map_or("unavailable".into(), |ms| format!("{ms} ms"));
        ctx.say(format!("§7Flight: §f{}§7, fly speed: §f{}§7, vanished: §f{}§7, ping: §f{ping}", yes(f.allowed), f.speed, yes(u.vanished.is_some())));
    } else {
        ctx.say(format!("§7Offline for §f{}", duration(now() - u.last_quit)));
    }
    ctx.say(format!("§7Balance: §f{}§7, homes: §f{}§7, playtime: §f{}", e.money(store::balance(&u.uuid)?), store::homes(&u.uuid)?.len(), duration(played(e, &u))));
    ctx.say(format!("§7Muted: §f{}§7, jailed: §f{}§7, banned: §f{}", yes(u.mute.as_ref().is_some_and(|m| !m.over())), yes(u.jail.is_some()), yes(store::ban("player", &u.uuid)?.is_some())));
    if ctx.may("seen.ip") {
        ctx.say(format!("§7IP: §f{}", u.ip.as_deref().unwrap_or("unknown")));
    }
    Ok(())
}

pub fn seen(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?;
    let accounts = |ip: &str| -> Res<Vec<String>> { Ok(store::users_at(ip)?.into_iter().map(|u| u.name).collect()) };
    if let Ok(ip) = typed.parse::<std::net::IpAddr>() {
        ctx.need("seen.ip")?;
        let names = accounts(&ip.to_string())?;
        ctx.say(if names.is_empty() { format!("§6No players recorded from {ip}") } else { format!("§6Players from {ip}: §f{}", names.join(", ")) });
        return Ok(());
    }
    let u = e.find_user(typed)?;
    match e.player(&u.uuid).filter(|p| ctx.sees(p)) {
        Some(_) => ctx.say(format!("§6{} has been §aonline§6 for {}", e.shown(&u), duration(now() - u.last_join))),
        None => ctx.say(format!("§6{} was last seen {} ago", e.shown(&u), duration(now() - u.last_quit.max(u.last_join)))),
    }
    if let Some(b) = store::ban("player", &u.uuid)? {
        ctx.say(format!("§cBanned: §f{}", b.reason));
    }
    if ctx.may("seen.ip") {
        if let Some(l) = u.loc {
            ctx.say(format!("§7Last location: §f{l}"));
        }
        if let Some(ip) = &u.ip {
            let others: Vec<String> = accounts(ip)?.into_iter().filter(|n| *n != u.name).collect();
            ctx.say(format!("§7IP: §f{ip}{}", if others.is_empty() { String::new() } else { format!("§7 (also used by §f{}§7)", others.join(", ")) }));
        }
    }
    Ok(())
}

fn played(e: &Essentials, u: &store::User) -> i64 {
    u.playtime + e.online.get(&u.uuid).map_or(0, |s| now() - s.joined)
}

pub fn playtime(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let u = match a.first() {
        Some(n) => e.find_user(n)?,
        None => e.find_user(&ctx.me()?.name)?,
    };
    ctx.say(format!("§6{}'s playtime: §e{}", e.shown(&u), duration(played(e, &u))));
    Ok(())
}

pub fn list(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let mut players = server::online_players();
    players.retain(|p| ctx.sees(p));
    players.sort_by_key(|p| p.name.to_lowercase());
    ctx.say(format!("§6Online players ({}/{}):", players.len(), server::get_server_info().max_players));
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for r in e.cfg.chat.ranks.iter().map(|r| r.name.as_str()).chain([""]) {
        groups.push((r.into(), Vec::new()));
    }
    for p in &players {
        let rank = e.rank(p).unwrap_or(groups.len() - 1);
        let away = if e.online.get(&p.uuid).is_some_and(|s| s.afk.is_some()) { "§7[AFK] " } else { "" };
        let hidden = if e.hidden(&p.uuid) { "§8[vanished] " } else { "" };
        groups[rank].1.push(format!("{hidden}{away}§f{}§r", e.display(p)));
    }
    for (name, members) in groups.into_iter().filter(|g| !g.1.is_empty()) {
        let title = if name.is_empty() { "Players".into() } else { name };
        ctx.say(format!("§e{title}§7: {}", members.join("§7, ")));
    }
    Ok(())
}

pub fn near(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let r = a.first().map_or(Ok(e.cfg.general.near_radius), |n| n.parse::<f64>().map_err(|_| Fail::Usage))?.min(e.cfg.general.near_radius);
    let mut found: Vec<(f64, String)> = server::online_players()
        .iter()
        .filter(|o| o.uuid != p.uuid && o.location.dimension == p.location.dimension && o.game_mode != GameMode::Spectator && ctx.sees(o))
        .map(|o| (o.location.distance(&p.location), e.display(o)))
        .filter(|(d, _)| *d <= r)
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    if found.is_empty() {
        ctx.say("§6No players nearby");
    } else {
        let list: Vec<String> = found.iter().map(|(d, n)| format!("§f{n}§7 ({d:.0}m)")).collect();
        ctx.say(format!("§6Nearby players: {}", list.join("§7, ")));
    }
    Ok(())
}

pub fn getpos(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = match a.first() {
        Some(n) => {
            ctx.need("tpoffline")?;
            e.target(ctx, n)?
        }
        None => ctx.me()?.clone(),
    };
    let l = p.location;
    ctx.say(format!("§6{} is at §f{:.1} {:.1} {:.1}§6 in {}, facing {} (yaw {:.0}, pitch {:.0})", p.name, l.x, l.y, l.z, world::dim_title(l.dimension), world::compass(l.yaw), l.yaw, l.pitch));
    Ok(())
}

pub fn compass(_e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    ctx.say(format!("§6Facing: §e{}", world::compass(ctx.me()?.location.yaw)));
    Ok(())
}

pub fn depth(_e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let d = ctx.me()?.location.y.floor() as i32 - 63;
    ctx.say(match d {
        0 => "§6You are at sea level".into(),
        d => format!("§6You are §e{}§6 blocks {} sea level", d.abs(), if d > 0 { "above" } else { "below" }),
    });
    Ok(())
}
