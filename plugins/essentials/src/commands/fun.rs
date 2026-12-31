//! Things with no use at all.

use crate::plugin::{Ctx, Essentials, Later, Res};
use crate::world::{aim, target};
use flint_plugin::prelude::*;

pub const BALLS: &[&str] = &["small", "large", "arrow", "skull", "egg", "snowball", "dragon", "wind", "expbottle"];

/// Throw an entity the way a player looks. Returns its id.
fn throw(p: &Player, kind: &str, speed: f64, data: &str) -> Result<i32, String> {
    let d = aim(&p.location);
    let at = p.location.offset(d[0] * 1.5, 1.62 + d[1] * 1.5, d[2] * 1.5);
    let id = server::spawn_entity(&format!("minecraft:{kind}"), at, Some(data))?;
    server::set_velocity(id, Vec3::new(d[0] * speed, d[1] * speed, d[2] * speed));
    Ok(id)
}

pub fn fireball(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let kind = match a.first().map_or("large", String::as_str) {
        "small" => "small_fireball",
        "large" => "fireball",
        "arrow" => "arrow",
        "skull" => "wither_skull",
        "egg" => "egg",
        "snowball" => "snowball",
        "dragon" => "dragon_fireball",
        "wind" => "wind_charge",
        "expbottle" => "experience_bottle",
        _ => return Err(crate::plugin::Fail::Usage),
    };
    throw(ctx.me()?, kind, 1.5, "{}")?;
    Ok(())
}

fn bomb(e: &mut Essentials, ctx: &Ctx, kind: &str) -> Res {
    let id = throw(ctx.me()?, kind, 2.0, "{NoAI:0b,Invulnerable:1b,DeathLootTable:\"minecraft:empty\"}")?;
    e.later.push((server::current_tick() + 20, Later::Explode(id, 0.5)));
    Ok(())
}

pub fn kittycannon(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    bomb(e, ctx, "cat")
}

pub fn beezooka(e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    bomb(e, ctx, "bee")
}

pub fn antioch(_e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let p = ctx.me()?;
    let hit = target(&p.location, p.sneaking, 100.0).ok_or("You aren't looking at a block.")?;
    crate::text::broadcast("§6One, two, five!");
    server::spawn_entity("minecraft:tnt", Location { y: hit.pos.y as f64 + 1.0, ..hit.pos.center() }, Some("{fuse:80s}"))?;
    Ok(())
}

pub fn nuke(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let targets = match a.first() {
        Some(n) if n != "*" => vec![e.target(ctx, n)?],
        Some(_) => server::online_players(),
        None => vec![ctx.me()?.clone()],
    };
    for p in targets {
        p.send_message("§cLook up!");
        let top = crate::world::height(p.location.dimension).1 as f64;
        for x in -2..=2 {
            for z in -2..=2 {
                let at = p.location.offset(x as f64 * 5.0, 0.0, z as f64 * 5.0);
                server::spawn_entity("minecraft:tnt", Location { y: (p.location.y + 64.0).min(top), ..at }, Some("{fuse:100s}"))?;
            }
        }
    }
    Ok(())
}
