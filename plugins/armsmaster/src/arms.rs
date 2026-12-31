//! The kinds of weapons, the famous ones, and the items and recipes made of them.

use crate::ID;
use crate::art::art;
use crate::reach::Sweep;
use flint_plugin::prelude::*;

/// What a weapon does when it is used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Special {
    /// Forward and through everything in the way.
    Dash,
    /// Round, this often.
    Whirl(u8),
    /// Many thrusts at whoever is in front.
    Flurry,
    /// Up, and down on the ground with a shock all around.
    Slam,
    /// A long thrust that throws back all in a line.
    Thrust,
    /// The staff turns in front: little gets through, and who comes close is pushed away.
    Twirl,
    /// Round once, pulling everyone close, and living off it.
    Reap,
    /// Fetch whoever you look at.
    Yank,
}

impl Special {
    pub fn about(self) -> &'static str {
        match self {
            Special::Dash => "Use: Dash forward, slashing enemies in your path.",
            Special::Whirl(_) => "Use: Spin and strike all nearby enemies.",
            Special::Flurry => "Use: Unleash a rapid flurry of thrusts.",
            Special::Slam => "Use: Leap and slam the ground with a shockwave.",
            Special::Thrust => "Use: Lunge forward with a piercing, high-knockback thrust.",
            Special::Twirl => "Use: Spin to deflect incoming damage and knock foes back.",
            Special::Reap => "Use: Pull nearby enemies in and heal on hit.",
            Special::Yank => "Use: Lash out and pull your target toward you.",
        }
    }
}

/// A kind of melee weapon, as its iron one is.
pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// Axes and what is as heavy break shields.
    pub tool: ToolKind,
    pub damage: f32,
    /// Blows a second.
    pub speed: f32,
    /// In the hand: how large next to a sword, where it is held, how far it leans forward.
    pub hold: (f32, f32, f32),
    pub sweep: Sweep,
    /// How much of a blow the others get who stand in its way.
    pub share: f32,
    /// How hard it pushes them.
    pub push: f64,
    pub special: Special,
    /// Ticks between two special moves.
    pub rest: u32,
    pub stance: Option<&'static str>,
    pub swing: (ArmMotionKind, u8),
    pub recipe: &'static [&'static str],
}

const WHACK: ArmMotionKind = ArmMotionKind::Whack;
const STAB: ArmMotionKind = ArmMotionKind::Stab;
const SHOULDER: Option<&str> = Some("stance_shoulder");
const SPEAR: Option<&str> = Some("stance_spear");
const POLE: Option<&str> = Some("stance_pole");

macro_rules! kind {
    ($id:literal, $name:literal, $about:literal, $tool:ident, $damage:literal, $speed:literal, $hold:expr, reach $reach:literal, arc $arc:literal, share $share:literal, push $push:literal,
     $special:expr, $rest:literal, $stance:expr, $swing:expr, $recipe:expr) => {
        Kind {
            id: $id,
            name: $name,
            about: $about,
            tool: ToolKind::$tool,
            damage: $damage,
            speed: $speed,
            hold: $hold,
            sweep: Sweep { reach: $reach, arc: $arc },
            share: $share,
            push: $push,
            special: $special,
            rest: $rest,
            stance: $stance,
            swing: $swing,
            recipe: $recipe,
        }
    };
}

/// In the pattern: M the metal, S a stick, L leather, C a chain.
#[rustfmt::skip]
pub static KINDS: &[Kind] = &[
    kind!("dagger", "Dagger", "Fast strikes. Deals bonus backstab damage.", Sword, 4.0, 2.8, (1.0, 0.2, 10.0), reach 2.6, arc 60.0, share 0.4, push 0.1,
        Special::Dash, 80, None, (WHACK, 5), &["M", "S"]),
    kind!("sickle", "Sickle", "Fast, curving slashes.", Sword, 5.0, 2.1, (1.2, 0.2, 10.0), reach 2.9, arc 100.0, share 0.5, push 0.15,
        Special::Whirl(1), 100, None, (WHACK, 6), &["MM", " M", "S "]),
    kind!("katana", "Katana", "Fast, fluid two-handed slashes.", Sword, 6.5, 1.8, (1.6, 0.14, 5.0), reach 3.4, arc 110.0, share 0.5, push 0.2,
        Special::Dash, 110, None, (WHACK, 7), &["  M", " M ", "S  "]),
    kind!("claymore", "Claymore", "Slow, heavy swings with wide reach.", Sword, 10.5, 0.95, (2.0, 0.14, 0.0), reach 3.9, arc 150.0, share 0.75, push 0.45,
        Special::Whirl(2), 160, SHOULDER, (WHACK, 13), &[" M ", "MMM", " S "]),
    kind!("rapier", "Rapier", "Fast piercing thrusts that hit targets in a line.", Sword, 5.5, 2.2, (1.6, 0.15, 60.0), reach 4.0, arc 22.0, share 0.8, push 0.1,
        Special::Flurry, 110, None, (STAB, 7), &["  M", "LM ", "SL "]),
    kind!("cutlass", "Cutlass", "Agile slashing blade built for close quarters.", Sword, 6.5, 1.7, (1.4, 0.17, 5.0), reach 3.1, arc 120.0, share 0.6, push 0.2,
        Special::Flurry, 100, None, (WHACK, 7), &[" MM", " M ", "SL "]),
    kind!("glaive", "Glaive", "Long-reach polearm with wide sweeping arcs.", Sword, 7.5, 1.25, (2.4, 0.36, 12.0), reach 4.4, arc 140.0, share 0.65, push 0.3,
        Special::Whirl(2), 150, POLE, (WHACK, 11), &[" MM", " SM", "S  "]),
    kind!("halberd", "Halberd", "Long-range piercing polearm. Breaks shields.", Axe, 9.0, 1.05, (2.7, 0.34, 62.0), reach 5.0, arc 26.0, share 0.8, push 0.5,
        Special::Thrust, 130, SPEAR, (STAB, 12), &["MMM", " SM", "S  "]),
    kind!("battlestaff", "Battlestaff", "Fast sweeping strikes with heavy knockback.", Sword, 5.5, 1.9, (2.1, 0.45, 8.0), reach 3.8, arc 130.0, share 0.6, push 0.75,
        Special::Twirl, 180, POLE, (WHACK, 8), &["  M", " S ", "M  "]),
    kind!("doubleaxe", "Double Axe", "Heavy two-handed axe. Breaks shields.", Axe, 11.5, 0.85, (2.1, 0.2, 0.0), reach 3.5, arc 140.0, share 0.7, push 0.4,
        Special::Whirl(2), 170, SHOULDER, (WHACK, 13), &["MMM", "MSM", " S "]),
    kind!("greathammer", "Great Hammer", "Massive impact. Third combo hit creates a shockwave.", Axe, 13.5, 0.7, (2.2, 0.18, 0.0), reach 3.4, arc 90.0, share 0.8, push 0.7,
        Special::Slam, 200, SHOULDER, (WHACK, 16), &["MMM", "MMM", " S "]),
    kind!("flail", "Flail", "Wide swinging reach. Third combo hit stuns targets.", Axe, 8.5, 1.15, (1.7, 0.18, 0.0), reach 3.9, arc 90.0, share 0.6, push 0.35,
        Special::Whirl(2), 150, None, (WHACK, 11), &[" CM", " SC", "S  "]),
    kind!("claws", "Claws", "Blistering attack speed at close range.", Sword, 3.5, 3.6, (1.0, 0.2, 65.0), reach 2.5, arc 70.0, share 0.5, push 0.05,
        Special::Flurry, 90, None, (STAB, 5), &["MMM", "LLL"]),
    kind!("scythe", "Scythe", "Huge sweeping arc that hits everything in front.", Sword, 8.5, 1.0, (2.6, 0.3, 0.0), reach 4.2, arc 180.0, share 0.8, push 0.15,
        Special::Reap, 180, POLE, (WHACK, 13), &["MMM", "  S", " S "]),
    kind!("whip", "Whip", "Extreme reach with a narrow lash.", Sword, 5.0, 1.5, (2.0, 0.16, 30.0), reach 6.0, arc 24.0, share 0.7, push 0.0,
        Special::Yank, 100, None, (WHACK, 9), &["LLM", "L  ", "S  "]),
];

/// A kind of bow.
pub struct BowKind {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub pose: HeldPose,
    /// Ticks until it is all the way drawn.
    pub draw: u32,
    /// Half hearts and blocks a tick then.
    pub damage: f32,
    pub speed: f32,
    pub walk: f32,
    pub uses: u16,
    /// Shots of one pull, and the ticks between them.
    pub shots: (u8, u64),
    pub recipe: &'static [&'static str],
}

/// In the pattern: S a stick, L leather, T string, I iron, X a crossbow, R redstone.
pub static BOWS: &[BowKind] = &[
    BowKind { id: "longbow", name: "Longbow", about: "Slow draw, high velocity, and heavy damage.", pose: HeldPose::Bow, draw: 32, damage: 13.0, speed: 4.2, walk: 0.15, uses: 620, shots: (1, 0), recipe: &[" ST", "I T", " ST"] },
    BowKind { id: "shortbow", name: "Shortbow", about: "Rapid draw with high mobility while aiming.", pose: HeldPose::Bow, draw: 9, damage: 5.0, speed: 2.6, walk: 0.75, uses: 520, shots: (1, 0), recipe: &["ST", "LT", "ST"] },
    BowKind { id: "repeater", name: "Repeater", about: "Fires a 3-bolt burst on a full draw.", pose: HeldPose::Crossbow, draw: 26, damage: 6.5, speed: 3.2, walk: 0.35, uses: 560, shots: (3, 10), recipe: &["IRI", "TXT", " S "] },
];

pub struct Tier {
    pub id: &'static str,
    pub name: &'static str,
    pub tier: ToolTier,
    pub more: f32,
    pub metal: &'static str,
    pub uses: u16,
}

pub static TIERS: [Tier; 3] = [
    Tier { id: "iron", name: "Iron", tier: ToolTier::Iron, more: 0.0, metal: "minecraft:iron_ingot", uses: 400 },
    Tier { id: "diamond", name: "Diamond", tier: ToolTier::Diamond, more: 1.0, metal: "minecraft:diamond", uses: 1700 },
    Tier { id: "netherite", name: "Netherite", tier: ToolTier::Netherite, more: 2.0, metal: "minecraft:netherite_ingot", uses: 2200 },
];

/// What only a famous weapon does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Perk {
    /// Strikes from behind do this many times as much.
    Backstab(f32),
    Fire,
    Frost,
    Venom,
    /// Every third blow leaps on to others.
    Storm,
    /// This share of the damage comes back as health.
    Leech(f32),
    /// The third blow pulls everyone together.
    Void,
    /// Faster with every blow.
    Swift,
    /// The third blow stuns.
    Stun,
    /// Now and then a second blow follows by itself.
    Echo,
    /// Who falls heals everybody near.
    Radiance,
    /// Stronger the more you are hurt.
    Wrath,
    /// Stronger against whoever is nearly done.
    Execute,
    /// The third blow throws them up.
    Launch,
    /// The third blow makes you hard to hurt.
    Guard,
    /// The third blow roots them to the ground.
    Root,
    /// The fallen leave emeralds.
    Fortune,
    /// The third blow shakes the ground.
    Tremor,
    /// (Bows) So many arrows side by side.
    Fan(u8),
    /// (Bows) So many shots of one pull.
    Rapid(u8),
    /// (Bows) It bursts where it hits.
    Burst,
}

pub struct Famous {
    pub id: &'static str,
    pub name: &'static str,
    /// The kind it is, of `KINDS` or `BOWS`.
    pub kind: &'static str,
    pub perk: Perk,
    pub about: &'static str,
    pub said: &'static str,
}

macro_rules! famous {
    ($($id:literal $kind:literal $name:literal, $perk:expr, $about:literal, $said:literal;)*) => {
        &[$(Famous { id: $id, name: $name, kind: $kind, perk: $perk, about: $about, said: $said }),*]
    };
}

#[rustfmt::skip]
pub static FAMOUS: &[Famous] = famous! {
    "moonfang" "dagger" "Moonfang", Perk::Backstab(2.4), "Backstabs deal more than double damage.", "Only sharp when no one's looking.";
    "adderkiss" "dagger" "Adderkiss", Perk::Venom, "Poisons enemies on hit.", "One scratch is enough.";
    "last_harvest" "sickle" "Last Harvest", Perk::Leech(0.15), "Restores health from damage dealt.", "Reaps more than grain.";
    "rimehook" "sickle" "Rimehook", Perk::Frost, "Chills and slows enemies on hit.", "Cut from a frozen lake that never thawed.";
    "windcutter" "katana" "Windcutter", Perk::Swift, "Grants a burst of speed on hit.", "You hear the wind only after it passes.";
    "crimson_dusk" "katana" "Crimson Dusk", Perk::Wrath, "Deals more damage the lower your health.", "Its first owner never sheathed it twice.";
    "kingsgrave" "claymore" "Kingsgrave", Perk::Execute, "Deals heavy bonus damage to low-health targets.", "Three crowns, one edge.";
    "cinderbrand" "claymore" "Cinderbrand", Perk::Fire, "Ignites enemies on hit.", "Held together by glowing slag.";
    "winters_needle" "rapier" "Winter's Needle", Perk::Frost, "Chills and slows enemies on hit.", "Forged in the dead of winter.";
    "duelists_regret" "rapier" "Duelist's Regret", Perk::Echo, "Chance to trigger a follow-up strike.", "He always had to have the last word.";
    "saltbite" "cutlass" "Saltbite", Perk::Launch, "Third combo hit launches enemies upward.", "The sea never lets go for long.";
    "captains_share" "cutlass" "Captain's Share", Perk::Fortune, "Slain enemies have a chance to drop emeralds.", "Half for the captain. The other half, too.";
    "stormtongue" "glaive" "Stormtongue", Perk::Storm, "Third combo hit chains lightning to nearby foes.", "Speaks once, and loudly.";
    "leaf_fall" "glaive" "Leaf Fall", Perk::Swift, "Grants a burst of speed on hit.", "Light as autumn wind.";
    "gatewarden" "halberd" "Gatewarden", Perk::Guard, "Third combo hit grants temporary Resistance.", "The gate outlasted the walls.";
    "skypiercer" "halberd" "Skypiercer", Perk::Launch, "Third combo hit launches enemies upward.", "Punched a hole straight through the clouds.";
    "old_oak" "battlestaff" "Old Oak's Patience", Perk::Root, "Third combo hit roots enemies in place.", "Still sprouts leaves in spring.";
    "monsoon_pole" "battlestaff" "Monsoon Pole", Perk::Storm, "Third combo hit chains lightning to nearby foes.", "Smells like coming rain.";
    "red_thunder" "doubleaxe" "Red Thunder", Perk::Storm, "Third combo hit chains lightning to nearby foes.", "Flash and thunder at the same instant.";
    "hearthsplitter" "doubleaxe" "Hearthsplitter", Perk::Fire, "Ignites enemies on hit.", "Cut from a bitterly cold winter.";
    "worldtamer" "greathammer" "Worldtamer", Perk::Tremor, "Third combo hit sends out a massive shockwave.", "Even the mountain gave way.";
    "anvil_of_the_deep" "greathammer" "Anvil of the Deep", Perk::Void, "Third combo hit pulls nearby enemies inward.", "Heavy enough to bend what's around it.";
    "widows_bell" "flail" "Widow's Bell", Perk::Stun, "Third combo hit stuns enemies for longer.", "Tolls for whoever stands in front.";
    "sunken_star" "flail" "Sunken Star", Perk::Radiance, "Kills heal you and nearby allies.", "Fell into the sea and kept on burning.";
    "badgers_grudge" "claws" "Badger's Grudge", Perk::Wrath, "Deals more damage the lower your health.", "Don't reach into the burrow.";
    "stormtalons" "claws" "Stormtalons", Perk::Storm, "Third combo hit chains lightning to nearby foes.", "From a bird as big as the storm.";
    "pale_gardener" "scythe" "Pale Gardener", Perk::Leech(0.12), "Restores health from damage dealt.", "Prunes what outstays its welcome.";
    "nightmower" "scythe" "Nightmower", Perk::Void, "Third combo hit pulls nearby enemies inward.", "Reaps the dark itself.";
    "viperlash" "whip" "Viperlash", Perk::Venom, "Poisons enemies on hit.", "Coiled and waiting to strike.";
    "emberlash" "whip" "Emberlash", Perk::Fire, "Ignites enemies on hit.", "Don't wrap it around your arm.";
    "farewell" "longbow" "Farewell", Perk::Execute, "Deals heavy bonus damage to low-health targets.", "A parting shot from far away.";
    "frostwhistle" "longbow" "Frostwhistle", Perk::Frost, "Arrows chill and slow targets on hit.", "Two notes: the string, and the ice.";
    "swarmcaller" "shortbow" "Swarmcaller", Perk::Fan(5), "Fires a fan of 5 arrows at once.", "Five arrows, five different minds.";
    "sparrow" "shortbow" "Sparrow", Perk::Swift, "Grants a burst of speed on hit.", "Small, quick, and gone.";
    "hailmaker" "repeater" "Hailmaker", Perk::Rapid(6), "Fires a 6-bolt chilling burst.", "The forecast was wrong.";
    "thunderbox" "repeater" "Thunderbox", Perk::Burst, "Fires explosive bolts.", "Do not open. Do not drop.";
};

/// What an item of ours is.
#[derive(Clone, Copy)]
pub struct Arm {
    pub kind: &'static Kind,
    /// Among `KINDS`.
    pub number: usize,
    pub famous: Option<&'static Famous>,
    /// What one blow does.
    pub damage: f32,
}

#[derive(Clone, Copy)]
pub struct Bow {
    pub kind: &'static BowKind,
    pub famous: Option<&'static Famous>,
}

fn own(id: &str) -> Option<&str> {
    id.strip_prefix(ID)?.strip_prefix(':')
}

pub fn famous(name: &str) -> Option<&'static Famous> {
    FAMOUS.iter().find(|f| f.id == name)
}

/// The melee weapon an item's id stands for.
pub fn arm(id: &str) -> Option<Arm> {
    let name = own(id)?;
    let (kind, famous, more) = match famous(name) {
        Some(f) => (f.kind, Some(f), 3.0),
        None => {
            let (tier, kind) = name.split_once('_')?;
            (kind, None, TIERS.iter().find(|t| t.id == tier)?.more)
        }
    };
    let number = KINDS.iter().position(|k| k.id == kind)?;
    Some(Arm { kind: &KINDS[number], number, famous, damage: KINDS[number].damage + more })
}

pub fn bow(id: &str) -> Option<Bow> {
    let name = own(id)?;
    let famous = famous(name);
    let kind = famous.map_or(name, |f| f.kind);
    Some(Bow { kind: BOWS.iter().find(|b| b.id == kind)?, famous })
}

/// Every item, in the order it is shown.
pub fn names() -> Vec<String> {
    let mut all = Vec::new();
    for k in KINDS {
        all.extend(TIERS.iter().map(|t| format!("{}_{}", t.id, k.id)));
        all.extend(FAMOUS.iter().filter(|f| f.kind == k.id).map(|f| f.id.to_string()));
    }
    for b in BOWS {
        all.push(b.id.to_string());
        all.extend(FAMOUS.iter().filter(|f| f.kind == b.id).map(|f| f.id.to_string()));
    }
    all
}

/// The lines under an item's name.
pub fn lore(id: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let known = |f: Option<&'static Famous>, lines: &mut Vec<String>| {
        if let Some(f) = f {
            lines.push(format!("§6{}", f.about));
        }
    };
    if let Some(a) = arm(id) {
        lines.push(format!("§8{}", a.kind.name));
        known(a.famous, &mut lines);
        lines.push(format!("§7{}", a.kind.about));
        lines.push(format!("§9{}", a.kind.special.about()));
        lines.extend(a.famous.map(|f| format!("§8§o{}", f.said)));
    } else if let Some(b) = bow(id) {
        lines.push(format!("§8{}", b.kind.name));
        known(b.famous, &mut lines);
        lines.push(format!("§7{}", b.kind.about));
        lines.extend(b.famous.map(|f| format!("§8§o{}", f.said)));
    }
    lines
}

/// What an item of ours is called.
pub fn title(name: &str) -> String {
    let id = format!("{ID}:{name}");
    match (arm(&id), bow(&id)) {
        (Some(Arm { famous: Some(f), .. }), _) | (_, Some(Bow { famous: Some(f), .. })) => f.name.into(),
        (Some(a), _) => TIERS.iter().find(|t| name.starts_with(t.id)).map_or(a.kind.name.into(), |t| format!("{} {}", t.name, a.kind.name)),
        (_, Some(b)) => b.kind.name.into(),
        _ => name.into(),
    }
}

/// An item as players find it, with its lines.
pub fn stack(name: &str) -> ItemStack {
    let id = format!("{ID}:{name}");
    lore(&id).iter().fold(ItemStack::new(&id, 1), |s, l| s.lore(l))
}

fn blade(name: &str, title: &str, k: &Kind, tier: ToolTier, more: f32, uses: u16) -> CustomItem {
    let (size, grip, lean) = k.hold;
    CustomItem::new(name, title, art(name))
        .tool(ToolSpec::new(k.tool, tier).attack_damage(k.damage + more).attack_speed(k.speed).durability(uses).swing(k.swing.0, k.swing.1))
        .size_in_hand(size)
        .grip(grip)
        .lean(lean)
}

pub fn items() -> Vec<CustomItem> {
    let mut all = Vec::new();
    for name in names() {
        let id = format!("{ID}:{name}");
        if let Some(a) = arm(&id) {
            all.push(match a.famous {
                Some(f) => blade(&name, f.name, a.kind, ToolTier::Netherite, 3.0, 2600),
                None => {
                    let Some(t) = TIERS.iter().find(|t| name.starts_with(t.id)) else { continue };
                    blade(&name, &format!("{} {}", t.name, a.kind.name), a.kind, t.tier, t.more, t.uses)
                }
            });
        } else if let Some(b) = bow(&id) {
            let drawn = |n: u32| art(&format!("{name}_{n}"));
            let held = HeldSpec::new(b.kind.pose)
                .speed(b.kind.walk)
                .stage(0, drawn(1))
                .stage(b.kind.draw / 2, drawn(2))
                .stage(b.kind.draw - 1, drawn(3))
                .durability(if b.famous.is_some() { 1200 } else { b.kind.uses });
            let title = b.famous.map_or(b.kind.name, |f| f.name);
            all.push(CustomItem::new(&name, title, art(&name)).held(held).enchanting("minecraft:bow", if b.famous.is_some() { 15 } else { 1 }).repaired_by(&["minecraft:iron_ingot", "minecraft:string"]));
        }
    }
    all
}

pub fn recipes() -> Vec<CustomRecipe> {
    let mut all = Vec::new();
    for k in KINDS {
        for t in &TIERS[..2] {
            let name = format!("{}_{}", t.id, k.id);
            all.push(shaped(&name, k.recipe, t.metal));
        }
        let name = format!("netherite_{}", k.id);
        all.push(
            CustomRecipe::smithing(&name, Some("minecraft:netherite_upgrade_smithing_template"), &format!("{ID}:diamond_{}", k.id), Some("minecraft:netherite_ingot")).makes(&format!("{ID}:{name}"), 1),
        );
    }
    for b in BOWS {
        all.push(shaped(b.id, b.recipe, "minecraft:iron_ingot"));
    }
    all
}

fn shaped(name: &str, pattern: &[&str], metal: &str) -> CustomRecipe {
    let mut r = CustomRecipe::shaped(name, pattern);
    let things = [
        ('M', metal),
        ('I', metal),
        ('S', "minecraft:stick"),
        ('L', "minecraft:leather"),
        ('C', "minecraft:iron_chain"),
        ('T', "minecraft:string"),
        ('X', "minecraft:crossbow"),
        ('R', "minecraft:redstone"),
    ];
    for (ch, item) in things {
        if pattern.iter().any(|row| row.contains(ch)) {
            r = r.key(ch, item);
        }
    }
    r.makes(&format!("{ID}:{name}"), 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::ART;
    use std::collections::HashSet;

    #[test]
    fn everything_has_its_picture_and_its_words() {
        let items = items();
        assert_eq!(items.len(), names().len());
        assert_eq!(items.len(), 15 * 3 + 3 + 36);
        for i in &items {
            assert!(!i.texture.is_empty(), "{}", i.name);
            let id = format!("{ID}:{}", i.name);
            assert!(arm(&id).is_some() != bow(&id).is_some(), "{id}");
            assert!(lore(&id).len() >= 2);
        }
        // Nor is there a picture of nothing.
        let known: HashSet<String> = names().into_iter().collect();
        for (name, _) in ART {
            let plain = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
            assert!(known.contains(*name) || known.contains(plain), "{name}");
        }
    }

    #[test]
    fn every_kind_has_its_moves_and_two_famous_ones() {
        let moves = concat!(include_str!("../assets/moves.animation.json"), include_str!("../assets/body.animation.json"));
        for k in KINDS {
            for n in ["1", "2", "3", "x"] {
                assert!(moves.contains(&format!("animation.armsmaster.{}_{n}\"", k.id)), "{} {n}", k.id);
            }
            assert_eq!(FAMOUS.iter().filter(|f| f.kind == k.id).count(), 2, "{}", k.id);
            assert!(k.stance.is_none_or(|s| moves.contains(&format!(".{s}\""))));
        }
        assert!(BOWS.iter().all(|b| FAMOUS.iter().filter(|f| f.kind == b.id).count() == 2));
    }

    #[test]
    fn no_two_recipes_look_the_same() {
        let seen: HashSet<&[&str]> = KINDS.iter().map(|k| k.recipe).chain(BOWS.iter().map(|b| b.recipe)).collect();
        assert_eq!(seen.len(), KINDS.len() + BOWS.len());
        assert_eq!(recipes().len(), 15 * 3 + 3);
    }

    #[test]
    fn no_kind_is_far_ahead_of_the_others() {
        for k in KINDS {
            let each_second = k.damage * k.speed;
            assert!((7.0..=14.5).contains(&each_second), "{}: {each_second}", k.id);
        }
    }
}
