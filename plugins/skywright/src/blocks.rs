//! What Skywright knows about block states, which Flint gives as text
//! (`minecraft:oak_stairs[facing=east,half=bottom]`).

pub const HELM: &str = "skywright:helm";
pub const BENCH: &str = "skywright:bench";
pub const EMBER_BOX: &str = "skywright:ember_box";
pub const SAILCLOTH: &str = "skywright:sailcloth";
pub const AIRSCREW: &str = "skywright:airscrew";
pub const CLATTER_ENGINE: &str = "skywright:clatter_engine";
pub const MAINSPRING: &str = "skywright:mainspring";
pub const BUOYSTONE: &str = "skywright:buoystone";
pub const FIN: &str = "skywright:fin";
pub const WHEEL: &str = "skywright:road_wheel";
pub const CHOCK: &str = "skywright:chock";
pub const TELEGRAPH: &str = "skywright:telegraph";
pub const WEATHERGLASS: &str = "skywright:weatherglass";
pub const LOOKOUT: &str = "skywright:harbour_lookout";
pub const BELL: &str = "skywright:harbour_bell";

/// The block's id without its state.
pub fn id(state: &str) -> &str {
    // (By bytes, as every ship asks this of her working parts in each tick.)
    &state[..state.bytes().position(|b| b == b'[').unwrap_or(state.len())]
}

/// Powderkeg's guns, which that plugin loads and fires (`gun`, asked by whoever clicks on one aboard).
pub fn is_gun(state: &str) -> bool {
    matches!(id(state), "powderkeg:cannon" | "powderkeg:mortar" | "powderkeg:swivel_gun" | "powderkeg:rocket_rack")
}

/// The id without its namespace.
fn path(state: &str) -> &str {
    let i = id(state);
    i.split_once(':').map_or(i, |(_, p)| p)
}

/// The properties of a state, in order.
pub fn props(state: &str) -> Vec<(&str, &str)> {
    let Some((_, rest)) = state.split_once('[') else { return Vec::new() };
    rest.trim_end_matches(']').split(',').filter_map(|kv| kv.split_once('=')).collect()
}

pub fn prop<'a>(state: &'a str, name: &str) -> Option<&'a str> {
    props(state).into_iter().find(|(k, _)| *k == name).map(|(_, v)| v)
}

pub fn is_air(state: &str) -> bool {
    matches!(id(state), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

fn is_fluid(state: &str) -> bool {
    matches!(id(state), "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column")
}

/// Small growing or lying things a hull brushes aside.
fn is_undergrowth(p: &str) -> bool {
    const PLANTS: &[&str] = &[
        "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "seagrass", "tall_seagrass", "kelp", "kelp_plant", "vine", "snow", "fire",
        "dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "oxeye_daisy", "cornflower", "lily_of_the_valley", "sunflower", "lilac",
        "rose_bush", "peony", "sugar_cane", "leaf_litter", "wildflowers", "bush", "firefly_bush", "short_dry_grass", "tall_dry_grass",
        "crimson_roots", "warped_roots", "nether_sprouts", "glow_lichen", "sweet_berry_bush", "torchflower", "pink_petals",
    ];
    PLANTS.contains(&p) || p.ends_with("_tulip")
}

/// Whether a hull can move through a block of the world.
pub fn is_open(state: &str) -> bool {
    is_air(state) || is_fluid(state) || is_undergrowth(path(state))
}

/// The land itself, which never becomes part of a ship: a ship standing on the ground
/// must not take the hill with it.
pub fn is_land(state: &str) -> bool {
    if is_open(state) {
        return true;
    }
    let p = path(state);
    const LAND: &[&str] = &[
        "grass_block", "dirt", "coarse_dirt", "rooted_dirt", "podzol", "mycelium", "dirt_path", "farmland", "mud", "clay", "sand", "red_sand",
        "gravel", "stone", "granite", "diorite", "andesite", "deepslate", "tuff", "calcite", "dripstone_block", "pointed_dripstone", "bedrock",
        "sandstone", "red_sandstone", "terracotta", "ice", "packed_ice", "blue_ice", "frosted_ice", "snow_block", "powder_snow", "moss_block",
        "moss_carpet", "pale_moss_block", "netherrack", "soul_sand", "soul_soil", "basalt", "blackstone", "magma_block", "crimson_nylium",
        "warped_nylium", "end_stone", "obsidian", "crying_obsidian", "nether_portal", "end_portal", "end_portal_frame", "end_gateway", "spawner",
        "trial_spawner", "vault", "cactus", "bamboo", "sculk", "sculk_vein", "barrier", "command_block", "chain_command_block",
        "repeating_command_block", "structure_block", "jigsaw", "reinforced_deepslate", "moving_piston",
    ];
    LAND.contains(&p) || p.ends_with("_ore") || p.ends_with("_leaves") || p.ends_with("_sapling")
}

/// Skywright's blocks that belong to the harbour and never to a ship.
pub fn stays(state: &str) -> bool {
    matches!(id(state), CHOCK | LOOKOUT | BELL)
}

/// Whether a block fills its whole space: it holds hot air in, and hides what is behind it
/// (glass holds air but hides nothing, see `hides`).
pub fn is_full(state: &str) -> bool {
    if is_open(state) || id(state) == WHEEL {
        return false;
    }
    let p = path(state);
    if p.ends_with("_slab") {
        return prop(state, "type") == Some("double");
    }
    const PARTIAL: &[&str] = &[
        "stairs", "fence", "wall", "door", "trapdoor", "pane", "bars", "chain", "torch", "lantern", "button", "plate", "sign", "banner", "rail",
        "carpet", "bed", "head", "skull", "candle", "rod", "campfire", "ladder", "lever", "wire", "repeater", "comparator", "hook", "pot", "anvil",
        "cauldron", "chest", "hopper", "stand", "bell", "grindstone", "stonecutter", "lectern", "conduit", "egg", "cake", "scaffolding", "grate",
        "table_cloth", "tripwire", "coral", "fan", "shelf", "daylight_detector", "statue", "cocoa", "roots", "azalea", "dripleaf", "flower", "mushroom",
        "fungus", "crop", "wheat", "carrots", "potatoes", "beetroots", "stem", "lily_pad", "cobweb",
    ];
    // Whole blocks whose names look like the ones above.
    const WHOLE: &[&str] = &["bookshelf", "chiseled_bookshelf", "mushroom_block", "coral_block", "shroomlight", "pumpkin", "redstone_block"];
    if WHOLE.iter().any(|w| p.ends_with(w)) || p == "mushroom_stem" || p.ends_with("fungus_block") {
        return true;
    }
    !PARTIAL.iter().any(|w| p.split('_').any(|part| part == *w || part.strip_suffix('s') == Some(w)) || p.ends_with(w))
}

/// Whether a block hides the one behind it.
pub fn hides(state: &str) -> bool {
    let p = path(state);
    is_full(state) && !p.contains("glass") && !p.ends_with("_leaves") && !matches!(p, "slime_block" | "honey_block" | "ice")
}

/// What a block weighs. A plank is 1.
pub fn weight(state: &str) -> f64 {
    let p = path(state);
    match id(state) {
        SAILCLOTH => return 0.15,
        FIN | BENCH => return 0.5,
        BUOYSTONE => return 0.5,
        TELEGRAPH | WEATHERGLASS | WHEEL => return 1.0,
        AIRSCREW => return 1.5,
        EMBER_BOX | HELM => return 2.0,
        MAINSPRING | CLATTER_ENGINE => return 4.0,
        _ => {}
    }
    if p.ends_with("_wool") {
        return 0.3;
    }
    if !is_full(state) {
        return 0.4;
    }
    const HEAVY: &[&str] = &["iron_block", "gold_block", "netherite_block", "lead", "copper", "diamond_block", "emerald_block"];
    const STONY: &[&str] = &["stone", "brick", "concrete", "terracotta", "slate", "tuff", "quartz", "prismarine", "purpur", "furnace", "basalt"];
    if HEAVY.iter().any(|w| p.contains(w)) {
        6.0
    } else if STONY.iter().any(|w| p.contains(w)) {
        3.0
    } else {
        1.0
    }
}

/// Blocks that spill what they hold when they are taken away, whoever takes them.
pub fn spills(state: &str) -> bool {
    let p = path(state);
    matches!(p, "jukebox" | "decorated_pot" | "chiseled_bookshelf" | "lectern" | "campfire" | "soul_campfire" | "flower_pot") || p.ends_with("_shelf")
}

/// When to take a block away as its ship is launched, lowest first, so that nothing falls
/// off as an item (the ship already carries it): beds and doors by the half that takes the
/// other along quietly, then what hangs on other blocks, then what may hold it up.
pub fn lift_order(state: &str) -> u8 {
    let p = path(state);
    const LEANS: &[&str] = &[
        "torch", "lantern", "button", "plate", "sign", "banner", "rail", "carpet", "candle", "lever", "wire", "repeater", "comparator", "hook",
        "tripwire", "ladder", "bell", "pot", "fan", "coral", "cocoa", "conduit", "cake", "egg", "stand", "rod", "scaffolding", "flower", "mushroom",
        "fungus", "roots", "azalea", "dripleaf", "stem", "crop",
    ];
    if is_full(state) {
        return 4;
    }
    match (prop(state, "part"), prop(state, "half")) {
        (Some("head"), _) => return 0,
        (Some(_), _) => return 1,
        (_, Some("lower")) => return 0,
        (_, Some("upper")) => return 1,
        _ => {}
    }
    if LEANS.iter().any(|w| p.split('_').any(|part| part == *w)) { 2 } else { 3 }
}

const COMPASS: [&str; 4] = ["north", "east", "south", "west"];

fn turned(way: &str, quarters: i32) -> Option<&'static str> {
    let i = COMPASS.iter().position(|c| *c == way)? as i32;
    Some(COMPASS[(i + quarters).rem_euclid(4) as usize])
}

/// A block state turned clockwise (seen from above) by quarter turns, as the ship it is on
/// has turned.
pub fn turn(state: &str, quarters: i32) -> String {
    let q = quarters.rem_euclid(4);
    let ps = props(state);
    if q == 0 || ps.is_empty() {
        return state.to_string();
    }
    let mut out: Vec<(String, String)> = Vec::with_capacity(ps.len());
    for (k, v) in ps {
        // A fence's `north=true` becomes its `east=true`.
        let key = turned(k, q).map_or(k.to_string(), String::from);
        let value = match k {
            "facing" | "horizontal_facing" => turned(v, q).map_or(v.to_string(), String::from),
            "axis" if q % 2 == 1 => match v {
                "x" => "z".into(),
                "z" => "x".into(),
                _ => v.to_string(),
            },
            "rotation" => v.parse::<i32>().map_or(v.to_string(), |r| (r + 4 * q).rem_euclid(16).to_string()),
            // A rail: `north_south`, `ascending_east`, `south_west`. Stairs' shapes
            // (`inner_left`) have no compass words and stay.
            "shape" => turn_rail(v, q),
            _ => v.to_string(),
        };
        out.push((key, value));
    }
    let list: Vec<String> = out.into_iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!("{}[{}]", id(state), list.join(","))
}

fn turn_rail(shape: &str, q: i32) -> String {
    let Some((a, b)) = shape.split_once('_') else { return shape.to_string() };
    match (turned(a, q), turned(b, q)) {
        (None, Some(b)) => format!("{a}_{b}"),
        (Some(a), Some(b)) => {
            // Rails name north or south first, and `east_west` is always that way round.
            let first = |s: &str| matches!(s, "north" | "south");
            match (a, b) {
                ("south", "north") => "north_south".into(),
                ("west", "east") => "east_west".into(),
                (a, b) if !first(a) && first(b) => format!("{b}_{a}"),
                (a, b) => format!("{a}_{b}"),
            }
        }
        _ => shape.to_string(),
    }
}

/// How long an item burns, in furnace ticks (a piece of coal: 1600).
pub fn fuel(item: &str) -> Option<f64> {
    Some(match item {
        "minecraft:coal" | "minecraft:charcoal" => 1600.0,
        "minecraft:coal_block" => 16000.0,
        "minecraft:blaze_rod" => 2400.0,
        "minecraft:lava_bucket" => 20000.0,
        "minecraft:dried_kelp_block" => 4000.0,
        i if i.ends_with("_planks") || i.ends_with("_log") => 300.0,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_turn_with_the_ship() {
        assert_eq!(turn("minecraft:furnace[facing=north,lit=false]", 1), "minecraft:furnace[facing=east,lit=false]");
        assert_eq!(turn("minecraft:furnace[facing=west,lit=false]", 1), "minecraft:furnace[facing=north,lit=false]");
        assert_eq!(turn("minecraft:dispenser[facing=up,triggered=false]", 3), "minecraft:dispenser[facing=up,triggered=false]");
        assert_eq!(turn("minecraft:oak_log[axis=x]", 1), "minecraft:oak_log[axis=z]");
        assert_eq!(turn("minecraft:oak_log[axis=x]", 2), "minecraft:oak_log[axis=x]");
        assert_eq!(turn("minecraft:oak_sign[rotation=14]", 1), "minecraft:oak_sign[rotation=2]");
        assert_eq!(
            turn("minecraft:oak_fence[east=true,north=false,south=false,west=false]", 1),
            "minecraft:oak_fence[south=true,east=false,west=false,north=false]"
        );
        assert_eq!(turn("minecraft:rail[shape=north_south]", 1), "minecraft:rail[shape=east_west]");
        assert_eq!(turn("minecraft:rail[shape=ascending_east]", 1), "minecraft:rail[shape=ascending_south]");
        assert_eq!(turn("minecraft:rail[shape=south_east]", 1), "minecraft:rail[shape=south_west]");
        assert_eq!(turn("minecraft:oak_stairs[facing=east,shape=inner_left]", 2), "minecraft:oak_stairs[facing=west,shape=inner_left]");
        assert_eq!(turn("minecraft:stone", 1), "minecraft:stone");
    }

    #[test]
    fn four_quarter_turns_change_nothing() {
        for s in ["minecraft:rail[shape=north_west]", "minecraft:rail[shape=south_east]", "minecraft:rail[shape=east_west]", "minecraft:oak_log[axis=z]"] {
            let mut t = s.to_string();
            for _ in 0..4 {
                t = turn(&t, 1);
            }
            assert_eq!(t, s);
        }
    }

    #[test]
    fn what_hangs_on_something_goes_first() {
        let n = |s: &str| lift_order(s);
        assert!(n("minecraft:torch") < n("minecraft:oak_fence[east=false]"));
        assert!(n("minecraft:lantern[hanging=true]") < n("minecraft:iron_chain[axis=y]"));
        assert!(n("minecraft:oak_fence") < n("minecraft:oak_planks"));
        assert!(n("minecraft:oak_door[half=lower]") < n("minecraft:oak_door[half=upper]"));
        assert!(n("minecraft:red_bed[part=head]") < n("minecraft:red_bed[part=foot]"));
        assert!(n("minecraft:redstone_wire[power=0]") < n("minecraft:oak_slab[type=bottom]"));
    }

    #[test]
    fn what_is_land_and_what_is_full() {
        for s in ["minecraft:grass_block[snowy=false]", "minecraft:stone", "minecraft:oak_leaves[distance=1]", "minecraft:water[level=0]", "minecraft:iron_ore"] {
            assert!(is_land(s), "{s}");
        }
        for s in ["minecraft:oak_planks", "minecraft:stone_bricks", "skywright:helm[facing=north]", "minecraft:chest[facing=north]"] {
            assert!(!is_land(s), "{s}");
        }
        for s in ["minecraft:oak_planks", "minecraft:white_wool", "minecraft:glass", "skywright:sailcloth", "minecraft:bookshelf", "minecraft:oak_slab[type=double]"] {
            assert!(is_full(s), "{s}");
        }
        for s in ["minecraft:oak_fence", "minecraft:oak_slab[type=top]", "minecraft:chest", "minecraft:iron_bars", "minecraft:wall_torch", "minecraft:oak_stairs", "minecraft:air", "minecraft:oak_door"] {
            assert!(!is_full(s), "{s}");
        }
        assert!(!hides("minecraft:glass") && hides("minecraft:oak_planks"));
    }
}
