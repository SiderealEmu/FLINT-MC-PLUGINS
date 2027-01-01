//! About the server and this plugin.

use super::page;
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::text::duration;
use crate::world::dim_title;
use flint_plugin::prelude::*;

pub fn motd(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    e.show_lines(ctx, &e.cfg.messages.motd);
    Ok(())
}

pub fn rules(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    e.show_lines(ctx, &e.cfg.messages.rules);
    Ok(())
}

pub fn info(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    e.show_lines(ctx, &e.cfg.messages.info);
    Ok(())
}

pub fn gc(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let i = server::get_server_info();
    let tps = e.tps.rate().map_or("§7not measured yet".to_string(), |tps| {
        let col = if tps > 18.0 { "§a" } else if tps > 12.0 { "§e" } else { "§c" };
        format!("{col}{tps:.1}")
    });
    ctx.say(format!("§6Flint {}, Java {}, Bedrock {}", i.version, i.java_version, i.bedrock_version));
    ctx.say(format!("§6Uptime: §f{} §7| §6TPS: {tps}", duration(server::current_tick() as i64 / 20)));
    for d in server::dimensions().into_iter().map(|d| d.dimension) {
        let all = server::entities(d);
        if !all.is_empty() {
            let players = all.iter().filter(|x| x.is_player()).count();
            ctx.say(format!("§6{}: §f{}§6 entities (§f{players}§6 players)", dim_title(d), all.len()));
        }
    }
    Ok(())
}

pub fn pong(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    ctx.say(if a.is_empty() { "§6Pong!".to_string() } else { a.join(" ") });
    Ok(())
}

pub fn essentials(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    match a.first().map(String::as_str) {
        None | Some("help") => {
            let lines: Vec<String> = e.table().iter().filter(|c| ctx.may(c.name)).map(|c| format!("§e/{} {}§7: {}", c.name, c.usage, c.about)).collect();
            page(ctx, "Commands", &lines, a.get(1), "essentials help")
        }
        Some("version") => {
            ctx.say(format!("§6Essentials for Flint {}", env!("CARGO_PKG_VERSION")));
            Ok(())
        }
        Some("reload") => {
            if !ctx.may("reload") {
                return Err("You don't have permission to do that.".into());
            }
            e.reload()?;
            ctx.say("§aConfiguration reloaded. (New custom commands or newly enabled protections require /plugins reload.)");
            Ok(())
        }
        Some(_) => Err(Fail::Usage),
    }
}
