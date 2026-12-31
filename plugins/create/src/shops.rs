//! Table cloths and shops (`TableClothBlockEntity`, Create 6).
//!
//! Table cloths come in the sixteen dye colours and andesite, brass and copper. One can be
//! made a shop counter: sneaking with an item on it sets what it sells (as many as held),
//! and then sneaking with another item sets the price (as many as held); sneaking with an
//! empty hand clears it. Only whoever set it up can change it. `/create shop x y z
//! <item>*<n> <price>*<n>` does the same for operators.
//!
//! Anyone using the cloth with an empty hand (or a shopping list) puts the offer on their
//! shopping list; handing the list to the stock keeper (a mob seated by the ticker), or
//! using it on the ticker, pays for everything on it and sends the order.
//! Anyone using the cloth while holding the price buys: the stock ticker nearest the cloth
//! (within 16 blocks) must have that much in its network's stock. The payment goes into a
//! container next to the ticker (or drops there), and the goods are packed and sent to the
//! ticker's address, as Create's stock keeper sends a customer's order.

use flint_plugin::prelude::*;

use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

const RANGE: i32 = 16;
pub const METALS: [&str; 3] = ["andesite", "brass", "copper"];

#[derive(Clone, Debug, Default)]
pub struct Shop {
    pub owner: String,
    pub item: String,
    pub count: u32,
    pub price: String,
    pub cost: u32,
}

pub fn is_cloth(id: &str) -> bool {
    id.starts_with("create:") && id.ends_with("_table_cloth")
}

fn save(c: &Create, k: &Key) {
    let Some(s) = c.shops.get(k) else { return };
    save_thing(k, "shop", format!("{}|{}|{}|{}|{}", s.owner.replace('|', ""), s.item, s.count, s.price, s.cost));
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let f: Vec<&str> = data.split('|').collect();
    let n = |i: usize| f.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
    let t = |i: usize| f.get(i).map(|v| v.to_string()).unwrap_or_default();
    c.shops.insert(k, Shop { owner: t(0), item: t(1), count: n(2), price: t(3), cost: n(4) });
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    if is_cloth(world::id(old)) && !is_cloth(world::id(new)) {
        let k = state::key(&pos);
        if c.shops.remove(&k).is_some() {
            delete_thing(&k);
        }
    }
}

fn name(id: &str) -> String {
    id.trim_start_matches("minecraft:").trim_start_matches("create:").replace('_', " ")
}

fn ticker_near(c: &Create, k: &Key) -> Option<Key> {
    c.linked
        .iter()
        .filter(|(t, l)| l.what == crate::logistics::What::Ticker && t.0 == k.0)
        .filter(|(t, _)| (t.1.x - k.1.x).abs() <= RANGE && (t.1.y - k.1.y).abs() <= RANGE && (t.1.z - k.1.z).abs() <= RANGE)
        .min_by_key(|(t, _)| (t.1.x - k.1.x).pow(2) + (t.1.y - k.1.y).pow(2) + (t.1.z - k.1.z).pow(2))
        .map(|(t, _)| *t)
}

pub fn set(c: &mut Create, k: &Key, owner: &str, item: &str, count: u32, price: &str, cost: u32) {
    let norm = |id: &str| if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
    c.shops.insert(*k, Shop { owner: owner.to_string(), item: norm(item), count: count.max(1), price: norm(price), cost: cost.max(1) });
    save(c, k);
}

/// Using a table cloth: shopkeepers set it up sneaking; anyone else buys from it.
pub fn interact(c: &mut Create, player: &Player, k: Key, held: Option<&ItemStack>) -> bool {
    if !is_cloth(world::id(&server::get_block(state::block_pos(&k)))) {
        return false;
    }
    let shop = c.shops.get(&k).cloned();
    if player.sneaking {
        if shop.as_ref().is_some_and(|s| !s.owner.is_empty() && s.owner != player.name) {
            player.send_action_bar("§6Shop§7: §conly the shop owner can edit this");
            return true;
        }
        let mut s = shop.unwrap_or_default();
        s.owner = player.name.clone();
        match held {
            None => {
                c.shops.remove(&k);
                delete_thing(&k);
                player.send_action_bar("§6Shop§7: cleared");
                return true;
            }
            Some(h) => {
                let id = crate::assembly::id_of(h);
                if s.item.is_empty() || s.item == id {
                    s.item = id;
                    s.count = h.count as u32;
                } else {
                    s.price = id;
                    s.cost = h.count as u32;
                }
            }
        }
        let ready = !s.item.is_empty() && !s.price.is_empty();
        c.shops.insert(k, s);
        save(c, &k);
        if ready {
            crate::advancements::award(c, &player.name, "table_cloth_shop");
        }
        player.send_action_bar(&describe(c, &k).unwrap_or_default());
        return true;
    }
    let Some(s) = shop.filter(|s| !s.item.is_empty() && !s.price.is_empty()) else { return false };
    // An empty hand, or the list itself, puts the offer on the player's shopping list
    // (`ShoppingListItem`); the stock keeper takes the payment when the list is handed in.
    if held.is_none_or(|h| h.id == LIST) {
        add_to_list(c, player, &k, &s);
        return true;
    }
    match buy(c, player, &k, 1) {
        Ok(m) | Err(m) => player.send_action_bar(&m),
    }
    true
}

/// Buys an offer `times` over: the stock must be there, and the price comes out of the
/// player's inventory. What it says to the player.
fn buy(c: &mut Create, player: &Player, k: &Key, times: u32) -> Result<String, String> {
    let s = c.shops.get(k).cloned().filter(|s| !s.item.is_empty() && !s.price.is_empty()).ok_or("§6Shop§7: §cthis shop is no longer active")?;
    let t = ticker_near(c, k).ok_or("§6Shop§7: §cno stock ticker nearby")?;
    let (count, cost) = (s.count * times, s.cost * times);
    let net = c.linked.get(&t).map(|l| l.net).unwrap_or(0);
    let stock: u32 = crate::logistics::summary(c, net).iter().filter(|(st, _)| crate::assembly::id_of(st) == s.item).map(|(_, n)| *n).sum();
    if stock < count {
        return Err(format!("§6Shop§7: §cout of {}", name(&s.item)));
    }
    if player.game_mode != GameMode::Creative && !take(player, &s.price, cost) {
        return Err(format!("§6Shop§7: §ccosts {} {}", cost, name(&s.price)));
    }
    // The payment goes to the shopkeeper's side of the counter.
    let mut left = cost;
    for d in Dir::ALL {
        if left == 0 {
            break;
        }
        let n = (t.0, t.1.offset(d));
        if server::container(state::block_pos(&n)).is_some() {
            left = crate::inv::insert(c, &n, &s.price, left, false);
        }
    }
    while left > 0 {
        let n = left.min(64);
        let _ = server::drop_item(&crate::assembly::stack(&s.price, n as u8), state::block_pos(&t).center());
        left -= n;
    }
    let addr = crate::logistics::address(c, &t);
    let missing = crate::logistics::request(c, net, &crate::assembly::stack(&s.item, 1), count, &addr);
    server::play_sound("minecraft:entity.villager.yes", state::block_pos(k).center(), 1.0, 1.0, None);
    Ok(format!("§6Shop§7: bought §f{} {}§7, sent to §f{}", count - missing, name(&s.item), if addr.is_empty() { "the counter" } else { &addr }))
}

/// Takes `n` of an item out of a player's inventory, or nothing when there are not as many.
fn take(player: &Player, id: &str, n: u32) -> bool {
    let inv = server::inventory(player.id);
    let slots: Vec<(u8, ItemStack)> = inv.iter().enumerate().take(36).filter_map(|(i, x)| x.clone().filter(|x| crate::assembly::id_of(x) == id).map(|x| (i as u8, x))).collect();
    if slots.iter().map(|(_, x)| x.count as u32).sum::<u32>() < n {
        return false;
    }
    let mut left = n;
    for (i, mut x) in slots {
        if left == 0 {
            break;
        }
        let t = left.min(x.count as u32);
        x.count -= t as u8;
        left -= t;
        let _ = server::set_slot(player.id, i, if x.count == 0 { None } else { Some(&x) });
    }
    true
}

// ---------------------------------------------------------------- shopping lists

pub const LIST: &str = "create:shopping_list";
const LIST_KEY: &str = "create_shop_list";

/// The offers on a list: each shop's place and how many times it is bought.
fn entries(s: &ItemStack) -> Vec<(Key, u32)> {
    let Some(c) = s.components.as_deref() else { return Vec::new() };
    let Some(at) = c.find(LIST_KEY) else { return Vec::new() };
    let body: String = c[at + LIST_KEY.len()..].trim_start_matches([':', ' ', '"']).chars().take_while(|ch| *ch != '"').collect();
    body.split(';')
        .filter_map(|e| {
            let (pos, n) = e.split_once('*')?;
            let v: Vec<i32> = pos.split(',').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 4).then(|| ((v[0] as u8, crate::kinetics::Pos::new(v[1], v[2], v[3])), n.parse().unwrap_or(1)))
        })
        .collect()
}

fn list_stack(c: &Create, list: &[(Key, u32)]) -> ItemStack {
    let body: Vec<String> = list.iter().map(|(k, n)| format!("{},{},{},{}*{n}", k.0, k.1.x, k.1.y, k.1.z)).collect();
    let mut st = ItemStack::new(LIST, 1).components(&format!("{{\"minecraft:custom_data\":{{{LIST_KEY}:\"{}\"}}}}", body.join(";")));
    for (k, n) in list {
        if let Some(s) = c.shops.get(k) {
            st = st.lore(&format!("§7{} {} §8for §7{} {}", s.count * n, name(&s.item), s.cost * n, name(&s.price)));
        }
    }
    st
}

fn add_to_list(c: &Create, player: &Player, k: &Key, s: &Shop) {
    let inv = server::inventory(player.id);
    let found = inv.iter().enumerate().take(36).find_map(|(i, x)| x.clone().filter(|x| x.id == LIST).map(|x| (i as u8, x)));
    let mut list = found.as_ref().map(|(_, x)| entries(x)).unwrap_or_default();
    match list.iter_mut().find(|(e, _)| e == k) {
        Some((_, n)) => *n += 1,
        None => list.push((*k, 1)),
    }
    let st = list_stack(c, &list);
    match found {
        Some((i, _)) => {
            let _ = server::set_slot(player.id, i, Some(&st));
        }
        None => {
            let _ = player.give_stack(&st);
        }
    }
    let n = list.iter().find(|(e, _)| e == k).map(|(_, n)| *n).unwrap_or(1);
    server::play_sound("minecraft:item.book.page_turn", player.location, 1.0, 1.0, Some(player.id));
    player.send_action_bar(&format!("§6Shopping list§7: §f{} {} §7(x{n})", s.count, name(&s.item)));
}

/// Handing a shopping list to a stock keeper, or using it on the stock ticker: every offer
/// on it from a shop of this ticker is bought, and the list is used up. Offers it cannot
/// pay for or that are out of stock stay on the list.
pub fn checkout(c: &mut Create, player: &Player, ticker: &Key) -> bool {
    let inv = server::inventory(player.id);
    let Some((slot, held)) = inv.iter().enumerate().take(9).find_map(|(i, x)| x.clone().filter(|x| x.id == LIST).map(|x| (i as u8, x))) else { return false };
    let mut left = Vec::new();
    let mut said = Vec::new();
    for (k, n) in entries(&held) {
        if ticker_near(c, &k) != Some(*ticker) {
            left.push((k, n));
            continue;
        }
        match buy(c, player, &k, n) {
            Ok(m) => said.push(m),
            Err(m) => {
                said.push(m);
                left.push((k, n));
            }
        }
    }
    let rest = (!left.is_empty()).then(|| list_stack(c, &left));
    let _ = server::set_slot(player.id, slot, rest.as_ref());
    if left.len() < entries(&held).len() {
        crate::advancements::award(c, &player.name, "stock_ticker");
    }
    if said.is_empty() {
        player.send_action_bar("§6Stock keeper§7: §cnothing on the list is sold here");
    } else {
        for m in said {
            player.send_message(&m);
        }
    }
    true
}

/// The stock ticker a seated stock keeper works at: a mob sitting on a seat next to one.
pub fn keeper_ticker(c: &Create, mob: i32) -> Option<Key> {
    let (seat, _) = c.seats.iter().find(|(_, s)| s.ridden.is_some_and(|r| server::passengers(r).contains(&mob)))?;
    c.linked
        .iter()
        .filter(|(t, l)| l.what == crate::logistics::What::Ticker && t.0 == seat.0)
        .find(|(t, _)| (t.1.x - seat.1.x).abs() <= 2 && (t.1.y - seat.1.y).abs() <= 1 && (t.1.z - seat.1.z).abs() <= 2)
        .map(|(t, _)| *t)
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let s = c.shops.get(k)?;
    let sells = if s.item.is_empty() { "nothing".to_string() } else { format!("{} {}", s.count, name(&s.item)) };
    let price = if s.price.is_empty() { "no price yet".to_string() } else { format!("for {} {}", s.cost, name(&s.price)) };
    Some(format!("§6Shop§7: sells §f{sells} §7{price} §7| keeper §f{}", s.owner))
}
