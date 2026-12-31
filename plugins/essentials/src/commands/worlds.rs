//! Time, weather, trees, mobs, signs: the world around.

use crate::items;
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::snbt::{Value, quote};
use crate::text::{color, duration, parse_duration, plural};
use crate::world::{dim_id, name, target};
use flint_plugin::prelude::*;

fn set_time(ctx: &Ctx, t: u32, what: &str) -> Res {
    server::set_time_of_day(t);
    ctx.say(format!("§6Time set to {what}"));
    Ok(())
}

pub fn day(_e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    set_time(ctx, 1000, "day")
}

pub fn noon(_e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    set_time(ctx, 6000, "noon")
}

pub fn night(_e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    set_time(ctx, 13000, "night")
}

/// A time of day as people write it, in ticks: `night`, `18:30`, `6pm`, `14000`.
fn clock(s: &str) -> Option<u32> {
    let s = s.to_lowercase();
    let named = match s.as_str() {
        "sunrise" | "dawn" => 23000,
        "day" | "morning" => 1000,
        "noon" | "midday" => 6000,
        "afternoon" => 9000,
        "sunset" | "dusk" => 12000,
        "night" => 13000,
        "midnight" => 18000,
        _ => u32::MAX,
    };
    if named != u32::MAX {
        return Some(named);
    }
    if let Ok(t) = s.trim_end_matches("ticks").parse::<u32>() {
        return Some(t % 24000);
    }
    let (digits, half) = match (s.strip_suffix("am"), s.strip_suffix("pm")) {
        (Some(d), _) => (d, Some(0)),
        (_, Some(d)) => (d, Some(12)),
        _ => (s.as_str(), None),
    };
    let (h, m) = match digits.split_once(':') {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None if half.is_some() => (digits.parse::<u32>().ok()?, 0),
        None => return None,
    };
    let h = match half {
        Some(add) if (1..=12).contains(&h) => h % 12 + add,
        None if h < 24 => h,
        _ => return None,
    };
    // The day starts at six in the morning.
    (m < 60).then_some((h * 1000 + m * 1000 / 60 + 18000) % 24000)
}

fn own_sky(e: &Essentials, ctx: &Ctx, p: &Player, what: &str) {
    p.send_message(&format!("§6{what}"));
    if !ctx.is(p) {
        ctx.say(format!("§6{}: {what}", e.display(p)));
    }
}

pub fn ptime(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?;
    let still = typed.starts_with('@');
    let time = match typed.trim_start_matches('@') {
        "reset" | "off" => None,
        t => Some(clock(t).ok_or(Fail::Usage)?),
    };
    for p in e.targets(ctx, a.get(1), "ptime")? {
        // A sun that moves is ahead of the world's by as much as it is ahead now.
        let ticks = |t: u32| if still { t } else { (t + 24000 - server::time_of_day() % 24000) % 24000 };
        server::set_player_time(p.id, time.map(|t| PlayerTime { ticks: ticks(t), moving: !still }));
        let what = match time {
            None => "Player time reset to server time".into(),
            Some(t) => format!("Player time set to {:02}:{:02}{}", (t / 1000 + 6) % 24, t % 1000 * 60 / 1000, if still { " (locked)" } else { "" }),
        };
        own_sky(e, ctx, &p, &what);
    }
    Ok(())
}

pub fn pweather(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (w, what) = match a.first().ok_or(Fail::Usage)?.to_lowercase().as_str() {
        "sun" | "clear" => (Some(Weather::Clear), "Player weather set to clear"),
        "rain" => (Some(Weather::Rain), "Player weather set to rain"),
        "storm" | "thunder" => (Some(Weather::Thunder), "Player weather set to thunder"),
        "reset" | "off" => (None, "Player weather reset to server weather"),
        _ => return Err(Fail::Usage),
    };
    for p in e.targets(ctx, a.get(1), "pweather")? {
        server::set_player_weather(p.id, w);
        own_sky(e, ctx, &p, what);
    }
    Ok(())
}

fn weather(ctx: &Ctx, w: Weather, a: &[String], what: &str) -> Res {
    let secs = a.first().map(|t| parse_duration(t).filter(|s| (1..=1_000_000).contains(s)).ok_or(Fail::Usage)).transpose()?;
    server::set_weather(w, secs.map(|s| s as u32 * 20));
    ctx.say(format!("§6{what}{}", secs.map(|s| format!(" for {}", duration(s))).unwrap_or_default()));
    Ok(())
}

pub fn sun(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    weather(ctx, Weather::Clear, a, "Weather set to clear")
}

pub fn rain(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    weather(ctx, Weather::Rain, a, "Weather set to rain")
}

pub fn storm(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    weather(ctx, Weather::Thunder, a, "Weather set to thunder")
}

pub fn lightning(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    match a.first() {
        Some(n) => {
            let p = e.target(ctx, n)?;
            server::strike_lightning(p.location, false);
            ctx.say(format!("§6Struck {} with lightning", e.display(&p)));
        }
        None => {
            let p = ctx.me()?;
            let hit = target(&p.location, p.sneaking, 160.0).ok_or("No target block in range")?;
            server::strike_lightning(hit.pos.center(), false);
        }
    }
    Ok(())
}

pub const TREE_NAMES: &[&str] = &[
    "oak", "birch", "spruce", "jungle", "acacia", "dark_oak", "cherry", "mangrove", "azalea", "swamp", "pale_oak", "red_mushroom", "brown_mushroom", "crimson", "warped",
];

fn grow(ctx: &Ctx, feature: &str) -> Res {
    let p = ctx.me()?;
    let hit = target(&p.location, p.sneaking, 160.0).ok_or("No target block in range")?;
    let b = hit.pos;
    let out = server::run_command(&format!("execute in {} run place feature minecraft:{feature} {} {} {}", dim_id(b.dimension), b.x, b.y + 1, b.z));
    if out.iter().any(|l| l.contains("Placed")) {
        ctx.say("§6Tree generated");
        Ok(())
    } else {
        Err("Can't grow a tree there".into())
    }
}

pub fn tree(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    grow(
        ctx,
        match a.first().map_or("oak", String::as_str) {
            "oak" | "tree" => "oak",
            "birch" => "birch",
            "spruce" | "redwood" => "spruce",
            "jungle" => "jungle_tree",
            "acacia" => "acacia",
            "dark_oak" => "dark_oak",
            "cherry" => "cherry",
            "mangrove" => "mangrove",
            "azalea" => "azalea_tree",
            "swamp" => "swamp_oak",
            "pale_oak" => "pale_oak",
            "red_mushroom" => "huge_red_mushroom",
            "brown_mushroom" => "huge_brown_mushroom",
            "crimson" => "crimson_fungus_planted",
            "warped" => "warped_fungus_planted",
            _ => return Err(Fail::Usage),
        },
    )
}

pub fn bigtree(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    grow(
        ctx,
        match a.first().map_or("oak", String::as_str) {
            "oak" => "fancy_oak",
            "spruce" | "redwood" => "mega_spruce",
            "jungle" => "mega_jungle_tree",
            "dark_oak" => "dark_oak",
            _ => return Err(Fail::Usage),
        },
    )
}

pub fn break_block(_e: &mut Essentials, ctx: &Ctx, _a: &[String]) -> Res {
    let p = ctx.me()?;
    let hit = target(&p.location, p.sneaking, 20.0).ok_or("No target block in range")?;
    if name(&hit.block) == "bedrock" && !ctx.may("protect.bypass") {
        return Err("You can't break bedrock".into());
    }
    server::break_block(hit.pos, false);
    Ok(())
}

/// A mob and its riders as entity data: `skeleton` on `spider` from `spider,skeleton`.
fn mob_data(kinds: &[&str], baby: bool, name: Option<&str>) -> String {
    let mut parts = Vec::new();
    if baby {
        // Animals count their age; zombies and the like have a mark.
        parts.push("IsBaby:1b,Age:-24000".to_string());
    }
    if let Some(n) = name {
        parts.push(format!("CustomName:{}", quote(n)));
    }
    if let Some((rider, rest)) = kinds.split_first() {
        let more = mob_data(rest, baby, None);
        parts.push(format!("Passengers:[{{id:\"minecraft:{rider}\",{}]", &more[1..]));
    }
    format!("{{{}}}", parts.join(","))
}

pub fn spawnmob(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?;
    let kinds: Vec<&str> = typed.split(',').map(|k| items::entity(k).filter(|k| *k != "player").ok_or_else(|| Fail::from(format!("Unknown mob: {k}")))).collect::<Res<_>>()?;
    let (mut n, mut baby, mut called, mut at) = (1u32, false, None, None);
    for w in &a[1..] {
        if let Ok(v) = w.parse::<u32>() {
            n = v.clamp(1, 50);
        } else if w == "baby" {
            baby = true;
        } else if let Some(v) = w.strip_prefix("name:") {
            called = Some(color(&v.replace('_', " ")));
        } else {
            at = Some(e.target(ctx, w)?.location);
        }
    }
    let at = match at {
        Some(l) => l,
        None => {
            let p = ctx.me()?;
            let hit = target(&p.location, p.sneaking, 160.0).ok_or("No target block in range")?;
            Location { y: hit.pos.y as f64 + 1.0, ..hit.pos.center() }
        }
    };
    let data = mob_data(&kinds[1..], baby, called.as_deref());
    let mut made = 0;
    for _ in 0..n {
        made += server::spawn_entity(&format!("minecraft:{}", kinds[0]), at, Some(&data)).map(|_| 1)?;
    }
    ctx.say(format!("§6Spawned {made} {}", items::title(kinds[0])));
    Ok(())
}

pub fn spawner(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let kind = items::entity(a.first().ok_or(Fail::Usage)?).ok_or_else(|| format!("Unknown mob: {}", a[0]))?;
    let hit = target(&p.location, p.sneaking, 20.0).filter(|h| name(&h.block) == "spawner").ok_or("You're not looking at a spawner")?;
    let delay = a.get(1).map(|d| d.parse::<i16>().ok().filter(|d| *d > 0).ok_or(Fail::Usage)).transpose()?;
    let delay = delay.map(|d| format!(",Delay:{d}s,MinSpawnDelay:{d}s,MaxSpawnDelay:{}s", d.saturating_mul(2))).unwrap_or_default();
    server::merge_block_data(hit.pos, &format!("{{SpawnData:{{entity:{{id:\"minecraft:{kind}\"}}}},SpawnPotentials:[]{delay}}}"))?;
    ctx.say(format!("§6Spawner set to {}", items::title(kind)));
    Ok(())
}

pub const GROUPS: &[&str] = &["monsters", "animals", "mobs", "drops", "arrows", "boats", "minecarts", "xp", "paintings", "itemframes", "all"];

const MONSTERS: &[&str] = &[
    "blaze", "bogged", "breeze", "cave_spider", "creaking", "creeper", "drowned", "elder_guardian", "enderman", "endermite", "evoker", "ghast", "giant", "guardian", "hoglin",
    "husk", "illusioner", "magma_cube", "parched", "phantom", "piglin", "piglin_brute", "pillager", "ravager", "shulker", "silverfish", "skeleton", "slime", "spider", "stray",
    "vex", "vindicator", "warden", "witch", "wither", "wither_skeleton", "zoglin", "zombie", "zombie_villager", "zombified_piglin", "camel_husk", "zombie_nautilus",
];

/// Entities that are neither mobs nor in one of the groups by their name.
const THINGS: &[&str] = &[
    "area_effect_cloud", "armor_stand", "block_display", "breeze_wind_charge", "dragon_fireball", "egg", "end_crystal", "ender_pearl", "evoker_fangs", "experience_bottle",
    "eye_of_ender", "falling_block", "fireball", "firework_rocket", "fishing_bobber", "glow_item_frame", "interaction", "item", "item_display", "item_frame", "leash_knot",
    "lightning_bolt", "lingering_potion", "llama_spit", "mannequin", "marker", "ominous_item_spawner", "painting", "player", "shulker_bullet", "small_fireball", "snowball",
    "spectral_arrow", "splash_potion", "arrow", "text_display", "tnt", "trident", "wind_charge", "wither_skull", "experience_orb", "villager", "wandering_trader", "cushion",
];

fn in_group(kind: &str, group: &str) -> bool {
    let vehicle = kind.ends_with("boat") || kind.ends_with("raft") || kind.ends_with("minecart");
    let mob = !vehicle && !THINGS.contains(&kind);
    match group {
        "monsters" | "hostile" => MONSTERS.contains(&kind),
        "animals" | "passive" => mob && !MONSTERS.contains(&kind) && !matches!(kind, "iron_golem" | "snow_golem" | "ender_dragon" | "copper_golem"),
        "mobs" => mob && kind != "ender_dragon",
        "drops" | "items" => kind == "item",
        "arrows" => matches!(kind, "arrow" | "spectral_arrow" | "trident"),
        "boats" => kind.ends_with("boat") || kind.ends_with("raft"),
        "minecarts" => kind.ends_with("minecart"),
        "xp" => kind == "experience_orb",
        "paintings" => kind == "painting",
        "itemframes" => kind.ends_with("item_frame"),
        "all" => mob && kind != "ender_dragon" || vehicle || matches!(kind, "item" | "arrow" | "spectral_arrow" | "trident" | "experience_orb"),
        one => kind == one,
    }
}

pub fn remove(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?.to_lowercase();
    let group = if GROUPS.contains(&typed.as_str()) || matches!(typed.as_str(), "hostile" | "passive" | "items") {
        typed.as_str()
    } else {
        items::entity(&typed).filter(|k| *k != "player").ok_or_else(|| format!("Unknown entity or group: {typed}"))?
    };
    let radius = a.get(1).map(|r| r.parse::<f64>().ok().filter(|r| *r > 0.0).ok_or(Fail::Usage)).transpose()?;
    let all = match (&ctx.who, radius) {
        (Some(p), Some(r)) => server::entities_near(p.location, r),
        (Some(p), None) => server::entities(p.location.dimension),
        (None, _) => server::dimensions().into_iter().flat_map(|d| server::entities(d.dimension)).collect(),
    };
    let mut n = 0;
    let mut kept = 0;
    for x in all {
        let kind = items::short(&x.kind);
        if x.is_player() || !in_group(kind, group) {
            continue;
        }
        // Someone's pet, or a mob with a name, only goes when it is asked for by kind.
        if GROUPS.contains(&group) && !matches!(kind, "item" | "experience_orb" | "arrow") {
            let owned = || server::entity_data(x.id).and_then(|d| Value::parse(&d)).is_some_and(|v| v.get("Owner").is_some());
            if x.name.is_some() || owned() {
                kept += 1;
                continue;
            }
        }
        n += server::remove_entity(x.id) as usize;
    }
    ctx.say(format!("§6Removed {n}{}", if kept > 0 { format!(" (skipped {} named or tamed)", plural(kept, "mob")) } else { String::new() }));
    Ok(())
}

/// The four lines on one side of a sign.
pub fn sign_lines(data: &str, side: &str) -> Vec<String> {
    let v = Value::parse(data);
    let mut l: Vec<String> = v.as_ref().and_then(|v| v.get(side)?.get("messages")).map(|m| m.list().iter().map(Value::text).collect()).unwrap_or_default();
    l.resize(4, String::new());
    l
}

pub fn editsign(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let hit = crate::world::look_at(&p.location, p.sneaking, 10.0, |b| name(b).ends_with("_sign") || !crate::world::passable(b))
        .filter(|h| name(&h.block).ends_with("_sign"))
        .ok_or("You're not looking at a sign")?;
    // Only a player who may build here may change what is written here.
    if !e.may_build(&p, &hit.block, true) {
        return Ok(());
    }
    if crate::signs::is_ours(e, hit.pos) && !ctx.may("signs.create") {
        return Err("You don't have permission to edit special signs".into());
    }
    let data = server::block_data(hit.pos).ok_or("Couldn't read sign data")?;
    let mut lines = sign_lines(&data, "front_text");
    let line = |w: Option<&String>| w.and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=4).contains(n)).map(|n| n - 1).ok_or(Fail::Usage);
    match a.first().map(String::as_str) {
        Some("set") => lines[line(a.get(1))?] = color(&a.get(2..).unwrap_or_default().join(" ")),
        Some("clear") if a.len() == 1 => lines = vec![String::new(); 4],
        Some("clear") => lines[line(a.get(1))?].clear(),
        Some("copy") => {
            if let Some(s) = e.session(&p.uuid) {
                s.sign_copy = lines;
            }
            ctx.say("§6Sign copied. Look at another sign and run §e/editsign paste");
            return Ok(());
        }
        Some("paste") => {
            let copy = e.session(&p.uuid).map(|s| s.sign_copy.clone()).unwrap_or_default();
            if copy.is_empty() {
                return Err("Copy a sign first with /editsign copy".into());
            }
            lines = copy;
        }
        _ => return Err(Fail::Usage),
    }
    let written: Vec<String> = lines.iter().map(|l| quote(l)).collect();
    server::merge_block_data(hit.pos, &format!("{{front_text:{{messages:[{}]}}}}", written.join(",")))?;
    crate::signs::forget(e, hit.pos);
    ctx.say("§6Sign updated");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_mobs() {
        assert_eq!(mob_data(&[], false, None), "{}");
        let v = Value::parse(&mob_data(&["skeleton", "chicken"], true, Some("A\"b"))).unwrap();
        assert_eq!(v.get("CustomName").unwrap().text(), "A\"b");
        let r = &v.get("Passengers").unwrap().list()[0];
        assert_eq!(r.get("id").unwrap().text(), "minecraft:skeleton");
        assert_eq!(r.get("Passengers").unwrap().list()[0].get("id").unwrap().text(), "minecraft:chicken");
        assert!(Value::parse(&mob_data(&["skeleton"], false, None)).is_some());
    }

    #[test]
    fn groups() {
        for k in MONSTERS.iter().chain(THINGS) {
            assert!(items::entity_names().any(|n| n == *k), "{k}");
        }
        assert!(in_group("cow", "animals") && !in_group("villager", "mobs") && !in_group("armor_stand", "all"));
        assert!(in_group("oak_chest_boat", "boats") && in_group("chest_minecart", "minecarts") && in_group("zombie", "zombie"));
    }

    #[test]
    fn signs() {
        let d = r#"{front_text:{messages:["a",{text:"b",color:"red"},"",'']},id:"x"}"#;
        assert_eq!(sign_lines(d, "front_text"), ["a", "b", "", ""]);
        assert_eq!(sign_lines("{}", "front_text").len(), 4);
    }
}
