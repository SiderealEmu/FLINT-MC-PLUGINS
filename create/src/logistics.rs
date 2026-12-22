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

use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

pub const STOCK_LINK: &str = "create:stock_link";
pub const STOCK_TICKER: &str = "create:stock_ticker";
pub const REQUESTER: &str = "create:redstone_requester";
const NET_KEY: &str = "create_network";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Link,
    Ticker,
    Requester,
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
    };
    save_thing(k, "linked", format!("{w}|{}|{}|{}", l.net, l.address.replace('|', ""), order.join(",")));
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let f: Vec<&str> = data.splitn(4, '|').collect();
    if f.len() < 4 {
        return;
    }
    let what = match f[0] {
        "ticker" => What::Ticker,
        "requester" => What::Requester,
        _ => What::Link,
    };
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
            let stock = summary(c, l.net);
            let mut m = ItemMenu::new("Stock Ticker", 6);
            let mut shown = Vec::new();
            for (i, (s, n)) in stock.iter().take(45).enumerate() {
                let mut show = s.clone();
                show.count = (*n).min(64) as u8;
                show.lore.push(format!("§7In stock: §f{n}"));
                show.lore.push("§8Click to order (amount below)".into());
                m = m.item(i as u32, show);
                shown.push(s.clone());
            }
            for (i, a) in AMOUNTS.iter().enumerate() {
                m = m.item(45 + i as u32, amount_button(*a, *a == 0));
            }
            if let Ok(id) = server::show_menu(player.id, &m) {
                c.ticker_menus.insert(id, (*k, shown));
                c.ticker_amounts.insert(id, 0);
            }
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
        What::Link => false,
    }
}

/// The amounts a ticker's screen offers to order (0: a stack of the item).
const AMOUNTS: [u32; 6] = [1, 8, 16, 0, 256, 576];

fn amount_button(a: u32, picked: bool) -> ItemStack {
    let mut b = ItemStack::new(if picked { "minecraft:lime_dye" } else { "minecraft:gray_dye" }, if a == 0 { 1 } else { a.min(64) as u8 });
    b.name = Some(format!("{}Order {}", if picked { "§a" } else { "§7" }, if a == 0 { "a stack".to_string() } else { a.to_string() }));
    b
}

/// A click on a ticker's list orders the amount picked in its bottom row (a stack at
/// first) of that item to the ticker's address; a click in the bottom row picks it.
pub fn menu_click(c: &mut Create, player: &Player, menu: u32, slot: u32) {
    let Some((k, shown)) = c.ticker_menus.get(&menu).cloned() else { return };
    if (45..45 + AMOUNTS.len() as u32).contains(&slot) {
        let pick = AMOUNTS[(slot - 45) as usize];
        c.ticker_amounts.insert(menu, pick);
        for (i, a) in AMOUNTS.iter().enumerate() {
            server::set_menu_item(player.id, 45 + i as u32, Some(&amount_button(*a, *a == pick)));
        }
        return;
    }
    if slot >= 45 {
        return;
    }
    let Some(want) = shown.get(slot as usize) else { return };
    let Some(net) = c.linked.get(&k).map(|l| l.net) else { return };
    let addr = address(c, &k);
    let n = match c.ticker_amounts.get(&menu).copied().unwrap_or(0) {
        0 => 64.min(crate::inv::max_stack(&want.id)),
        a => a,
    };
    let missing = request(c, net, want, n, &addr);
    player.send_action_bar(&format!(
        "§6Stock Ticker§7: ordered §f{} {}§7 to §f{}",
        n - missing,
        want.id.trim_start_matches("minecraft:"),
        if addr.is_empty() { "nowhere" } else { &addr }
    ));
    server::close_menu(player.id);
}

/// Requesters send their order when redstone first reaches them.
pub fn tick(c: &mut Create) {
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
