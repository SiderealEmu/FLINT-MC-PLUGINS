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
            Special::Dash => "Use: dash ahead and cut through everything.",
            Special::Whirl(_) => "Use: whirl round and strike everything near.",
            Special::Flurry => "Use: a storm of quick thrusts.",
            Special::Slam => "Use: leap up and slam the ground.",
            Special::Thrust => "Use: a long thrust that throws back a whole line.",
            Special::Twirl => "Use: turn blows and arrows away, and push foes back.",
            Special::Reap => "Use: drag everything close, and heal by what you strike.",
            Special::Yank => "Use: pull whoever you look at to you.",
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
    kind!("dagger", "Dagger", "Quick. Strikes from behind go deep.", Sword, 4.0, 2.8, (1.0, 0.2, 10.0), reach 2.6, arc 60.0, share 0.4, push 0.1,
        Special::Dash, 80, None, (WHACK, 5), &["M", "S"]),
    kind!("sickle", "Sickle", "Quick and round.", Sword, 5.0, 2.1, (1.2, 0.2, 10.0), reach 2.9, arc 100.0, share 0.5, push 0.15,
        Special::Whirl(1), 100, None, (WHACK, 6), &["MM", " M", "S "]),
    kind!("katana", "Katana", "Swift cuts from both hands.", Sword, 6.5, 1.8, (1.6, 0.14, 5.0), reach 3.4, arc 110.0, share 0.5, push 0.2,
        Special::Dash, 110, None, (WHACK, 7), &["  M", " M ", "S  "]),
    kind!("claymore", "Claymore", "Slow, long and wide.", Sword, 10.5, 0.95, (2.0, 0.14, 0.0), reach 3.9, arc 150.0, share 0.75, push 0.45,
        Special::Whirl(2), 160, SHOULDER, (WHACK, 13), &[" M ", "MMM", " S "]),
    kind!("rapier", "Rapier", "Thrusts that go through more than one.", Sword, 5.5, 2.2, (1.6, 0.15, 60.0), reach 4.0, arc 22.0, share 0.8, push 0.1,
        Special::Flurry, 110, None, (STAB, 7), &["  M", "LM ", "SL "]),
    kind!("cutlass", "Cutlass", "Made for a crowd on a small deck.", Sword, 6.5, 1.7, (1.4, 0.17, 5.0), reach 3.1, arc 120.0, share 0.6, push 0.2,
        Special::Flurry, 100, None, (WHACK, 7), &[" MM", " M ", "SL "]),
    kind!("glaive", "Glaive", "A blade on a pole, for wide circles.", Sword, 7.5, 1.25, (2.4, 0.36, 12.0), reach 4.4, arc 140.0, share 0.65, push 0.3,
        Special::Whirl(2), 150, POLE, (WHACK, 11), &[" MM", " SM", "S  "]),
    kind!("halberd", "Halberd", "Keeps them at a distance, a whole line of them.", Axe, 9.0, 1.05, (2.7, 0.34, 62.0), reach 5.0, arc 26.0, share 0.8, push 0.5,
        Special::Thrust, 130, SPEAR, (STAB, 12), &["MMM", " SM", "S  "]),
    kind!("battlestaff", "Battlestaff", "Quick on both sides, and pushes hard.", Sword, 5.5, 1.9, (2.1, 0.45, 8.0), reach 3.8, arc 130.0, share 0.6, push 0.75,
        Special::Twirl, 180, POLE, (WHACK, 8), &["  M", " S ", "M  "]),
    kind!("doubleaxe", "Double Axe", "Heavy on both edges. Breaks shields.", Axe, 11.5, 0.85, (2.1, 0.2, 0.0), reach 3.5, arc 140.0, share 0.7, push 0.4,
        Special::Whirl(2), 170, SHOULDER, (WHACK, 13), &["MMM", "MSM", " S "]),
    kind!("greathammer", "Great Hammer", "The heaviest there is. The third blow shakes the ground.", Axe, 13.5, 0.7, (2.2, 0.18, 0.0), reach 3.4, arc 90.0, share 0.8, push 0.7,
        Special::Slam, 200, SHOULDER, (WHACK, 16), &["MMM", "MMM", " S "]),
    kind!("flail", "Flail", "Swings far. The third blow stuns.", Axe, 8.5, 1.15, (1.7, 0.18, 0.0), reach 3.9, arc 90.0, share 0.6, push 0.35,
        Special::Whirl(2), 150, None, (WHACK, 11), &[" CM", " SC", "S  "]),
    kind!("claws", "Claws", "The quickest there are, up close.", Sword, 3.5, 3.6, (1.0, 0.2, 65.0), reach 2.5, arc 70.0, share 0.5, push 0.05,
        Special::Flurry, 90, None, (STAB, 5), &["MMM", "LLL"]),
    kind!("scythe", "Scythe", "The widest cut of all.", Sword, 8.5, 1.0, (2.6, 0.3, 0.0), reach 4.2, arc 180.0, share 0.8, push 0.15,
        Special::Reap, 180, POLE, (WHACK, 13), &["MMM", "  S", " S "]),
    kind!("whip", "Whip", "Reaches where nothing else does.", Sword, 5.0, 1.5, (2.0, 0.16, 30.0), reach 6.0, arc 24.0, share 0.7, push 0.0,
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
    BowKind { id: "longbow", name: "Longbow", about: "Slow to draw. Its arrows fly far and hit hard.", pose: HeldPose::Bow, draw: 32, damage: 13.0, speed: 4.2, walk: 0.15, uses: 620, shots: (1, 0), recipe: &[" ST", "I T", " ST"] },
    BowKind { id: "shortbow", name: "Shortbow", about: "Drawn in no time, also on the run.", pose: HeldPose::Bow, draw: 9, damage: 5.0, speed: 2.6, walk: 0.75, uses: 520, shots: (1, 0), recipe: &["ST", "LT", "ST"] },
    BowKind { id: "repeater", name: "Repeater", about: "Pull it once, and three bolts follow each other.", pose: HeldPose::Crossbow, draw: 26, damage: 6.5, speed: 3.2, walk: 0.35, uses: 560, shots: (3, 10), recipe: &["IRI", "TXT", " S "] },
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
    "moonfang" "dagger" "Moonfang", Perk::Backstab(2.4), "Strikes from behind do more than twice as much.", "It is only sharp when nobody looks.";
    "adderkiss" "dagger" "Adderkiss", Perk::Venom, "Poisons whom it strikes.", "One is enough.";
    "last_harvest" "sickle" "Last Harvest", Perk::Leech(0.15), "Gives you back some of what it takes.", "The field was never meant to be reaped.";
    "rimehook" "sickle" "Rimehook", Perk::Frost, "Slows whom it strikes.", "Cut from a lake that never thawed.";
    "windcutter" "katana" "Windcutter", Perk::Swift, "Every blow makes you faster.", "You hear it after it was there.";
    "crimson_dusk" "katana" "Crimson Dusk", Perk::Wrath, "Stronger the more you are hurt.", "Its owner never sheathed it twice.";
    "kingsgrave" "claymore" "Kingsgrave", Perk::Execute, "Much stronger against the nearly beaten.", "Three crowns, one edge.";
    "cinderbrand" "claymore" "Cinderbrand", Perk::Fire, "Sets alight whom it strikes.", "The cracks are what it is made of.";
    "winters_needle" "rapier" "Winter's Needle", Perk::Frost, "Slows whom it strikes.", "Sewn through the longest night.";
    "duelists_regret" "rapier" "Duelist's Regret", Perk::Echo, "Now and then a second thrust follows by itself.", "He always had to have the last word.";
    "saltbite" "cutlass" "Saltbite", Perk::Launch, "Its third blow throws foes up.", "The sea never lets go for long.";
    "captains_share" "cutlass" "Captain's Share", Perk::Fortune, "The fallen leave emeralds.", "Half for the captain. The other half, too.";
    "stormtongue" "glaive" "Stormtongue", Perk::Storm, "Its third blow leaps on as lightning.", "It speaks once, and loudly.";
    "leaf_fall" "glaive" "Leaf Fall", Perk::Swift, "Every blow makes you faster.", "One turn for every autumn.";
    "gatewarden" "halberd" "Gatewarden", Perk::Guard, "Its third blow makes you hard to hurt.", "The gate fell long after the walls.";
    "skypiercer" "halberd" "Skypiercer", Perk::Launch, "Its third blow throws foes up.", "There was a hole in the clouds for a week.";
    "old_oak" "battlestaff" "Old Oak's Patience", Perk::Root, "Its third blow roots foes to the ground.", "It still grows, in spring.";
    "monsoon_pole" "battlestaff" "Monsoon Pole", Perk::Storm, "Its third blow leaps on as lightning.", "Smells of rain.";
    "red_thunder" "doubleaxe" "Red Thunder", Perk::Storm, "Its third blow leaps on as lightning.", "Count the seconds. There are none.";
    "hearthsplitter" "doubleaxe" "Hearthsplitter", Perk::Fire, "Sets alight whom it strikes.", "It was a very cold winter.";
    "worldtamer" "greathammer" "Worldtamer", Perk::Tremor, "Its third blow shakes the ground far around.", "The mountain said no. Once.";
    "anvil_of_the_deep" "greathammer" "Anvil of the Deep", Perk::Void, "Its third blow pulls everything together.", "Everything falls towards it, a little.";
    "widows_bell" "flail" "Widow's Bell", Perk::Stun, "Its third blow stuns for longer.", "It tolls for whoever is in front.";
    "sunken_star" "flail" "Sunken Star", Perk::Radiance, "Whoever falls to it heals all of you.", "It fell into the sea and went on shining.";
    "badgers_grudge" "claws" "Badger's Grudge", Perk::Wrath, "Stronger the more you are hurt.", "Do not reach into the hole.";
    "stormtalons" "claws" "Stormtalons", Perk::Storm, "Its third blow leaps on as lightning.", "The bird was as large as the storm.";
    "pale_gardener" "scythe" "Pale Gardener", Perk::Leech(0.12), "Gives you back some of what it takes.", "The roses came up by themselves.";
    "nightmower" "scythe" "Nightmower", Perk::Void, "Its third blow pulls everything together.", "It leaves no stars standing.";
    "viperlash" "whip" "Viperlash", Perk::Venom, "Poisons whom it strikes.", "It was asleep when they made it.";
    "emberlash" "whip" "Emberlash", Perk::Fire, "Sets alight whom it strikes.", "Do not coil it round your arm.";
    "farewell" "longbow" "Farewell", Perk::Execute, "Much stronger against the nearly beaten.", "Seen from very far away.";
    "frostwhistle" "longbow" "Frostwhistle", Perk::Frost, "Its arrows slow whom they hit.", "Two notes: the string, and the ice.";
    "swarmcaller" "shortbow" "Swarmcaller", Perk::Fan(5), "Five arrows for one.", "They fly out and never quite agree.";
    "sparrow" "shortbow" "Sparrow", Perk::Swift, "Every hit makes you faster.", "Small, brown, and gone.";
    "hailmaker" "repeater" "Hailmaker", Perk::Rapid(6), "Six bolts from one pull, and cold ones.", "The forecast was wrong.";
    "thunderbox" "repeater" "Thunderbox", Perk::Burst, "Its bolts burst where they hit.", "Not to be opened. Not to be dropped.";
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
