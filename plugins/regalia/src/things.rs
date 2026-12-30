//! Everything there is to learn, in four circles, and the items and recipes that go with it.

use crate::ID;
use crate::art::art;
use flint_plugin::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Set {
    Roamer,
    Briar,
    Shade,
    Gale,
    Aegis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Charm {
    Knot,
    Coal,
    Seal,
    Ironwood,
    Bloodroot,
    Whisker,
    Claw,
    Anchor,
    Knuckle,
    Heartwood,
    Feather,
    Lens,
    Phoenix,
    Idol,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spell {
    Spark,
    Mend,
    Bloom,
    Lift,
    Hush,
    Scatter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Set(Set),
    Charm(Charm),
    /// The staff, which knows its first spell already.
    Staff,
    Spell(Spell),
    /// A satchel with so many rows.
    Satchel(u8),
}

/// Something to learn.
pub struct Thing {
    /// Also its item's name, except for sets (four items) and spells (none).
    pub id: &'static str,
    pub name: &'static str,
    /// 1 to 4.
    pub circle: u8,
    /// What learning it takes.
    pub levels: i32,
    pub kind: Kind,
    pub about: &'static str,
}

/// The essences: id, name, and where they come from.
pub const ESSENCES: [(&str, &str, &str); 6] = [
    ("wild", "Wild Essence", "monsters above ground"),
    ("stone", "Stone Essence", "monsters in caves, below y 45"),
    ("tide", "Tide Essence", "monsters in the water"),
    ("gale", "Gale Essence", "monsters above y 110, phantoms and breezes"),
    ("ember", "Ember Essence", "monsters in the Nether"),
    ("void", "Void Essence", "monsters in the End"),
];

const fn thing(id: &'static str, name: &'static str, circle: u8, levels: i32, kind: Kind, about: &'static str) -> Thing {
    Thing { id, name, circle, levels, kind, about }
}

pub static THINGS: [Thing; 27] = [
    thing("roamer", "Roamer's Set", 1, 5, Kind::Set(Set::Roamer), "The whole set: you walk faster and get hungry only half as often."),
    thing("gatherers_knot", "Gatherer's Knot", 1, 3, Kind::Charm(Charm::Knot), "Items on the ground come to you from seven blocks away. Sneak to leave them."),
    thing("kindled_coal", "Kindled Coal", 1, 3, Kind::Charm(Charm::Coal), "You burn a third as long, and you never freeze."),
    thing("scholars_seal", "Scholar's Seal", 1, 4, Kind::Charm(Charm::Seal), "A quarter more experience from every orb."),
    thing("ironwood_ring", "Ironwood Ring", 1, 4, Kind::Charm(Charm::Ironwood), "Your tools and armor last half as long again."),
    thing("runestaff", "Runestaff", 1, 5, Kind::Staff, "Use it to cast, sneak and use it to turn to the next spell. Its first spell is Spark, a bolt of light."),
    thing("briar", "Briar Set", 2, 10, Kind::Set(Set::Briar), "The whole set: who strikes you is pricked, and under the open sky by day you heal."),
    thing("bloodroot", "Bloodroot", 2, 8, Kind::Charm(Charm::Bloodroot), "Every monster you slay heals you by a heart."),
    thing("cats_whisker", "Cat's Whisker", 2, 8, Kind::Charm(Charm::Whisker), "Creepers and phantoms leave you alone."),
    thing("moles_claw", "Mole's Claw", 2, 8, Kind::Charm(Charm::Claw), "You dig faster below y 45."),
    thing("anchor_stone", "Anchor Stone", 2, 8, Kind::Charm(Charm::Anchor), "No blow pushes you back."),
    thing("mend", "Mend", 2, 8, Kind::Spell(Spell::Mend), "Heals you and the players beside you by three hearts."),
    thing("bloom", "Bloom", 2, 8, Kind::Spell(Spell::Bloom), "Crops and saplings around the place you look at grow."),
    thing("satchel", "Satchel", 2, 10, Kind::Satchel(3), "Use it to open it: 27 slots that go where you go. They are yours, so you find the same things in any satchel you open."),
    thing("shade", "Shade Set", 3, 18, Kind::Set(Set::Shade), "The whole set: while you sneak, monsters lose sight of you, and your first blow out of the shade does twice the harm."),
    thing("gale", "Gale Set", 3, 18, Kind::Set(Set::Gale), "The whole set: press jump again in the air for a second jump. Until you have used it, falls do not hurt."),
    thing("giants_knuckle", "Giant's Knuckle", 3, 15, Kind::Charm(Charm::Knuckle), "Your blows do 40% more while you have less than half your health."),
    thing("heartwood", "Heartwood", 3, 15, Kind::Charm(Charm::Heartwood), "Three more hearts."),
    thing("windward_feather", "Windward Feather", 3, 15, Kind::Charm(Charm::Feather), "Two in five arrows and other shots go past you."),
    thing("moon_lens", "Moon Lens", 3, 15, Kind::Charm(Charm::Lens), "Monsters that hunt you show on the bar above your hotbar."),
    thing("lift", "Lift", 3, 12, Kind::Spell(Spell::Lift), "The monster you look at floats up, and falls."),
    thing("hush", "Hush", 3, 12, Kind::Spell(Spell::Hush), "For ten seconds no monster notices you."),
    thing("aegis", "Aegis Set", 4, 30, Kind::Set(Set::Aegis), "The whole set: two more hearts, and a ward that swallows a whole blow. It is back after 15 seconds."),
    thing("phoenix_ash", "Phoenix Ash", 4, 30, Kind::Charm(Charm::Phoenix), "What would kill you leaves you with four hearts instead. Then it cools for 20 minutes."),
    thing("thunder_idol", "Thunder Idol", 4, 25, Kind::Charm(Charm::Idol), "Whoever strikes you is thrown back, with everything around you. Once in eight seconds."),
    thing("scatter", "Scatter", 4, 25, Kind::Spell(Spell::Scatter), "All monsters around you are somewhere else, a dozen blocks away."),
    thing("great_satchel", "Bottomless Satchel", 4, 25, Kind::Satchel(6), "Your satchel with 54 slots. What was in the small one is in this one too."),
];

pub const PIECES: [(&str, &str, ArmourPiece); 4] =
    [("helmet", "Hood", ArmourPiece::Helmet), ("chestplate", "Coat", ArmourPiece::Chestplate), ("leggings", "Leggings", ArmourPiece::Leggings), ("boots", "Boots", ArmourPiece::Boots)];

/// How a set is made and what it is worth.
pub struct Make {
    pub set: Set,
    pub essence: &'static str,
    pub material: &'static str,
    /// The game's armour it is made of: `iron` for `iron_helmet`.
    pub base: &'static str,
    look: ArmourLook,
    protection: [u8; 4],
    toughness: f32,
    hits: [u16; 4],
}

pub static MAKES: [Make; 5] = [
    Make { set: Set::Roamer, essence: "wild", material: "leather", base: "leather", look: ArmourLook::Chainmail, protection: [2, 4, 3, 2], toughness: 0.0, hits: [165, 240, 225, 195] },
    Make { set: Set::Briar, essence: "wild", material: "sweet_berries", base: "iron", look: ArmourLook::Iron, protection: [2, 6, 5, 2], toughness: 0.5, hits: [240, 350, 330, 285] },
    Make { set: Set::Shade, essence: "ember", material: "ink_sac", base: "iron", look: ArmourLook::Iron, protection: [3, 6, 5, 2], toughness: 1.0, hits: [300, 430, 405, 350] },
    Make { set: Set::Gale, essence: "gale", material: "feather", base: "golden", look: ArmourLook::Gold, protection: [3, 7, 5, 2], toughness: 1.0, hits: [300, 430, 405, 350] },
    Make { set: Set::Aegis, essence: "void", material: "amethyst_shard", base: "diamond", look: ArmourLook::Diamond, protection: [3, 8, 6, 3], toughness: 3.0, hits: [407, 592, 555, 481] },
];

pub fn make(set: Set) -> &'static Make {
    MAKES.iter().find(|m| m.set == set).expect("every set has its making")
}

/// What a talisman is made of: the essence, what stands in the middle, and what is in the corners.
pub fn heart(c: Charm) -> (&'static str, &'static str, &'static str) {
    match c {
        Charm::Knot => ("wild", "lead", "gold_nugget"),
        Charm::Coal => ("stone", "coal_block", "gold_nugget"),
        Charm::Seal => ("wild", "book", "gold_nugget"),
        Charm::Ironwood => ("stone", "iron_block", "gold_nugget"),
        Charm::Bloodroot => ("ember", "beetroot", "gold_nugget"),
        Charm::Whisker => ("wild", "cod", "gold_nugget"),
        Charm::Claw => ("stone", "iron_pickaxe", "gold_nugget"),
        Charm::Anchor => ("tide", "obsidian", "gold_nugget"),
        Charm::Knuckle => ("ember", "iron_axe", "gold_ingot"),
        Charm::Heartwood => ("wild", "golden_apple", "gold_ingot"),
        Charm::Feather => ("gale", "feather", "gold_ingot"),
        Charm::Lens => ("tide", "spyglass", "gold_ingot"),
        Charm::Phoenix => ("void", "ghast_tear", "gold_ingot"),
        Charm::Idol => ("gale", "lightning_rod", "gold_ingot"),
    }
}

/// The essence a spell takes to learn, and how much of it.
pub fn price(s: Spell) -> Option<(&'static str, u32)> {
    match s {
        Spell::Spark => None,
        Spell::Mend => Some(("wild", 6)),
        Spell::Bloom => Some(("tide", 4)),
        Spell::Lift => Some(("gale", 6)),
        Spell::Hush => Some(("ember", 8)),
        Spell::Scatter => Some(("void", 10)),
    }
}

/// How much focus (of 100) a spell takes, and how long the staff rests after it, in ticks.
pub fn focus(s: Spell) -> (f64, u32) {
    match s {
        Spell::Spark => (12.0, 8),
        Spell::Mend => (45.0, 30),
        Spell::Bloom => (50.0, 20),
        Spell::Lift => (35.0, 20),
        Spell::Hush => (60.0, 30),
        Spell::Scatter => (70.0, 30),
    }
}

pub fn index(id: &str) -> Option<usize> {
    THINGS.iter().position(|t| t.id == id)
}

pub fn of(kind: Kind) -> usize {
    THINGS.iter().position(|t| t.kind == kind).expect("everything can be learnt")
}

/// The spell's place in the list. Spark comes with the staff.
pub fn of_spell(s: Spell) -> usize {
    of(if s == Spell::Spark { Kind::Staff } else { Kind::Spell(s) })
}

pub const SPELLS: [Spell; 6] = [Spell::Spark, Spell::Mend, Spell::Bloom, Spell::Lift, Spell::Hush, Spell::Scatter];

pub fn spell_name(s: Spell) -> &'static str {
    if s == Spell::Spark { "Spark" } else { THINGS[of(Kind::Spell(s))].name }
}

/// What an item of ours needs its owner to have learnt: `regalia:gale_boots` the Gale Set.
/// Nothing for essences and for what is not ours.
pub fn taught_by(item: &str) -> Option<usize> {
    let name = item.strip_prefix("regalia:")?;
    let set = PIECES.iter().find_map(|p| name.strip_suffix(p.0)?.strip_suffix('_'));
    index(set.unwrap_or(name))
}

/// The set a piece of armour belongs to.
pub fn set_of(item: &str) -> Option<Set> {
    match THINGS[taught_by(item)?].kind {
        Kind::Set(s) => Some(s),
        _ => None,
    }
}

pub fn charm_of(item: &str) -> Option<Charm> {
    match THINGS[taught_by(item)?].kind {
        Kind::Charm(c) => Some(c),
        _ => None,
    }
}

/// The items something to learn can be made into.
pub fn items_of(t: &Thing) -> Vec<String> {
    match t.kind {
        Kind::Set(_) => PIECES.iter().map(|p| format!("{ID}:{}_{}", t.id, p.0)).collect(),
        Kind::Spell(_) => Vec::new(),
        _ => vec![format!("{ID}:{}", t.id)],
    }
}

/// The picture that stands for it on the screen.
pub fn icon_item(t: &Thing) -> String {
    match t.kind {
        Kind::Set(_) => format!("{ID}:{}_chestplate", t.id),
        Kind::Spell(_) => format!("{ID}:rune_{}", t.id),
        _ => format!("{ID}:{}", t.id),
    }
}

/// Words cut into lines for a tooltip.
fn lines(text: &str) -> String {
    let mut out = String::new();
    let mut line = 0;
    for word in text.split(' ') {
        if line > 0 && line + word.len() > 38 {
            out.push('\n');
            line = 0;
        } else if line > 0 {
            out.push(' ');
        }
        out.push_str(word);
        line += word.len() + 1;
    }
    out
}

fn rarity(circle: u8) -> Rarity {
    match circle {
        1 => Rarity::Common,
        2 => Rarity::Uncommon,
        3 => Rarity::Rare,
        _ => Rarity::Epic,
    }
}

pub fn items() -> Vec<CustomItem> {
    let mut all: Vec<CustomItem> = Vec::new();
    for (id, name, from) in ESSENCES {
        let id = format!("{id}_essence");
        all.push(CustomItem::new(&id, name, art(&id)).description(&lines(&format!("From {from}."))));
    }
    for t in &THINGS {
        let item = |id: &str, name: &str| CustomItem::new(id, name, art(id)).rarity(rarity(t.circle));
        match t.kind {
            Kind::Set(s) => {
                let m = make(s);
                for (i, (piece, word, armour)) in PIECES.into_iter().enumerate() {
                    let id = format!("{}_{piece}", t.id);
                    let worn = art(&format!("worn_{}{}", t.id, if piece == "leggings" { "_legs" } else { "" }));
                    let spec = ArmourSpec::new(armour, m.look).protection(m.protection[i]).toughness(m.toughness).durability(m.hits[i]).worn(worn);
                    let name = format!("{} {word}", t.name.trim_end_matches(" Set"));
                    all.push(item(&id, &name).armour(spec).repaired_by(&[&format!("{ID}:{}_essence", m.essence)]).description(&lines(t.about)));
                }
            }
            Kind::Charm(_) => all.push(item(t.id, t.name).max_stack(1).description(&lines(&format!("{} Use it to put it into your pouch.", t.about)))),
            Kind::Staff => all.push(item(t.id, t.name).max_stack(1).handheld().size_in_hand(1.2).grip(0.35).description(&lines("Use: cast a spell. Sneak and use: turn to the next one."))),
            // Only for the screen: nobody has one.
            Kind::Spell(_) => all.push(item(&format!("rune_{}", t.id), t.name).max_stack(1).description(&lines(t.about))),
            Kind::Satchel(_) => all.push(item(t.id, t.name).max_stack(1).description(&lines(t.about))),
        }
    }
    all
}

/// The three rows of a recipe and what its letters stand for.
type Shape = (Vec<&'static str>, Vec<(char, String)>);

fn shape(t: &Thing, piece: &str) -> Option<Shape> {
    let own = |e: &str| format!("{ID}:{e}_essence");
    let game = |i: &str| format!("minecraft:{i}");
    Some(match t.kind {
        Kind::Set(s) => {
            let m = make(s);
            (vec![" E ", "MBM", " E "], vec![('E', own(m.essence)), ('M', game(m.material)), ('B', game(&format!("{}_{piece}", m.base)))])
        }
        Kind::Charm(c) => {
            let (e, middle, corner) = heart(c);
            (vec!["CEC", "EME", "CEC"], vec![('E', own(e)), ('M', game(middle)), ('C', game(corner))])
        }
        Kind::Staff => (vec!["  A", " /E", "/  "], vec![('A', game("amethyst_shard")), ('/', game("stick")), ('E', own("wild"))]),
        Kind::Satchel(3) => (vec!["LSL", "EKE", "LLL"], vec![('L', game("leather")), ('S', game("string")), ('E', own("wild")), ('K', game("chest"))]),
        Kind::Satchel(_) => (vec![" E ", "EBE", " K "], vec![('E', own("void")), ('B', format!("{ID}:satchel")), ('K', game("ender_chest"))]),
        Kind::Spell(_) => return None,
    })
}

pub fn recipes() -> Vec<CustomRecipe> {
    let mut all = Vec::new();
    for t in &THINGS {
        for item in items_of(t) {
            let name = item.strip_prefix("regalia:").unwrap_or(&item);
            let piece = name.rsplit('_').next().unwrap_or(name);
            let Some((rows, keys)) = shape(t, piece) else { continue };
            all.push(keys.iter().fold(CustomRecipe::shaped(name, &rows), |r, (c, i)| r.key(*c, i)).makes(&item, 1));
        }
    }
    all
}

/// `minecraft:iron_block` as a player reads it.
fn plain(id: &str) -> String {
    id.split(':').next_back().unwrap_or(id).replace('_', " ")
}

/// What it takes to make one, in words.
pub fn made_of(t: &Thing) -> String {
    match t.kind {
        Kind::Spell(_) => String::new(),
        Kind::Set(s) => {
            let m = make(s);
            format!("Each piece: 2 {} essence, 2 {}, and that piece of {} armor.", m.essence, plain(m.material), if m.base == "golden" { "gold" } else { m.base })
        }
        _ => {
            let (rows, keys) = shape(t, "").expect("all but spells are made");
            let parts: Vec<String> = keys.iter().map(|(c, i)| format!("{} {}", rows.iter().map(|r| r.matches(*c).count()).sum::<usize>(), plain(i))).collect();
            format!("{}.", parts.join(", "))
        }
    }
}

/// Which essences something takes, to say where they come from.
pub fn essence_of(t: &Thing) -> &'static str {
    match t.kind {
        Kind::Set(s) => make(s).essence,
        Kind::Charm(c) => heart(c).0,
        Kind::Spell(s) => price(s).map_or("wild", |p| p.0),
        Kind::Satchel(6) => "void",
        _ => "wild",
    }
}

/// Some lie in the game's own chests, for a start.
pub fn loot(often: f32) -> Vec<LootChange> {
    const CHESTS: &[(&str, &str, f32)] = &[
        ("simple_dungeon", "stone", 0.5),
        ("abandoned_mineshaft", "stone", 0.4),
        ("stronghold_corridor", "stone", 0.5),
        ("desert_pyramid", "wild", 0.4),
        ("jungle_temple", "wild", 0.6),
        ("pillager_outpost", "wild", 0.6),
        ("woodland_mansion", "wild", 0.5),
        ("shipwreck_treasure", "tide", 0.6),
        ("underwater_ruin_big", "tide", 0.6),
        ("buried_treasure", "tide", 1.0),
        ("trial_chambers/reward", "gale", 0.6),
        ("nether_bridge", "ember", 0.5),
        ("bastion_other", "ember", 0.5),
        ("end_city_treasure", "void", 0.5),
    ];
    let own = |table: &str, essence: &str, chance: f32| LootChange::table(&format!("minecraft:chests/{table}")).add(LootPool::new().chance((chance * often).clamp(0.0, 1.0)).item(&format!("{ID}:{essence}_essence"), 1..=4, 1));
    CHESTS.iter().filter(|_| often > 0.0).map(|(t, e, c)| own(t, e, *c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn everything_can_be_found_again() {
        for (i, t) in THINGS.iter().enumerate() {
            assert_eq!(index(t.id), Some(i));
            assert_eq!(of(t.kind), i);
            assert!(items_of(t).iter().all(|item| taught_by(item) == Some(i)), "{}", t.id);
            assert!((1..=4).contains(&t.circle) && t.levels > 0);
        }
        assert_eq!(set_of("regalia:gale_boots"), Some(Set::Gale));
        assert_eq!(set_of("regalia:gale_essence"), None);
        assert_eq!(taught_by("minecraft:iron_boots"), None);
        assert_eq!(charm_of("regalia:moon_lens"), Some(Charm::Lens));
        assert!(THINGS.windows(2).all(|w| w[0].circle <= w[1].circle));
    }

    #[test]
    fn every_item_has_a_picture_and_every_recipe_an_item() {
        let items = items();
        let names: HashSet<_> = items.iter().map(|i| i.name.clone()).collect();
        assert_eq!(names.len(), items.len());
        assert!(items.iter().all(|i| !i.texture.is_empty()), "{:?}", items.iter().filter(|i| i.texture.is_empty()).map(|i| &i.name).collect::<Vec<_>>());
        for t in &THINGS {
            assert!(names.contains(icon_item(t).strip_prefix("regalia:").unwrap()), "{}", t.id);
        }
        let recipes = recipes();
        assert_eq!(recipes.len(), 20 + 14 + 3);
        assert!(recipes.iter().all(|r| names.contains(r.output.strip_prefix("regalia:").unwrap())));
    }

    #[test]
    fn the_making_reads_well() {
        let of = |id: &str| made_of(&THINGS[index(id).unwrap()]);
        assert_eq!(of("gale"), "Each piece: 2 gale essence, 2 feather, and that piece of gold armor.");
        assert_eq!(of("gatherers_knot"), "4 wild essence, 1 lead, 4 gold nugget.");
        assert_eq!(of("satchel"), "5 leather, 1 string, 2 wild essence, 1 chest.");
    }

    #[test]
    fn tooltips_are_narrow() {
        assert!(THINGS.iter().all(|t| lines(t.about).lines().all(|l| l.len() <= 40)));
    }
}
