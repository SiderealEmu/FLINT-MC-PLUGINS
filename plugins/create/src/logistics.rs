//! Logistics networks (`LogisticallyLinkedBehaviour`): stock links on packagers, stock
//! tickers and redstone requesters share a network. A ticker lists what the containers
//! behind the network's packagers hold, and asks for items; a requester asks for its
//! order on a redstone pulse. Either way the packagers that have the items pack them,
//! addressed to the ticker's or requester's address (from a sign on it, or set by an
//! operator), and send them out like any other package.
//!
//! A network lives in the items: a stock link, ticker or requester item used on a placed
//! stock link is tuned to its network, and one put down untuned starts a new network.

use std::collections::HashMap;

use flint_plugin::prelude::*;
use panels::{Body, Card, Panel, Press, Tone};

use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

pub const STOCK_LINK: &str = "create:stock_link";
pub const STOCK_TICKER: &str = "create:stock_ticker";
pub const REQUESTER: &str = "create:redstone_requester";
pub const GAUGE: &str = "create:factory_gauge";
/// `FactoryPanelBehaviour.PROMISE_TIMEOUT`-like: how long a gauge counts what it ordered
/// as on the way.
const PROMISE_TICKS: u64 = 20 * 30;

/// A factory gauge (`FactoryPanelBehaviour`): keeps `target` of `item` in the container
/// of the packager it is on. Low, it orders the item from its network (restocking), or,
/// given a recipe (the requester's `order` field: what one craft takes), what one craft
/// takes for as many crafts as make up the shortfall, `per` made by each.
#[derive(Clone, Debug, Default)]
pub struct Gauge {
    pub item: String,
    pub target: u32,
    pub per: u32,
    pub promised: u32,
    pub until: u64,
}
const NET_KEY: &str = "create_network";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Link,
    Ticker,
    Requester,
    Gauge,
}

#[derive(Clone, Debug)]
pub struct Linked {
    pub what: What,
    pub net: u32,
    pub address: String,
    /// A requester's order.
    pub order: Vec<(String, u32)>,
    pub powered: bool,
}

fn what_of(id: &str) -> Option<What> {
    match world::id(id) {
        STOCK_LINK => Some(What::Link),
        STOCK_TICKER => Some(What::Ticker),
        REQUESTER => Some(What::Requester),
        GAUGE => Some(What::Gauge),
        _ => None,
    }
}

/// The network an item is tuned to.
pub fn net_of(s: &ItemStack) -> Option<u32> {
    let c = s.components.as_deref()?;
    let at = c.find(NET_KEY)? + NET_KEY.len();
    let digits: String = c[at..].trim_start_matches([':', ' ', '"']).chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn tuned(id: &str, net: u32) -> ItemStack {
    ItemStack::new(id, 1).components(&format!("{{\"minecraft:custom_data\":{{{NET_KEY}:{net}}}}}")).lore(&format!("§7Tuned to network §f#{net}"))
}

fn save(c: &Create, k: &Key) {
    let Some(l) = c.linked.get(k) else { return };
    let order: Vec<String> = l.order.iter().map(|(id, n)| format!("{id}*{n}")).collect();
    let w = match l.what {
        What::Link => "link",
        What::Ticker => "ticker",
        What::Requester => "requester",
        What::Gauge => "gauge",
    };
    let g = c.gauges.get(k).map(|g| format!("|{};{};{}", g.item, g.target, g.per)).unwrap_or_default();
    save_thing(k, "linked", format!("{w}|{}|{}|{}{g}", l.net, l.address.replace('|', ""), order.join(",")));
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let f: Vec<&str> = data.splitn(5, '|').collect();
    if f.len() < 4 {
        return;
    }
    let what = match f[0] {
        "ticker" => What::Ticker,
        "requester" => What::Requester,
        "gauge" => What::Gauge,
        _ => What::Link,
    };
    if let Some(g) = f.get(4) {
        let p: Vec<&str> = g.split(';').collect();
        let n = |i: usize| p.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
        c.gauges.insert(k, Gauge { item: p.first().unwrap_or(&"").to_string(), target: n(1), per: n(2).max(1), promised: 0, until: 0 });
    }
    let order = f[3]
        .split(',')
        .filter_map(|e| e.rsplit_once('*').and_then(|(id, n)| Some((id.to_string(), n.parse().ok()?))))
        .collect();
    c.linked.insert(k, Linked { what, net: f[1].parse().unwrap_or(0), address: f[2].to_string(), order, powered: false });
}

/// A linked block put down: the network of the item it came from, or a new one.
pub fn placed(c: &mut Create, player: &Player, pos: BlockPos, block: &str) {
    let Some(what) = what_of(block) else { return };
    let k = state::key(&pos);
    let net = player.held_item.as_ref().and_then(net_of).unwrap_or_else(|| new_net(c, &k));
    c.linked.insert(k, Linked { what, net, address: String::new(), order: Vec::new(), powered: false });
    save(c, &k);
    if what != What::Link || player.held_item.as_ref().and_then(net_of).is_some() {
        player.send_action_bar(&format!("§6Logistics§7: joined network §f#{net}"));
    } else {
        player.send_action_bar(&format!("§6Logistics§7: new network §f#{net}"));
    }
}

fn new_net(c: &Create, k: &Key) -> u32 {
    let mut n = ((k.1.x as i64 * 73_856_093) ^ (k.1.y as i64 * 19_349_663) ^ (k.1.z as i64 * 83_492_791) ^ c.tick as i64) as u32 % 1_000_000;
    while c.linked.values().any(|l| l.net == n) || n == 0 {
        n = n.wrapping_add(1) % 1_000_000;
    }
    n
}

/// Placed by a command: a new network of its own.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (was, is) = (what_of(old), what_of(new));
    if was.is_some() && is.is_none() {
        c.linked.remove(&k);
        c.gauges.remove(&k);
        delete_thing(&k);
    }
    if let (Some(w), false) = (is, c.linked.contains_key(&k)) {
        let net = new_net(c, &k);
        c.linked.insert(k, Linked { what: w, net, address: String::new(), order: Vec::new(), powered: false });
        save(c, &k);
    }
}

/// Using a linked item on a stock link tunes it to that network.
pub fn tune(c: &mut Create, player: &Player, held: &ItemStack, k: &Key) -> bool {
    if what_of(&held.id).is_none() {
        return false;
    }
    let Some(l) = c.linked.get(k).filter(|l| l.what == What::Link) else { return false };
    let net = l.net;
    let inv = server::inventory(player.id);
    let Some(slot) = (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == held.id && s.components == held.components)) else { return false };
    let mut t = tuned(&held.id, net);
    t.count = held.count;
    let _ = server::set_slot(player.id, slot, Some(&t));
    player.send_action_bar(&format!("§6Logistics§7: tuned to network §f#{net}"));
    true
}

/// The packagers a network's stock links sit on.
fn packagers(c: &Create, net: u32) -> Vec<Key> {
    let mut out = Vec::new();
    for (k, l) in &c.linked {
        if l.what != What::Link || l.net != net {
            continue;
        }
        for d in Dir::ALL {
            let n = (k.0, k.1.offset(d));
            if c.packagers.contains_key(&n) && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

fn container_of(packager: &Key) -> BlockPos {
    let s = server::get_block(state::block_pos(packager));
    let f = world::prop(&s, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
    state::block_pos(&(packager.0, packager.1.offset(f.opposite())))
}

/// Everything the network's containers hold, summed by kind (`InventorySummary`).
pub fn summary(c: &Create, net: u32) -> Vec<(ItemStack, u32)> {
    let mut out: Vec<(ItemStack, u32)> = Vec::new();
    for p in packagers(c, net) {
        for s in server::container(container_of(&p)).unwrap_or_default().into_iter().flatten() {
            if crate::packages::number(&s).is_some() {
                continue;
            }
            match out.iter_mut().find(|(o, _)| o.id == s.id && o.components == s.components && o.name == s.name) {
                Some((_, n)) => *n += s.count as u32,
                None => {
                    let mut one = s.clone();
                    one.count = 1;
                    out.push((one, s.count as u32));
                }
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.id.cmp(&b.0.id)));
    out
}

/// Sends `count` of an item to `address` from the network's packagers
/// (`LogisticsManager.broadcastPackageRequest`): what could not be found.
pub fn request(c: &mut Create, net: u32, want: &ItemStack, count: u32, address: &str) -> u32 {
    let mut sent: Vec<u32> = Vec::new();
    let left = request_into(c, net, want, count, address, &mut sent);
    // An order that took more than one package goes as the pieces of one order, for a
    // repackager to put back together.
    if sent.len() > 1 {
        crate::packages::fragment(&sent);
    }
    left
}

fn request_into(c: &mut Create, net: u32, want: &ItemStack, mut count: u32, address: &str, sent: &mut Vec<u32>) -> u32 {
    for p in packagers(c, net) {
        if count == 0 {
            break;
        }
        let pos = container_of(&p);
        let Some(slots) = server::container(pos) else { continue };
        let mut items: Vec<ItemStack> = Vec::new();
        for (i, s) in slots.iter().enumerate() {
            if count == 0 {
                break;
            }
            let Some(s) = s else { continue };
            if s.id != want.id || s.components != want.components || s.name != want.name {
                continue;
            }
            let take = (s.count as u32).min(count);
            let mut part = s.clone();
            part.count = take as u8;
            let mut rest = s.clone();
            rest.count -= take as u8;
            let _ = server::set_container_slot(pos, i as u32, if rest.count == 0 { None } else { Some(&rest) });
            count -= take;
            items.push(part);
            if items.len() == crate::packages::SLOTS {
                sent.push(send(c, &p, address, std::mem::take(&mut items)));
            }
        }
        if !items.is_empty() {
            sent.push(send(c, &p, address, items));
        }
    }
    count
}

fn send(c: &mut Create, packager: &Key, address: &str, items: Vec<ItemStack>) -> u32 {
    let n = crate::packages::make(address, items);
    let p = c.packagers.entry(*packager).or_default();
    if p.held.is_none() {
        p.held = Some(n);
    } else {
        p.queue.push(n);
    }
    crate::packages::save(c, packager);
    server::play_sound("minecraft:block.wool.place", state::block_pos(packager).center(), 1.0, 0.8, None);
    n
}

/// A ticker's or requester's address: a sign on it, else the one an operator gave it.
pub fn address(c: &Create, k: &Key) -> String {
    for d in Dir::ALL {
        let p = state::block_pos(&(k.0, k.1.offset(d)));
        if !world::id(&server::get_block(p)).ends_with("_sign") {
            continue;
        }
        if let Some(t) = server::block_data(p).map(|d| crate::packages::sign_text(&d)).filter(|t| !t.trim().is_empty()) {
            return t.trim().to_string();
        }
    }
    c.linked.get(k).map(|l| l.address.clone()).unwrap_or_default()
}

pub fn set_address(c: &mut Create, k: &Key, address: &str) -> bool {
    let Some(l) = c.linked.get_mut(k).filter(|l| l.what != What::Link) else { return false };
    l.address = address.to_string();
    save(c, k);
    true
}

/// Using a ticker opens its stock list; using a requester with an item adds that item to
/// its order (sneaking with an empty hand clears it).
pub fn interact(c: &mut Create, player: &Player, k: &Key, held: Option<&ItemStack>) -> bool {
    let Some(l) = c.linked.get(k).cloned() else { return false };
    match l.what {
        What::Ticker => {
            show_stock(c, player, k, 3, 0, String::new());
            true
        }
        What::Requester => {
            let Some(e) = c.linked.get_mut(k) else { return false };
            match held {
                Some(h) if what_of(&h.id).is_none() => {
                    let id = crate::assembly::id_of(h);
                    match e.order.iter_mut().find(|(o, _)| *o == id) {
                        Some((_, n)) => *n += h.count as u32,
                        None => e.order.push((id, h.count as u32)),
                    }
                }
                None if player.sneaking => e.order.clear(),
                _ => {}
            }
            let order: Vec<String> = e.order.iter().map(|(id, n)| format!("{} x{n}", id.trim_start_matches("minecraft:"))).collect();
            player.send_action_bar(&format!("§6Redstone Requester§7: {}", if order.is_empty() { "no order".into() } else { order.join(", ") }));
            save(c, k);
            true
        }
        What::Gauge => {
            let g = c.gauges.entry(*k).or_insert(Gauge { per: 1, ..Default::default() });
            match held {
                Some(h) if what_of(&h.id).is_none() => {
                    let id = crate::assembly::id_of(h);
                    if g.item == id {
                        g.target += if player.sneaking { 1 } else { h.count as u32 };
                    } else {
                        g.item = id;
                        g.target = h.count as u32;
                    }
                }
                None if player.sneaking => g.target = 0,
                _ => {}
            }
            let s = describe(c, k).unwrap_or_default();
            player.send_action_bar(&s);
            save(c, k);
            true
        }
        What::Link => false,
    }
}

/// The packager a gauge sits on.
fn gauge_packager(c: &Create, k: &Key) -> Option<Key> {
    Dir::ALL.into_iter().map(|d| (k.0, k.1.offset(d))).find(|n| c.packagers.contains_key(n))
}

fn gauge_have(c: &Create, k: &Key, item: &str) -> u32 {
    let Some(p) = gauge_packager(c, k) else { return 0 };
    server::container(container_of(&p)).unwrap_or_default().into_iter().flatten().filter(|s| crate::assembly::id_of(s) == item).map(|s| s.count as u32).sum()
}

/// Gauges top up what they watch.
fn gauges_tick(c: &mut Create) {
    let now = c.tick;
    let keys: Vec<Key> = c.gauges.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let Some(l) = c.linked.get(&k).cloned() else { continue };
        let Some(mut g) = c.gauges.get(&k).cloned() else { continue };
        if g.item.is_empty() || g.target == 0 {
            continue;
        }
        if g.promised > 0 && now >= g.until {
            g.promised = 0;
        }
        let have = gauge_have(c, &k, &g.item);
        if have + g.promised >= g.target {
            c.gauges.insert(k, g);
            continue;
        }
        let missing = g.target - have - g.promised;
        let mut addr = address(c, &k);
        if addr.is_empty() {
            addr = gauge_packager(c, &k).map(|p| crate::packages::address_of(c, &p)).unwrap_or_default();
        }
        let ordered = if l.order.is_empty() {
            let n = missing.min(64 * crate::packages::SLOTS as u32);
            n - request(c, l.net, &crate::assembly::stack(&g.item, 1), n, &addr)
        } else {
            let crafts = missing.div_ceil(g.per.max(1)).min(64);
            let mut ok = true;
            for (id, amt) in &l.order {
                if request(c, l.net, &crate::assembly::stack(id, 1), amt * crafts, &addr) > 0 {
                    ok = false;
                }
            }
            if ok { crafts * g.per.max(1) } else { 0 }
        };
        if ordered > 0 {
            crate::advancements::note(&k, "factory_gauge");
            g.promised += ordered;
            g.until = now + PROMISE_TICKS;
        }
        c.gauges.insert(k, g);
    }
}

/// `/create gauge <x> <y> <z> <item>*<target> [per <n>] [recipe <item>*<n>,...]`
pub fn set_gauge(c: &mut Create, k: &Key, args: &[String]) -> bool {
    if !c.linked.get(k).is_some_and(|l| l.what == What::Gauge) {
        return false;
    }
    let Some(first) = args.first() else { return false };
    let (id, n) = first.rsplit_once('*').unwrap_or((first, "1"));
    let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
    let g = c.gauges.entry(*k).or_insert(Gauge { per: 1, ..Default::default() });
    g.item = id;
    g.target = n.parse().unwrap_or(1);
    g.promised = 0;
    let mut i = 1;
    let mut recipe = None;
    while i + 1 < args.len() + 1 && i < args.len() {
        match args[i].as_str() {
            "per" => g.per = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(1).max(1),
            "recipe" => recipe = args.get(i + 1).cloned(),
            _ => {}
        }
        i += 2;
    }
    if let Some(r) = recipe {
        if let Some(l) = c.linked.get_mut(k) {
            l.order = r
                .split(',')
                .filter_map(|e| {
                    let (id, n) = e.rsplit_once('*').unwrap_or((e, "1"));
                    let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
                    Some((id, n.parse().ok()?))
                })
                .collect();
        }
    }
    save(c, k);
    true
}

/// The amounts a ticker's screen offers to order (0: a stack of the item).
const AMOUNTS: [u32; 6] = [1, 8, 16, 0, 256, 576];

/// The stock list of a ticker. `amount`: which of [`AMOUNTS`] a click orders. `row`: where the list is turned to.
fn show_stock(c: &mut Create, player: &Player, k: &Key, amount: usize, row: usize, said: String) {
    let Some(net) = c.linked.get(k).map(|l| l.net) else { return };
    let stock = summary(c, net);
    let rows = stock.iter().map(|(s, n)| {
        let name = s.name.clone().unwrap_or_else(|| crate::assembly::title(&s.id));
        s.lore.iter().fold(Card::new("flint_panels:tag", &name).item(&s.id).value(&format!("{n} in stock")), |c, l| c.about(l))
    });
    let to = address(c, k);
    let mut panel = Panel::new("Stock Ticker", if stock.is_empty() { Body::Text("Nothing in stock. Place a Packager with a Stock Link on a container to add its contents to the network.".into()) } else { Body::Rows(rows.collect()) });
    panel.note = if said.is_empty() { if to.is_empty() { "No destination address set".into() } else { format!("Click an item to send to {to}") } } else { said };
    panel.right = format!("Order {}", if AMOUNTS[amount] == 0 { "a stack".to_string() } else { AMOUNTS[amount].to_string() });
    let button = |icon: &str, name: &str, there: bool| Some(Card::new(icon, name).tone(if there { Tone::Gold } else { Tone::Dark }));
    panel.foot = vec![button("flint_panels:minus", "Less", amount > 0), button("flint_panels:plus", "More", amount + 1 < AMOUNTS.len())];
    match c.panels.show_at(player, panel, row) {
        Ok(()) => _ = c.screens.insert(player.id, crate::plugin::Open::Stock { ticker: *k, shown: stock.into_iter().map(|s| s.0).collect(), amount }),
        Err(e) => flint_plugin::warn!("the stock list cannot be shown: {e}"),
    }
}

/// A click on something in a ticker's list orders the amount picked below (a stack at
/// first) of that item to the ticker's address.
pub fn stock_pressed(c: &mut Create, player: &Player, k: Key, shown: &[ItemStack], amount: usize, press: Press) {
    let (amount, row, said) = match press {
        Press::Foot(0) => (amount.saturating_sub(1), 0, String::new()),
        Press::Foot(1) => ((amount + 1).min(AMOUNTS.len() - 1), 0, String::new()),
        Press::Card(row) => {
            let Some(want) = shown.get(row) else { return };
            let Some(net) = c.linked.get(&k).map(|l| l.net) else { return };
            let addr = address(c, &k);
            let n = match AMOUNTS[amount] {
                0 => 64.min(crate::inv::max_stack(&want.id)),
                a => a,
            };
            let missing = request(c, net, want, n, &addr);
            let said = if addr.is_empty() {
                format!("Ordered {} {} (no destination address)", n - missing, crate::assembly::title(&want.id))
            } else {
                format!("Ordered {} {} to {}", n - missing, crate::assembly::title(&want.id), addr)
            };
            player.send_action_bar(&format!("§6Stock Ticker§7: {said}"));
            (amount, row, said)
        }
        _ => return,
    };
    show_stock(c, player, &k, amount, row, said);
}

/// Requesters send their order when redstone first reaches them.
pub fn tick(c: &mut Create) {
    if c.tick % 20 == 7 {
        gauges_tick(c);
    }
    let keys: Vec<Key> = c.linked.iter().filter(|(_, l)| l.what == What::Requester).map(|(k, _)| *k).collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let powered = server::redstone_power(state::block_pos(&k)) > 0;
        let Some(l) = c.linked.get_mut(&k) else { continue };
        let rising = powered && !l.powered;
        l.powered = powered;
        if rising {
            let (net, order) = (l.net, l.order.clone());
            let addr = address(c, &k);
            for (id, n) in order {
                let want = crate::assembly::stack(&id, 1);
                request(c, net, &want, n, &addr);
            }
        }
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let l = c.linked.get(k)?;
    Some(match l.what {
        What::Link => format!("§6Stock Link§7: network §f#{} §7| §f{} §7packager(s)", l.net, packagers(c, l.net).len()),
        What::Ticker => format!("§6Stock Ticker§7: network §f#{} §7| §f{} §7kinds in stock | address §f{}", l.net, summary(c, l.net).len(), address(c, k)),
        What::Requester => {
            let order: Vec<String> = l.order.iter().map(|(id, n)| format!("{} x{n}", id.trim_start_matches("minecraft:"))).collect();
            format!("§6Redstone Requester§7: network §f#{} §7| order §f{} §7| address §f{}", l.net, if order.is_empty() { "none".into() } else { order.join(", ") }, address(c, k))
        }
        What::Gauge => {
            let g = c.gauges.get(k).cloned().unwrap_or_default();
            let recipe: Vec<String> = l.order.iter().map(|(id, n)| format!("{} x{n}", id.trim_start_matches("minecraft:"))).collect();
            format!(
                "§6Factory Gauge§7: {} §f{}§7/§f{} §7| network §f#{} §7| {}{}",
                if g.item.is_empty() { "nothing".to_string() } else { g.item.trim_start_matches("minecraft:").to_string() },
                gauge_have(c, k, &g.item),
                g.target,
                l.net,
                if recipe.is_empty() { "restocking".to_string() } else { format!("recipe §f{}§7 makes §f{}", recipe.join(", "), g.per) },
                if g.promised > 0 { format!(" §7| §f{}§7 on the way", g.promised) } else { String::new() }
            )
        }
    })
}

/// `/create network <x> <y> <z> <net>`: puts a linked block on a network, for operators.
pub fn set_net(c: &mut Create, k: &Key, net: u32) -> bool {
    let Some(l) = c.linked.get_mut(k) else { return false };
    l.net = net;
    save(c, k);
    true
}

/// `/create requester <x> <y> <z> <item>*<count>,...`
pub fn set_order(c: &mut Create, k: &Key, order: &str) -> bool {
    let Some(l) = c.linked.get_mut(k).filter(|l| l.what == What::Requester) else { return false };
    l.order = order
        .split(',')
        .filter_map(|e| {
            let (id, n) = e.rsplit_once('*').unwrap_or((e, "1"));
            let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
            Some((id, n.parse().ok()?))
        })
        .collect();
    save(c, k);
    true
}

#[allow(dead_code)]
fn _unused(_: HashMap<u8, u8>) {}
