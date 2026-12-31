//! Schematics (`content/schematics`).
//!
//! The schematic and quill marks two corners (use it on a block for each) and saves what is
//! between them under a name (use it in the air, at most 32 blocks each way). At a schematic
//! table, an empty schematic becomes a schematic of one of your saved builds. Use a schematic
//! on a block to set where it goes (turned the way you face), then on a schematicannon to load
//! it. The cannon builds it one block every 10 ticks (`schematicannonDelay`) from the items in
//! the containers beside it, firing one gunpowder per 400 blocks
//! (`schematicannonShotsPerGunpowder`); use it with an empty hand to start or pause it, sneak
//! to stop it and take the schematic back, and feed it gunpowder by hand.

use crate::kinetics::{Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashMap;

pub const QUILL: &str = "create:schematic_and_quill";
pub const EMPTY: &str = "create:empty_schematic";
pub const SCHEMATIC: &str = "create:schematic";
pub const TABLE: &str = "create:schematic_table";
pub const CANNON: &str = "create:schematicannon";
const DATA: &str = "create_schematic";
const MAX: i32 = 32;
const DELAY: u64 = 10;
const SHOTS_PER_GUNPOWDER: u32 = 400;

/// A saved build: its size and blocks, by where they are from its lowest corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub size: Pos,
    pub blocks: Vec<(Pos, String)>,
}

impl Build {
    fn encode(&self) -> String {
        let mut s = format!("{} {} {}", self.size.x, self.size.y, self.size.z);
        for (p, b) in &self.blocks {
            s.push_str(&format!(";{},{},{},{b}", p.x, p.y, p.z));
        }
        s
    }

    fn decode(s: &str) -> Option<Build> {
        let mut parts = s.split(';');
        let n: Vec<i32> = parts.next()?.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        if n.len() != 3 {
            return None;
        }
        let mut blocks = Vec::new();
        for b in parts {
            let mut f = b.splitn(4, ',');
            let (x, y, z) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?);
            blocks.push((Pos::new(x, y, z), f.next()?.to_string()));
        }
        Some(Build { size: Pos::new(n[0], n[1], n[2]), blocks })
    }
}

/// Where a schematic item is set to go: its name, the corner and the quarter turns.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub name: String,
    pub at: Option<(u8, Pos)>,
    pub turns: u8,
}

/// A schematicannon: what it builds and how far it got.
#[derive(Clone, Debug, Default)]
pub struct Cannon {
    pub schematic: Option<Placed>,
    pub next: usize,
    pub running: bool,
    pub fuel: u32,
    pub placed: u32,
    pub missing: Option<String>,
    pub cooldown: u64,
    /// `SchematicannonBlockEntity.replaceMode`: 0 leaves solid blocks, 1 replaces solid
    /// blocks with solid ones, 2 replaces them with anything, 3 also clears them.
    pub replace: u8,
}

pub fn init() -> Result<(), String> {
    db::batch("CREATE TABLE IF NOT EXISTS schematics (owner TEXT NOT NULL, name TEXT NOT NULL, data TEXT NOT NULL, PRIMARY KEY (owner, name))")
}

fn save_build(owner: &str, name: &str, b: &Build) -> Result<(), String> {
    db::execute("INSERT OR REPLACE INTO schematics (owner, name, data) VALUES (?, ?, ?)", &[owner.into(), name.into(), b.encode().into()]).map(|_| ())
}

/// A saved build by name (any owner's: a schematic item can change hands).
fn load_build(name: &str) -> Option<Build> {
    let rows = db::query("SELECT data FROM schematics WHERE name = ? LIMIT 1", &[name.into()]).ok()?;
    Build::decode(rows.rows.first()?.first()?.as_str()?)
}

fn names(owner: &str) -> Vec<String> {
    db::query("SELECT name FROM schematics WHERE owner = ? ORDER BY name", &[owner.into()])
        .map(|r| r.rows.iter().filter_map(|row| row.first().and_then(|v| v.as_str()).map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- items

fn encode_placed(p: &Placed) -> String {
    match p.at {
        Some((d, a)) => format!("{}|{d} {} {} {}|{}", p.name, a.x, a.y, a.z, p.turns),
        None => format!("{}||{}", p.name, p.turns),
    }
}

fn decode_placed(s: &str) -> Option<Placed> {
    let mut f = s.split('|');
    let name = f.next()?.to_string();
    let at: Vec<i32> = f.next()?.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    let turns = f.next().and_then(|t| t.parse().ok()).unwrap_or(0);
    Some(Placed { name, at: (at.len() == 4).then(|| (at[0] as u8, Pos::new(at[1], at[2], at[3]))), turns })
}

pub fn placed_of(stack: &ItemStack) -> Option<Placed> {
    let c = stack.components.as_deref()?;
    let at = c.find(DATA)?;
    let rest = &c[at + DATA.len()..];
    let open = rest.find('"')?;
    let close = rest[open + 1..].find('"')?;
    decode_placed(&rest[open + 1..open + 1 + close])
}

pub fn schematic_item(p: &Placed) -> ItemStack {
    let mut s = ItemStack::new(SCHEMATIC, 1).components(&format!("{{\"minecraft:custom_data\":{{{DATA}:\"{}\"}}}}", encode_placed(p)));
    let mut lore = vec![format!("§7Schematic: §f{}", p.name)];
    match p.at {
        Some((_, a)) => lore.push(format!("§7Position: §f{} {} {}§7 ({}°)", a.x, a.y, a.z, p.turns as u32 * 90)),
        None => lore.push("§8Right-click a block to set placement".into()),
    }
    s.lore = lore;
    s
}

fn held_slot(player: &Player) -> Option<u8> {
    let inv = server::inventory(player.id);
    let held = player.held_item.as_ref()?;
    (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == held.id && s.components == held.components))
}

fn clean_name(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-')).take(32).collect::<String>().trim().to_string()
}

/// The quill used on a block: the first corner, then the second.
pub fn quill_on(c: &mut Create, player: &Player, pos: BlockPos) {
    let k = state::key(&pos);
    let sel = c.quills.entry(player.id).or_insert((None, None));
    match *sel {
        (Some(a), None) if a.0 == k.0 => {
            sel.1 = Some(k);
            let (lo, hi) = bounds(a.1, k.1);
            player.send_action_bar(&format!("§6Schematic and Quill§7: {}x{}x{} selected (right-click in air to save)", hi.x - lo.x + 1, hi.y - lo.y + 1, hi.z - lo.z + 1));
        }
        _ => {
            *sel = (Some(k), None);
            player.send_action_bar("§6Schematic and Quill§7: first corner set");
        }
    }
}

fn bounds(a: Pos, b: Pos) -> (Pos, Pos) {
    (Pos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)), Pos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)))
}

/// The quill used in the air: name and save the selection, or start over when sneaking.
pub fn quill_air(c: &mut Create, player: &Player) {
    if player.sneaking {
        c.quills.remove(&player.id);
        player.send_action_bar("§6Schematic and Quill§7: selection cleared");
        return;
    }
    if !matches!(c.quills.get(&player.id), Some((Some(_), Some(_)))) {
        player.send_action_bar("§6Schematic and Quill§7: select two corners first");
        return;
    }
    let f = Form::input("Save Schematic").text("Name", "My Build", "").submit("Save");
    if let Ok(id) = panels::show_form(player, &f) {
        c.quill_forms.insert(id, ());
    }
}

/// Saves the player's selection as `name`.
pub fn save_selection(c: &mut Create, player: &Player, name: &str) -> Result<usize, String> {
    let name = clean_name(name);
    if name.is_empty() {
        return Err("Enter a schematic name.".into());
    }
    let Some((Some(a), Some(b))) = c.quills.get(&player.id).copied() else { return Err("Select two corners first.".into()) };
    let (lo, hi) = bounds(a.1, b.1);
    if hi.x - lo.x >= MAX || hi.y - lo.y >= MAX || hi.z - lo.z >= MAX {
        return Err(format!("Selection exceeds the {MAX}-block limit on one or more axes."));
    }
    let mut build = Build { size: Pos::new(hi.x - lo.x + 1, hi.y - lo.y + 1, hi.z - lo.z + 1), blocks: Vec::new() };
    for y in lo.y..=hi.y {
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                let s = server::get_block(state::block_pos(&(a.0, Pos::new(x, y, z))));
                if !world::is_air(&s) {
                    build.blocks.push((Pos::new(x - lo.x, y - lo.y, z - lo.z), s));
                }
            }
        }
    }
    let n = build.blocks.len();
    save_build(&player.uuid, &name, &build)?;
    c.quills.remove(&player.id);
    Ok(n)
}

/// The table used with an empty schematic in hand: choose a saved build to write on it.
pub fn table(c: &mut Create, player: &Player) -> bool {
    if player.held_item.as_ref().is_none_or(|s| s.id != EMPTY) {
        return false;
    }
    let list = names(&player.uuid);
    if list.is_empty() {
        player.send_action_bar("§6Schematic Table§7: no saved schematics yet (use a Schematic and Quill first)");
        return true;
    }
    let refs: Vec<&str> = list.iter().map(|s| s.as_str()).collect();
    let f = Form::input("Schematic Table").dropdown("Schematic", &refs, 0).submit("Write");
    if let Ok(id) = panels::show_form(player, &f) {
        c.table_forms.insert(id, list);
    }
    true
}

/// Writes a saved build onto the held empty schematic.
pub fn write(player: &Player, name: &str) -> bool {
    if player.held_item.as_ref().is_none_or(|s| s.id != EMPTY) || load_build(name).is_none() {
        return false;
    }
    let Some(slot) = held_slot(player) else { return false };
    let count = player.held_item.as_ref().map(|s| s.count).unwrap_or(1);
    if count > 1 {
        let _ = server::set_slot(player.id, slot, Some(&ItemStack::new(EMPTY, count - 1)));
        let _ = server::give_item(player.id, &schematic_item(&Placed { name: name.into(), at: None, turns: 0 }));
    } else {
        let _ = server::set_slot(player.id, slot, Some(&schematic_item(&Placed { name: name.into(), at: None, turns: 0 })));
    }
    true
}

/// A schematic used on a block: it is set to go there, turned the way the player faces.
pub fn deploy(player: &Player, pos: BlockPos, face: Direction) -> bool {
    let Some(mut p) = player.held_item.as_ref().and_then(placed_of) else { return false };
    let k = state::key(&pos);
    let at = Dir::from_name(crate::contraption::direction_name(face)).map(|d| k.1.offset(d)).unwrap_or(k.1);
    let yaw = player.location.yaw.rem_euclid(360.0);
    // Facing south (yaw 0) builds it as it was saved; each quarter turn of the player turns it.
    p.turns = (((yaw + 45.0) / 90.0).floor() as u8) % 4;
    p.at = Some((k.0, at));
    let Some(slot) = held_slot(player) else { return false };
    let _ = server::set_slot(player.id, slot, Some(&schematic_item(&p)));
    player.send_action_bar(&format!("§6Schematic§7: placed {} at {} {} {}", p.name, at.x, at.y, at.z));
    true
}

// ---------------------------------------------------------------- the cannon

/// Where block `rel` of a build lands, turned `turns` quarter turns about the corner.
pub fn turned(rel: Pos, size: Pos, turns: u8) -> Pos {
    match turns % 4 {
        0 => rel,
        1 => Pos::new(size.z - 1 - rel.z, rel.y, rel.x),
        2 => Pos::new(size.x - 1 - rel.x, rel.y, size.z - 1 - rel.z),
        _ => Pos::new(rel.z, rel.y, size.x - 1 - rel.x),
    }
}

fn turn_flips(turns: u8) -> (bool, bool, bool) {
    match turns % 4 {
        0 => (false, false, false),
        1 => (true, false, true),
        2 => (true, true, false),
        _ => (false, true, true),
    }
}

/// The item a block takes to place (`ItemRequirement`), or None for one placed for free
/// (the top of a door or bed, fluids, fire).
pub fn item_for(state: &str) -> Option<String> {
    let id = world::id(state);
    if world::prop(state, "half") == Some("upper") && !id.ends_with("_trapdoor") && !id.ends_with("_stairs") {
        return None;
    }
    if world::prop(state, "part") == Some("head") {
        return None;
    }
    let mapped = match id {
        "minecraft:water" | "minecraft:lava" | "minecraft:fire" | "minecraft:soul_fire" | "minecraft:bubble_column" | "minecraft:piston_head" | "minecraft:moving_piston" => return None,
        "minecraft:redstone_wire" => "minecraft:redstone".to_string(),
        "minecraft:wall_torch" => "minecraft:torch".to_string(),
        "minecraft:redstone_wall_torch" => "minecraft:redstone_torch".to_string(),
        "minecraft:soul_wall_torch" => "minecraft:soul_torch".to_string(),
        "minecraft:farmland" | "minecraft:dirt_path" => "minecraft:dirt".to_string(),
        "minecraft:tripwire" => "minecraft:string".to_string(),
        "minecraft:wheat" => "minecraft:wheat_seeds".to_string(),
        "minecraft:carrots" => "minecraft:carrot".to_string(),
        "minecraft:potatoes" => "minecraft:potato".to_string(),
        "minecraft:beetroots" => "minecraft:beetroot_seeds".to_string(),
        _ if id.ends_with("_wall_sign") => id.replace("_wall_sign", "_sign"),
        _ if id.ends_with("_wall_hanging_sign") => id.replace("_wall_hanging_sign", "_hanging_sign"),
        _ if id.ends_with("_wall_banner") => id.replace("_wall_banner", "_banner"),
        _ if id.ends_with("_wall_head") || id.ends_with("_wall_skull") => id.replace("_wall_", "_"),
        _ => id.to_string(),
    };
    Some(mapped)
}

/// The order the cannon builds in: from the bottom up, things that hang on others last.
fn order(b: &Build) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..b.blocks.len()).collect();
    idx.sort_by_key(|i| {
        let (p, s) = &b.blocks[*i];
        (crate::contraption::brittle(s) as u8, p.y, p.x, p.z)
    });
    idx
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let f: Vec<&str> = data.split('#').collect();
    let n = |i: usize| f.get(i).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
    let cannon = Cannon {
        schematic: f.get(4).filter(|s| !s.is_empty()).and_then(|s| decode_placed(s)),
        next: n(0) as usize,
        running: n(1) & 1 == 1,
        replace: (n(1) >> 1).min(3) as u8,
        fuel: n(2),
        placed: n(3),
        missing: None,
        cooldown: 0,
    };
    c.cannons.insert(k, cannon);
}

fn save(c: &Create, k: &Key) {
    if let Some(m) = c.cannons.get(k) {
        let s = m.schematic.as_ref().map(encode_placed).unwrap_or_default();
        save_thing(k, "schematicannon", format!("{}#{}#{}#{}#{s}", m.next, m.running as u8 | m.replace << 1, m.fuel, m.placed));
    }
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == CANNON && n != CANNON {
        if let Some(m) = c.cannons.remove(&k) {
            let at = Location { dimension: pos.dimension, x: pos.x as f64 + 0.5, y: pos.y as f64 + 0.5, z: pos.z as f64 + 0.5, yaw: 0.0, pitch: 0.0 };
            if let Some(p) = m.schematic {
                let _ = server::drop_item(&schematic_item(&p), at);
            }
        }
        delete_thing(&k);
    }
    if n == CANNON && !c.cannons.contains_key(&k) {
        c.cannons.insert(k, Cannon::default());
        save(c, &k);
    }
}

/// Using the cannon: a schematic loads it, gunpowder fuels it, an empty hand starts or
/// pauses it, and sneaking with an empty hand stops it and gives the schematic back.
pub fn use_cannon(c: &mut Create, player: &Player, k: Key) -> bool {
    let Some(m) = c.cannons.get_mut(&k) else { return false };
    let held = player.held_item.clone();
    match held.as_ref().map(|s| s.id.as_str()) {
        Some(SCHEMATIC) => {
            let Some(p) = held.as_ref().and_then(placed_of) else { return true };
            if p.at.is_none() {
                player.send_action_bar("§6Schematicannon§7: set a placement position first (right-click a block)");
                return true;
            }
            if m.schematic.is_some() {
                player.send_action_bar("§6Schematicannon§7: already loaded (sneak-click with an empty hand to unload)");
                return true;
            }
            if let Some(slot) = held_slot(player) {
                let _ = server::set_slot(player.id, slot, None);
            }
            m.schematic = Some(p);
            m.next = 0;
            m.placed = 0;
            m.running = false;
            player.send_action_bar("§6Schematicannon§7: loaded (right-click with an empty hand to start)");
        }
        Some("minecraft:gunpowder") => {
            let n = if player.sneaking { held.as_ref().map(|s| s.count).unwrap_or(1) as u32 } else { 1 };
            let took = if player.game_mode == GameMode::Creative { n } else { server::take_item(player.id, "minecraft:gunpowder", n) };
            m.fuel += took * SHOTS_PER_GUNPOWDER;
            player.send_action_bar(&format!("§6Schematicannon§7: fuel for §f{}§7 blocks", m.fuel));
        }
        None if player.sneaking => {
            m.running = false;
            if let Some(p) = m.schematic.take() {
                let _ = server::give_item(player.id, &schematic_item(&p));
            }
            m.next = 0;
            player.send_action_bar("§6Schematicannon§7: stopped");
        }
        None => {
            if m.schematic.is_none() {
                player.send_action_bar("§6Schematicannon§7: load a schematic first");
                return true;
            }
            m.running = !m.running;
            m.missing = None;
            player.send_action_bar(if m.running { "§6Schematicannon§7: §aprinting" } else { "§6Schematicannon§7: paused" });
        }
        _ => return false,
    }
    save(c, &k);
    true
}

/// The containers beside a cannon (`SchematicannonBlockEntity.findInventories`).
fn sources(k: &Key) -> Vec<BlockPos> {
    Dir::ALL.into_iter().map(|d| state::block_pos(&(k.0, k.1.offset(d)))).filter(|p| server::container(*p).is_some()).collect()
}

fn take(from: &[BlockPos], id: &str) -> bool {
    from.iter().any(|p| server::extract_item(*p, Some(id), 1, None).ok().flatten().is_some_and(|s| s.count > 0))
}

/// Cannons build: one block every 10 ticks, skipping what is already right.
pub fn tick(c: &mut Create) {
    let now = c.tick;
    let keys: Vec<Key> = c.cannons.iter().filter(|(_, m)| m.running).map(|(k, _)| *k).collect();
    let mut builds: HashMap<String, Option<Build>> = HashMap::new();
    for k in keys {
        if !world::loaded(&k) || world::powered(&k) {
            continue;
        }
        let Some(m) = c.cannons.get(&k) else { continue };
        let replace = m.replace;
        if m.cooldown > now {
            continue;
        }
        let Some(p) = m.schematic.clone() else { continue };
        let Some((dim, at)) = p.at else { continue };
        let build = builds.entry(p.name.clone()).or_insert_with(|| load_build(&p.name)).clone();
        let Some(build) = build else {
            if let Some(m) = c.cannons.get_mut(&k) {
                m.running = false;
                m.missing = Some("its build is gone".into());
            }
            continue;
        };
        let order = order(&build);
        let from = sources(&k);
        let mut next = m.next;
        let mut fuel = m.fuel;
        let mut placed = m.placed;
        let mut missing = None;
        let mut done = false;
        // Skip what is already there; place one block.
        loop {
            let Some(&i) = order.get(next) else {
                done = true;
                break;
            };
            let (rel, s) = &build.blocks[i];
            let off = turned(*rel, build.size, p.turns);
            let pos = state::block_pos(&(dim, Pos::new(at.x + off.x, at.y + off.y, at.z + off.z)));
            let want = crate::symmetry::turn_state(s, turn_flips(p.turns));
            let here = server::get_block(pos);
            if !claims::machine(state::block_pos(&k), pos) {
                next += 1;
                continue;
            }
            if here == want || world::id(&here) == world::id(&want) && item_for(&want).is_none() {
                next += 1;
                continue;
            }
            let soft = world::is_air(&here) || server::get_block_info(&here).is_some_and(|b| b.replaceable);
            if !soft {
                // `ReplaceMode`: what stands there stays, unless the cannon is set to replace it
                // (with solid blocks only, or with anything).
                let want_solid = server::get_block_info(&want).is_some_and(|b| b.solid);
                let replaces = match replace {
                    0 => false,
                    1 => want_solid,
                    _ => true,
                };
                if !replaces || server::get_block_info(&here).is_some_and(|b| b.hardness < 0.0) {
                    next += 1;
                    continue;
                }
            }
            if let Some(item) = item_for(&want) {
                if fuel == 0 {
                    if take(&from, "minecraft:gunpowder") {
                        fuel += SHOTS_PER_GUNPOWDER;
                    } else {
                        missing = Some("gunpowder".to_string());
                        break;
                    }
                }
                if !take(&from, &item) {
                    missing = Some(item.trim_start_matches("minecraft:").to_string());
                    break;
                }
                fuel -= 1;
            }
            if server::set_block(pos, &want).is_ok() {
                c.changed(pos, &here, &want);
                placed += 1;
                let cp = state::block_pos(&k);
                let from_loc = Location { dimension: cp.dimension, x: cp.x as f64 + 0.5, y: cp.y as f64 + 1.2, z: cp.z as f64 + 0.5, yaw: 0.0, pitch: 0.0 };
                server::play_sound("minecraft:entity.generic.explode", from_loc, 0.1, 1.1, None);
            }
            next += 1;
            break;
        }
        if let Some(m) = c.cannons.get_mut(&k) {
            m.next = next;
            m.fuel = fuel;
            m.placed = placed;
            m.missing = missing.clone();
            m.cooldown = now + if missing.is_some() { 40 } else { DELAY };
            if done {
                m.running = false;
            }
        }
        if done || next % 16 == 0 || missing.is_some() {
            save(c, &k);
        }
    }
}

pub fn set_replace(c: &mut Create, k: &Key, mode: &str) -> bool {
    let Some(m) = c.cannons.get_mut(k) else { return false };
    m.replace = match mode {
        "0" | "none" => 0,
        "1" | "solid" => 1,
        "2" | "any" => 2,
        "3" | "empty" => 3,
        _ => return false,
    };
    save(c, k);
    true
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let m = c.cannons.get(k)?;
    let what = match &m.schematic {
        None => "§fno schematic".to_string(),
        Some(p) => {
            let total = load_build(&p.name).map(|b| b.blocks.len()).unwrap_or(0);
            let state = if m.running { "§aprinting" } else if m.next >= total && total > 0 { "§fdone" } else { "§fpaused" };
            format!("§f{} §7| {state} §7| placed §f{}§7, {}/{} looked at", p.name, m.placed, m.next.min(total), total)
        }
    };
    let missing = m.missing.as_ref().map(|s| format!(" §7| §cneeds {s}")).unwrap_or_default();
    let mode = ["leaves solid blocks", "replaces solid with solid", "replaces solid with any", "replaces solid with any"][m.replace.min(3) as usize];
    Some(format!("§6Schematicannon§7: {what} §7| fuel §f{} §7| {mode}{missing}", m.fuel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds() {
        let b = Build { size: Pos::new(2, 1, 3), blocks: vec![(Pos::new(0, 0, 0), "minecraft:stone".into()), (Pos::new(1, 0, 2), "minecraft:furnace[facing=north,lit=false]".into())] };
        assert_eq!(Build::decode(&b.encode()), Some(b.clone()));
        assert_eq!(turned(Pos::new(1, 0, 2), b.size, 0), Pos::new(1, 0, 2));
        assert_eq!(turned(Pos::new(1, 0, 2), b.size, 2), Pos::new(0, 0, 0));
        assert_eq!(turned(Pos::new(0, 0, 0), b.size, 1), Pos::new(2, 0, 0));
        let p = Placed { name: "hut".into(), at: Some((0, Pos::new(5, 64, -3))), turns: 3 };
        assert_eq!(placed_of(&schematic_item(&p)), Some(p));
    }

    #[test]
    fn items() {
        assert_eq!(item_for("minecraft:redstone_wire[power=0]").as_deref(), Some("minecraft:redstone"));
        assert_eq!(item_for("minecraft:oak_door[half=upper,facing=north]"), None);
        assert_eq!(item_for("minecraft:oak_wall_sign[facing=east]").as_deref(), Some("minecraft:oak_sign"));
        assert_eq!(item_for("minecraft:stone").as_deref(), Some("minecraft:stone"));
    }
}
