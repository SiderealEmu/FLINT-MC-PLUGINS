//! Every crop, and whether it grows at a place.

use crate::climate::Climate;
use crate::sky::{Season, Storm};
use flint_plugin::block_property;

pub struct Crop {
    /// The block; a crop of our own is planted with the item of the same id.
    pub block: &'static str,
    /// What one harvests.
    pub fruit: &'static str,
    /// As in "Tomatoes rest in winter".
    pub name: &'static str,
    /// Spring, summer, autumn, winter.
    pub seasons: [bool; 4],
    /// Hot, mild and cold land without seasons.
    pub climates: [bool; 3],
    /// Frost and hail kill it.
    pub tender: bool,
    /// It wants a fire in the greenhouse while it is cold outside.
    pub heat: bool,
    /// It grows on after a harvest, and bears again.
    pub again: bool,
    /// It does not grow at all on dry ground.
    pub paddy: bool,
    /// At one in so many random ticks it takes a step (our own only).
    pub pace: u32,
    /// How many fruits a harvest has, at least and at most (our own only).
    pub yields: (u8, u8),
    /// The age it is ripe at.
    pub ripe: u8,
    /// Whether it stands on farmland and tires it.
    pub field: bool,
}

const fn own(block: &'static str, fruit: &'static str, name: &'static str, seasons: &str, climates: &str, pace: u32, yields: (u8, u8)) -> Crop {
    Crop { block, fruit, name, seasons: marks(seasons), climates: marks(climates), tender: true, heat: false, again: false, paddy: false, pace, yields, ripe: 3, field: true }
}

const fn game(block: &'static str, fruit: &'static str, name: &'static str, seasons: &str, ripe: u8, field: bool) -> Crop {
    Crop { block, fruit, name, seasons: marks(seasons), climates: [true; 3], tender: false, heat: false, again: false, paddy: false, pace: 0, yields: (0, 0), ripe, field }
}

/// `"xx.."`: the first two of four.
const fn marks<const N: usize>(text: &str) -> [bool; N] {
    let (mut out, mut i) = ([false; N], 0);
    while i < N {
        out[i] = text.as_bytes()[i] == b'x';
        i += 1;
    }
    out
}

impl Crop {
    const fn hardy(mut self) -> Crop {
        self.tender = false;
        self
    }
    const fn heat(mut self) -> Crop {
        self.heat = true;
        self
    }
    const fn again(mut self) -> Crop {
        self.again = true;
        self
    }
    const fn paddy(mut self) -> Crop {
        self.paddy = true;
        self
    }
    pub fn is_own(&self) -> bool {
        self.block.starts_with("homegrown:")
    }
    /// Its place in the list, by which the soil remembers it.
    pub fn number(&self) -> usize {
        CROPS.iter().position(|c| c.block == self.block).expect("it is from the list")
    }
    /// `tomato`, as its pictures are called.
    pub fn short(&self) -> &'static str {
        self.block.split_once(':').expect("an id").1.trim_end_matches("_seeds")
    }
    pub fn grows_in(&self) -> String {
        let named: Vec<&str> = Season::ALL.iter().filter(|s| self.seasons[**s as usize]).map(|s| s.name()).collect();
        match named.as_slice() {
            [] => "greenhouse only".into(),
            [a] => (*a).into(),
            [a, b] => format!("{a} and {b}"),
            [a, b, c] => format!("{a}, {b}, and {c}"),
            _ => "year-round".into(),
        }
    }
    pub fn likes(&self) -> String {
        let named: Vec<&str> = [Climate::Hot, Climate::Mild, Climate::Cold].iter().filter(|c| self.climates[**c as usize]).map(|c| c.name()).collect();
        match named.as_slice() {
            [a] => (*a).into(),
            [a, b] => format!("{a} and {b}"),
            _ => "any".into(),
        }
    }
}

/// How many of the list are our own; they come first.
pub const OWN: usize = 15;

#[rustfmt::skip]
pub const CROPS: &[Crop] = &[
    //   block                          fruit                       name            spsuauwi hot mild cold
    own("homegrown:lettuce_seeds",    "homegrown:lettuce",        "Lettuce",      "x...", ".x.", 5, (1, 2)),
    own("homegrown:strawberry_seeds", "homegrown:strawberry",     "Strawberries", "x...", ".x.", 6, (2, 3)).again(),
    own("homegrown:onion_seeds",      "homegrown:onion",          "Onions",       "xx..", ".x.", 6, (2, 3)).hardy(),
    own("homegrown:rice_seeds",       "homegrown:rice",           "Rice",         "xx..", "xx.", 6, (2, 4)).paddy(),
    own("homegrown:flax_seeds",       "homegrown:flax",           "Flax",         "xx..", ".x.", 5, (1, 3)).hardy(),
    own("homegrown:tomato_seeds",     "homegrown:tomato",         "Tomatoes",     ".x..", "xx.", 7, (2, 3)).again(),
    own("homegrown:cucumber_seeds",   "homegrown:cucumber",       "Cucumbers",    ".x..", "xx.", 6, (1, 3)).again(),
    own("homegrown:chili_seeds",      "homegrown:chili",          "Chilies",      ".x..", "x..", 7, (2, 3)).again().heat(),
    own("homegrown:corn_seeds",       "homegrown:corn",           "Corn",         ".xx.", "xx.", 8, (2, 3)),
    own("homegrown:eggplant_seeds",   "homegrown:eggplant",       "Eggplants",    ".xx.", "xx.", 7, (1, 2)),
    own("homegrown:grape_seeds",      "homegrown:grapes",         "Grapes",       "..x.", "xx.", 8, (2, 3)).again(),
    own("homegrown:cabbage_seeds",    "homegrown:cabbage",        "Cabbages",     "x.x.", ".xx", 7, (1, 2)).hardy(),
    own("homegrown:leek_seeds",       "homegrown:leek",           "Leeks",        "..xx", ".xx", 7, (1, 3)).hardy(),
    own("homegrown:kale_seeds",       "homegrown:kale",           "Kale",         "...x", "..x", 6, (2, 3)).hardy(),
    own("homegrown:coffee_seeds",     "homegrown:coffee_cherries", "Coffee",      "....", "x..", 9, (2, 3)).again().heat(),
    game("minecraft:wheat",            "minecraft:wheat",          "Wheat",        "xxx.", 7, true),
    game("minecraft:carrots",          "minecraft:carrot",         "Carrots",      "x.x.", 7, true),
    game("minecraft:potatoes",         "minecraft:potato",         "Potatoes",     "xx..", 7, true),
    game("minecraft:beetroots",        "minecraft:beetroot",       "Beetroots",    "..xx", 3, true),
    game("minecraft:melon_stem",       "minecraft:melon_slice",    "Melons",       ".x..", 7, false),
    game("minecraft:pumpkin_stem",     "minecraft:pumpkin",        "Pumpkins",     ".xx.", 7, false),
    game("minecraft:sweet_berry_bush", "minecraft:sweet_berries",  "Sweet Berries", ".xx.", 3, false),
    game("minecraft:cocoa",            "minecraft:cocoa_beans",    "Cocoa",        "xxx.", 2, false),
    game("minecraft:torchflower_crop", "minecraft:torchflower",    "Torchflowers", ".x..", 2, true),
    game("minecraft:pitcher_crop",     "minecraft:pitcher_plant",  "Pitcher Plants", "x...", 4, true),
];

pub fn find(block: &str) -> Option<&'static Crop> {
    let id = crate::id_of(block);
    // (Most blocks asked about are none.)
    CROPS.iter().find(|c| c.block == id)
}

/// The crop that a block turning into another is a step of: a stem bears its fruit beside it.
pub fn of_change(old: &str, new: &str) -> Option<&'static Crop> {
    match crate::id_of(new) {
        "minecraft:melon" => find("minecraft:melon_stem"),
        "minecraft:pumpkin" => find("minecraft:pumpkin_stem"),
        _ => find(old).or_else(|| find(new)),
    }
}

pub fn is_ripe(crop: &Crop, block: &str) -> bool {
    block_property(block, "age").and_then(|a| a.parse::<u8>().ok()).is_some_and(|a| a >= crop.ripe)
}

/// What there is to know of a place before one can say whether something grows there.
#[derive(Clone, Debug)]
pub struct Place {
    /// None where the biome has no seasons, or nobody says what season it is.
    pub season: Option<Season>,
    pub climate: Climate,
    /// In a greenhouse, and whether there is a fire in it.
    pub house: Option<bool>,
    pub storm: Option<Storm>,
    pub open: bool,
    pub wet: bool,
    /// How tired the soil is of this crop, 0 to [`crate::soil::MOST`].
    pub wear: u8,
}

/// Why something does not grow, or grows slowly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Season(Season),
    Climate(Climate),
    NoFire,
    Dry,
    Hail,
    Frost,
    Drought,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// It takes this share of its steps.
    Grows(f32),
    Rests(Why),
    /// It rests, and may die of it.
    Suffers(Why),
}

impl Verdict {
    pub fn why(self) -> Option<Why> {
        match self {
            Verdict::Grows(_) => None,
            Verdict::Rests(w) | Verdict::Suffers(w) => Some(w),
        }
    }
}

/// Which parts of a [`Place`] have a say in what [`judge`] makes of it. The others need not be asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matters {
    pub open: bool,
    pub wet: bool,
}

/// The season and the climate, which come first, matter outside of greenhouses and to what wants heat.
pub fn land_matters(crop: &Crop, house: Option<bool>) -> bool {
    house.is_none() || crop.heat
}

/// `storms`: whether there are any at all.
pub fn matters(crop: &Crop, season: Option<Season>, house: Option<bool>, storms: bool) -> Matters {
    let storms = storms && house.is_none();
    let frost = house.is_none() && crop.tender && season == Some(Season::Winter);
    Matters { open: storms || frost, wet: storms || crop.is_own() }
}

pub fn judge(crop: &Crop, p: &Place) -> Verdict {
    let suffers = |why| if crop.tender && p.open { Verdict::Suffers(why) } else { Verdict::Rests(why) };
    let cold = p.season == Some(Season::Winter) || p.season.is_none() && p.climate == Climate::Cold;
    let mut share = 1.0;
    match p.house {
        Some(fire) => {
            if crop.heat && cold && !fire {
                return Verdict::Rests(Why::NoFire);
            }
        }
        None => {
            match p.storm.filter(|_| p.open) {
                Some(Storm::Hail) => return suffers(Why::Hail),
                Some(Storm::Blizzard) => return suffers(Why::Frost),
                Some(Storm::Heat) if !p.wet => return Verdict::Rests(Why::Drought),
                _ => {}
            }
            match p.season {
                Some(s) if crop.seasons[s as usize] => {}
                Some(Season::Winter) if crop.is_own() => return suffers(Why::Frost),
                Some(s) => return Verdict::Rests(Why::Season(s)),
                None if !crop.climates[p.climate as usize] => return Verdict::Rests(Why::Climate(p.climate)),
                None if p.climate == Climate::Cold && !crop.is_own() => share = 0.5,
                None => {}
            }
        }
    }
    // (The game itself has its own crops grow slower on dry ground.)
    if !p.wet && crop.is_own() {
        if crop.paddy {
            return Verdict::Rests(Why::Dry);
        }
        share *= 0.3;
    }
    if crop.field {
        share *= 1.0 - 0.15 * p.wear.min(crate::soil::MOST) as f32;
    }
    Verdict::Grows(share)
}

/// What to tell somebody about it.
pub fn say(crop: &Crop, why: Why) -> String {
    let name = crop.name;
    // Tomatoes grow, corn grows.
    let many = name.ends_with('s');
    let (end, does, they, them) = if many { ("", "do", "They grow", "them") } else { ("s", "does", "It grows", "it") };
    match why {
        Why::Season(_) if crop.seasons == [false; 4] => format!("{name} cannot grow outdoors here. Build a greenhouse."),
        Why::Season(s) => format!("{name} {does} not grow in {}. {they} in {}, or in a greenhouse.", s.name(), crop.grows_in()),
        Why::Climate(c) => format!("{name} {does} not grow in {} climates outdoors. Use a greenhouse.", c.name()),
        Why::NoFire => format!("{name} need{end} a heat source in the greenhouse during cold weather."),
        Why::Dry => format!("{name} need{end} wet soil."),
        Why::Hail => format!("Hail! {name} exposed to the sky may be damaged."),
        Why::Frost if crop.tender => format!("Frost! {name} will wither outdoors. Build a greenhouse to protect {them}."),
        Why::Frost => format!("{name} stop{end} growing in the frost."),
        Why::Drought => format!("{name} stop{end} growing in dry heat."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        Place { season: None, climate: Climate::Mild, house: None, storm: None, open: true, wet: true, wear: 0 }
    }
    fn crop(name: &str) -> &'static Crop {
        CROPS.iter().find(|c| c.short() == name).unwrap()
    }

    #[test]
    fn the_list_is_sound() {
        assert!(CROPS.iter().enumerate().all(|(i, c)| c.is_own() == (i < OWN) && c.number() == i));
        // Something new can be sown in every season.
        for s in Season::ALL {
            assert!(CROPS[..OWN].iter().any(|c| c.seasons[s as usize]), "{s:?}");
        }
        for c in [Climate::Hot, Climate::Mild, Climate::Cold] {
            assert!(CROPS[..OWN].iter().any(|k| k.climates[c as usize]), "{c:?}");
        }
        // Java has room for 72 looks of plants, and other plugins have some too.
        assert!(OWN * 4 < 64);
    }

    #[test]
    fn seasons_decide_outdoors() {
        let t = crop("tomato");
        assert_eq!(judge(t, &Place { season: Some(Season::Summer), ..place() }), Verdict::Grows(1.0));
        assert_eq!(judge(t, &Place { season: Some(Season::Spring), ..place() }), Verdict::Rests(Why::Season(Season::Spring)));
        assert_eq!(judge(t, &Place { season: Some(Season::Winter), ..place() }), Verdict::Suffers(Why::Frost));
        assert_eq!(judge(t, &Place { season: Some(Season::Winter), open: false, ..place() }), Verdict::Rests(Why::Frost));
        assert_eq!(judge(crop("leek"), &Place { season: Some(Season::Winter), ..place() }), Verdict::Grows(1.0));
        // The game's own never die of it.
        assert_eq!(judge(crop("wheat"), &Place { season: Some(Season::Winter), ..place() }), Verdict::Rests(Why::Season(Season::Winter)));
        assert_eq!(judge(crop("wheat"), &place()), Verdict::Grows(1.0));
    }

    #[test]
    fn a_greenhouse_keeps_all_of_that_out() {
        for c in CROPS {
            let p = Place { season: Some(Season::Winter), climate: Climate::Cold, house: Some(true), storm: Some(Storm::Hail), ..place() };
            assert_eq!(judge(c, &p), Verdict::Grows(1.0), "{}", c.name);
        }
        assert_eq!(judge(crop("coffee"), &Place { season: Some(Season::Winter), house: Some(false), ..place() }), Verdict::Rests(Why::NoFire));
        assert_eq!(judge(crop("coffee"), &Place { season: Some(Season::Summer), house: Some(false), ..place() }), Verdict::Grows(1.0));
    }

    #[test]
    fn what_it_says_is_good_english() {
        assert_eq!(say(crop("kale"), Why::Climate(Climate::Mild)), "Kale does not grow in mild climates outdoors. Use a greenhouse.");
        assert_eq!(say(crop("tomato"), Why::Dry), "Tomatoes need wet soil.");
        assert!(say(crop("corn"), Why::Season(Season::Winter)).starts_with("Corn does not grow in winter. It grows in "));
    }

    #[test]
    fn the_ground_counts() {
        assert_eq!(judge(crop("rice"), &Place { wet: false, ..place() }), Verdict::Rests(Why::Dry));
        assert_eq!(judge(crop("corn"), &Place { wet: false, ..place() }), Verdict::Grows(0.3));
        assert!(matches!(judge(crop("wheat"), &Place { wear: 4, ..place() }), Verdict::Grows(s) if (s - 0.4).abs() < 0.01));
        assert_eq!(judge(crop("corn"), &Place { storm: Some(Storm::Heat), wet: false, ..place() }), Verdict::Rests(Why::Drought));
    }

    #[test]
    fn what_does_not_matter_changes_nothing() {
        let seasons = [None, Some(Season::Spring), Some(Season::Summer), Some(Season::Autumn), Some(Season::Winter)];
        let climates = [Climate::Hot, Climate::Mild, Climate::Cold];
        let both = [false, true];
        for crop in CROPS {
            for (season, climate) in seasons.into_iter().flat_map(|s| climates.map(|c| (s, c))) {
                for house in [None, Some(false), Some(true)] {
                    for told in [None, Some(Storm::Hail), Some(Storm::Blizzard), Some(Storm::Heat)] {
                        for (open, wet, wear) in both.into_iter().flat_map(|o| both.into_iter().flat_map(move |w| [0, 2, 4].map(|t| (o, w, t)))) {
                            // (In a greenhouse nothing is open, and storms are only where it is.)
                            let open = open && house.is_none();
                            let all = Place { season, climate, house, storm: told.filter(|_| open), open, wet, wear };
                            let mut few = all.clone();
                            if !land_matters(crop, house) {
                                (few.season, few.climate) = (None, Climate::Mild);
                            }
                            let m = matters(crop, few.season, house, told.is_some());
                            if !m.open {
                                (few.open, few.storm) = (false, None);
                            }
                            few.wet &= m.wet;
                            assert_eq!(judge(crop, &all), judge(crop, &few), "{} {all:?}", crop.name);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_stem_and_its_fruit_are_one_crop() {
        assert_eq!(of_change("minecraft:air", "minecraft:melon").unwrap().name, "Melons");
        assert_eq!(of_change("minecraft:wheat[age=1]", "minecraft:wheat[age=2]").unwrap().name, "Wheat");
        assert!(of_change("minecraft:fire", "minecraft:air").is_none());
        assert!(is_ripe(crop("wheat"), "minecraft:wheat[age=7]") && !is_ripe(crop("tomato"), "homegrown:tomato_seeds[age=2]"));
    }
}
