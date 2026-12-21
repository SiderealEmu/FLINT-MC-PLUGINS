//! Money: balances, payments, selling, and other plugins that ask.

use super::{on_off, switch};
use crate::items;
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::store::{self, now};
use crate::text::{parse_money, plural};
use flint_plugin::prelude::*;
use flint_plugin::{info, warn};

pub fn balance(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    match a.first() {
        Some(n) => {
            ctx.need("balance.others")?;
            let u = e.find_user(n)?;
            ctx.say(format!("§6{} has §a{}", e.shown(&u), e.money(store::balance(&u.uuid)?)));
        }
        None => ctx.say(format!("§6You have §a{}", e.money(store::balance(&ctx.me()?.uuid)?))),
    }
    Ok(())
}

pub fn baltop(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let n = a.first().map_or(Ok(1), |p| p.parse::<i64>().map_err(|_| Fail::Usage))?.max(1);
    let (_, total, count) = store::richest(0, 0)?;
    let pages = ((count + 9) / 10).max(1);
    let n = n.min(pages);
    let (list, ..) = store::richest((n - 1) * 10, 10)?;
    ctx.say(format!("§6The richest §7(page {n} of {pages}; all together {})", e.money(total)));
    for (i, (name, cents)) in list.iter().enumerate() {
        ctx.say(format!("§e{}. §f{name}§7: §a{}", (n - 1) * 10 + i as i64 + 1, e.money(*cents)));
    }
    Ok(())
}

fn amount(s: Option<&String>) -> Res<i64> {
    let s = s.ok_or(Fail::Usage)?;
    parse_money(s).ok_or_else(|| format!("\"{s}\" is not an amount").into())
}

/// Move money between two players, both or neither.
pub fn transfer(e: &Essentials, from: &str, to: &str, cents: i64) -> Res {
    if store::balance(from)? < cents {
        return Err("You do not have that much".into());
    }
    db::transaction(|| {
        // Payments never go into debt, whatever the config lets commands do.
        if !store::add_money(from, -cents, 0, 0)? {
            return Err("You do not have that much".into());
        }
        if !e.pay_in(to, cents)? {
            return Err("They cannot take that much".into());
        }
        Ok(())
    })?;
    Ok(())
}

pub fn pay(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    let (Some(name), cents) = (a.first(), amount(a.get(1))?) else { return Err(Fail::Usage) };
    let to = e.find_user(name)?;
    if to.uuid == p.uuid {
        return Err("That is you".into());
    }
    if cents < crate::config::cents(e.cfg.economy.min_pay).max(1) {
        return Err(format!("Pay {} at least", e.money(crate::config::cents(e.cfg.economy.min_pay).max(1))).into());
    }
    if to.pay_off || to.ignores.contains(&p.uuid) {
        return Err(format!("{} does not take payments", to.name).into());
    }
    let sum = e.money(cents);
    if e.session(&p.uuid).is_some_and(|s| s.user.pay_confirm) && !confirmed(e, &p, &format!("pay {} {cents}", to.uuid)) {
        ctx.say(format!("§6Pay {} §a{sum}§6? Type it again to do it", to.name));
        return Ok(());
    }
    transfer(e, &p.uuid, &to.uuid, cents)?;
    ctx.say(format!("§6You paid {} §a{sum}", e.shown(&to)));
    if let Some(o) = e.player(&to.uuid) {
        o.send_message(&format!("§6{} paid you §a{sum}", e.display(&p)));
    }
    info!("{} paid {} {sum}", p.name, to.name);
    Ok(())
}

/// Whether the same thing was typed a moment ago; if not, remember it.
pub fn confirmed(e: &mut Essentials, p: &Player, what: &str) -> bool {
    let Some(s) = e.session(&p.uuid) else { return false };
    let again = s.confirm.take().is_some_and(|(w, until)| w == what && until > now());
    if !again {
        s.confirm = Some((what.into(), now() + 30));
    }
    again
}

pub fn paytoggle(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let taking = e.session(&p.uuid).is_some_and(|s| !s.user.pay_off);
    let on = switch(a.first(), taking)?;
    e.edit(&p.uuid, |u| u.pay_off = !on)?;
    ctx.say(format!("§6Payments from others: {}", on_off(on)));
    Ok(())
}

pub fn payconfirm(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?;
    let now = e.session(&p.uuid).is_some_and(|s| s.user.pay_confirm);
    let on = switch(a.first(), now)?;
    e.edit(&p.uuid, |u| u.pay_confirm = on)?;
    ctx.say(format!("§6Asked before paying: {}", on_off(on)));
    Ok(())
}

pub fn eco(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (Some(what), Some(who)) = (a.first(), a.get(1)) else { return Err(Fail::Usage) };
    let eco = &e.cfg.economy;
    let (min, max) = (crate::config::cents(eco.min_balance), crate::config::cents(eco.max_balance));
    let start = crate::config::cents(eco.starting_balance);
    let users: Vec<(String, String)> = if who == "*" {
        e.online.values().map(|s| (s.user.uuid.clone(), s.user.name.clone())).collect()
    } else {
        let u = e.find_user(who)?;
        vec![(u.uuid, u.name)]
    };
    for (uuid, name) in users {
        match what.as_str() {
            "give" => {
                if !store::add_money(&uuid, amount(a.get(2))?, 0, max)? {
                    return Err(format!("{name} cannot have more than {}", e.money(max)).into());
                }
            }
            "take" => {
                if !store::add_money(&uuid, -amount(a.get(2))?, min, 0)? {
                    return Err(format!("{name} does not have that much").into());
                }
            }
            "set" => {
                let v = amount(a.get(2))?;
                if v > max {
                    return Err(format!("Nobody can have more than {}", e.money(max)).into());
                }
                store::set_money(&uuid, v)?;
            }
            "reset" => store::set_money(&uuid, start)?,
            _ => return Err(Fail::Usage),
        }
        let has = e.money(store::balance(&uuid)?);
        info!("{} used /eco {}: {name} has {has}", ctx.name(), a.join(" "));
        ctx.say(format!("§6{name} has §a{has}§6 now"));
        if let Some(p) = e.player(&uuid).filter(|p| !ctx.is(p)) {
            p.send_message(&format!("§6You have §a{has}§6 now"));
        }
    }
    Ok(())
}

/// What one of a stack sells for. Only plain items do: a price is for the item, not for
/// what was done to it, and a worn tool is not a new one.
fn price(e: &Essentials, s: &ItemStack) -> Option<i64> {
    let plain = s.damage == 0 && s.enchantments.is_empty() && s.components.is_none() && s.name.is_none() && s.lore.is_empty();
    e.worth.get(&s.id).copied().filter(|p| plain && *p > 0)
}

pub fn sell(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let p = ctx.me()?.clone();
    if p.game_mode == GameMode::Creative {
        return Err("Not in creative mode".into());
    }
    let what = a.first().ok_or(Fail::Usage)?.to_lowercase();
    let mut want = match a.get(1) {
        Some(n) => n.parse::<u32>().ok().filter(|n| *n > 0).ok_or(Fail::Usage)?,
        None => u32::MAX,
    };
    let inv = server::inventory(p.id);
    let only = match what.as_str() {
        "hand" => {
            ctx.need("sell.hand")?;
            Some(p.held_item.as_ref().ok_or("You hold nothing")?.id.clone())
        }
        "all" | "inventory" => {
            ctx.need("sell.bulk")?;
            None
        }
        id => {
            ctx.need("sell.hand")?;
            Some(items::item_id(id).ok_or_else(|| format!("There is no item called {id}"))?)
        }
    };
    // `hand` sells the one stack.
    if what == "hand" {
        want = want.min(p.held_item.as_ref().map_or(0, |h| h.count as u32));
    }
    let mut sold: Vec<(u8, ItemStack, u32)> = Vec::new();
    let mut total: i64 = 0;
    // What is worn or in the other hand is not sold.
    for (i, s) in inv.iter().enumerate().take(36) {
        let Some(s) = s else { continue };
        let Some(each) = price(e, s).filter(|_| want > 0 && only.as_ref().is_none_or(|o| *o == s.id)) else { continue };
        let n = want.min(s.count as u32);
        want -= n;
        total += each * n as i64;
        sold.push((i as u8, s.clone(), n));
    }
    if sold.is_empty() {
        return Err("Nothing there that can be sold".into());
    }
    if !e.pay_in(&p.uuid, total)? {
        return Err("You cannot have more money".into());
    }
    let mut count = 0;
    for (slot, s, n) in sold {
        count += n as usize;
        let left = s.count as u32 - n;
        let rest = (left > 0).then(|| ItemStack { count: left as u8, ..s });
        server::set_slot(p.id, slot, rest.as_ref())?;
    }
    ctx.say(format!("§6Sold {} for §a{}", plural(count, "item"), e.money(total)));
    info!("{} sold {count} items for {}", p.name, e.money(total));
    Ok(())
}

pub fn worth(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (id, held) = match a.first() {
        Some(n) if n != "hand" => (items::item_id(n).ok_or_else(|| format!("There is no item called {n}"))?, 1),
        _ => {
            let h = ctx.me()?.held_item.as_ref().ok_or("Hold an item or name one")?;
            (h.id.clone(), h.count as i64)
        }
    };
    let n = a.get(1).map_or(Ok(held), |n| n.parse::<i64>().map_err(|_| Fail::Usage))?.clamp(1, 1_000_000);
    let each = *e.worth.get(&id).ok_or("That cannot be sold")?;
    ctx.say(format!("§6{} sells for §a{}{}", items::title(&id), e.money(each), if n > 1 { format!("§6, {n} for §a{}", e.money(each * n)) } else { String::new() }));
    Ok(())
}

pub fn setworth(e: &mut Essentials, ctx: &Ctx, a: &[String]) -> Res {
    let (id, price) = match a {
        [n, v] => (items::item_id(n).ok_or_else(|| format!("There is no item called {n}"))?, v),
        [v] => (ctx.me()?.held_item.as_ref().ok_or("Hold an item or name one")?.id.clone(), v),
        _ => return Err(Fail::Usage),
    };
    let cents = parse_money(price).ok_or(Fail::Usage)?;
    store::set_worth(&id, cents)?;
    e.worth.insert(id.clone(), cents);
    ctx.say(format!("§a{} sells for {} now", items::title(&id), e.money(cents)));
    Ok(())
}

/// Other plugins use the economy with messages (see the README): the topic
/// `essentials:economy`, a JSON object with `id`, `do` (`balance`, `give`, `take`), `player`
/// (a UUID) and `amount` (cents). The answer is `essentials:economy-result`.
pub fn asked(e: &mut Essentials, from: &str, topic: &str, payload: &str) {
    if topic != "essentials:economy" {
        return;
    }
    let Ok(q) = serde_json::from_str::<serde_json::Value>(payload) else {
        warn!("{from} asked the economy something that is not JSON");
        return;
    };
    let who = q["player"].as_str().unwrap_or("");
    let cents = q["amount"].as_i64().unwrap_or(0);
    let known = matches!(e.user(who), Ok(Some(_)));
    let done = match q["do"].as_str() {
        _ if !known || cents < 0 => Ok(false),
        Some("balance") => Ok(true),
        Some("give") => e.pay_in(who, cents),
        Some("take") => store::add_money(who, -cents, 0, 0),
        _ => Ok(false),
    };
    let ok = done.unwrap_or_else(|e| {
        warn!("the economy: {e}");
        false
    });
    let balance = store::balance(who).unwrap_or(0);
    let answer = serde_json::json!({ "id": q["id"], "to": from, "ok": ok, "player": who, "balance": balance, "shown": e.money(balance) });
    server::publish("essentials:economy-result", &answer.to_string());
}

