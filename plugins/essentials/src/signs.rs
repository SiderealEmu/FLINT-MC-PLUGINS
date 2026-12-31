//! Signs that do something: a first line such as `[Warp]`.
//!
//! What a sign does is kept in the database when it is written, not read off the sign, so
//! nobody can make one by any other way than writing it with the permission to.

use crate::chat::codes;
use crate::commands::{economy, items as screens, kits, places};
use crate::items;
use crate::plugin::{Ctx, Essentials, Fail, Res};
use crate::store::{self, Sign, SignPos, dim_number};
use crate::text::{color_with, parse_money, plain};
use flint_plugin::prelude::*;
use flint_plugin::warn;

const KINDS: &[&str] = &[
    "balance", "buy", "disposal", "enchant", "free", "gamemode", "heal", "info", "kit", "mail", "repair", "sell", "spawn", "time", "trade", "warp", "weather", "randomteleport",
    "workbench", "anvil", "grindstone", "cartography", "loom", "smithing", "stonecutter",
];

fn key(p: BlockPos) -> SignPos {
    (dim_number(p.dimension), p.x, p.y, p.z)
}

pub fn is_ours(e: &mut Essentials, pos: BlockPos) -> bool {
    if e.signs.is_empty() || !e.signs.contains_key(&key(pos)) {
        return false;
    }
    // Gone without a player breaking it (an explosion): forget it.
    if !server::get_block(pos).contains("sign") {
        forget(e, pos);
        return false;
    }
    true
}

/// Notice the signs that went without anyone breaking them, by an explosion or a command,
/// or with the block they hung on.
pub fn sweep(e: &mut Essentials) {
    let at = |(d, x, y, z): SignPos| BlockPos { dimension: store::dim_from(d), x, y, z };
    let gone: Vec<BlockPos> = e.signs.keys().map(|k| at(*k)).filter(|p| server::is_loaded(*p) && !server::get_block(*p).contains("sign")).collect();
    for pos in gone {
        forget(e, pos);
    }
}

/// A sign is gone or says something else now. What a [Trade] sign held goes back to its
/// owner, or waits for them.
pub fn forget(e: &mut Essentials, pos: BlockPos) {
    if let Some(s) = e.signs.remove(&key(pos)) {
        if s.lines[0] == "trade" {
            if let Ok((_, paid, left)) = stock(&s) {
                let owed = [(s.lines[2].clone(), left), (s.lines[1].clone(), paid)].into_iter().filter(|(_, n)| *n > 0);
                if let Err(err) = e.edit(&s.owner, |u| u.owed.extend(owed)) {
                    warn!("{err}");
                }
                if let Some(p) = e.player(&s.owner) {
                    hand_back(e, &p);
                }
            }
        }
        if let Err(err) = store::delete_sign(key(pos)) {
            warn!("{err}");
        }
    }
}

pub fn broken(e: &mut Essentials, p: &Player, pos: BlockPos) -> Outcome {
    if !is_ours(e, pos) {
        return Outcome::Allow;
    }
    let s = e.signs[&key(pos)].clone();
    if s.owner != p.uuid && !p.has_permission("essentials.signs.create") {
        p.send_action_bar("§cYou don't have permission to break this sign.");
        return Outcome::Cancel;
    }
    if s.lines[0] == "trade" && s.owner != p.uuid {
        p.send_message("§cOnly the owner can break a [Trade] sign.");
        return Outcome::Cancel;
    }
    forget(e, pos);
    Outcome::Allow
}

/// Give a player what their [Trade] signs still held when they went.
pub fn hand_back(e: &mut Essentials, p: &Player) {
    if e.online.get(&p.uuid).is_none_or(|s| s.user.owed.is_empty()) {
        return;
    }
    let Ok(owed) = e.edit(&p.uuid, |u| std::mem::take(&mut u.owed)) else { return };
    for (what, n) in owed {
        if Good::parse(&what).and_then(|g| g.give(e, p, n)).is_err() {
            let _ = e.edit(&p.uuid, |u| u.owed.push((what, n)));
        }
    }
    p.send_message("§6Returned remaining stock from your [Trade] sign.");
}

/// Something a sign takes or gives: money, or a number of an item.
enum Good {
    Money(i64),
    Item(ItemStack, u32),
}

impl Good {
    fn parse(line: &str) -> Res<Good> {
        let line = line.trim();
        if line.starts_with(['$', '€', '£']) {
            return parse_money(line).filter(|m| *m > 0).map(Good::Money).ok_or_else(|| format!("Invalid amount: \"{line}\".").into());
        }
        // `16 bread` or `bread 16`.
        let mut w: Vec<&str> = line.split_whitespace().collect();
        if w.len() == 2 && w[0].parse::<u32>().is_ok() {
            w.swap(0, 1);
        }
        let (s, n) = items::parse_words(&w, Some(1), false)?;
        Ok(Good::Item(s, n))
    }

    fn times(&self, n: u32) -> Good {
        match self {
            Good::Money(c) => Good::Money(c.saturating_mul(n as i64)),
            Good::Item(s, c) => Good::Item(s.clone(), c.saturating_mul(n)),
        }
    }

    fn shown(&self, e: &Essentials) -> String {
        match self {
            Good::Money(c) => e.money(*c),
            Good::Item(s, n) => format!("{n} {}", items::title(&s.id)),
        }
    }

    fn take(&self, e: &Essentials, p: &Player) -> Res {
        match self {
            Good::Money(c) => {
                if !store::add_money(&p.uuid, -c, 0, 0)? {
                    return Err(format!("You need {} to do that.", e.money(*c)).into());
                }
                Ok(())
            }
            Good::Item(s, n) => take_items(p, &s.id, *n),
        }
    }

    fn give(&self, e: &Essentials, p: &Player, times: u32) -> Res {
        match self.times(times) {
            Good::Money(c) => {
                if !e.pay_in(&p.uuid, c)? {
                    return Err("You have reached the maximum balance.".into());
                }
                Ok(())
            }
            Good::Item(s, n) => Ok(kits::give(p, &s, n)?),
        }
    }
}

/// Take plain, unworn items, all of them or none.
fn take_items(p: &Player, id: &str, n: u32) -> Res {
    let inv = server::inventory(p.id);
    let plain = |s: &ItemStack| s.id == id && s.damage == 0 && s.name.is_none() && s.lore.is_empty() && s.enchantments.is_empty() && s.components.is_none();
    let slots: Vec<(u8, ItemStack)> = inv.into_iter().enumerate().take(36).filter_map(|(i, s)| Some((i as u8, s.filter(|s| plain(s))?))).collect();
    if slots.iter().map(|(_, s)| s.count as u32).sum::<u32>() < n {
        return Err(format!("You need {n} {} to do that.", items::title(id)).into());
    }
    let mut left = n;
    for (i, s) in slots {
        let k = left.min(s.count as u32);
        if k == 0 {
            break;
        }
        left -= k;
        let rest = ItemStack { count: s.count - k as u8, ..s };
        server::set_slot(p.id, i, Some(&rest).filter(|r| r.count > 0))?;
    }
    Ok(())
}

/// A trade sign's stock: what it gives, how often it was paid for since the owner collected, and how often it
/// can still give.
/// Its lines are `trade`, the price, the goods, and `left:paid`.
fn stock(s: &Sign) -> Res<(Good, u32, u32)> {
    let (left, paid) = s.lines[3].split_once(':').unwrap_or(("0", "0"));
    let (left, paid): (u32, u32) = (left.parse().unwrap_or(0), paid.parse().unwrap_or(0));
    Ok((Good::parse(&s.lines[2])?, paid, left))
}

/// A player finished writing on a sign.
pub fn written(e: &mut Essentials, p: &Player, pos: BlockPos, front: bool, lines: Vec<String>) -> SignOutcome {
    // The back of a working sign, or one rewritten by someone else.
    if is_ours(e, pos) {
        let mine = e.signs[&key(pos)].owner == p.uuid || p.has_permission("essentials.signs.create");
        if !mine || !front {
            return SignOutcome::Cancel;
        }
        if e.signs[&key(pos)].lines[0] == "trade" {
            p.send_message("§cBreak the [Trade] sign to change it.");
            return SignOutcome::Cancel;
        }
        forget(e, pos);
    }
    if e.muted(&p.uuid).is_some() || e.jailed(&p.uuid) {
        return SignOutcome::Cancel;
    }
    let bare: Vec<String> = lines.iter().map(|l| plain(l).trim().to_string()).collect();
    let kind = bare.first().and_then(|l| l.strip_prefix('[')?.strip_suffix(']')).map(|k| k.to_lowercase());
    if let Some(kind) = kind.filter(|k| front && e.cfg.signs.enabled && KINDS.contains(&k.as_str())) {
        return match create(e, p, pos, &kind, bare) {
            Ok(shown) => SignOutcome::Rewrite(shown),
            Err(Fail::Say(m)) => {
                p.send_message(&format!("§c{m}"));
                SignOutcome::Cancel
            }
            Err(Fail::Usage) => SignOutcome::Cancel,
        };
    }
    let c = codes(p, "signs");
    SignOutcome::Rewrite(lines.iter().map(|l| color_with(&l.replace('§', ""), c)).collect())
}

fn create(e: &mut Essentials, p: &Player, pos: BlockPos, kind: &str, mut l: Vec<String>) -> Res<Vec<String>> {
    let ctx = Ctx::player(p);
    let trade = kind == "trade";
    if !ctx.may("signs.create") && !(trade && ctx.may("signs.trade")) {
        return Err("You don't have permission to create that sign.".into());
    }
    l.resize(4, String::new());
    let known = |ok: bool, what: &str| -> Res { if ok { Ok(()) } else { Err(format!("Line 2 must be {what}.").into()) } };
    match kind {
        "warp" => known(e.warps.contains_key(&l[1].to_lowercase()), "a valid warp name")?,
        "kit" => known(e.kits.contains_key(&l[1].to_lowercase()), "a valid kit name")?,
        "gamemode" => known(["survival", "creative", "adventure", "spectator"].contains(&l[1].to_lowercase().as_str()), "a valid game mode")?,
        "time" => known(["day", "night", "noon"].contains(&l[1].to_lowercase().as_str()), "day, noon, or night")?,
        "weather" => known(["sun", "rain", "storm"].contains(&l[1].to_lowercase().as_str()), "sun, rain, or storm")?,
        "enchant" => known(items::enchantment(l[1].split(':').next().unwrap_or("")).is_some(), "a valid enchantment (e.g. sharpness:2)")?,
        "repair" => known(["", "hand", "all"].contains(&l[1].to_lowercase().as_str()), "hand or all")?,
        "free" => {
            Good::parse(&l[1])?;
        }
        "buy" | "sell" => {
            // Lines 2 and 3: how much of what; line 4: the price.
            let goods = format!("{} {}", l[2], l[1]);
            Good::parse(&goods).map_err(|_| "Line 2 must be an amount, line 3 an item, and line 4 the price.")?;
            parse_money(&l[3]).filter(|m| *m > 0).ok_or("Line 4 must be a valid price.")?;
        }
        "trade" => {
            Good::parse(&l[1])?;
            let (goods, n) = trade_goods(&l[2])?;
            // The owner puts the stock in when the sign is made.
            goods.times(n).take(e, p)?;
            l[2] = l[2].split(':').next().unwrap_or("").trim().to_string();
            l[3] = format!("{n}:0");
        }
        _ => {}
    }
    // Signs that cost something say so on line 4 (buying and selling have their own way).
    let has_price = !matches!(kind, "buy" | "sell" | "trade" | "balance" | "info" | "mail" | "disposal" | "free") && !l[3].is_empty();
    if has_price {
        Good::parse(&l[3]).map_err(|_| "Line 4 must be a valid cost (e.g. $10 or 5 diamond).")?;
    }
    let shown_kind = items::title(kind);
    let mut shown = l.clone();
    shown[0] = format!("§1[{shown_kind}]");
    if trade {
        shown[3] = p.name.clone();
    }
    l[0] = kind.to_string();
    let s = Sign { owner: p.uuid.clone(), lines: l };
    store::set_sign(key(pos), &s)?;
    e.signs.insert(key(pos), s);
    p.send_message(&format!("§aCreated [{shown_kind}] sign."));
    Ok(shown)
}

/// `16 bread:5`: the goods of one trade, and how many trades there is stock for.
fn trade_goods(line: &str) -> Res<(Good, u32)> {
    let (goods, n) = line.split_once(':').ok_or("Line 2 must be the price; line 3 must be the item and stock count (e.g. 16 bread:5).")?;
    let n = n.trim().parse::<u32>().ok().filter(|n| (1..=1000).contains(n)).ok_or("Stock count after ':' must be between 1 and 1000.")?;
    Ok((Good::parse(goods)?, n))
}

pub fn used(e: &mut Essentials, p: &Player, pos: BlockPos) {
    let ctx = Ctx::player(p);
    if !ctx.may("signs.use") {
        p.send_action_bar("§cYou don't have permission to use this sign.");
        return;
    }
    if let Err(f) = run(e, &ctx, p, pos) {
        Essentials::fail(&ctx, f, "This sign is no longer valid.");
    }
}

fn run(e: &mut Essentials, ctx: &Ctx, p: &Player, pos: BlockPos) -> Res {
    let s = e.signs[&key(pos)].clone();
    let l = &s.lines;
    let arg = l[1].to_lowercase();
    let price = || -> Res<Option<Good>> { if l[3].is_empty() { Ok(None) } else { Good::parse(&l[3]).map(Some) } };
    // Pay first, and give it back if the rest goes wrong.
    let paid = |e: &mut Essentials, f: &mut dyn FnMut(&mut Essentials) -> Res| -> Res {
        let cost = price()?;
        if let Some(c) = &cost {
            c.take(e, p)?;
        }
        let r = f(e);
        if let (Err(_), Some(c)) = (&r, &cost) {
            c.give(e, p, 1)?;
        }
        r
    };
    match l[0].as_str() {
        "balance" => economy::balance(e, ctx, &[]),
        "mail" => crate::commands::messages::mail(e, ctx, &[]),
        "info" => {
            for x in &l[1..] {
                ctx.say(x);
            }
            Ok(())
        }
        "disposal" => screens::disposal(e, ctx, &[]),
        "workbench" => paid(e, &mut |e| screens::workbench(e, ctx, &[])),
        "anvil" => paid(e, &mut |e| screens::anvil(e, ctx, &[])),
        "grindstone" => paid(e, &mut |e| screens::grindstone(e, ctx, &[])),
        "cartography" => paid(e, &mut |e| screens::cartography(e, ctx, &[])),
        "loom" => paid(e, &mut |e| screens::loom(e, ctx, &[])),
        "smithing" => paid(e, &mut |e| screens::smithing(e, ctx, &[])),
        "stonecutter" => paid(e, &mut |e| screens::stonecutter(e, ctx, &[])),
        "free" => {
            let Good::Item(s, n) = Good::parse(&l[1])? else { return Err(Fail::Usage) };
            Ok(kits::give(p, &s, n)?)
        }
        "warp" => paid(e, &mut |e| places::warp(e, ctx, &[arg.clone()])),
        "spawn" => paid(e, &mut |e| places::spawn(e, ctx, &[])),
        "randomteleport" => paid(e, &mut |e| e.go_random(p)),
        "kit" => paid(e, &mut |e| kits::take(e, p, &arg)),
        "heal" => paid(e, &mut |e| crate::commands::players::heal(e, ctx, &[])),
        "repair" => paid(e, &mut |e| {
            // The sign is the permission.
            if arg == "all" { crate::commands::items::repair_all(ctx, p) } else { crate::commands::items::repair(e, ctx, &[]) }
        }),
        "enchant" => paid(e, &mut |e| {
            let (name, level) = arg.split_once(':').unwrap_or((&arg, ""));
            let mut a = vec![name.to_string()];
            if !level.is_empty() {
                a.push(level.into());
            }
            crate::commands::items::enchant(e, ctx, &a)
        }),
        "gamemode" => paid(e, &mut |e| crate::commands::players::gm(e, ctx, &[arg.clone()])),
        "time" => paid(e, &mut |e| match arg.as_str() {
            "day" => crate::commands::worlds::day(e, ctx, &[]),
            "noon" => crate::commands::worlds::noon(e, ctx, &[]),
            _ => crate::commands::worlds::night(e, ctx, &[]),
        }),
        "weather" => paid(e, &mut |e| match arg.as_str() {
            "sun" => crate::commands::worlds::sun(e, ctx, &[]),
            "rain" => crate::commands::worlds::rain(e, ctx, &[]),
            _ => crate::commands::worlds::storm(e, ctx, &[]),
        }),
        way @ ("buy" | "sell") => {
            let goods = Good::parse(&format!("{} {}", l[2], l[1]))?;
            let money = Good::Money(parse_money(&l[3]).ok_or(Fail::Usage)?);
            let (from, to) = if way == "buy" { (&money, &goods) } else { (&goods, &money) };
            from.take(e, p)?;
            if let Err(f) = to.give(e, p, 1) {
                from.give(e, p, 1)?;
                return Err(f);
            }
            ctx.say(format!("§6{} §e{}§6 for §a{}§6.", if way == "buy" { "Bought" } else { "Sold" }, goods.shown(e), money.shown(e)));
            Ok(())
        }
        "trade" => {
            let (goods, paid, left) = stock(&s)?;
            let cost = Good::parse(&l[1])?;
            let owner = s.owner == p.uuid;
            let (left, paid) = if owner {
                if paid == 0 {
                    ctx.say(format!("§6No sales yet. Remaining stock: §e{}§6. Break the sign to reclaim it.", goods.times(left).shown(e)));
                    return Ok(());
                }
                cost.give(e, p, paid)?;
                ctx.say(format!("§6Collected §a{}§6. Remaining stock: §e{}§6.", cost.times(paid).shown(e), goods.times(left).shown(e)));
                (left, 0)
            } else {
                if left == 0 {
                    return Err("This trade sign is out of stock.".into());
                }
                cost.take(e, p)?;
                if let Err(f) = goods.give(e, p, 1) {
                    cost.give(e, p, 1)?;
                    return Err(f);
                }
                ctx.say(format!("§6Received §e{}§6 for §a{}§6.", goods.shown(e), cost.shown(e)));
                (left - 1, paid + 1)
            };
            let new = Sign { owner: s.owner.clone(), lines: vec![l[0].clone(), l[1].clone(), l[2].clone(), format!("{left}:{paid}")] };
            store::set_sign(key(pos), &new)?;
            e.signs.insert(key(pos), new);
            Ok(())
        }
        _ => Err(Fail::Usage),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goods() {
        let g = |s| match Good::parse(s) {
            Ok(Good::Money(c)) => format!("${c}"),
            Ok(Good::Item(s, n)) => format!("{n} {}", s.id),
            Err(_) => "no".into(),
        };
        assert_eq!(g("$1.50"), "$150");
        assert_eq!(g("16 bread"), "16 minecraft:bread");
        assert_eq!(g("bread 16"), "16 minecraft:bread");
        assert_eq!(g("diamond"), "1 minecraft:diamond");
        assert_eq!((g("$0"), g("$-5"), g("0 bread"), g("")), ("no".into(), "no".into(), "no".into(), "no".into()));
        assert!(trade_goods("16 bread:5").is_ok_and(|(_, n)| n == 5));
        assert!(trade_goods("16 bread").is_err() && trade_goods("16 bread:0").is_err());
    }
}
