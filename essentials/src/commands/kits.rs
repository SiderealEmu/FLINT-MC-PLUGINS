//! Kits.

use super::places::good_name;
use crate::config::{KitSpec, cents};
use crate::items::{Saved, parse_line};
use crate::plugin::{Ctx, Essentials, Fail, Menu, Res};
use crate::store::{self, now};
use crate::text::{duration, parse_duration};
use flint_plugin::prelude::*;

pub struct Kit {
    pub about: String,
    /// Seconds between two; -1 for once only.
    pub cooldown: i64,
    pub cost: i64,
    pub items: Vec<(ItemStack, u32)>,
    pub commands: Vec<String>,
}

impl Kit {
    pub fn from_config(k: &KitSpec) -> Result<Kit, String> {
        let items = k.items.iter().map(|l| parse_line(l)).collect::<Result<_, _>>()?;
        Ok(Kit { about: k.description.clone(), cooldown: k.cooldown, cost: cents(k.cost), items, commands: k.commands.clone() })
    }

    pub fn from_game(cooldown: i64, stacks: &[Saved]) -> Kit {
        Kit { about: String::new(), cooldown, cost: 0, items: stacks.iter().map(|s| (s.into(), s.count as u32)).collect(), commands: Vec::new() }
    }
}

fn may(ctx: &Ctx, kit: &str) -> bool {
    ctx.may(&format!("kits.{kit}"))
}

/// The kits someone may take.
pub fn visible(e: &Essentials, ctx: &Ctx) -> Vec<String> {
    e.kits.keys().filter(|k| may(ctx, k)).cloned().collect()
}

/// Seconds until a player may take a kit (None: never again).
fn wait(e: &Essentials, p: &Player, name: &str, kit: &Kit) -> Option<i64> {
    if p.has_permission("essentials.kits.exempt") {
        return Some(0);
    }
    match (e.online.get(&p.uuid).and_then(|s| s.user.kits.get(name)), kit.cooldown) {
        (None, _) => Some(0),
        (Some(_), -1) => None,
        (Some(t), c) => Some((t + c - now()).max(0)),
    }
}

/// Give a stack of any size; the server splits it and drops what does not fit.
pub fn give(p: &Player, stack: &ItemStack, mut count: u32) -> Result<(), String> {
    while count > 0 {
        let n = count.min(64);
        p.give_stack(&ItemStack { count: n as u8, ..stack.clone() })?;
        count -= n;
    }
    Ok(())
}

/// Give a kit without asking whether it is due.
pub fn hand_out(e: &mut Essentials, p: &Player, name: &str) -> Res {
    let kit = e.kits.get(name).ok_or("There is no kit of that name")?;
    for (stack, n) in &kit.items {
        give(p, stack, *n)?;
    }
    for c in &kit.commands {
        server::run_command(&c.trim_start_matches('/').replace("{player}", &p.name));
    }
    e.edit(&p.uuid, |u| u.kits.insert(name.into(), now()))?;
    Ok(())
}

/// A player takes a kit themselves.
pub fn take(e: &mut Essentials, p: &Player, name: &str) -> Res {
    let name = name.to_lowercase();
    let kit = e.kits.get(&name).filter(|_| may(&Ctx::player(p), &name)).ok_or("There is no kit of that name")?;
    match wait(e, p, &name, kit) {
        None => return Err("You can take that kit only once".into()),
        Some(0) => {}
        Some(n) => return Err(format!("You can take that kit again in {}", duration(n)).into()),
    }
    if !p.has_permission("essentials.kits.exempt") {
        e.charge(&p.uuid, kit.cost)?;
    }
    hand_out(e, p, &name)?;
    p.send_message(&format!("§aHere is your kit §e{name}"));
    p.play_sound("minecraft:entity.item.pickup");
    Ok(())
}

pub fn kit(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let Some(name) = a.first() else {
        let list = visible(e, ctx);
        if list.is_empty() {
            return Err("There are no kits for you".into());
        }
        return match &ctx.who {
            Some(p) => menu(e, p, list),
            None => {
                ctx.say(format!("§6Kits: §f{}", list.join(", ")));
                Ok(())
            }
        };
    };
    if a.len() > 1 {
        let name = name.to_lowercase();
        for p in e.targets(ctx, a.get(1), "kit")? {
            hand_out(e, &p, &name)?;
            p.send_message(&format!("§aYou got the kit §e{name}"));
            ctx.say(format!("§aGave §e{name}§a to §e{}", p.name));
        }
        return Ok(());
    }
    take(e, &ctx.me()?.clone(), name)
}

/// The kits to click on.
fn menu(e: &mut Essentials, p: &Player, mut list: Vec<String>) -> Res {
    list.truncate(54);
    let mut m = ItemMenu::new("§8Kits", list.len().div_ceil(9) as u8);
    for (i, name) in list.iter().enumerate() {
        let kit = &e.kits[name];
        let face = kit.items.first().map_or("minecraft:chest", |(s, _)| &s.id);
        let mut it = ItemStack::new(face, 1).named(&format!("§e{name}"));
        if !kit.about.is_empty() {
            it = it.lore(&format!("§7{}", kit.about));
        }
        if kit.cost > 0 {
            it = it.lore(&format!("§6Costs {}", e.money(kit.cost)));
        }
        it = it.lore(&match wait(e, p, name, kit) {
            Some(0) => "§aClick to take it".to_string(),
            Some(n) => format!("§cAgain in {}", duration(n)),
            None => "§cTaken".into(),
        });
        m = m.item(i as u32, it.lore("§8Right-click to look inside"));
    }
    let n = panels::show_menu(p, &m)?;
    if let Some(s) = e.session(&p.uuid) {
        s.menu = Some((n, Menu::Kits(list)));
    }
    Ok(())
}

pub fn clicked(e: &mut Essentials, p: &Player, name: &str, look: bool) -> Res {
    if look {
        return preview(e, p, name);
    }
    p.close_menu();
    take(e, p, name)
}

fn preview(e: &mut Essentials, p: &Player, name: &str) -> Res {
    let kit = e.kits.get(name).ok_or("There is no kit of that name")?;
    let mut m = ItemMenu::new(&format!("§8Kit {name}"), (kit.items.len().div_ceil(9) as u8).clamp(1, 6));
    for (i, (s, n)) in kit.items.iter().take(54).enumerate() {
        m = m.item(i as u32, ItemStack { count: (*n).min(64) as u8, ..s.clone() });
    }
    let n = panels::show_menu(p, &m)?;
    if let Some(s) = e.session(&p.uuid) {
        s.menu = Some((n, Menu::View));
    }
    Ok(())
}

pub fn showkit(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let name = a.first().ok_or(Fail::Usage)?.to_lowercase();
    if !may(ctx, &name) {
        return Err("There is no kit of that name".into());
    }
    preview(e, &ctx.me()?.clone(), &name)
}

pub fn createkit(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let name = good_name(a.first().ok_or(Fail::Usage)?)?.to_lowercase();
    if !name.is_ascii() {
        return Err("A kit's name has only letters a to z, digits, - and _".into());
    }
    if e.cfg.kits.contains_key(&name) {
        return Err("A kit of that name is in config.toml".into());
    }
    let cooldown = match a.get(1).map(String::as_str) {
        None => 0,
        Some("once") => -1,
        Some(t) => parse_duration(t).ok_or(Fail::Usage)?,
    };
    let items: Vec<Saved> = server::inventory(p.id).iter().flatten().map(Saved::from).collect();
    if items.is_empty() {
        return Err("You carry nothing to make a kit of".into());
    }
    permission::declare(&format!("essentials.kits.{name}"), &format!("The kit {name}"), 2)?;
    store::set_kit(&name, cooldown, &items)?;
    e.kits.insert(name.clone(), Kit::from_game(cooldown, &items));
    ctx.say(format!("§aKit §e{name}§a made. Let everyone take it with §e/perm group default add essentials.kits.{name}"));
    Ok(())
}

pub fn delkit(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let name = a.first().ok_or(Fail::Usage)?.to_lowercase();
    if e.cfg.kits.contains_key(&name) {
        return Err("That kit is in config.toml: take it out there".into());
    }
    if !store::delete_kit(&name)? {
        return Err("There is no kit of that name".into());
    }
    e.kits.remove(&name);
    ctx.say(format!("§aKit §e{name}§a deleted"));
    Ok(())
}

pub fn kitreset(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let name = a.first().ok_or(Fail::Usage)?.to_lowercase();
    if !e.kits.contains_key(&name) {
        return Err("There is no kit of that name".into());
    }
    let (uuid, who) = match a.get(1) {
        Some(n) => {
            let u = e.find_user(n)?;
            (u.uuid, u.name)
        }
        None => (ctx.me()?.uuid.clone(), ctx.name().to_string()),
    };
    e.edit(&uuid, |u| u.kits.remove(&name))?;
    ctx.say(format!("§a{who} can take the kit §e{name}§a again"));
    Ok(())
}
