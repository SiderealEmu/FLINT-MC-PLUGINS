//! The mini-bosses: which monsters they come from, what they hold and wear, their tiers,
//! their traits and what they drop. Nothing here talks to the server; `plugin` does.

use crate::looks::ID;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// Something a mini-boss does in a fight, by itself or when it hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    /// Its hits leave a bleeding wound; badly hurt, it speeds up.
    Bleed,
    /// Leaves clouds of poison where players stand.
    PoisonCloud,
    /// Digs up help of this kind.
    Raise(&'static str),
    /// Arrows bounce off.
    ArrowProof,
    /// Sand in the eyes of everyone near, now and then.
    Blind,
    /// Drags a distant player towards it.
    Pull,
    /// Looses a fan of arrows.
    Volley,
    /// A burst of cold around it.
    FrostNova,
    /// Its hits poison.
    PoisonHit,
    /// Leaves these behind when it dies: a mob and how many.
    Burst(&'static str, u8),
    /// A bigger bang, and a longer fuse to run from it.
    BigBang,
    /// Throws fireballs.
    Fireball,
    /// All that `weaver` has it do.
    Weaver,
}

/// A mini-boss.
#[derive(Debug)]
pub struct Kind {
    /// Its name in commands and in its gear's items.
    pub id: &'static str,
    /// `Harold the Butcher`.
    pub title: &'static str,
    /// The monsters it comes from; the first is what the command spawns.
    pub from: &'static [&'static str],
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub scale: f64,
    /// It wears the four pieces named after it.
    pub geared: bool,
    pub weapon: Option<Weapon>,
    pub skills: &'static [Skill],
    /// What drifts around it.
    pub particle: &'static str,
    /// For the bestiary.
    pub about: &'static str,
}

impl Kind {
    /// The mob the command calls. One that comes from no monster has a body of its own.
    pub fn mob(&self) -> String {
        self.from.first().map_or_else(|| format!("{ID}:{}", self.id), |m| format!("minecraft:{m}"))
    }
}

#[derive(Debug)]
pub struct Weapon {
    pub item: &'static str,
    pub name: &'static str,
    pub enchants: &'static [(&'static str, u8)],
}

pub static KINDS: &[Kind] = &[
    Kind {
        id: "butcher",
        title: "Butcher",
        from: &["zombie", "zombie_villager"],
        health: 70.0,
        damage: 1.0,
        speed: 0.22,
        scale: 1.2,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:iron_axe", name: "The Cleaver", enchants: &[("minecraft:sharpness", 2)] }),
        skills: &[Skill::Bleed],
        particle: "minecraft:crimson_spore",
        about: "Its cleaver inflicts bleeding wounds. When low on health, it enters a frenzy and moves faster.",
    },
    Kind {
        id: "plague_doctor",
        title: "Plague Doctor",
        from: &["zombie", "zombie_villager"],
        health: 50.0,
        damage: 2.0,
        speed: 0.23,
        scale: 1.05,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:stick", name: "The Doctor's Cane", enchants: &[("minecraft:knockback", 2), ("minecraft:sharpness", 3)] }),
        skills: &[Skill::PoisonCloud, Skill::PoisonHit],
        particle: "minecraft:witch",
        about: "Drops lingering poison clouds under your feet. Keep moving, and bring milk.",
    },
    Kind {
        id: "gravedigger",
        title: "Gravedigger",
        from: &["zombie"],
        health: 55.0,
        damage: 3.0,
        speed: 0.23,
        scale: 1.1,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:iron_shovel", name: "Last Shovel", enchants: &[("minecraft:efficiency", 4), ("minecraft:unbreaking", 3)] }),
        skills: &[Skill::Raise("minecraft:zombie")],
        particle: "minecraft:mycelium",
        about: "Summons zombies to fight alongside it. The longer the fight lasts, the bigger the horde.",
    },
    Kind {
        id: "riot_guard",
        title: "Riot Guard",
        from: &["zombie"],
        health: 60.0,
        damage: 3.0,
        speed: 0.21,
        scale: 1.15,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:iron_sword", name: "Crowd Control", enchants: &[("minecraft:knockback", 2)] }),
        skills: &[Skill::ArrowProof],
        particle: "minecraft:crit",
        about: "Its armor deflects arrows and projectiles. You'll have to fight it up close.",
    },
    Kind {
        id: "sand_pharaoh",
        title: "Sand Pharaoh",
        from: &["husk"],
        health: 60.0,
        damage: 3.0,
        speed: 0.23,
        scale: 1.15,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:golden_sword", name: "Sceptre of Dunes", enchants: &[("minecraft:sharpness", 4), ("minecraft:unbreaking", 3)] }),
        skills: &[Skill::Blind, Skill::Raise("minecraft:husk")],
        particle: "minecraft:white_ash",
        about: "Blinds nearby players with sand and summons husks while you can't see.",
    },
    Kind {
        id: "drowned_admiral",
        title: "Drowned Admiral",
        from: &["drowned"],
        health: 55.0,
        damage: 1.0,
        speed: 0.24,
        scale: 1.15,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:trident", name: "The Admiral's Word", enchants: &[("minecraft:loyalty", 2), ("minecraft:impaling", 2)] }),
        skills: &[Skill::Pull],
        particle: "minecraft:falling_water",
        about: "Pulls distant targets in with a rushing current. Don't let it catch you in deep water.",
    },
    Kind {
        id: "dread_ranger",
        title: "Dread Ranger",
        from: &["skeleton", "bogged", "parched"],
        health: 42.0,
        damage: 2.0,
        speed: 0.26,
        scale: 1.1,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:bow", name: "Nightfall", enchants: &[("minecraft:power", 2), ("minecraft:punch", 1)] }),
        skills: &[Skill::Volley],
        particle: "minecraft:smoke",
        about: "Fires a 5-arrow volley. Use cover and move in between shots.",
    },
    Kind {
        id: "frost_reaver",
        title: "Frost Reaver",
        from: &["stray", "frostbite"],
        health: 50.0,
        damage: 3.0,
        speed: 0.25,
        scale: 1.15,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:iron_sword", name: "Winterbite", enchants: &[("minecraft:sharpness", 3)] }),
        skills: &[Skill::FrostNova],
        particle: "minecraft:snowflake",
        about: "Unleashes freezing bursts that slow everyone nearby. Back up when snow begins to swirl.",
    },
    Kind {
        id: "ember_knight",
        title: "Ember Knight",
        from: &["wither_skeleton"],
        health: 65.0,
        damage: 2.5,
        speed: 0.25,
        scale: 1.1,
        geared: true,
        weapon: Some(Weapon { item: "minecraft:netherite_sword", name: "Cinderbrand", enchants: &[("minecraft:fire_aspect", 1)] }),
        skills: &[Skill::Fireball],
        particle: "minecraft:flame",
        about: "Ignites you in melee and hurls fireballs from range.",
    },
    Kind {
        id: "broodmother",
        title: "Broodmother",
        from: &["spider", "cave_spider"],
        health: 48.0,
        damage: 3.0,
        speed: 0.3,
        scale: 1.6,
        geared: false,
        weapon: None,
        skills: &[Skill::PoisonHit, Skill::Burst("minecraft:cave_spider", 4)],
        particle: "minecraft:item_slime",
        about: "Its bite is venomous, and it bursts into cave spiders on death.",
    },
    Kind {
        id: "walking_bomb",
        title: "Walking Bomb",
        from: &["creeper"],
        health: 40.0,
        damage: 2.0,
        speed: 0.22,
        scale: 1.4,
        geared: false,
        weapon: None,
        skills: &[Skill::BigBang],
        particle: "minecraft:smoke",
        about: "Longer fuse, massive blast. When it hisses, run.",
    },
    Kind {
        id: "dreadweave",
        title: "Dread Weaver",
        // It comes by a chance of its own (`[creatures]` in the config), in place of a spider.
        from: &[],
        health: 160.0,
        damage: 7.0,
        speed: 0.31,
        scale: 2.4,
        geared: false,
        weapon: Some(Weapon { item: "minecraft:iron_sword", name: "Weaver's Fang", enchants: &[("minecraft:sharpness", 4), ("minecraft:bane_of_arthropods", 3), ("minecraft:unbreaking", 3)] }),
        skills: &[Skill::PoisonHit, Skill::Weaver],
        particle: "minecraft:crimson_spore",
        about: "A house-sized spider that spits webs, leaps, and hunts from the ceiling. Dodge its rings and shoot it off its silk thread.",
    },
];

/// Something any mini-boss may have on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trait {
    Swift,
    Tough,
    Brute,
    Regenerating,
    Thorny,
    Vampiric,
    Blinking,
    Venomous,
    Frosty,
    Stormcaller,
    Undying,
}

pub const TRAITS: [Trait; 11] = [
    Trait::Swift,
    Trait::Tough,
    Trait::Brute,
    Trait::Regenerating,
    Trait::Thorny,
    Trait::Vampiric,
    Trait::Blinking,
    Trait::Venomous,
    Trait::Frosty,
    Trait::Stormcaller,
    Trait::Undying,
];

impl Trait {
    pub fn name(self) -> &'static str {
        match self {
            Trait::Swift => "Swift",
            Trait::Tough => "Tough",
            Trait::Brute => "Brute",
            Trait::Regenerating => "Regenerating",
            Trait::Thorny => "Thorny",
            Trait::Vampiric => "Vampiric",
            Trait::Blinking => "Blinking",
            Trait::Venomous => "Venomous",
            Trait::Frosty => "Frosty",
            Trait::Stormcaller => "Stormcaller",
            Trait::Undying => "Undying",
        }
    }

    fn by_name(name: &str) -> Option<Trait> {
        TRAITS.into_iter().find(|t| t.name() == name)
    }
}

pub const TIER_NAMES: [&str; 3] = ["Veteran", "Elite", "Nightmare"];
const TIER_HEALTH: [f64; 3] = [1.0, 1.7, 2.8];
const TIER_DAMAGE: [f64; 3] = [1.0, 1.3, 1.7];
const TIER_COLOURS: [&str; 3] = ["§e", "§c", "§5"];

/// What starts every mini-boss's name.
pub const MARK: char = '☠';

const FIRST_NAMES: &[&str] = &[
    "Agnes", "Barnaby", "Boris", "Clarence", "Cuthbert", "Doris", "Edgar", "Ethel", "Fergus", "Gertrude", "Gideon", "Harold", "Hilda", "Horace", "Ignatius",
    "Irma", "Mabel", "Mordecai", "Morris", "Mildred", "Nigel", "Norbert", "Olga", "Ottoline", "Percival", "Prudence", "Reginald", "Rufus", "Silas", "Sybil",
    "Thaddeus", "Ursula", "Vernon", "Walburga", "Wilfred", "Winifred",
];

/// What makes one mini-boss: enough to save it on the mob and read it back.
#[derive(Clone, Debug, PartialEq)]
pub struct Make {
    pub kind: usize,
    /// 1 to 3.
    pub tier: u8,
    pub traits: Vec<Trait>,
    /// An undying one that has already come back.
    pub risen: bool,
}

pub fn kind_named(id: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.id == id)
}

/// A mini-boss a monster of this type can be.
pub fn kind_for(mob: &str, rng: &mut Rng) -> Option<usize> {
    let mob = mob.strip_prefix("minecraft:")?;
    let fit: Vec<usize> = (0..KINDS.len()).filter(|k| KINDS[*k].from.contains(&mob)).collect();
    rng.pick(&fit).copied()
}

/// One of the three tiers by their shares.
pub fn pick_tier(shares: [u32; 3], rng: &mut Rng) -> u8 {
    let mut at = rng.below(shares.iter().sum::<u32>() as usize) as u32;
    for (i, share) in shares.into_iter().enumerate() {
        if at < share {
            return i as u8 + 1;
        }
        at -= share;
    }
    1
}

impl Make {
    /// A new one: a Veteran has one trait, an Elite two, a Nightmare three.
    pub fn new(kind: usize, tier: u8, rng: &mut Rng) -> Make {
        let tier = tier.clamp(1, 3);
        let mut left: Vec<Trait> = TRAITS.into_iter().filter(|t| Make::suits(kind, *t)).collect();
        let traits = (0..tier.min(left.len() as u8)).map(|_| left.swap_remove(rng.below(left.len()))).collect();
        Make { kind, tier, traits, risen: false }
    }

    /// Traits that would do nothing for a kind, or what it does already.
    fn suits(kind: usize, t: Trait) -> bool {
        let skills = KINDS[kind].skills;
        let melee = !skills.iter().any(|s| matches!(s, Skill::Volley | Skill::BigBang));
        match t {
            Trait::Venomous => melee && !skills.contains(&Skill::PoisonHit),
            Trait::Vampiric | Trait::Brute | Trait::Frosty => melee,
            Trait::Blinking => !skills.contains(&Skill::BigBang) && !skills.contains(&Skill::Weaver),
            _ => true,
        }
    }

    pub fn kind(&self) -> &'static Kind {
        &KINDS[self.kind]
    }

    pub fn has(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }

    pub fn does(&self, s: Skill) -> bool {
        self.kind().skills.contains(&s)
    }

    fn at_tier(&self, of: [f64; 3]) -> f64 {
        of[self.tier as usize - 1]
    }

    /// How hard its skills hit, against a Veteran's.
    pub fn power(&self, strength: f64) -> f64 {
        self.at_tier(TIER_DAMAGE) * strength
    }

    pub fn colour(&self) -> &'static str {
        TIER_COLOURS[self.tier as usize - 1]
    }

    pub fn max_health(&self, strength: f64) -> f64 {
        let tough = if self.has(Trait::Tough) { 1.4 } else { 1.0 };
        (self.kind().health * self.at_tier(TIER_HEALTH) * tough * strength).round().clamp(1.0, 1024.0)
    }

    /// `§c☠ Harold the Butcher §6★★`.
    pub fn display_name(&self, rng: &mut Rng) -> String {
        let first = rng.pick(FIRST_NAMES).copied().unwrap_or("Nobody");
        format!("{}{MARK} {first} the {} §6{}", self.colour(), self.kind().title, "★".repeat(self.tier as usize))
    }

    pub fn traits_line(&self) -> String {
        self.traits.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ")
    }

    /// How it is written down to be known after a restart: `butcher/2/Swift+Undying/0`.
    pub fn save(&self) -> String {
        let traits: Vec<&str> = self.traits.iter().map(|t| t.name()).collect();
        format!("{}/{}/{}/{}", self.kind().id, self.tier, traits.join("+"), self.risen as u8)
    }

    /// Read what `save` wrote.
    pub fn read(text: &str) -> Option<Make> {
        let mut parts = text.split('/');
        let kind = kind_named(parts.next()?)?;
        let tier = parts.next()?.parse().ok().filter(|t| (1..=3).contains(t))?;
        let traits = parts.next()?.split('+').filter_map(Trait::by_name).collect();
        Some(Make { kind, tier, traits, risen: parts.next() == Some("1") })
    }

    /// The mob's data (SNBT) that makes it this mini-boss.
    pub fn data(&self, name: &str, strength: f64) -> String {
        let k = self.kind();
        let health = self.max_health(strength);
        let mut attrs = vec![
            ("max_health", health),
            ("attack_damage", k.damage * self.power(strength)),
            ("movement_speed", k.speed * if self.has(Trait::Swift) { 1.35 } else { 1.0 }),
            ("scale", k.scale + 0.08 * (self.tier - 1) as f64),
            ("follow_range", 40.0),
            ("knockback_resistance", 0.2 * self.tier as f64 + if self.has(Trait::Tough) { 0.3 } else { 0.0 }),
            ("step_height", 1.1),
        ];
        if self.has(Trait::Brute) {
            attrs.push(("attack_knockback", 1.5));
        }
        let attrs: Vec<String> = attrs.iter().map(|(n, v)| format!("{{id:\"minecraft:{n}\",base:{v:.4}d}}")).collect();
        let bomb = if self.does(Skill::BigBang) { format!(",ExplosionRadius:{}b,Fuse:{}s", 3 + self.tier, 38 + 4 * self.tier) } else { String::new() };
        format!(
            "{{CustomName:\"{name}\",CustomNameVisible:0b,CanPickUpLoot:0b,attributes:[{}],Health:{health:.1}f{bomb}}}",
            attrs.join(",")
        )
    }

    /// The four pieces it wears: head, chest, legs, feet.
    pub fn gear(&self) -> Option<[ItemStack; 4]> {
        self.kind().geared.then(|| ["helmet", "chestplate", "leggings", "boots"].map(|p| ItemStack::new(&format!("{ID}:{}_{p}", self.kind().id), 1)))
    }

    pub fn weapon(&self) -> Option<ItemStack> {
        let w = self.kind().weapon.as_ref()?;
        let mut s = ItemStack::new(w.item, 1).named(&format!("{}{}", self.colour(), w.name));
        for (id, level) in w.enchants {
            s = s.enchant(id, if *level > 1 { level + self.tier - 1 } else { *level });
        }
        Some(s)
    }

    pub fn experience(&self) -> u32 {
        [30, 80, 200][self.tier as usize - 1]
    }

    /// What it leaves for the player who beat it. `loot` scales the chances and amounts.
    pub fn loot(&self, loot: f64, rng: &mut Rng) -> Vec<ItemStack> {
        let mut out = Vec::new();
        if loot <= 0.0 {
            return out;
        }
        let t = self.tier as usize - 1;
        let mut some = |rng: &mut Rng, item: &str, lo: u8, hi: u8| {
            let n = (rng.between(lo, hi) as f64 * loot).round().clamp(0.0, 64.0) as u8;
            if n > 0 {
                out.push(ItemStack::new(item, n));
            }
        };
        match self.tier {
            1 => some(rng, "minecraft:iron_ingot", 2, 5),
            2 => {
                some(rng, "minecraft:gold_ingot", 3, 7);
                some(rng, "minecraft:diamond", 1, 2);
            }
            _ => {
                some(rng, "minecraft:diamond", 3, 6);
                some(rng, "minecraft:golden_apple", 1, 3);
            }
        }
        if rng.chance([0.1, 0.35, 0.8][t] * loot) {
            out.push(ItemStack::new("minecraft:experience_bottle", rng.between(2, 3 + 3 * self.tier)));
        }
        if self.tier == 3 && rng.chance(0.12 * loot) {
            out.push(ItemStack::new("minecraft:enchanted_golden_apple", 1));
        }
        // A piece of its own armour, better the higher its tier.
        if let Some(gear) = self.gear() {
            if rng.chance([0.3, 0.6, 1.0][t] * loot) {
                let mut piece = gear[rng.below(4)].clone();
                piece = piece.enchant("minecraft:protection", self.tier + 1);
                if self.tier > 1 {
                    piece = piece.enchant("minecraft:unbreaking", self.tier);
                }
                if self.tier == 3 {
                    piece = piece.enchant("minecraft:mending", 1);
                }
                out.push(piece.lore(&format!("§7Looted from: {} {}", TIER_NAMES[t], self.kind().title)));
            }
        }
        if self.does(Skill::Weaver) {
            out.push(ItemStack::new("minecraft:cobweb", rng.between(2, 3 + self.tier)));
            out.push(ItemStack::new("minecraft:string", rng.between(6, 12)));
            out.push(ItemStack::new("minecraft:diamond", rng.between(1, 1 + self.tier)));
        }
        if rng.chance(if self.does(Skill::Weaver) { [0.4, 0.7, 1.0][t] } else { [0.12, 0.3, 0.7][t] } * loot) {
            out.extend(self.weapon().map(|w| w.lore(&format!("§7Looted from: {} {}", TIER_NAMES[t], self.kind().title))));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mini_boss_can_be_written_down_and_read_back() {
        let mut rng = Rng::new(1);
        for kind in 0..KINDS.len() {
            for tier in 1..=3 {
                let mut m = Make::new(kind, tier, &mut rng);
                assert_eq!(m.traits.len(), tier as usize);
                m.risen = tier == 2;
                assert_eq!(Make::read(&m.save()), Some(m));
            }
        }
        assert!(["", "nobody/1//0", "butcher/9//0", "butcher"].iter().all(|t| Make::read(t).is_none()));
    }

    #[test]
    fn names_carry_the_mark() {
        let mut rng = Rng::new(5);
        let m = Make::new(0, 2, &mut rng);
        let n = m.display_name(&mut rng);
        assert!(n.starts_with("§c☠ ") && n.ends_with(" the Butcher §6★★"), "{n}");
    }

    #[test]
    fn tiers_follow_their_shares_and_get_harder() {
        let mut rng = Rng::new(9);
        let mut n = [0; 3];
        (0..10_000).for_each(|_| n[pick_tier([70, 24, 6], &mut rng) as usize - 1] += 1);
        assert!((6700..7300).contains(&n[0]) && (450..750).contains(&n[2]), "{n:?}");
        assert!((0..100).all(|_| pick_tier([0, 0, 1], &mut rng) == 3));
        let plain = |tier| Make { kind: 0, tier, traits: Vec::new(), risen: false };
        assert!(plain(1).max_health(1.0) < plain(2).max_health(1.0) && plain(2).max_health(1.0) < plain(3).max_health(1.0));
        assert_eq!(plain(3).max_health(100.0), 1024.0, "the most the game allows");
    }

    #[test]
    fn every_kind_has_a_mob_and_its_gear() {
        let mut rng = Rng::new(2);
        for k in KINDS {
            assert!(k.from.iter().all(|m| kind_for(&format!("minecraft:{m}"), &mut rng).is_some()));
            if k.geared {
                for p in ["helmet", "chestplate", "leggings", "boots"] {
                    let name = format!("{}_{p}", k.id);
                    assert!(crate::looks::GEAR.iter().any(|(n, _)| *n == name), "{name}");
                }
            }
        }
        assert!(kind_for("minecraft:cow", &mut rng).is_none());
    }

    #[test]
    fn loot_gets_better_with_the_tier() {
        let mut rng = Rng::new(4);
        let own = |tier, rng: &mut Rng| {
            let m = Make { kind: 0, tier, traits: Vec::new(), risen: false };
            (0..500).filter(|_| m.loot(1.0, rng).iter().any(|i| i.id.starts_with("uniquemobs:butcher_"))).count()
        };
        assert!((100..200).contains(&own(1, &mut rng)));
        assert_eq!(own(3, &mut rng), 500);
        assert!(Make::new(0, 3, &mut rng).loot(0.0, &mut rng).is_empty());
        let axe = Make { kind: 0, tier: 3, traits: Vec::new(), risen: false }.weapon().unwrap();
        assert_eq!(axe.enchantment("minecraft:sharpness"), 4);
    }
}
