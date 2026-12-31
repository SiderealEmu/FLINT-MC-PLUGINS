//! Homes, warps and the spawn.

use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::store::{self, Loc, Place, now};
use crate::text::{duration, plural};
use flint_plugin::prelude::*;

/// A name for a home, warp, jail or kit.
pub fn good_name(n: &str) -> Res<&str> {
    let ok = !n.is_empty() && n.chars().count() <= 32 && n.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    if ok { Ok(n) } else { Err("Name must be 1-32 characters (letters, digits, '-' and '_').".into()) }
}

/// `name` or, for those who may, `player:name`: whose home, their name when it is someone
/// else's, and which.
fn whose<'a>(e: &Essentials, ctx: &Ctx, arg: Option<&'a String>, node: &str) -> Res<(String, Option<String>, Option<&'a str>)> {
    if let Some((who, home)) = arg.and_then(|a| a.split_once(':')) {
        ctx.need(node)?;
        let u = e.find_user(who)?;
        return Ok((u.uuid, Some(u.name), Some(home).filter(|h| !h.is_empty())));
    }
    Ok((ctx.me()?.uuid.clone(), None, arg.map(String::as_str)))
}

fn home_limit(e: &Essentials, p: &Player) -> Option<u32> {
    if p.has_permission("essentials.homes.unlimited") {
        return None;
    }
    let l = &e.cfg.homes.limits;
    let own = l.iter().filter(|(n, _)| *n == "default" || p.has_permission(&format!("essentials.homes.{n}"))).map(|(_, v)| *v).max();
    Some(own.unwrap_or(1))
}

pub fn home(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.clone();
    let (uuid, other, name) = whose(e, ctx, a.first(), "home.others")?;
    let homes = store::homes(&uuid)?;
    let whose = other.as_ref().map_or_else(|| "Your".to_string(), |n| format!("{n}'s"));
    if homes.is_empty() {
        return Err(match &other {
            Some(n) => format!("{n} has no homes."),
            None => "You don't have any homes yet. Use /sethome to set one.".to_string(),
        }
        .into());
    }
    let found = match name {
        Some(n) => homes.iter().find(|(h, _)| h.eq_ignore_ascii_case(n)),
        None if homes.len() == 1 => homes.first(),
        None => None,
    };
    let Some((n, loc)) = found else {
        let list: Vec<&str> = homes.iter().map(|(h, _)| h.as_str()).collect();
        let limit = home_limit(e, &me).filter(|_| other.is_none()).map(|l| format!("/{l}")).unwrap_or_default();
        if name.is_some() {
            ctx.say("§cHome not found.");
        }
        ctx.say(format!("§6{whose} homes ({}{limit}): §f{}", homes.len(), list.join("§7, §f")));
        return Ok(());
    };
    let what = if other.is_some() { format!("{whose} {n}") } else { n.clone() };
    e.go(&me, (*loc).into(), &what)
}

pub fn sethome(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let (uuid, other, name) = whose(e, ctx, a.first(), "sethome.others")?;
    let name = good_name(name.unwrap_or("home"))?;
    let homes = store::homes(&uuid)?;
    let new = !homes.iter().any(|(h, _)| h.eq_ignore_ascii_case(name));
    if let Some(limit) = home_limit(e, p).filter(|_| new && other.is_none()) {
        if homes.len() >= limit as usize {
            return Err(format!("You've reached your limit of {}.", plural(limit as usize, "home")).into());
        }
    }
    store::set_home(&uuid, name, p.location.into())?;
    ctx.say(format!("§aHome §e{name}§a {}. Use §e/home {name}§a to teleport.", if new { "set" } else { "updated" }));
    Ok(())
}

pub fn delhome(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (uuid, _, name) = whose(e, ctx, a.first(), "sethome.others")?;
    let name = name.ok_or(Fail::Usage)?;
    if !store::delete_home(&uuid, name)? {
        return Err("Home not found.".into());
    }
    ctx.say(format!("§aDeleted home §e{name}§a."));
    Ok(())
}

pub fn renamehome(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let [from, to] = a else { return Err(Fail::Usage) };
    let (uuid, _, name) = whose(e, ctx, Some(from), "sethome.others")?;
    let (name, to) = (name.ok_or(Fail::Usage)?, good_name(to)?);
    if !name.eq_ignore_ascii_case(to) && store::homes(&uuid)?.iter().any(|(h, _)| h.eq_ignore_ascii_case(to)) {
        return Err("You already have a home with that name.".into());
    }
    if !store::rename_home(&uuid, name, to)? {
        return Err("Home not found.".into());
    }
    ctx.say(format!("§aRenamed home §e{name}§a to §e{to}§a."));
    Ok(())
}

/// The warps someone may use. A warp can be kept to some with `essentials.warps.<name>`:
/// it is open to everyone until an owner takes that away.
pub fn open_warps(e: &Essentials, _ctx: &Ctx) -> Vec<String> {
    e.warps.values().map(|w| w.name.clone()).collect()
}

pub fn warp(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let Some(name) = a.first() else {
        let list = open_warps(e, ctx);
        if list.is_empty() {
            return Err("No warps have been set.".into());
        }
        ctx.say(format!("§6Warps ({}): §f{}", list.len(), list.join("§7, §f")));
        return Ok(());
    };
    let w = e.warps.get(&name.to_lowercase()).ok_or("Warp not found.")?.clone();
    match a.get(1) {
        None => e.go(&ctx.me()?.clone(), w.loc.into(), &w.name),
        Some(_) => {
            for p in e.targets(ctx, a.get(1), "warp")? {
                e.arrive(&p, w.loc.into(), &w.name);
            }
            ctx.say(format!("§aTeleported to warp §e{}§a.", w.name));
            Ok(())
        }
    }
}

pub fn setwarp(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let name = good_name(a.first().ok_or(Fail::Usage)?)?;
    let w = Place { name: name.into(), loc: ctx.me()?.location.into(), by: ctx.name().into(), at: now() };
    store::set_place("warp", &w)?;
    let old = e.warps.insert(name.to_lowercase(), w);
    ctx.say(format!("§aWarp §e{name}§a {}.", if old.is_some() { "updated" } else { "set" }));
    Ok(())
}

pub fn delwarp(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let name = a.first().ok_or(Fail::Usage)?.to_lowercase();
    e.warps.remove(&name).ok_or("Warp not found.")?;
    store::delete_place("warp", &name)?;
    ctx.say(format!("§aDeleted warp §e{name}§a."));
    Ok(())
}

pub fn warpinfo(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let w = e.warps.get(&a.first().ok_or(Fail::Usage)?.to_lowercase()).ok_or("Warp not found.")?;
    ctx.say(format!("§6Warp §e{}§6: §f{} §7(created by {} {} ago)", w.name, w.loc, w.by, duration(now() - w.at)));
    Ok(())
}

/// Where /spawn goes: what /setspawn set, else the world's own spawn.
pub fn spawn_place(e: &Essentials) -> Location {
    e.spawns.get("default").map_or_else(server::spawn_location, |p| p.loc.into())
}

pub fn spawn(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let to = spawn_place(e);
    if a.is_empty() {
        return e.go(&ctx.me()?.clone(), to, "spawn");
    }
    for p in e.targets(ctx, a.first(), "spawn")? {
        e.arrive(&p, to, "spawn");
    }
    ctx.say("§aTeleported to spawn.");
    Ok(())
}

pub fn setspawn(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let l = ctx.me()?.location;
    let which = match a.first().map(String::as_str) {
        None => "default",
        Some("newcomers") => "newcomers",
        Some(_) => return Err(Fail::Usage),
    };
    let p = Place { name: which.into(), loc: Loc::from(l), by: ctx.name().into(), at: now() };
    store::set_place("spawn", &p)?;
    e.spawns.insert(which.into(), p);
    if which == "default" && l.dimension == Dimension::Overworld {
        let b = l.block();
        server::run_command(&format!("setworldspawn {} {} {}", b.x, b.y, b.z));
    }
    ctx.say(if which == "default" { "§aSpawn location set." } else { "§aNew player spawn location set." });
    Ok(())
}
