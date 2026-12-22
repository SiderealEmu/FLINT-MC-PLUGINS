//! Packages and the packager (`PackageItem`, `PackagerBlockEntity`).
//!
//! A package holds up to nine stacks and an address. In the world it is a
//! `create:cardboard_package` with a number in its custom data; the contents and address
//! are kept in the plugin's database under that number, so stacks keep their names,
//! enchantments and data. Inside the port's own machinery (belts, chutes, funnels) a
//! package travels as the id `create:cardboard_package@<number>`.
//!
//! A packager faces away from the container behind it. A redstone pulse packs what the
//! container holds into one package, addressed by a sign on the packager; the package
//! goes into whatever is in front (a belt, depot, chute or container) or waits to be taken
//! out. A package put into a packager is unpacked into the container behind it.

use std::cell::RefCell;
use std::collections::HashMap;

use flint_plugin::prelude::*;

use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

pub const PACKAGE: &str = "create:cardboard_package";
pub const PACKAGER: &str = "create:packager";
/// The repackager (`RepackagerBlockEntity`): passes single packages on readdressed, and
/// puts the pieces of a split order back together once they have all arrived.
pub const REPACKAGER: &str = "create:repackager";
pub const PACKAGE_FILTER: &str = "create:package_filter";
const MARK: &str = "create:cardboard_package@";
const KEY: &str = "create_package";
const ADDRESS_KEY: &str = "create_address";
/// `PackageItem.SLOTS`
pub const SLOTS: usize = 9;
/// `PackagerBlockEntity`: a button's pulse sends one package, not one per tick.
const COOLDOWN: u32 = 40;

#[derive(Clone, Debug, Default)]
pub struct Package {
    pub address: String,
    pub items: Vec<ItemStack>,
}

thread_local! {
    static CACHE: RefCell<HashMap<u32, Package>> = RefCell::new(HashMap::new());
}

pub fn init() -> Result<(), String> {
    db::batch(
        "CREATE TABLE IF NOT EXISTS packages (id INTEGER PRIMARY KEY, address TEXT NOT NULL, items TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS fragments (id INTEGER PRIMARY KEY, ord INTEGER NOT NULL, idx INTEGER NOT NULL, last INTEGER NOT NULL)",
    )
}

/// Marks packages as the pieces of one order (`PackageItem.setOrder`): the order's number.
pub fn fragment(pieces: &[u32]) -> u32 {
    let ord = db::query_value("SELECT COALESCE(MAX(ord), 0) + 1 FROM fragments", &[]).ok().flatten().and_then(|v| v.as_i64()).unwrap_or(1);
    for (i, n) in pieces.iter().enumerate() {
        let last = (i + 1 == pieces.len()) as i64;
        let _ = db::execute("INSERT OR REPLACE INTO fragments (id, ord, idx, last) VALUES (?, ?, ?, ?)", &[(*n as i64).into(), ord.into(), (i as i64).into(), last.into()]);
    }
    ord as u32
}

/// Which order a package is a piece of, which piece, and whether it is the last.
pub fn fragment_of(n: u32) -> Option<(u32, u32, bool)> {
    let rows = db::query("SELECT ord, idx, last FROM fragments WHERE id = ?", &[(n as i64).into()]).ok()?;
    let r = rows.rows.first()?;
    Some((r.first()?.as_i64()? as u32, r.get(1)?.as_i64()? as u32, r.get(2)?.as_i64()? == 1))
}

fn esc(s: &str) -> String {
    s.replace(['\u{1d}', '\u{1e}', '\u{1f}'], "")
}

fn encode_stack(s: &ItemStack) -> String {
    let ench: Vec<String> = s.enchantments.iter().map(|e| format!("{}={}", e.id, e.level)).collect();
    [
        esc(&s.id),
        s.count.to_string(),
        s.name.as_deref().map(esc).unwrap_or_default(),
        s.lore.iter().map(|l| esc(l)).collect::<Vec<_>>().join("\u{1d}"),
        ench.join(","),
        s.damage.to_string(),
        s.components.as_deref().map(esc).unwrap_or_default(),
    ]
    .join("\u{1f}")
}

fn decode_stack(t: &str) -> Option<ItemStack> {
    let f: Vec<&str> = t.split('\u{1f}').collect();
    if f.len() < 7 {
        return None;
    }
    let mut s = ItemStack::new(f[0], f[1].parse().ok()?);
    if !f[2].is_empty() {
        s.name = Some(f[2].to_string());
    }
    s.lore = if f[3].is_empty() { Vec::new() } else { f[3].split('\u{1d}').map(str::to_string).collect() };
    s.enchantments = f[4]
        .split(',')
        .filter_map(|e| e.split_once('=').and_then(|(id, l)| Some(Enchantment { id: id.to_string(), level: l.parse().ok()? })))
        .collect();
    s.damage = f[5].parse().unwrap_or(0);
    if !f[6].is_empty() {
        s.components = Some(f[6].to_string());
    }
    Some(s)
}

/// The package with this number.
pub fn get(n: u32) -> Option<Package> {
    if let Some(p) = CACHE.with(|c| c.borrow().get(&n).cloned()) {
        return Some(p);
    }
    let rows = db::query("SELECT address, items FROM packages WHERE id = ?", &[(n as i64).into()]).ok()?;
    let row = rows.rows.first()?;
    let address = row.first()?.as_str()?.to_string();
    let items = row.get(1)?.as_str()?.split('\u{1e}').filter(|t| !t.is_empty()).filter_map(decode_stack).collect();
    let p = Package { address, items };
    CACHE.with(|c| c.borrow_mut().insert(n, p.clone()));
    Some(p)
}

/// Makes a new package: its number.
pub fn make(address: &str, items: Vec<ItemStack>) -> u32 {
    let enc: Vec<String> = items.iter().map(encode_stack).collect();
    let _ = db::execute("INSERT INTO packages (address, items) VALUES (?, ?)", &[address.into(), enc.join("\u{1e}").into()]);
    let n = db::query_value("SELECT last_insert_rowid()", &[]).ok().flatten().and_then(|v| v.as_i64()).unwrap_or(0) as u32;
    CACHE.with(|c| c.borrow_mut().insert(n, Package { address: address.to_string(), items }));
    n
}

/// A package that was opened is forgotten.
pub fn forget(n: u32) {
    CACHE.with(|c| c.borrow_mut().remove(&n));
    let _ = db::execute("DELETE FROM packages WHERE id = ?", &[(n as i64).into()]);
    let _ = db::execute("DELETE FROM fragments WHERE id = ?", &[(n as i64).into()]);
}

/// A package as an item in the world, with its address and contents in its lore.
pub fn stack(n: u32) -> ItemStack {
    let mut s = ItemStack::new(PACKAGE, 1).components(&format!("{{\"minecraft:custom_data\":{{{KEY}:{n}}}}}"));
    if let Some(p) = get(n) {
        if !p.address.is_empty() {
            s = s.lore(&format!("§6→ {}", p.address));
        }
        for it in p.items.iter().take(6) {
            let name = it.name.clone().unwrap_or_else(|| it.id.trim_start_matches("minecraft:").replace('_', " "));
            s = s.lore(&format!("§7{} x{}", name, it.count));
        }
        if p.items.len() > 6 {
            s = s.lore(&format!("§8and {} more", p.items.len() - 6));
        }
    }
    s
}

/// The number of a package in the world.
pub fn number(s: &ItemStack) -> Option<u32> {
    if s.id != PACKAGE {
        return None;
    }
    let c = s.components.as_deref()?;
    let at = c.find(KEY)? + KEY.len();
    let digits: String = c[at..].trim_start_matches([':', ' ', '"']).chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// The id a package travels under inside the port.
pub fn id_for(n: u32) -> String {
    format!("{MARK}{n}")
}

pub fn number_of_id(id: &str) -> Option<u32> {
    id.strip_prefix(MARK)?.parse().ok()
}

pub fn is_package_id(id: &str) -> bool {
    id.starts_with(MARK) || id == PACKAGE
}

/// The address a travelling package is sent to.
pub fn address_of_id(id: &str) -> Option<String> {
    get(number_of_id(id)?).map(|p| p.address)
}

/// `PackageItem.matchAddress`: equal, `*`, or a glob with `*` on either side.
pub fn match_address(boxed: &str, address: &str) -> bool {
    if address.trim().is_empty() {
        return boxed.trim().is_empty();
    }
    if address == "*" || boxed == "*" || address == boxed {
        return true;
    }
    glob(boxed, address) || glob(address, boxed)
}

fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == t[ti] || p[pi] == '?') {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// A package filter's address.
pub fn filter_address(s: &ItemStack) -> String {
    let Some(c) = s.components.as_deref() else { return String::new() };
    let Some(at) = c.find(ADDRESS_KEY) else { return String::new() };
    let rest = &c[at + ADDRESS_KEY.len()..];
    let Some(open) = rest.find('"') else { return String::new() };
    let Some(close) = rest[open + 1..].find('"') else { return String::new() };
    rest[open + 1..open + 1 + close].to_string()
}

pub fn filter_stack(address: &str) -> ItemStack {
    let a = address.replace(['"', '\\'], "");
    ItemStack::new(PACKAGE_FILTER, 1).components(&format!("{{\"minecraft:custom_data\":{{{ADDRESS_KEY}:\"{a}\"}}}}")).lore(&format!("§6→ {a}"))
}

/// Opening a package in hand (`PackageItem.use`): its contents go to the player.
pub fn open(player: &Player, held: &ItemStack) -> bool {
    let Some(n) = number(held) else { return false };
    let Some(p) = get(n) else { return false };
    let inv = server::inventory(player.id);
    let Some(slot) = (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| number(s) == Some(n))) else { return false };
    let _ = server::set_slot(player.id, slot, None);
    for it in &p.items {
        let _ = server::give_item(player.id, it);
    }
    forget(n);
    server::play_sound("minecraft:item.bundle.drop_contents", player.location, 1.0, 1.0, None);
    true
}

thread_local! {
    /// Thrown packages still in the air, and who threw them (`PackageEntity.tossedBy`).
    static THROWN: std::cell::RefCell<std::collections::HashMap<i32, String>> = Default::default();
}

/// Who threw the package entity `id`, if a player did (and forgets it).
pub fn thrower(id: i32) -> Option<String> {
    THROWN.with(|t| t.borrow_mut().remove(&id))
}

/// Throwing a package (`PackageItem.releaseUsing`): it flies where the player looks and
/// lands as a package anyone can pick up. Flint does not say how long the button was held,
/// so every throw is a full one.
pub fn throw(player: &Player, held: &ItemStack) -> bool {
    let inv = server::inventory(player.id);
    let Some(slot) = (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| number(s).is_some() && number(s) == number(held))) else { return false };
    let mut one = held.clone();
    one.count = 1;
    if player.game_mode != GameMode::Creative {
        let mut left = held.clone();
        left.count -= 1;
        let _ = server::set_slot(player.id, slot, (left.count > 0).then_some(&left));
    }
    let l = player.location;
    let (yaw, pitch) = ((l.yaw as f64).to_radians(), (l.pitch as f64).to_radians());
    let look = Vec3 { x: -yaw.sin() * pitch.cos(), y: -pitch.sin(), z: yaw.cos() * pitch.cos() };
    let at = Location { x: l.x + look.x, y: l.y + 0.9 + look.y, z: l.z + look.z, ..l };
    let Ok(id) = server::drop_item(&one, at) else { return false };
    server::set_velocity(id, Vec3 { x: look.x * 1.2, y: look.y * 1.2 + 0.1, z: look.z * 1.2 });
    server::play_sound("minecraft:entity.snowball.throw", l, 0.5, 0.5, None);
    THROWN.with(|t| {
        let mut t = t.borrow_mut();
        if t.len() > 256 {
            t.clear();
        }
        t.insert(id, player.name.clone());
    });
    true
}

/// A packager's state.
#[derive(Clone, Debug, Default)]
pub struct Packager {
    pub held: Option<u32>,
    pub queue: Vec<u32>,
    pub powered: bool,
    pub cooldown: u32,
    /// An address an operator gave it, used where it has no sign.
    pub address: String,
}

fn facing(k: &Key) -> Dir {
    let s = server::get_block(state::block_pos(k));
    world::prop(&s, "facing").and_then(Dir::from_name).unwrap_or(Dir::North)
}

fn behind(k: &Key) -> Key {
    (k.0, k.1.offset(facing(k).opposite()))
}

fn front(k: &Key) -> Key {
    (k.0, k.1.offset(facing(k)))
}

pub fn added(c: &mut Create, k: Key) {
    c.packagers.entry(k).or_default();
    save(c, &k);
}

pub fn save(c: &Create, k: &Key) {
    let Some(p) = c.packagers.get(k) else { return };
    let q: Vec<String> = p.queue.iter().map(|n| n.to_string()).collect();
    save_thing(k, "packager", format!("{}|{}|{}", p.held.map(|n| n.to_string()).unwrap_or_default(), q.join(","), p.address.replace('|', "")));
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let mut f = data.splitn(3, '|');
    let held = f.next().and_then(|s| s.parse().ok());
    let queue = f.next().unwrap_or("").split(',').filter_map(|s| s.parse().ok()).collect();
    let address = f.next().unwrap_or("").to_string();
    c.packagers.insert(k, Packager { held, queue, powered: false, cooldown: 0, address });
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (was, is) = (matches!(world::id(old), PACKAGER | REPACKAGER), matches!(world::id(new), PACKAGER | REPACKAGER));
    if is && !was {
        added(c, k);
    } else if was && !is {
        if let Some(p) = c.packagers.remove(&k) {
            for n in p.held.into_iter().chain(p.queue) {
                let _ = server::drop_item(&stack(n), pos.center());
            }
        }
        delete_thing(&k);
    }
}

pub fn address_of(c: &Create, k: &Key) -> String {
    address(c, k)
}

/// The address on a sign stuck to the packager (`updateSignAddress`), else the one an
/// operator gave it.
fn address(c: &Create, k: &Key) -> String {
    for d in Dir::ALL {
        let p = state::block_pos(&(k.0, k.1.offset(d)));
        if !world::id(&server::get_block(p)).ends_with("_sign") {
            continue;
        }
        let Some(data) = server::block_data(p) else { continue };
        let text = sign_text(&data);
        if !text.trim().is_empty() {
            return text.trim().to_string();
        }
    }
    c.packagers.get(k).map(|p| p.address.clone()).unwrap_or_default()
}

/// The words on a sign's front, from its block data.
pub fn sign_text(data: &str) -> String {
    let Some(at) = data.find("front_text") else { return String::new() };
    let rest = &data[at..];
    let Some(open) = rest.find("messages:[") else { return String::new() };
    let rest = &rest[open + 10..];
    let close = rest.find(']').unwrap_or(rest.len());
    let mut words = Vec::new();
    for part in rest[..close].split(',') {
        let mut t = part.trim().trim_matches(|c| c == '\'' || c == '"').to_string();
        if let Some(i) = t.find("text:") {
            t = t[i + 5..].trim_matches(|c: char| c == '"' || c == '\'' || c == '}' || c == ' ').to_string();
        }
        let t = t.replace("\\\"", "").trim_matches('"').to_string();
        if !t.is_empty() {
            words.push(t);
        }
    }
    words.join(" ")
}

/// `attemptToSend`: up to nine stacks from the container behind become one package (a
/// package found there alone is sent as it is, readdressed).
pub fn pack(c: &mut Create, k: Key) -> bool {
    if world::id(&server::get_block(state::block_pos(&k))) == REPACKAGER {
        return repack(c, k);
    }
    let src = behind(&k);
    let pos = state::block_pos(&src);
    let mut items: Vec<ItemStack> = Vec::new();
    let mut found_package: Option<u32> = None;
    if let Some(slots) = server::container(pos) {
        for (i, s) in slots.iter().enumerate() {
            if items.len() >= SLOTS {
                break;
            }
            let Some(s) = s else { continue };
            if let Some(n) = number(s) {
                if items.is_empty() && found_package.is_none() {
                    found_package = Some(n);
                    let _ = server::set_container_slot(pos, i as u32, None);
                    break;
                }
                continue;
            }
            items.push(s.clone());
            let _ = server::set_container_slot(pos, i as u32, None);
        }
    } else if crate::inv::has_inventory(c, &src) {
        while items.len() < SLOTS {
            let Some(st) = crate::inv::extract(c, &src, 64, &|id: &str| !is_package_id(id), false) else { break };
            items.push(crate::assembly::stack(&st.id, st.count as u8));
        }
    }
    let addr = address(c, &k);
    let n = match found_package {
        Some(n) => {
            if let Some(mut p) = get(n) {
                if !addr.is_empty() {
                    p.address = addr.clone();
                    let enc: Vec<String> = p.items.iter().map(encode_stack).collect();
                    let _ = db::execute("UPDATE packages SET address = ? WHERE id = ?", &[addr.clone().into(), (n as i64).into()]);
                    let _ = enc;
                    CACHE.with(|cc| cc.borrow_mut().insert(n, p));
                }
            }
            n
        }
        None if items.is_empty() => return false,
        None => make(&addr, items),
    };
    let p = c.packagers.entry(k).or_default();
    if p.held.is_none() {
        p.held = Some(n);
    } else {
        p.queue.push(n);
    }
    server::play_sound("minecraft:block.wool.place", state::block_pos(&k).center(), 1.0, 0.8, None);
    crate::advancements::note(&k, "packager");
    save(c, &k);
    true
}

fn hold(c: &mut Create, k: &Key, n: u32) {
    let p = c.packagers.entry(*k).or_default();
    if p.held.is_none() {
        p.held = Some(n);
    } else {
        p.queue.push(n);
    }
}

fn readdress(n: u32, addr: &str) {
    if addr.is_empty() {
        return;
    }
    if let Some(mut p) = get(n) {
        p.address = addr.to_string();
        let _ = db::execute("UPDATE packages SET address = ? WHERE id = ?", &[addr.into(), (n as i64).into()]);
        CACHE.with(|cc| cc.borrow_mut().insert(n, p));
    }
}

/// `RepackagerBlockEntity.attemptToRepackage`: the first whole package in the container
/// behind goes on (readdressed by a sign), or an order whose pieces are all there is put
/// back together into as few packages as hold it.
fn repack(c: &mut Create, k: Key) -> bool {
    let pos = state::block_pos(&behind(&k));
    let Some(slots) = server::container(pos) else { return false };
    let addr = address(c, &k);
    let mut orders: HashMap<u32, (Vec<(usize, u32, u32)>, Option<u32>)> = HashMap::new();
    for (i, s) in slots.iter().enumerate() {
        let Some(n) = s.as_ref().and_then(number) else { continue };
        match fragment_of(n) {
            None => {
                let _ = server::set_container_slot(pos, i as u32, None);
                readdress(n, &addr);
                hold(c, &k, n);
                save(c, &k);
                return true;
            }
            Some((ord, idx, last)) => {
                let e = orders.entry(ord).or_default();
                e.0.push((i, n, idx));
                if last {
                    e.1 = Some(idx);
                }
            }
        }
    }
    let done = orders.into_iter().find(|(_, (pieces, last))| last.is_some_and(|l| (0..=l).all(|i| pieces.iter().any(|p| p.2 == i))));
    let Some((_, (mut pieces, _))) = done else { return false };
    pieces.sort_by_key(|p| p.2);
    let mut items: Vec<ItemStack> = Vec::new();
    let mut to = addr.clone();
    for (slot, n, _) in &pieces {
        let _ = server::set_container_slot(pos, *slot as u32, None);
        if let Some(p) = get(*n) {
            if to.is_empty() {
                to = p.address.clone();
            }
            for it in p.items {
                let max = crate::inv::max_stack(&crate::assembly::id_of(&it)) as u8;
                let mut left = it.count;
                for have in items.iter_mut().filter(|h| h.id == it.id && h.components == it.components && h.name == it.name && h.enchantments.is_empty() && it.enchantments.is_empty()) {
                    let room = max.saturating_sub(have.count).min(left);
                    have.count += room;
                    left -= room;
                }
                if left > 0 {
                    let mut rest = it.clone();
                    rest.count = left;
                    items.push(rest);
                }
            }
        }
        forget(*n);
    }
    for chunk in items.chunks(SLOTS) {
        let n = make(&to, chunk.to_vec());
        hold(c, &k, n);
    }
    server::play_sound("minecraft:block.wool.place", state::block_pos(&k).center(), 1.0, 0.8, None);
    crate::advancements::note(&k, "packager");
    save(c, &k);
    true
}

/// `unwrapBox`: a package's contents go into the container behind, all or nothing.
pub fn unpack(c: &mut Create, k: &Key, n: u32, simulate: bool) -> bool {
    let Some(p) = get(n) else { return true };
    let dst = behind(k);
    let pos = state::block_pos(&dst);
    if let Some(slots) = server::container(pos) {
        let free = slots.iter().filter(|s| s.is_none()).count();
        if free < p.items.len() {
            return false;
        }
        if simulate {
            return true;
        }
        for it in &p.items {
            let left = server::insert_item(pos, it, None).ok().flatten();
            if let Some(l) = left.filter(|l| l.count > 0) {
                let _ = server::drop_item(&l, state::block_pos(k).center());
            }
        }
    } else if crate::inv::has_inventory(c, &dst) {
        for it in &p.items {
            if crate::inv::insert(c, &dst, &crate::assembly::id_of(it), it.count as u32, true) > 0 {
                return false;
            }
        }
        if simulate {
            return true;
        }
        for it in &p.items {
            crate::inv::insert(c, &dst, &crate::assembly::id_of(it), it.count as u32, false);
        }
    } else {
        return false;
    }
    forget(n);
    server::play_sound("minecraft:block.iron_trapdoor.close", state::block_pos(k).center(), 0.25, 0.75, None);
    true
}

/// Packagers notice a rising redstone signal, and send their packages on.
pub fn tick(c: &mut Create) {
    let keys: Vec<Key> = c.packagers.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let powered = server::redstone_power(state::block_pos(&k)) > 0;
        let Some(p) = c.packagers.get_mut(&k) else { continue };
        p.cooldown = p.cooldown.saturating_sub(1);
        let rising = powered && !p.powered;
        p.powered = powered;
        if rising && p.cooldown == 0 && p.held.is_none() {
            p.cooldown = COOLDOWN;
            pack(c, k);
        }
        // The held package goes into what is in front, if that takes it.
        let Some(n) = c.packagers.get(&k).and_then(|p| p.held) else { continue };
        let f = front(&k);
        let id = id_for(n);
        if crate::inv::has_inventory(c, &f) && !c.packagers.contains_key(&f) && crate::inv::insert(c, &f, &id, 1, true) == 0 {
            crate::inv::insert(c, &f, &id, 1, false);
            take_held(c, &k);
        }
    }
}

fn take_held(c: &mut Create, k: &Key) {
    if let Some(p) = c.packagers.get_mut(k) {
        p.held = if p.queue.is_empty() { None } else { Some(p.queue.remove(0)) };
    }
    save(c, k);
}

/// For `inv`: a packager takes packages (unpacking them) and gives its held package.
pub fn insert(c: &mut Create, k: &Key, id: &str, count: u32, simulate: bool) -> u32 {
    let Some(n) = number_of_id(id) else { return count };
    if world::id(&server::get_block(state::block_pos(k))) == REPACKAGER {
        return count;
    }
    if count == 0 || !unpack(c, k, n, simulate) {
        return count;
    }
    count - 1
}

pub fn extract(c: &mut Create, k: &Key, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<crate::state::Stack> {
    let n = c.packagers.get(k)?.held?;
    let id = id_for(n);
    if !accept(&id) {
        return None;
    }
    if !simulate {
        take_held(c, k);
    }
    Some(crate::state::Stack { id, count: 1 })
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let p = c.packagers.get(k)?;
    let addr = address(c, k);
    let held = match p.held.and_then(get) {
        Some(pk) => format!("holding a package of {} stacks", pk.items.len()),
        None => "empty".into(),
    };
    Some(format!(
        "§6Packager§7: §f{held}{} §7| address §f{}",
        if p.queue.is_empty() { String::new() } else { format!(", {} waiting", p.queue.len()) },
        if addr.is_empty() { "none".into() } else { addr }
    ))
}

/// `/create address <x> <y> <z> <address>` for operators.
pub fn set_address(c: &mut Create, k: Key, address: &str) -> bool {
    let Some(p) = c.packagers.get_mut(&k) else { return false };
    p.address = address.to_string();
    save(c, &k);
    true
}
