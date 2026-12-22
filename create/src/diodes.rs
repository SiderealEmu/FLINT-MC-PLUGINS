//! Brass diodes, latches and the rose quartz lamp (`content/redstone/diodes`,
//! `content/redstone/rail`, `RoseQuartzLampBlock`).
//!
//! Diodes hear the signal at their back and give theirs from the front only, as a
//! repeater does:
//! - the pulse repeater gives a short pulse a set time after its input comes on;
//! - the pulse extender keeps its output on for a set time after its input goes off;
//! - the pulse timer, while unpowered, gives a short pulse every set time.
//!
//! The delay (`BrassDiodeScrollValueBehaviour`) starts at 2 ticks for the repeater and
//! extender and 20 for the timer; using a wrench or an empty hand on a diode makes it one
//! step longer, sneaking one step shorter, and `/create delay x y z <ticks>` sets it.
//!
//! The powered latch turns on from its back and off from either side; the toggle latch
//! switches at each new signal at its back. Both switch when used by hand, and give their
//! state from the front.
//!
//! A rose quartz lamp lights when it is given a new signal, and puts out the lamps joined
//! to it; a lit lamp gives a signal of 15 to the blocks round it.

use std::collections::{HashSet, VecDeque};

use flint_plugin::prelude::*;

use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

pub const REPEATER: &str = "create:pulse_repeater";
pub const EXTENDER: &str = "create:pulse_extender";
pub const TIMER: &str = "create:pulse_timer";
pub const LATCH: &str = "create:powered_latch";
pub const TOGGLE: &str = "create:powered_toggle_latch";
pub const LAMP: &str = "create:rose_quartz_lamp";
pub const LAMP_LIT: &str = "create:rose_quartz_lamp_lit";
/// How long a pulse lasts.
const PULSE: u32 = 2;
const MAX_DELAY: u32 = 60 * 20 * 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Repeater,
    Extender,
    Timer,
    Latch,
    Toggle,
}

#[derive(Clone, Debug)]
pub struct Diode {
    pub what: What,
    pub delay: u32,
    /// Ticks left on the current count (to the pulse, the end of the hold, the next beat).
    pub left: u32,
    /// Ticks left of a pulse being given.
    pub pulse: u32,
    pub input: bool,
    pub on: bool,
}

fn what_of(id: &str) -> Option<What> {
    Some(match id {
        REPEATER => What::Repeater,
        EXTENDER => What::Extender,
        TIMER => What::Timer,
        LATCH => What::Latch,
        TOGGLE => What::Toggle,
        _ => return None,
    })
}

fn kind_name(w: What) -> &'static str {
    match w {
        What::Repeater => "repeater",
        What::Extender => "extender",
        What::Timer => "timer",
        What::Latch => "latch",
        What::Toggle => "toggle",
    }
}

fn to_direction(d: Dir) -> Direction {
    match d {
        Dir::Down => Direction::Down,
        Dir::Up => Direction::Up,
        Dir::North => Direction::North,
        Dir::South => Direction::South,
        Dir::West => Direction::West,
        Dir::East => Direction::East,
    }
}

/// Which way the diode's front faces (its output); its input is the side behind.
fn facing(pos: BlockPos) -> Dir {
    let s = server::get_block(pos);
    world::prop(&s, "facing").and_then(Dir::from_name).unwrap_or(Dir::North)
}

fn save(c: &Create, k: &Key) {
    let Some(d) = c.diodes.get(k) else { return };
    save_thing(k, "diode", format!("{}|{}|{}|{}|{}|{}", kind_name(d.what), d.delay, d.left, d.pulse, d.input as u8, d.on as u8));
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let p: Vec<&str> = data.split('|').collect();
    let n = |i: usize| p.get(i).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let what = match p.first().copied().unwrap_or("") {
        "repeater" => What::Repeater,
        "extender" => What::Extender,
        "timer" => What::Timer,
        "latch" => What::Latch,
        "toggle" => What::Toggle,
        _ => return,
    };
    c.diodes.insert(k, Diode { what, delay: n(1).max(1), left: n(2), pulse: n(3), input: n(4) == 1, on: n(5) == 1 });
}

/// Gives the diode's output from its front (and nothing elsewhere).
fn output(k: &Key, on: bool) {
    let pos = state::block_pos(k);
    let f = facing(pos);
    let _ = server::set_side_redstone_output(pos, to_direction(f), if on { 15 } else { 0 });
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (was, is) = (what_of(world::id(old)), what_of(world::id(new)));
    if was.is_some() && is != was {
        c.diodes.remove(&k);
        delete_thing(&k);
    }
    if let Some(w) = is {
        if was != Some(w) {
            let delay = if w == What::Timer { 20 } else { 2 };
            c.diodes.insert(k, Diode { what: w, delay, left: delay, pulse: 0, input: false, on: false });
            save(c, &k);
            c.diodes_check.push(k);
        }
    }
    // Lamps.
    let lamp = |s: &str| matches!(world::id(s), LAMP | LAMP_LIT);
    if lamp(old) && !lamp(new) {
        c.lamps.remove(&k);
    } else if lamp(new) {
        c.lamps.insert(k, world::id(new) == LAMP_LIT);
        if world::id(new) == LAMP_LIT {
            let _ = server::set_redstone_output(pos, 15);
        }
    }
}

/// The signal at a diode's back, and at its sides.
fn inputs(k: &Key) -> (bool, bool) {
    let pos = state::block_pos(k);
    let f = facing(pos);
    let back = f.opposite();
    // The power the block on that side gives towards the diode.
    let at = |d: Dir| server::side_redstone_power(pos, to_direction(d)) > 0;
    let sides = [f.cw(), f.ccw()];
    (at(back), sides.iter().any(|d| at(*d)))
}

/// What a diode hears at its back and sides (read each tick).
pub fn redstone(c: &mut Create, k: Key) {
    if !c.diodes.contains_key(&k) {
        return;
    }
    let (back, side) = inputs(&k);
    let d = c.diodes.get_mut(&k).unwrap();
    let before = (d.on || d.pulse > 0, d.input, d.on, d.left);
    let rising = back && !d.input;
    let falling = !back && d.input;
    d.input = back;
    match d.what {
        What::Repeater => {
            if rising {
                d.left = d.delay;
            }
        }
        What::Extender => {
            if back {
                d.on = true;
                d.left = 0;
            } else if falling {
                d.left = d.delay;
            }
        }
        What::Timer => {
            if rising {
                // Powered, the timer stops and starts again from the top.
                d.left = d.delay;
                d.pulse = 0;
            }
        }
        What::Latch => {
            if back && !side {
                d.on = true;
            } else if side && !back {
                d.on = false;
            }
        }
        What::Toggle => {
            if rising {
                d.on = !d.on;
            }
        }
    }
    let on = d.on || d.pulse > 0;
    let after = (on, d.input, d.on, d.left);
    if after != before {
        save(c, &k);
    }
    if on != before.0 {
        output(&k, on);
    }
}

pub fn tick(c: &mut Create) {
    let fresh: HashSet<Key> = std::mem::take(&mut c.diodes_check).into_iter().collect();
    let all: Vec<Key> = c.diodes.keys().copied().collect();
    for k in all {
        if fresh.contains(&k) {
            // Just placed: start from no output.
            output(&k, false);
        }
        redstone(c, k);
    }
    let keys: Vec<Key> = c.diodes.keys().copied().collect();
    for k in keys {
        let d = c.diodes.get_mut(&k).unwrap();
        let before = d.on || d.pulse > 0;
        match d.what {
            What::Repeater => {
                if d.pulse > 0 {
                    d.pulse -= 1;
                }
                if d.input && d.left > 0 {
                    d.left -= 1;
                    if d.left == 0 {
                        d.pulse = PULSE;
                    }
                }
            }
            What::Extender => {
                if !d.input && d.on {
                    if d.left == 0 {
                        d.on = false;
                    } else {
                        d.left -= 1;
                    }
                }
            }
            What::Timer => {
                if d.pulse > 0 {
                    d.pulse -= 1;
                }
                if !d.input {
                    if d.left <= 1 {
                        d.left = d.delay;
                        d.pulse = PULSE;
                    } else {
                        d.left -= 1;
                    }
                }
            }
            What::Latch | What::Toggle => {}
        }
        let after = d.on || d.pulse > 0;
        if after != before {
            output(&k, after);
            save(c, &k);
        }
    }
    // Lamps: a new signal lights one and puts out the others joined to it.
    if c.tick % 2 == 0 {
        lamp_tick(c);
    }
}

fn lamp_tick(c: &mut Create) {
    let keys: Vec<Key> = c.lamps.keys().copied().collect();
    for k in keys {
        let pos = state::block_pos(&k);
        // The power from outside: not counting the lamps joined to it, which a lit lamp
        // powers.
        let outside = crate::kinetics::Dir::ALL.into_iter().any(|d| {
            let n = (k.0, k.1.offset(d));
            !c.lamps.contains_key(&n) && server::side_redstone_power(pos, to_direction(d)) > 0
        });
        let was = c.lamp_input.contains(&k);
        if outside && !was {
            c.lamp_input.insert(k);
            light_alone(c, k);
        } else if !outside && was {
            c.lamp_input.remove(&k);
        }
    }
}

fn light_alone(c: &mut Create, k: Key) {
    let mut seen = HashSet::from([k]);
    let mut queue = VecDeque::from([k]);
    while let Some(p) = queue.pop_front() {
        for d in Dir::ALL {
            let n = (p.0, p.1.offset(d));
            if c.lamps.contains_key(&n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    for n in seen {
        let lit = n == k;
        if c.lamps.get(&n) == Some(&lit) {
            continue;
        }
        let pos = state::block_pos(&n);
        let _ = server::set_block(pos, if lit { LAMP_LIT } else { LAMP });
        let _ = server::set_redstone_output(pos, if lit { 15 } else { 0 });
        c.lamps.insert(n, lit);
    }
    server::play_sound("minecraft:block.amethyst_block.chime", state::block_pos(&k).center(), 1.0, 1.0, None);
}

/// Using a diode: a latch switches; a timed one gets one step longer (shorter sneaking).
/// A lamp used by hand lights alone.
pub fn interact(c: &mut Create, player: &Player, k: Key) -> bool {
    if let Some(lit) = c.lamps.get(&k).copied() {
        if !lit {
            light_alone(c, k);
        }
        return true;
    }
    let Some(d) = c.diodes.get_mut(&k) else { return false };
    match d.what {
        What::Latch | What::Toggle => d.on = !d.on,
        _ => {
            let step = step_for(d.delay);
            d.delay = if player.sneaking { d.delay.saturating_sub(step).max(2) } else { (d.delay + step).min(MAX_DELAY) };
            player.send_action_bar(&format!("§6Delay§7: §f{}", show_delay(d.delay)));
        }
    }
    let on = d.on || d.pulse > 0;
    save(c, &k);
    output(&k, on);
    true
}

/// `BrassDiodeScrollValueBehaviour`: ticks, then seconds, then minutes.
fn step_for(delay: u32) -> u32 {
    if delay < 20 {
        1
    } else if delay < 20 * 60 {
        20
    } else {
        20 * 60
    }
}

fn show_delay(t: u32) -> String {
    if t < 20 {
        format!("{t} ticks")
    } else if t < 20 * 60 {
        format!("{:.1}s", t as f32 / 20.0)
    } else {
        format!("{}m {}s", t / 1200, t % 1200 / 20)
    }
}

pub fn set_delay(c: &mut Create, k: &Key, ticks: u32) -> bool {
    let Some(d) = c.diodes.get_mut(k) else { return false };
    if matches!(d.what, What::Latch | What::Toggle) {
        return false;
    }
    d.delay = ticks.clamp(2, MAX_DELAY);
    save(c, k);
    true
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    if let Some(lit) = c.lamps.get(k) {
        return Some(format!("§6Rose Quartz Lamp§7: {}", if *lit { "§alit" } else { "off" }));
    }
    let d = c.diodes.get(k)?;
    let name = match d.what {
        What::Repeater => "Pulse Repeater",
        What::Extender => "Pulse Extender",
        What::Timer => "Pulse Timer",
        What::Latch => "Powered Latch",
        What::Toggle => "Powered Toggle Latch",
    };
    let on = d.on || d.pulse > 0;
    Some(match d.what {
        What::Latch | What::Toggle => format!("§6{name}§7: {}", if on { "§aon" } else { "off" }),
        _ => format!("§6{name}§7: delay §f{} §7| {}", show_delay(d.delay), if on { "§aon" } else { "off" }),
    })
}
