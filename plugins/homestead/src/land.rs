//! Who has which land, and whom they let do what there.

use flint_plugin::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What somebody may do on another's land. Each has what is before it as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Doors, buttons, beds, benches, trading.
    Use,
    /// What is in chests and machines, and the animals.
    Chests,
    /// Everything but giving the land away.
    Build,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Use, Level::Chests, Level::Build];

    pub fn word(self) -> &'static str {
        match self {
            Level::Use => "use",
            Level::Chests => "chests",
            Level::Build => "build",
        }
    }
    pub fn named(word: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.word() == word)
    }
    pub fn name(self) -> &'static str {
        match self {
            Level::Use => "Visitor",
            Level::Chests => "Helper",
            Level::Build => "Builder",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Level::Use => "Doors, beds and benches",
            Level::Chests => "Chests and animals too",
            Level::Build => "Builds and digs as well",
        }
    }
}

/// So many columns, from one corner to the other, both included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub dimension: Dimension,
    pub west: i32,
    pub north: i32,
    pub east: i32,
    pub south: i32,
}

impl Area {
    /// A circle round it, as Caldera wants places it spares: `<dimension> <x> <z> <radius>`.
    pub fn spare(&self) -> String {
        let (wide, long) = (self.east - self.west + 1, self.south - self.north + 1);
        let radius = ((wide as f64).hypot(long as f64) / 2.0).ceil() as i32 + 1;
        format!("{} {} {} {radius}", self.dimension.id(), self.west + wide / 2, self.north + long / 2)
    }
    pub fn between(a: BlockPos, b: BlockPos) -> Area {
        Area { dimension: a.dimension, west: a.x.min(b.x), north: a.z.min(b.z), east: a.x.max(b.x), south: a.z.max(b.z) }
    }
    pub fn round(at: BlockPos, radius: i32) -> Area {
        Area::between(at.offset(-radius, 0, -radius), at.offset(radius, 0, radius))
    }
    pub fn holds(&self, p: BlockPos) -> bool {
        self.dimension == p.dimension && (self.west..=self.east).contains(&p.x) && (self.north..=self.south).contains(&p.z)
    }
    pub fn meets(&self, o: &Area) -> bool {
        self.dimension == o.dimension && self.west <= o.east && o.west <= self.east && self.north <= o.south && o.north <= self.south
    }
    pub fn sides(&self) -> (i32, i32) {
        (self.east - self.west + 1, self.south - self.north + 1)
    }
    pub fn blocks(&self) -> i64 {
        let (x, z) = self.sides();
        x as i64 * z as i64
    }
    /// The corner across from this one, if this is one.
    pub fn across(&self, p: BlockPos) -> Option<BlockPos> {
        let other = |at, a, b| (at == a).then_some(b).or((at == b).then_some(a));
        let (x, z) = (other(p.x, self.west, self.east)?, other(p.z, self.north, self.south)?);
        self.holds(p).then_some(BlockPos { x, z, ..p })
    }
    pub fn middle(&self) -> (i32, i32) {
        ((self.west + self.east).div_euclid(2), (self.north + self.south).div_euclid(2))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Friend {
    pub uuid: String,
    pub name: String,
    pub level: Level,
}

/// Whose land the server's own is.
pub const SERVER: &str = "server";

#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    pub id: u32,
    pub area: Area,
    pub owner: String,
    pub owner_name: String,
    /// What its owner calls it; empty at first.
    pub name: String,
    pub friends: Vec<Friend>,
    /// What everybody may do.
    pub everybody: Option<Level>,
    pub explosions: bool,
    pub fire: bool,
    /// Players do not hurt each other here.
    pub peace: bool,
}

/// A claim as it is saved.
#[derive(Serialize, Deserialize)]
struct Saved {
    dimension: String,
    area: [i32; 4],
    owner: String,
    owner_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    friends: Vec<Friend>,
    #[serde(default)]
    everybody: Option<Level>,
    #[serde(default)]
    explosions: bool,
    #[serde(default)]
    fire: bool,
    #[serde(default)]
    peace: bool,
}

impl Claim {
    pub fn new(id: u32, area: Area, owner: &str, owner_name: &str) -> Claim {
        Claim { id, area, owner: owner.into(), owner_name: owner_name.into(), name: String::new(), friends: Vec::new(), everybody: None, explosions: false, fire: false, peace: false }
    }
    /// For the crate `claims`: `<dimension> <west> <north> <east> <south> <owner> <rules> <builders...>`, where the
    /// rules are `e` for explosions, `o` for everybody builds, `-` for neither.
    pub fn line(&self) -> String {
        let a = &self.area;
        let rules = [(self.explosions, "e"), (self.everybody == Some(Level::Build), "o")].iter().filter(|r| r.0).map(|r| r.1).collect::<String>();
        let builders: String = self.friends.iter().filter(|f| f.level == Level::Build).map(|f| format!(" {}", f.uuid)).collect();
        format!("{} {} {} {} {} {} {}{builders}\n", a.dimension.id(), a.west, a.north, a.east, a.south, self.owner, if rules.is_empty() { "-" } else { &rules })
    }
    pub fn lets(&self, uuid: &str, level: Level) -> bool {
        self.owner == uuid || self.everybody >= Some(level) || self.friends.iter().any(|f| f.uuid == uuid && f.level >= level)
    }
    /// `Wilson's land`, or what its owner calls it.
    pub fn title(&self) -> String {
        match () {
            _ if !self.name.is_empty() => self.name.clone(),
            _ if self.owner == SERVER => "The server's land".into(),
            _ => format!("{}'s land", self.owner_name),
        }
    }
    /// The same within a sentence, and with whose it is.
    pub fn whose(&self) -> String {
        let of = if self.owner == SERVER { "the server's land".into() } else { format!("{}'s land", self.owner_name) };
        if self.name.is_empty() { of } else { format!("{}, {of}", self.name) }
    }
    pub fn saved(&self, dimension: String) -> String {
        let a = &self.area;
        let c = self.clone();
        let saved = Saved {
            dimension,
            area: [a.west, a.north, a.east, a.south],
            owner: c.owner,
            owner_name: c.owner_name,
            name: c.name,
            friends: c.friends,
            everybody: c.everybody,
            explosions: c.explosions,
            fire: c.fire,
            peace: c.peace,
        };
        serde_json::to_string(&saved).expect("plain data")
    }
    /// None: it cannot be read, or its dimension is not there now.
    pub fn read(id: u32, text: &str, dimension: impl Fn(&str) -> Option<Dimension>) -> Option<Claim> {
        let s: Saved = serde_json::from_str(text).ok()?;
        let [west, north, east, south] = s.area;
        let area = Area { dimension: dimension(&s.dimension)?, west, north, east, south };
        Some(Claim { id, area, owner: s.owner, owner_name: s.owner_name, name: s.name, friends: s.friends, everybody: s.everybody, explosions: s.explosions, fire: s.fire, peace: s.peace })
    }
}

/// How long the sides of the squares are by which claims are found, as a power of two.
const SQUARE: i32 = 6;

fn number(d: Dimension) -> u64 {
    match d {
        Dimension::Overworld => 0,
        Dimension::Nether => 1,
        Dimension::TheEnd => 2,
        Dimension::Other(n) => 3 + n as u64,
    }
}

/// All claims, and which are in each square of the world.
#[derive(Default)]
pub struct Lands {
    all: HashMap<u32, Claim>,
    squares: HashMap<(u64, i32, i32), Vec<u32>>,
}

impl Lands {
    pub fn new(all: Vec<Claim>) -> Lands {
        let mut lands = Lands { all: all.into_iter().map(|c| (c.id, c)).collect(), squares: HashMap::new() };
        lands.sort();
        lands
    }
    fn sort(&mut self) {
        self.squares.clear();
        for c in self.all.values() {
            let a = &c.area;
            for x in a.west >> SQUARE..=a.east >> SQUARE {
                for z in a.north >> SQUARE..=a.south >> SQUARE {
                    self.squares.entry((number(a.dimension), x, z)).or_default().push(c.id);
                }
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    pub fn all(&self) -> impl Iterator<Item = &Claim> {
        self.all.values()
    }
    pub fn get(&self, id: u32) -> Option<&Claim> {
        self.all.get(&id)
    }
    /// For all but its area.
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Claim> {
        self.all.get_mut(&id)
    }
    pub fn at(&self, p: BlockPos) -> Option<&Claim> {
        let here = self.squares.get(&(number(p.dimension), p.x >> SQUARE, p.z >> SQUARE))?;
        here.iter().filter_map(|id| self.all.get(id)).find(|c| c.area.holds(p))
    }
    /// Whether any is there or right beside it.
    pub fn near(&self, p: BlockPos) -> bool {
        [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(x, z)| self.at(p.offset(*x, 0, *z)).is_some())
    }
    pub fn put(&mut self, c: Claim) {
        self.all.insert(c.id, c);
        self.sort();
    }
    pub fn remove(&mut self, id: u32) -> Option<Claim> {
        let gone = self.all.remove(&id);
        self.sort();
        gone
    }
    pub fn next_id(&self) -> u32 {
        self.all.keys().max().map_or(1, |n| n + 1)
    }
    /// The oldest first.
    pub fn of(&self, owner: &str) -> Vec<&Claim> {
        let mut mine: Vec<&Claim> = self.all.values().filter(|c| c.owner == owner).collect();
        mine.sort_by_key(|c| c.id);
        mine
    }
    pub fn blocks_of(&self, owner: &str) -> i64 {
        self.of(owner).iter().map(|c| c.area.blocks()).sum()
    }
    /// Another claim that this area would lie on.
    pub fn in_the_way(&self, a: &Area, but: Option<u32>) -> Option<&Claim> {
        self.all.values().find(|c| Some(c.id) != but && c.area.meets(a))
    }
    /// Whether something that happens here may reach there: not onto somebody's land from outside.
    pub fn reaches(&self, from: BlockPos, to: BlockPos) -> bool {
        self.at(to).is_none_or(|c| self.at(from).is_some_and(|f| f.owner == c.owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32) -> BlockPos {
        BlockPos::new(x, 64, z)
    }
    fn claim(id: u32, owner: &str, a: (i32, i32), b: (i32, i32)) -> Claim {
        Claim::new(id, Area::between(at(a.0, a.1), at(b.0, b.1)), owner, owner)
    }

    #[test]
    fn other_plugins_are_told_in_a_line() {
        let mut c = claim(1, "a", (0, 0), (9, 4));
        assert_eq!(c.line(), "minecraft:overworld 0 0 9 4 a -\n");
        assert_eq!(c.area.spare(), "minecraft:overworld 5 2 7");
        (c.explosions, c.everybody) = (true, Some(Level::Build));
        c.friends = vec![Friend { uuid: "b".into(), name: "B".into(), level: Level::Build }, Friend { uuid: "c".into(), name: "C".into(), level: Level::Chests }];
        assert_eq!(c.line(), "minecraft:overworld 0 0 9 4 a eo b\n");
    }

    #[test]
    fn land_is_found_in_every_column_and_nowhere_else() {
        let lands = Lands::new(vec![claim(1, "a", (-70, 10), (5, -3)), claim(2, "b", (6, -3), (200, 140))]);
        for x in -140..260 {
            for z in -70..210 {
                let want = if (-70..=5).contains(&x) && (-3..=10).contains(&z) {
                    Some(1)
                } else if (6..=200).contains(&x) && (-3..=140).contains(&z) {
                    Some(2)
                } else {
                    None
                };
                assert_eq!(lands.at(at(x, z)).map(|c| c.id), want, "{x} {z}");
            }
        }
        assert!(lands.at(BlockPos::in_dimension(Dimension::Nether, 0, 64, 0)).is_none());
        assert!(lands.near(at(-71, 0)) && !lands.near(at(-72, 0)));
    }

    #[test]
    fn a_corner_knows_the_one_across() {
        let a = Area::between(at(9, 2), at(1, 7));
        assert_eq!((a.sides(), a.blocks()), ((9, 6), 54));
        assert_eq!(a.across(at(1, 2)), Some(at(9, 7)));
        assert_eq!(a.across(at(9, 2)), Some(at(1, 7)));
        assert_eq!(a.across(at(1, 3)), None);
        assert_eq!(a.across(BlockPos { dimension: Dimension::Nether, ..at(1, 2) }), None);
    }

    #[test]
    fn friends_may_what_they_were_told() {
        let mut c = claim(1, "a", (0, 0), (9, 9));
        c.friends.push(Friend { uuid: "f".into(), name: "f".into(), level: Level::Chests });
        assert!(c.lets("a", Level::Build) && c.lets("f", Level::Use) && c.lets("f", Level::Chests));
        assert!(!c.lets("f", Level::Build) && !c.lets("x", Level::Use));
        c.everybody = Some(Level::Use);
        assert!(c.lets("x", Level::Use) && !c.lets("x", Level::Chests) && c.lets("f", Level::Chests));
    }

    #[test]
    fn nothing_reaches_in_from_outside_or_from_a_neighbour() {
        let lands = Lands::new(vec![claim(1, "a", (0, 0), (9, 9)), claim(2, "a", (10, 0), (19, 9)), claim(3, "b", (20, 0), (29, 9))]);
        assert!(!lands.reaches(at(-1, 0), at(0, 0)), "from nobody's land");
        assert!(lands.reaches(at(0, 0), at(-1, 0)), "out of it");
        assert!(lands.reaches(at(9, 0), at(10, 0)), "between two of the same owner");
        assert!(!lands.reaches(at(19, 0), at(20, 0)) && !lands.reaches(at(20, 0), at(19, 0)), "between two owners");
    }

    #[test]
    fn a_claim_is_read_as_it_was_saved() {
        let mut c = claim(7, "a", (0, 0), (9, 9));
        c.friends.push(Friend { uuid: "f".into(), name: "Bed Rock".into(), level: Level::Build });
        (c.everybody, c.name, c.peace) = (Some(Level::Use), "The \"Mill\"".into(), true);
        assert_eq!((c.title().as_str(), c.whose().as_str()), ("The \"Mill\"", "The \"Mill\", a's land"));
        let text = c.saved("minecraft:overworld".into());
        assert_eq!(Claim::read(7, &text, |_| Some(Dimension::Overworld)), Some(c));
        assert_eq!(Claim::read(7, &text, |_| None), None);
    }

    #[test]
    fn what_is_taken_away_is_gone_and_numbers_go_on() {
        let mut lands = Lands::new(vec![claim(1, "a", (0, 0), (9, 9)), claim(4, "a", (20, 0), (29, 9))]);
        assert_eq!((lands.next_id(), lands.blocks_of("a")), (5, 200));
        assert_eq!(lands.in_the_way(&Area::round(at(12, 5), 3), None).map(|c| c.id), Some(1));
        assert!(lands.in_the_way(&Area::round(at(12, 5), 3), Some(1)).is_none());
        lands.remove(1);
        assert!(lands.at(at(5, 5)).is_none() && lands.at(at(25, 5)).is_some());
    }
}
