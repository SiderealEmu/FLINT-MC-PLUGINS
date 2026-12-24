//! The extendo grip (`content/equipment/extendoGrip`).
//!
//! Held in either hand it lets its holder reach 3 blocks further; one in each hand, 5
//! (`ExtendoGripItem.singleRangeAttributeModifier`, `doubleRangeAttributeModifier`). It
//! works through the reach attributes, set with the game's own `/attribute`.

use crate::plugin::Create;
use flint_plugin::prelude::*;

pub const GRIP: &str = "create:extendo_grip";
const MODIFIER: &str = "create:extendo_grip";
const OFF_HAND: usize = 40;

/// How much further a player reaches with `grips` grips in hand.
pub fn bonus(grips: usize) -> u8 {
    match grips {
        0 => 0,
        1 => 3,
        _ => 5,
    }
}

fn apply(name: &str, bonus: u8) {
    for attr in ["minecraft:block_interaction_range", "minecraft:entity_interaction_range"] {
        server::run_command(&format!("attribute {name} {attr} modifier remove {MODIFIER}"));
        if bonus > 0 {
            server::run_command(&format!("attribute {name} {attr} modifier add {MODIFIER} {bonus} add_value"));
        }
    }
}

/// Every few ticks: who holds grips.
pub fn tick(c: &mut Create) {
    // (In the same ticks as `visuals`, which asks for the players too.)
    if c.tick % 5 != 3 {
        return;
    }
    let players = crate::world::players();
    c.reach.retain(|id, _| players.iter().any(|p| p.id == *id));
    for p in players.iter() {
        let main = p.held_item.as_ref().is_some_and(|s| s.id == GRIP);
        let off = server::inventory(p.id).get(OFF_HAND).and_then(|s| s.as_ref()).is_some_and(|s| s.id == GRIP);
        let want = bonus(main as usize + off as usize);
        let had = c.reach.get(&p.id).copied().unwrap_or(0);
        if want != had {
            apply(&p.name, want);
            if want == 0 {
                c.reach.remove(&p.id);
            } else {
                c.reach.insert(p.id, want);
            }
        }
    }
}

/// The plugins stop: nobody keeps the reach.
pub fn clear(c: &mut Create) {
    for p in server::online_players() {
        if c.reach.contains_key(&p.id) {
            apply(&p.name, 0);
        }
    }
    c.reach.clear();
}

#[cfg(test)]
mod tests {
    #[test]
    fn reach() {
        assert_eq!(super::bonus(0), 0);
        assert_eq!(super::bonus(1), 3);
        assert_eq!(super::bonus(2), 5);
    }
}
