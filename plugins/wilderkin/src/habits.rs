//! What each animal lives on, whom it hunts, when it sleeps and where it is at home: our own, and those of
//! the game that live among them. Nothing here talks to the server.

use crate::land::*;
use crate::species::{self, Diet, FLIES, Nature, Species, When};

/// What it can be seen eating, besides what it hunts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Food {
    /// Grass and herbs, which it eats off.
    Graze,
    /// Leaves it can reach.
    Browse,
    Berries,
    /// What is in the ground: roots, worms, truffles.
    Dig,
    /// Seeds and crumbs on the ground.
    Peck,
    /// Bark: beavers gnaw at it, bears scratch their backs on it.
    Bark,
}

/// An animal of the game that takes part. Everything else about it the game knows.
#[derive(Debug)]
pub struct Native {
    pub kind: &'static str,
    /// How wide it is, in blocks.
    pub width: f64,
    pub night: bool,
    /// Where it can have a home.
    pub lands: u32,
}

pub const NATIVES: &[Native] = &[
    Native { kind: "minecraft:wolf", width: 0.6, night: false, lands: WOOD | TAIGA | DARK },
    Native { kind: "minecraft:fox", width: 0.6, night: true, lands: TAIGA | TAIGA_SNOW | WOOD },
    Native { kind: "minecraft:rabbit", width: 0.4, night: false, lands: PLAIN | MEADOW | FLOWER | DESERT | SNOW | WOOD },
    Native { kind: "minecraft:polar_bear", width: 1.4, night: false, lands: SNOW | SEA_ICE },
    Native { kind: "minecraft:cow", width: 0.9, night: false, lands: 0 },
    Native { kind: "minecraft:mooshroom", width: 0.9, night: false, lands: 0 },
    Native { kind: "minecraft:sheep", width: 0.9, night: false, lands: 0 },
    Native { kind: "minecraft:goat", width: 0.9, night: false, lands: 0 },
    Native { kind: "minecraft:horse", width: 1.4, night: false, lands: 0 },
    Native { kind: "minecraft:donkey", width: 1.4, night: false, lands: 0 },
    Native { kind: "minecraft:llama", width: 0.9, night: false, lands: 0 },
    Native { kind: "minecraft:pig", width: 0.9, night: false, lands: 0 },
    Native { kind: "minecraft:chicken", width: 0.4, night: false, lands: 0 },
];

/// One of ours or one of the game's.
#[derive(Clone, Copy, Debug)]
pub enum Beast {
    Ours(&'static Species),
    Native(&'static Native),
}

/// Which one a kind of entity is, if it is one that lives by this.
pub fn of(kind: &str) -> Option<Beast> {
    species::of(kind).map(Beast::Ours).or_else(|| NATIVES.iter().find(|n| n.kind == kind).map(Beast::Native))
}

/// By its name here: `doe`, or `minecraft:wolf`.
pub fn named(id: &str) -> Option<Beast> {
    if id.contains(':') { of(id) } else { of(&format!("{}:{id}", crate::ID)) }
}

/// Who hunts whom. Nobody here hunts what people keep on farms.
const PREY: &[(&str, &[&str])] = &[
    ("minecraft:wolf", &["minecraft:rabbit", "marmot", "pheasant", "turkey"]),
    ("minecraft:fox", &["minecraft:rabbit", "pheasant", "duck", "squirrel"]),
    ("minecraft:polar_bear", &["seal"]),
    ("lynx", &["minecraft:rabbit", "squirrel", "pheasant", "marmot"]),
    ("coyote", &["minecraft:rabbit", "jerboa", "roadrun"]),
    ("fennec", &["jerboa", "minecraft:rabbit"]),
    ("tiger", &["tapir", "capybara", "boar"]),
    ("lioness", &["gazelle", "zebra", "warthog"]),
    ("lion", &["gazelle", "zebra", "warthog"]),
    ("hyena", &["gazelle", "warthog"]),
    ("cheetah", &["gazelle"]),
    ("crocodile", &["capybara", "gazelle", "duck"]),
    ("snowlep", &["ibex", "marmot", "minecraft:rabbit"]),
    ("eagle", &["minecraft:rabbit", "marmot", "squirrel", "jerboa"]),
    ("owl", &["minecraft:rabbit", "squirrel", "jerboa"]),
    ("rattlesnk", &["jerboa", "minecraft:rabbit"]),
    ("monitor", &["jerboa"]),
];
/// Those who wait until a hunter has had its fill.
const SCAVENGERS: &[&str] = &["crow", "vulture", "hyena", "coyote", "raccoon", "seagull", "monitor", "minecraft:fox"];
/// Those who take fish out of the water.
const FISHERS: &[&str] = &["bear", "blackbear", "otter", "heron", "eagle", "seagull", "penguin", "minecraft:polar_bear"];
/// Those who measure their strength with each other, and what they do for it.
const RIVALS: &[(&str, &str)] = &[
    ("stag", "attack"), ("moose", "attack"), ("bighorn", "charge"), ("ibex", "charge"), ("kangaroo", "box"), ("bison", "charge"), ("rhino", "charge"), ("giraffe", "attack"), ("gazelle", "attack"), ("walrus", "attack"), ("turkey", "attack"),
    ("moonstag", "attack"),
];
/// Awake by night although they may come by day too.
const NIGHT: &[&str] = &["badger", "hedgehog", "porcupine", "skunk", "fennec", "jerboa", "beaver", "coyote", "redpanda"];

fn find<T: Copy>(list: &[(&str, T)], id: &str) -> Option<T> {
    list.iter().find(|p| p.0 == id).map(|p| p.1)
}

impl Beast {
    pub fn id(self) -> &'static str {
        match self {
            Beast::Ours(s) => s.id,
            Beast::Native(n) => n.kind,
        }
    }
    pub fn kind(self) -> String {
        match self {
            Beast::Ours(s) => s.kind(),
            Beast::Native(n) => n.kind.to_string(),
        }
    }
    pub fn width(self) -> f64 {
        match self {
            Beast::Ours(s) => s.width(),
            Beast::Native(n) => n.width,
        }
    }
    pub fn lands(self) -> u32 {
        match self {
            Beast::Ours(s) => s.lands,
            Beast::Native(n) => n.lands,
        }
    }
    pub fn flies(self) -> bool {
        matches!(self, Beast::Ours(s) if s.is(FLIES))
    }
    /// Whether it is out by night and sleeps by day.
    pub fn nocturnal(self) -> bool {
        match self {
            Beast::Native(n) => n.night,
            Beast::Ours(s) => s.when == When::Night || matches!(s.nature, Nature::Hunter(_, When::Night)) || NIGHT.contains(&s.id),
        }
    }
    pub fn prey(self) -> &'static [&'static str] {
        find(PREY, self.id()).unwrap_or(&[])
    }
    pub fn fishes(self) -> bool {
        FISHERS.contains(&self.id())
    }
    pub fn scavenges(self) -> bool {
        SCAVENGERS.contains(&self.id())
    }
    pub fn duels(self) -> Option<&'static str> {
        find(RIVALS, self.id())
    }
    pub fn foods(self) -> &'static [Food] {
        let s = match self {
            Beast::Native(n) => {
                return match n.kind {
                    "minecraft:pig" => &[Food::Dig],
                    "minecraft:chicken" => &[Food::Peck],
                    // (A sheep eats grass by itself.)
                    "minecraft:sheep" | "minecraft:wolf" | "minecraft:polar_bear" => &[],
                    "minecraft:fox" => &[Food::Berries],
                    _ => &[Food::Graze],
                };
            }
            Beast::Ours(s) => s,
        };
        match s.id {
            "giraffe" => &[Food::Browse],
            "elephant" | "moose" | "gorilla" | "tapir" => &[Food::Browse, Food::Graze],
            "redpanda" | "sloth" | "monkey" | "iguana" | "toucan" => &[Food::Browse],
            "bear" | "blackbear" => &[Food::Berries, Food::Bark, Food::Dig],
            "beaver" => &[Food::Bark],
            "boar" | "badger" | "skunk" | "hedgehog" | "porcupine" | "squirrel" | "warthog" | "meerkat" | "jackalope" => &[Food::Dig, Food::Berries],
            _ if s.is(FLIES) => &[Food::Peck],
            _ => match s.diet {
                Diet::Grass => &[Food::Graze],
                Diet::Seeds => &[Food::Peck],
                Diet::Fruit => &[Food::Berries, Food::Graze],
                Diet::Nuts => &[Food::Dig],
                Diet::Anything => &[Food::Berries, Food::Dig],
                _ => &[],
            },
        }
    }
}

/// What kinds of homes there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A hollow under rocks for something large.
    Cave,
    /// A small one.
    Den,
    /// A mound with holes in it.
    Burrow,
    /// Up in a tree.
    Nest,
    /// A nest on the ground beside the water.
    Reeds,
    /// A beaver's.
    Lodge,
}

/// Each with who lives in it, how many grown ones at most, and how many young ones.
pub const HOMES: &[(Kind, &[(&str, u32, u32)])] = &[
    (Kind::Cave, &[("bear", 1, 2), ("blackbear", 1, 2), ("minecraft:polar_bear", 1, 1), ("tiger", 1, 2), ("snowlep", 1, 2), ("lioness", 2, 2)]),
    (Kind::Den, &[("minecraft:wolf", 3, 2), ("lynx", 1, 2), ("coyote", 2, 2), ("hyena", 2, 2), ("cheetah", 1, 2)]),
    (Kind::Burrow, &[("minecraft:rabbit", 3, 2), ("minecraft:fox", 1, 2), ("badger", 2, 1), ("hedgehog", 1, 2), ("marmot", 3, 1), ("meerkat", 4, 2), ("fennec", 2, 1), ("jerboa", 2, 2), ("skunk", 1, 2)]),
    (Kind::Nest, &[("robin", 2, 0), ("bluejay", 2, 0), ("crow", 2, 0), ("owl", 1, 0), ("toucan", 2, 0), ("eagle", 1, 0)]),
    (Kind::Reeds, &[("duck", 2, 2), ("goose", 2, 2), ("swan", 2, 1), ("heron", 1, 0), ("flamingo", 2, 1)]),
    (Kind::Lodge, &[("beaver", 2, 2)]),
];

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Cave, Kind::Den, Kind::Burrow, Kind::Nest, Kind::Reeds, Kind::Lodge];
    pub fn word(self) -> &'static str {
        match self {
            Kind::Cave => "cave",
            Kind::Den => "den",
            Kind::Burrow => "burrow",
            Kind::Nest => "nest",
            Kind::Reeds => "reeds",
            Kind::Lodge => "lodge",
        }
    }
    pub fn read(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == word)
    }
    fn residents(self) -> &'static [(&'static str, u32, u32)] {
        HOMES.iter().find(|h| h.0 == self).map_or(&[], |h| h.1)
    }
    /// Who could live in one in such a land.
    pub fn who(self, lands: u32) -> Vec<&'static str> {
        self.residents().iter().filter(|(id, ..)| named(id).is_some_and(|b| b.lands() & lands != 0)).map(|r| r.0).collect()
    }
    /// How many grown ones at most, and how many young ones.
    pub fn family(self, who: &str) -> (u32, u32) {
        self.residents().iter().find(|r| r.0 == who).map_or((1, 0), |r| (r.1, r.2))
    }
    /// Whether one is out of sight inside.
    pub fn hides(self) -> bool {
        !matches!(self, Kind::Nest | Kind::Reeds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_named_here_is_an_animal() {
        let all = PREY.iter().flat_map(|p| p.1.iter().copied().chain([p.0])).chain(SCAVENGERS.iter().copied()).chain(FISHERS.iter().copied()).chain(NIGHT.iter().copied()).chain(RIVALS.iter().map(|r| r.0));
        for id in all.chain(HOMES.iter().flat_map(|h| h.1.iter().map(|r| r.0))) {
            assert!(named(id).is_some(), "{id}");
        }
        for (id, how) in RIVALS {
            let Some(Beast::Ours(s)) = named(id) else { panic!("{id}") };
            assert!(s.can(how), "{id} can't {how}");
        }
    }

    #[test]
    fn nobody_hunts_what_people_keep() {
        for p in PREY.iter().flat_map(|p| p.1) {
            assert!(!p.contains(':') || *p == "minecraft:rabbit", "{p}");
        }
    }

    #[test]
    fn who_lives_in_a_home_lives_in_its_land() {
        assert!(Kind::Cave.who(TAIGA).contains(&"bear") && !Kind::Cave.who(DESERT).contains(&"bear"));
        assert!(HOMES.iter().flat_map(|h| h.1).all(|r| named(r.0).unwrap().lands() != 0));
        assert!(Kind::ALL.iter().all(|k| Kind::read(k.word()) == Some(*k)));
    }

    #[test]
    fn they_sleep_when_it_is_their_time() {
        let night = |id: &str| named(id).unwrap().nocturnal();
        assert!(night("owl") && night("raccoon") && night("minecraft:fox") && !night("doe") && !night("bear"));
    }
}
