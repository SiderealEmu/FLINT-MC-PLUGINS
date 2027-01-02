//! Minecart contraptions (`content/contraptions/mounted`).
//!
//! Flint has no rails of a plugin's own, so the cart assembler goes under a vanilla rail
//! instead of being one: what it does depends on that rail, as Create's does on the rail
//! it was made from. A regular rail assembles while the assembler has a redstone signal and
//! takes apart without one; a powered rail does the same and also speeds the cart on, or
//! brakes it to a stop; a detector rail assembles onto an empty cart and takes apart a
//! loaded one; an activator rail takes apart only while powered. Assembling picks up what
//! stands on the rail (and what is joined to it), which then rides the cart, turning as the
//! cart turns, its drills and harvesters working; taken apart, it is put down square on the
//! rail. Use the assembler with an empty hand to change how the structure turns.

use crate::contraption;
use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const ASSEMBLER: &str = "create:cart_assembler";
/// `CartMovementMode`.
const MODES: [&str; 3] = ["turns with the cart", "turns with the cart, waiting while it turns", "never turns"];
/// `assemblyCooldown`.
const COOLDOWN: u64 = 8;

#[derive(Clone, Debug, Default)]
pub struct Assembler {
    pub mode: u8,
    pub until: u64,
    pub problem: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Mount {
    pub id: i32,
    /// The structure's uuid, which lasts.
    pub name: String,
    pub mode: u8,
    /// How high the structure's middle is above the cart.
    pub rise: f64,
    /// The way the cart runs, and the way it ran when the structure was picked up
    /// (degrees about the vertical, anticlockwise from east, seen from above).
    pub heading: f64,
    pub start: f64,
    /// A cart coupled to this one that carries the load with it (`CouplingHandler`'s
    /// two-cart contraptions): the load then sits between the two, turned the way they
    /// line up, and `off` is where its middle was from the carts' midpoint when picked up.
    pub partner: Option<i32>,
    pub off: (f64, f64),
    /// The cart's uuid and where it was last, to find it again after it was away.
    pub uuid: String,
    pub last: Location,
    /// Ticks the cart has been missing with players about.
    pub gone: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Assemble,
    AssembleAccelerate,
    Disassemble,
    DisassembleBrake,
    Pass,
}

fn save(c: &Create, k: &Key) {
    if let Some(a) = c.assemblers.get(k) {
        save_thing(k, "cart_assembler", a.mode.to_string());
    }
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    c.assemblers.insert(k, Assembler { mode: data.parse().unwrap_or(0) % 3, ..Default::default() });
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == ASSEMBLER && n != ASSEMBLER {
        c.assemblers.remove(&k);
        delete_thing(&k);
    }
    if n == ASSEMBLER && !c.assemblers.contains_key(&k) {
        c.assemblers.insert(k, Assembler::default());
        save(c, &k);
    }
}

/// Empty hand: the next way of turning.
pub fn interact(c: &mut Create, player: &Player, k: Key) -> bool {
    let Some(a) = c.assemblers.get_mut(&k) else { return false };
    a.mode = (a.mode + 1) % 3;
    server::send_action_bar(player.id, &format!("§6Cart Assembler§7: the structure §f{}", MODES[a.mode as usize]));
    save(c, &k);
    true
}

/// `CartAssemblerBlock.getActionForCart`, for the rail above the assembler.
fn action(rail: &str, powered: bool, loaded: bool) -> Action {
    match world::id(rail) {
        "minecraft:rail" => {
            if powered {
                Action::Assemble
            } else {
                Action::Disassemble
            }
        }
        "minecraft:powered_rail" => {
            if powered {
                Action::AssembleAccelerate
            } else {
                Action::DisassembleBrake
            }
        }
        "minecraft:detector_rail" => {
            if loaded {
                Action::Disassemble
            } else {
                Action::AssembleAccelerate
            }
        }
        "minecraft:activator_rail" => {
            if powered {
                Action::Disassemble
            } else {
                Action::Pass
            }
        }
        _ => Action::Pass,
    }
}

fn is_cart(kind: &str) -> bool {
    matches!(kind, "minecraft:minecart" | "minecraft:furnace_minecart" | "minecraft:chest_minecart")
}

/// The way a rail runs, as a heading.
fn rail_heading(rail: &str) -> f64 {
    match world::prop(rail, "shape") {
        Some(s) if s.starts_with("north") || s.starts_with("ascending_north") || s.starts_with("ascending_south") => 90.0,
        _ => 0.0,
    }
}

fn up() -> Vec3 {
    Vec3::new(0.0, 1.0, 0.0)
}

/// Picks up what stands on the rail and sets it riding the cart.
fn assemble(c: &mut Create, k: Key, cart: &Entity, rail: &str) -> Result<(), String> {
    if !server::passengers(cart.id).is_empty() {
        return Err("the cart has a rider".into());
    }
    let rail_at = k.1.offset(Dir::Up);
    let top = rail_at.offset(Dir::Up);
    if !contraption::needs_moving(&contraption::block(k.0, top)) {
        return Err("nothing stands on the rail".into());
    }
    let blocks = contraption::gather(c, k.0, &[top], None, &HashSet::from([k.1, rail_at]))?;
    let id = contraption::lift(c, k.0, &blocks, rail_at)?;
    let mid = state::block_pos(&(k.0, rail_at)).center();
    let heading = rail_heading(rail);
    let mode = c.assemblers.get(&k).map(|a| a.mode).unwrap_or(0);
    // A cart coupled to another free one shares the load with it.
    let partner = crate::coupling::partner(cart.id).filter(|p| !c.mounts.contains_key(p)).and_then(server::get_entity);
    let (heading, off, partner) = match partner {
        Some(p) => {
            let (dx, dz) = (cart.location.x - p.location.x, cart.location.z - p.location.z);
            let h = (-dz).atan2(dx).to_degrees();
            let (mx, mz) = ((cart.location.x + p.location.x) / 2.0, (cart.location.z + p.location.z) / 2.0);
            (h, (mid.x - mx, mid.z - mz), Some(p.id))
        }
        None => (heading, (0.0, 0.0), None),
    };
    c.mounts.insert(cart.id, Mount { id, name: contraption::uuid(id), mode, rise: mid.y - cart.location.y, heading, start: heading, partner, off, uuid: cart.uuid.clone(), last: cart.location, gone: 0 });
    if let Some(p) = partner {
        crate::coupling::carrying(cart.id, p);
    }
    Ok(())
}

/// Puts the structure down square on the rail over the assembler.
fn disassemble(c: &mut Create, k: Key, cart: i32) -> bool {
    let Some(m) = c.mounts.get(&cart).cloned() else { return true };
    let quarter = ((m.heading - m.start) / 90.0).round() * 90.0;
    let mid = state::block_pos(&(k.0, k.1.offset(Dir::Up))).center();
    let _ = server::move_structure(m.id, Vec3::new(mid.x, mid.y, mid.z), Turn::about(up(), quarter), 0);
    if !contraption::land(c, m.id) {
        return false;
    }
    c.mounts.remove(&cart);
    true
}

/// What the rows of loaded carts begin with (rides.rs).
const ROW: &str = "cart ";

pub fn row(m: &Mount) -> String {
    format!("{ROW}{} {} {} {} {} {} {} {}", m.uuid, m.mode, m.rise, m.heading, m.start, m.partner.is_some() as u8, m.off.0, m.off.1)
}

/// Whether this is the row of this cart's load.
pub fn is_row_of(data: &str, cart: &str) -> bool {
    data.strip_prefix(ROW).is_some_and(|d| d.split(' ').next() == Some(cart))
}

fn read(data: &str) -> Option<Mount> {
    let w: Vec<&str> = data.strip_prefix(ROW)?.split(' ').collect();
    let n = |i: usize| w.get(i)?.parse::<f64>().ok();
    let last = Location { x: 0.0, y: 0.0, z: 0.0, yaw: 0.0, pitch: 0.0, dimension: Dimension::Overworld };
    Some(Mount {
        id: 0,
        name: String::new(),
        mode: n(1)? as u8,
        rise: n(2)?,
        heading: n(3)?,
        start: n(4)?,
        partner: (n(5)? != 0.0).then_some(i32::MIN),
        off: (n(6)?, n(7)?),
        uuid: w[0].to_string(),
        last,
        gone: 0,
    })
}

/// After a restart: a load rides on with its cart. False as long as they are not both here.
pub fn resume(c: &mut Create, w: &mut crate::rides::Waiting, here: &std::collections::HashMap<String, i32>) -> bool {
    /// How long a load waits for its cart with players about, in looks.
    const ALONE: u32 = 40;
    let Some(mut m) = read(&w.data) else { return true };
    let Some(id) = here.get(&w.name).copied() else { return false };
    let Some(st) = server::get_structure(id) else { return false };
    (m.id, m.name, m.last) = (id, w.name.clone(), st.at);
    // (It may be older than its row: its turn tells how it stands.)
    let turned = 2.0 * st.turn.y.atan2(st.turn.w).to_degrees();
    m.heading = follow_exact(m.heading, m.start + turned);
    // Two coupled carts have it between them.
    let reach = if m.partner.is_some() { 34.0 } else { 6.0 };
    match server::entities_near(st.at, reach).into_iter().find(|e| e.uuid == m.uuid) {
        Some(cart) => {
            m.last = cart.location;
            contraption::wake(id);
            c.mounts.insert(cart.id, m);
            true
        }
        None => {
            w.alone += world::in_play(&st.at) as u32;
            if w.alone > ALONE {
                put_down(c, &m);
            }
            w.alone > ALONE
        }
    }
}

/// Carts that a storage interface holds go on as they were going once the server is back.
pub fn let_go() {
    HELD.with(|h| {
        for (cart, was) in h.borrow_mut().drain() {
            server::set_velocity(cart, was);
        }
    });
}

/// Puts a load down square, on the nearest block.
fn put_down(c: &mut Create, m: &Mount) -> bool {
    if let Some(st) = server::get_structure(m.id) {
        let quarter = ((m.heading - m.start) / 90.0).round() * 90.0;
        let at = st.at;
        let _ = server::move_structure(m.id, Vec3::new(at.x.floor() + 0.5, (at.y - 0.5).round() + 0.5, at.z.floor() + 0.5), Turn::about(up(), quarter), 0);
    }
    contraption::land(c, m.id)
}

/// Puts down what rides a cart in some place, where it is.
pub fn land_where(c: &mut Create, there: &dyn Fn(&Location) -> bool) {
    let here: Vec<i32> = c.mounts.iter().filter(|(_, m)| there(&m.last)).map(|(cart, _)| *cart).collect();
    for cart in here {
        let Some(m) = c.mounts.remove(&cart) else { continue };
        put_down(c, &m);
    }
}

/// The heading of a cart's motion closest to `now` (forwards or backwards: a structure
/// does not spin round when its cart backs up).
pub fn follow(now: f64, vx: f64, vz: f64) -> f64 {
    let d = (-vz).atan2(vx).to_degrees();
    let mut best = d;
    for cand in [d, d + 180.0, d - 180.0, d + 360.0, d - 360.0] {
        if wrap(cand - now).abs() < wrap(best - now).abs() {
            best = cand;
        }
    }
    now + wrap(best - now)
}

/// A heading the way two carts line up, kept within half a turn of the last one.
fn follow_exact(now: f64, d: f64) -> f64 {
    let mut best = d;
    for cand in [d + 360.0, d - 360.0] {
        if wrap(cand - now).abs() < wrap(best - now).abs() {
            best = cand;
        }
    }
    now + wrap(best - now)
}

fn wrap(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    } else if a < -180.0 {
        a += 360.0;
    }
    a
}

/// How many ticks a cart may be missing with players about before its load is put down.
const PATIENCE: u8 = 4;

thread_local! {
    /// Carts held by a storage interface, and how they were going.
    static HELD: std::cell::RefCell<std::collections::HashMap<i32, Vec3>> = Default::default();
}

pub fn tick(c: &mut Create) {
    crate::coupling::tick(c.tick);
    // Assemblers meet carts.
    let keys: Vec<Key> = c.assemblers.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) || c.assemblers.get(&k).is_some_and(|a| c.tick < a.until) {
            continue;
        }
        let rail_at = k.1.offset(Dir::Up);
        let rail = contraption::block(k.0, rail_at);
        if !world::id(&rail).ends_with("rail") {
            continue;
        }
        let mid = state::block_pos(&(k.0, rail_at)).center();
        let Some(cart) = server::entities_near(mid, 0.8).into_iter().find(|e| is_cart(&e.kind)) else { continue };
        if crate::rides::awaits_load(c, &cart.uuid) {
            continue;
        }
        let pos = state::block_pos(&k);
        let powered = server::redstone_power(pos) > 0 || world::prop(&rail, "powered") == Some("true");
        let loaded = c.mounts.contains_key(&cart.id);
        let act = action(&rail, powered, loaded);
        let mut done = false;
        match act {
            Action::Assemble | Action::AssembleAccelerate if !loaded => {
                let res = assemble(c, k, &cart, &rail);
                done = res.is_ok();
                if let Some(a) = c.assemblers.get_mut(&k) {
                    a.problem = res.err();
                }
            }
            Action::Disassemble | Action::DisassembleBrake if loaded => {
                done = disassemble(c, k, cart.id);
            }
            _ => {}
        }
        let v = server::velocity(cart.id).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        match act {
            Action::AssembleAccelerate => {
                let speed = (v.x * v.x + v.z * v.z).sqrt();
                if speed > 1.0 / 128.0 {
                    let s = 0.4 / speed;
                    server::set_velocity(cart.id, Vec3::new(v.x * s, v.y, v.z * s));
                }
            }
            Action::DisassembleBrake => {
                let l = cart.location;
                server::set_velocity(cart.id, Vec3::new((mid.x - l.x) / 16.0, 0.0, (mid.z - l.z) / 16.0));
            }
            _ => {}
        }
        if done || act != Action::Pass {
            if let Some(a) = c.assemblers.get_mut(&k) {
                a.until = c.tick + COOLDOWN;
            }
        }
    }
    // Structures ride their carts.
    let carts: Vec<i32> = c.mounts.keys().copied().collect();
    for cart in carts {
        let Some(m) = c.mounts.get(&cart).cloned() else { continue };
        let Some(e) = server::get_entity(cart) else {
            // Put away with its chunk, nobody being near: it comes back as another entity.
            if let Some(back) = server::entities_near(m.last, 3.0).into_iter().find(|e| e.uuid == m.uuid) {
                c.mounts.remove(&cart);
                c.mounts.insert(back.id, Mount { last: back.location, gone: 0, ..m });
                continue;
            }
            if m.gone < PATIENCE || crate::away::any([m.id]) {
                if let Some(mm) = c.mounts.get_mut(&cart) {
                    mm.gone = mm.gone.saturating_add(world::in_play(&m.last) as u8);
                }
                continue;
            }
            // The cart is gone: the structure is put down where it is.
            put_down(c, &m);
            c.mounts.remove(&cart);
            continue;
        };
        if let Some(mm) = c.mounts.get_mut(&cart) {
            (mm.last, mm.gone) = (e.location, 0);
        }
        if crate::away::any([m.id]) {
            continue;
        }
        // Shared with a coupled cart: between the two, turned the way they line up.
        let other = m.partner.and_then(server::get_entity).or_else(|| {
            let back = m.partner.and(crate::coupling::partner(cart)).and_then(server::get_entity)?;
            if let Some(mm) = c.mounts.get_mut(&cart) {
                mm.partner = Some(back.id);
            }
            Some(back)
        });
        if other.is_none() && m.partner.is_some() && crate::coupling::partner(cart).is_some() {
            // It is away and comes back.
            continue;
        }
        if let Some(p) = other {
            let l = e.location;
            let (dx, dz) = (l.x - p.location.x, l.z - p.location.z);
            let heading = if dx * dx + dz * dz > 1e-4 { follow_exact(m.heading, (-dz).atan2(dx).to_degrees()) } else { m.heading };
            let t = (heading - m.start).to_radians();
            let (ox, oz) = (m.off.0 * t.cos() + m.off.1 * t.sin(), -m.off.0 * t.sin() + m.off.1 * t.cos());
            let at = Vec3::new((l.x + p.location.x) / 2.0 + ox, (l.y + p.location.y) / 2.0 + m.rise, (l.z + p.location.z) / 2.0 + oz);
            let _ = server::move_structure(m.id, at, Turn::about(up(), heading - m.start), 1);
            if let Some(mm) = c.mounts.get_mut(&cart) {
                mm.heading = heading;
            }
            if c.tick % 2 == 0 {
                contraption::act_on_cart(m.id);
            }
            continue;
        }
        let v = server::velocity(cart).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        // A storage interface aboard that meets a standing one holds the cart while they
        // trade (`MinecartContraptionItem`'s stall), and it rolls on as it was going after.
        if crate::interfaces::stalled(m.id) {
            HELD.with(|h| {
                h.borrow_mut().entry(cart).or_insert(v);
            });
            server::set_velocity(cart, Vec3::new(0.0, v.y, 0.0));
        } else if let Some(was) = HELD.with(|h| h.borrow_mut().remove(&cart)) {
            server::set_velocity(cart, was);
        }
        let mut heading = m.heading;
        if m.mode != 2 && (v.x * v.x + v.z * v.z) > 1e-4 {
            heading = follow(m.heading, v.x, v.z);
            if m.mode == 1 && (heading - m.heading).abs() > 1.0 {
                // Waits while it turns: hold the cart a moment.
                server::set_velocity(cart, Vec3::new(v.x * 0.5, v.y, v.z * 0.5));
            }
        }
        let l = e.location;
        let _ = server::move_structure(m.id, Vec3::new(l.x, l.y + m.rise, l.z), Turn::about(up(), heading - m.start), 1);
        if let Some(mm) = c.mounts.get_mut(&cart) {
            mm.heading = heading;
        }
        if c.tick % 2 == 0 {
            contraption::act_on_cart(m.id);
        }
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let a = c.assemblers.get(k)?;
    let rail = contraption::block(k.0, k.1.offset(Dir::Up));
    let on = if world::id(&rail).ends_with("rail") { world::id(&rail).trim_start_matches("minecraft:").replace('_', " ") } else { "no rail above".into() };
    let mut s = format!("§6Cart Assembler§7: under §f{on} §7| the structure §f{}", MODES[a.mode as usize]);
    if let Some(p) = &a.problem {
        s += &format!(" §7| §c{p}");
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions() {
        assert_eq!(action("minecraft:rail[shape=east_west]", true, false), Action::Assemble);
        assert_eq!(action("minecraft:rail[shape=east_west]", false, true), Action::Disassemble);
        assert_eq!(action("minecraft:activator_rail[powered=false,shape=east_west]", false, true), Action::Pass);
        assert_eq!(action("minecraft:detector_rail[powered=false,shape=east_west]", false, false), Action::AssembleAccelerate);
    }

    #[test]
    fn rows_are_read_as_they_are_written() {
        let text = "cart aa-bb 1 0.4375 92.5 90 1 0.5 -0.25";
        assert_eq!(row(&read(text).unwrap()), text);
        assert!(is_row_of(text, "aa-bb") && !is_row_of(text, "aa") && read("cart aa 1").is_none());
    }

    #[test]
    fn follows_without_spinning_round() {
        assert!((follow(0.0, 1.0, 0.0) - 0.0).abs() < 1e-9);
        // Backing up keeps the heading.
        assert!((follow(0.0, -1.0, 0.0) - 0.0).abs() < 1e-9);
        // Turning north (towards -z) is a quarter anticlockwise.
        assert!((follow(0.0, 0.0, -1.0) - 90.0).abs() < 1e-9);
        assert!((follow(170.0, -1.0, 0.1) - 185.7106).abs() < 1e-3);
    }
}

// ---------------------------------------------------------------- picking carts up

/// A minecart contraption as an item (`MinecartContraptionItem`): the cart and what rode
/// it, with the contents of its containers.
pub const ITEM: &str = "create:minecart_contraption";
const ITEM_KEY: &str = "create_cart";
/// The most blocks a cart picked up may carry.
const MOST: usize = 256;

/// `MinecartContraptionItem.wrenchCanBeUsedToPickUpMinecartContraptions`: sneaking with a
/// wrench on a loaded cart puts it down where it is and picks cart and load up together.
pub fn pick_up(c: &mut Create, player: &Player, cart: &Entity) -> bool {
    let Some(m) = c.mounts.get(&cart.id).cloned() else { return false };
    let say = |s: &str| server::send_action_bar(player.id, &format!("§6Minecart Contraption§7: {s}"));
    let Some(st) = server::get_structure(m.id) else { return false };
    if st.blocks as usize > MOST {
        say(&format!("§ctoo large to carry (max {MOST} blocks)"));
        return true;
    }
    // Down square where it stands, then read off and taken away.
    let quarter = ((m.heading - m.start) / 90.0).round() * 90.0;
    let at = st.at;
    let base = Vec3::new(at.x.floor() + 0.5, (at.y - 0.5).round() + 0.5, at.z.floor() + 0.5);
    let _ = server::move_structure(m.id, base, Turn::about(up(), quarter), 0);
    let places = contraption::places(m.id);
    if !contraption::land(c, m.id) {
        say("§cnot enough space to pick up");
        return true;
    }
    c.mounts.remove(&cart.id);
    let origin = (base.x.floor() as i32, base.y.floor() as i32, base.z.floor() as i32);
    let mut entries = Vec::new();
    for b in &places {
        let s = server::get_block(*b);
        if world::is_air(&s) {
            continue;
        }
        let items = server::container(*b).map(|slots| {
            slots
                .iter()
                .enumerate()
                .filter_map(|(i, x)| x.as_ref().map(|x| format!("{i}~{}~{}", x.id, x.count)))
                .collect::<Vec<_>>()
                .join("^")
        });
        entries.push(format!("{},{},{}={}{}", b.x - origin.0, b.y - origin.1, b.z - origin.2, s.replace(['"', ';'], ""), items.map(|i| format!("#{i}")).unwrap_or_default()));
    }
    // Containers first emptied, so nothing spills.
    for b in &places {
        if let Some(slots) = server::container(*b) {
            for i in 0..slots.len() {
                let _ = server::set_container_slot(*b, i as u32, None);
            }
        }
    }
    for b in &places {
        let _ = server::set_block(*b, "minecraft:air");
    }
    server::remove_entity(cart.id);
    let item = ItemStack::new(ITEM, 1).components(&format!("{{\"minecraft:custom_data\":{{{ITEM_KEY}:\"{}\"}}}}", entries.join(";"))).lore(&format!("§7{} blocks", entries.len()));
    if server::give_item(player.id, &item).is_err() {
        let _ = server::drop_item(&item, player.location);
    }
    if entries.len() >= 200 {
        crate::advancements::award(c, &player.name, "cart_pickup");
    }
    say("§apicked up");
    true
}

fn entries_of(s: &ItemStack) -> Vec<String> {
    let Some(comp) = s.components.as_deref() else { return Vec::new() };
    let Some(at) = comp.find(ITEM_KEY) else { return Vec::new() };
    let body: String = comp[at + ITEM_KEY.len()..].trim_start_matches([':', ' ', '"']).chars().take_while(|ch| *ch != '"').collect();
    body.split(';').filter(|e| !e.is_empty()).map(str::to_string).collect()
}

/// The item used on a rail: a cart goes onto it with its load, which is picked up again
/// to ride it.
pub fn place(c: &mut Create, player: &Player, rail: BlockPos, held: &ItemStack) -> bool {
    let say = |s: &str| server::send_action_bar(player.id, &format!("§6Minecart Contraption§7: {s}"));
    if !world::id(&server::get_block(rail)).ends_with("rail") {
        return false;
    }
    let mut blocks: Vec<(BlockPos, String, Option<String>)> = Vec::new();
    for e in entries_of(held) {
        let Some((pos, rest)) = e.split_once('=') else { continue };
        let v: Vec<i32> = pos.split(',').filter_map(|x| x.parse().ok()).collect();
        if v.len() != 3 {
            continue;
        }
        let (state, items) = match rest.split_once('#') {
            Some((s, i)) => (s.to_string(), Some(i.to_string())),
            None => (rest.to_string(), None),
        };
        blocks.push((BlockPos::in_dimension(rail.dimension, rail.x + v[0], rail.y + v[1], rail.z + v[2]), state, items));
    }
    if blocks.is_empty() {
        return false;
    }
    if blocks.iter().any(|(b, _, _)| !world::is_air(&server::get_block(*b))) {
        say("§cnot enough space to place contraption");
        return true;
    }
    let mid = rail.center();
    let Ok(cart) = server::spawn_entity("minecraft:minecart", Location { y: rail.y as f64 + 0.0625, ..mid }, None) else { return true };
    for (b, s, items) in &blocks {
        let _ = server::set_block(*b, s);
        if let Some(items) = items {
            for it in items.split('^').filter(|x| !x.is_empty()) {
                let p: Vec<&str> = it.split('~').collect();
                if let [slot, id, n] = p[..] {
                    let _ = server::set_container_slot(*b, slot.parse().unwrap_or(0), Some(&crate::assembly::stack(id, n.parse().unwrap_or(1))));
                }
            }
        }
        c.changed(*b, "minecraft:air", s);
    }
    let k = state::key(&rail);
    let rail_at = k.1;
    let tops: Vec<crate::kinetics::Pos> = blocks.iter().map(|(b, _, _)| state::key(b).1).collect();
    let lifted = contraption::lift(c, k.0, &tops, rail_at);
    let Ok(id) = lifted else {
        say("§ccould not assemble contraption");
        return true;
    };
    let heading = rail_heading(&server::get_block(rail));
    let rise = 0.5 - 0.0625;
    let last = state::block_pos(&k).center();
    c.mounts.insert(cart, Mount { id, name: contraption::uuid(id), mode: 0, rise, heading, start: heading, partner: None, off: (0.0, 0.0), uuid: contraption::uuid(cart), last, gone: 0 });
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, ITEM, 1);
    }
    say("§aplaced on rail");
    true
}
