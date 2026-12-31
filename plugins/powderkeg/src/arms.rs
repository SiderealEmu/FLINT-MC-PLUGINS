//! What is held: the hand guns, their famous ones, what is thrown and what is loaded.

use crate::art::art;
use crate::{ID, own};
use flint_plugin::prelude::*;

/// What a famous gun does that others do not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Perk {
    None,
    /// Two shots for one loading.
    Twice,
    /// Stronger the farther off its target is.
    Far,
    /// Sets alight whom it hits.
    Fire,
    /// Goes through a whole row.
    Row,
    /// Its grenades burst where they hit.
    Burst,
    /// More barrels.
    Quack,
}

/// A hand gun.
pub struct Gun {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// What is said of a famous one.
    pub said: &'static str,
    /// What one bullet does, in half hearts, and how many leave with one shot.
    pub damage: f32,
    pub bullets: u32,
    /// How many ticks it takes to load.
    pub loads: u32,
    /// How far a bullet may stray, in degrees: after steady aim, and from the hip.
    pub aimed: f64,
    pub hip: f64,
    /// Its barrels point so many degrees apart.
    pub fan: f64,
    /// How far a bullet goes, and from where on it gets weaker.
    pub range: f64,
    pub strong: f64,
    /// How hard it pushes whom it hits, and who fires it.
    pub push: f64,
    pub kick: f64,
    pub takes: &'static str,
    pub uses: u16,
    /// What a blow with it does more than a fist.
    pub blow: f32,
    /// Its sound, and how many lumps of smoke.
    pub sound: &'static str,
    pub smoke: u32,
    pub size: f32,
    pub perk: Perk,
    /// Shot with how many ticks of steady aim it is as good as it gets.
    pub steady: u32,
}

const PISTOL: Gun = Gun {
    id: "pistol",
    name: "Flintlock Pistol",
    about: "Quick to reload, best at close range.",
    said: "",
    damage: 11.0,
    bullets: 1,
    loads: 32,
    aimed: 1.4,
    hip: 4.0,
    fan: 0.0,
    range: 48.0,
    strong: 18.0,
    push: 0.35,
    kick: 0.12,
    takes: "paper_cartridge",
    uses: 260,
    blow: 2.0,
    sound: "pistol",
    smoke: 3,
    size: 0.8,
    perk: Perk::None,
    steady: 8,
};
const DUCKSFOOT: Gun = Gun {
    id: "ducksfoot",
    name: "Duck's Foot Pistol",
    about: "Four splayed barrels that cover a wide spread.",
    damage: 8.0,
    bullets: 4,
    loads: 70,
    aimed: 1.5,
    hip: 3.0,
    fan: 9.0,
    range: 32.0,
    strong: 12.0,
    kick: 0.25,
    takes: "scatter_cartridge",
    smoke: 5,
    size: 0.9,
    ..PISTOL
};
const MUSKET: Gun = Gun {
    id: "musket",
    name: "Musket",
    about: "Heavy shot with solid range.",
    damage: 19.0,
    loads: 60,
    aimed: 0.5,
    hip: 5.0,
    range: 110.0,
    strong: 50.0,
    push: 0.6,
    kick: 0.2,
    uses: 380,
    blow: 3.0,
    sound: "musket",
    smoke: 5,
    size: 1.45,
    steady: 16,
    ..PISTOL
};
const BAYONET: Gun = Gun { id: "bayonet_musket", name: "Musket with Bayonet", about: "Doubles as a melee weapon when empty.", loads: 66, blow: 7.0, ..MUSKET };
const RIFLE: Gun = Gun {
    id: "rifle",
    name: "Long Rifle",
    about: "Slow to reload, pinpoint accuracy at long range.",
    damage: 25.0,
    loads: 96,
    aimed: 0.05,
    hip: 7.0,
    range: 128.0,
    strong: 100.0,
    uses: 300,
    size: 1.6,
    steady: 24,
    ..MUSKET
};
const BLUNDERBUSS: Gun = Gun {
    id: "blunderbuss",
    name: "Blunderbuss",
    about: "Devastating scattershot at point-blank range.",
    damage: 3.2,
    bullets: 10,
    loads: 54,
    aimed: 6.0,
    hip: 9.0,
    range: 26.0,
    strong: 7.0,
    push: 1.1,
    kick: 0.4,
    takes: "scatter_cartridge",
    sound: "blunderbuss",
    smoke: 7,
    size: 1.25,
    steady: 10,
    ..MUSKET
};
const HAND_MORTAR: Gun = Gun {
    id: "hand_mortar",
    name: "Hand Mortar",
    about: "Launches grenades in a high arc over walls.",
    damage: 0.0,
    loads: 60,
    aimed: 0.6,
    hip: 3.0,
    kick: 0.35,
    takes: "grenade",
    sound: "blunderbuss",
    uses: 240,
    smoke: 6,
    size: 1.15,
    steady: 10,
    ..MUSKET
};

pub static GUNS: &[Gun] = &[
    PISTOL,
    DUCKSFOOT,
    MUSKET,
    BAYONET,
    RIFLE,
    BLUNDERBUSS,
    HAND_MORTAR,
    Gun { id: "last_word", name: "Last Word", about: "Double-barreled: fires twice per reload.", said: "The argument was over. Then it was over again.", damage: 13.0, loads: 44, uses: 1400, perk: Perk::Twice, ..PISTOL },
    Gun {
        id: "grand_quack",
        name: "The Grand Quack",
        about: "Seven splayed barrels for clearing a room.",
        said: "Nobody laughs at it for long.",
        bullets: 7,
        fan: 7.5,
        damage: 9.0,
        uses: 1400,
        smoke: 7,
        perk: Perk::Quack,
        ..DUCKSFOOT
    },
    Gun { id: "kings_reply", name: "The King's Reply", about: "Piercing shot passes straight through multiple targets.", said: "The letter was long. The reply was short.", damage: 22.0, loads: 54, uses: 1600, perk: Perk::Row, ..MUSKET },
    Gun { id: "far_thunder", name: "Far Thunder", about: "Deals more damage the farther the target is.", said: "First they fell, and then they heard it.", damage: 22.0, loads: 84, uses: 1600, perk: Perk::Far, ..RIFLE },
    Gun { id: "dragons_breath", name: "Dragon's Breath", about: "Ignites every target in its blast.", said: "Don't look down the barrel. It looks back.", damage: 3.4, uses: 1600, perk: Perk::Fire, ..BLUNDERBUSS },
    Gun { id: "doorknocker", name: "The Doorknocker", about: "Grenades detonate on impact.", said: "It only knocks once.", loads: 48, uses: 1200, perk: Perk::Burst, ..HAND_MORTAR },
];

/// The gun an item is, and whether it is loaded.
pub fn gun(id: &str) -> Option<(&'static Gun, bool)> {
    let name = own(id)?;
    let (name, loaded) = name.strip_suffix("_loaded").map_or((name, false), |n| (n, true));
    Some((GUNS.iter().find(|g| g.id == name)?, loaded))
}

impl Gun {
    pub fn famous(&self) -> bool {
        self.perk != Perk::None
    }

    pub fn item(&self, loaded: bool) -> String {
        format!("{ID}:{}{}", self.id, if loaded { "_loaded" } else { "" })
    }

    /// What share of its damage a bullet still does so far away.
    pub fn left(&self, far: f64) -> f32 {
        let gone = ((far - self.strong) / (self.range - self.strong)).clamp(0.0, 1.0);
        (1.0 - 0.75 * gone) as f32 * if self.perk == Perk::Far { 1.0 + (far / 90.0).min(1.0) as f32 } else { 1.0 }
    }

    /// How far its bullets stray after so many ticks of aim.
    pub fn strays(&self, ticks: u32) -> f64 {
        let t = (ticks as f64 / self.steady as f64).min(1.0);
        self.hip + (self.aimed - self.hip) * t
    }

    fn words(&self) -> String {
        let takes = THINGS.iter().find(|t| t.id == self.takes).map_or("", |t| t.name);
        let mut out = String::new();
        if self.famous() {
            out += &format!("§6{}\n", self.about);
        } else {
            out += &format!("§7{}\n", self.about);
        }
        out += &format!("§8Ammo: {takes}");
        if self.famous() {
            out += &format!("\n§8§o{}", self.said);
        }
        out
    }
}

/// What flies out of a hand or out of a barrel, or is loaded.
pub struct Thing {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// Thrown by hand: after so many ticks it goes off, wherever it is.
    pub thrown: Option<u32>,
}

pub const HAND_FUSE: u32 = 70;

pub static THINGS: &[Thing] = &[
    Thing { id: "paper_cartridge", name: "Paper Cartridge", about: "Ammo for pistols, muskets, and rifles.", thrown: None },
    Thing { id: "scatter_cartridge", name: "Scatter Cartridge", about: "Ammo for blunderbusses, duck's foot pistols, and swivel guns.", thrown: None },
    Thing { id: "grenade", name: "Grenade", about: "Hold to light the fuse, release to throw. Don't hold it too long.", thrown: Some(HAND_FUSE) },
    Thing { id: "smoke_bomb", name: "Smoke Bomb", about: "Creates a thick smoke screen that breaks mob aggro.", thrown: Some(HAND_FUSE) },
    Thing { id: "fire_pot", name: "Fire Pot", about: "Shatters on impact and sets the area on fire.", thrown: Some(HAND_FUSE) },
    Thing { id: "round_shot", name: "Round Shot", about: "Cannon ammo. Smashes through walls and pierces targets in a line.", thrown: None },
    Thing { id: "grape_shot", name: "Grape Shot", about: "Cannon and swivel gun ammo. Shreds targets at close range.", thrown: None },
    Thing { id: "shell", name: "Shell", about: "Cannon and mortar ammo. Explodes on impact.", thrown: None },
    Thing { id: "fire_shot", name: "Fire Shot", about: "Cannon and mortar ammo. Red-hot incendiary shot.", thrown: None },
    Thing { id: "rocket", name: "War Rocket", about: "Rocket Rack ammo (holds up to 9). Flies roughly where aimed.", thrown: None },
    Thing { id: "linstock", name: "Linstock", about: "Slow match on a pole. Ignites cannons, powder kegs, and powder trails.", thrown: None },
];

pub fn thing(id: &str) -> Option<&'static Thing> {
    let name = own(id)?;
    THINGS.iter().find(|t| t.id == name)
}

pub fn items() -> Vec<CustomItem> {
    let mut all = Vec::new();
    for g in GUNS {
        for loaded in [false, true] {
            let name = format!("{}{}", g.id, if loaded { "_loaded" } else { "" });
            let held = if loaded { HeldSpec::new(HeldPose::Bow).speed(0.5) } else { HeldSpec::new(HeldPose::Block).lasts(g.loads).speed(0.6) };
            let title = if loaded { format!("{} (loaded)", g.name) } else { g.name.to_string() };
            // (A picture in the hand lies on its other side.)
            all.push(
                CustomItem::new(&name, &title, art(&name))
                    .held(held.durability(g.uses))
                    .texture_in_hand(art(&format!("{name}_hand")))
                    .size_in_hand(g.size)
                    .grip(if g.size < 1.0 { 0.3 } else { 0.24 })
                    .lean(if loaded { 88.0 } else { 12.0 })
                    .enchanting("minecraft:bow", if g.famous() { 15 } else { 5 })
                    .repaired_by(&["minecraft:iron_ingot"])
                    .description(&g.words())
                    .rarity(if g.famous() { Rarity::Epic } else { Rarity::Common }),
            );
        }
    }
    for t in THINGS {
        let mut i = CustomItem::new(t.id, t.name, art(t.id)).description(&format!("§7{}", t.about));
        if t.thrown.is_some() {
            i = i.held(HeldSpec::new(HeldPose::Spear).lasts(HAND_FUSE - 6).speed(0.8)).max_stack(16).size_in_hand(0.6);
        } else if t.id == "linstock" {
            i = i.handheld().max_stack(1);
        } else if t.id.ends_with("cartridge") {
            i = i.size_in_hand(0.6);
        } else {
            i = i.max_stack(16).size_in_hand(0.7);
        }
        all.push(i);
    }
    all
}

/// What the letters in the patterns stand for.
const KEYS: &[(char, &str)] = &[
    ('I', "minecraft:iron_ingot"),
    ('N', "minecraft:iron_nugget"),
    ('B', "minecraft:iron_block"),
    ('C', "minecraft:copper_ingot"),
    ('G', "minecraft:gold_ingot"),
    ('F', "minecraft:flint_and_steel"),
    ('W', "#minecraft:planks"),
    ('L', "#minecraft:wooden_slabs"),
    ('S', "minecraft:stick"),
    ('T', "minecraft:string"),
    ('P', "minecraft:gunpowder"),
    ('R', "minecraft:paper"),
    ('Y', "minecraft:spyglass"),
    ('D', "minecraft:red_dye"),
    ('p', "powderkeg:pistol"),
    ('m', "powderkeg:musket"),
];

static SHAPED: &[(&str, u8, &[&str])] = &[
    ("pistol", 1, &["IF", " W"]),
    ("ducksfoot", 1, &["I I", " p ", "I I"]),
    ("musket", 1, &["I  ", " IF", " WW"]),
    ("rifle", 1, &["Y", "m", "G"]),
    ("blunderbuss", 1, &["C C", " IF", " WW"]),
    ("hand_mortar", 1, &["CCC", "CIF", " W "]),
    ("round_shot", 6, &[" I ", "III", " I "]),
    ("rocket", 3, &[" R ", "DPD", " S "]),
    ("linstock", 1, &["  T", " S ", "S  "]),
    ("cannon", 1, &["BII", "WWW", "L L"]),
    ("mortar", 1, &["I I", "IBI", "WWW"]),
    ("swivel_gun", 1, &["CII", " I ", " N "]),
    ("rocket_rack", 1, &["WWW", "WIW", "L L"]),
    ("powder_keg", 1, &["WPW", "PPP", "WPW"]),
];

static MIXED: &[(&str, u8, &[&str])] = &[
    ("bayonet_musket", 1, &["powderkeg:musket", "minecraft:iron_sword"]),
    ("paper_cartridge", 4, &["minecraft:paper", "minecraft:gunpowder", "minecraft:iron_nugget"]),
    ("scatter_cartridge", 4, &["minecraft:paper", "minecraft:gunpowder", "minecraft:iron_nugget", "minecraft:gravel"]),
    ("grenade", 2, &["minecraft:iron_ingot", "minecraft:gunpowder", "minecraft:gunpowder", "minecraft:string"]),
    ("smoke_bomb", 2, &["minecraft:clay_ball", "minecraft:gunpowder", "#minecraft:coals", "minecraft:string"]),
    ("fire_pot", 2, &["minecraft:flower_pot", "minecraft:gunpowder", "#minecraft:coals", "minecraft:string"]),
    ("grape_shot", 2, &["minecraft:iron_ingot", "minecraft:iron_nugget", "minecraft:iron_nugget", "minecraft:leather"]),
    ("shell", 2, &["powderkeg:round_shot", "powderkeg:round_shot", "minecraft:gunpowder", "minecraft:gunpowder", "minecraft:string"]),
    ("fire_shot", 2, &["powderkeg:round_shot", "powderkeg:round_shot", "#minecraft:coals", "minecraft:gunpowder"]),
    ("powder_trail", 8, &["minecraft:gunpowder", "minecraft:string"]),
];

pub fn recipes() -> Vec<CustomRecipe> {
    let shaped = SHAPED.iter().map(|(name, n, pattern)| {
        let used = |c: char| pattern.iter().any(|row| row.contains(c));
        KEYS.iter().filter(|k| used(k.0)).fold(CustomRecipe::shaped(name, pattern), |r, (c, item)| r.key(*c, item)).makes(&format!("{ID}:{name}"), *n)
    });
    let mixed = MIXED.iter().map(|(name, n, of)| CustomRecipe::shapeless(name, of).makes(&format!("{ID}:{name}"), *n));
    shaped.chain(mixed).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ordnance::PIECES;

    #[test]
    fn everything_has_its_picture() {
        for i in items() {
            assert!(!i.texture.is_empty(), "{}", i.name);
        }
        for g in GUNS {
            assert!(!art(&format!("{}_loaded_hand", g.id)).is_empty(), "{}", g.id);
            assert!(thing(&format!("{ID}:{}", g.takes)).is_some(), "{}", g.takes);
            assert_eq!(gun(&g.item(true)).map(|(o, l)| (o.id, l)), Some((g.id, true)));
        }
        assert!(gun("minecraft:bow").is_none() && gun("powderkeg:grenade").is_none());
    }

    #[test]
    fn all_but_the_famous_can_be_made() {
        let made = |n: &str| SHAPED.iter().any(|r| r.0 == n) || MIXED.iter().any(|r| r.0 == n);
        assert!(GUNS.iter().all(|g| made(g.id) != g.famous()));
        assert!(THINGS.iter().all(|t| made(t.id)) && PIECES.iter().all(|p| made(p.id)));
        for c in SHAPED.iter().flat_map(|r| r.2).flat_map(|row| row.chars()).filter(|c| *c != ' ') {
            assert!(KEYS.iter().any(|k| k.0 == c), "{c}");
        }
        assert_eq!(recipes().len(), SHAPED.len() + MIXED.len());
    }

    #[test]
    fn far_bullets_are_weaker_but_for_one() {
        let g = |id: &str| GUNS.iter().find(|g| g.id == id).unwrap();
        assert!(g("musket").left(10.0) == 1.0 && g("musket").left(110.0) == 0.25);
        assert!(g("far_thunder").left(90.0) > 1.9);
        assert!(g("rifle").strays(0) > 5.0 && g("rifle").strays(100) < 0.1);
    }

    /// None is far ahead of the others in what it does each second, loading included.
    #[test]
    fn guns_are_worth_their_loading() {
        for g in GUNS.iter().filter(|g| g.damage > 0.0) {
            let shots = if g.perk == Perk::Twice { 2.0 } else { 1.0 };
            // (Of a fan one or two find a target.)
            let hits = if g.fan > 0.0 { 1.5 } else { g.bullets as f32 };
            let each_second = g.damage * hits * shots / (g.loads + 20) as f32 * 20.0;
            assert!((2.0..=11.0).contains(&each_second), "{}: {each_second}", g.id);
        }
    }
}
