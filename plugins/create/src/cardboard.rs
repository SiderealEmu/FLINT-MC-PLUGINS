//! Cardboard armour (`CardboardArmorHandler`, Create 6): a player sneaking in all four
//! pieces hides as a box. Create makes them unseen to mobs; Flint gives plugins no say in
//! what mobs target, so here they turn invisible (mobs then see them from much closer only).

pub const SWORD: &str = "create:cardboard_sword";

use flint_plugin::prelude::*;

const PIECES: [(usize, &str); 4] = [(36, "create:cardboard_boots"), (37, "create:cardboard_leggings"), (38, "create:cardboard_chestplate"), (39, "create:cardboard_helmet")];

/// `testForStealth`.
pub fn hidden(p: &Player) -> bool {
    if !p.sneaking || server::get_flight(p.id).is_some_and(|f| f.flying) {
        return false;
    }
    let inv = server::inventory(p.id);
    PIECES.iter().all(|(slot, id)| inv.get(*slot).and_then(|s| s.as_ref()).is_some_and(|s| s.id == *id))
}

pub fn tick(c: &mut crate::plugin::Create) {
    if c.tick % 10 != 3 {
        return;
    }
    for p in crate::world::players().iter() {
        if hidden(p) {
            server::add_effect(p.id, &Effect { id: "minecraft:invisibility".into(), amplifier: 0, duration: 15, particles: false });
            crate::advancements::award(c, &p.name, "cardboard_armor");
        }
    }
}
