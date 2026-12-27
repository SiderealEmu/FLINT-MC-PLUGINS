//! The steam whistle (`content/decoration/steamWhistle`).
//!
//! A whistle on a fluid tank's side (or on top of it) blows while it has a redstone signal and
//! the tank is a working boiler with heat under it. Using another whistle on it adds half a
//! block of pipe above (up to six blocks), each half a semitone lower; the wrench changes its
//! size (small, medium, large: an octave apart).

use crate::kinetics::Dir;
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

pub const WHISTLE: &str = "create:steam_whistle";
pub const EXTENSION: &str = "create:steam_whistle_extension";
/// `incrementSize`: up to six blocks of pipe, each two halves.
const MAX_HALVES: u8 = 12;
const SIZES: [&str; 3] = ["small", "medium", "large"];

#[derive(Clone, Debug, PartialEq)]
pub struct Whistle {
    /// The way its front faces (away from the tank it hangs on).
    pub facing: Dir,
    /// 0 small, 1 medium, 2 large (`WhistleSize`).
    pub size: u8,
    /// Halves of pipe above it: its pitch, in semitones down (`updatePitch`).
    pub halves: u8,
    pub powered: bool,
}

fn encode(w: &Whistle) -> String {
    format!("{}|{}|{}|{}", w.facing.name(), w.size, w.halves, w.powered as u8)
}

fn decode(s: &str) -> Option<Whistle> {
    let p: Vec<&str> = s.split('|').collect();
    Some(Whistle {
        facing: Dir::from_name(p.first()?)?,
        size: p.get(1)?.parse().ok()?,
        halves: p.get(2)?.parse().ok()?,
        powered: p.get(3) == Some(&"1"),
    })
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    if let Some(w) = decode(data) {
        c.whistles.insert(k, w);
    }
}

fn save(c: &Create, k: &Key) {
    if let Some(w) = c.whistles.get(k) {
        save_thing(k, "whistle", encode(w));
    }
}

/// The tank a whistle is on (`getAttachedDirection`): behind it, or under it.
fn tank_of(c: &Create, k: &Key, w: &Whistle) -> Option<Key> {
    for d in [w.facing.opposite(), Dir::Down] {
        if let Some(t) = c.tank_of.get(&(k.0, k.1.offset(d))) {
            return Some(*t);
        }
    }
    None
}

/// How many whistles each tank (by its lowest corner) has on it.
pub fn attached(c: &Create) -> HashMap<Key, u32> {
    let mut out = HashMap::new();
    for (k, w) in &c.whistles {
        if let Some(t) = tank_of(c, k, w) {
            *out.entry(t).or_default() += 1;
        }
    }
    out
}

/// A block changed: whistles come and go; a pipe taken away shortens its whistle.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == WHISTLE && n != WHISTLE {
        c.whistles.remove(&k);
        delete_thing(&k);
        // Its pipe goes with it.
        let mut p = pos.offset(0, 1, 0);
        while world::id(&server::get_block(p)) == EXTENSION {
            let _ = server::set_block(p, "minecraft:air");
            p = p.offset(0, 1, 0);
        }
    }
    if n == WHISTLE && !c.whistles.contains_key(&k) {
        let facing = world::prop(new, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
        c.whistles.insert(k, Whistle { facing, size: 1, halves: 0, powered: world::powered(&k) });
        save(c, &k);
    }
    if o == EXTENSION && n != EXTENSION {
        // Find the whistle under it: the pipe ends below the gap.
        let mut p = pos.offset(0, -1, 0);
        let mut blocks = 0;
        while world::id(&server::get_block(p)) == EXTENSION {
            p = p.offset(0, -1, 0);
            blocks += 1;
        }
        let wk = state::key(&p);
        if let Some(w) = c.whistles.get_mut(&wk) {
            w.halves = w.halves.min(blocks * 2);
            save(c, &wk);
        }
    }
}

/// The whistle at the bottom of a pipe, or the whistle itself.
fn root(c: &Create, k: &Key) -> Option<Key> {
    let mut p = k.1;
    for _ in 0..8 {
        if c.whistles.contains_key(&(k.0, p)) {
            return Some((k.0, p));
        }
        if world::id(&server::get_block(state::block_pos(&(k.0, p)))) != EXTENSION {
            return None;
        }
        p = p.add(0, -1, 0);
    }
    None
}

/// Right-click with a whistle (`incrementSize`: half a pipe more) or a wrench (the next
/// size). True when it was used.
pub fn interact(c: &mut Create, player: &Player, k: Key, held: &str, wrench: bool) -> bool {
    let Some(wk) = root(c, &k) else { return false };
    let pos = state::block_pos(&wk);
    if wrench {
        let w = c.whistles.get_mut(&wk).unwrap();
        w.size = (w.size + 1) % 3;
        server::send_action_bar(player.id, &format!("§6Steam Whistle§7: §f{}", SIZES[w.size as usize]));
        save(c, &wk);
        return true;
    }
    if held != WHISTLE {
        return false;
    }
    let w = c.whistles.get_mut(&wk).unwrap();
    if w.halves >= MAX_HALVES {
        return true;
    }
    let block = pos.offset(0, (w.halves / 2 + 1) as i32, 0);
    if w.halves % 2 == 0 {
        // A new block of pipe, where there is room.
        let here = world::id(&server::get_block(block)).to_string();
        if here != "minecraft:air" && here != EXTENSION {
            return true;
        }
        if server::set_block(block, EXTENSION).is_err() {
            return true;
        }
    }
    let w = c.whistles.get_mut(&wk).unwrap();
    w.halves += 1;
    let f = 2f32.powf(-(w.halves as f32) / 12.0);
    server::play_sound("minecraft:block.note_block.xylophone", block.center(), 0.5, f.max(0.5), None);
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, WHISTLE, 1);
    }
    save(c, &wk);
    true
}

/// A whistle hears the redstone round it.
pub fn redstone(c: &mut Create, k: Key, power: u8) {
    if let Some(w) = c.whistles.get_mut(&k) {
        if w.powered != (power > 0) {
            w.powered = power > 0;
            save(c, &k);
        }
    }
}

/// Whistles with steam and a signal blow (`tickAudio`): a note at their pitch, in their
/// size's octave, and a jet of steam out of the front.
pub fn tick(c: &mut Create) {
    if c.whistles.is_empty() || c.tick % 4 != 0 {
        return;
    }
    // `BoilerData.checkPipeOrganAdvancement`: twelve whistles of different pitches on one tank.
    if c.tick % 100 == 0 {
        let mut pitches: HashMap<Key, HashSet<(u8, u8)>> = HashMap::new();
        for (k, w) in &c.whistles {
            if let Some(t) = tank_of(c, k, w) {
                pitches.entry(t).or_default().insert((w.size, w.halves));
            }
        }
        for (t, p) in pitches {
            if p.len() >= 12 {
                crate::advancements::note(&t, "pipe_organ");
            }
        }
    }
    let blowing: Vec<(Key, Whistle)> = c
        .whistles
        .iter()
        .filter(|(k, w)| w.powered && world::loaded(k) && tank_of(c, k, w).is_some_and(|t| crate::steam::steaming(c, &t)))
        .map(|(k, w)| (*k, w.clone()))
        .collect();
    for (k, w) in blowing {
        crate::advancements::note(&k, "steam_whistle");
        let at = state::block_pos(&k).center();
        let f = 2f32.powf(-(w.halves as f32) / 12.0);
        let sound = match w.size {
            0 => "minecraft:block.note_block.chime",
            1 => "minecraft:block.note_block.flute",
            _ => "minecraft:block.note_block.didgeridoo",
        };
        server::play_sound(sound, at, 2.0, f.max(0.5), None);
        let o = crate::kinetics::Pos::new(0, 0, 0).offset(w.facing);
        let jet = at.offset(o.x as f64 * 0.5, 0.3, o.z as f64 * 0.5);
        let _ = server::spawn_particle("minecraft:cloud", jet, 3, Vec3::new(0.05, 0.2, 0.05), 0.04, None);
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let wk = root(c, k)?;
    let w = c.whistles.get(&wk)?;
    const NOTES: [&str; 12] = ["F#", "F", "E", "D#", "D", "C#", "C", "B", "A#", "A", "G#", "G"];
    let on = match tank_of(c, &wk, w) {
        Some(t) if crate::steam::steaming(c, &t) => "§asteam",
        Some(_) => "§7no steam",
        None => "§cnot on a fluid tank",
    };
    Some(format!(
        "§6Steam Whistle§7: §f{} §7| pitch §f{} §7| {on} §7| {}",
        SIZES[w.size as usize],
        NOTES[w.halves as usize % 12],
        if w.powered { "§apowered" } else { "§7unpowered" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving() {
        let w = Whistle { facing: Dir::West, size: 2, halves: 7, powered: true };
        assert_eq!(decode(&encode(&w)), Some(w));
    }
}
