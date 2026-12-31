//! Create's redstone blocks (`content/redstone`): the redstone link, the analog lever, the
//! threshold switch (Create's `stockpile_switch`) and the smart observer (Create's
//! `content_observer`).
//!
//! Each gives off redstone the same way to every side (Flint's plugin blocks do), and reads
//! the signal round it the same way.

use crate::kinetics::{Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::{inv, world};
use flint_plugin::prelude::*;

pub const LINK: &str = "create:redstone_link";
pub const LEVER: &str = "create:analog_lever";
pub const SWITCH: &str = "create:stockpile_switch";
pub const OBSERVER: &str = "create:content_observer";

/// `CLogistics.linkRange`.
const LINK_RANGE: i32 = 256;
/// `AnalogLeverBlockEntity.lastChange`: the lever's new strength reaches its neighbours
/// this many ticks after it is set.
const LEVER_DELAY: i32 = 15;
/// `SmartObserverBlockEntity.DEFAULT_DELAY`.
const OBSERVER_PULSE: i32 = 6;

#[derive(Clone, Debug, PartialEq)]
pub enum Gadget {
    /// `RedstoneLinkBlockEntity`: two items name its frequency; a transmitter sends the
    /// signal it gets, a receiver gives the strongest one sent on its frequency in range.
    Link { first: String, second: String, receiver: bool, input: u8, output: u8 },
    /// `AnalogLeverBlockEntity`: a strength 0 to 15, set by hand.
    Lever { state: u8, change: i32, output: u8 },
    /// `ThresholdSwitchBlockEntity`: on once what it watches reaches `on`, off again at
    /// `off` or below (in items, or stacks; buckets for fluids).
    Switch { on: u32, off: u32, stacks: bool, inverted: bool, filter: String, level: i64, max: i64, state: bool, output: u8 },
    /// `SmartObserverBlockEntity`: a short pulse when what it faces holds, carries or is
    /// what its filter names.
    Observer { filter: String, off_in: i32, output: u8 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// Which way its front faces; it watches the block behind it.
    pub facing: Dir,
    pub gadget: Gadget,
}

fn encode(t: &Thing) -> String {
    let f = t.facing.name();
    match &t.gadget {
        Gadget::Link { first, second, receiver, input, output } => format!("link|{f}|{first}|{second}|{}|{input}|{output}", *receiver as u8),
        Gadget::Lever { state, change, output } => format!("lever|{f}|{state}|{change}|{output}"),
        Gadget::Switch { on, off, stacks, inverted, filter, level, max, state, output } => {
            format!("switch|{f}|{on}|{off}|{}|{}|{filter}|{level}|{max}|{}|{output}", *stacks as u8, *inverted as u8, *state as u8)
        }
        Gadget::Observer { filter, off_in, output } => format!("observer|{f}|{filter}|{off_in}|{output}"),
    }
}

fn decode(s: &str) -> Option<Thing> {
    let p: Vec<&str> = s.split('|').collect();
    let n = |i: usize| p.get(i).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let t = |i: usize| p.get(i).map(|v| v.to_string()).unwrap_or_default();
    let facing = Dir::from_name(p.get(1)?)?;
    let gadget = match *p.first()? {
        "link" => Gadget::Link { first: t(2), second: t(3), receiver: n(4) == 1, input: n(5) as u8, output: n(6) as u8 },
        "lever" => Gadget::Lever { state: n(2) as u8, change: n(3) as i32, output: n(4) as u8 },
        "switch" => Gadget::Switch {
            on: n(2) as u32,
            off: n(3) as u32,
            stacks: n(4) == 1,
            inverted: n(5) == 1,
            filter: t(6),
            level: n(7),
            max: n(8),
            state: n(9) == 1,
            output: n(10) as u8,
        },
        "observer" => Gadget::Observer { filter: t(2), off_in: n(3) as i32, output: n(4) as u8 },
        _ => return None,
    };
    Some(Thing { facing, gadget })
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    if let Some(t) = decode(data) {
        c.gadgets.insert(k, t);
    }
}

pub fn save(c: &Create, k: &Key) {
    if let Some(t) = c.gadgets.get(k) {
        save_thing(k, "gadget", encode(t));
    }
}

pub fn is_gadget(id: &str) -> bool {
    matches!(id, LINK | LEVER | SWITCH | OBSERVER)
}

fn output_of(g: &Gadget) -> u8 {
    match g {
        Gadget::Link { output, .. } | Gadget::Lever { output, .. } | Gadget::Switch { output, .. } | Gadget::Observer { output, .. } => *output,
    }
}

/// Gives off `power` (and remembers it, so it is set again after a restart).
fn set_output(c: &mut Create, k: &Key, power: u8) {
    let Some(t) = c.gadgets.get_mut(k) else { return };
    match &mut t.gadget {
        Gadget::Link { output, .. } | Gadget::Lever { output, .. } | Gadget::Switch { output, .. } | Gadget::Observer { output, .. } => {
            if *output == power {
                return;
            }
            *output = power;
        }
    }
    let _ = server::set_redstone_output(state::block_pos(k), power);
    save(c, k);
}

/// The block a gadget watches: the one its back is against.
fn target(t: &Thing, k: &Key) -> Key {
    (k.0, k.1.offset(t.facing.opposite()))
}

/// A block changed: gadgets come and go.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (oid, nid) = (world::id(old), world::id(new));
    if is_gadget(oid) && oid != nid {
        let was_link = matches!(c.gadgets.get(&k).map(|t| &t.gadget), Some(Gadget::Link { .. }));
        let freq = link_frequency(c, &k);
        c.gadgets.remove(&k);
        delete_thing(&k);
        if was_link {
            if let Some(f) = freq {
                update_network(c, k.0, &f);
            }
        }
    }
    if is_gadget(nid) && !c.gadgets.contains_key(&k) {
        let facing = world::prop(new, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
        let gadget = match nid {
            LINK => Gadget::Link { first: String::new(), second: String::new(), receiver: false, input: 0, output: 0 },
            LEVER => Gadget::Lever { state: 0, change: 0, output: 0 },
            SWITCH => Gadget::Switch { on: 128, off: 64, stacks: false, inverted: false, filter: String::new(), level: -1, max: -1, state: false, output: 0 },
            _ => Gadget::Observer { filter: String::new(), off_in: 0, output: 0 },
        };
        c.gadgets.insert(k, Thing { facing, gadget });
        save(c, &k);
        if nid == LINK {
            let power = server::redstone_power(pos);
            redstone(c, k, power);
        }
    }
}

// ---------------------------------------------------------------- links

/// A redstone link's frequency (for the linked controller).
pub fn frequency_of(c: &Create, k: &Key) -> Option<(String, String)> {
    link_frequency(c, k)
}

/// Receivers on a frequency look again at what is sent on it (a controller changed).
pub fn refresh(c: &mut Create, dim: u8, freq: &(String, String)) {
    update_network(c, dim, freq);
}

fn link_frequency(c: &Create, k: &Key) -> Option<(String, String)> {
    match &c.gadgets.get(k)?.gadget {
        Gadget::Link { first, second, .. } => Some((first.clone(), second.clone())),
        _ => None,
    }
}

/// `RedstoneLinkNetworkHandler.updateNetworkOf`: every receiver on a frequency gives the
/// strongest signal sent on it by a transmitter within range.
fn update_network(c: &mut Create, dim: u8, freq: &(String, String)) {
    let links: Vec<(Key, bool, u8)> = c
        .gadgets
        .iter()
        .filter(|(k, _)| k.0 == dim)
        .filter_map(|(k, t)| match &t.gadget {
            Gadget::Link { first, second, receiver, input, .. } if (first, second) == (&freq.0, &freq.1) => Some((*k, *receiver, *input)),
            _ => None,
        })
        .collect();
    let in_range = |a: &Pos, b: &Pos| (a.x - b.x).abs() <= LINK_RANGE && (a.y - b.y).abs() <= LINK_RANGE && (a.z - b.z).abs() <= LINK_RANGE;
    for (k, receiver, _) in &links {
        if !receiver {
            continue;
        }
        let remote = c.remotes.values().any(|r| r.dim == dim && r.sending.contains(freq) && in_range(&r.at, &k.1));
        let power = links.iter().filter(|(o, r, _)| !r && in_range(&o.1, &k.1)).map(|l| l.2).max().unwrap_or(0).max(if remote { 15 } else { 0 });
        set_output(c, k, power);
    }
}

/// A gadget hears the signal round it change.
pub fn redstone(c: &mut Create, k: Key, power: u8) {
    let Some(t) = c.gadgets.get_mut(&k) else { return };
    if let Gadget::Link { receiver: false, input, .. } = &mut t.gadget {
        if *input != power {
            *input = power;
            save(c, &k);
            if let Some(f) = link_frequency(c, &k) {
                update_network(c, k.0, &f);
            }
        }
    }
}

// ---------------------------------------------------------------- using them

/// Right-click on a gadget. A link takes the item used on it as the first part of its
/// frequency, or the second when sneaking (Flint does not say which of its two slots was
/// clicked); the same item again empties that part. Sneaking with an empty hand turns a link
/// between transmitter and receiver. A lever goes up one, or down when sneaking. A switch or
/// an observer takes the item as its filter, or opens its settings with an empty hand.
pub fn interact(c: &mut Create, player: &Player, k: Key, held: &str) -> Option<u32> {
    let t = c.gadgets.get_mut(&k)?;
    let pos = state::block_pos(&k);
    match &mut t.gadget {
        Gadget::Link { first, second, receiver, input, .. } => {
            let before = (first.clone(), second.clone());
            if held.is_empty() {
                if player.sneaking {
                    *receiver = !*receiver;
                    if *receiver {
                        *input = 0;
                    } else {
                        *input = server::redstone_power(pos);
                    }
                    let mode = if *receiver { "§aReceiver" } else { "§6Transmitter" };
                    server::send_action_bar(player.id, &format!("§6Redstone Link§7: {mode}"));
                } else {
                    let name = |s: &str| if s.is_empty() { "nothing".to_string() } else { s.trim_start_matches("minecraft:").to_string() };
                    server::send_action_bar(player.id, &format!("§6Redstone Link§7: frequency §f{} §7+ §f{}", name(first), name(second)));
                }
            } else {
                let slot = if player.sneaking { &mut *second } else { &mut *first };
                *slot = if slot == held { String::new() } else { held.to_string() };
            }
            let after = (first.clone(), second.clone());
            // A transmitter gives off nothing itself.
            if !*receiver {
                set_output(c, &k, 0);
            }
            save(c, &k);
            update_network(c, k.0, &before);
            if after != before {
                update_network(c, k.0, &after);
            }
            None
        }
        Gadget::Lever { state, change, .. } => {
            if !held.is_empty() {
                return None;
            }
            let prev = *state;
            *state = if player.sneaking { state.saturating_sub(1) } else { (*state + 1).min(15) };
            if *state != prev {
                *change = LEVER_DELAY;
            }
            let f = 0.25 + ((*state as f32 + 5.0) / 15.0) * 0.5;
            server::play_sound("minecraft:block.lever.click", pos.center(), 0.2, f, None);
            server::send_action_bar(player.id, &format!("§6Analog Lever§7: strength §f{}", *state));
            save(c, &k);
            None
        }
        Gadget::Switch { filter, .. } | Gadget::Observer { filter, .. } => {
            if held.is_empty() {
                return Some(0);
            }
            *filter = if filter == held { String::new() } else { held.to_string() };
            let shown = if filter.is_empty() { "anything".to_string() } else { crate::filter::show(filter) };
            server::send_action_bar(player.id, &format!("§6Filter§7: §f{shown}"));
            save(c, &k);
            None
        }
    }
}

/// The threshold switch's settings (`ThresholdSwitchScreen`).
pub fn form(c: &Create, player: &Player, k: &Key) -> Option<u32> {
    let t = c.gadgets.get(k)?;
    let Gadget::Switch { on, off, stacks, inverted, .. } = &t.gadget else { return None };
    let f = Form::input("Threshold Switch")
        .label("Turns on at or above the upper threshold and off at or below the lower threshold. Right-click with an item to filter.")
        .text("Turn on at", "128", &on.to_string())
        .text("Turn off at", "64", &off.to_string())
        .dropdown("Count in", &["Items", "Stacks"], *stacks as u32)
        .toggle("Inverted", *inverted)
        .submit("Save");
    panels::show_form(player, &f).ok()
}

pub fn set_form(c: &mut Create, k: Key, values: Vec<FormValue>) {
    let mut nums = Vec::new();
    let mut choice = None;
    let mut toggle = None;
    for v in values {
        match v {
            FormValue::Text(s) => nums.push(s.trim().parse::<u32>().ok()),
            FormValue::Choice(i) => choice = Some(i),
            FormValue::Toggle(b) => toggle = Some(b),
            _ => {}
        }
    }
    let Some(t) = c.gadgets.get_mut(&k) else { return };
    if let Gadget::Switch { on, off, stacks, inverted, .. } = &mut t.gadget {
        if let Some(Some(n)) = nums.first() {
            *on = *n;
        }
        if let Some(Some(n)) = nums.get(1) {
            *off = (*n).min(on.saturating_sub(1));
        }
        if let Some(i) = choice {
            *stacks = i == 1;
        }
        if let Some(b) = toggle {
            *inverted = b;
        }
    }
    save(c, &k);
    update_switch(c, &k);
}

// ---------------------------------------------------------------- watching

/// How much of `filter` (anything when empty) a block holds, and how much it could hold
/// (`updateCurrentLevel`): items, or buckets for fluids.
pub fn level(c: &Create, k: &Key, filter: &str) -> Option<(i64, i64)> {
    let fits = |id: &str| filter.is_empty() || crate::filter::matches(filter, id);
    if let Some(ck) = c.vault_of.get(k) {
        let v = c.vaults.get(ck)?;
        let cur: i64 = v.stacks.iter().filter(|s| fits(&s.id)).map(|s| s.count as i64).sum();
        return Some((cur, v.slots() as i64 * 64));
    }
    if let Some(ck) = c.tank_of.get(k) {
        let t = c.tanks.get(ck)?;
        let want = crate::fluids::emptying(filter).map(|(f, _)| f.0);
        let cur = match &t.fluid {
            Some((f, n)) if filter.is_empty() || want.as_deref() == Some(f.as_str()) => *n as i64 / 1000,
            _ => 0,
        };
        return Some((cur, t.capacity() as i64 / 1000));
    }
    let slots = server::container(state::block_pos(k))?;
    let (mut cur, mut max) = (0i64, 0i64);
    for s in &slots {
        match s {
            Some(s) => {
                max += inv::max_stack(&s.id) as i64;
                if fits(&crate::assembly::id_of(s)) {
                    cur += s.count as i64;
                }
            }
            None => max += 64,
        }
    }
    Some((cur, max))
}

fn update_switch(c: &mut Create, k: &Key) {
    let Some(t) = c.gadgets.get(k) else { return };
    let Gadget::Switch { filter, on, off, stacks, inverted, state, .. } = &t.gadget else { return };
    let (filter, on, off, stacks, inverted, was) = (filter.clone(), *on as i64, *off as i64, *stacks, *inverted, *state);
    let tk = target(t, k);
    let found = level(c, &tk, &filter);
    let unit = if stacks && c.tank_of.get(&tk).is_none() { 64 } else { 1 };
    let (lv, mx, on_now) = match found {
        None => (-1, -1, false),
        Some((cur, max)) => {
            let mut s = was;
            if s && cur <= off * unit {
                s = false;
            } else if !s && cur >= on * unit {
                s = true;
            }
            (cur, max, s)
        }
    };
    if let Some(Gadget::Switch { level, max, state, .. }) = c.gadgets.get_mut(k).map(|t| &mut t.gadget) {
        let changed = *level != lv || *max != mx || *state != on_now;
        *level = lv;
        *max = mx;
        *state = on_now;
        if changed {
            save(c, k);
        }
    }
    set_output(c, k, if on_now != inverted { 15 } else { 0 });
}

/// Whether what an observer faces matches its filter now.
fn observed(c: &Create, k: &Key, t: &Thing, filter: &str) -> bool {
    let tk = target(t, k);
    let fits = |id: &str| filter.is_empty() || crate::filter::matches(filter, id);
    // The block itself.
    if !filter.is_empty() && crate::filter::matches(filter, world::id(&server::get_block(state::block_pos(&tk)))) {
        return true;
    }
    // Items passing the middle of a belt.
    if let Some(items) = crate::belt::items_near_middle(c, &tk, 0.45) {
        return items.iter().any(|i| fits(i));
    }
    // Fluid in a pipe or tank.
    if crate::fluids::is_handler(c, &tk) {
        let want = crate::fluids::emptying(filter).map(|(f, _)| f.0);
        if let Some((f, n)) = crate::fluids::peek(c, &tk) {
            if n > 0 && (filter.is_empty() || want.as_deref() == Some(f.as_str())) {
                return true;
            }
        }
        if !inv::has_inventory(c, &tk) {
            return false;
        }
    }
    // An inventory holding a matching item.
    if c.vault_of.contains_key(&tk) || server::container(state::block_pos(&tk)).is_some() {
        return level(c, &tk, filter).is_some_and(|(cur, _)| cur > 0);
    }
    false
}

pub fn tick(c: &mut Create) {
    if c.gadgets.is_empty() {
        return;
    }
    let tick = c.tick;
    let keys: Vec<Key> = c.gadgets.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let Some(t) = c.gadgets.get(&k).cloned() else { continue };
        match &t.gadget {
            Gadget::Lever { state, change, .. } => {
                if *change > 0 {
                    let left = change - 1;
                    if let Some(Gadget::Lever { change, .. }) = c.gadgets.get_mut(&k).map(|t| &mut t.gadget) {
                        *change = left;
                    }
                    if left == 0 {
                        set_output(c, &k, *state);
                    }
                }
            }
            Gadget::Switch { .. } if (tick + (k.1.x ^ k.1.z) as u64) % 10 == 0 => update_switch(c, &k),
            Gadget::Observer { filter, off_in, .. } => {
                let mut off = *off_in;
                if off > 0 {
                    off -= 1;
                    if off == 0 {
                        set_output(c, &k, 0);
                    }
                }
                if observed(c, &k, &t, filter) {
                    off = OBSERVER_PULSE;
                    set_output(c, &k, 15);
                }
                if let Some(Gadget::Observer { off_in, .. }) = c.gadgets.get_mut(&k).map(|t| &mut t.gadget) {
                    *off_in = off;
                }
            }
            _ => {}
        }
    }
}

/// After a restart: blocks give off what they gave before.
pub fn restore(c: &Create) {
    for (k, t) in &c.gadgets {
        let p = output_of(&t.gadget);
        if p > 0 {
            let _ = server::set_redstone_output(state::block_pos(k), p);
        }
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let t = c.gadgets.get(k)?;
    let name = |s: &str| if s.is_empty() { "nothing".to_string() } else { s.to_string() };
    Some(match &t.gadget {
        Gadget::Link { first, second, receiver, input, output } => format!(
            "§6Redstone Link§7: {} §7| frequency §f{} §7+ §f{} §7| {}",
            if *receiver { "§aReceiver" } else { "§6Transmitter" },
            name(first),
            name(second),
            if *receiver { format!("gives §f{output}") } else { format!("sends §f{input}") }
        ),
        Gadget::Lever { state, output, .. } => format!("§6Analog Lever§7: strength §f{state} §7| gives §f{output}"),
        Gadget::Switch { on, off, stacks, inverted, filter, level, max, output, .. } => format!(
            "§6Threshold Switch§7: §f{level} / {max} §7| on at §f{on}§7, off at §f{off} {} §7| filter §f{} §7|{} gives §f{output}",
            if *stacks { "stacks" } else { "items" },
            name(filter),
            if *inverted { " inverted §7|" } else { "" }
        ),
        Gadget::Observer { filter, output, .. } => format!("§6Smart Observer§7: filter §f{} §7| gives §f{output}", name(filter)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving() {
        for g in [
            Gadget::Link { first: "minecraft:diamond".into(), second: String::new(), receiver: true, input: 0, output: 7 },
            Gadget::Lever { state: 9, change: 3, output: 8 },
            Gadget::Switch { on: 100, off: 10, stacks: true, inverted: true, filter: "minecraft:stone".into(), level: 5, max: 1728, state: true, output: 0 },
            Gadget::Observer { filter: "minecraft:dirt".into(), off_in: 2, output: 15 },
        ] {
            let t = Thing { facing: Dir::East, gadget: g };
            assert_eq!(decode(&encode(&t)), Some(t));
        }
    }
}
