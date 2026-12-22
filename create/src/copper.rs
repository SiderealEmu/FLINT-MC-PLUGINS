//! Copper shingles and tiles (`CopperBlockSet`): they weather like vanilla copper from
//! fresh to exposed, weathered and oxidized; an axe scrapes one stage off, honeycomb
//! waxes them so they stay as they are, and an axe takes the wax off again.
//!
//! Plugins get no random ticks, so the port keeps the places of the copper it has seen put
//! down and gives each a chance to weather every few seconds, at about vanilla's pace
//! (roughly an hour of play from one stage to the next).

use flint_plugin::prelude::*;

use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;

const STAGES: [&str; 4] = ["", "exposed_", "weathered_", "oxidized_"];
/// Every this many ticks each copper block has a 1 in `CHANCE` chance to weather.
const EVERY: u64 = 100;
const CHANCE: u32 = 720;

/// (stage, kind, waxed) of one of the port's copper blocks.
fn parse(id: &str) -> Option<(usize, &str, bool)> {
    let rest = id.strip_prefix("create:")?;
    let (waxed, rest) = match rest.strip_prefix("waxed_") {
        Some(r) => (true, r),
        None => (false, rest),
    };
    let (stage, rest) = STAGES.iter().enumerate().rev().find_map(|(i, p)| rest.strip_prefix(p).filter(|_| !p.is_empty() || i == 0).map(|r| (i, r)))?;
    let kind = match rest {
        "copper_shingles" => "shingles",
        "copper_tiles" => "tiles",
        _ => return None,
    };
    Some((stage, kind, waxed))
}

fn id_of(stage: usize, kind: &str, waxed: bool) -> String {
    format!("create:{}{}copper_{kind}", if waxed { "waxed_" } else { "" }, STAGES[stage])
}

pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let weathers = |s: &str| parse(world::id(s)).is_some_and(|(st, _, w)| !w && st < 3);
    if weathers(new) {
        if c.coppers.insert(k) {
            save_thing(&k, "copper", String::new());
        }
    } else if weathers(old) && c.coppers.remove(&k) {
        delete_thing(&k);
    }
}

pub fn load(c: &mut Create, k: Key) {
    c.coppers.insert(k);
}

fn set(c: &mut Create, k: &Key, id: &str) {
    let pos = state::block_pos(k);
    let old = server::get_block(pos);
    let _ = server::set_block(pos, id);
    // Our own set_block raises no change event: keep the list up to date here.
    block_changed(c, pos, &old, id);
}

pub fn tick(c: &mut Create) {
    if c.tick % EVERY != 0 || c.coppers.is_empty() {
        return;
    }
    let keys: Vec<Key> = c.coppers.iter().copied().collect();
    for k in keys {
        if !world::loaded(&k) || (c.random() * CHANCE as f32) as u32 != 0 {
            continue;
        }
        let s = server::get_block(state::block_pos(&k));
        match parse(world::id(&s)) {
            Some((st, kind, false)) if st < 3 => {
                let next = id_of(st + 1, kind, false);
                set(c, &k, &next);
            }
            _ => {
                c.coppers.remove(&k);
                delete_thing(&k);
            }
        }
    }
}

/// An axe scrapes (or takes the wax off), honeycomb waxes.
pub fn interact(c: &mut Create, player: &Player, k: Key, held: Option<&ItemStack>) -> bool {
    let pos = state::block_pos(&k);
    let s = server::get_block(pos);
    let Some((st, kind, waxed)) = parse(world::id(&s)) else { return false };
    let Some(h) = held else { return false };
    let paper = crate::sandpaper::is_paper(&h.id);
    let (to, sound, particle) = if h.id.ends_with("_axe") || paper {
        if waxed {
            (id_of(st, kind, false), "minecraft:item.axe.wax_off", "minecraft:wax_off")
        } else if st > 0 {
            (id_of(st - 1, kind, false), "minecraft:item.axe.scrape", "minecraft:scrape")
        } else {
            return false;
        }
    } else if h.id == "minecraft:honeycomb" && !waxed {
        if player.game_mode != GameMode::Creative {
            server::take_item(player.id, "minecraft:honeycomb", 1);
        }
        (id_of(st, kind, true), "minecraft:item.honeycomb.wax_on", "minecraft:wax_on")
    } else {
        return false;
    };
    set(c, &k, &to);
    if paper {
        let _ = server::wear_item(player.id, Hand::MainHand, 1);
    }
    server::play_sound(sound, pos.center(), 1.0, 1.0, None);
    let _ = server::spawn_particle(particle, pos.center(), 8, Vec3::new(0.4, 0.4, 0.4), 0.0, None);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(parse("create:copper_tiles"), Some((0, "tiles", false)));
        assert_eq!(parse("create:waxed_weathered_copper_shingles"), Some((2, "shingles", true)));
        assert_eq!(parse("create:oxidized_copper_tiles"), Some((3, "tiles", false)));
        assert_eq!(parse("create:copper_casing"), None);
        assert_eq!(id_of(1, "shingles", true), "create:waxed_exposed_copper_shingles");
    }
}
