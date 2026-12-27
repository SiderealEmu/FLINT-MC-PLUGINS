//! What the skills are: their names, perks, the levels perks unlock at, and the timed
//! abilities. Every level here is on the 1 to 100 scale; on the 1 to 1000 scale
//! (`scale = "long"`) everything is ten times as far (`config::Config::eff`).

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Skill {
    Acrobatics,
    Alchemy,
    Archery,
    Axes,
    Crossbows,
    Excavation,
    Fishing,
    Herbalism,
    Maces,
    Mining,
    Repair,
    Salvage,
    Smelting,
    Spears,
    Swords,
    Taming,
    Tridents,
    Unarmed,
    Woodcutting,
}

pub const COUNT: usize = 19;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Combat,
    Gathering,
    Other,
}

impl Skill {
    pub const ALL: [Skill; COUNT] = [
        Skill::Acrobatics,
        Skill::Alchemy,
        Skill::Archery,
        Skill::Axes,
        Skill::Crossbows,
        Skill::Excavation,
        Skill::Fishing,
        Skill::Herbalism,
        Skill::Maces,
        Skill::Mining,
        Skill::Repair,
        Skill::Salvage,
        Skill::Smelting,
        Skill::Spears,
        Skill::Swords,
        Skill::Taming,
        Skill::Tridents,
        Skill::Unarmed,
        Skill::Woodcutting,
    ];

    pub fn i(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Skill::Acrobatics => "Acrobatics",
            Skill::Alchemy => "Alchemy",
            Skill::Archery => "Archery",
            Skill::Axes => "Axes",
            Skill::Crossbows => "Crossbows",
            Skill::Excavation => "Excavation",
            Skill::Fishing => "Fishing",
            Skill::Herbalism => "Herbalism",
            Skill::Maces => "Maces",
            Skill::Mining => "Mining",
            Skill::Repair => "Repair",
            Skill::Salvage => "Salvage",
            Skill::Smelting => "Smelting",
            Skill::Spears => "Spears",
            Skill::Swords => "Swords",
            Skill::Taming => "Taming",
            Skill::Tridents => "Tridents",
            Skill::Unarmed => "Unarmed",
            Skill::Woodcutting => "Woodcutting",
        }
    }

    /// The name in lowercase: its command, its key in the config and the database.
    pub fn key(self) -> String {
        self.name().to_lowercase()
    }

    /// The skill a player means: a whole name or the start of exactly one.
    pub fn parse(s: &str) -> Option<Skill> {
        let s = s.to_lowercase();
        if s.is_empty() {
            return None;
        }
        if let Some(k) = Skill::ALL.into_iter().find(|k| k.key() == s) {
            return Some(k);
        }
        let mut hits = Skill::ALL.into_iter().filter(|k| k.key().starts_with(&s));
        let first = hits.next()?;
        hits.next().is_none().then_some(first)
    }

    pub fn group(self) -> Group {
        use Skill::*;
        match self {
            Archery | Axes | Crossbows | Maces | Spears | Swords | Taming | Tridents | Unarmed => Group::Combat,
            Excavation | Fishing | Herbalism | Mining | Woodcutting => Group::Gathering,
            Acrobatics | Alchemy | Repair | Salvage | Smelting => Group::Other,
        }
    }

    /// The item that stands for the skill in menus.
    pub fn icon(self) -> &'static str {
        match self {
            Skill::Acrobatics => "minecraft:feather",
            Skill::Alchemy => "minecraft:brewing_stand",
            Skill::Archery => "minecraft:bow",
            Skill::Axes => "minecraft:diamond_axe",
            Skill::Crossbows => "minecraft:crossbow",
            Skill::Excavation => "minecraft:iron_shovel",
            Skill::Fishing => "minecraft:fishing_rod",
            Skill::Herbalism => "minecraft:wheat",
            Skill::Maces => "minecraft:mace",
            Skill::Mining => "minecraft:iron_pickaxe",
            Skill::Repair => "minecraft:anvil",
            Skill::Salvage => "minecraft:gold_block",
            Skill::Smelting => "minecraft:furnace",
            Skill::Spears => "minecraft:iron_spear",
            Skill::Swords => "minecraft:diamond_sword",
            Skill::Taming => "minecraft:bone",
            Skill::Tridents => "minecraft:trident",
            Skill::Unarmed => "minecraft:leather",
            Skill::Woodcutting => "minecraft:oak_log",
        }
    }

    /// How a player earns experience in it.
    pub fn how(self) -> &'static str {
        match self {
            Skill::Acrobatics => "Fall and live, or dodge a blow",
            Skill::Alchemy => "Brew potions in a stand you opened",
            Skill::Archery => "Hit things with a bow",
            Skill::Axes => "Fight with an axe",
            Skill::Crossbows => "Hit things with a crossbow",
            Skill::Excavation => "Dig earth, sand and gravel with a shovel",
            Skill::Fishing => "Catch things with a fishing rod",
            Skill::Herbalism => "Harvest crops, flowers and other plants",
            Skill::Maces => "Fight with a mace",
            Skill::Mining => "Mine stone and ores with a pickaxe",
            Skill::Repair => "Right-click a block of iron with damaged gear",
            Skill::Salvage => "Right-click a block of gold with gear to take apart",
            Skill::Smelting => "Smelt ores and food in a furnace you opened",
            Skill::Spears => "Fight with a spear",
            Skill::Swords => "Fight with a sword",
            Skill::Taming => "Tame animals and let your wolves fight",
            Skill::Tridents => "Fight with a trident, held or thrown",
            Skill::Unarmed => "Fight with your bare hands",
            Skill::Woodcutting => "Chop logs with an axe",
        }
    }
}

/// A perk: part of a skill, unlocked and made stronger at set levels.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Perk {
    Roll,
    GracefulRoll,
    Dodge,
    Catalysis,
    Concoctions,
    SkillShot,
    Daze,
    ArrowRetrieval,
    AxeMastery,
    CriticalStrikes,
    ArmorImpact,
    GreaterImpact,
    SkullSplitter,
    PoweredShot,
    TrickShot,
    Archaeology,
    GigaDrill,
    TreasureHunter,
    MagicHunter,
    IceFishing,
    MasterAngler,
    FishermansDiet,
    Shake,
    GreenThumb,
    GreenTerra,
    HylianLuck,
    ShroomThumb,
    FarmersDiet,
    HerbDoubleDrops,
    VerdantBounty,
    Crush,
    Cripple,
    SuperBreaker,
    MineDoubleDrops,
    MotherLode,
    BlastMining,
    BiggerBombs,
    DemolitionsExpertise,
    RepairMastery,
    SuperRepair,
    ArcaneForging,
    ScrapCollector,
    ArcaneSalvage,
    FuelEfficiency,
    SecondSmelt,
    UnderstandingTheArt,
    SpearMastery,
    Momentum,
    Rupture,
    CounterAttack,
    Stab,
    SerratedStrikes,
    BeastLore,
    CallOfTheWild,
    Gore,
    SharpenedClaws,
    ThickFur,
    ShockProof,
    HolyHound,
    FastFood,
    EnvironmentallyAware,
    Pummel,
    Impale,
    SteelArms,
    Disarm,
    IronGrip,
    ArrowDeflect,
    BlockCracker,
    Berserk,
    HarvestLumber,
    CleanCuts,
    TreeFeller,
    LeafBlower,
    KnockOnWood,
    LimitBreak(Skill),
}

pub struct PerkInfo {
    pub perk: Perk,
    pub skill: Skill,
    pub name: &'static str,
    pub about: &'static str,
    /// The level each rank unlocks at.
    pub ranks: &'static [u16],
}

const fn p(perk: Perk, skill: Skill, name: &'static str, ranks: &'static [u16], about: &'static str) -> PerkInfo {
    PerkInfo { perk, skill, name, about, ranks }
}

const LIMIT: &[u16] = &[10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
const LIMIT_ABOUT: &str = "Breaks your limits: extra damage to players and bosses";

const fn limit(skill: Skill) -> PerkInfo {
    p(Perk::LimitBreak(skill), skill, "Limit Break", LIMIT, LIMIT_ABOUT)
}

use Skill::*;

pub static PERKS: &[PerkInfo] = &[
    p(Perk::Roll, Acrobatics, "Roll", &[1], "A chance to roll when you land and take less fall damage"),
    p(Perk::GracefulRoll, Acrobatics, "Graceful Roll", &[1], "Sneak as you land: twice the chance, twice the help"),
    p(Perk::Dodge, Acrobatics, "Dodge", &[1], "A chance to take half the damage of a blow"),
    p(Perk::Catalysis, Alchemy, "Catalysis", &[10], "Your brewing stands work faster"),
    p(Perk::Concoctions, Alchemy, "Concoctions", &[1, 15, 30, 45, 60, 75, 90, 100], "Brew potions nobody else knows"),
    p(Perk::SkillShot, Archery, "Skill Shot", &[1, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100], "Arrows hit harder"),
    p(Perk::Daze, Archery, "Daze", &[1], "A chance to knock a player's aim off and hurt them more"),
    p(Perk::ArrowRetrieval, Archery, "Arrow Retrieval", &[1], "Mobs you kill drop arrows that hit them"),
    limit(Archery),
    p(Perk::SkullSplitter, Axes, "Skull Splitter", &[5], "Ability: your axe hits everything around your target"),
    p(Perk::AxeMastery, Axes, "Axe Mastery", &[5, 10, 15, 20], "Axes hit harder"),
    p(Perk::CriticalStrikes, Axes, "Critical Strikes", &[1], "A chance to do double damage"),
    p(Perk::ArmorImpact, Axes, "Armor Impact", &[1, 5, 10, 15, 20, 25, 30, 35, 40, 45], "Hits wear armor down"),
    p(Perk::GreaterImpact, Axes, "Greater Impact", &[25], "Sends foes without armor flying, and hurts them more"),
    limit(Axes),
    p(Perk::PoweredShot, Crossbows, "Powered Shot", &[1, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100], "Bolts hit harder"),
    p(Perk::TrickShot, Crossbows, "Trick Shot", &[5, 20, 40], "Bolts bounce off blocks"),
    limit(Crossbows),
    p(Perk::GigaDrill, Excavation, "Giga Drill Breaker", &[5], "Ability: dig 3x3, with triple experience and treasure"),
    p(Perk::Archaeology, Excavation, "Archaeology", &[1, 25, 35, 50, 65, 75, 85, 100], "Find treasure and experience in the ground"),
    p(Perk::TreasureHunter, Fishing, "Treasure Hunter", &[10, 25, 35, 50, 65, 75, 85, 100], "Fish up better things than fish"),
    p(Perk::MagicHunter, Fishing, "Magic Hunter", &[20], "Treasure you fish up may be enchanted"),
    p(Perk::IceFishing, Fishing, "Ice Fishing", &[5], "Use your rod on ice to open a fishing hole"),
    p(Perk::MasterAngler, Fishing, "Master Angler", &[1, 20, 30, 40, 60, 70, 80, 90], "Fish bite sooner"),
    p(Perk::FishermansDiet, Fishing, "Fisherman's Diet", &[20, 40, 60, 80, 100], "Fish fill you up more"),
    p(Perk::Shake, Fishing, "Shake", &[15, 25, 35, 50, 65, 75, 85, 100], "Reel in a mob to shake items off it"),
    p(Perk::GreenTerra, Herbalism, "Green Terra", &[5], "Ability: triple drops, and crops replant themselves"),
    p(Perk::GreenThumb, Herbalism, "Green Thumb", &[25, 40, 60, 80], "Crops replant themselves; seeds turn cobblestone mossy"),
    p(Perk::HylianLuck, Herbalism, "Hylian Luck", &[1], "Cut grass and flowers with a sword to find things"),
    p(Perk::ShroomThumb, Herbalism, "Shroom Thumb", &[1], "Spread mycelium with mushrooms"),
    p(Perk::FarmersDiet, Herbalism, "Farmer's Diet", &[20, 40, 60, 80, 100], "Food you grow fills you up more"),
    p(Perk::HerbDoubleDrops, Herbalism, "Double Drops", &[1], "A chance to harvest twice as much"),
    p(Perk::VerdantBounty, Herbalism, "Verdant Bounty", &[100], "A chance to harvest three times as much"),
    p(Perk::Crush, Maces, "Crush", &[10, 25, 50, 100], "Maces hit harder"),
    p(Perk::Cripple, Maces, "Cripple", &[5, 20, 35, 50], "A chance to slow your target"),
    limit(Maces),
    p(Perk::SuperBreaker, Mining, "Super Breaker", &[5], "Ability: mine faster, with triple drops"),
    p(Perk::MineDoubleDrops, Mining, "Double Drops", &[1], "A chance to mine twice as much"),
    p(Perk::MotherLode, Mining, "Mother Lode", &[100], "A chance to mine three times as much"),
    p(Perk::BlastMining, Mining, "Blast Mining", &[10, 25, 35, 50, 65, 75, 85, 100], "Ability: sneak and use a pickaxe on TNT from afar to set it off; ores drop more"),
    p(Perk::BiggerBombs, Mining, "Bigger Bombs", &[25, 50, 75, 100], "Your blasts reach farther"),
    p(Perk::DemolitionsExpertise, Mining, "Demolitions Expertise", &[15, 35, 65, 100], "Your blasts hurt you less"),
    p(Perk::RepairMastery, Repair, "Repair Mastery", &[1], "Each material repairs more"),
    p(Perk::SuperRepair, Repair, "Super Repair", &[40], "A chance to repair twice as much"),
    p(Perk::ArcaneForging, Repair, "Arcane Forging", &[10, 25, 35, 50, 65, 75, 85, 100], "Keep enchantments when you repair"),
    p(Perk::ScrapCollector, Salvage, "Scrap Collector", &[1, 10, 15, 20, 25, 30, 35, 50], "Get more materials back"),
    p(Perk::ArcaneSalvage, Salvage, "Arcane Salvage", &[10, 25, 35, 50, 65, 75, 85, 100], "Get enchantments back as a book"),
    p(Perk::FuelEfficiency, Smelting, "Fuel Efficiency", &[10, 50, 75], "Fuel burns longer"),
    p(Perk::SecondSmelt, Smelting, "Second Smelt", &[1], "A chance to smelt two for one"),
    p(Perk::UnderstandingTheArt, Smelting, "Understanding the Art", &[10, 25, 35, 50, 65, 75, 85, 100], "Smelting gives you more experience orbs"),
    p(Perk::SpearMastery, Spears, "Spear Mastery", &[5, 15, 30, 45, 60, 75, 90, 100], "Spears hit harder"),
    p(Perk::Momentum, Spears, "Momentum", &[1, 10, 20, 30, 40, 50, 60, 70, 80, 90], "A chance to gain speed when you hit"),
    limit(Spears),
    p(Perk::SerratedStrikes, Swords, "Serrated Strikes", &[5], "Ability: your sword cuts everything around your target, and they bleed"),
    p(Perk::Rupture, Swords, "Rupture", &[1, 15, 50, 75], "A chance to make your target bleed"),
    p(Perk::CounterAttack, Swords, "Counter Attack", &[20], "A chance to strike back when you are hit"),
    p(Perk::Stab, Swords, "Stab", &[75, 100], "Swords hit harder"),
    limit(Swords),
    p(Perk::BeastLore, Taming, "Beast Lore", &[1], "Sneak and use a bone on an animal to look it over"),
    p(Perk::CallOfTheWild, Taming, "Call of the Wild", &[1], "Sneak and use bones, raw cod or apples to call a wolf, a cat or a horse"),
    p(Perk::Gore, Taming, "Gore", &[15], "Your wolves' bites may make their target bleed"),
    p(Perk::SharpenedClaws, Taming, "Sharpened Claws", &[75], "Your wolves bite harder"),
    p(Perk::ThickFur, Taming, "Thick Fur", &[25], "Your wolves take half the damage"),
    p(Perk::ShockProof, Taming, "Shock Proof", &[50], "Explosions hardly hurt your wolves"),
    p(Perk::HolyHound, Taming, "Holy Hound", &[35], "Magic and poison heal your wolves"),
    p(Perk::FastFood, Taming, "Fast Food Service", &[20], "Your wolves' bites may heal them"),
    p(Perk::EnvironmentallyAware, Taming, "Environmentally Aware", &[10], "Your wolves flee lava, fire and cactus, and never fall to their deaths"),
    p(Perk::Pummel, Taming, "Pummel", &[20], "Your wolves may knock their target back"),
    limit(Taming),
    p(Perk::Impale, Tridents, "Impale", &[5, 15, 25, 35, 45, 55, 65, 75, 85, 100], "Tridents hit harder"),
    limit(Tridents),
    p(Perk::Berserk, Unarmed, "Berserk", &[5], "Ability: half as much damage again, and soft ground gives way"),
    p(Perk::SteelArms, Unarmed, "Steel Arms", &[1, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 100], "Fists hit harder"),
    p(Perk::ArrowDeflect, Unarmed, "Arrow Deflect", &[20], "A chance to bat arrows away with empty hands"),
    p(Perk::Disarm, Unarmed, "Disarm", &[25], "A chance to make a player drop what they hold"),
    p(Perk::IronGrip, Unarmed, "Iron Grip", &[60], "A chance to hold on when someone tries to disarm you"),
    p(Perk::BlockCracker, Unarmed, "Block Cracker", &[1], "While berserk, use your fist on stone bricks to crack them"),
    limit(Unarmed),
    p(Perk::TreeFeller, Woodcutting, "Tree Feller", &[5], "Ability: the whole tree comes down at once"),
    p(Perk::LeafBlower, Woodcutting, "Leaf Blower", &[15], "Leaves around the one you break with an axe go too"),
    p(Perk::KnockOnWood, Woodcutting, "Knock on Wood", &[30, 60], "Felled trees drop more from their leaves"),
    p(Perk::HarvestLumber, Woodcutting, "Harvest Lumber", &[1], "A chance to get twice as many logs"),
    p(Perk::CleanCuts, Woodcutting, "Clean Cuts", &[100], "A chance to get three times as many logs"),
];

impl Perk {
    pub fn info(self) -> &'static PerkInfo {
        PERKS.iter().find(|i| i.perk == self).expect("every perk is listed")
    }

    /// The rank a player at `level` has (0: locked).
    pub fn rank(self, level: f32) -> usize {
        self.info().ranks.iter().filter(|&&r| level >= r as f32).count()
    }
}

/// A chance that grows evenly with the level, up to `most` at level `at`.
pub fn grow(level: f32, at: f32, most: f32) -> f32 {
    (level / at).clamp(0.0, 1.0) * most
}

/// The chance (0 to 1) that a perk works each time it could, at `level`. 1 for perks that
/// always work, 0 while locked.
pub fn chance(perk: Perk, level: f32) -> f32 {
    if perk.rank(level) == 0 {
        return 0.0;
    }
    match perk {
        Perk::Roll => grow(level, 100.0, 1.0),
        Perk::GracefulRoll => grow(level, 50.0, 1.0),
        Perk::Dodge => grow(level, 100.0, 0.2),
        Perk::Daze => grow(level, 100.0, 0.5),
        Perk::ArrowRetrieval => grow(level, 100.0, 1.0),
        Perk::CriticalStrikes => grow(level, 100.0, 0.375),
        Perk::ArmorImpact => 0.25,
        Perk::GreaterImpact => 0.25,
        Perk::MagicHunter => grow(level, 100.0, 0.5),
        Perk::Shake => 0.15 + 0.0765 * (perk.rank(level) - 1) as f32,
        Perk::GreenThumb => grow(level, 100.0, 1.0),
        Perk::HylianLuck => grow(level, 100.0, 0.1),
        Perk::ShroomThumb => grow(level, 100.0, 0.5),
        Perk::HerbDoubleDrops | Perk::MineDoubleDrops | Perk::HarvestLumber => grow(level, 100.0, 1.0),
        Perk::VerdantBounty | Perk::MotherLode | Perk::CleanCuts => grow(level, 1000.0, 0.5),
        Perk::Cripple => 0.1 * perk.rank(level) as f32,
        Perk::SuperRepair => grow(level, 100.0, 1.0),
        Perk::SecondSmelt => grow(level, 100.0, 0.5),
        Perk::Momentum => 0.05 * perk.rank(level) as f32,
        Perk::Rupture => [0.15, 0.33, 0.5, 0.66][perk.rank(level) - 1],
        Perk::CounterAttack => grow(level, 100.0, 0.3),
        Perk::Gore => grow(level, 100.0, 1.0),
        Perk::FastFood => 0.5,
        Perk::Pummel => 0.1,
        Perk::ArrowDeflect => grow(level, 100.0, 0.5),
        Perk::Disarm => grow(level, 100.0, 0.33),
        Perk::IronGrip => grow(level, 100.0, 1.0),
        _ => 1.0,
    }
}

/// The part of the wait for a bite that is left at a rank of Master Angler: 6% less for
/// each, about half at the last.
pub fn angler_wait(rank: usize) -> f32 {
    1.0 - 0.06 * rank as f32
}

/// Extra damage (half hearts) a perk that makes weapons hit harder adds to a hit of
/// `amount`.
pub fn bonus_damage(perk: Perk, level: f32, amount: f32) -> f32 {
    let r = perk.rank(level) as f32;
    if r == 0.0 {
        return 0.0;
    }
    match perk {
        // 10% a rank, never more than 9.
        Perk::SkillShot | Perk::PoweredShot => (amount * 0.1 * r).min(9.0),
        Perk::AxeMastery => r,
        Perk::Stab => 0.5 + r * 1.0,
        Perk::Crush => 0.5 + r,
        Perk::Impale => 0.5 + r * 0.5,
        Perk::SpearMastery => 0.5 + r * 0.4,
        Perk::SteelArms => 0.5 + r * 0.5 * if r > 10.0 { 0.8 } else { 0.7 },
        Perk::SharpenedClaws => 2.0,
        Perk::LimitBreak(_) => r,
        _ => 0.0,
    }
}

/// A timed ability: ready the tool with a right-click, then use it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Ability {
    Berserk,
    GigaDrill,
    GreenTerra,
    SerratedStrikes,
    SkullSplitter,
    SuperBreaker,
    TreeFeller,
    BlastMining,
}

pub const ABILITIES: usize = 8;

impl Ability {
    pub const ALL: [Ability; ABILITIES] = [
        Ability::Berserk,
        Ability::GigaDrill,
        Ability::GreenTerra,
        Ability::SerratedStrikes,
        Ability::SkullSplitter,
        Ability::SuperBreaker,
        Ability::TreeFeller,
        Ability::BlastMining,
    ];

    pub fn i(self) -> usize {
        self as usize
    }

    pub fn perk(self) -> Perk {
        match self {
            Ability::Berserk => Perk::Berserk,
            Ability::GigaDrill => Perk::GigaDrill,
            Ability::GreenTerra => Perk::GreenTerra,
            Ability::SerratedStrikes => Perk::SerratedStrikes,
            Ability::SkullSplitter => Perk::SkullSplitter,
            Ability::SuperBreaker => Perk::SuperBreaker,
            Ability::TreeFeller => Perk::TreeFeller,
            Ability::BlastMining => Perk::BlastMining,
        }
    }

    pub fn skill(self) -> Skill {
        self.perk().info().skill
    }

    pub fn name(self) -> &'static str {
        self.perk().info().name
    }

    /// Its name in the config: `giga_drill_breaker`.
    pub fn key(self) -> String {
        self.name().to_lowercase().replace(' ', "_")
    }

    /// Seconds before it can be used again.
    pub fn cooldown(self) -> u32 {
        match self {
            Ability::BlastMining => 60,
            _ => 240,
        }
    }

    /// Ticks it lasts at `level`: two seconds, and one more every 5 levels (level 100: 22).
    pub fn length(self, level: f32) -> u64 {
        (2 + (level.min(100.0) / 5.0) as u64) * 20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fish_bite_sooner_with_each_rank_but_never_at_once() {
        let last = Perk::MasterAngler.info().ranks.len();
        for r in 1..=last {
            assert!(angler_wait(r) < angler_wait(r - 1));
        }
        assert!(angler_wait(last) > 0.4);
    }

    #[test]
    fn perks_are_well_formed() {
        for i in PERKS {
            assert!(!i.ranks.is_empty() && i.ranks.windows(2).all(|w| w[0] < w[1]), "{}", i.name);
            assert_eq!(i.perk.info().name, i.name);
            assert!(i.about.len() < 100, "{}", i.name);
            for l in 0..=200 {
                assert!((0.0..=1.0).contains(&chance(i.perk, l as f32)), "{}", i.name);
                assert!(chance(i.perk, l as f32) <= chance(i.perk, l as f32 + 1.0), "{} gets no worse", i.name);
                assert!(bonus_damage(i.perk, l as f32, 9.0) <= bonus_damage(i.perk, l as f32 + 1.0, 9.0), "{} gets no weaker", i.name);
            }
        }
        for s in Skill::ALL {
            assert!(PERKS.iter().any(|i| i.skill == s), "{} has perks", s.name());
        }
    }

    #[test]
    fn ranks_unlock_at_their_levels() {
        assert_eq!(Perk::Rupture.rank(0.0), 0);
        assert_eq!(Perk::Rupture.rank(1.0), 1);
        assert_eq!(Perk::Rupture.rank(49.9), 2);
        assert_eq!(Perk::Rupture.rank(100.0), 4);
        assert_eq!(chance(Perk::SuperRepair, 39.0), 0.0);
        assert_eq!(chance(Perk::Roll, 50.0), 0.5);
    }

    #[test]
    fn skills_are_found_by_name() {
        assert_eq!(Skill::parse("MINING"), Some(Skill::Mining));
        assert_eq!(Skill::parse("wood"), Some(Skill::Woodcutting));
        assert_eq!(Skill::parse("a"), None, "Acrobatics, Alchemy, Archery or Axes");
        assert_eq!(Skill::parse(""), None);
        for (i, s) in Skill::ALL.iter().enumerate() {
            assert_eq!(s.i(), i);
        }
    }

    #[test]
    fn abilities_last_longer_with_levels() {
        assert_eq!(Ability::SuperBreaker.length(5.0), 60);
        assert_eq!(Ability::SuperBreaker.length(100.0), 440);
        assert_eq!(Ability::SuperBreaker.length(900.0), 440);
        assert_eq!(Ability::GigaDrill.key(), "giga_drill_breaker");
    }
}
