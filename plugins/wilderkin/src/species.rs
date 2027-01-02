//! The animals: where they live, what they are like, what they eat and what they give. Nothing here
//! talks to the server.

use crate::land::*;
use flint_plugin::prelude::*;
use std::collections::HashMap;
use std::sync::LazyLock;

/// How it takes a player who comes near.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nature {
    /// Minds nobody, and runs when it is hurt.
    Calm,
    /// Runs from whoever comes this near. Not from those who sneak, or who hold out what it likes.
    Shy(f32),
    /// Minds nobody, but hits back.
    Bold,
    /// Warns whoever comes this near, and then goes at them.
    Proud(f64),
    /// Goes after players it sees within so many blocks: at any time, or only at night.
    Hunter(f32, When),
}

impl Nature {
    /// How much more or less often such a one comes where the land is to be this dangerous.
    pub fn share(self, peril: f64) -> f64 {
        match self {
            Nature::Hunter(..) => peril,
            Nature::Proud(_) => peril.min(1.0),
            Nature::Calm | Nature::Shy(_) | Nature::Bold => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    Day,
    Night,
}

/// What it eats out of a hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diet {
    Grass,
    Meat,
    Fish,
    Seeds,
    Fruit,
    Nuts,
    Anything,
    /// The mythical ones have tastes of their own.
    Gold,
    Embers,
    Stars,
}

const GRASS: &[&str] = &[
    "minecraft:wheat", "minecraft:short_grass", "minecraft:tall_grass", "minecraft:hay_block", "minecraft:apple", "minecraft:carrot", "minecraft:beetroot", "minecraft:sugar_cane", "homegrown:corn", "homegrown:lettuce", "homegrown:cabbage",
    "homegrown:kale", "homegrown:cucumber", "homegrown:leek",
];
const MEAT: &[&str] = &[
    "minecraft:beef", "minecraft:porkchop", "minecraft:mutton", "minecraft:chicken", "minecraft:rabbit", "minecraft:rotten_flesh", "minecraft:cooked_beef", "minecraft:cooked_porkchop", "minecraft:cooked_mutton", "minecraft:cooked_chicken",
    "minecraft:cooked_rabbit", "wilderkin:venison", "wilderkin:cooked_venison",
];
const FISH: &[&str] = &["minecraft:cod", "minecraft:salmon", "minecraft:tropical_fish", "minecraft:cooked_cod", "minecraft:cooked_salmon", "homegrown:sushi"];
const SEEDS: &[&str] = &[
    "minecraft:wheat_seeds", "minecraft:melon_seeds", "minecraft:pumpkin_seeds", "minecraft:beetroot_seeds", "minecraft:torchflower_seeds", "minecraft:bread", "homegrown:corn", "homegrown:popcorn", "homegrown:cooked_rice", "homegrown:lettuce_seeds",
    "homegrown:tomato_seeds", "homegrown:strawberry_seeds",
];
const FRUIT: &[&str] = &[
    "minecraft:apple", "minecraft:melon_slice", "minecraft:sweet_berries", "minecraft:glow_berries", "minecraft:chorus_fruit", "minecraft:bamboo", "homegrown:strawberry", "homegrown:grapes", "homegrown:tomato", "homegrown:coffee_cherries",
];
const NUTS: &[&str] = &["minecraft:cocoa_beans", "minecraft:pumpkin_seeds", "minecraft:wheat_seeds", "minecraft:brown_mushroom", "minecraft:red_mushroom", "minecraft:sweet_berries", "homegrown:coffee_beans", "homegrown:popcorn"];
const GOLD: &[&str] = &["minecraft:golden_apple", "minecraft:golden_carrot", "minecraft:glistering_melon_slice", "homegrown:strawberry_tart"];
const EMBERS: &[&str] = &["minecraft:blaze_powder", "minecraft:magma_cream", "minecraft:crimson_fungus", "homegrown:chili"];
const STARS: &[&str] = &["minecraft:chorus_fruit", "minecraft:popped_chorus_fruit", "minecraft:glowstone_dust", "minecraft:glow_berries"];

impl Diet {
    fn lists(self) -> &'static [&'static [&'static str]] {
        match self {
            Diet::Grass => &[GRASS],
            Diet::Meat => &[MEAT],
            Diet::Fish => &[FISH],
            Diet::Seeds => &[SEEDS],
            Diet::Fruit => &[FRUIT],
            Diet::Nuts => &[NUTS, FRUIT],
            Diet::Anything => &[FRUIT, NUTS, SEEDS, MEAT, FISH],
            Diet::Gold => &[GOLD],
            Diet::Embers => &[EMBERS],
            Diet::Stars => &[STARS],
        }
    }
    /// A treat is liked by everyone.
    pub fn likes(self, item: &str) -> bool {
        item == crate::content::TREAT || self.lists().iter().any(|l| l.contains(&item))
    }
    pub fn name(self) -> &'static str {
        match self {
            Diet::Grass => "wheat, carrots, apples and greens",
            Diet::Meat => "meat",
            Diet::Fish => "fish",
            Diet::Seeds => "seeds and bread",
            Diet::Fruit => "fruit and berries",
            Diet::Nuts => "seeds, mushrooms and berries",
            Diet::Anything => "nearly anything",
            Diet::Gold => "golden apples and golden carrots",
            Diet::Embers => "blaze powder and magma cream",
            Diet::Stars => "chorus fruit and glow berries",
        }
    }
}

/// How often it is met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Myth,
}

impl Rarity {
    pub fn weight(self) -> u32 {
        match self {
            Rarity::Common => 24,
            Rarity::Uncommon => 12,
            Rarity::Rare => 5,
            Rarity::Myth => 1,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Rarity::Common => "common",
            Rarity::Uncommon => "uncommon",
            Rarity::Rare => "rare",
            Rarity::Myth => "mythical",
        }
    }
}

/// Small enough for the carrying basket.
pub const SMALL: u32 = 1;
/// Can be ridden, with a saddle.
pub const RIDES: u32 = 2;
/// Gives milk.
pub const MILK: u32 = 4;
/// Lives at the water's edge.
pub const BANK: u32 = 8;
/// Rests on the water.
pub const SWIMS: u32 = 16;
/// Not seen in winter: it sleeps, or has gone south.
pub const NO_WINTER: u32 = 32;
/// Takes food from those who don't look.
pub const THIEF: u32 = 64;
/// Rides on through the air.
pub const SOARS: u32 = 128;
/// Neither fire nor lava hurts it.
pub const FIREPROOF: u32 = 256;
/// It flies.
pub const FLIES: u32 = 512;

type Drop = (&'static str, u8, u8);

#[derive(Debug)]
pub struct Species {
    /// Also the name of its shape, its pictures and its egg.
    pub id: &'static str,
    pub name: &'static str,
    /// The game's mob it walks, swims and breeds as.
    pub like: &'static str,
    pub health: f64,
    pub speed: f64,
    pub damage: f32,
    pub nature: Nature,
    pub diet: Diet,
    pub lands: u32,
    pub rarity: Rarity,
    pub group: (u32, u32),
    pub when: When,
    pub traits: u32,
    pub drops: &'static [Drop],
    /// What it brings a friend now and then.
    pub gifts: &'static [Drop],
    /// What brushing gives.
    pub coat: Option<&'static str>,
    pub sounds: [&'static str; 3],
    /// How it calls, and how high.
    pub call: (&'static str, f32),
    /// What it shows a friend who holds out a stick.
    pub trick: &'static str,
    pub about: &'static str,
}

const COW: &str = "minecraft:cow";
const PIG: &str = "minecraft:pig";
const WOLF: &str = "minecraft:wolf";
const BEAR: &str = "minecraft:polar_bear";
const HORSE: &str = "minecraft:horse";
const HEN: &str = "minecraft:chicken";
const PARROT: &str = "minecraft:parrot";

const VENISON: &str = "wilderkin:venison";
const FUR: &str = "wilderkin:soft_fur";
const PLUME: &str = "wilderkin:plume";
const LEATHER: &str = "minecraft:leather";
const FEATHER: &str = "minecraft:feather";
const NONE: [&str; 3] = ["", "minecraft:entity.fox.hurt", "minecraft:entity.fox.death"];
const DEER: [&str; 3] = ["", "minecraft:entity.goat.hurt", "minecraft:entity.goat.death"];
const CAT: [&str; 3] = ["", "minecraft:entity.ocelot.hurt", "minecraft:entity.ocelot.death"];
const GROWL: [&str; 3] = ["minecraft:entity.polar_bear.ambient", "minecraft:entity.polar_bear.hurt", "minecraft:entity.polar_bear.death"];
const HOG: [&str; 3] = ["minecraft:entity.hoglin.ambient", "minecraft:entity.hoglin.hurt", "minecraft:entity.hoglin.death"];
const OX: [&str; 3] = ["minecraft:entity.cow.ambient", "minecraft:entity.cow.hurt", "minecraft:entity.cow.death"];
const GIANT: [&str; 3] = ["minecraft:entity.sniffer.idle", "minecraft:entity.sniffer.hurt", "minecraft:entity.sniffer.death"];
const NEIGH: [&str; 3] = ["minecraft:entity.donkey.ambient", "minecraft:entity.donkey.hurt", "minecraft:entity.donkey.death"];
const SQUEAK: [&str; 3] = ["minecraft:entity.rabbit.ambient", "minecraft:entity.rabbit.hurt", "minecraft:entity.rabbit.death"];
const SHELL: [&str; 3] = ["", "minecraft:entity.turtle.hurt", "minecraft:entity.turtle.death"];
const SCALES: [&str; 3] = ["", "minecraft:entity.frog.hurt", "minecraft:entity.frog.death"];
const APE: [&str; 3] = ["", "minecraft:entity.hoglin.hurt", "minecraft:entity.hoglin.death"];
const BIRD: [&str; 3] = ["", "minecraft:entity.parrot.hurt", "minecraft:entity.parrot.death"];
const SNOUT: [&str; 3] = ["", "minecraft:entity.polar_bear.hurt", "minecraft:entity.polar_bear.death"];

const S: Species = Species {
    id: "",
    name: "",
    like: PIG,
    health: 10.0,
    speed: 0.25,
    damage: 0.0,
    nature: Nature::Calm,
    diet: Diet::Grass,
    lands: 0,
    rarity: Rarity::Common,
    group: (1, 2),
    when: When::Always,
    traits: 0,
    drops: &[],
    gifts: &[],
    coat: None,
    sounds: NONE,
    call: ("minecraft:entity.fox.ambient", 1.0),
    trick: "call",
    about: "",
};
/// A bird that flies.
const B: Species = Species {
    like: PARROT,
    health: 6.0,
    speed: 0.22,
    nature: Nature::Shy(6.0),
    diet: Diet::Seeds,
    traits: FLIES | SMALL,
    drops: &[(FEATHER, 0, 2)],
    gifts: &[("minecraft:wheat_seeds", 1, 3), (FEATHER, 1, 2)],
    coat: Some(PLUME),
    sounds: BIRD,
    call: ("minecraft:entity.parrot.ambient", 1.2),
    ..S
};

pub const SPECIES: &[Species] = &[
    // ---- woods
    Species {
        id: "doe",
        name: "Doe",
        like: COW,
        speed: 0.27,
        nature: Nature::Shy(11.0),
        lands: WOOD | TAIGA | FLOWER,
        group: (2, 4),
        traits: MILK,
        drops: &[(VENISON, 1, 2), (LEATHER, 0, 1)],
        gifts: &[("minecraft:sweet_berries", 1, 3), ("minecraft:brown_mushroom", 1, 2)],
        coat: Some(FUR),
        sounds: DEER,
        call: ("minecraft:entity.goat.ambient", 1.5),
        about: "Lifts her head at every twig that cracks. Sneak, with an apple in your hand.",
        ..S
    },
    Species {
        id: "stag",
        name: "Stag",
        like: COW,
        health: 16.0,
        speed: 0.27,
        damage: 4.0,
        nature: Nature::Shy(9.0),
        lands: WOOD | TAIGA,
        rarity: Rarity::Uncommon,
        group: (1, 1),
        drops: &[(VENISON, 1, 3), (LEATHER, 0, 2), ("wilderkin:antler", 0, 1)],
        gifts: &[("wilderkin:antler", 1, 1), ("minecraft:sweet_berries", 1, 3)],
        coat: Some(FUR),
        sounds: DEER,
        call: ("minecraft:entity.ravager.ambient", 1.7),
        about: "Sheds his antlers now and then. A friend gets to keep them.",
        ..S
    },
    Species {
        id: "moose",
        name: "Moose",
        like: HORSE,
        health: 34.0,
        speed: 0.22,
        damage: 7.0,
        nature: Nature::Proud(6.0),
        lands: TAIGA | SWAMP | SNOW,
        rarity: Rarity::Uncommon,
        group: (1, 1),
        traits: RIDES | MILK | BANK,
        drops: &[(VENISON, 2, 4), (LEATHER, 1, 3), ("wilderkin:antler", 0, 2)],
        gifts: &[("wilderkin:antler", 1, 1), ("minecraft:lily_pad", 1, 2)],
        coat: Some(FUR),
        sounds: OX,
        call: ("minecraft:entity.ravager.ambient", 1.2),
        about: "Taller than you, and in no hurry. Give it room. With a saddle it wades through any bog.",
        ..S
    },
    Species {
        id: "boar",
        name: "Wild Boar",
        like: PIG,
        health: 18.0,
        speed: 0.29,
        damage: 4.0,
        nature: Nature::Proud(9.0),
        diet: Diet::Nuts,
        lands: WOOD | DARK | JUNGLE,
        group: (1, 3),
        drops: &[("minecraft:porkchop", 1, 3), (LEATHER, 0, 1)],
        gifts: &[("wilderkin:truffle", 1, 2), ("wilderkin:truffle", 1, 1), ("minecraft:brown_mushroom", 1, 3)],
        sounds: HOG,
        call: ("minecraft:entity.hoglin.angry", 1.3),
        trick: "dig",
        about: "Paws the ground when you are too close, and then it charges. A tame one smells truffles under a metre of soil.",
        ..S
    },
    Species {
        id: "bison",
        name: "Bison",
        like: BEAR,
        health: 40.0,
        speed: 0.22,
        damage: 7.0,
        nature: Nature::Bold,
        lands: PLAIN,
        group: (2, 5),
        traits: MILK,
        drops: &[("minecraft:beef", 2, 5), (LEATHER, 1, 3), (FUR, 1, 2)],
        gifts: &[(FUR, 2, 3)],
        coat: Some(FUR),
        sounds: OX,
        call: ("minecraft:entity.cow.ambient", 0.6),
        trick: "paw",
        about: "The herd grazes past as if you were a stone. Do not make it look up.",
        ..S
    },
    Species {
        id: "bear",
        name: "Brown Bear",
        like: BEAR,
        health: 36.0,
        speed: 0.25,
        damage: 7.0,
        nature: Nature::Proud(6.0),
        diet: Diet::Anything,
        lands: TAIGA | PEAK,
        rarity: Rarity::Uncommon,
        traits: NO_WINTER,
        drops: &[(LEATHER, 1, 2), (FUR, 1, 3)],
        gifts: &[("minecraft:salmon", 1, 2), ("minecraft:honeycomb", 1, 2), ("minecraft:sweet_berries", 2, 4)],
        coat: Some(FUR),
        sounds: GROWL,
        call: ("minecraft:entity.polar_bear.warning", 0.8),
        trick: "stand",
        about: "Stands up to have a better look at you. Sleeps all winter, and brings friends salmon and honeycomb.",
        ..S
    },
    Species {
        id: "blackbear",
        name: "Black Bear",
        like: BEAR,
        health: 26.0,
        speed: 0.25,
        damage: 5.0,
        nature: Nature::Bold,
        diet: Diet::Anything,
        lands: WOOD | DARK | SWAMP,
        rarity: Rarity::Uncommon,
        traits: NO_WINTER,
        drops: &[(LEATHER, 0, 2), (FUR, 1, 2)],
        gifts: &[("minecraft:honeycomb", 1, 2), ("minecraft:sweet_berries", 2, 4)],
        coat: Some(FUR),
        sounds: GROWL,
        call: ("minecraft:entity.polar_bear.warning", 1.1),
        trick: "stand",
        about: "Only wants the berries. Leave it to them and nobody is hurt.",
        ..S
    },
    Species {
        id: "raccoon",
        name: "Raccoon",
        like: WOLF,
        speed: 0.28,
        nature: Nature::Shy(4.0),
        diet: Diet::Anything,
        lands: WOOD | SWAMP | DARK,
        when: When::Night,
        traits: SMALL | THIEF,
        drops: &[(FUR, 0, 1)],
        gifts: &[("minecraft:string", 1, 2), ("minecraft:gold_nugget", 1, 4), ("minecraft:bread", 1, 1), ("minecraft:glass_bottle", 1, 1)],
        coat: Some(FUR),
        call: ("minecraft:entity.fox.screech", 1.6),
        trick: "stand",
        about: "Has been through your things. Will go through other people's things for you, if you feed it.",
        ..S
    },
    Species {
        id: "badger",
        name: "Badger",
        like: PIG,
        health: 14.0,
        damage: 3.0,
        nature: Nature::Proud(3.0),
        diet: Diet::Anything,
        lands: WOOD | FLOWER,
        when: When::Night,
        rarity: Rarity::Uncommon,
        traits: SMALL,
        drops: &[(FUR, 0, 1)],
        gifts: &[("minecraft:flint", 1, 2), ("minecraft:clay_ball", 1, 3), ("minecraft:raw_iron", 1, 2)],
        coat: Some(FUR),
        call: ("minecraft:entity.hoglin.ambient", 1.8),
        trick: "dig",
        about: "Digs like nobody else. What it finds down there it leaves at a friend's feet.",
        ..S
    },
    Species {
        id: "skunk",
        name: "Skunk",
        like: PIG,
        health: 8.0,
        nature: Nature::Proud(4.0),
        diet: Diet::Anything,
        lands: WOOD | PLAIN,
        when: When::Night,
        rarity: Rarity::Uncommon,
        traits: SMALL,
        gifts: &[("minecraft:brown_mushroom", 1, 2), ("minecraft:gunpowder", 1, 1)],
        coat: Some(FUR),
        call: ("minecraft:entity.fox.sniff", 1.2),
        trick: "spray",
        about: "Turns its back on you and lifts its tail. That is all the warning there is. Monsters do not like the smell either.",
        ..S
    },
    Species {
        id: "hedgehog",
        name: "Hedgehog",
        like: PIG,
        health: 6.0,
        speed: 0.18,
        diet: Diet::Fruit,
        lands: WOOD | FLOWER | PLAIN,
        when: When::Night,
        traits: SMALL | NO_WINTER,
        gifts: &[("minecraft:apple", 1, 1), ("minecraft:sweet_berries", 1, 2)],
        coat: Some("wilderkin:quill"),
        sounds: SQUEAK,
        call: ("minecraft:entity.fox.sniff", 1.7),
        trick: "curl",
        about: "Rolls up when anyone runs past. Whoever hits it has only themselves to blame.",
        ..S
    },
    Species {
        id: "porcupine",
        name: "Porcupine",
        like: PIG,
        health: 14.0,
        speed: 0.18,
        damage: 2.0,
        nature: Nature::Proud(3.0),
        diet: Diet::Nuts,
        lands: WOOD | TAIGA,
        rarity: Rarity::Uncommon,
        traits: SMALL,
        drops: &[("wilderkin:quill", 1, 4)],
        gifts: &[("wilderkin:quill", 2, 4)],
        coat: Some("wilderkin:quill"),
        sounds: SQUEAK,
        call: ("minecraft:entity.fox.sniff", 1.0),
        trick: "bristle",
        about: "Brush it. Carefully. The quills make arrows.",
        ..S
    },
    Species {
        id: "squirrel",
        name: "Squirrel",
        like: PIG,
        health: 4.0,
        speed: 0.34,
        nature: Nature::Shy(5.0),
        diet: Diet::Nuts,
        lands: WOOD | FLOWER | TAIGA,
        when: When::Day,
        group: (1, 3),
        traits: SMALL,
        gifts: &[("minecraft:oak_sapling", 1, 1), ("minecraft:wheat_seeds", 2, 4), ("minecraft:pumpkin_seeds", 1, 2), ("minecraft:cocoa_beans", 1, 2), ("minecraft:birch_sapling", 1, 1)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.bat.ambient", 0.8),
        trick: "stand",
        about: "Buries more than it can remember. It remembers for a friend.",
        ..S
    },
    Species {
        id: "beaver",
        name: "Beaver",
        like: PIG,
        health: 12.0,
        speed: 0.2,
        diet: Diet::Fruit,
        lands: WOOD | TAIGA | SWAMP | RIVER,
        traits: SMALL | BANK,
        drops: &[(FUR, 0, 2)],
        gifts: &[("minecraft:oak_log", 1, 3), ("minecraft:stick", 2, 6), ("minecraft:spruce_log", 1, 3)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.rabbit.ambient", 0.6),
        trick: "stand",
        about: "Has wood to spare, always.",
        ..S
    },
    Species {
        id: "otter",
        name: "Otter",
        like: WOLF,
        speed: 0.28,
        diet: Diet::Fish,
        lands: RIVER | SWAMP | TAIGA | SHORE,
        group: (2, 3),
        traits: SMALL | BANK,
        drops: &[(FUR, 0, 1)],
        gifts: &[("minecraft:cod", 1, 2), ("minecraft:salmon", 1, 1), ("minecraft:nautilus_shell", 1, 1), ("minecraft:clay_ball", 1, 3)],
        coat: Some(FUR),
        call: ("minecraft:entity.dolphin.ambient", 1.7),
        trick: "stand",
        about: "Works two minutes a day and plays the rest. Shares its fish.",
        ..S
    },
    Species {
        id: "lynx",
        name: "Lynx",
        like: WOLF,
        health: 16.0,
        speed: 0.31,
        damage: 4.0,
        nature: Nature::Shy(10.0),
        diet: Diet::Meat,
        lands: TAIGA | SNOW | DARK,
        when: When::Night,
        rarity: Rarity::Rare,
        group: (1, 1),
        drops: &[(FUR, 1, 2)],
        gifts: &[("minecraft:rabbit", 1, 1), ("minecraft:rabbit_hide", 1, 2)],
        coat: Some(FUR),
        sounds: CAT,
        call: ("minecraft:entity.ocelot.ambient", 0.7),
        about: "You see it once: ears with brushes, two yellow eyes, gone. It fights for the few it trusts.",
        ..S
    },
    // ---- plains and savanna
    Species {
        id: "zebra",
        name: "Zebra",
        like: HORSE,
        health: 22.0,
        speed: 0.27,
        nature: Nature::Shy(7.0),
        lands: SAVANNA,
        group: (3, 5),
        traits: RIDES,
        drops: &[(LEATHER, 0, 2)],
        gifts: &[("minecraft:short_grass", 1, 3), (FUR, 1, 1)],
        coat: Some(FUR),
        sounds: NEIGH,
        call: ("minecraft:entity.donkey.ambient", 1.3),
        about: "Everyone says they cannot be ridden. Everyone has not brought enough carrots.",
        ..S
    },
    Species {
        id: "gazelle",
        name: "Gazelle",
        like: COW,
        speed: 0.33,
        nature: Nature::Shy(12.0),
        lands: SAVANNA | DESERT,
        group: (3, 6),
        drops: &[(VENISON, 1, 2), (LEATHER, 0, 1)],
        gifts: &[("minecraft:short_grass", 1, 3)],
        coat: Some(FUR),
        sounds: DEER,
        call: ("minecraft:entity.goat.ambient", 1.7),
        about: "What the cheetah is so fast for.",
        ..S
    },
    Species {
        id: "giraffe",
        name: "Giraffe",
        like: HORSE,
        health: 36.0,
        speed: 0.2,
        damage: 6.0,
        lands: SAVANNA,
        rarity: Rarity::Uncommon,
        group: (1, 3),
        traits: RIDES,
        drops: &[(LEATHER, 1, 3)],
        gifts: &[("minecraft:acacia_sapling", 1, 2), ("minecraft:acacia_leaves", 1, 3), ("minecraft:apple", 1, 2)],
        coat: Some(FUR),
        sounds: ["", "minecraft:entity.camel.hurt", "minecraft:entity.camel.death"],
        call: ("minecraft:entity.camel.ambient", 0.9),
        about: "Eats what no one else can reach. The view from its back is worth the saddle.",
        ..S
    },
    Species {
        id: "elephant",
        name: "Elephant",
        like: HORSE,
        health: 80.0,
        speed: 0.19,
        damage: 12.0,
        nature: Nature::Bold,
        diet: Diet::Fruit,
        lands: SAVANNA | JUNGLE,
        rarity: Rarity::Uncommon,
        group: (2, 4),
        traits: RIDES,
        drops: &[(LEATHER, 2, 5)],
        gifts: &[("minecraft:melon_slice", 2, 5), ("minecraft:jungle_log", 1, 3)],
        sounds: GIANT,
        call: ("minecraft:entity.ravager.roar", 1.5),
        trick: "trumpet",
        about: "Hand it a bucket of water and stand back. It puts out fires, waters fields and washes friends.",
        ..S
    },
    Species {
        id: "rhino",
        name: "Rhinoceros",
        like: BEAR,
        health: 60.0,
        speed: 0.24,
        damage: 10.0,
        nature: Nature::Proud(8.0),
        lands: SAVANNA,
        rarity: Rarity::Rare,
        drops: &[(LEATHER, 2, 4)],
        gifts: &[("minecraft:clay_ball", 2, 4)],
        sounds: GIANT,
        call: ("minecraft:entity.ravager.ambient", 0.9),
        trick: "paw",
        about: "Sees badly, so it charges first. Step aside at the last moment.",
        ..S
    },
    Species {
        id: "hippo",
        name: "Hippopotamus",
        like: BEAR,
        health: 60.0,
        speed: 0.22,
        damage: 9.0,
        nature: Nature::Proud(7.0),
        lands: SAVANNA | RIVER_HOT,
        rarity: Rarity::Uncommon,
        group: (1, 3),
        traits: BANK,
        drops: &[(LEATHER, 1, 4)],
        gifts: &[("minecraft:lily_pad", 1, 3), ("minecraft:clay_ball", 2, 4)],
        sounds: HOG,
        call: ("minecraft:entity.hoglin.ambient", 0.5),
        trick: "yawn",
        about: "That is not a yawn. That is the warning.",
        ..S
    },
    Species {
        id: "lion",
        name: "Lion",
        like: BEAR,
        health: 34.0,
        speed: 0.28,
        damage: 8.0,
        nature: Nature::Hunter(12.0, When::Night),
        diet: Diet::Meat,
        lands: SAVANNA,
        rarity: Rarity::Uncommon,
        group: (1, 1),
        drops: &[(LEATHER, 0, 2), (FUR, 1, 2)],
        gifts: &[("minecraft:beef", 1, 2), ("minecraft:bone", 1, 3)],
        coat: Some(FUR),
        sounds: GROWL,
        call: ("minecraft:entity.ravager.roar", 1.2),
        about: "Sleeps twenty hours. Do not be there for the other four. Fire keeps it away.",
        ..S
    },
    Species {
        id: "lioness",
        name: "Lioness",
        like: BEAR,
        health: 28.0,
        speed: 0.31,
        damage: 6.0,
        nature: Nature::Hunter(13.0, When::Night),
        diet: Diet::Meat,
        lands: SAVANNA,
        rarity: Rarity::Uncommon,
        group: (1, 3),
        drops: &[(LEATHER, 0, 2), (FUR, 1, 1)],
        gifts: &[("minecraft:beef", 1, 2), ("minecraft:bone", 1, 3)],
        coat: Some(FUR),
        sounds: GROWL,
        call: ("minecraft:entity.polar_bear.warning", 1.0),
        about: "Does the hunting. By night that may be you; by day it is gazelles.",
        ..S
    },
    Species {
        id: "hyena",
        name: "Hyena",
        like: WOLF,
        health: 16.0,
        speed: 0.29,
        damage: 4.0,
        nature: Nature::Hunter(13.0, When::Night),
        diet: Diet::Meat,
        lands: SAVANNA | BADLAND,
        group: (2, 4),
        when: When::Night,
        drops: &[("minecraft:bone", 0, 2)],
        gifts: &[("minecraft:bone", 1, 3), ("minecraft:rotten_flesh", 1, 2)],
        coat: Some(FUR),
        sounds: GROWL,
        call: ("minecraft:entity.witch.celebrate", 1.4),
        about: "You hear it laugh first. A torch in the hand spoils its appetite.",
        ..S
    },
    Species {
        id: "cheetah",
        name: "Cheetah",
        like: WOLF,
        health: 18.0,
        speed: 0.42,
        damage: 4.0,
        nature: Nature::Shy(9.0),
        diet: Diet::Meat,
        lands: SAVANNA,
        when: When::Day,
        rarity: Rarity::Uncommon,
        group: (1, 1),
        drops: &[(FUR, 1, 1)],
        gifts: &[("minecraft:rabbit", 1, 1), (VENISON, 1, 1)],
        coat: Some(FUR),
        sounds: CAT,
        call: ("minecraft:entity.cat.purreow", 0.8),
        about: "Nothing on legs is faster. Whoever it follows gets a little of that.",
        ..S
    },
    Species {
        id: "warthog",
        name: "Warthog",
        like: PIG,
        health: 14.0,
        speed: 0.28,
        damage: 3.0,
        nature: Nature::Proud(4.0),
        diet: Diet::Nuts,
        lands: SAVANNA | BADLAND,
        group: (2, 4),
        drops: &[("minecraft:porkchop", 1, 3)],
        gifts: &[("minecraft:brown_mushroom", 1, 2), ("minecraft:beetroot", 1, 2)],
        sounds: HOG,
        call: ("minecraft:entity.pig.ambient", 0.7),
        trick: "dig",
        about: "Runs with its tail straight up, like a flag. When it turns round, run as well.",
        ..S
    },
    Species {
        id: "meerkat",
        name: "Meerkat",
        like: PIG,
        health: 6.0,
        speed: 0.3,
        nature: Nature::Shy(4.0),
        diet: Diet::Anything,
        lands: SAVANNA | DESERT | BADLAND,
        when: When::Day,
        group: (3, 6),
        traits: SMALL,
        gifts: &[("minecraft:gold_nugget", 1, 4), ("minecraft:flint", 1, 1), ("minecraft:spider_eye", 1, 1)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.bat.ambient", 0.7),
        trick: "stand",
        about: "One always stands guard. A friend's meerkat whistles when monsters are near.",
        ..S
    },
    // ---- jungle
    Species {
        id: "tiger",
        name: "Tiger",
        like: BEAR,
        health: 34.0,
        speed: 0.31,
        damage: 8.0,
        nature: Nature::Hunter(11.0, When::Always),
        diet: Diet::Meat,
        lands: JUNGLE,
        rarity: Rarity::Rare,
        group: (1, 1),
        drops: &[(LEATHER, 0, 2), (FUR, 1, 2)],
        gifts: &[("minecraft:porkchop", 1, 2), ("minecraft:bone", 1, 2)],
        coat: Some(FUR),
        sounds: GROWL,
        call: ("minecraft:entity.ravager.roar", 1.4),
        about: "It has seen you already. Hold a torch, and do not run. A patient hand with meat can still win it over.",
        ..S
    },
    Species {
        id: "tapir",
        name: "Tapir",
        like: PIG,
        health: 14.0,
        speed: 0.22,
        nature: Nature::Shy(5.0),
        diet: Diet::Fruit,
        lands: JUNGLE | SWAMP_HOT,
        drops: &[(LEATHER, 0, 2)],
        gifts: &[("minecraft:melon_seeds", 1, 2), ("minecraft:cocoa_beans", 1, 3)],
        coat: Some(FUR),
        sounds: ["minecraft:entity.pig.ambient", "minecraft:entity.pig.hurt", "minecraft:entity.pig.death"],
        call: ("minecraft:entity.pig.ambient", 1.6),
        about: "Put together from what was left of the other animals, and very content with it.",
        ..S
    },
    Species {
        id: "capybara",
        name: "Capybara",
        like: PIG,
        health: 14.0,
        speed: 0.2,
        lands: JUNGLE | SWAMP | SWAMP_HOT | RIVER_HOT,
        group: (2, 5),
        traits: BANK,
        drops: &[(LEATHER, 0, 1)],
        gifts: &[("minecraft:sugar_cane", 1, 3), ("minecraft:lily_pad", 1, 2)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.rabbit.ambient", 0.5),
        about: "Friends with everyone, crocodiles included. Sit by one for a while and you feel better too.",
        ..S
    },
    Species {
        id: "sloth",
        name: "Sloth",
        like: PIG,
        health: 10.0,
        speed: 0.07,
        diet: Diet::Fruit,
        lands: JUNGLE,
        rarity: Rarity::Uncommon,
        group: (1, 1),
        traits: SMALL,
        gifts: &[("minecraft:moss_block", 1, 2), ("minecraft:vine", 1, 2)],
        coat: Some("minecraft:moss_carpet"),
        call: ("minecraft:entity.panda.pre_sneeze", 0.7),
        trick: "hang",
        about: "On its way to you since this morning.",
        ..S
    },
    Species {
        id: "gorilla",
        name: "Gorilla",
        like: BEAR,
        health: 44.0,
        speed: 0.24,
        damage: 8.0,
        nature: Nature::Proud(5.0),
        diet: Diet::Fruit,
        lands: JUNGLE,
        rarity: Rarity::Rare,
        drops: &[(FUR, 0, 2)],
        gifts: &[("minecraft:bamboo", 2, 5), ("minecraft:melon_slice", 1, 3)],
        coat: Some(FUR),
        sounds: APE,
        call: ("minecraft:entity.hoglin.angry", 0.7),
        trick: "drum",
        about: "Drums on its chest. Look at the ground, step back, and you will get along.",
        ..S
    },
    Species {
        id: "monkey",
        name: "Monkey",
        like: PIG,
        health: 10.0,
        speed: 0.31,
        diet: Diet::Fruit,
        lands: JUNGLE,
        when: When::Day,
        group: (2, 5),
        traits: SMALL | THIEF,
        gifts: &[("minecraft:melon_slice", 1, 2), ("minecraft:cocoa_beans", 1, 3), ("minecraft:gold_nugget", 1, 3)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.parrot.imitate.witch", 1.6),
        trick: "stand",
        about: "Will take the bread out of your hand, and sit just out of reach to eat it.",
        ..S
    },
    Species {
        id: "crocodile",
        name: "Crocodile",
        like: BEAR,
        health: 32.0,
        speed: 0.2,
        damage: 8.0,
        nature: Nature::Hunter(7.0, When::Always),
        diet: Diet::Meat,
        lands: SWAMP_HOT | RIVER_HOT | JUNGLE,
        rarity: Rarity::Uncommon,
        traits: BANK,
        drops: &[(LEATHER, 1, 3)],
        gifts: &[("minecraft:cod", 1, 3), ("minecraft:bone", 1, 2)],
        sounds: SNOUT,
        call: ("minecraft:entity.hoglin.ambient", 0.4),
        trick: "bask",
        about: "Looks like a log with its mouth open. Keep eight steps from the water's edge.",
        ..S
    },
    Species {
        id: "iguana",
        name: "Iguana",
        like: PIG,
        health: 8.0,
        speed: 0.24,
        diet: Diet::Fruit,
        lands: JUNGLE | SHORE_HOT,
        when: When::Day,
        traits: SMALL,
        gifts: &[("minecraft:lime_dye", 1, 2), ("minecraft:vine", 1, 2)],
        sounds: SCALES,
        call: ("minecraft:entity.frog.ambient", 0.7),
        about: "Lies in the sun until something better comes along. Nothing better has.",
        ..S
    },
    // ---- dry land
    Species {
        id: "coyote",
        name: "Coyote",
        like: WOLF,
        health: 14.0,
        speed: 0.31,
        damage: 3.0,
        nature: Nature::Shy(8.0),
        diet: Diet::Meat,
        lands: DESERT | BADLAND | PLAIN,
        when: When::Night,
        drops: &[(FUR, 0, 1)],
        gifts: &[("minecraft:rabbit_hide", 1, 2), ("minecraft:bone", 1, 2)],
        coat: Some(FUR),
        call: ("minecraft:entity.wolf.ambient", 0.7),
        about: "Follows you at a distance to see what you drop. Fights for you once you have dropped enough.",
        ..S
    },
    Species {
        id: "fennec",
        name: "Fennec Fox",
        like: WOLF,
        health: 8.0,
        speed: 0.32,
        nature: Nature::Shy(6.0),
        diet: Diet::Anything,
        lands: DESERT,
        when: When::Night,
        traits: SMALL,
        gifts: &[("minecraft:rabbit_foot", 1, 1), ("minecraft:gold_nugget", 1, 2), ("minecraft:cactus", 1, 2)],
        coat: Some(FUR),
        call: ("minecraft:entity.fox.ambient", 1.7),
        trick: "dig",
        about: "Mostly ears. Hears a beetle walk under the sand.",
        ..S
    },
    Species {
        id: "tortoise",
        name: "Tortoise",
        like: PIG,
        health: 30.0,
        speed: 0.09,
        lands: DESERT | SAVANNA | BADLAND,
        group: (1, 1),
        traits: SMALL | NO_WINTER,
        drops: &[("minecraft:turtle_scute", 0, 1)],
        gifts: &[("minecraft:turtle_scute", 1, 1), ("minecraft:dead_bush", 1, 1)],
        sounds: SHELL,
        call: ("minecraft:entity.turtle.ambient_land", 0.7),
        trick: "hide",
        about: "Goes into its shell when it is hurt, and nothing gets in after it.",
        ..S
    },
    Species {
        id: "monitor",
        name: "Komodo Dragon",
        like: BEAR,
        health: 24.0,
        speed: 0.23,
        damage: 4.0,
        nature: Nature::Proud(4.0),
        diet: Diet::Meat,
        lands: DESERT | SHORE_HOT | VOLCANO,
        rarity: Rarity::Rare,
        group: (1, 1),
        drops: &[(LEATHER, 0, 2)],
        gifts: &[("minecraft:bone", 1, 3), ("minecraft:egg", 1, 2)],
        sounds: SCALES,
        call: ("minecraft:entity.cat.hiss", 0.6),
        about: "Bites once and then walks behind you, waiting. Carry an antidote.",
        ..S
    },
    Species {
        id: "jerboa",
        name: "Jerboa",
        like: "minecraft:rabbit",
        health: 4.0,
        speed: 0.35,
        nature: Nature::Shy(5.0),
        diet: Diet::Seeds,
        lands: DESERT,
        when: When::Night,
        group: (1, 3),
        traits: SMALL,
        gifts: &[("minecraft:beetroot_seeds", 1, 2), ("minecraft:gold_nugget", 1, 1)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.bat.ambient", 1.0),
        about: "Half mouse, half kangaroo, and all of it fits in a boot. Look before you put yours on.",
        ..S
    },
    Species {
        id: "rattlesnk",
        name: "Rattlesnake",
        like: PIG,
        health: 8.0,
        speed: 0.22,
        damage: 3.0,
        nature: Nature::Proud(3.5),
        diet: Diet::Meat,
        lands: DESERT | BADLAND,
        group: (1, 1),
        traits: SMALL | NO_WINTER,
        drops: &[("wilderkin:venom", 0, 1)],
        gifts: &[("minecraft:rabbit_hide", 1, 1), ("minecraft:spider_eye", 1, 1)],
        sounds: ["", "minecraft:entity.cat.hiss", "minecraft:entity.silverfish.death"],
        call: ("minecraft:entity.skeleton.ambient", 2.0),
        trick: "coil",
        about: "Tells you exactly where not to step. Hold a glass bottle out to a friendly one for its venom.",
        ..S
    },
    Species {
        id: "kangaroo",
        name: "Kangaroo",
        like: COW,
        health: 18.0,
        speed: 0.3,
        damage: 4.0,
        nature: Nature::Bold,
        lands: BADLAND | SAVANNA,
        group: (2, 4),
        drops: &[(LEATHER, 0, 2)],
        gifts: &[("minecraft:rabbit_foot", 1, 1), ("minecraft:short_grass", 1, 3)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.goat.ambient", 0.8),
        trick: "box",
        about: "Boxes. Do not start it if you cannot finish it.",
        ..S
    },
    Species {
        id: "bighorn",
        name: "Bighorn Sheep",
        like: COW,
        health: 18.0,
        speed: 0.26,
        damage: 5.0,
        nature: Nature::Bold,
        lands: BADLAND | PEAK,
        group: (2, 4),
        drops: &[("minecraft:mutton", 1, 2), (LEATHER, 0, 1)],
        gifts: &[("minecraft:brown_wool", 1, 1)],
        coat: Some("minecraft:brown_wool"),
        sounds: ["minecraft:entity.sheep.ambient", "minecraft:entity.goat.hurt", "minecraft:entity.goat.death"],
        call: ("minecraft:entity.sheep.ambient", 0.7),
        trick: "paw",
        about: "Two of them run at each other, and you hear it in the next valley.",
        ..S
    },
    // ---- cold land and mountains
    Species {
        id: "reindeer",
        name: "Reindeer",
        like: HORSE,
        health: 22.0,
        speed: 0.25,
        nature: Nature::Shy(5.0),
        lands: SNOW | TAIGA_SNOW,
        group: (3, 6),
        traits: RIDES | MILK,
        drops: &[(VENISON, 1, 3), (LEATHER, 0, 2), ("wilderkin:antler", 0, 1)],
        gifts: &[("wilderkin:antler", 1, 1), ("minecraft:snowball", 2, 5)],
        coat: Some(FUR),
        sounds: DEER,
        call: ("minecraft:entity.goat.ambient", 0.9),
        about: "Runs over deep snow as if it were a road, with or without you on its back. Does not fly. Probably.",
        ..S
    },
    Species {
        id: "yak",
        name: "Yak",
        like: HORSE,
        health: 34.0,
        speed: 0.18,
        damage: 5.0,
        nature: Nature::Bold,
        lands: PEAK | SNOW,
        group: (2, 4),
        traits: RIDES | MILK,
        drops: &[("minecraft:beef", 1, 3), (LEATHER, 1, 2), (FUR, 1, 2)],
        gifts: &[(FUR, 2, 4)],
        coat: Some(FUR),
        sounds: OX,
        call: ("minecraft:entity.cow.ambient", 0.7),
        about: "A warm hill of hair. Gives milk, fur, and a slow ride over any pass.",
        ..S
    },
    Species {
        id: "ibex",
        name: "Ibex",
        like: "minecraft:goat",
        health: 16.0,
        speed: 0.26,
        damage: 4.0,
        nature: Nature::Shy(6.0),
        lands: PEAK,
        group: (2, 4),
        drops: &[(VENISON, 1, 2), (LEATHER, 0, 1)],
        gifts: &[("minecraft:goat_horn", 1, 1), ("minecraft:short_grass", 1, 3)],
        coat: Some(FUR),
        sounds: DEER,
        call: ("minecraft:entity.goat.ambient", 0.8),
        trick: "paw",
        about: "Stands on ledges that are not there.",
        ..S
    },
    Species {
        id: "snowlep",
        name: "Snow Leopard",
        like: WOLF,
        health: 24.0,
        speed: 0.33,
        damage: 6.0,
        nature: Nature::Shy(14.0),
        diet: Diet::Meat,
        lands: PEAK | SNOW,
        rarity: Rarity::Rare,
        group: (1, 1),
        drops: &[(FUR, 1, 2)],
        gifts: &[("minecraft:mutton", 1, 2), (FUR, 1, 2)],
        coat: Some(FUR),
        sounds: CAT,
        call: ("minecraft:entity.cat.purreow", 0.6),
        about: "Shyer than anything else up here. Whoever comes back with a photograph is believed.",
        ..S
    },
    Species {
        id: "redpanda",
        name: "Red Panda",
        like: PIG,
        health: 10.0,
        speed: 0.24,
        nature: Nature::Shy(4.0),
        diet: Diet::Fruit,
        lands: BLOSSOM | PEAK_WOOD,
        rarity: Rarity::Uncommon,
        traits: SMALL,
        drops: &[(FUR, 0, 1)],
        gifts: &[("minecraft:bamboo", 1, 4), ("minecraft:cherry_sapling", 1, 1)],
        coat: Some(FUR),
        call: ("minecraft:entity.panda.ambient", 1.6),
        trick: "stand",
        about: "Puts its arms up to look large. It does not work, but nobody tells it.",
        ..S
    },
    Species {
        id: "marmot",
        name: "Marmot",
        like: PIG,
        health: 8.0,
        speed: 0.25,
        nature: Nature::Shy(6.0),
        lands: PEAK | MEADOW,
        when: When::Day,
        group: (2, 5),
        traits: SMALL | NO_WINTER,
        drops: &[(FUR, 0, 1)],
        gifts: &[("minecraft:dandelion", 1, 2), ("minecraft:cornflower", 1, 2), ("minecraft:flint", 1, 1)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.bat.ambient", 0.6),
        trick: "stand",
        about: "Whistles once, and the whole slope is empty. Asleep from the first snow to the last.",
        ..S
    },
    Species {
        id: "seal",
        name: "Seal",
        like: PIG,
        health: 14.0,
        speed: 0.16,
        diet: Diet::Fish,
        lands: SHORE_COLD | SEA_ICE,
        group: (2, 5),
        traits: BANK,
        drops: &[(LEATHER, 0, 1)],
        gifts: &[("minecraft:cod", 1, 3), ("minecraft:salmon", 1, 2), ("minecraft:prismarine_shard", 1, 1)],
        call: ("minecraft:entity.dolphin.ambient", 0.6),
        trick: "clap",
        about: "Claps for fish. Claps for you too, if you have fish.",
        ..S
    },
    Species {
        id: "walrus",
        name: "Walrus",
        like: BEAR,
        health: 44.0,
        speed: 0.14,
        damage: 6.0,
        nature: Nature::Proud(3.0),
        diet: Diet::Fish,
        lands: SHORE_COLD | SEA_ICE,
        rarity: Rarity::Uncommon,
        group: (1, 3),
        traits: BANK,
        drops: &[(LEATHER, 1, 3)],
        gifts: &[("minecraft:nautilus_shell", 1, 1), ("minecraft:cod", 1, 3)],
        sounds: SNOUT,
        call: ("minecraft:entity.hoglin.ambient", 0.6),
        trick: "clap",
        about: "A ton of opinion with a moustache.",
        ..S
    },
    // ---- birds
    Species {
        id: "robin",
        name: "Robin",
        lands: WOOD | FLOWER | TAIGA | MEADOW,
        when: When::Day,
        call: ("minecraft:entity.parrot.ambient", 1.9),
        about: "Small, round, and it owns this garden.",
        ..B
    },
    Species {
        id: "bluejay",
        name: "Blue Jay",
        lands: WOOD | FLOWER | PLAIN,
        when: When::Day,
        gifts: &[("minecraft:blue_dye", 1, 2), ("minecraft:wheat_seeds", 1, 3), ("minecraft:oak_sapling", 1, 1)],
        call: ("minecraft:entity.parrot.ambient", 1.5),
        about: "Tells the whole wood that you are here.",
        ..B
    },
    Species {
        id: "crow",
        name: "Crow",
        diet: Diet::Anything,
        lands: PLAIN | WOOD | DARK | SWAMP,
        group: (2, 5),
        traits: FLIES | SMALL | THIEF,
        gifts: &[("minecraft:gold_nugget", 1, 5), ("minecraft:iron_nugget", 1, 5), ("minecraft:amethyst_shard", 1, 2), ("minecraft:emerald", 1, 1), ("minecraft:glass_bottle", 1, 1)],
        call: ("minecraft:entity.parrot.imitate.ravager", 1.5),
        about: "Never forgets a face. Feed one, and shiny things turn up on your doorstep.",
        ..B
    },
    Species {
        id: "owl",
        name: "Owl",
        health: 8.0,
        nature: Nature::Shy(4.0),
        diet: Diet::Meat,
        lands: WOOD | DARK | TAIGA | SNOW,
        when: When::Night,
        rarity: Rarity::Uncommon,
        group: (1, 1),
        gifts: &[("minecraft:rabbit_foot", 1, 1), ("minecraft:string", 1, 2), (PLUME, 1, 1)],
        call: ("minecraft:entity.parrot.imitate.ghast", 0.6),
        about: "Turns its head all the way round to go on looking at you. With one at your side, nights are less dark.",
        ..B
    },
    Species {
        id: "eagle",
        name: "Eagle",
        health: 12.0,
        damage: 4.0,
        nature: Nature::Shy(9.0),
        diet: Diet::Meat,
        lands: PEAK | BADLAND | TAIGA,
        when: When::Day,
        rarity: Rarity::Uncommon,
        group: (1, 2),
        traits: FLIES,
        gifts: &[("minecraft:rabbit", 1, 1), ("minecraft:salmon", 1, 1), (PLUME, 1, 2)],
        call: ("minecraft:entity.parrot.imitate.phantom", 1.3),
        about: "Goes after what goes after you, from above.",
        ..B
    },
    Species {
        id: "vulture",
        name: "Vulture",
        health: 10.0,
        diet: Diet::Meat,
        lands: DESERT | BADLAND | SAVANNA,
        when: When::Day,
        group: (2, 3),
        traits: FLIES,
        gifts: &[("minecraft:bone", 1, 3), ("minecraft:leather", 1, 1)],
        call: ("minecraft:entity.parrot.imitate.vindicator", 0.7),
        about: "Nothing personal. It just happens to be going the same way as you, slowly, in circles.",
        ..B
    },
    Species {
        id: "toucan",
        name: "Toucan",
        diet: Diet::Fruit,
        lands: JUNGLE,
        when: When::Day,
        gifts: &[("minecraft:cocoa_beans", 1, 3), ("minecraft:melon_seeds", 1, 2), (PLUME, 1, 1)],
        call: ("minecraft:entity.frog.ambient", 1.5),
        about: "The beak is half of it, and most of the conversation.",
        ..B
    },
    Species {
        id: "seagull",
        name: "Seagull",
        nature: Nature::Calm,
        diet: Diet::Anything,
        lands: SHORE | SHORE_HOT | SHORE_COLD,
        group: (2, 5),
        traits: FLIES | SMALL | THIEF,
        gifts: &[("minecraft:cod", 1, 1), ("minecraft:bread", 1, 1)],
        call: ("minecraft:entity.parrot.imitate.piglin", 1.7),
        about: "Do not eat outdoors.",
        ..B
    },
    Species {
        id: "duck",
        name: "Duck",
        like: HEN,
        nature: Nature::Calm,
        lands: RIVER | SWAMP | PLAIN | WOOD,
        group: (2, 5),
        traits: SMALL | BANK | SWIMS | NO_WINTER,
        drops: &[("minecraft:chicken", 0, 1), (FEATHER, 0, 2)],
        gifts: &[("minecraft:egg", 1, 1), (FEATHER, 1, 2)],
        call: ("minecraft:entity.chicken.ambient", 0.7),
        about: "Has a row of small ones behind it in spring. Bread is fine here.",
        ..B
    },
    Species {
        id: "goose",
        name: "Goose",
        like: HEN,
        health: 10.0,
        damage: 1.0,
        nature: Nature::Proud(3.5),
        lands: RIVER | PLAIN | SHORE,
        group: (2, 4),
        traits: SMALL | BANK | SWIMS | NO_WINTER,
        drops: &[("minecraft:chicken", 1, 2), (FEATHER, 1, 3)],
        gifts: &[("minecraft:egg", 1, 2), (FEATHER, 1, 3)],
        call: ("minecraft:entity.goat.screaming.ambient", 1.8),
        about: "Afraid of nothing you have. Guards a yard better than any dog.",
        ..B
    },
    Species {
        id: "swan",
        name: "Swan",
        like: HEN,
        health: 12.0,
        damage: 2.0,
        nature: Nature::Bold,
        lands: RIVER | BLOSSOM | FLOWER,
        rarity: Rarity::Uncommon,
        group: (2, 2),
        traits: BANK | SWIMS | NO_WINTER,
        gifts: &[(PLUME, 1, 2), (FEATHER, 1, 3)],
        call: ("minecraft:entity.goat.screaming.ambient", 1.1),
        about: "Always two of them. Beautiful as long as you keep to your side of the lake.",
        ..B
    },
    Species {
        id: "heron",
        name: "Heron",
        like: HEN,
        health: 10.0,
        nature: Nature::Shy(9.0),
        diet: Diet::Fish,
        lands: RIVER | SWAMP | SHORE | RIVER_HOT,
        rarity: Rarity::Uncommon,
        group: (1, 1),
        traits: BANK | NO_WINTER,
        gifts: &[("minecraft:cod", 1, 1), ("minecraft:tropical_fish", 1, 1), (PLUME, 1, 1)],
        call: ("minecraft:entity.parrot.imitate.vindicator", 0.5),
        about: "Has been standing there since the lake was made.",
        ..B
    },
    Species {
        id: "flamingo",
        name: "Flamingo",
        like: HEN,
        health: 10.0,
        nature: Nature::Shy(4.0),
        diet: Diet::Fish,
        lands: RIVER_HOT | SHORE_HOT | SWAMP_HOT | OASIS,
        group: (3, 7),
        traits: BANK,
        gifts: &[("minecraft:pink_dye", 1, 2), (PLUME, 1, 1)],
        call: ("minecraft:entity.goat.screaming.ambient", 1.5),
        trick: "one_leg",
        about: "Stands on one leg. Two would be showing off.",
        ..B
    },
    Species {
        id: "penguin",
        name: "Penguin",
        like: HEN,
        health: 10.0,
        speed: 0.18,
        nature: Nature::Calm,
        diet: Diet::Fish,
        lands: SHORE_COLD | SEA_ICE,
        group: (3, 7),
        traits: SMALL,
        gifts: &[("minecraft:cod", 1, 1), ("minecraft:snowball", 1, 4)],
        call: ("minecraft:entity.goat.screaming.ambient", 1.6),
        trick: "slide",
        about: "Comes over to see what you are. You are a tall penguin, it decides.",
        ..B
    },
    Species {
        id: "peacock",
        name: "Peacock",
        like: HEN,
        health: 10.0,
        nature: Nature::Calm,
        lands: BLOSSOM | JUNGLE | FLOWER,
        rarity: Rarity::Rare,
        group: (1, 1),
        traits: 0,
        gifts: &[("wilderkin:peacock_plume", 1, 1)],
        coat: Some("wilderkin:peacock_plume"),
        call: ("minecraft:entity.cat.stray_ambient", 1.6),
        trick: "show",
        about: "Give it a moment. It knows you are watching.",
        ..B
    },
    Species {
        id: "ostrich",
        name: "Ostrich",
        like: HORSE,
        health: 22.0,
        speed: 0.32,
        damage: 5.0,
        nature: Nature::Bold,
        lands: SAVANNA | DESERT,
        rarity: Rarity::Uncommon,
        group: (2, 4),
        traits: RIDES,
        drops: &[("minecraft:chicken", 1, 3), (FEATHER, 1, 4)],
        gifts: &[("wilderkin:ostrich_egg", 1, 1), (PLUME, 1, 2)],
        call: ("minecraft:entity.parrot.imitate.zoglin", 0.7),
        about: "The fastest ride in the savanna, and it lays breakfast for four.",
        ..B
    },
    Species {
        id: "turkey",
        name: "Turkey",
        like: HEN,
        nature: Nature::Calm,
        lands: WOOD | PLAIN | FLOWER,
        group: (2, 5),
        traits: SMALL,
        drops: &[("minecraft:chicken", 1, 3), (FEATHER, 1, 3)],
        gifts: &[("minecraft:egg", 1, 1), (FEATHER, 1, 3)],
        call: ("minecraft:entity.parrot.imitate.creeper", 1.5),
        about: "Answers every loud noise, thunder included.",
        ..B
    },
    Species {
        id: "pheasant",
        name: "Pheasant",
        like: HEN,
        nature: Nature::Shy(4.0),
        lands: PLAIN | WOOD | MEADOW | BLOSSOM,
        group: (1, 3),
        traits: SMALL,
        drops: &[("minecraft:chicken", 0, 1), (FEATHER, 0, 2)],
        gifts: &[("minecraft:egg", 1, 1), (PLUME, 1, 1)],
        call: ("minecraft:entity.chicken.ambient", 1.4),
        about: "Waits until you are almost standing on it, and then explodes out of the grass.",
        ..B
    },
    Species {
        id: "roadrun",
        name: "Roadrunner",
        like: HEN,
        speed: 0.42,
        nature: Nature::Shy(7.0),
        diet: Diet::Anything,
        lands: DESERT | BADLAND,
        when: When::Day,
        group: (1, 1),
        traits: SMALL,
        gifts: &[("minecraft:spider_eye", 1, 1), (PLUME, 1, 1)],
        call: ("minecraft:entity.chicken.ambient", 1.9),
        about: "Eats rattlesnakes. Is never caught by coyotes.",
        ..B
    },
    // ---- those that nobody believes in
    Species {
        id: "unicorn",
        name: "Unicorn",
        like: HORSE,
        health: 40.0,
        speed: 0.31,
        damage: 8.0,
        nature: Nature::Shy(12.0),
        diet: Diet::Gold,
        lands: FLOWER | BLOSSOM | MEADOW,
        rarity: Rarity::Myth,
        group: (1, 1),
        traits: RIDES,
        drops: &[("wilderkin:unicorn_hair", 1, 1)],
        gifts: &[("wilderkin:unicorn_hair", 1, 1), ("minecraft:pink_petals", 2, 5)],
        coat: Some("wilderkin:unicorn_hair"),
        sounds: ["", "minecraft:entity.horse.hurt", "minecraft:entity.horse.death"],
        call: ("minecraft:block.amethyst_block.chime", 1.0),
        about: "Poison and curses end where it walks. It lets nobody near who hurries.",
        ..S
    },
    Species {
        id: "moonstag",
        name: "Moonlit Stag",
        like: HORSE,
        health: 44.0,
        speed: 0.3,
        damage: 8.0,
        nature: Nature::Shy(14.0),
        diet: Diet::Stars,
        lands: WOOD | DARK | TAIGA | BLOSSOM,
        rarity: Rarity::Myth,
        group: (1, 1),
        when: When::Night,
        traits: RIDES,
        drops: &[("minecraft:glowstone_dust", 2, 4)],
        gifts: &[("minecraft:glow_berries", 2, 4), ("minecraft:glowstone_dust", 1, 3), ("wilderkin:antler", 1, 1)],
        coat: Some("minecraft:glowstone_dust"),
        sounds: DEER,
        call: ("minecraft:block.amethyst_block.resonate", 0.7),
        about: "Comes out when the moon is up, and flowers open where it stood.",
        ..S
    },
    Species {
        id: "jackalope",
        name: "Jackalope",
        like: PIG,
        speed: 0.42,
        health: 8.0,
        nature: Nature::Shy(8.0),
        lands: PLAIN | DESERT | BADLAND,
        rarity: Rarity::Myth,
        group: (1, 1),
        traits: SMALL,
        drops: &[("minecraft:rabbit_foot", 1, 1)],
        gifts: &[("minecraft:rabbit_foot", 1, 1), ("minecraft:emerald", 1, 1)],
        coat: Some(FUR),
        sounds: SQUEAK,
        call: ("minecraft:entity.rabbit.ambient", 0.8),
        about: "A hare with antlers. People laugh, until it runs past. Good luck comes with it.",
        ..S
    },
    Species {
        id: "kitsune",
        name: "Kitsune",
        like: WOLF,
        health: 30.0,
        speed: 0.33,
        damage: 6.0,
        nature: Nature::Shy(7.0),
        diet: Diet::Stars,
        lands: BLOSSOM | TAIGA,
        rarity: Rarity::Myth,
        group: (1, 1),
        when: When::Night,
        gifts: &[("minecraft:ender_pearl", 1, 1), ("minecraft:lapis_lazuli", 1, 4), ("minecraft:experience_bottle", 1, 1)],
        coat: Some(FUR),
        call: ("minecraft:entity.fox.screech", 0.8),
        about: "One fox, many tails, and it is never where you hit. It keeps its promises.",
        ..S
    },
    Species {
        id: "griffin",
        name: "Griffin",
        like: HORSE,
        health: 60.0,
        speed: 0.27,
        damage: 10.0,
        nature: Nature::Proud(8.0),
        diet: Diet::Gold,
        lands: PEAK,
        rarity: Rarity::Myth,
        group: (1, 1),
        traits: RIDES | SOARS,
        drops: &[("wilderkin:griffin_plume", 1, 2)],
        gifts: &[("wilderkin:griffin_plume", 1, 1), ("minecraft:gold_nugget", 3, 9)],
        coat: Some("wilderkin:griffin_plume"),
        sounds: GROWL,
        call: ("minecraft:entity.parrot.imitate.phantom", 0.7),
        about: "Half eagle, half lion, all pride. With a saddle and its trust, hold jump and the mountain falls away below you.",
        ..S
    },
    Species {
        id: "phoenix",
        name: "Phoenix",
        health: 40.0,
        damage: 6.0,
        nature: Nature::Bold,
        diet: Diet::Embers,
        lands: DESERT | BADLAND | VOLCANO,
        rarity: Rarity::Myth,
        group: (1, 1),
        traits: FLIES | FIREPROOF,
        drops: &[],
        gifts: &[("wilderkin:phoenix_plume", 1, 1), ("minecraft:blaze_powder", 1, 3)],
        coat: Some("minecraft:blaze_powder"),
        call: ("minecraft:entity.blaze.ambient", 1.6),
        about: "When it falls, look at the ashes for a moment before you go.",
        ..B
    },
    Species {
        id: "thunderb",
        name: "Thunderbird",
        health: 60.0,
        damage: 9.0,
        nature: Nature::Bold,
        diet: Diet::Meat,
        lands: PLAIN | PEAK | BADLAND | SAVANNA | SHORE | WOOD,
        rarity: Rarity::Myth,
        group: (1, 1),
        traits: FLIES,
        drops: &[(PLUME, 2, 5)],
        gifts: &[("minecraft:lightning_rod", 1, 1), (PLUME, 1, 3), ("minecraft:copper_ingot", 2, 5)],
        call: ("minecraft:entity.lightning_bolt.thunder", 1.6),
        about: "Comes with thunderstorms and goes with them. Lightning finds whoever strikes it.",
        ..B
    },
    Species {
        id: "mossback",
        name: "Mossback",
        like: HORSE,
        health: 120.0,
        speed: 0.09,
        damage: 10.0,
        nature: Nature::Bold,
        lands: SWAMP | JUNGLE | SWAMP_HOT,
        rarity: Rarity::Myth,
        group: (1, 1),
        traits: RIDES,
        drops: &[("minecraft:moss_block", 2, 6), ("minecraft:turtle_scute", 1, 3)],
        gifts: &[("minecraft:moss_block", 1, 3), ("minecraft:azalea", 1, 1), ("minecraft:big_dripleaf", 1, 1), ("minecraft:honeycomb", 1, 2)],
        sounds: ["", "minecraft:entity.turtle.hurt", "minecraft:entity.turtle.death"],
        call: ("minecraft:entity.sniffer.idle", 0.5),
        about: "An old hill that walks. There is a tree on its back, and crops grow in its shade.",
        ..S
    },
    Species {
        id: "yeti",
        name: "Yeti",
        like: BEAR,
        health: 60.0,
        speed: 0.27,
        damage: 9.0,
        nature: Nature::Hunter(15.0, When::Always),
        diet: Diet::Gold,
        lands: SNOW | PEAK_SNOW,
        rarity: Rarity::Myth,
        group: (1, 1),
        when: When::Night,
        drops: &[(FUR, 2, 5), ("minecraft:packed_ice", 1, 4), ("minecraft:diamond", 0, 1)],
        gifts: &[("minecraft:blue_ice", 1, 2), (FUR, 2, 4), ("minecraft:diamond", 1, 1)],
        coat: Some(FUR),
        sounds: ["", "minecraft:entity.ravager.hurt", "minecraft:entity.ravager.death"],
        call: ("minecraft:entity.ravager.roar", 0.6),
        about: "Large footprints, one after the other, towards you. It hates fire. It has a weakness for golden apples.",
        ..S
    },
    Species {
        id: "cindertort",
        name: "Cinder Tortoise",
        like: PIG,
        health: 40.0,
        speed: 0.1,
        diet: Diet::Embers,
        lands: NETHER,
        rarity: Rarity::Uncommon,
        group: (1, 2),
        traits: FIREPROOF,
        drops: &[("minecraft:magma_cream", 0, 2)],
        gifts: &[("minecraft:magma_cream", 1, 1), ("minecraft:quartz", 1, 4), ("minecraft:gold_nugget", 1, 6)],
        sounds: SHELL,
        call: ("minecraft:block.lava.pop", 0.6),
        trick: "hide",
        about: "The one peaceful thing in the Nether. Its shell never quite goes out.",
        ..S
    },
    Species {
        id: "voidmoth",
        name: "Void Moth",
        health: 12.0,
        nature: Nature::Calm,
        diet: Diet::Stars,
        lands: END,
        rarity: Rarity::Common,
        group: (1, 3),
        traits: FLIES | SMALL,
        drops: &[("minecraft:chorus_fruit", 0, 1)],
        gifts: &[("minecraft:popped_chorus_fruit", 1, 2), ("minecraft:ender_pearl", 1, 1)],
        coat: Some("minecraft:string"),
        sounds: ["", "minecraft:entity.bat.hurt", "minecraft:entity.bat.death"],
        call: ("minecraft:entity.allay.ambient_without_item", 0.7),
        about: "Drinks starlight. Whoever falls with one at their side falls slowly.",
        ..B
    },
];

/// Pairs that have young ones together: who comes with whom.
const FAMILIES: &[(&str, &str)] = &[("stag", "doe"), ("lion", "lioness")];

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
    "doe", "stag", "moose", "boar", "bison", "bear", "blackbear", "raccoon", "badger", "skunk", "hedgehog", "porcupine", "squirrel", "beaver", "otter", "lynx", "zebra", "gazelle", "giraffe", "elephant", "rhino", "hippo", "lion", "lioness", "hyena",
    "cheetah", "warthog", "meerkat", "tiger", "tapir", "capybara", "sloth", "gorilla", "monkey", "crocodile", "iguana", "coyote", "fennec", "tortoise", "monitor", "jerboa", "rattlesnk", "kangaroo", "bighorn", "reindeer", "yak", "ibex", "snowlep",
    "redpanda", "marmot", "seal", "walrus", "robin", "bluejay", "crow", "owl", "eagle", "vulture", "toucan", "seagull", "duck", "goose", "swan", "heron", "flamingo", "penguin", "peacock", "ostrich", "turkey", "pheasant", "roadrun", "unicorn",
    "moonstag", "jackalope", "kitsune", "griffin", "phoenix", "thunderb", "mossback", "yeti", "cindertort", "voidmoth"
);

/// A line for each shape: its name, how large it is made, how wide and high it is before that (in
/// blocks), and its movements. tools/wilderkin/animals.py writes it.
const SHAPES: &str = include_str!("../assets/mobs/list.txt");

impl Species {
    pub fn is(&self, what: u32) -> bool {
        self.traits & what != 0
    }
    pub fn kind(&self) -> String {
        format!("{}:{}", crate::ID, self.id)
    }
    /// Its place in the list.
    pub fn number(&self) -> usize {
        SPECIES.iter().position(|s| s.id == self.id).unwrap_or(0)
    }
    fn shape(&self) -> Option<&'static Shape> {
        KNOWN.get(self.id).map(|k| &k.1)
    }
    pub fn size(&self) -> f64 {
        self.shape().map_or(1.0, |s| s.size)
    }
    /// How wide it is, in blocks.
    pub fn width(&self) -> f64 {
        self.shape().map_or(1.0, |s| s.width)
    }
    /// Whether it has a movement of that name.
    pub fn can(&self, movement: &str) -> bool {
        self.shape().is_some_and(|s| s.moves.contains(&movement))
    }
    pub fn is_myth(&self) -> bool {
        self.rarity == Rarity::Myth || self.is(FIREPROOF) || self.lands == END
    }
    /// How many meals it takes until it trusts somebody.
    pub fn meals(&self) -> u32 {
        match self.rarity {
            _ if self.id == "tiger" => 6,
            Rarity::Myth => 5,
            _ if self.health > 30.0 => 4,
            _ if self.health > 12.0 => 3,
            _ => 2,
        }
    }
    /// Whether the two can have young ones.
    pub fn pairs(&self, other: &Species) -> bool {
        self.id == other.id || FAMILIES.iter().any(|f| *f == (self.id, other.id) || *f == (other.id, self.id))
    }
    /// Whether it helps a friend who is attacked.
    pub fn guards(&self) -> bool {
        self.damage >= 3.0
    }

    pub fn mob(&self) -> CustomMob {
        let (shape, egg) = files(self.id);
        // (A parrot walks at 0.2 and flies at 0.4, whatever the first says.)
        let mut m = CustomMob::new(self.id, self.name, self.like).shape(shape.head("head")).health(self.health).size(self.size()).sounds(self.sounds[0], self.sounds[1], self.sounds[2]).egg(egg).experience(1 + (self.health / 12.0) as u32);
        if self.like != PARROT {
            m = m.speed(self.speed);
        }
        if self.like == HEN {
            // It lays when it likes somebody, not all over the place.
            m = m.data("{EggLayTime:2000000000}");
        }
        if self.is(FIREPROOF) {
            m = m.fireproof();
        }
        m = m.drops_nothing();
        for (item, min, max) in self.drops {
            m = m.drops(item, *min, *max);
        }
        m
    }
}

/// What the list of shapes says of one.
struct Shape {
    size: f64,
    /// In blocks, at its size.
    width: f64,
    moves: Vec<&'static str>,
}

impl Shape {
    fn read(line: &'static str) -> Shape {
        let mut words = line.split(' ').skip(1);
        let mut number = || words.next().and_then(|w| w.parse().ok()).unwrap_or(1.0);
        let (size, wide, _high): (f64, f64, f64) = (number(), number(), number());
        Shape { size, width: wide * size, moves: words.collect() }
    }
}

/// All of them by their names, each with its shape: it is asked for every animal near players, all the time.
static KNOWN: LazyLock<HashMap<&'static str, (&'static Species, Shape)>> = LazyLock::new(|| {
    let shape = |s: &Species| Shape::read(SHAPES.lines().find(|l| l.split(' ').next() == Some(s.id)).unwrap_or_default());
    SPECIES.iter().map(|s| (s.id, (s, shape(s)))).collect()
});

/// The animal of a kind, if it is one of ours: `wilderkin:boar`.
pub fn of(kind: &str) -> Option<&'static Species> {
    KNOWN.get(kind.strip_prefix("wilderkin:")?).map(|k| k.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_that_go_at_players_mind_how_calm_it_is_to_be() {
        assert_eq!([0.25, 1.0, 2.0].map(|p| Nature::Hunter(9.0, When::Always).share(p)), [0.25, 1.0, 2.0]);
        assert_eq!([0.25, 1.0, 2.0].map(|p| Nature::Proud(9.0).share(p)), [0.25, 1.0, 1.0]);
        assert_eq!([0.25, 1.0, 2.0].map(|p| Nature::Calm.share(p)), [1.0; 3]);
    }
    use std::collections::HashSet;

    #[test]
    fn every_animal_has_all_it_needs() {
        let mut names = HashSet::new();
        for s in SPECIES {
            assert!(s.id.len() <= 10 && names.insert(s.id), "{}", s.id);
            let _ = s.mob();
            assert!(s.can(s.trick), "{} can't {}", s.id, s.trick);
            assert!(!s.about.is_empty() && !s.gifts.is_empty() && s.lands != 0, "{}", s.id);
            assert_eq!(matches!(s.nature, Nature::Bold | Nature::Proud(_) | Nature::Hunter(..)) && s.id != "skunk", s.damage > 0.0 && !matches!(s.nature, Nature::Shy(_)) && s.id != "giraffe", "{} fights or does not", s.id);
        }
        assert_eq!(names.len(), SHAPES.lines().count());
        assert_eq!(names.len(), 82);
    }

    #[test]
    fn what_they_eat_is_no_riddle() {
        assert!(of("wilderkin:boar").unwrap().diet.likes("minecraft:brown_mushroom"));
        assert!(!of("wilderkin:tiger").unwrap().diet.likes("minecraft:wheat"));
        assert!(SPECIES.iter().all(|s| s.diet.likes("wilderkin:animal_treat")));
        assert!(of("minecraft:pig").is_none());
    }
}
