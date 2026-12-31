//! A mob as its file has it (`mobs/<id>.toml`). Nothing here talks to the server.

use crate::acts::{Step, number};
use flint_plugin::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use toml::{Table, Value};

/// The most letters of a mob's id, and of one with a look of its own (the paths of its files in the
/// Bedrock pack must not be longer than 80 letters).
pub const ID: usize = 24;
pub const LOOK_ID: usize = 11;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Mob {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// What is under it: any of the game's mobs, or one of another plugin's.
    pub kind: String,
    pub health: Option<f64>,
    pub damage: Option<f64>,
    /// Times the usual of its kind.
    pub speed: f64,
    pub size: f64,
    pub armor: Option<f64>,
    /// 0 to 1: how little blows push it.
    pub steady: Option<f64>,
    pub sight: Option<f64>,
    pub attributes: BTreeMap<String, f64>,
    /// Pictures and shapes, by their names in `looks/`.
    pub skin: Option<String>,
    pub slim: bool,
    pub shape: Option<String>,
    pub texture: Option<String>,
    pub animations: Option<String>,
    pub head: Option<String>,
    pub boss: bool,
    pub bar: Bar,
    /// It gets its health back when all have left it. Unless said, bosses do.
    pub recovers: Option<bool>,
    /// It stays when nobody is near. Unless said, bosses do.
    pub stays: Option<bool>,
    pub baby: bool,
    pub glows: bool,
    pub silent: bool,
    pub show_name: bool,
    pub burns: bool,
    /// Whom it fights, in place of whom its kind fights.
    pub fights: Vec<String>,
    pub arrives: String,
    pub falls: String,
    pub experience: Option<u32>,
    /// Whether it also drops what its kind drops.
    pub usual_drops: bool,
    pub gear: Gear,
    pub drops: Vec<Drop>,
    pub phases: Vec<Phase>,
    pub abilities: Vec<Ability>,
    pub spawns: Vec<Spawn>,
}

impl Default for Mob {
    fn default() -> Mob {
        Mob {
            id: String::new(),
            name: String::new(),
            kind: "minecraft:zombie".into(),
            health: None,
            damage: None,
            speed: 1.0,
            size: 1.0,
            armor: None,
            steady: None,
            sight: None,
            attributes: BTreeMap::new(),
            skin: None,
            slim: false,
            shape: None,
            texture: None,
            animations: None,
            head: None,
            boss: false,
            bar: Bar::Red,
            recovers: None,
            stays: None,
            baby: false,
            glows: false,
            silent: false,
            show_name: false,
            burns: false,
            fights: Vec::new(),
            arrives: String::new(),
            falls: String::new(),
            experience: None,
            usual_drops: true,
            gear: Gear::default(),
            drops: Vec::new(),
            phases: Vec::new(),
            abilities: Vec::new(),
            spawns: Vec::new(),
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Bar {
    Pink,
    Blue,
    Red,
    Green,
    Yellow,
    Purple,
    White,
}

pub const BARS: [(&str, Bar); 7] = [("red", Bar::Red), ("purple", Bar::Purple), ("blue", Bar::Blue), ("green", Bar::Green), ("yellow", Bar::Yellow), ("pink", Bar::Pink), ("white", Bar::White)];

impl Bar {
    pub fn colour(self) -> BarColor {
        match self {
            Bar::Pink => BarColor::Pink,
            Bar::Blue => BarColor::Blue,
            Bar::Red => BarColor::Red,
            Bar::Green => BarColor::Green,
            Bar::Yellow => BarColor::Yellow,
            Bar::Purple => BarColor::Purple,
            Bar::White => BarColor::White,
        }
    }
}

/// `"iron_sword"`, or a table with more about it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged, expecting = "an item is its id in quotes, or { item = \"...\", name = \"...\", enchants = { sharpness = 2 } }")]
pub enum Item {
    Id(String),
    More(ItemTable),
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ItemTable {
    pub item: String,
    pub name: Option<String>,
    pub lore: Vec<String>,
    pub enchants: BTreeMap<String, u8>,
    /// Any other data of it, as in commands (SNBT).
    pub components: Option<String>,
}

/// An id with its namespace: the game's own may go without.
pub fn full(id: &str) -> String {
    let id = id.trim();
    if let Some(tag) = id.strip_prefix('#') {
        return format!("#{}", full(tag));
    }
    if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") }
}

impl Item {
    pub fn id(&self) -> String {
        full(match self {
            Item::Id(id) => id,
            Item::More(t) => &t.item,
        })
    }

    pub fn stack(&self, count: u8) -> ItemStack {
        let mut s = ItemStack::new(&self.id(), count.max(1));
        if let Item::More(t) = self {
            if let Some(n) = &t.name {
                s = s.named(n);
            }
            s = t.lore.iter().fold(s, |s, l| s.lore(l));
            s = t.enchants.iter().fold(s, |s, (id, level)| s.enchant(&full(id), *level));
            if let Some(c) = &t.components {
                s = s.components(c);
            }
        }
        s
    }
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Gear {
    pub hand: Option<Item>,
    pub off: Option<Item>,
    pub head: Option<Item>,
    pub chest: Option<Item>,
    pub legs: Option<Item>,
    pub feet: Option<Item>,
    /// How likely each of them is left behind.
    pub chance: f64,
}

pub const SLOTS: [(&str, &str, EquipmentSlot); 6] = [
    ("hand", "Hand", EquipmentSlot::MainHand),
    ("off", "Other hand", EquipmentSlot::OffHand),
    ("head", "Head", EquipmentSlot::Head),
    ("chest", "Chest", EquipmentSlot::Chest),
    ("legs", "Legs", EquipmentSlot::Legs),
    ("feet", "Feet", EquipmentSlot::Feet),
];

impl Gear {
    /// In the order of `SLOTS`.
    pub fn pieces(&self) -> [Option<&Item>; 6] {
        [&self.hand, &self.off, &self.head, &self.chest, &self.legs, &self.feet].map(Option::as_ref)
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Drop {
    pub item: String,
    pub name: Option<String>,
    pub lore: Vec<String>,
    pub enchants: BTreeMap<String, u8>,
    pub components: Option<String>,
    pub min: u8,
    pub max: u8,
    pub chance: f64,
    /// Everybody who hurt it gets one of their own.
    pub each: bool,
}

impl Default for Drop {
    fn default() -> Drop {
        Drop { item: String::new(), name: None, lore: Vec::new(), enchants: BTreeMap::new(), components: None, min: 1, max: 1, chance: 1.0, each: false }
    }
}

impl Drop {
    pub fn stack(&self, count: u8) -> ItemStack {
        let t = ItemTable { item: self.item.clone(), name: self.name.clone(), lore: self.lore.clone(), enchants: self.enchants.clone(), components: self.components.clone() };
        Item::More(t).stack(count)
    }
}

/// From so little health on it is another.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Phase {
    /// In percent of its health.
    pub below: f64,
    pub say: String,
    /// Times what it was at first.
    pub damage: f64,
    pub speed: f64,
    pub size: f64,
    pub bar: Option<Bar>,
}

impl Default for Phase {
    fn default() -> Phase {
        Phase { below: 50.0, say: String::new(), damage: 1.0, speed: 1.0, size: 1.0, bar: None }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Spawn {
    pub instead_of: Vec<String>,
    /// 0 to 1.
    pub chance: f64,
    pub dimension: String,
    /// Ids or tags; none: all.
    pub biomes: Vec<String>,
    /// `day`, `night` or empty.
    pub time: String,
    pub min_y: Option<f64>,
    pub max_y: Option<f64>,
    /// So many blocks from the world's spawn at least.
    pub away: f64,
    /// So many of it near one another at most.
    pub most: usize,
}

impl Default for Spawn {
    fn default() -> Spawn {
        Spawn { instead_of: Vec::new(), chance: 0.01, dimension: "overworld".into(), biomes: Vec::new(), time: String::new(), min_y: None, max_y: None, away: 0.0, most: 2 }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum When {
    /// Again and again in a fight.
    Every,
    /// Its blow hits somebody.
    Hit,
    /// Somebody hurts it.
    Hurt,
    /// One time in its life, as soon as the rest fits.
    Once,
    Spawn,
    Death,
}

pub const WHENS: [(&str, When, &str); 6] = [
    ("every", When::Every, "Again and again in a fight"),
    ("hit", When::Hit, "When its blow hits somebody"),
    ("hurt", When::Hurt, "When somebody hurts it"),
    ("once", When::Once, "One time, once its health is low enough"),
    ("spawn", When::Spawn, "When it comes into the world"),
    ("death", When::Death, "When it dies"),
];

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(try_from = "Table")]
pub struct Ability {
    pub when: When,
    /// Seconds between two times.
    pub every: f64,
    pub chance: f64,
    /// Its health in percent, for it to do this.
    pub below: f64,
    pub above: f64,
    /// How far its target may be, and has to be.
    pub within: f64,
    pub beyond: f64,
    pub steps: Vec<Step>,
}

impl TryFrom<Table> for Ability {
    type Error = String;

    fn try_from(mut t: Table) -> Result<Ability, String> {
        let when = match t.remove("when") {
            None => When::Every,
            Some(w) => WHENS.iter().find(|x| Some(x.0) == w.as_str()).map(|x| x.1).ok_or_else(|| format!("`when` is one of: {}", WHENS.map(|w| w.0).join(", ")))?,
        };
        let then = match t.remove("then") {
            None => Vec::new(),
            Some(Value::Array(a)) => a.into_iter().map(|v| if let Value::Table(t) = v { Step::read(t) } else { Err("`then` is a list of { do = ... }".to_string()) }).collect::<Result<_, _>>()?,
            Some(_) => return Err("`then` is a list: [{ after = 1.0, do = \"...\" }]".into()),
        };
        let mut n = |key: &str, from: f64, to: f64, usual: f64| match t.remove(key) {
            None => Ok(usual),
            Some(v) => number(&v).filter(|n| (from..=to).contains(n)).ok_or_else(|| format!("`{key}` of an ability is a number from {from} to {to}")),
        };
        let every = n("every", 0.0, 3600.0, match when { When::Every => 8.0, When::Hurt => 3.0, _ => 0.0 })?;
        let (chance, below, above) = (n("chance", 0.0, 1.0, 1.0)?, n("below", 0.0, 100.0, 100.0)?, n("above", 0.0, 100.0, 0.0)?);
        let (within, beyond) = (n("within", 1.0, 128.0, 32.0)?, n("beyond", 0.0, 128.0, 0.0)?);
        let first = Step::read(t)?;
        if when == When::Every && every < 0.5 {
            return Err("`every` of an ability is at least 0.5 seconds".into());
        }
        Ok(Ability { when, every, chance, below, above, within, beyond, steps: std::iter::once(first).chain(then).collect() })
    }
}

impl Ability {
    /// Whether its health and the way to its target fit.
    pub fn fits(&self, percent: f64, far: f64) -> bool {
        (self.above..=self.below).contains(&percent) && (self.beyond..=self.within).contains(&far)
    }
}

/// Whether a name will do for a mob.
pub fn good_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= ID && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// The name of a file in `looks/`, and not of one somewhere else.
fn good_file(name: &str) -> bool {
    !name.starts_with('.') && !name.contains(['/', '\\'])
}

impl Mob {
    pub fn read(id: &str, text: &str) -> Result<Mob, String> {
        let mut m: Mob = toml::from_str(text).map_err(|e| {
            let line = e.span().map(|s| text.as_bytes()[..s.start.min(text.len())].iter().filter(|b| **b == b'\n').count() + 1);
            line.map_or_else(|| e.message().to_string(), |l| format!("line {l}: {}", e.message()))
        })?;
        m.id = id.to_string();
        m.kind = full(&m.kind);
        if m.name.trim().is_empty() {
            m.name = title(id);
        }
        m.phases.sort_by(|a, b| b.below.total_cmp(&a.below));
        m.check()?;
        Ok(m)
    }

    fn check(&self) -> Result<(), String> {
        if !good_id(&self.id) {
            return Err(format!("its file's name has to be 1 to {ID} small letters, digits and _"));
        }
        let ranges = [
            ("health", self.health, 1.0, 100_000.0),
            ("damage", self.damage, 0.0, 2048.0),
            ("speed", Some(self.speed), 0.0, 10.0),
            ("size", Some(self.size), 0.1, 16.0),
            ("armor", self.armor, 0.0, 30.0),
            ("steady", self.steady, 0.0, 1.0),
            ("sight", self.sight, 1.0, 128.0),
            ("the gear's chance", Some(self.gear.chance), 0.0, 1.0),
        ];
        for (what, v, from, to) in ranges {
            if v.is_some_and(|v| !(from..=to).contains(&v)) {
                return Err(format!("{what} is a number from {from} to {to}"));
            }
        }
        if self.looks() {
            if self.id.len() > LOOK_ID {
                return Err(format!("a mob with a skin or shape of its own needs a shorter file name, {LOOK_ID} letters at most"));
            }
            if self.skin.is_some() && self.shape.is_some() {
                return Err("it has either a `skin` or a `shape`".into());
            }
            if self.shape.is_some() != self.texture.is_some() {
                return Err("`shape` and `texture` go together".into());
            }
        }
        if let Some(f) = [&self.skin, &self.shape, &self.texture, &self.animations].into_iter().flatten().find(|f| !good_file(f)) {
            return Err(format!("\"{f}\" is not the name of a file in the folder looks"));
        }
        for d in &self.drops {
            if d.item.is_empty() || !(1..=99).contains(&d.max) || d.min > d.max || !(0.0..=1.0).contains(&d.chance) {
                return Err("each of `drops` needs an `item`, a `min` and `max` up to 99, and a `chance` from 0 to 1".into());
            }
        }
        for p in &self.phases {
            if !(1.0..=99.0).contains(&p.below) || [p.damage, p.speed, p.size].iter().any(|n| !(0.1..=10.0).contains(n)) {
                return Err("each of `phases` needs `below` from 1 to 99, and `damage`, `speed` and `size` from 0.1 to 10".into());
            }
        }
        for s in &self.spawns {
            if s.instead_of.is_empty() || !(0.0..=1.0).contains(&s.chance) || !matches!(s.time.as_str(), "" | "day" | "night" | "red") {
                return Err("each of `spawns` needs `instead_of`, a `chance` from 0 to 1, and a `time` that is \"day\", \"night\" or \"red\" if it has one".into());
            }
        }
        if self.abilities.len() > 32 {
            return Err("it can have 32 abilities".into());
        }
        Ok(())
    }

    /// Whether it has a look of its own, which players only get with the server's next start.
    pub fn looks(&self) -> bool {
        self.skin.is_some() || self.shape.is_some()
    }

    pub fn stays(&self) -> bool {
        self.stays.unwrap_or(self.boss)
    }

    pub fn recovers(&self) -> bool {
        self.recovers.unwrap_or(self.boss)
    }

    /// Whether it is after players (as far as one can say of the game's mobs).
    pub fn foe_of_players(&self) -> bool {
        self.fights.is_empty() || self.fights.iter().any(|f| matches!(full(f).as_str(), "minecraft:player" | "minecraft:players"))
    }

    /// How many of the phases it is in with so much of its health.
    pub fn phase(&self, percent: f64) -> usize {
        self.phases.iter().filter(|p| percent <= p.below).count()
    }

    /// What marks one of them, for commands and to know it again: `@e[tag=mobwright.frostking]`.
    pub fn tag(&self) -> String {
        format!("{TAG}{}", self.id)
    }

    /// What it comes into the world with (SNBT).
    pub fn data(&self, stays: bool) -> String {
        let on = |b: bool| if b { "1b" } else { "0b" };
        let mut d = format!("{{Tags:[\"{}\"],CustomName:{},CustomNameVisible:{},IsBaby:{},CanPickUpLoot:0b", self.tag(), quoted(&self.name), on(self.show_name && !self.boss), on(self.baby));
        for (what, is) in [("PersistenceRequired", stays), ("Glowing", self.glows), ("Silent", self.silent)] {
            if is {
                d += &format!(",{what}:1b");
            }
        }
        d + "}"
    }
}

pub const TAG: &str = "mobwright.";

pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "))
}

/// `frost_king` as `Frost King`.
pub fn title(id: &str) -> String {
    let short = id.split(':').next_back().unwrap_or(id);
    short.split('_').map(|w| w[..1.min(w.len())].to_uppercase() + w.get(1..).unwrap_or("")).collect::<Vec<_>>().join(" ")
}

/// A text without its `§` codes.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut letters = text.chars();
    while let Some(c) = letters.next() {
        if c == '§' {
            letters.next();
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_has_to_be_said() {
        let m = Mob::read("frost_king", "").unwrap();
        assert_eq!((m.name.as_str(), m.kind.as_str(), m.stays()), ("Frost King", "minecraft:zombie", false));
        assert_eq!(m.data(false), "{Tags:[\"mobwright.frost_king\"],CustomName:\"Frost King\",CustomNameVisible:0b,IsBaby:0b,CanPickUpLoot:0b}");
    }

    #[test]
    fn a_mistake_is_told_with_its_line() {
        let e = |t: &str| Mob::read("x", t).unwrap_err();
        assert!(e("name = \"A\"\nhelth = 3").starts_with("line 2") && e("name = \"A\"\nhelth = 3").contains("helth"));
        assert!(e("health = 0").contains("health is a number from 1"));
        assert!(e("[[abilities]]\ndo = \"slam\"\nradius = 99").contains("from 2 to 16"));
        assert!(e("[[abilities]]\nwhen = \"evry\"\ndo = \"slam\"").contains("`when` is one of"));
        assert!(e("skin = \"../../secret.png\"").contains("not the name"));
        assert!(e("[gear]\nhand = 3").contains("an item is its id"));
        assert!(Mob::read("a_very_long_name", "skin = \"a.png\"").unwrap_err().contains("shorter"));
        assert!(Mob::read("Bad Name", "").is_err());
    }

    #[test]
    fn abilities_and_what_comes_after_them() {
        let m = Mob::read("x", "[[abilities]]\ndo = \"push\"\nbelow = 50\nthen = [{ after = 1.5, do = \"slam\" }, { do = \"say\", text = \"Ha\" }]").unwrap();
        let a = &m.abilities[0];
        assert_eq!((a.when, a.every, a.steps.len(), a.steps[1].after), (When::Every, 8.0, 3, 1.5));
        assert!(a.fits(50.0, 5.0) && !a.fits(51.0, 5.0) && !a.fits(20.0, 40.0));
    }

    #[test]
    fn phases_come_one_after_the_other() {
        let m = Mob::read("x", "[[phases]]\nbelow = 30\n[[phases]]\nbelow = 60").unwrap();
        assert_eq!([100.0, 60.0, 31.0, 30.0, 1.0].map(|p| m.phase(p)), [0, 1, 1, 2, 2]);
    }

    #[test]
    fn items_with_a_word_or_a_table() {
        let m = Mob::read("x", "[gear]\nhand = \"iron_sword\"\nhead = { item = \"create:goggles\", name = \"Eyes\", enchants = { protection = 2 } }").unwrap();
        assert_eq!(m.gear.hand.as_ref().unwrap().stack(1), ItemStack::new("minecraft:iron_sword", 1));
        assert_eq!(m.gear.head.as_ref().unwrap().stack(1), ItemStack::new("create:goggles", 1).named("Eyes").enchant("minecraft:protection", 2));
    }

    #[test]
    fn names_cannot_break_out_of_their_quotes() {
        assert_eq!(quoted("The \"King\" \\"), "\"The \\\"King\\\" \\\\\"");
        assert_eq!(plain("§b§lFrost §rKing"), "Frost King");
    }

    #[test]
    fn who_fights_monsters_spares_players() {
        assert!(Mob::default().foe_of_players());
        assert!(!Mob::read("x", "fights = [\"#flint:monsters\"]").unwrap().foe_of_players());
        assert!(Mob::read("x", "fights = [\"player\"]").unwrap().foe_of_players());
    }
}
