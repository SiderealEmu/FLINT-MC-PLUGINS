//! What kinds of villages there are, how often each is made, and what they are called.

use crate::config::Config;
use crate::list::STYLES;
use crate::rng::Rng;
use std::collections::BTreeMap;

/// Where a village stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Land,
    Sea,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Hamlet,
    Village,
    Town,
    City,
}

pub const SIZES: [Size; 4] = [Size::Hamlet, Size::Village, Size::Town, Size::City];

pub struct Style {
    pub id: &'static str,
    /// What the names of its people start with.
    pub code: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// The item that stands for it in a menu.
    pub icon: &'static str,
    pub level: Level,
    /// Whether pillagers have a camp in its look.
    pub outpost: bool,
    pub sizes: &'static [Size],
}

impl Size {
    pub fn id(self) -> &'static str {
        match self {
            Size::Hamlet => "hamlet",
            Size::Village => "village",
            Size::Town => "town",
            Size::City => "city",
        }
    }

    /// How far it reaches from its heart, in blocks.
    pub fn reach(self) -> f64 {
        match self {
            Size::Hamlet => 40.0,
            Size::Village => 62.0,
            Size::Town => 88.0,
            Size::City => 112.0,
        }
    }

    /// How often it is picked. Much of the land is too steep for the big ones, so the smaller
    /// ones get more spots than this says.
    fn weight(self, c: &Config) -> f64 {
        match self {
            Size::Hamlet => 2.0 * c.villages.hamlet,
            Size::Village => 4.0 * c.villages.village,
            Size::Town => 4.0 * c.villages.town,
            Size::City => 4.0 * c.villages.city,
        }
    }
}

pub fn named(id: &str) -> Option<usize> {
    STYLES.iter().position(|s| s.id == id)
}

pub fn size_named(id: &str) -> Option<Size> {
    SIZES.into_iter().find(|s| s.id() == id)
}

const VANILLA: [&str; 5] = ["plains", "desert", "savanna", "snowy", "taiga"];

/// The sets of Landmarks that villages afloat and below keep off, and by how many chunks from
/// start to start: only the big ones, for there is hardly a spot far from every small one. Those
/// keep off ours, if this plugin is there, and so does Fathoms. A set may be named only if its
/// plugin is there, or the world does not open; these are always there with it.
const LANDMARKS: [(&str, u32); 2] = [("landmarks:large", 9), ("landmarks:colossal", 9)];

/// The structure sets as world files. `running`: the ids of all plugins of the server.
pub fn sets(c: &Config, running: &[String]) -> BTreeMap<String, String> {
    let list = |level: Level| -> Vec<String> {
        STYLES
            .iter()
            .filter(|s| s.level == level)
            .flat_map(|s| s.sizes.iter().map(move |z| (s, *z)))
            .map(|(s, z)| (s, z, z.weight(c) * c.kinds.get(s.id).copied().unwrap_or(1.0)))
            .filter(|(.., w)| *w > 0.0)
            .map(|(s, z, w)| format!("{{\"structure\":\"townsfolk:{}_{}\",\"weight\":{}}}", s.id, z.id(), (w * 10.0).round().max(1.0)))
            .collect()
    };
    let grid = |usual: f64, least: f64| {
        let thin = c.villages.density.sqrt();
        let spacing = (usual / thin).round().clamp(18.0, 400.0);
        // A city is some fifteen chunks wide, whatever the density.
        (spacing, (least / thin).round().clamp(16.0, spacing - 1.0))
    };
    let zones = |of: &[(&str, u32)]| -> String { of.iter().map(|(set, chunks)| format!("{{\"other_set\":\"{set}\",\"chunk_count\":{chunks}}}")).collect::<Vec<_>>().join(",") };
    let mut out = BTreeMap::new();

    let mut land = list(Level::Land);
    if c.villages.vanilla > 0.0 {
        land.extend(VANILLA.iter().map(|v| format!("{{\"structure\":\"minecraft:village_{v}\",\"weight\":{}}}", (c.villages.vanilla * 130.0).round().max(1.0))));
    }
    let (spacing, separation) = grid(36.0, 18.0);
    out.insert(
        "minecraft/worldgen/structure_set/villages.json".into(),
        format!("{{\"structures\":[{}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":10387312}}}}", land.join(",")),
    );

    for (level, on, name, salt, game) in [
        (Level::Sea, c.villages.afloat, "afloat", 604_118_233, &[("minecraft:villages", 14), ("minecraft:ocean_monuments", 9)][..]),
        (Level::Below, c.villages.below, "below", 604_118_310, &[("minecraft:villages", 9), ("minecraft:trial_chambers", 5), ("minecraft:strongholds", 9)][..]),
    ] {
        // Ancient cities lie some 40 blocks deeper, and have so many spots that none would be left.
        // The sets are always there, if need be with nothing in them: Fathoms names one.
        let list = if on { list(level) } else { Vec::new() };
        let (spacing, separation) = if level == Level::Sea { grid(48.0, 28.0) } else { grid(32.0, 20.0) };
        let all: Vec<(&str, u32)> = game.iter().copied().chain(LANDMARKS.into_iter().filter(|_| running.iter().any(|r| r == "landmarks"))).collect();
        out.insert(
            format!("townsfolk/worldgen/structure_set/{name}.json"),
            format!(
                "{{\"structures\":[{}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":{spacing},\"separation\":{separation},\"salt\":{salt},\"exclusion_zone\":{},\"flint:exclusion_zones\":[{}]}}}}",
                list.join(","),
                zones(&all[..1]),
                zones(&all)
            ),
        );
    }

    if c.villages.outposts {
        let mut camps: Vec<String> = STYLES.iter().filter(|s| s.outpost).map(|s| format!("{{\"structure\":\"townsfolk:{}_outpost\",\"weight\":10}}", s.id)).collect();
        // In land that no camp here is meant for, the game's tower.
        camps.push("{\"structure\":\"minecraft:pillager_outpost\",\"weight\":1}".into());
        out.insert(
            "minecraft/worldgen/structure_set/pillager_outposts.json".into(),
            format!(
                "{{\"structures\":[{}],\"placement\":{{\"type\":\"minecraft:random_spread\",\"spacing\":32,\"separation\":8,\"salt\":165745296,\"frequency\":0.25,\"frequency_reduction_method\":\"legacy_type_1\",\"exclusion_zone\":{}}}}}",
                camps.join(","),
                zones(&[("minecraft:villages", 12)])
            ),
        );
    }
    out
}

/// What a new village is called. Nobody has the same name twice as long as there are others.
pub fn call(style: usize, rng: &mut Rng, taken: &[String]) -> String {
    let (starts, ends) = PLACE_NAMES[style];
    let mut name = String::new();
    for _ in 0..40 {
        name = format!("{}{}", pick(starts, rng), pick(ends, rng));
        if !taken.contains(&name) {
            break;
        }
    }
    name
}

pub fn pick<T: Copy>(of: &[T], rng: &mut Rng) -> T {
    of[(rng.next() % of.len() as u64) as usize]
}

type Parts = (&'static [&'static str], &'static [&'static str]);

/// In the order of `STYLES`.
#[rustfmt::skip]
const PLACE_NAMES: [Parts; 18] = [
    (&["Barley", "Hay", "Oak", "Mill", "Church", "Goose", "Long", "Thatch", "Wheat", "Apple"], &["ford", "ton", "ley", "stead", "bridge", "wick", "field"]),
    (&["Axe", "Birch", "Log", "Resin", "Stump", "Alder", "Elder", "Moss", "Hollow", "Fern"], &["fall", "clearing", "wood", "hurst", "den", "shaw", "cut"]),
    (&["Amber", "Copper", "Harvest", "Cider", "Rust", "Maple", "Honey", "Late", "Russet", "Golden"], &["field", "acre", "hill", "barrow", "croft", "stack", "down"]),
    (&["Hana", "Miya", "Aka", "Kawa", "Sora", "Haru", "Yuki", "Mizu", "Nishi", "Taka"], &["mori", "hashi", "zawa", "no", "saki", "tani", "mura"]),
    (&["Bjorn", "Skar", "Ulf", "Hrafn", "Eld", "Stor", "Grim", "Sten", "Tor", "Varg"], &["vik", "heim", "gard", "stad", "dal", "by", "nes"]),
    (&["Isen", "Snø", "Hvit", "Kald", "Vinter", "Rime", "Nord", "Glim", "Frost", "Bre"], &["holt", "fjell", "berg", "vatn", "hus", "mark", "lund"]),
    (&["Qasr ", "Bir ", "Ain ", "Dar ", "Wadi ", "Suq "], &["Zahra", "Mansur", "Halim", "Saffa", "Rimal", "Nakhla", "Yasmin", "Badr", "Tamra", "Sabil"]),
    (&["Uma", "Kisi", "Mba", "Lenga", "Tundu", "Nyo", "Zuri", "Oko", "Sande", "Kilo"], &["ri", "mbe", "wa", "ndo", "tali", "sha", "kora"]),
    (&["Dry", "Last", "Busted", "Lucky", "Rattle", "Whiskey", "Dead Mule", "Two Dollar", "Copper", "Tin Cup"], &[" Gulch", " Creek", " Flats", " Hill", " Bend", " Rock", " Junction"]),
    (&["Tama", "Xil", "Koa", "Bala", "Itza", "Papa", "Chak", "Yaxa", "Tiki", "Uma"], &["nque", "tal", "loa", "pan", "bara", "ché", "tuk"]),
    (&["Frog", "Reed", "Mud", "Heron", "Bog", "Willow", "Eel", "Leech", "Sedge", "Damp"], &["water", "foot", "mire", "end", "moor", "hythe", "bottom"]),
    (&["Dusk", "Raven", "Candle", "Black", "Widow", "Gloam", "Thorn", "Nettle", "Owl", "Sable"], &["mere", "gate", "hollow", "shade", "wold", "spire", "rest"]),
    (&["Pale", "Ash", "Still", "Hush", "Bone", "Lantern", "Grey", "Wan", "Quiet", "White"], &["watch", "wake", "hallow", "post", "moor", "light", "keep"]),
    (&["Cap", "Spore", "Morel", "Button", "Puff", "Gill", "Chanter", "Truffle", "Bolete", "Ink"], &["holm", "ring", "bury", "stool", "ham", "nest", "well"]),
    (&["Salt", "Gull", "Herring", "Anchor", "Cockle", "Tide", "Net", "Storm", "Shell", "Pilot"], &["quay", "haven", "mouth", "bay", "sands", "port", "cove"]),
    (&["Drift", "Bobbing", "Raft", "Keel", "Lee", "Slack", "Buoy", "Plank", "Loose", "Halyard"], &["moor", "end", "stead", "ing", "wake", "holm", "row"]),
    (&["Cairn", "Eagle", "Goat", "Wind", "High", "Scree", "Crag", "Larch", "Horn", "Thin"], &["top", "fell", "ridge", "pass", "stone", "tor", "brow"]),
    (&["Deep", "Coal", "Slag", "Anvil", "Under", "Lode", "Dim", "Iron", "Hammer", "Shale"], &["delve", "hall", "gate", "vault", "stope", "hearth", "reach"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn structures(text: &str) -> usize {
        text.matches("\"structure\":").count()
    }

    #[test]
    fn sets_name_other_plugins_only_when_they_are_there() {
        let c = Config::default();
        let alone = sets(&c, &[]);
        assert_eq!(alone.len(), 4);
        assert!(alone.values().all(|t| !t.contains("landmarks:") && serde_json::from_str::<serde_json::Value>(t).is_ok()));
        let both = sets(&c, &["landmarks".into()]);
        assert_eq!(both["townsfolk/worldgen/structure_set/afloat.json"].matches("other_set").count(), 1 + 2 + 2);
    }

    #[test]
    fn settings_leave_out_what_nobody_wants() {
        let all = structures(&sets(&Config::default(), &[])["minecraft/worldgen/structure_set/villages.json"]);
        let some = Config::parse("[kinds]\noakstead = 0.0\n[villages]\ncity = 0.0\nvanilla = 1.0\nafloat = false\noutposts = false").unwrap();
        let made = sets(&some, &[]);
        assert_eq!(made.len(), 3);
        assert_eq!(structures(&made["townsfolk/worldgen/structure_set/afloat.json"]), 0);
        let cities = STYLES.iter().filter(|s| s.sizes.contains(&Size::City)).count();
        assert_eq!(structures(&made["minecraft/worldgen/structure_set/villages.json"]), all - 4 - (cities - 1) + 5);
    }

    #[test]
    fn every_structure_named_is_a_file() {
        for text in sets(&Config::default(), &[]).values() {
            for id in text.split("\"structure\":\"townsfolk:").skip(1).filter_map(|t| t.split('"').next()) {
                let path = format!("townsfolk/worldgen/structure/{id}.json");
                assert!(crate::files::FILES.iter().any(|(p, _)| *p == path), "{path}");
            }
        }
    }

    #[test]
    fn names_do_not_repeat() {
        let mut rng = Rng::new(7);
        for style in 0..STYLES.len() {
            let mut all = Vec::new();
            for _ in 0..20 {
                let n = call(style, &mut rng, &all);
                assert!(!all.contains(&n) && n.len() < 26, "{n}");
                all.push(n);
            }
        }
    }
}
