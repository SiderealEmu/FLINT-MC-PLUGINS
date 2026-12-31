//! Teleporting: requests, coordinates, up and down, back.

use super::{on_off, switch};
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::store::{dim_number, now, set_setting};
use crate::teleport::Request;
use crate::world::{self, dim_named, dim_title};
use flint_plugin::prelude::*;

pub fn tpa(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let to = e.target(ctx, a.first().ok_or(Fail::Usage)?)?;
    e.ask(ctx, &to, false)
}

pub fn tpahere(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let to = e.target(ctx, a.first().ok_or(Fail::Usage)?)?;
    e.ask(ctx, &to, true)
}

pub fn tpaall(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let me = ctx.me()?.uuid.clone();
    let mut n = 0;
    for p in server::online_players().into_iter().filter(|p| p.uuid != me && ctx.sees(p)) {
        n += e.ask(ctx, &p, true).is_ok() as usize;
    }
    if n == 0 { Err("No players available to send a request to.".into()) } else { Ok(()) }
}

/// The open requests to a player that `arg` means: the newest, one player's, or all.
fn take_requests(e: &mut Essentials, uuid: &str, arg: Option<&String>) -> Res<Vec<Request>> {
    let Some(s) = e.online.get_mut(uuid) else { return Err("Unable to process request; please try again.".into()) };
    s.requests.retain(|r| r.until > now());
    if s.requests.is_empty() {
        return Err("You have no pending teleport requests.".into());
    }
    match arg.map(String::as_str) {
        None => Ok(s.requests.pop().into_iter().collect()),
        Some("*") => Ok(std::mem::take(&mut s.requests)),
        Some(name) => {
            let n = name.to_lowercase();
            let i = s.requests.iter().rposition(|r| r.name.to_lowercase().starts_with(&n)).ok_or("No pending teleport request from that player.")?;
            Ok(vec![s.requests.remove(i)])
        }
    }
}

pub fn tpaccept(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.clone();
    for r in take_requests(e, &me.uuid, a.first())? {
        let Some(other) = e.player(&r.from) else { continue };
        let name = e.display(&other);
        ctx.say(format!("§aAccepted §e{name}§a's teleport request."));
        let mine = e.display(&me);
        other.send_message(&format!("§e{mine}§a accepted your teleport request."));
        // Whoever moves waits and is told what goes wrong.
        let (who, to, what) = if r.here { (&me, &other, name) } else { (&other, &me, mine) };
        if e.jailed(&who.uuid) || e.jailed(&to.uuid) {
            ctx.say("§cYou can't teleport while in jail.");
            continue;
        }
        if let Err(f) = e.go(who, to.location, &what) {
            Essentials::fail(&Ctx::player(who), f, "");
        }
    }
    Ok(())
}

pub fn tpdeny(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.clone();
    for r in take_requests(e, &me.uuid, a.first())? {
        ctx.say(format!("§6Denied §e{}§6's teleport request.", r.name));
        if let Some(o) = e.player(&r.from) {
            o.send_message(&format!("§e{}§c denied your teleport request.", e.display(&me)));
        }
    }
    Ok(())
}

pub fn tpacancel(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.uuid.clone();
    let only = a.first().map(|n| e.target(ctx, n)).transpose()?.map(|p| p.uuid);
    let mut n = 0;
    for (uuid, s) in e.online.iter_mut().filter(|(u, _)| only.as_ref().is_none_or(|o| o == *u)) {
        let before = s.requests.len();
        s.requests.retain(|r| r.from != me);
        n += (before != s.requests.len()) as usize;
        let _ = uuid;
    }
    if n == 0 {
        return Err("You have no pending teleport requests to cancel.".into());
    }
    ctx.say("§aTeleport request cancelled.");
    Ok(())
}

pub fn tpauto(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let now = e.session(&p.uuid).is_some_and(|s| s.user.tp_auto);
    let on = switch(a.first(), now)?;
    e.edit(&p.uuid, |u| u.tp_auto = on)?;
    ctx.say(format!("§6Auto-accept teleport requests: {}", on_off(on)));
    Ok(())
}

pub fn tptoggle(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    for p in e.targets(ctx, a.get(1), "tptoggle")? {
        let taking = e.session(&p.uuid).is_some_and(|s| !s.user.tp_off);
        let on = switch(a.first(), taking)?;
        e.edit(&p.uuid, |u| u.tp_off = !on)?;
        p.send_message(&format!("§6Teleport requests: {}", on_off(on)));
        if !ctx.is(&p) {
            ctx.say(format!("§6{}'s teleport requests: {}", p.name, on_off(on)));
        }
    }
    Ok(())
}

pub fn tphere(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.clone();
    let p = e.target(ctx, a.first().ok_or(Fail::Usage)?)?;
    e.arrive(&p, me.location, &e.display(&me));
    ctx.say(format!("§aTeleported §e{}§a to you.", e.display(&p)));
    Ok(())
}

pub fn tpo(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let first = e.target(ctx, a.first().ok_or(Fail::Usage)?)?;
    let (who, to) = match a.get(1) {
        Some(n) => (first, e.target(ctx, n)?),
        None => (ctx.me()?.clone(), first),
    };
    e.arrive(&who, to.location, &e.display(&to));
    if ctx.who.as_ref().is_none_or(|me| me.uuid != who.uuid) {
        ctx.say(format!("§aTeleported §e{}§a to §e{}§a.", e.display(&who), e.display(&to)));
    }
    Ok(())
}

pub fn tpall(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let to = match a.first() {
        Some(n) => e.target(ctx, n)?,
        None => ctx.me()?.clone(),
    };
    let name = e.display(&to);
    let others: Vec<Player> = server::online_players().into_iter().filter(|p| p.uuid != to.uuid && !e.jailed(&p.uuid)).collect();
    for p in &others {
        e.arrive(p, to.location, &name);
    }
    ctx.say(format!("§aTeleported {} to §e{name}§a.", crate::text::plural(others.len(), "player")));
    Ok(())
}

pub fn tpoffline(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.clone();
    let name = a.first().ok_or(Fail::Usage)?;
    if let Some(p) = e.find_online(name).filter(|p| ctx.sees(p)) {
        e.arrive(&me, p.location, &e.display(&p));
        return Ok(());
    }
    let u = e.find_user(name)?;
    let to = u.loc.ok_or("No saved location for that player.")?;
    e.arrive(&me, to.into(), &format!("{}'s last location", u.name));
    Ok(())
}

/// A coordinate: a number, or `~` and how far from here.
fn coord(s: &str, here: f64) -> Res<f64> {
    let v = match s.strip_prefix('~') {
        Some("") => Ok(here),
        Some(d) => d.parse::<f64>().map(|d| here + d),
        None => s.parse(),
    };
    v.ok().filter(|v| v.is_finite() && v.abs() < 3e7).ok_or_else(|| format!("Invalid coordinate: \"{s}\".").into())
}

pub fn tppos(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let me = ctx.me()?.clone();
    if a.len() < 3 || a.len() > 6 {
        return Err(Fail::Usage);
    }
    let l = me.location;
    let mut to = Location { x: coord(&a[0], l.x)?, y: coord(&a[1], l.y)?, z: coord(&a[2], l.z)?, ..l };
    let mut rest = &a[3..];
    if let Some(d) = rest.last().and_then(|w| dim_named(w)) {
        to.dimension = d;
        rest = &rest[..rest.len() - 1];
    }
    if let Some(y) = rest.first() {
        to.yaw = coord(y, l.yaw as f64)? as f32;
    }
    if let Some(p) = rest.get(1) {
        to.pitch = coord(p, l.pitch as f64)?.clamp(-90.0, 90.0) as f32;
    }
    e.arrive(&me, to, &format!("{:.0} {:.0} {:.0}", to.x, to.y, to.z));
    Ok(())
}

pub fn tpr(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    if a.is_empty() {
        let p = ctx.me()?.clone();
        let left = e.session(&p.uuid).and_then(|s| s.cooldowns.get("#random").copied()).map_or(0, |t| t - now());
        if left > 0 && !ctx.may("bypass.cooldown") {
            return Err(format!("You must wait {} before using /tpr again.", crate::text::duration(left)).into());
        }
        return e.go_random(&p);
    }
    for p in e.targets(ctx, a.first(), "tpr")? {
        e.go_random(&p)?;
        ctx.say(format!("§aSearching for a random location for §e{}§a...", p.name));
    }
    Ok(())
}

pub fn settpr(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let d = p.location.dimension;
    let (mut min, mut max, mut x, mut z) = e.random_range(d);
    let blocks = || a.get(1).and_then(|n| n.parse::<i32>().ok()).filter(|n| (0..=29_000_000).contains(n)).ok_or(Fail::Usage);
    match a.first().map(String::as_str) {
        Some("center" | "centre") => (x, z) = (p.location.x as i32, p.location.z as i32),
        Some("min") => min = blocks()?,
        Some("max") => max = blocks()?,
        Some("reset") => (min, max, x, z) = (e.cfg.random_teleport.min_range, e.cfg.random_teleport.max_range, 0, 0),
        _ => return Err(Fail::Usage),
    }
    if max <= min {
        return Err("Max range must be greater than min range.".into());
    }
    set_setting(&format!("tpr.{}", dim_number(d)), &format!("{min} {max} {x} {z}"))?;
    ctx.say(format!("§aSet /tpr range in {} to {min}-{max} blocks from ({x}, {z}).", dim_title(d)));
    Ok(())
}

pub fn back(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    if a.is_empty() {
        let p = ctx.me()?.clone();
        let to = e.session(&p.uuid).and_then(|s| s.user.back).ok_or("No previous location to return to.")?;
        return e.go(&p, to.into(), "your previous location");
    }
    for p in e.targets(ctx, a.first(), "back")? {
        let to = e.session(&p.uuid).and_then(|s| s.user.back).ok_or("That player has no previous location to return to.")?;
        e.arrive(&p, to.into(), "your previous location");
        ctx.say(format!("§aTeleported §e{}§a to their previous location.", p.name));
    }
    Ok(())
}

pub fn world(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let l = p.location;
    let to = match a.first() {
        Some(n) => dim_named(n).ok_or(Fail::Usage)?,
        None if l.dimension == Dimension::Overworld => Dimension::Nether,
        None => Dimension::Overworld,
    };
    if to == l.dimension {
        return Err("You are already in that dimension.".into());
    }
    let k = match (l.dimension, to) {
        (Dimension::Nether, Dimension::Overworld) => 8.0,
        (Dimension::Overworld, Dimension::Nether) => 0.125,
        _ => 1.0,
    };
    let at = if to == Dimension::TheEnd {
        // The platform the game makes for arrivals.
        server::run_command("execute in minecraft:the_end run fill 98 48 -2 102 48 2 minecraft:obsidian");
        Location { dimension: to, x: 100.5, y: 49.0, z: 0.5, yaw: 90.0, pitch: 0.0 }
    } else {
        let (lo, hi) = world::height(to);
        let top = if to == Dimension::Nether { 118.0 } else { hi as f64 };
        Location { dimension: to, x: l.x * k, y: l.y.clamp(lo as f64 + 5.0, top), z: l.z * k, ..l }
    };
    let at = if e.careful(&p) && server::is_loaded(at.block()) {
        world::safe_near(at).or_else(|| world::safe_column(at)).ok_or("No safe location found at the destination.")?
    } else {
        at
    };
    e.arrive(&p, at, dim_title(to));
    Ok(())
}

pub fn top(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let b = p.block_pos();
    let y = server::highest_block(b.dimension, b.x, b.z).ok_or("No solid block found in this column.")?;
    e.arrive(&p, Location { y: y as f64 + 1.0, x: b.x as f64 + 0.5, z: b.z as f64 + 0.5, ..p.location }, "the top");
    Ok(())
}

pub fn bottom(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let b = p.block_pos();
    let (lo, _) = world::height(b.dimension);
    let y = (lo + 1..b.y).find(|&y| world::safe_at(b.dimension, b.x, y, b.z)).ok_or("No safe spot found below you.")?;
    e.arrive(&p, Location { y: y as f64, x: b.x as f64 + 0.5, z: b.z as f64 + 0.5, ..p.location }, "the bottom");
    Ok(())
}

pub fn jump(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let hit = world::target(&p.location, p.sneaking, 160.0).ok_or("You aren't looking at a block.")?;
    let at = |y: i32| server::get_block(BlockPos { y, ..hit.pos });
    // On top of the block, or as high as it takes to stand.
    let y = (hit.pos.y + 1..hit.pos.y + 160).find(|&y| world::passable(&at(y)) && world::passable(&at(y + 1))).ok_or("No safe space to stand there.")?;
    e.arrive(&p, Location { x: hit.pos.x as f64 + 0.5, y: y as f64, z: hit.pos.z as f64 + 0.5, ..p.location }, "");
    Ok(())
}
