//! Table cloths and shops (`TableClothBlockEntity`, Create 6).
//!
//! Table cloths come in the sixteen dye colours and andesite, brass and copper. One can be
//! made a shop counter: sneaking with an item on it sets what it sells (as many as held),
//! and then sneaking with another item sets the price (as many as held); sneaking with an
//! empty hand clears it. Only whoever set it up can change it. `/create shop x y z
//! <item>*<n> <price>*<n>` does the same for operators.
//!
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
            player.send_action_bar("§6Shop§7: §conly its keeper can change this");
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
        c.shops.insert(k, s);
        save(c, &k);
        player.send_action_bar(&describe(c, &k).unwrap_or_default());
        return true;
    }
    let Some(s) = shop.filter(|s| !s.item.is_empty() && !s.price.is_empty()) else { return false };
    let Some(t) = ticker_near(c, &k) else {
        player.send_action_bar("§6Shop§7: §cno stock ticker near");
        return true;
    };
    let net = c.linked.get(&t).map(|l| l.net).unwrap_or(0);
    let stock: u32 = crate::logistics::summary(c, net).iter().filter(|(st, _)| crate::assembly::id_of(st) == s.item).map(|(_, n)| *n).sum();
    if stock < s.count {
        player.send_action_bar("§6Shop§7: §cout of stock");
        return true;
    }
    // The price, from the hand.
    let inv = server::inventory(player.id);
    let slot = (0..9u8).find(|i| inv.get(*i as usize).and_then(|x| x.as_ref()).is_some_and(|x| crate::assembly::id_of(x) == s.price && x.count as u32 >= s.cost));
    let creative = player.game_mode == GameMode::Creative;
    let Some(slot) = slot.or(if creative { Some(255) } else { None }) else {
        player.send_action_bar(&format!("§6Shop§7: §ccosts {} {}", s.cost, name(&s.price)));
        return true;
    };
    if slot != 255 {
        let mut rest = inv[slot as usize].clone().unwrap();
        rest.count -= s.cost as u8;
        let _ = server::set_slot(player.id, slot, if rest.count == 0 { None } else { Some(&rest) });
    }
    // The payment goes to the shopkeeper's side of the counter.
    let mut left = s.cost;
    for d in Dir::ALL {
        if left == 0 {
            break;
        }
        let n = (t.0, t.1.offset(d));
        if server::container(state::block_pos(&n)).is_some() {
            left = crate::inv::insert(c, &n, &s.price, left, false);
        }
    }
    if left > 0 {
        let _ = server::drop_item(&crate::assembly::stack(&s.price, left as u8), state::block_pos(&t).center());
    }
    let addr = crate::logistics::address(c, &t);
    let missing = crate::logistics::request(c, net, &crate::assembly::stack(&s.item, 1), s.count, &addr);
    server::play_sound("minecraft:entity.villager.yes", state::block_pos(&k).center(), 1.0, 1.0, None);
    player.send_action_bar(&format!("§6Shop§7: bought §f{} {}§7, sent to §f{}", s.count - missing, name(&s.item), if addr.is_empty() { "the counter" } else { &addr }));
    true
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let s = c.shops.get(k)?;
    let sells = if s.item.is_empty() { "nothing".to_string() } else { format!("{} {}", s.count, name(&s.item)) };
    let price = if s.price.is_empty() { "no price yet".to_string() } else { format!("for {} {}", s.cost, name(&s.price)) };
    Some(format!("§6Shop§7: sells §f{sells} §7{price} §7| keeper §f{}", s.owner))
}
