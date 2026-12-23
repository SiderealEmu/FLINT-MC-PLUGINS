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
    /// Darkness swallows the hall. Only in the pools of light that are left is anyone safe.
    Eclipse,
    /// It listens for a moment: whoever moves is struck.
    Silence,
    /// Light falls after every player, again and again.
    Bolts,
    /// Raises its guard: hardly anything hurts it for a while. Then it lies open.
    Shell,
    /// Draws strength from its helpers, if they live.
    Feast,
}

/// What an attack is made of: how it looks, sounds and what it does to those it hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Star,
    Void,
    Glass,
    Hush,
    Bone,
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
        id: "vesper",
        name: "Vesper, the Last Light",
        like: ZOMBIE,
        mark: Some("lastlight:starmetal_block"),
        health: 520.0,
        damage: 13.0,
        speed: 0.25,
        scale: 1.7,
        element: Element::Star,
        attacks: &[(Rain, 150), (Eclipse, 440), (Star, 230), (Pull, 320), (Blink, 180), (Call, 480)],
        helpers: &["lastlight:voidwisp"],
        trophy: "last_ember",
        prizes: &[("dawnbreaker", 0.35), ("star_chestplate", 0.2), ("void_feather", 0.5)],
        sounds: ["minecraft:block.beacon.ambient", "minecraft:entity.allay.hurt", "minecraft:block.beacon.deactivate"],
        roar: "minecraft:entity.ender_dragon.growl",
        greeting: "One light left. Yours.",
        about: "It ate the stars, one after another, at the Starfall Crown. When it puts the light out, run to one of the pools of stars it could not swallow. When you feel it pull, run the other way.",
    },
    Foe {
        id: "nameless",
        name: "The Nameless Keeper",
        like: ZOMBIE,
        mark: Some("minecraft:chiseled_deepslate"),
        health: 400.0,
        damage: 11.0,
        speed: 0.24,
        scale: 1.5,
        element: Element::Hush,
        attacks: &[(Silence, 250), (Line, 100), (Blink, 170), (Call, 420), (Feast, 330)],
        helpers: &["lastlight:husher"],
        trophy: "blank_page",
        prizes: &[("unwriter", 0.35), ("star_helmet", 0.2)],
        sounds: ["minecraft:item.book.page_turn", "minecraft:entity.enderman.hurt", "minecraft:entity.warden.death"],
        roar: "minecraft:entity.warden.roar",
        greeting: "You still have a name. How careless.",
        about: "It keeps the Unwritten Archive. When it listens, do not take a step. It draws strength from the hushers it calls, so strike them down first.",
    },
    Foe {
        id: "shardqueen",
        name: "The Shard Queen",
        like: "minecraft:spider",
        mark: Some("minecraft:budding_amethyst"),
        health: 420.0,
        damage: 11.0,
        speed: 0.3,
        scale: 1.4,
        element: Element::Glass,
        attacks: &[(Leap, 140), (Star, 220), (Shell, 440), (Rings, 190), (Call, 420)],
        helpers: &["lastlight:shardback"],
        trophy: "queen_facet",
        prizes: &[("prismblade", 0.35), ("star_leggings", 0.2), ("star_boots", 0.2)],
        sounds: ["minecraft:block.amethyst_block.chime", "minecraft:block.glass.break", "minecraft:block.glass.break"],
        roar: "minecraft:block.amethyst_block.resonate",
        greeting: "Mind the floor. It was somebody.",
        about: "She sits in the Shattered Court. Jump over the rings. While her shell is closed blades slide off and splinters fly: wait until it opens, then strike hard.",
    },
    // ---- champions
    Foe {
        id: "shepherd",
        name: "The Bone Shepherd",
        like: ZOMBIE,
        mark: None,
        health: 170.0,
        damage: 9.0,
        speed: 0.26,
        scale: 1.25,
        element: Element::Bone,
        attacks: &[(Line, 120), (Call, 320), (Leap, 170)],
        helpers: &["lastlight:riftstalker"],
        trophy: "raw_star",
        prizes: &[("herders_crook", 0.45), ("star_boots", 0.12)],
        sounds: ["minecraft:entity.skeleton_horse.ambient", "minecraft:entity.skeleton.hurt", "minecraft:entity.skeleton.death"],
        roar: "minecraft:entity.wither_skeleton.ambient",
        greeting: "",
        about: "Still leads its hounds round the bones of the First Dragon.",
    },
    Foe {
        id: "astronomer",
        name: "The Blind Astronomer",
        like: ZOMBIE,
        mark: None,
        health: 140.0,
        damage: 7.0,
        speed: 0.24,
        scale: 1.05,
        element: Element::Star,
        attacks: &[(Bolts, 170), (Blink, 140), (Nova, 200)],
        helpers: &[],
        trophy: "raw_star",
        prizes: &[("starfall_bow", 0.45), ("star_compass", 0.6), ("star_helmet", 0.12)],
        sounds: ["minecraft:entity.illusioner.ambient", "minecraft:entity.illusioner.hurt", "minecraft:entity.illusioner.death"],
        roar: "minecraft:entity.illusioner.cast_spell",
        greeting: "",
        about: "Watches a star that went out long ago, from the Blind Observatory.",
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
    kind.strip_prefix("lastlight:").and_then(named)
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
    "vesper", "nameless", "shardqueen", "shepherd", "astronomer"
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
            out.push(gear::stack("raw_star", rng.between(5, 9)));
            out.push(ItemStack::new("minecraft:diamond", rng.between(4, 8)));
            if rng.chance(0.5) {
                out.push(ItemStack::new("minecraft:netherite_scrap", rng.between(1, 2)));
            }
        } else {
            out.push(gear::stack(self.trophy, rng.between(2, 5)));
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
                assert!(crate::files::FILES.iter().any(|f| f.0 == format!("lastlight/advancement/beaten/{}.json", b.id)));
            }
            for item in b.prizes.iter().map(|p| p.0).chain([b.trophy]) {
                assert!(gear::ITEMS.iter().any(|i| i.0 == item), "{item}");
            }
            assert_eq!(of(&b.kind()), Some(i));
        }
        assert_eq!(sealed_by("minecraft:stone"), None);
        assert_eq!(PLACES.iter().filter(|p| p.boss.is_some()).count(), 3);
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
        assert_eq!(b.max_health(1.0, 1, 0.5), 400.0);
        assert_eq!(b.max_health(1.0, 3, 0.5), 800.0);
        assert_eq!(b.max_health(50.0, 9, 0.5), 1024.0, "the most the game allows");
    }

    #[test]
    fn the_first_win_brings_the_weapon() {
        let mut rng = Rng::new(3);
        for b in FOES.iter().filter(|b| b.is_boss()) {
            for _ in 0..20 {
                let all = b.loot(&mut rng, true);
                assert!([b.trophy, b.prizes[0].0].iter().all(|w| all.iter().any(|s| s.id == format!("lastlight:{w}"))));
            }
        }
    }
}
