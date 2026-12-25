//! The creatures with shapes of their own: where they turn up in place of the game's spiders,
//! creepers, zombies and skeletons, how strong they are, and what they can do. Nothing here
//! talks to the server; `wild` and `weaver` do.

use crate::looks::ID;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// Where a creature lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Green,
    Cold,
    Dry,
    Deep,
    /// Everywhere.
    Any,
    /// Only where something else brings it.
    Never,
}

/// What it does besides what the mob it is made like does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Climbs, hangs from ceilings, and spits webs that hold, burn like poison or chill.
    Spider(Spit),
    /// Digs itself in and comes up under its prey.
    Digger,
    /// Blows up, each in its own way.
    Fuse(Blast),
    /// Lies under the ground until somebody walks over it.
    Crawler,
    /// Falls to pieces, and puts them together again.
    Rattler,
    /// Nothing more.
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spit {
    Web,
    Venom,
    Rime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blast {
    Thorns,
    Frost,
    Embers,
    Storm,
    /// Leaves three small ones.
    Split,
    Small,
}

#[derive(Debug)]
pub struct Creature {
    /// Also the name of its shape, its picture and its egg.
    pub id: &'static str,
    pub name: &'static str,
    /// The game's mob it moves and thinks as.
    pub like: &'static str,
    /// In whose place it comes.
    pub from: &'static str,
    pub places: &'static [Place],
    pub size: f64,
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub xp: u32,
    pub way: Way,
    pub sounds: [&'static str; 3],
    pub drops: &'static [(&'static str, u8, u8)],
    pub about: &'static str,
}

const SPIDER: &str = "minecraft:spider";
const CREEPER: &str = "minecraft:creeper";
const SKITTER: [&str; 3] = ["minecraft:entity.spider.ambient", "minecraft:entity.spider.hurt", "minecraft:entity.spider.death"];
const HISS: [&str; 3] = ["minecraft:block.moss.step", "minecraft:entity.creeper.hurt", "minecraft:entity.creeper.death"];
const SILK: &[(&str, u8, u8)] = &[("minecraft:string", 0, 2), ("minecraft:spider_eye", 0, 1)];

/// The giant is a mini-boss (`bosses`); this is only its body.
pub const GIANT: &str = "dreadweaver";
/// Its young.
pub const YOUNG: &str = "weaverling";
/// What a `Blast::Split` leaves.
pub const SMALL_FUSE: &str = "fuseling";

pub static CREATURES: &[Creature] = &[
    Creature {
        id: GIANT,
        name: "Dread Weaver",
        like: SPIDER,
        from: "",
        places: &[Place::Never],
        size: 2.4,
        health: 160.0,
        damage: 7.0,
        speed: 0.31,
        xp: 0,
        way: Way::Plain,
        sounds: ["minecraft:entity.spider.ambient", "minecraft:entity.ravager.hurt", "minecraft:entity.ravager.death"],
        drops: &[],
        about: "",
    },
    Creature {
        id: YOUNG,
        name: "Weaverling",
        like: SPIDER,
        from: "",
        places: &[Place::Never],
        size: 0.6,
        health: 8.0,
        damage: 2.0,
        speed: 0.34,
        xp: 2,
        way: Way::Plain,
        sounds: SKITTER,
        drops: &[("minecraft:string", 0, 1)],
        about: "The young of the Dread Weaver.",
    },
    Creature {
        id: "mosscrawler",
        name: "Moss Crawler",
        like: SPIDER,
        from: "spider",
        places: &[Place::Green],
        size: 1.1,
        health: 20.0,
        damage: 2.0,
        speed: 0.3,
        xp: 6,
        way: Way::Spider(Spit::Venom),
        sounds: SKITTER,
        drops: SILK,
        about: "Toadstools grow on its back. It spits poison.",
    },
    Creature {
        id: "glowspinner",
        name: "Glow Spinner",
        like: SPIDER,
        from: "spider",
        places: &[Place::Deep],
        size: 0.95,
        health: 18.0,
        damage: 2.0,
        speed: 0.32,
        xp: 6,
        way: Way::Spider(Spit::Web),
        sounds: SKITTER,
        drops: &[("minecraft:string", 1, 3), ("minecraft:glowstone_dust", 0, 1)],
        about: "A light on a cave's ceiling that lets itself down on a thread.",
    },
    Creature {
        id: "dunestalker",
        name: "Dune Stalker",
        like: SPIDER,
        from: "spider",
        places: &[Place::Dry],
        size: 1.2,
        health: 24.0,
        damage: 3.0,
        speed: 0.3,
        xp: 7,
        way: Way::Digger,
        sounds: SKITTER,
        drops: SILK,
        about: "Digs itself in and comes up under your feet. Watch the dust, and step aside.",
    },
    Creature {
        id: "rimecrawler",
        name: "Rime Crawler",
        like: SPIDER,
        from: "spider",
        places: &[Place::Cold],
        size: 1.05,
        health: 20.0,
        damage: 2.0,
        speed: 0.3,
        xp: 6,
        way: Way::Spider(Spit::Rime),
        sounds: SKITTER,
        drops: &[("minecraft:string", 0, 2), ("minecraft:snowball", 0, 3)],
        about: "What it spits is so cold that it hurts.",
    },
    Creature {
        id: "bramblefuse",
        name: "Bramblefuse",
        like: CREEPER,
        from: "creeper",
        places: &[Place::Green],
        size: 1.0,
        health: 20.0,
        damage: 2.0,
        speed: 0.25,
        xp: 6,
        way: Way::Fuse(Blast::Thorns),
        sounds: HISS,
        drops: &[("minecraft:gunpowder", 0, 2), ("minecraft:sweet_berries", 0, 2)],
        about: "A bush that stands where none was yesterday. Its thorns are poisonous.",
    },
    Creature {
        id: "rimefuse",
        name: "Rimefuse",
        like: CREEPER,
        from: "creeper",
        places: &[Place::Cold],
        size: 1.0,
        health: 20.0,
        damage: 2.0,
        speed: 0.25,
        xp: 6,
        way: Way::Fuse(Blast::Frost),
        sounds: ["minecraft:block.powder_snow.step", "minecraft:block.glass.hit", "minecraft:block.glass.break"],
        drops: &[("minecraft:gunpowder", 0, 2), ("minecraft:ice", 0, 1)],
        about: "Bursts into cold that freezes you to the spot.",
    },
    Creature {
        id: "emberfuse",
        name: "Emberfuse",
        like: CREEPER,
        from: "creeper",
        places: &[Place::Dry, Place::Deep],
        size: 1.0,
        health: 24.0,
        damage: 2.0,
        speed: 0.23,
        xp: 7,
        way: Way::Fuse(Blast::Embers),
        sounds: ["minecraft:block.lava.pop", "minecraft:entity.magma_cube.hurt", "minecraft:entity.magma_cube.death"],
        drops: &[("minecraft:gunpowder", 0, 2), ("minecraft:magma_cream", 0, 1)],
        about: "Leaves the ground glowing for a while. Do not run through it.",
    },
    Creature {
        id: "stormfuse",
        name: "Stormfuse",
        like: CREEPER,
        from: "creeper",
        places: &[Place::Green, Place::Cold, Place::Dry],
        size: 1.0,
        health: 20.0,
        damage: 2.0,
        speed: 0.27,
        xp: 7,
        way: Way::Fuse(Blast::Storm),
        sounds: ["minecraft:block.copper.step", "minecraft:entity.copper_golem.hurt", "minecraft:entity.copper_golem.death"],
        drops: &[("minecraft:gunpowder", 0, 2), ("minecraft:copper_ingot", 0, 2)],
        about: "Throws you high into the air, and lightning follows.",
    },
    Creature {
        id: "splitfuse",
        name: "Splitfuse",
        like: CREEPER,
        from: "creeper",
        places: &[Place::Any],
        size: 1.0,
        health: 22.0,
        damage: 2.0,
        speed: 0.22,
        xp: 7,
        way: Way::Fuse(Blast::Split),
        sounds: HISS,
        drops: &[("minecraft:gunpowder", 1, 3)],
        about: "Goes off with a small bang and leaves three fuselings, who have fuses of their own.",
    },
    Creature {
        id: SMALL_FUSE,
        name: "Fuseling",
        like: CREEPER,
        from: "",
        places: &[Place::Never],
        size: 0.6,
        health: 6.0,
        damage: 1.0,
        speed: 0.32,
        xp: 2,
        way: Way::Fuse(Blast::Small),
        sounds: HISS,
        drops: &[("minecraft:gunpowder", 0, 1)],
        about: "",
    },
    Creature {
        id: "gravecrawl",
        name: "Grave Crawler",
        like: SPIDER,
        from: "zombie",
        places: &[Place::Any],
        size: 0.95,
        health: 18.0,
        damage: 3.0,
        speed: 0.31,
        xp: 6,
        way: Way::Crawler,
        sounds: ["minecraft:entity.zombie.ambient", "minecraft:entity.zombie.hurt", "minecraft:entity.zombie.death"],
        drops: &[("minecraft:rotten_flesh", 0, 2), ("minecraft:bone", 0, 1)],
        about: "Half a dead man, under the ground until you walk over it. It holds on to your legs.",
    },
    Creature {
        id: "rattler",
        name: "Rattler",
        like: "minecraft:skeleton",
        from: "skeleton",
        places: &[Place::Any],
        size: 1.0,
        health: 16.0,
        damage: 3.5,
        speed: 0.27,
        xp: 8,
        way: Way::Rattler,
        sounds: ["minecraft:entity.skeleton.ambient", "minecraft:entity.skeleton.hurt", "minecraft:entity.skeleton.death"],
        drops: &[("minecraft:bone", 1, 3)],
        about: "Falls into a heap of bones and gets up again. Break the heap.",
    },
];

macro_rules! files {
    ($($id:literal),*) => {
        fn files(id: &str) -> (MobShape, &'static [u8]) {
            match id {
                $($id => (
                    MobShape::new(include_str!(concat!("../assets/mobs/", $id, ".geo.json")), include_bytes!(concat!("../assets/mobs/", $id, ".png")))
                        .animations(include_str!(concat!("../assets/mobs/", $id, ".animation.json"))),
                    include_bytes!(concat!("../assets/mobs/", $id, "_egg.png")),
                ),)*
                _ => unreachable!("{id} has a shape"),
            }
        }
    };
}
files!(
    "dreadweaver", "weaverling", "mosscrawler", "glowspinner", "dunestalker", "rimecrawler", "bramblefuse", "rimefuse", "emberfuse", "stormfuse", "splitfuse", "fuseling", "gravecrawl", "rattler"
);

impl Creature {
    pub fn kind(&self) -> String {
        format!("{ID}:{}", self.id)
    }

    /// The mob as the game knows it.
    pub fn mob(&self) -> CustomMob {
        let (shape, egg) = files(self.id);
        // Heads that turn far look wrong on what lies on its belly or hangs.
        let shape = if matches!(self.way, Way::Fuse(_) | Way::Rattler) { shape.head("head") } else { shape };
        let [ambient, hurt, death] = self.sounds;
        let mut m = CustomMob::new(self.id, self.name, self.like)
            .shape(shape)
            .health(self.health)
            .damage(self.damage)
            .speed(self.speed)
            .size(self.size)
            .experience(self.xp)
            .sounds(ambient, hurt, death)
            .egg(egg);
        m = match self.way {
            Way::Fuse(Blast::Small) => m.data("{ExplosionRadius:1b,Fuse:24s}"),
            Way::Fuse(Blast::Split) => m.data("{ExplosionRadius:2b}"),
            Way::Rattler => m.data("{CanPickUpLoot:0b,equipment:{mainhand:{id:\"minecraft:bone\"}},drop_chances:{mainhand:0.0f}}"),
            _ => m,
        };
        if self.way == Way::Fuse(Blast::Embers) {
            m = m.fireproof();
        }
        if self.drops.is_empty() {
            return m.drops_nothing();
        }
        self.drops.iter().fold(m, |m, (item, lo, hi)| m.drops(item, *lo, *hi))
    }

    /// As tall and half as wide as the box one hits, in blocks.
    pub fn body(&self) -> (f64, f64) {
        (0.9 * self.size, 0.7 * self.size)
    }

    pub fn is_spider(&self) -> bool {
        self.like == SPIDER
    }
}

pub fn named(id: &str) -> Option<usize> {
    CREATURES.iter().position(|c| c.id == id)
}

/// Which of them a mob is.
pub fn of(kind: &str) -> Option<usize> {
    kind.strip_prefix(ID)?.strip_prefix(':').and_then(named)
}

/// What sort of place this is, by its biome and how deep it is. Goes by words, so that biomes of
/// other plugins count too.
pub fn place(biome: &str, y: f64) -> Place {
    let has = |words: &[&str]| words.iter().any(|w| biome.contains(w));
    if y < 40.0 || has(&["cave", "deep_dark"]) {
        Place::Deep
    } else if has(&["snow", "ice", "frozen", "frost", "cold", "grove", "taiga", "glaci", "tundra", "arctic"]) {
        Place::Cold
    } else if has(&["desert", "badlands", "savanna", "dune", "mesa", "arid", "steppe", "outback", "canyon"]) {
        Place::Dry
    } else {
        Place::Green
    }
}

/// The creature that comes in place of one of the game's mobs here, if there is one for it.
pub fn instead_of(mob: &str, at: Place, off: &[String], rng: &mut Rng) -> Option<usize> {
    let mob = mob.strip_prefix("minecraft:")?;
    let fits = |c: &Creature| c.from == mob && c.places.iter().any(|p| *p == at || *p == Place::Any) && !off.iter().any(|o| o == c.id);
    let fit: Vec<usize> = (0..CREATURES.len()).filter(|i| fits(&CREATURES[*i])).collect();
    rng.pick(&fit).copied()
}

/// What some ordinary zombies and skeletons can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    /// Calls every other one near when it finds somebody.
    Howler,
    /// Leaps at its prey.
    Lunger,
    /// Hops away from who comes too close.
    Skirmisher,
    /// Looses three arrows at once.
    Volley,
}

/// Whether a mob knows a trick. It goes by its UUID, so it is the same whenever one asks.
pub fn trick(kind: &str, uuid: &str, share: f64) -> Option<Trick> {
    let tricks = match kind.strip_prefix("minecraft:")? {
        "zombie" | "husk" | "zombie_villager" => [Trick::Howler, Trick::Lunger],
        "skeleton" | "stray" | "bogged" | "parched" => [Trick::Skirmisher, Trick::Volley],
        _ => return None,
    };
    let n = uuid.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    ((n >> 20) as u32 as f64 / (u32::MAX as f64 + 1.0) < share).then(|| tricks[(n >> 12) as usize % 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_its_creatures() {
        let mut rng = Rng::new(3);
        for at in [Place::Green, Place::Cold, Place::Dry, Place::Deep] {
            for mob in ["spider", "creeper", "zombie", "skeleton"] {
                assert!(instead_of(&format!("minecraft:{mob}"), at, &[], &mut rng).is_some(), "{mob} {at:?}");
            }
        }
        assert!(instead_of("minecraft:cow", Place::Green, &[], &mut rng).is_none());
        assert!(instead_of("minecraft:skeleton", Place::Green, &["rattler".into()], &mut rng).is_none());
        assert!((0..200).all(|_| instead_of("minecraft:spider", Place::Deep, &[], &mut rng) == named("glowspinner")));
    }

    #[test]
    fn biomes_are_told_apart() {
        assert_eq!(place("minecraft:desert", 70.0), Place::Dry);
        assert_eq!(place("minecraft:old_growth_pine_taiga", 70.0), Place::Cold);
        assert_eq!(place("wildlands:lush_meadow", 70.0), Place::Green);
        assert_eq!(place("minecraft:desert", 10.0), Place::Deep);
    }

    #[test]
    fn ids_are_short_and_known() {
        for (i, c) in CREATURES.iter().enumerate() {
            assert!(c.id.len() <= 11 && named(c.id) == Some(i) && of(&c.kind()) == Some(i));
            let _ = c.mob();
        }
        assert_eq!(of("minecraft:spider"), None);
    }

    #[test]
    fn about_as_many_know_a_trick_as_the_config_says() {
        let n = (0..4000).filter(|i| trick("minecraft:zombie", &format!("{i:032x}"), 0.25).is_some()).count();
        assert!((850..1150).contains(&n), "{n}");
        assert!(trick("minecraft:cow", "a", 1.0).is_none() && trick("minecraft:husk", "a", 0.0).is_none());
    }
}
