//! What there is to say about a block besides its name.

use flint_plugin::{ToolKind, ToolLevel};

/// A block state in its parts: `minecraft:wheat[age=3]`.
pub struct State<'a> {
    pub id: &'a str,
    props: &'a str,
}

impl<'a> State<'a> {
    pub fn new(state: &'a str) -> State<'a> {
        let (id, props) = state.split_once('[').unwrap_or((state, ""));
        State { id, props: props.trim_end_matches(']') }
    }

    pub fn get(&self, name: &str) -> Option<&'a str> {
        self.props.split(',').filter_map(|p| p.split_once('=')).find(|p| p.0.trim() == name).map(|p| p.1.trim())
    }

    fn number(&self, name: &str) -> Option<u32> {
        self.get(name)?.parse().ok()
    }
}

/// Blocks that are there but not to be seen: naming them would only puzzle.
pub fn unseen(id: &str) -> bool {
    matches!(id, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:barrier" | "minecraft:light" | "minecraft:structure_void" | "minecraft:moving_piston")
}

/// Blocks whose details are in their data and not in their state.
pub fn has_data(id: &str) -> bool {
    matches!(id, "minecraft:furnace" | "minecraft:blast_furnace" | "minecraft:smoker" | "minecraft:brewing_stand" | "minecraft:spawner")
}

/// Something to say about a block, and how far it is (0 to 1), if it is on its way somewhere.
pub type Detail = (String, Option<f32>);

/// What a block is doing. `data` is its data as SNBT, for those that `has_data`.
pub fn detail(s: &State, data: Option<&str>) -> Option<Detail> {
    let grown = |oldest: u32| {
        let part = (s.number("age")? as f32 / oldest as f32).min(1.0);
        Some((if part >= 1.0 { "Fully grown".to_string() } else { format!("{:.0}% grown", part * 100.0) }, Some(part)))
    };
    let level = |prop: &str, most: u32, what: &str| {
        let n = s.number(prop)?;
        Some((format!("{what} {n}/{most}"), Some((n as f32 / most as f32).min(1.0))))
    };
    // The crops of our plugin Homegrown.
    if s.id.starts_with("homegrown:") && s.id.ends_with("_seeds") {
        return grown(3);
    }
    match s.id.strip_prefix("minecraft:")? {
        "wheat" | "carrots" | "potatoes" | "melon_stem" | "pumpkin_stem" => grown(7),
        "beetroots" | "nether_wart" | "sweet_berry_bush" => grown(3),
        "cocoa" | "torchflower_crop" => grown(2),
        "pitcher_crop" => grown(4),
        "beehive" | "bee_nest" => level("honey_level", 5, "Honey"),
        "composter" => match s.number("level")? {
            8 => Some(("Bone meal ready".into(), Some(1.0))),
            n => Some((format!("Filled {n}/7"), Some(n as f32 / 7.0))),
        },
        "water_cauldron" | "powder_snow_cauldron" => level("level", 3, "Filled"),
        "respawn_anchor" => level("charges", 4, "Charges"),
        "cake" => {
            let left = 7u32.saturating_sub(s.number("bites")?);
            Some((format!("{left}/7 slices"), Some(left as f32 / 7.0)))
        }
        "redstone_wire" | "daylight_detector" | "target" => level("power", 15, "Power"),
        "repeater" => Some((format!("Delay {}", s.number("delay")?), None)),
        "comparator" => Some((if s.get("mode")? == "subtract" { "Mode: Subtract" } else { "Mode: Compare" }.into(), None)),
        "note_block" => Some((format!("Note {}", s.number("note")?), None)),
        "farmland" => Some((if s.number("moisture")? > 0 { "Moist" } else { "Dry" }.into(), None)),
        "furnace" | "blast_furnace" | "smoker" => {
            let (done, whole) = (number_in(data?, "cooking_time_spent")?, number_in(data?, "cooking_total_time")?);
            on_its_way(done, whole, "smelted")
        }
        "brewing_stand" => {
            let left = number_in(data?, "BrewTime")?;
            if left <= 0 { None } else { on_its_way(400 - left, 400, "brewed") }
        }
        "spawner" => {
            // `SpawnData:{entity:{id:"minecraft:zombie"}}`
            let (_, rest) = data?.split_once("SpawnData")?;
            let kind = rest.split_once("minecraft:")?.1;
            let end = kind.find(|c: char| !(c.is_ascii_lowercase() || c == '_')).unwrap_or(kind.len());
            Some((crate::names::entity(&kind[..end]), None))
        }
        _ => None,
    }
}

/// In steps of 5%: nobody sees less, and each step is sent.
fn on_its_way(done: i32, whole: i32, what: &str) -> Option<Detail> {
    if done <= 0 || whole <= 0 {
        return None;
    }
    let step = (done.min(whole) * 20) / whole;
    Some((format!("{}% {what}", step * 5), Some(step as f32 / 20.0)))
}

/// A whole number in SNBT by its key.
fn number_in(data: &str, key: &str) -> Option<i32> {
    let rest = data.split_once(key)?.1.trim_start_matches('"').trim_start().strip_prefix(':')?.trim_start();
    let end = rest.find(|c: char| c != '-' && !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// How the tool in a player's hand does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// The right one, and good enough.
    Right,
    /// The block would drop nothing.
    Wrong,
    /// It works, only slowly; or nobody can tell (a plugin's own tool).
    Neither,
}

/// The kinds of tools, with the item tag of each.
pub const KINDS: [(ToolKind, &str, &str); 5] = [
    (ToolKind::Pickaxe, "minecraft:pickaxes", "Pickaxe"),
    (ToolKind::Axe, "minecraft:axes", "Axe"),
    (ToolKind::Shovel, "minecraft:shovels", "Shovel"),
    (ToolKind::Hoe, "minecraft:hoes", "Hoe"),
    (ToolKind::Sword, "minecraft:swords", "Sword"),
];

fn rank(l: ToolLevel) -> u8 {
    match l {
        ToolLevel::Hand => 0,
        ToolLevel::Wood => 1,
        ToolLevel::Stone => 2,
        ToolLevel::Iron => 3,
        ToolLevel::Diamond => 4,
    }
}

/// What to call the tool a block needs.
pub fn tool_name(kind: ToolKind, needs: ToolLevel) -> String {
    let name = KINDS.iter().find(|k| k.0 == kind).map_or("Tool", |k| k.2);
    match needs {
        ToolLevel::Hand | ToolLevel::Wood => name.to_string(),
        ToolLevel::Stone => format!("Stone {name}"),
        ToolLevel::Iron => format!("Iron {name}"),
        ToolLevel::Diamond => format!("Diamond {name}"),
    }
}

/// Whether what a player holds does for a block. `same_kind`: it is the block's kind of tool.
pub fn fit(held: Option<&str>, same_kind: bool, needs: ToolLevel) -> Fit {
    if !same_kind {
        return if needs == ToolLevel::Hand { Fit::Neither } else { Fit::Wrong };
    }
    let Some(tool) = held.and_then(|h| h.strip_prefix("minecraft:")) else {
        return if rank(needs) <= 1 { Fit::Right } else { Fit::Neither };
    };
    let level = match tool.split('_').next() {
        Some("stone" | "copper") => 2,
        Some("iron") => 3,
        Some("diamond" | "netherite") => 4,
        _ => 1,
    };
    if level >= rank(needs) { Fit::Right } else { Fit::Wrong }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(state: &str, data: Option<&str>) -> Option<Detail> {
        detail(&State::new(state), data)
    }

    #[test]
    fn blocks_say_what_they_do() {
        assert_eq!(say("minecraft:stone", None), None);
        assert_eq!(say("minecraft:wheat[age=7]", None), Some(("Fully grown".into(), Some(1.0))));
        assert_eq!(say("homegrown:corn_seeds[age=3]", None), Some(("Fully grown".into(), Some(1.0))));
        assert_eq!(say("minecraft:cocoa[age=1,facing=north]", None), Some(("50% grown".into(), Some(0.5))));
        assert_eq!(say("minecraft:composter[level=8]", None).unwrap().0, "Bone meal ready");
        assert_eq!(say("minecraft:cake[bites=3]", None).unwrap().0, "4/7 slices");
        assert_eq!(say("minecraft:furnace[lit=true]", Some("{cooking_time_spent:104,cooking_total_time:200}")), Some(("50% smelted".into(), Some(0.5))));
        assert_eq!(say("minecraft:furnace[lit=false]", Some("{cooking_time_spent:0,cooking_total_time:200}")), None);
        assert_eq!(say("minecraft:brewing_stand", Some("{BrewTime:100}")).unwrap().0, "75% brewed");
        assert_eq!(say("minecraft:spawner", Some("{SpawnData:{entity:{id:\"minecraft:cave_spider\"}}}")).unwrap().0, "Cave Spider");
    }

    #[test]
    fn tools_do_or_do_not() {
        use ToolLevel::*;
        assert_eq!(fit(Some("minecraft:iron_pickaxe"), true, Iron), Fit::Right);
        assert_eq!(fit(Some("minecraft:stone_pickaxe"), true, Iron), Fit::Wrong);
        assert_eq!(fit(Some("minecraft:golden_pickaxe"), true, Stone), Fit::Wrong);
        assert_eq!(fit(None, false, Wood), Fit::Wrong);
        assert_eq!(fit(None, false, Hand), Fit::Neither);
        assert_eq!(fit(Some("gems:ruby_pickaxe"), true, Diamond), Fit::Neither);
        assert_eq!(tool_name(ToolKind::Pickaxe, Iron), "Iron Pickaxe");
        assert_eq!(tool_name(ToolKind::Axe, Hand), "Axe");
    }
}
