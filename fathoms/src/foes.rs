//! The two bosses and the champion: how strong they are, which attacks they know and what they
//! leave. Nothing here talks to the server; `fight` does.

use crate::creatures::shape;
use crate::gear;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// An attack. `fight` says what each does. Under water nobody jumps or takes cover: what is
/// announced has a place in the water, and one swims out of it, above it or below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    /// Water boils where every player is, and at places around them.
    Spouts,
    /// Draws everyone in, then bites.
    Whirl,
    /// A cloud of ink. When it clears, the thing is somewhere else.
    Ink,
    /// An arm holds a player until somebody strikes the arm.
    Grab,
    /// Calls helpers.
    Call,
    /// Pearls fly in a row towards a player.
    Pearls,
    /// The tide comes in at one height, all across: up or down.
    Tide,
    /// Is suddenly behind a player.
    Veil,
    /// Closes its shell: hardly anything hurts it. Then it lies open.
    Shell,
    /// Draws strength from its helpers, if they live.
    Feast,
    /// A burst all around.
    Nova,
    /// A row of bursts along the floor, on foot.
    Drill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Ink,
    Pearl,
    Steam,
}

pub struct Foe {
    /// Also the name of its mob, its shape and its picture.
    pub id: &'static str,
    pub name: &'static str,
    pub like: &'static str,
    /// The block under the bell that calls it; none for the champion, who is simply there.
    pub mark: Option<&'static str>,
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub scale: f64,
    pub element: Element,
    /// Its attacks and the ticks between two of each.
    pub attacks: &'static [(Attack, u64)],
    pub helpers: &'static [&'static str],
    /// What it always leaves.
    pub trophy: &'static str,
    /// What it may leave besides: item and chance. A boss's first is certain the first time.
    pub prizes: &'static [(&'static str, f64)],
    pub sounds: [&'static str; 3],
    pub roar: &'static str,
    pub greeting: &'static str,
    pub about: &'static str,
}

use Attack::*;

pub static FOES: &[Foe] = &[
    Foe {
        id: "kraken",
        name: "The Kraken",
        // Never moves by itself; it only needs a body that can be hit.
        like: "minecraft:iron_golem",
        mark: Some("minecraft:crying_obsidian"),
        health: 440.0,
        damage: 10.0,
        speed: 0.0,
        scale: 2.7,
        element: Element::Ink,
        attacks: &[(Spouts, 150), (Grab, 190), (Whirl, 300), (Ink, 420), (Call, 520)],
        helpers: &["fathoms:tigershark"],
        trophy: "kraken_eye",
        prizes: &[("maw_lash", 0.35), ("abyssal_ingot", 0.6)],
        sounds: ["minecraft:entity.elder_guardian.ambient", "minecraft:entity.squid.hurt", "minecraft:entity.elder_guardian.death"],
        roar: "minecraft:entity.warden.roar",
        greeting: "The bell has stopped. The water has not.",
        about: "It lies in the Maw, and its arms lie everywhere. Nothing hurts it while they move: cut them all, then strike the head. If an arm holds you, hit the arm.",
    },
    Foe {
        id: "empress",
        name: "The Pearl Empress",
        like: "minecraft:drowned",
        mark: Some("fathoms:pearl_block"),
        health: 380.0,
        damage: 9.0,
        speed: 0.3,
        scale: 1.6,
        element: Element::Pearl,
        attacks: &[(Pearls, 90), (Tide, 210), (Veil, 170), (Shell, 440), (Call, 400), (Feast, 330), (Nova, 230)],
        helpers: &["fathoms:lumajelly", "fathoms:moonjelly"],
        trophy: "empress_crown",
        prizes: &[("moon_sceptre", 0.35), ("black_pearl", 0.6)],
        sounds: ["minecraft:block.amethyst_block.chime", "minecraft:entity.player.hurt_drown", "minecraft:block.glass.break"],
        roar: "minecraft:entity.elder_guardian.curse",
        greeting: "Air-breather. You will want to kneel.",
        about: "She rules the Sunken City. When the tide shines, swim over it or under it. When her shell closes, wait: she has to open it again.",
    },
    Foe {
        id: "foreman",
        name: "The Foreman",
        like: "minecraft:drowned",
        mark: None,
        health: 150.0,
        damage: 8.0,
        speed: 0.24,
        scale: 1.0,
        element: Element::Steam,
        attacks: &[(Drill, 110), (Nova, 180), (Call, 460)],
        helpers: &["fathoms:deepdiver"],
        trophy: "raw_abyssal",
        prizes: &[("sea_scooter", 0.35), ("abyssal_ingot", 0.5)],
        sounds: ["minecraft:block.blastfurnace.fire_crackle", "minecraft:entity.iron_golem.hurt", "minecraft:entity.iron_golem.death"],
        roar: "minecraft:block.anvil.land",
        greeting: "",
        about: "Still on shift at the Deep Station. The lamp on its head has outlived the one inside.",
    },
];

/// One arm of the Kraken: a mob of its own.
pub const ARM: &str = "fathoms:tentacle";

pub fn named(id: &str) -> Option<usize> {
    FOES.iter().position(|b| b.id == id)
}

/// The boss whose bell hangs over this block.
pub fn called_by(under: &str) -> Option<usize> {
    let under = under.split('[').next().unwrap_or(under);
    FOES.iter().position(|b| b.mark == Some(under))
}

/// Which of them a mob is.
pub fn of(kind: &str) -> Option<usize> {
    kind.strip_prefix("fathoms:").and_then(named)
}

/// The arm as the game knows it.
pub fn arm() -> CustomMob {
    CustomMob::new("tentacle", "Arm of the Kraken", "minecraft:iron_golem")
        .shape(shape("tentacle"))
        .health(46.0)
        .size(2.0)
        .attribute("minecraft:knockback_resistance", 1.0)
        .data("{PersistenceRequired:1b,NoAI:1b,NoGravity:1b}")
        .drops_nothing()
        .experience(0)
        .sounds("minecraft:entity.squid.ambient", "minecraft:entity.squid.hurt", "minecraft:entity.squid.death")
}

impl Foe {
    pub fn is_boss(&self) -> bool {
        self.mark.is_some()
    }

    pub fn kind(&self) -> String {
        format!("{}:{}", crate::ID, self.id)
    }

    /// Whether it stays where it is and lets its arms do the work.
    pub fn is_rooted(&self) -> bool {
        self.speed == 0.0
    }

    /// The mob as the game knows it.
    pub fn mob(&self) -> CustomMob {
        let [ambient, hurt, death] = self.sounds;
        let own = match self.id {
            "kraken" => ",NoAI:1b,NoGravity:1b",
            "empress" => ",NoGravity:1b,IsBaby:0b,CanBreakDoors:0b",
            _ => ",IsBaby:0b,CanBreakDoors:0b",
        };
        let mut mob = CustomMob::new(self.id, self.name, self.like)
            .shape(if self.is_rooted() { shape(self.id) } else { shape(self.id).head("head") })
            .health(self.health)
            .damage(self.damage)
            .size(self.scale)
            .attribute("minecraft:follow_range", if self.is_boss() { 48.0 } else { 24.0 })
            .attribute("minecraft:knockback_resistance", if self.is_boss() { 1.0 } else { 0.7 })
            .attribute("minecraft:step_height", 1.1)
            .data(&format!("{{PersistenceRequired:1b,CanPickUpLoot:0b{own}}}"))
            .burns_in_daylight(false)
            .drops_nothing()
            .experience(if self.is_boss() { 0 } else { 60 })
            .sounds(ambient, hurt, death);
        if !self.is_rooted() {
            mob = mob.speed(self.speed).attribute("minecraft:spawn_reinforcements", 0.0);
        }
        mob
    }

    pub fn max_health(&self, strength: f64, players: usize, per_player: f64) -> f64 {
        (self.health * strength * (1.0 + per_player * players.saturating_sub(1) as f64)).round().clamp(1.0, 1024.0)
    }

    /// The data (SNBT) that makes one as strong as it should be.
    pub fn data(&self, max_health: f64, strength: f64) -> String {
        format!("{{attributes:[{{id:\"minecraft:max_health\",base:{max_health:.1}d}},{{id:\"minecraft:attack_damage\",base:{:.2}d}}],Health:{max_health:.1}f}}", self.damage * strength)
    }

    /// What each player who fought it gets. `first`: they never beat it before.
    pub fn loot(&self, rng: &mut Rng, first: bool) -> Vec<ItemStack> {
        let mut out = vec![gear::stack(self.trophy, if self.is_boss() { 1 } else { rng.between(2, 4) })];
        if self.is_boss() {
            out.push(gear::stack("abyssal_ingot", rng.between(2, 4)));
            out.push(gear::stack("pearl", rng.between(3, 6)));
        }
        for (i, (item, chance)) in self.prizes.iter().enumerate() {
            if (first && self.is_boss() && i == 0) || rng.chance(*chance) {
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
    fn what_they_leave_exists() {
        for f in FOES {
            for item in std::iter::once(f.trophy).chain(f.prizes.iter().map(|p| p.0)) {
                assert!(gear::ITEMS.iter().any(|i| i.0 == item), "{item}");
            }
            assert!(f.helpers.iter().all(|h| crate::creatures::of(h).is_some()));
            let _ = f.mob();
        }
        let _ = arm();
    }

    #[test]
    fn a_first_win_brings_the_weapon() {
        let mut rng = Rng::new(3);
        for f in FOES.iter().filter(|f| f.is_boss()) {
            let ids: Vec<String> = f.loot(&mut rng, true).into_iter().map(|s| s.id).collect();
            assert!(ids.contains(&format!("fathoms:{}", f.prizes[0].0)) && ids.contains(&format!("fathoms:{}", f.trophy)));
        }
        assert_eq!(called_by("minecraft:crying_obsidian"), named("kraken"));
        assert!(called_by("minecraft:stone").is_none() && of("fathoms:cod").is_none());
    }
}
