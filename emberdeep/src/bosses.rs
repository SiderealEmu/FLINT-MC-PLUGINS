//! The three bosses: who they are, how strong, which attacks they know and what they leave.
//! Nothing here talks to the server; `plugin` does.

use crate::gear;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// An attack. `plugin` says what each does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    /// Three rings of fire (or frost) that run outward, one after the other.
    Rings,
    /// Something falls on every player, where they stood a moment ago.
    Rain,
    /// A row of bursts towards the nearest player.
    Line,
    /// Calls helpers.
    Call,
    /// Jumps at a player far away; the landing hurts.
    Leap,
    /// A burst all around that slows.
    Nova,
    /// Is suddenly behind a player.
    Blink,
    /// Rolls itself up: hardly anything hurts it, and it spits slag. Then it lies open.
    Shell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Fire,
    Frost,
    Slag,
}

pub struct Boss {
    pub id: &'static str,
    pub name: &'static str,
    pub from: &'static str,
    pub sigil: &'static str,
    /// The block beside the crying obsidian of its altar.
    pub ring: &'static str,
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub scale: f64,
    pub element: Element,
    /// Its attacks and the ticks between two of each.
    pub attacks: &'static [(Attack, u64)],
    pub helpers: &'static [&'static str],
    pub gear: &'static [(EquipmentSlot, &'static str)],
    pub heart: &'static str,
    /// What it may leave besides: item and chance.
    pub prizes: &'static [(&'static str, f64)],
    pub roar: &'static str,
    pub greeting: &'static str,
    pub about: &'static str,
}

use Attack::*;
use EquipmentSlot as Slot;

pub static BOSSES: &[Boss] = &[
    Boss {
        id: "cinder_king",
        name: "The Cinder King",
        from: "wither_skeleton",
        sigil: "ember_sigil",
        ring: "minecraft:gilded_blackstone",
        health: 320.0,
        damage: 9.0,
        speed: 0.29,
        scale: 1.9,
        element: Element::Fire,
        attacks: &[(Rings, 180), (Rain, 140), (Leap, 130), (Call, 400)],
        helpers: &["blaze", "wither_skeleton"],
        gear: &[(Slot::Head, "cinder_helmet"), (Slot::Chest, "cinder_chestplate"), (Slot::Legs, "cinder_leggings"), (Slot::Feet, "cinder_boots"), (Slot::MainHand, "kingsbrand")],
        heart: "cinder_heart",
        prizes: &[("kingsbrand", 0.35), ("ember_bow", 0.3), ("cinder_helmet", 0.35)],
        roar: "minecraft:entity.wither.ambient",
        greeting: "Kneel, or burn standing.",
        about: "He sits in the Cinder Citadel. Step over the rings of fire, never stand still under the rain, and stay close: he leaps at those who run.",
    },
    Boss {
        id: "pale_abbot",
        name: "The Pale Abbot",
        from: "evoker",
        sigil: "pale_sigil",
        ring: "minecraft:calcite",
        health: 260.0,
        damage: 6.0,
        speed: 0.5,
        scale: 1.5,
        element: Element::Frost,
        attacks: &[(Line, 90), (Nova, 170), (Blink, 150), (Call, 420)],
        helpers: &["stray", "vindicator"],
        gear: &[(Slot::Head, "rime_helmet")],
        heart: "pale_heart",
        prizes: &[("abbots_crook", 0.35), ("soul_censer", 0.3), ("rime_helmet", 0.35)],
        roar: "minecraft:entity.evoker.prepare_attack",
        greeting: "Hush. The ice is listening.",
        about: "He prays in the Pale Reliquary. Frost runs along the ground towards you; when the snow swirls around him, get away. Kill what he calls first.",
    },
    Boss {
        id: "slagbeast",
        name: "The Slagbeast",
        from: "ravager",
        sigil: "forge_sigil",
        ring: "minecraft:waxed_cut_copper",
        health: 380.0,
        damage: 11.0,
        speed: 0.32,
        scale: 1.15,
        element: Element::Slag,
        attacks: &[(Shell, 420), (Rain, 170), (Leap, 150), (Call, 460)],
        helpers: &["magma_cube"],
        gear: &[],
        heart: "molten_heart",
        prizes: &[("foundry_maul", 0.35), ("smelters_pick", 0.35), ("gale_horn", 0.3)],
        roar: "minecraft:entity.ravager.roar",
        greeting: "Something in the furnace turns its head.",
        about: "It sleeps in the core of the Ember Foundry. When its shell glows, blades slide off and slag flies: wait. When it cools, its shell cracks, and every blow counts half again.",
    },
];

pub fn named(id: &str) -> Option<usize> {
    BOSSES.iter().position(|b| b.id == id)
}

/// The boss an altar and a sigil call: `ring` is the block beside the crying obsidian.
pub fn called_by(sigil: &str, ring: &str) -> Option<usize> {
    let sigil = sigil.strip_prefix("emberdeep:")?;
    let ring = ring.split('[').next().unwrap_or(ring);
    BOSSES.iter().position(|b| b.sigil == sigil && b.ring == ring)
}

pub fn is_sigil(item: &str) -> bool {
    item.strip_prefix("emberdeep:").is_some_and(|s| BOSSES.iter().any(|b| b.sigil == s))
}

impl Boss {
    pub fn max_health(&self, strength: f64, players: usize, per_player: f64) -> f64 {
        (self.health * strength * (1.0 + per_player * players.saturating_sub(1) as f64)).round().clamp(1.0, 1024.0)
    }

    /// The mob's data (SNBT) that makes it the boss.
    pub fn data(&self, max_health: f64, strength: f64) -> String {
        let attrs: Vec<String> = [
            ("max_health", max_health),
            ("attack_damage", self.damage * strength),
            ("movement_speed", self.speed),
            ("scale", self.scale),
            ("follow_range", 48.0),
            ("knockback_resistance", 1.0),
            ("step_height", 1.6),
        ]
        .iter()
        .map(|(n, v)| format!("{{id:\"minecraft:{n}\",base:{v:.3}d}}"))
        .collect();
        format!("{{CustomName:\"§6{}\",CustomNameVisible:1b,CanPickUpLoot:0b,PersistenceRequired:1b,attributes:[{}],Health:{max_health:.1}f}}", self.name, attrs.join(","))
    }

    /// What each player who fought it gets.
    pub fn loot(&self, rng: &mut Rng) -> Vec<ItemStack> {
        let shard = if self.element == Element::Frost { "rime_shard" } else { "ember_shard" };
        let mut out = vec![gear::stack(self.heart, 1), gear::stack(shard, rng.between(6, 12)), ItemStack::new("minecraft:diamond", rng.between(2, 5))];
        if rng.chance(0.5) {
            out.push(ItemStack::new("minecraft:ancient_debris", rng.between(1, 3)));
        }
        for (item, chance) in self.prizes {
            if rng.chance(*chance) {
                out.push(gear::stack(item, 1));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_altar_answers_its_own_sigil() {
        for (i, b) in BOSSES.iter().enumerate() {
            let sigil = format!("emberdeep:{}", b.sigil);
            assert!(is_sigil(&sigil));
            assert_eq!(called_by(&sigil, b.ring), Some(i));
            assert_eq!(BOSSES.iter().filter(|o| called_by(&sigil, o.ring).is_some()).count(), 1);
            for item in b.gear.iter().map(|g| g.1).chain(b.prizes.iter().map(|p| p.0)).chain([b.heart, b.sigil]) {
                assert!(gear::ITEMS.iter().any(|i| i.0 == item), "{item}");
            }
        }
        assert_eq!(called_by("minecraft:stone", "minecraft:calcite"), None);
    }

    #[test]
    fn more_players_make_more_health() {
        let b = &BOSSES[0];
        assert_eq!(b.max_health(1.0, 1, 0.5), 320.0);
        assert_eq!(b.max_health(1.0, 3, 0.5), 640.0);
        assert_eq!(b.max_health(50.0, 9, 0.5), 1024.0, "the most the game allows");
    }

    #[test]
    fn everybody_gets_a_heart() {
        let mut rng = Rng::new(3);
        assert!((0..50).all(|_| BOSSES.iter().all(|b| b.loot(&mut rng)[0].id == format!("emberdeep:{}", b.heart))));
    }
}
