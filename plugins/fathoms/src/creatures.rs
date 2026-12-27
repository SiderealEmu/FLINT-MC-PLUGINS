//! Who lives in the sea: the animals and monsters, what they are like, where they are met and
//! what they leave. Nothing here talks to the server; `life` brings them.

use flint_plugin::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Minds its own business.
    Gentle,
    /// Gentle, but it stings who touches it.
    Stings,
    /// Attacks who is weak, and who hurts it.
    Stalks,
    /// Leaves everyone alone until it is hurt.
    Proud,
    /// Attacks who comes near.
    Hunts,
    /// The same, and its blows go through the water.
    Shocks,
}

/// How deep it lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// Down to where the light ends.
    Light,
    Any,
    /// Only in the dark.
    Dark,
    /// On the ground.
    Floor,
}

pub struct Creature {
    pub id: &'static str,
    pub name: &'static str,
    pub like: &'static str,
    pub way: Way,
    pub depth: Depth,
    pub health: f64,
    pub damage: f64,
    /// None: as the game's mob it is made like.
    pub speed: Option<f64>,
    pub scale: f64,
    /// How often it comes, next to the others.
    pub weight: u32,
    /// How many come together, at least and at most.
    pub group: (u8, u8),
    /// The biomes it likes: there it comes `4` times as often. The end of the id is enough.
    pub likes: &'static [&'static str],
    /// Only in those biomes.
    pub only: bool,
    pub drops: &'static [(&'static str, u8, u8)],
    pub sounds: [&'static str; 3],
    pub about: &'static str,
}

use Depth::*;
use Way::*;

const DOLPHIN: &str = "minecraft:dolphin";
const FISH: [&str; 3] = ["minecraft:entity.cod.ambient", "minecraft:entity.cod.hurt", "minecraft:entity.cod.death"];
const SOFT: [&str; 3] = ["minecraft:entity.squid.ambient", "minecraft:entity.squid.hurt", "minecraft:entity.squid.death"];
const BEAST: [&str; 3] = ["minecraft:entity.dolphin.ambient_water", "minecraft:entity.guardian.hurt", "minecraft:entity.guardian.death"];

pub static CREATURES: &[Creature] = &[
    Creature {
        id: "moonjelly",
        name: "Moon Jelly",
        like: "minecraft:squid",
        way: Stings,
        depth: Light,
        health: 6.0,
        damage: 2.0,
        speed: None,
        scale: 1.0,
        weight: 8,
        group: (2, 5),
        likes: &["sargasso_sea", "pearl_shoals", "warm_ocean", "lukewarm_ocean"],
        only: false,
        drops: &[("fathoms:jelly", 0, 2)],
        sounds: SOFT,
        about: "It drifts, and it does not look where. Do not touch it.",
    },
    Creature {
        id: "lumajelly",
        name: "Lantern Jelly",
        like: "minecraft:glow_squid",
        way: Stings,
        depth: Dark,
        health: 8.0,
        damage: 3.0,
        speed: None,
        scale: 1.2,
        weight: 7,
        group: (2, 4),
        likes: &["lantern_deep", "abyssal_plain"],
        only: false,
        drops: &[("fathoms:jelly", 1, 2), ("minecraft:glow_ink_sac", 0, 1)],
        sounds: SOFT,
        about: "Where it hangs one can read by its light.",
    },
    Creature {
        id: "mantaray",
        name: "Manta Ray",
        like: "minecraft:nautilus",
        way: Gentle,
        depth: Any,
        health: 24.0,
        damage: 4.0,
        speed: None,
        scale: 1.35,
        weight: 3,
        group: (1, 2),
        likes: &["pearl_shoals", "warm_ocean", "lukewarm_ocean", "titan_kelp_forest"],
        only: false,
        drops: &[],
        sounds: ["minecraft:entity.nautilus.ambient", "minecraft:entity.nautilus.hurt", "minecraft:entity.nautilus.death"],
        about: "Give it pufferfish until it trusts you, put a saddle on it and ride. Whoever rides it needs no air.",
    },
    Creature {
        id: "bluewhale",
        name: "Blue Whale",
        like: DOLPHIN,
        way: Gentle,
        depth: Any,
        health: 200.0,
        damage: 8.0,
        speed: Some(0.7),
        scale: 4.0,
        weight: 1,
        group: (1, 1),
        likes: &["whalefall_flats", "deep_ocean", "deep_cold_ocean", "frost_deep"],
        only: false,
        drops: &[],
        sounds: ["minecraft:entity.nautilus.ambient", "minecraft:entity.dolphin.hurt", "minecraft:entity.dolphin.death"],
        about: "The largest thing in the sea, and the gentlest. It sings. It likes jelly, and pays for it.",
    },
    Creature {
        id: "sunfish",
        name: "Ocean Sunfish",
        like: "minecraft:salmon",
        way: Gentle,
        depth: Light,
        health: 14.0,
        damage: 0.0,
        speed: Some(0.45),
        scale: 1.4,
        weight: 4,
        group: (1, 2),
        likes: &["sargasso_sea", "lukewarm_ocean", "ocean"],
        only: false,
        drops: &[("minecraft:cod", 1, 3)],
        sounds: FISH,
        about: "Mostly forehead. It has never been in a hurry.",
    },
    Creature {
        id: "seahorse",
        name: "Seahorse",
        like: "minecraft:tropical_fish",
        way: Gentle,
        depth: Light,
        health: 4.0,
        damage: 0.0,
        speed: Some(0.4),
        scale: 0.8,
        weight: 6,
        group: (2, 4),
        likes: &["pearl_shoals", "titan_kelp_forest", "drowned_wood", "warm_ocean"],
        only: true,
        drops: &[("minecraft:bone_meal", 0, 1)],
        sounds: FISH,
        about: "Holds on to whatever stands still.",
    },
    Creature {
        id: "lanternfish",
        name: "Lanternfish",
        like: "minecraft:cod",
        way: Gentle,
        depth: Dark,
        health: 3.0,
        damage: 0.0,
        speed: None,
        scale: 0.9,
        weight: 9,
        group: (4, 7),
        likes: &["abyssal_plain", "lantern_deep", "smoker_fields", "whalefall_flats"],
        only: false,
        drops: &[("minecraft:cod", 1, 1), ("minecraft:glowstone_dust", 0, 1)],
        sounds: FISH,
        about: "A shoal of them looks like a town at night.",
    },
    Creature {
        id: "reefcrab",
        name: "Reef Crab",
        like: "minecraft:turtle",
        way: Proud,
        depth: Floor,
        health: 12.0,
        damage: 3.0,
        speed: None,
        scale: 1.0,
        weight: 6,
        group: (1, 3),
        likes: &["pearl_shoals", "smoker_fields", "drowned_wood", "warm_ocean"],
        only: false,
        drops: &[("fathoms:crab_leg", 1, 3)],
        sounds: ["minecraft:entity.turtle.shamble", "minecraft:entity.turtle.hurt", "minecraft:entity.turtle.death"],
        about: "Sideways, and in a bad mood. Good with butter.",
    },
    Creature {
        id: "tigershark",
        name: "Tiger Shark",
        like: DOLPHIN,
        way: Stalks,
        depth: Any,
        health: 32.0,
        damage: 6.0,
        speed: Some(1.25),
        scale: 1.7,
        weight: 4,
        group: (1, 1),
        likes: &["pearl_shoals", "titan_kelp_forest", "warm_ocean", "lukewarm_ocean", "sargasso_sea"],
        only: false,
        drops: &[("fathoms:shark_tooth", 1, 3)],
        sounds: BEAST,
        about: "It smells blood. While you are well it only circles; once you are hurt it comes.",
    },
    Creature {
        id: "hammerhead",
        name: "Hammerhead",
        like: DOLPHIN,
        way: Proud,
        depth: Any,
        health: 40.0,
        damage: 7.0,
        speed: Some(1.2),
        scale: 1.8,
        weight: 3,
        group: (2, 3),
        likes: &["whalefall_flats", "drowned_wood", "ocean", "deep_ocean"],
        only: false,
        drops: &[("fathoms:shark_tooth", 1, 3)],
        sounds: BEAST,
        about: "Swims with its family. Hurt one and you have met them all.",
    },
    Creature {
        id: "anglerfish",
        name: "Anglerfish",
        like: DOLPHIN,
        way: Hunts,
        depth: Dark,
        health: 26.0,
        damage: 6.0,
        speed: Some(0.95),
        scale: 1.3,
        weight: 5,
        group: (1, 1),
        likes: &["abyssal_plain", "lantern_deep", "smoker_fields"],
        only: false,
        drops: &[("fathoms:angler_light", 1, 1), ("minecraft:bone", 0, 2)],
        sounds: BEAST,
        about: "The little light in the dark is not a little light.",
    },
    Creature {
        id: "volteel",
        name: "Volt Eel",
        like: DOLPHIN,
        way: Shocks,
        depth: Any,
        health: 22.0,
        damage: 3.0,
        speed: Some(1.05),
        scale: 1.2,
        weight: 3,
        group: (1, 2),
        likes: &["drowned_wood", "titan_kelp_forest", "smoker_fields", "lantern_deep"],
        only: true,
        drops: &[("fathoms:volt_gland", 1, 1)],
        sounds: BEAST,
        about: "When its back lights up, be somewhere else.",
    },
    Creature {
        id: "deepdiver",
        name: "Lost Diver",
        like: "minecraft:drowned",
        way: Gentle,
        depth: Floor,
        health: 34.0,
        damage: 5.0,
        speed: None,
        scale: 1.0,
        weight: 3,
        group: (1, 1),
        likes: &["abyssal_plain", "whalefall_flats", "frost_deep"],
        only: true,
        drops: &[("minecraft:copper_ingot", 1, 4), ("fathoms:harpoon", 0, 2)],
        sounds: ["minecraft:entity.drowned.ambient_water", "minecraft:entity.drowned.hurt_water", "minecraft:entity.drowned.death_water"],
        about: "Somebody forgot to pull the rope.",
    },
];

macro_rules! shapes {
    ($($id:literal),* $(,)?) => {
        /// The shape, picture and movements of a mob.
        pub fn shape(id: &str) -> MobShape {
            match id {
                $($id => MobShape::new(
                    include_str!(concat!("../assets/mobs/", $id, ".geo.json")),
                    include_bytes!(concat!("../assets/mobs/", $id, ".png")),
                )
                .animations(include_str!(concat!("../assets/mobs/", $id, ".animation.json"))),)*
                _ => unreachable!("{id} has a shape"),
            }
        }
    };
}
shapes!(
    "moonjelly", "lumajelly", "mantaray", "bluewhale", "sunfish", "seahorse", "lanternfish", "reefcrab", "tigershark", "hammerhead", "anglerfish", "volteel", "deepdiver", "foreman", "kraken",
    "tentacle", "empress",
);

macro_rules! eggs {
    ($($id:literal),* $(,)?) => {
        fn egg(id: &str) -> &'static [u8] {
            match id {
                $($id => include_bytes!(concat!("../assets/egg_", $id, ".png")),)*
                _ => unreachable!("{id} has an egg"),
            }
        }
    };
}
eggs!("moonjelly", "lumajelly", "mantaray", "bluewhale", "sunfish", "seahorse", "lanternfish", "reefcrab", "tigershark", "hammerhead", "anglerfish", "volteel", "deepdiver");

/// Those whose head turns by itself to what they look at. The long ones turn as a whole.
const TURNS_HEAD: [&str; 1] = ["deepdiver"];

impl Creature {
    pub fn is_monster(&self) -> bool {
        matches!(self.way, Stalks | Hunts | Shocks) || self.id == "deepdiver" || self.id == "hammerhead"
    }

    pub fn kind(&self) -> String {
        format!("{}:{}", crate::ID, self.id)
    }

    /// The mob as the game knows it.
    pub fn mob(&self) -> CustomMob {
        let [ambient, hurt, death] = self.sounds;
        let head = if TURNS_HEAD.contains(&self.id) { shape(self.id).head("head") } else { shape(self.id) };
        let mut mob = CustomMob::new(self.id, self.name, self.like).shape(head).health(self.health).size(self.scale).experience(if self.is_monster() { 8 } else { 2 }).sounds(ambient, hurt, death).egg(egg(self.id)).burns_in_daylight(false);
        if self.damage > 0.0 && !matches!(self.like, "minecraft:squid" | "minecraft:glow_squid" | "minecraft:turtle") {
            mob = mob.damage(self.damage);
        }
        if let Some(speed) = self.speed {
            mob = mob.speed(speed);
        }
        if self.like == "minecraft:drowned" {
            mob = mob.data("{IsBaby:0b,CanBreakDoors:0b,CanPickUpLoot:0b}").attribute("minecraft:spawn_reinforcements", 0.0);
        }
        if self.like == "minecraft:turtle" {
            // Not one that goes home to lay eggs.
            mob = mob.data("{has_egg:0b}");
        }
        mob = mob.drops_nothing();
        for (item, min, max) in self.drops {
            mob = mob.drops(item, *min, *max);
        }
        mob
    }

    /// How often it comes in this biome at this height, next to the others.
    pub fn share(&self, biome: &str, y: i32, floor: bool) -> u32 {
        let fits = match self.depth {
            Light => y > 28,
            Any => true,
            Dark => y <= 32,
            Floor => floor,
        };
        let likes = self.likes.iter().any(|l| biome.rsplit([':', '/']).next() == Some(*l));
        match () {
            _ if !fits => 0,
            _ if likes => self.weight * 4,
            _ if self.only => 0,
            _ => self.weight,
        }
    }
}

pub fn named(id: &str) -> Option<&'static Creature> {
    CREATURES.iter().find(|c| c.id == id)
}

/// Which of them a mob is.
pub fn of(kind: &str) -> Option<&'static Creature> {
    kind.strip_prefix("fathoms:").and_then(named)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_fit_in_the_names_of_files() {
        for c in CREATURES {
            assert!(c.id.len() <= 11, "{}", c.id);
            let _ = c.mob();
        }
    }

    #[test]
    fn every_sea_has_somebody() {
        for biome in seas::BIOMES.iter().copied().chain(["minecraft:ocean", "minecraft:deep_ocean", "minecraft:frozen_ocean"]) {
            for y in [-20, 10, 40, 58] {
                assert!(CREATURES.iter().filter(|c| c.share(biome, y, false) > 0).count() >= 4, "{biome} at {y}");
            }
        }
        // What a creature likes is spelled as a biome is.
        let vanilla = ["warm_ocean", "lukewarm_ocean", "ocean", "deep_ocean", "deep_cold_ocean"];
        for l in CREATURES.iter().flat_map(|c| c.likes) {
            assert!(vanilla.contains(l) || seas::BIOMES.contains(l), "{l}");
        }
    }

    #[test]
    fn the_dark_is_for_the_ones_of_the_dark() {
        let eel = named("anglerfish").unwrap();
        assert!(eel.share("fathoms:abyssal_plain", 10, false) > eel.share("minecraft:deep_ocean", 10, false));
        assert_eq!(eel.share("fathoms:abyssal_plain", 50, false), 0);
        assert_eq!(named("volteel").unwrap().share("minecraft:ocean", 40, false), 0);
        assert!(of("minecraft:cod").is_none() && of("fathoms:reefcrab").is_some());
    }
}
