//! The people of the villages and their guards, as mobs.
//!
//! People are the game's villagers in every way (beds, work, trade, children, gossip), only
//! that each kind of village has six looks of its own. Guards are iron golems by nature: they
//! go for monsters, leave players alone and get angry at whoever hits a villager.

use crate::folk_list::BODIES;
use crate::list::STYLES;
use flint_plugin::prelude::*;

pub struct Body {
    pub id: &'static str,
    /// The kind of village they belong to; empty for guards.
    pub style: &'static str,
    /// man, woman, worker, farmer, scholar or elder; for guards their kind.
    pub look: &'static str,
    pub shape: &'static str,
    pub picture: &'static [u8],
}

const FOLK_MOVES: &str = include_str!("../assets/mobs/folk.animation.json");
const GUARD_MOVES: &str = include_str!("../assets/mobs/guard.animation.json");

impl Body {
    pub fn is_guard(&self) -> bool {
        self.style.is_empty()
    }

    pub fn mob(&self) -> CustomMob {
        let shape = MobShape::new(self.shape, self.picture).head("head");
        if self.is_guard() {
            return CustomMob::new(self.id, "Guard", "minecraft:iron_golem")
                .shape(shape.animations(GUARD_MOVES))
                .health(60.0)
                .damage(9.0)
                .speed(0.27)
                // A golem is wider than a person.
                .size(0.9)
                .sounds("", "minecraft:entity.villager.hurt", "minecraft:entity.villager.death")
                .drops_nothing();
        }
        CustomMob::new(self.id, "Villager", "minecraft:villager").shape(shape.animations(FOLK_MOVES))
    }
}

/// Who a mob is, by its kind: `townsfolk:oak_man`.
pub fn who(kind: &str) -> Option<&'static Body> {
    let id = kind.strip_prefix("townsfolk:")?;
    BODIES.iter().find(|b| b.id == id)
}

/// The people of one kind of village.
pub fn of(style: usize) -> impl Iterator<Item = &'static Body> {
    BODIES.iter().filter(move |b| b.style == STYLES[style].id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_six_and_names_are_short() {
        for i in 0..STYLES.len() {
            assert_eq!(of(i).count(), 6, "{}", STYLES[i].id);
            assert!(of(i).all(|b| b.id.starts_with(STYLES[i].code)));
        }
        assert_eq!(BODIES.iter().filter(|b| b.is_guard()).count(), 5);
        // Longer ones make paths in the pack that consoles refuse.
        assert!(BODIES.iter().all(|b| b.id.len() <= 11));
    }
}
