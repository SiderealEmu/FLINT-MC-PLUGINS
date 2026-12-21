//! What players hold and carry.

use super::{economy, kits, on_off, switch};
use crate::items::{self, CONDENSE, short, title};
use crate::plugin::{Ctx, Essentials, Fail, Menu, Res};
use crate::snbt::Value;
use crate::text::{color, plain, plural};
use flint_plugin::prelude::*;

const HEAD: u8 = 39;

/// The hotbar slot a player has selected.
pub fn selected(p: &Player) -> Res<u8> {
    let slot = server::entity_data(p.id).and_then(|d| Value::parse(&d)).and_then(|v| v.get("SelectedItemSlot")?.number());
    slot.map(|n| n as u8).filter(|n| *n < 9).ok_or_else(|| "Could not tell which slot you hold".into())
}

/// What the player holds and where.
fn held(p: &Player) -> Res<(u8, ItemStack)> {
    let slot = selected(p)?;
    match server::inventory(p.id).get(slot as usize) {
        Some(Some(s)) => Ok((slot, s.clone())),
        _ => Err("You hold nothing".into()),
    }
}

pub fn item(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    if a.is_empty() {
        return Err(Fail::Usage);
    }
    let words: Vec<&str> = a.iter().map(String::as_str).collect();
    let (stack, n) = items::parse_words(&words, None, ctx.may("enchant.unsafe"))?;
    kits::give(p, &stack, n)?;
    ctx.say(format!("§6You got §e{n} {}", title(&stack.id)));
    Ok(())
}

pub fn more(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let (slot, mut s) = held(p)?;
    let max = items::info(&s.id).map_or(64, |i| i.max_stack).max(1);
    let n = a.first().map_or(Ok(max), |n| n.parse::<u8>().map_err(|_| Fail::Usage))?;
    if s.count >= max {
        return Err("The stack is full".into());
    }
    s.count = s.count.saturating_add(n).min(max);
    server::set_slot(p.id, slot, Some(&s))?;
    Ok(())
}

pub fn itemdb(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let s = match a.first() {
        Some(n) => ItemStack::new(&items::item_id(n).ok_or_else(|| format!("There is no item called {n}"))?, 1),
        None => ctx.me()?.held_item.clone().ok_or("Hold an item or name one")?,
    };
    ctx.say(format!("§6{} §7({})", title(&s.id), s.id));
    if let Some(i) = items::info(&s.id) {
        ctx.say(format!("§7Stacks to §f{}", i.max_stack));
        if i.durability > 0 {
            ctx.say(format!("§7Uses left: §f{}§7 of §f{}", i.durability.saturating_sub(s.damage), i.durability));
        }
    }
    if !s.enchantments.is_empty() {
        let list: Vec<String> = s.enchantments.iter().map(|e| format!("{} {}", title(&e.id), e.level)).collect();
        ctx.say(format!("§7Enchantments: §f{}", list.join(", ")));
    }
    if let Some(c) = &s.components {
        ctx.say(format!("§7Data: §f{}", c.chars().take(500).collect::<String>()));
    }
    Ok(())
}

pub fn itemname(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let (slot, mut s) = held(p)?;
    let name = color(&a.join(" "));
    if plain(&name).chars().count() > 128 {
        return Err("That is too long".into());
    }
    s.name = (!name.is_empty()).then_some(name);
    server::set_slot(p.id, slot, Some(&s))?;
    ctx.say(if a.is_empty() { "§6It has its own name again" } else { "§6Named" });
    Ok(())
}

pub fn itemlore(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let (slot, mut s) = held(p)?;
    match a.first().map(String::as_str) {
        Some("add") if a.len() > 1 => s.lore.push(color(&a[1..].join(" "))),
        Some("set") if a.len() > 2 => {
            let n = a[1].parse::<usize>().ok().filter(|n| (1..=s.lore.len()).contains(n)).ok_or("There is no such line")?;
            s.lore[n - 1] = color(&a[2..].join(" "));
        }
        Some("clear") => match a.get(1) {
            None => s.lore.clear(),
            Some(n) => {
                let n = n.parse::<usize>().ok().filter(|n| (1..=s.lore.len()).contains(n)).ok_or("There is no such line")?;
                s.lore.remove(n - 1);
            }
        },
        _ => return Err(Fail::Usage),
    }
    if s.lore.len() > 100 {
        return Err("An item has 100 lines at most".into());
    }
    server::set_slot(p.id, slot, Some(&s))?;
    ctx.say("§6Done");
    Ok(())
}

pub fn enchant(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let typed = a.first().ok_or(Fail::Usage)?;
    // Vanilla's own form: /enchant <players> <enchantment> [level].
    if typed.starts_with('@') || (a.len() >= 2 && items::enchantment(typed).is_none() && items::enchantment(&a[1]).is_some()) {
        let line = format!("enchant {}", a.join(" "));
        match &ctx.who {
            Some(p) => server::run_command_as(p.id, &format!("execute run {line}")),
            None => server::run_command(&format!("execute run {line}")).iter().for_each(|l| ctx.say(l)),
        }
        return Ok(());
    }
    let p = ctx.me()?;
    let (slot, mut s) = held(p)?;
    items::enchantment(typed).ok_or_else(|| format!("There is no enchantment called {typed}"))?;
    let word = match a.get(1) {
        Some(l) => format!("{typed}:{l}"),
        None => typed.clone(),
    };
    let word = word.replacen("minecraft:", "", 1);
    items::apply(&mut s, &[&word], ctx.may("enchant.unsafe"))?;
    server::set_slot(p.id, slot, Some(&s))?;
    ctx.say(if a.get(1).is_some_and(|l| l == "0") { "§6The enchantment is gone" } else { "§6Enchanted" });
    Ok(())
}

pub fn repair(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    match a.first().map(String::as_str) {
        None | Some("hand") => {
            let (slot, mut s) = held(p)?;
            if s.damage == 0 {
                return Err("There is nothing to repair".into());
            }
            s.damage = 0;
            server::set_slot(p.id, slot, Some(&s))?;
            ctx.say(format!("§6Repaired your {}", title(&s.id)));
        }
        Some("all") => {
            ctx.need("repair.all")?;
            return repair_all(ctx, p);
        }
        Some(_) => return Err(Fail::Usage),
    }
    Ok(())
}

pub fn repair_all(ctx: &Ctx, p: &Player) -> Res {
    let mut n = 0;
    for (i, s) in server::inventory(p.id).into_iter().enumerate() {
        if let Some(mut s) = s.filter(|s| s.damage > 0) {
            s.damage = 0;
            server::set_slot(p.id, i as u8, Some(&s))?;
            n += 1;
        }
    }
    if n == 0 {
        return Err("There is nothing to repair".into());
    }
    ctx.say(format!("§6Repaired {}", plural(n, "item")));
    Ok(())
}

pub fn hat(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let inv = server::inventory(p.id);
    let worn = inv.get(HEAD as usize).cloned().flatten();
    if worn.as_ref().is_some_and(|w| w.enchantments.iter().any(|e| short(&e.id) == "binding_curse")) && p.game_mode != GameMode::Creative {
        return Err("What you wear is cursed".into());
    }
    if a.first().is_some_and(|w| w == "remove") {
        let w = worn.ok_or("You wear nothing on your head")?;
        server::set_slot(p.id, HEAD, None)?;
        p.give_stack(&w)?;
        return Ok(());
    }
    let (slot, s) = held(p)?;
    // One of a stack goes on the head; the rest stays in the hand.
    server::set_slot(p.id, HEAD, Some(&ItemStack { count: 1, ..s.clone() }))?;
    if s.count > 1 {
        server::set_slot(p.id, slot, Some(&ItemStack { count: s.count - 1, ..s }))?;
        if let Some(w) = worn {
            p.give_stack(&w)?;
        }
    } else {
        server::set_slot(p.id, slot, worn.as_ref())?;
    }
    ctx.say("§6Enjoy your new hat");
    Ok(())
}

pub fn skull(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let who = a.first().map_or(p.name.as_str(), String::as_str);
    if who.is_empty() || who.len() > 16 || !who.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("That is not a player's name".into());
    }
    let mut s = ItemStack::new("minecraft:player_head", 1);
    items::apply(&mut s, &[&format!("player:{who}")], false)?;
    p.give_stack(&s)?;
    ctx.say(format!("§6You got the head of §e{who}"));
    Ok(())
}

pub fn book(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    const WRITTEN: &str = "minecraft:written_book_content";
    let p = ctx.me()?;
    let (slot, mut s) = held(p)?;
    if short(&s.id) != "written_book" {
        return Err("Hold a signed book".into());
    }
    let mut comps = s.components.as_deref().and_then(Value::parse).ok_or("The book is empty")?;
    match a.first().map(String::as_str) {
        None => {
            // Back to a book and quill, which holds plain text.
            let pages: Vec<Value> = comps.get(WRITTEN).and_then(|b| b.get("pages")).map(Value::list).unwrap_or_default().iter().map(|p| Value::Text(p.text())).collect();
            let content = Value::Map(vec![("pages".into(), Value::List(pages))]);
            s.id = "minecraft:writable_book".into();
            s.components = Some(Value::Map(vec![("minecraft:writable_book_content".into(), content)]).to_string());
        }
        Some(what @ ("title" | "author")) if a.len() > 1 => {
            let text: String = color(&a[1..].join(" ")).chars().take(32).collect();
            let mut b = comps.get(WRITTEN).cloned().ok_or("The book is empty")?;
            b.set(what, Value::Text(text));
            comps.set(WRITTEN, b);
            s.components = Some(comps.to_string());
        }
        _ => return Err(Fail::Usage),
    }
    server::set_slot(p.id, slot, Some(&s))?;
    ctx.say("§6Done");
    Ok(())
}

const DYES: &[(&str, i32)] = &[
    ("white", 0xF0F0F0), ("orange", 0xEB8844), ("magenta", 0xC354CD), ("light_blue", 0x6689D3), ("yellow", 0xDECF2A), ("lime", 0x41CD34), ("pink", 0xD88198),
    ("gray", 0x434343), ("light_gray", 0xABABAB), ("cyan", 0x287697), ("purple", 0x7B2FBE), ("blue", 0x253192), ("brown", 0x51301A), ("green", 0x3B511A),
    ("red", 0xB3312C), ("black", 0x1E1B1B),
];

pub fn firework(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    const FIREWORKS: &str = "minecraft:fireworks";
    let p = ctx.me()?;
    let (slot, mut s) = held(p)?;
    if short(&s.id) != "firework_rocket" {
        return Err("Hold firework rockets".into());
    }
    match a.first().map(String::as_str) {
        None => return Err(Fail::Usage),
        Some("clear") => s.components = None,
        Some("power") => {
            let n = a.get(1).and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=3).contains(n)).ok_or(Fail::Usage)?;
            let mut c = s.components.as_deref().and_then(Value::parse).unwrap_or(Value::Map(Vec::new()));
            let mut f = c.get(FIREWORKS).cloned().unwrap_or(Value::Map(Vec::new()));
            f.set("flight_duration", Value::Raw(format!("{n}b")));
            c.set(FIREWORKS, f);
            s.components = Some(c.to_string());
        }
        Some("fire") => {
            let n = a.get(1).map_or(Ok(1), |n| n.parse::<u32>().map_err(|_| Fail::Usage))?.clamp(1, 10);
            let comps = s.components.clone().unwrap_or_else(|| "{}".into());
            for i in 0..n {
                let at = p.location.offset(i as f64 * 0.3, 1.0, 0.0);
                server::spawn_entity("minecraft:firework_rocket", at, Some(&format!("{{LifeTime:30,FireworksItem:{{id:\"minecraft:firework_rocket\",count:1,components:{comps}}}}}")))?;
            }
            return Ok(());
        }
        Some(_) => {
            let colours = |v: &str| -> Res<Vec<i32>> {
                v.split(',')
                    .map(|c| match DYES.iter().find(|(n, _)| *n == c) {
                        Some((_, v)) => Ok(*v),
                        None => i32::from_str_radix(c.trim_start_matches('#'), 16).ok().filter(|v| (0..=0xFFFFFF).contains(v)).ok_or_else(|| format!("There is no colour {c}").into()),
                    })
                    .collect()
            };
            let (mut shape, mut col, mut fade, mut trail, mut twinkle) = ("small_ball", vec![0xF0F0F0], Vec::new(), false, false);
            for w in a {
                match w.split_once(':').unwrap_or((w, "")) {
                    ("shape", v) => {
                        shape = match v {
                            "ball" | "small_ball" => "small_ball",
                            "large" | "large_ball" => "large_ball",
                            "star" => "star",
                            "creeper" => "creeper",
                            "burst" => "burst",
                            _ => return Err(format!("There is no shape {v}").into()),
                        }
                    }
                    ("color" | "colour", v) => col = colours(v)?,
                    ("fade", v) => fade = colours(v)?,
                    ("trail", _) => trail = true,
                    ("twinkle", _) => twinkle = true,
                    _ => return Err(Fail::Usage),
                }
            }
            let mut new = Value::parse(&items::firework(1, shape, &col, &fade, trail, twinkle)).ok_or("That did not work")?;
            // Another explosion joins the ones there are.
            if let Some(old) = s.components.as_deref().and_then(Value::parse).and_then(|c| c.get(FIREWORKS).cloned()) {
                let mut f = old.clone();
                let mut all = old.get("explosions").map(|l| l.list().to_vec()).unwrap_or_default();
                all.extend(new.get(FIREWORKS).and_then(|f| f.get("explosions")).map(|l| l.list().to_vec()).unwrap_or_default());
                all.truncate(16);
                f.set("explosions", Value::List(all));
                new.set(FIREWORKS, f);
            }
            s.components = Some(new.to_string());
        }
    }
    server::set_slot(p.id, slot, Some(&s))?;
    ctx.say("§6Your fireworks changed");
    Ok(())
}

pub fn condense(_e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let only = a.first().map(|n| items::item_id(n).ok_or_else(|| format!("There is no item called {n}"))).transpose()?;
    let mut made = 0;
    // Nuggets first: the ingots they make may pack further.
    for (from, per, to) in CONDENSE {
        if only.as_ref().is_some_and(|o| short(o) != *from) {
            continue;
        }
        let id = format!("minecraft:{from}");
        let plain = |s: &ItemStack| s.id == id && s.name.is_none() && s.lore.is_empty() && s.enchantments.is_empty() && s.components.is_none();
        let inv = server::inventory(p.id);
        let have: u32 = inv.iter().flatten().filter(|s| plain(s)).map(|s| s.count as u32).sum();
        let blocks = have / per;
        let mut left = blocks * per;
        if left == 0 {
            continue;
        }
        for (i, s) in inv.into_iter().enumerate() {
            let Some(s) = s.filter(|s| left > 0 && plain(s)) else { continue };
            let n = left.min(s.count as u32);
            left -= n;
            let rest = ItemStack { count: s.count - n as u8, ..s };
            server::set_slot(p.id, i as u8, Some(&rest).filter(|r| r.count > 0))?;
        }
        kits::give(p, &ItemStack::new(&format!("minecraft:{to}"), 1), blocks)?;
        made += blocks;
    }
    if made == 0 {
        return Err("There is nothing to pack".into());
    }
    ctx.say(format!("§6Packed into {}", plural(made as usize, "item")));
    Ok(())
}

pub fn clearinventory(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    // `/ci diamond` is about one's own.
    let named = a.first().is_some_and(|n| n == "*" || n.starts_with('@') || e.find_online(n).is_some());
    let (who, rest) = if named { (a.first(), &a[1..]) } else { (None, a) };
    let targets = e.targets(ctx, who, "clearinventory")?;
    let all = rest.first().is_none_or(|w| w == "**" || w == "*");
    let id = if all { None } else { Some(items::item_id(&rest[0]).ok_or_else(|| format!("There is no player or item called {}", rest[0]))?) };
    let count = rest.get(1).map_or(Ok(u32::MAX), |n| n.parse::<u32>().map_err(|_| Fail::Usage))?;
    // `**` takes what is worn as well.
    let worn = rest.first().is_some_and(|w| w == "**");
    if let Some(p) = &ctx.who {
        if e.session(&p.uuid).is_some_and(|s| s.user.clear_confirm) && !economy::confirmed(e, p, &format!("ci {}", a.join(" "))) {
            ctx.say("§6Clear it? Type it again to do it");
            return Ok(());
        }
    }
    for p in targets {
        let mut n = 0;
        match &id {
            Some(id) => n = server::take_item(p.id, id, count),
            None => {
                for (i, s) in server::inventory(p.id).into_iter().enumerate() {
                    if let Some(s) = s.filter(|_| i < 36 || worn) {
                        n += s.count as u32;
                        server::set_slot(p.id, i as u8, None)?;
                    }
                }
            }
        }
        ctx.say(format!("§6Took {} from {}", plural(n as usize, "item"), e.display(&p)));
    }
    Ok(())
}

pub fn clearconfirm(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let now = e.session(&p.uuid).is_some_and(|s| s.user.clear_confirm);
    let on = switch(a.first(), now)?;
    e.edit(&p.uuid, |u| u.clear_confirm = on)?;
    ctx.say(format!("§6Asked before clearing: {}", on_off(on)));
    Ok(())
}

// ----- looking into inventories -----

/// Where an inventory slot shows in the window: the backpack on top, the hotbar under it,
/// then what is worn and the other hand.
fn shown_at(slot: usize) -> u32 {
    (match slot {
        9..=35 => slot - 9,
        0..=8 => slot + 27,
        36..=39 => 45 + (39 - slot),
        _ => 50,
    }) as u32
}

fn stacks(target: &Player, ender: bool) -> Vec<(u32, Option<ItemStack>)> {
    if ender {
        server::ender_chest(target.id).into_iter().enumerate().map(|(i, s)| (i as u32, s)).collect()
    } else {
        server::inventory(target.id).into_iter().enumerate().map(|(i, s)| (shown_at(i), s)).collect()
    }
}

fn look(e: &mut Essentials, p: &Player, target: &Player, ender: bool) -> Res {
    let title = format!("§8{}'s {}", target.name, if ender { "ender chest" } else { "inventory" });
    let mut m = ItemMenu::new(&title, if ender { 3 } else { 6 });
    for (i, s) in stacks(target, ender) {
        if let Some(s) = s {
            m = m.item(i, s);
        }
    }
    let n = p.show_menu(&m)?;
    if let Some(s) = e.session(&p.uuid) {
        s.menu = Some((n, Menu::Inventory(target.uuid.clone(), ender)));
    }
    Ok(())
}

pub fn invsee(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let t = e.target(a.first().ok_or(Fail::Usage)?)?;
    look(e, &p, &t, false)?;
    if ctx.may("invsee.modify") {
        p.send_action_bar("§7Click to take something out");
    }
    Ok(())
}

pub fn endersee(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let t = e.targets(ctx, a.first(), "enderchest")?.remove(0);
    look(e, &p, &t, true)
}

/// Bring an open view up to date.
pub fn refresh_view(e: &mut Essentials, viewer: &str, target: &str, ender: bool) {
    let Some(v) = e.player(viewer) else { return };
    match e.player(target) {
        Some(t) => {
            for (i, s) in stacks(&t, ender) {
                v.set_menu_item(i, s.as_ref());
            }
        }
        None => v.close_menu(),
    }
}

/// A click in one of the plugin's windows.
pub fn clicked(e: &mut Essentials, p: &Player, menu: u32, slot: u32, click: MenuClick) {
    enum Act {
        Kit(String),
        Take(String, bool),
    }
    let act = match e.session(&p.uuid).and_then(|s| s.menu.as_ref()).filter(|(n, _)| *n == menu) {
        Some((_, Menu::Kits(l))) => l.get(slot as usize).cloned().map(Act::Kit),
        Some((_, Menu::Inventory(t, ender))) => Some(Act::Take(t.clone(), *ender)),
        _ => None,
    };
    let done = match act {
        None => return,
        Some(Act::Kit(k)) => kits::clicked(e, p, &k, click == MenuClick::Secondary),
        Some(Act::Take(t, ender)) => take(e, p, &t, ender, slot),
    };
    if let Err(f) = done {
        Essentials::fail(&Ctx::player(p), f, "");
    }
}

/// Take a stack out of the inventory looked into.
fn take(e: &mut Essentials, p: &Player, target: &str, ender: bool, slot: u32) -> Res {
    let ctx = Ctx::player(p);
    if target == p.uuid && !ender || !ctx.may("invsee.modify") {
        return Ok(());
    }
    let t = e.player(target).ok_or("They are gone")?;
    let found = if ender {
        server::ender_chest(t.id).into_iter().enumerate().find(|(i, _)| *i as u32 == slot)
    } else {
        server::inventory(t.id).into_iter().enumerate().find(|(i, _)| shown_at(*i) == slot)
    };
    if let Some((i, Some(s))) = found {
        if ender {
            server::set_ender_slot(t.id, i as u8, None)?;
        } else {
            server::set_slot(t.id, i as u8, None)?;
        }
        p.give_stack(&s)?;
        flint_plugin::info!("{} took {} {} from {}", p.name, s.count, s.id, t.name);
        refresh_view(e, &p.uuid, target, ender);
    }
    Ok(())
}

// ----- tools and blocks with powers -----

pub fn powertool(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let id = p.held_item.as_ref().ok_or("Hold the item it should be")?.id.clone();
    let line = a.join(" ");
    let name = title(&id);
    let msg = e.edit(&p.uuid, |u| match line.as_str() {
        "" | "d:" => match u.powertools.remove(&id) {
            Some(_) => format!("§6{name} runs nothing any more"),
            None => format!("§6{name} runs nothing"),
        },
        "l:" => match u.powertools.get(&id) {
            Some(l) => format!("§6{name} runs: §f/{}", l.join("§7, §f/")),
            None => format!("§6{name} runs nothing"),
        },
        l => {
            let list = u.powertools.entry(id.clone()).or_default();
            match l.strip_prefix("a:") {
                Some(more) => list.push(more.trim_start_matches('/').to_string()),
                None => *list = vec![l.trim_start_matches('/').to_string()],
            }
            format!("§6{name} runs §f/{}§6 when you use it", list.join("§7, §f/"))
        }
    })?;
    ctx.say(msg);
    Ok(())
}

pub fn powertooltoggle(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let now = e.session(&p.uuid).is_some_and(|s| !s.user.powertools_off);
    let on = switch(a.first(), now)?;
    e.edit(&p.uuid, |u| u.powertools_off = !on)?;
    ctx.say(format!("§6Powertools: {}", on_off(on)));
    Ok(())
}

pub fn unlimited(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let msg = match a.first().map(String::as_str) {
        None | Some("list") => {
            let l = e.user(&p.uuid)?.map(|u| u.unlimited).unwrap_or_default();
            if l.is_empty() { "§6Nothing is unlimited".into() } else { format!("§6Unlimited: §f{}", l.iter().map(|i| title(i)).collect::<Vec<_>>().join(", ")) }
        }
        Some("clear") => {
            e.edit(&p.uuid, |u| u.unlimited.clear())?;
            "§6Nothing is unlimited any more".into()
        }
        Some(n) => {
            let id = if n == "hand" { p.held_item.as_ref().ok_or("You hold nothing")?.id.clone() } else { items::item_id(n).ok_or_else(|| format!("There is no item called {n}"))? };
            // A refill comes back as a plain item, so a shulker box or a map would copy nothing.
            let on = e.edit(&p.uuid, |u| if u.unlimited.remove(&id) { false } else { u.unlimited.insert(id.clone()) })?;
            format!("§6Unlimited {}: {}", title(&id), on_off(on))
        }
    };
    ctx.say(msg);
    Ok(())
}
