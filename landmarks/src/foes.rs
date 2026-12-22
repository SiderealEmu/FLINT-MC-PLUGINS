//! The bosses and champions: who they are, how strong, which attacks they know and what they
//! leave. Nothing here talks to the server; `fight` does.

use crate::gear;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// An attack. `fight` says what each does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    /// Strikes the ground: three rings run outward, one after the other. Jump over them.
    Rings,
    /// Something falls on every player, where they stood a moment ago.
    Rain,
    /// A row of bursts towards the nearest player.
    Line,
    /// Rows of bursts to all sides.
    Star,
    /// A burst all around.
    Nova,
    /// Jumps at a player far away; the landing hurts.
    Leap,
    /// Runs straight through where a player stands.
    Charge,
    /// Is suddenly behind a player.
    Blink,
    /// Calls helpers.
    Call,
    /// Drags everyone close, then bursts.
    Pull,
    /// Its eye opens: whoever still looks at it then is struck.
    Gaze,
    /// Roots take hold of everyone who does not move away.
    Roots,
    /// Lightning walks after every player.
    Bolts,
    /// A song that hurts everywhere but close to the singer.
    Dirge,
    /// Raises its guard: hardly anything hurts it for a while. Then it lies open.
    Shell,
    /// Draws strength from its helpers, if they live.
    Feast,
}

/// What an attack is made of: how it looks, sounds and what it does to those it hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Stone,
    Void,
    Sun,
    Frost,
    Root,
    Storm,
    Gold,
    Tide,
    Steel,
    Venom,
}

pub struct Foe {
    /// Also the name of its mob, its shape and its picture.
    pub id: &'static str,
    pub name: &'static str,
    /// The game's mob it moves and thinks as.
    pub like: &'static str,
    /// The block under the seal that wakes it; none for a champion, who is simply there.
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

const ZOMBIE: &str = "minecraft:zombie";

pub static FOES: &[Foe] = &[
    Foe {
        id: "stone_warden",
        name: "The Stone Warden",
        like: ZOMBIE,
        mark: Some("minecraft:chiseled_tuff_bricks"),
        health: 420.0,
        damage: 11.0,
        speed: 0.2,
        scale: 1.9,
        element: Element::Stone,
        attacks: &[(Rings, 170), (Rain, 150), (Shell, 460), (Star, 260), (Leap, 200)],
        helpers: &[],
        trophy: "warden_core",
        prizes: &[("stonefist", 0.35), ("relic_helmet", 0.2)],
        sounds: ["minecraft:block.grindstone.use", "minecraft:block.stone.break", "minecraft:block.deepslate.break"],
        roar: "minecraft:entity.iron_golem.damage",
        greeting: "The heart beats faster.",
        about: "It keeps the heart of the Sitting Colossus. Jump over the rings. When it folds its arms, blades slide off: wait until it opens, then strike hard.",
    },
    Foe {
        id: "hollow_watcher",
        name: "The Hollow Watcher",
        like: ZOMBIE,
        mark: Some("minecraft:purpur_pillar"),
        health: 340.0,
        damage: 8.0,
        speed: 0.25,
        scale: 1.6,
        element: Element::Void,
        attacks: &[(Gaze, 230), (Blink, 130), (Pull, 260), (Line, 110)],
        helpers: &[],
        trophy: "watcher_eye",
        prizes: &[("hollow_edge", 0.35), ("relic_chestplate", 0.2)],
        sounds: ["minecraft:entity.enderman.ambient", "minecraft:entity.enderman.hurt", "minecraft:entity.enderman.death"],
        roar: "minecraft:entity.enderman.scream",
        greeting: "You are seen.",
        about: "It waits at the top of the Black Monolith. When it says that its eye opens, turn away from it. When you feel it pull, run the other way.",
    },
    Foe {
        id: "sun_devourer",
        name: "The Sun Devourer",
        like: "minecraft:ravager",
        mark: Some("minecraft:chiseled_sandstone"),
        health: 400.0,
        damage: 11.0,
        speed: 0.32,
        scale: 1.25,
        element: Element::Sun,
        attacks: &[(Charge, 130), (Rain, 150), (Star, 210), (Nova, 190)],
        helpers: &[],
        trophy: "sun_heart",
        prizes: &[("sunlance", 0.35), ("relic_leggings", 0.2)],
        sounds: ["minecraft:entity.ravager.ambient", "minecraft:entity.ravager.hurt", "minecraft:entity.ravager.death"],
        roar: "minecraft:entity.ravager.roar",
        greeting: "Something in the dark opens an eye like noon.",
        about: "It lies under the Ziggurat of the Sun. It runs straight: step aside. Keep moving when the sky falls, and leave its side when its mane glows.",
    },
    Foe {
        id: "winter_queen",
        name: "The Winter Queen",
        like: ZOMBIE,
        mark: Some("minecraft:chiseled_quartz_block"),
        health: 320.0,
        damage: 8.0,
        speed: 0.27,
        scale: 1.5,
        element: Element::Frost,
        attacks: &[(Line, 90), (Nova, 190), (Blink, 170), (Rain, 160), (Call, 430)],
        helpers: &["minecraft:stray"],
        trophy: "frozen_tear",
        prizes: &[("frostfang", 0.35), ("relic_boots", 0.2)],
        sounds: ["minecraft:block.amethyst_block.chime", "minecraft:entity.player.hurt_freeze", "minecraft:block.glass.break"],
        roar: "minecraft:entity.evoker.prepare_attack",
        greeting: "You let the cold in. Good.",
        about: "She rules the Frost Citadel. Frost runs along the ground towards you: go sideways. When snow swirls around her, get away.",
    },
    Foe {
        id: "rootmother",
        name: "The Rootmother",
        like: ZOMBIE,
        mark: Some("minecraft:pale_oak_wood"),
        health: 400.0,
        damage: 9.0,
        speed: 0.2,
        scale: 1.6,
        element: Element::Root,
        attacks: &[(Roots, 170), (Rings, 210), (Call, 360), (Feast, 300), (Rain, 190)],
        helpers: &["minecraft:bogged", "minecraft:cave_spider"],
        trophy: "heartwood",
        prizes: &[("thornwhip", 0.35), ("relic_helmet", 0.2)],
        sounds: ["minecraft:block.wood.step", "minecraft:block.wood.break", "minecraft:block.wood.fall"],
        roar: "minecraft:entity.warden.roar",
        greeting: "Little axe-bearers. Come closer.",
        about: "She grew under the Elder Tree. Leave the green circles before the roots close. She feeds on what she calls: kill it first.",
    },
    Foe {
        id: "storm_regent",
        name: "The Storm Regent",
        like: ZOMBIE,
        mark: Some("minecraft:waxed_chiseled_copper"),
        health: 340.0,
        damage: 9.0,
        speed: 0.3,
        scale: 1.6,
        element: Element::Storm,
        attacks: &[(Bolts, 160), (Leap, 120), (Star, 220), (Nova, 200)],
        helpers: &[],
        trophy: "storm_core",
        prizes: &[("stormcaller", 0.35), ("feather_charm", 0.3), ("relic_chestplate", 0.2)],
        sounds: ["minecraft:entity.breeze.idle_ground", "minecraft:entity.player.hurt", "minecraft:entity.breeze.death"],
        roar: "minecraft:entity.lightning_bolt.thunder",
        greeting: "Who climbs my sky?",
        about: "The master of Skyhold. Lightning follows you: never stand still. The wind of a landing throws you, so stay away from the edge.",
    },
    Foe {
        id: "king_below",
        name: "The King Below",
        like: ZOMBIE,
        mark: Some("minecraft:chiseled_polished_blackstone"),
        health: 440.0,
        damage: 12.0,
        speed: 0.21,
        scale: 1.7,
        element: Element::Gold,
        attacks: &[(Rings, 160), (Call, 380), (Charge, 180), (Star, 230), (Feast, 330)],
        helpers: &["minecraft:zombie", "minecraft:skeleton"],
        trophy: "buried_crown",
        prizes: &[("kings_pick", 0.4), ("relic_leggings", 0.2)],
        sounds: ["minecraft:entity.piglin_brute.ambient", "minecraft:entity.piglin_brute.hurt", "minecraft:entity.piglin_brute.death"],
        roar: "minecraft:block.anvil.land",
        greeting: "The gold is counted. You are not in it.",
        about: "He sits in the Deep Hold and will not share. Jump over the rings of his hammer, and do not let his guards live: he takes their strength.",
    },
    Foe {
        id: "drowned_choirmaster",
        name: "The Drowned Choirmaster",
        like: ZOMBIE,
        mark: Some("minecraft:prismarine_bricks"),
        health: 340.0,
        damage: 8.0,
        speed: 0.23,
        scale: 1.6,
        element: Element::Tide,
        attacks: &[(Dirge, 260), (Rings, 170), (Line, 110), (Call, 420)],
        helpers: &["minecraft:drowned"],
        trophy: "tide_pearl",
        prizes: &[("tidecaller", 0.35), ("relic_boots", 0.2)],
        sounds: ["minecraft:entity.elder_guardian.ambient_land", "minecraft:entity.guardian.hurt_land", "minecraft:entity.elder_guardian.death_land"],
        roar: "minecraft:entity.elder_guardian.curse",
        greeting: "From the first verse, please.",
        about: "He leads the choir of the Sunken Cathedral. When he raises his staff to sing, run to him: only beside him is it quiet.",
    },
    Foe {
        id: "undefeated",
        name: "The Undefeated",
        like: ZOMBIE,
        mark: Some("minecraft:chiseled_red_sandstone"),
        health: 380.0,
        damage: 11.0,
        speed: 0.31,
        scale: 1.45,
        element: Element::Steel,
        attacks: &[(Charge, 120), (Shell, 380), (Leap, 150), (Nova, 170)],
        helpers: &[],
        trophy: "laurel",
        prizes: &[("gladius", 0.35), ("relic_helmet", 0.15), ("relic_boots", 0.15)],
        sounds: ["minecraft:entity.vindicator.ambient", "minecraft:entity.vindicator.hurt", "minecraft:entity.vindicator.death"],
        roar: "minecraft:event.raid.horn",
        greeting: "At last. A crowd.",
        about: "The champion of the Grand Colosseum. Behind the raised shield nothing reaches them; afterwards their arm is tired. Step aside when they charge.",
    },
    // ---- champions
    Foe {
        id: "hollow_baron",
        name: "The Hollow Baron",
        like: ZOMBIE,
        mark: None,
        health: 130.0,
        damage: 8.0,
        speed: 0.27,
        scale: 1.15,
        element: Element::Steel,
        attacks: &[(Charge, 150), (Call, 420)],
        helpers: &["minecraft:skeleton"],
        trophy: "relic_fragment",
        prizes: &[("delvers_lamp", 0.35), ("relic_leggings", 0.12)],
        sounds: ["minecraft:entity.skeleton_horse.ambient", "minecraft:entity.iron_golem.hurt", "minecraft:entity.iron_golem.death"],
        roar: "minecraft:entity.iron_golem.repair",
        greeting: "",
        about: "An empty suit of armour on the throne of the Old Castle.",
    },
    Foe {
        id: "mad_arcanist",
        name: "The Mad Arcanist",
        like: ZOMBIE,
        mark: None,
        health: 100.0,
        damage: 6.0,
        speed: 0.25,
        scale: 1.0,
        element: Element::Void,
        attacks: &[(Line, 80), (Blink, 120), (Nova, 200)],
        helpers: &[],
        trophy: "relic_fragment",
        prizes: &[("feather_charm", 0.3), ("pathfinder", 0.4)],
        sounds: ["minecraft:entity.illusioner.ambient", "minecraft:entity.illusioner.hurt", "minecraft:entity.illusioner.death"],
        roar: "minecraft:entity.illusioner.cast_spell",
        greeting: "",
        about: "Lives at the top of a tower that leans, and has no time for visitors.",
    },
    Foe {
        id: "bandit_chief",
        name: "The Bandit Chief",
        like: ZOMBIE,
        mark: None,
        health: 120.0,
        damage: 8.0,
        speed: 0.28,
        scale: 1.15,
        element: Element::Steel,
        attacks: &[(Leap, 130), (Nova, 170), (Call, 460)],
        helpers: &["minecraft:vindicator"],
        trophy: "relic_fragment",
        prizes: &[("pathfinder", 0.4), ("relic_boots", 0.12)],
        sounds: ["minecraft:entity.pillager.ambient", "minecraft:entity.pillager.hurt", "minecraft:entity.pillager.death"],
        roar: "minecraft:entity.pillager.celebrate",
        greeting: "",
        about: "Wanted in four towns. Found in the Bandit Fort.",
    },
    Foe {
        id: "gravekeeper",
        name: "The Gravekeeper",
        like: ZOMBIE,
        mark: None,
        health: 110.0,
        damage: 7.0,
        speed: 0.24,
        scale: 1.1,
        element: Element::Venom,
        attacks: &[(Call, 260), (Roots, 170), (Feast, 260)],
        helpers: &["minecraft:zombie", "minecraft:skeleton"],
        trophy: "relic_fragment",
        prizes: &[("delvers_lamp", 0.35), ("relic_chestplate", 0.1)],
        sounds: ["minecraft:entity.stray.ambient", "minecraft:entity.stray.hurt", "minecraft:entity.stray.death"],
        roar: "minecraft:entity.wither_skeleton.ambient",
        greeting: "",
        about: "Still digs in the crypt of the Ruined Abbey. Nobody asked for so many graves.",
    },
    Foe {
        id: "ghost_captain",
        name: "The Ghost Captain",
        like: ZOMBIE,
        mark: None,
        health: 140.0,
        damage: 8.0,
        speed: 0.26,
        scale: 1.1,
        element: Element::Tide,
        attacks: &[(Blink, 130), (Line, 110), (Call, 420)],
        helpers: &["minecraft:drowned"],
        trophy: "relic_fragment",
        prizes: &[("pathfinder", 0.4), ("relic_helmet", 0.12)],
        sounds: ["minecraft:entity.drowned.ambient", "minecraft:entity.drowned.hurt", "minecraft:entity.drowned.death"],
        roar: "minecraft:entity.drowned.ambient_water",
        greeting: "",
        about: "Commands the Ghost Galleon. The course has not changed in a hundred years.",
    },
    Foe {
        id: "corsair_captain",
        name: "The Corsair Captain",
        like: ZOMBIE,
        mark: None,
        health: 130.0,
        damage: 7.0,
        speed: 0.29,
        scale: 1.05,
        element: Element::Sun,
        attacks: &[(Rain, 120), (Leap, 150)],
        helpers: &[],
        trophy: "relic_fragment",
        prizes: &[("feather_charm", 0.5), ("relic_boots", 0.12)],
        sounds: ["minecraft:entity.vindicator.ambient", "minecraft:entity.vindicator.hurt", "minecraft:entity.vindicator.death"],
        roar: "minecraft:entity.firework_rocket.launch",
        greeting: "",
        about: "Flies the Sky Corsair, and has never paid for a landing.",
    },
    Foe {
        id: "forge_master",
        name: "The Forge Master",
        like: ZOMBIE,
        mark: None,
        health: 160.0,
        damage: 10.0,
        speed: 0.22,
        scale: 1.35,
        element: Element::Sun,
        attacks: &[(Rings, 170), (Line, 130), (Shell, 420)],
        helpers: &[],
        trophy: "relic_fragment",
        prizes: &[("delvers_lamp", 0.3), ("relic_chestplate", 0.14)],
        sounds: ["minecraft:block.blastfurnace.fire_crackle", "minecraft:block.anvil.hit", "minecraft:block.anvil.destroy"],
        roar: "minecraft:block.anvil.use",
        greeting: "",
        about: "Works in the Deep Forge, day and night, since there is neither down there.",
    },
    Foe {
        id: "brood_mother",
        name: "The Brood Mother",
        like: "minecraft:spider",
        mark: None,
        health: 140.0,
        damage: 7.0,
        speed: 0.32,
        scale: 1.5,
        element: Element::Venom,
        attacks: &[(Roots, 140), (Leap, 130), (Call, 300)],
        helpers: &["minecraft:cave_spider"],
        trophy: "relic_fragment",
        prizes: &[("thornwhip", 0.1), ("relic_leggings", 0.12)],
        sounds: ["minecraft:entity.spider.ambient", "minecraft:entity.spider.hurt", "minecraft:entity.spider.death"],
        roar: "minecraft:entity.spider.death",
        greeting: "",
        about: "Sits in the middle of the Brood Nest, and all the threads lead to her.",
    },
];

pub fn named(id: &str) -> Option<usize> {
    FOES.iter().position(|b| b.id == id)
}

/// The boss whose seal stands on this block.
pub fn sealed_by(under: &str) -> Option<usize> {
    let under = under.split('[').next().unwrap_or(under);
    FOES.iter().position(|b| b.mark == Some(under))
}

/// Which of them a mob is.
pub fn of(kind: &str) -> Option<usize> {
    kind.strip_prefix("landmarks:").and_then(named)
}

macro_rules! shapes {
    ($($id:literal),*) => {
        /// The shape, picture and movements of a mob.
        fn shape(id: &str) -> MobShape {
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
    "stone_warden", "hollow_watcher", "sun_devourer", "winter_queen", "rootmother", "storm_regent", "king_below", "drowned_choirmaster", "undefeated", "hollow_baron", "mad_arcanist",
    "bandit_chief", "gravekeeper", "ghost_captain", "corsair_captain", "forge_master", "brood_mother"
);

impl Foe {
    pub fn is_boss(&self) -> bool {
        self.mark.is_some()
    }

    pub fn kind(&self) -> String {
        format!("{}:{}", crate::ID, self.id)
    }

    /// The mob as the game knows it.
    pub fn mob(&self) -> CustomMob {
        let [ambient, hurt, death] = self.sounds;
        let grown = if self.like == ZOMBIE { ",IsBaby:0b,CanBreakDoors:0b" } else { "" };
        let mut mob = CustomMob::new(self.id, self.name, self.like)
            .shape(shape(self.id).head("head"))
            .health(self.health)
            .damage(self.damage)
            .speed(self.speed)
            .size(self.scale)
            .attribute("minecraft:follow_range", if self.is_boss() { 48.0 } else { 24.0 })
            .attribute("minecraft:knockback_resistance", if self.is_boss() { 1.0 } else { 0.6 })
            .attribute("minecraft:step_height", if self.is_boss() { 1.6 } else { 1.1 })
            .data(&format!("{{PersistenceRequired:1b,CanPickUpLoot:0b{grown}}}"))
            .burns_in_daylight(false)
            .drops_nothing()
            .experience(if self.is_boss() { 0 } else { 60 })
            .sounds(ambient, hurt, death);
        if self.like == ZOMBIE {
            mob = mob.attribute("minecraft:spawn_reinforcements", 0.0);
        }
        if matches!(self.element, Element::Sun | Element::Gold) {
            mob = mob.fireproof();
        }
        mob
    }

    pub fn max_health(&self, strength: f64, players: usize, per_player: f64) -> f64 {
        (self.health * strength * (1.0 + per_player * players.saturating_sub(1) as f64)).round().clamp(1.0, 1024.0)
    }

    /// The data (SNBT) that makes one as strong as it should be.
    pub fn data(&self, max_health: f64, strength: f64) -> String {
        format!(
            "{{attributes:[{{id:\"minecraft:max_health\",base:{max_health:.1}d}},{{id:\"minecraft:attack_damage\",base:{:.2}d}}],Health:{max_health:.1}f}}",
            self.damage * strength
        )
    }

    /// What each player who fought it gets. `first`: they never beat it before.
    pub fn loot(&self, rng: &mut Rng, first: bool) -> Vec<ItemStack> {
        let mut out = Vec::new();
        if self.is_boss() {
            out.push(gear::stack(self.trophy, 1));
            out.push(gear::stack("relic_fragment", rng.between(4, 8)));
            out.push(ItemStack::new("minecraft:diamond", rng.between(3, 6)));
            if rng.chance(0.4) {
                out.push(ItemStack::new("minecraft:netherite_scrap", rng.between(1, 2)));
            }
        } else {
            out.push(gear::stack(self.trophy, rng.between(2, 4)));
            out.push(ItemStack::new("minecraft:emerald", rng.between(3, 8)));
        }
        for (i, (item, chance)) in self.prizes.iter().enumerate() {
            if rng.chance(*chance) || (first && i == 0 && self.is_boss()) {
                out.push(gear::stack(item, 1));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::PLACES;

    #[test]
    fn every_seal_wakes_its_own_boss() {
        for (i, b) in FOES.iter().enumerate() {
            if let Some(mark) = b.mark {
                assert_eq!(sealed_by(&format!("{mark}[axis=y]")), Some(i));
                assert_eq!(FOES.iter().filter(|o| o.mark == b.mark).count(), 1);
                assert_eq!(PLACES.iter().filter(|p| p.boss == Some(b.id)).count(), 1, "{}", b.id);
                assert!(crate::files::FILES.iter().any(|f| f.0 == format!("landmarks/advancement/beaten/{}.json", b.id)));
            }
            for item in b.prizes.iter().map(|p| p.0).chain([b.trophy]) {
                assert!(gear::ITEMS.iter().any(|i| i.0 == item), "{item}");
            }
            assert_eq!(of(&b.kind()), Some(i));
        }
        assert_eq!(sealed_by("minecraft:stone"), None);
        assert_eq!(PLACES.iter().filter(|p| p.boss.is_some()).count(), 9);
    }

    #[test]
    fn who_calls_helpers_has_some() {
        for b in FOES {
            assert_eq!(b.attacks.iter().any(|a| a.0 == Call), !b.helpers.is_empty(), "{}", b.id);
        }
    }

    #[test]
    fn more_players_make_more_health() {
        let b = &FOES[1];
        assert_eq!(b.max_health(1.0, 1, 0.5), 340.0);
        assert_eq!(b.max_health(1.0, 3, 0.5), 680.0);
        assert_eq!(b.max_health(50.0, 9, 0.5), 1024.0, "the most the game allows");
    }

    #[test]
    fn the_first_win_brings_the_weapon() {
        let mut rng = Rng::new(3);
        for b in FOES.iter().filter(|b| b.is_boss()) {
            for _ in 0..20 {
                let all = b.loot(&mut rng, true);
                assert!([b.trophy, b.prizes[0].0].iter().all(|w| all.iter().any(|s| s.id == format!("landmarks:{w}"))));
            }
        }
    }
}
