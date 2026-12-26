//! The kinds of sailor, and what they say. Their shapes come from `tools/broadside/crew.py`.

use flint_plugin::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Good,
    Bad,
}

pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub side: Side,
    /// In half hearts.
    pub health: f64,
    /// What a blow with a blade does.
    pub blow: f32,
    /// The hand gun of Powderkeg they fire, if they do, and how strong it is next to a player's.
    pub gun: &'static str,
    pub might: f64,
}

pub const KINDS: &[Kind] = &[
    Kind { id: "tar1", name: "Sailor", side: Side::Good, health: 20.0, blow: 4.0, gun: "musket", might: 0.3 },
    Kind { id: "tar2", name: "Sailor", side: Side::Good, health: 20.0, blow: 4.0, gun: "blunderbuss", might: 0.3 },
    Kind { id: "tar3", name: "Sailor", side: Side::Good, health: 20.0, blow: 4.0, gun: "pistol", might: 0.4 },
    Kind { id: "marine", name: "Marine", side: Side::Good, health: 28.0, blow: 5.0, gun: "musket", might: 0.4 },
    Kind { id: "captain", name: "Navy Captain", side: Side::Good, health: 44.0, blow: 6.0, gun: "pistol", might: 0.5 },
    Kind { id: "merchant", name: "Merchant", side: Side::Good, health: 30.0, blow: 3.0, gun: "pistol", might: 0.3 },
    Kind { id: "bones1", name: "Pale Sailor", side: Side::Bad, health: 18.0, blow: 4.0, gun: "musket", might: 0.3 },
    Kind { id: "bones2", name: "Pale Sailor", side: Side::Bad, health: 18.0, blow: 4.0, gun: "blunderbuss", might: 0.3 },
    Kind { id: "bonecapt", name: "Pale Captain", side: Side::Bad, health: 50.0, blow: 7.0, gun: "pistol", might: 0.5 },
    Kind { id: "admiral", name: "The Pale Admiral", side: Side::Bad, health: 160.0, blow: 9.0, gun: "ducksfoot", might: 0.4 },
];

pub fn kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// The kind of a mob, if it is one of ours: `broadside:tar1`.
pub fn of(mob: &str) -> Option<&'static Kind> {
    kind(mob.strip_prefix(crate::ID)?.strip_prefix(':')?)
}

macro_rules! shape {
    ($id:literal) => {
        MobShape::new(include_str!(concat!("../assets/mobs/", $id, ".geo.json")), include_bytes!(concat!("../assets/mobs/", $id, ".png")))
    };
}

fn shape(id: &str) -> MobShape {
    let s = match id {
        "tar1" => shape!("tar1"),
        "tar2" => shape!("tar2"),
        "tar3" => shape!("tar3"),
        "marine" => shape!("marine"),
        "captain" => shape!("captain"),
        "merchant" => shape!("merchant"),
        "bones1" => shape!("bones1"),
        "bones2" => shape!("bones2"),
        "bonecapt" => shape!("bonecapt"),
        _ => shape!("admiral"),
    };
    s.animations(include_str!("../assets/mobs/crew.animation.json")).head("head")
}

impl Kind {
    pub fn is_captain(&self) -> bool {
        matches!(self.id, "captain" | "merchant" | "bonecapt" | "admiral")
    }

    pub fn mob(&self) -> CustomMob {
        let (like, sounds) = match self.side {
            Side::Good => ("minecraft:pillager", ["", "minecraft:entity.villager.hurt", "minecraft:entity.villager.death"]),
            Side::Bad => ("minecraft:skeleton", ["minecraft:entity.skeleton.ambient", "minecraft:entity.skeleton.hurt", "minecraft:entity.skeleton.death"]),
        };
        let m = CustomMob::new(self.id, self.name, like)
            .shape(shape(self.id))
            .health(self.health)
            .damage(self.blow as f64)
            .speed(0.26)
            .attribute("minecraft:step_height", 1.1)
            .attribute("minecraft:follow_range", 24.0)
            .attribute("minecraft:knockback_resistance", if self.is_captain() { 0.7 } else { 0.3 })
            .data("{PersistenceRequired:1b,CanPickUpLoot:0b}")
            .burns_in_daylight(false)
            .experience(if self.id == "admiral" { 120 } else if self.is_captain() { 25 } else { 6 })
            .sounds(sounds[0], sounds[1], sounds[2])
            .drops_nothing();
        match (self.side, self.id) {
            (_, "admiral") => m.drops("broadside:ensign", 1, 1).size(1.2),
            (_, "bonecapt") => m.drops("broadside:ensign", 1, 1).drops("minecraft:bone", 1, 3),
            (Side::Bad, _) => m.drops("minecraft:bone", 0, 2).may_drop("powderkeg:paper_cartridge", 0.3).may_drop("minecraft:gunpowder", 0.3),
            (Side::Good, _) => m.may_drop("minecraft:bread", 0.3).may_drop("minecraft:emerald", 0.2),
        }
    }
}

/// What a sailor says to a player who speaks to them.
pub const SAILOR: &[&str] = &[
    "Watch your step, the deck's wet. It's always wet.",
    "Captain's the one with the hat.",
    "You see a black sail, you tell somebody. Loudly.",
    "I signed up to see the world. It's mostly blue.",
    "Don't touch the ropes. Every one of them is holding up something heavy.",
    "Fought a skeleton once. No stomach for it, those fellows.",
    "Grub's biscuit. Yesterday was biscuit too.",
    "Stand clear when she fires. The gun comes back at you.",
    "If we go down, I'm holding on to the barrel. That's MY barrel.",
    "Holes are fine. It's the water behind them I mind.",
];

/// And in a fight.
pub const BUSY: &[&str] = &["Not now!", "Get your head down!", "Either help or get below!", "Bit busy!"];

/// What a captain knows when there is no ship to tell of.
pub const NEWS: &[&str] = &[
    "Quiet out here. I don't like quiet.",
    "The Pale Fleet comes out at night, mostly. By day you see the sails first, at least.",
    "Their flagship is the Pale Lady. If you see her and there are fewer than four of you, you didn't see her.",
    "Skeletons sink like anybody else. Aim low, at the waterline, and keep at it.",
    "Take the crew and you can keep the ship. That's the law of the sea. I may have made it up.",
    "A gun that points at you is a gun that isn't loaded yet, if you're quick. If you aren't, never mind.",
    "Their captains carry a flag. Bring me one and we'll talk about what it's worth.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fit_consoles_and_guns_are_there() {
        let arms = include_str!("../../powderkeg/src/arms.rs");
        for k in KINDS {
            assert!(k.id.len() <= 10, "{}", k.id);
            assert!(arms.contains(&format!("\"{}\"", k.gun)), "{}", k.gun);
            assert_eq!(of(&format!("broadside:{}", k.id)).map(|k| k.id), Some(k.id));
        }
        assert!(of("minecraft:pillager").is_none());
    }
}
