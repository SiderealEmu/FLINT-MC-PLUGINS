//! What Tidewright knows about block states, which Flint gives as text
//! (`minecraft:oak_stairs[facing=east,half=bottom]`).

pub const HELM: &str = "tidewright:helm";
pub const SCREW: &str = "tidewright:screw";
/// What stands in a screw's place at sea, where its blades are a model that turns.
pub const SCREW_HOUSING: &str = "tidewright:screw_housing";
pub const RUDDER: &str = "tidewright:rudder";
pub const OAR: &str = "tidewright:oar";
pub const CANVAS: &str = "tidewright:canvas";
pub const TANK: &str = "tidewright:ballast_tank";
pub const PUMP: &str = "tidewright:bilge_pump";
pub const PLATING: &str = "tidewright:plating";
pub const LAMP: &str = "tidewright:deep_lamp";
pub const SOUNDER: &str = "tidewright:sounder";
pub const BOLLARD: &str = "tidewright:bollard";

/// The block's id without its state.
pub fn id(state: &str) -> &str {
    state.split('[').next().unwrap_or(state)
}

/// The id without its namespace.
fn path(state: &str) -> &str {
    let i = id(state);
    i.split_once(':').map_or(i, |(_, p)| p)
}

pub fn prop<'a>(state: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = state.split_once('[')?;
    rest.trim_end_matches(']').split(',').filter_map(|kv| kv.split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| v)
}

/// The state with one of its properties set to something else.
pub fn with(state: &str, name: &str, value: &str) -> String {
    let Some((id, rest)) = state.split_once('[') else { return state.to_string() };
    let list: Vec<String> = rest
        .trim_end_matches(']')
        .split(',')
        .map(|kv| match kv.split_once('=') {
            Some((k, _)) if k == name => format!("{k}={value}"),
            _ => kv.to_string(),
        })
        .collect();
    format!("{id}[{}]", list.join(","))
}

/// The state under another id.
pub fn renamed(state: &str, to: &str) -> String {
    format!("{to}{}", &state[id(state).len()..])
}

pub fn is_screw(state: &str) -> bool {
    matches!(id(state), SCREW | SCREW_HOUSING)
}

/// Create's blaze burner, however hot it is.
pub fn is_burner(state: &str) -> bool {
    id(state).starts_with("create:blaze_burner")
}

pub fn is_canvas(state: &str) -> bool {
    let i = id(state);
    i == CANVAS || (i.starts_with("tidewright:") && i.ends_with("_canvas")) || i == "create:sail_frame" || i == "skywright:sailcloth" || (i.starts_with("create:") && i.ends_with("_sail"))
}

pub fn is_air(state: &str) -> bool {
    matches!(id(state), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

pub fn is_water(state: &str) -> bool {
    matches!(path(state), "water" | "bubble_column" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant") && id(state).starts_with("minecraft:")
}

/// Small growing or lying things a hull brushes aside.
fn is_undergrowth(p: &str) -> bool {
    const PLANTS: &[&str] = &[
        "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "vine", "snow", "fire", "dandelion", "poppy", "sugar_cane", "leaf_litter",
        "lily_pad", "frogspawn", "bush", "firefly_bush", "short_dry_grass", "tall_dry_grass", "glow_lichen", "sea_pickle", "light", "structure_void",
    ];
    PLANTS.contains(&p) || p.ends_with("_tulip") || p.ends_with("_coral") || p.ends_with("_coral_fan") || p.ends_with("_coral_wall_fan")
}

/// Whether a hull can move through a block of the world.
pub fn is_open(state: &str) -> bool {
    is_air(state) || is_water(state) || id(state) == "minecraft:lava" || is_undergrowth(path(state))
}

/// Things a hull breaks as it goes over them, as a boat breaks lily pads: people aboard would
/// run into them otherwise.
pub fn is_brittle(state: &str) -> bool {
    matches!(id(state), "minecraft:lily_pad" | "minecraft:sea_pickle" | "minecraft:snow")
}

/// The land itself, which never becomes part of a ship: a ship that lies on the ground must
/// not take the hill with it.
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
    LAND.contains(&p) || p.ends_with("_ore") || p.ends_with("_leaves") || p.ends_with("_sapling") || p.ends_with("_coral_block")
}

/// Whether a block of a hull keeps water out: whole blocks do, and doors and trapdoors that
/// are shut.
pub fn is_tight(state: &str) -> bool {
    if is_open(state) {
        return false;
    }
    if is_hatch(state) {
        return prop(state, "open") != Some("true");
    }
    let i = id(state);
    if matches!(i, HELM | SCREW | RUDDER | OAR) {
        return false;
    }
    let p = path(state);
    if p.ends_with("_slab") {
        return prop(state, "type") == Some("double");
    }
    const PARTIAL: &[&str] = &[
        "stairs", "fence", "wall", "pane", "bars", "chain", "torch", "lantern", "button", "plate", "sign", "banner", "rail", "carpet", "bed", "head",
        "skull", "candle", "rod", "campfire", "ladder", "lever", "wire", "repeater", "comparator", "hook", "pot", "anvil", "cauldron", "chest",
        "hopper", "stand", "bell", "grindstone", "stonecutter", "lectern", "conduit", "egg", "cake", "scaffolding", "grate", "tripwire", "fan",
        "shelf", "detector", "statue", "cocoa", "roots", "azalea", "dripleaf", "flower", "mushroom", "fungus", "stem", "cobweb", "gate",
        // Create's parts that do not fill their block.
        "shaft", "cogwheel", "belt", "crank", "handle", "gauge", "funnel", "chute", "basin", "depot", "seat", "pipe", "valve", "nozzle", "whistle",
        "engine", "arm", "sail", "burner", "cloth", "link", "flywheel", "wheel", "speedometer", "stressometer",
    ];
    // Whole blocks whose names look like the ones above.
    const WHOLE: &[&str] = &["bookshelf", "mushroom_block", "shroomlight", "redstone_block", "gearbox"];
    if WHOLE.iter().any(|w| p.ends_with(w)) || p == "mushroom_stem" || p.starts_with("encased_") || p.ends_with("_encased_shaft") {
        return true;
    }
    !PARTIAL.iter().any(|w| p.split('_').any(|part| part == *w || part.strip_suffix('s') == Some(w)))
}

/// Doors and trapdoors.
pub fn is_hatch(state: &str) -> bool {
    let p = path(state);
    p.ends_with("door") && prop(state, "open").is_some()
}

fn any(p: &str, words: &[&str]) -> bool {
    words.iter().any(|w| p.contains(w))
}

const METAL: &[&str] = &["iron", "gold", "netherite", "copper", "zinc", "brass", "industrial", "casing", "diamond_block", "emerald_block", "vault", "fluid_tank"];
const STONY: &[&str] = &["stone", "brick", "concrete", "terracotta", "slate", "tuff", "quartz", "prismarine", "purpur", "furnace", "basalt", "obsidian", "andesite", "diorite", "granite"];

/// What a block weighs. The water one block of a hull pushes aside weighs 1, so what weighs
/// less floats by itself.
pub fn weight(state: &str) -> f64 {
    match id(state) {
        PLATING => return 1.15,
        TANK => return 0.8,
        SCREW | SCREW_HOUSING | PUMP | SOUNDER | LAMP => return 1.0,
        RUDDER | OAR => return 0.3,
        HELM => return 0.6,
        _ => {}
    }
    let p = path(state);
    if is_canvas(state) || p.ends_with("_wool") {
        return 0.15;
    }
    if !is_tight(state) {
        return if any(p, METAL) || any(p, STONY) { 0.5 } else { 0.25 };
    }
    if p.contains("glass") {
        0.8
    } else if any(p, METAL) {
        1.3
    } else if any(p, STONY) {
        1.4
    } else {
        0.6
    }
}

/// How much water a block of the hull pushes aside.
pub fn volume(state: &str) -> f64 {
    if is_hatch(state) {
        0.3
    } else if is_tight(state) {
        1.0
    } else {
        0.25
    }
}

/// How far below the surface a block of the outer hull holds the sea out, in blocks.
pub fn rated(state: &str) -> f64 {
    let p = path(state);
    if id(state) == PLATING {
        return 160.0;
    }
    if is_canvas(state) || p.ends_with("_wool") {
        return 4.0;
    }
    if p.contains("obsidian") || p.contains("netherite") {
        return 200.0;
    }
    if id(state).starts_with("tidewright:") {
        return 96.0;
    }
    if p.contains("glass") {
        return if p == "tinted_glass" { 64.0 } else { 40.0 };
    }
    if any(p, &["iron", "brass", "industrial"]) {
        return 80.0;
    }
    if any(p, METAL) {
        return 60.0;
    }
    if any(p, STONY) { 36.0 } else { 18.0 }
}

/// A block's name for people: `oak_planks` is "Oak Planks".
pub fn name(state: &str) -> String {
    path(state)
        .split('_')
        .map(|w| w.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &w[c.len_utf8()..]))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_keeps_water_out() {
        for s in [
            "minecraft:oak_planks", "minecraft:glass", "minecraft:oak_slab[type=double,waterlogged=false]", "create:andesite_casing", PLATING, TANK,
            "minecraft:oak_door[facing=east,half=lower,open=false]", "minecraft:iron_trapdoor[open=false,half=top]", "create:gearbox[axis=y]",
            "create:andesite_encased_shaft[axis=x]", "create:encased_chain_drive[axis=x]", "tidewright:screw_housing[facing=north]",
            "create:fluid_tank", "create:creative_motor[facing=up]",
        ] {
            assert!(is_tight(s), "{s}");
        }
        for s in [
            "minecraft:oak_slab[type=bottom]", "minecraft:oak_door[facing=east,half=lower,open=true]", "minecraft:oak_fence", "create:shaft[axis=x]",
            "create:large_cogwheel[axis=x]", "minecraft:chest[facing=north]", "minecraft:water[level=0]", "minecraft:air", "create:steam_engine[facing=up]",
            "minecraft:iron_bars", OAR,
        ] {
            assert!(!is_tight(s), "{s}");
        }
    }

    #[test]
    fn states_change_one_property_at_a_time() {
        assert_eq!(with("a:b[x=1,open=false]", "open", "true"), "a:b[x=1,open=true]");
        assert_eq!(renamed("tidewright:screw[facing=up]", SCREW_HOUSING), "tidewright:screw_housing[facing=up]");
        assert_eq!(name("minecraft:oak_planks[a=b]"), "Oak Planks");
    }

    #[test]
    fn wood_floats_and_iron_goes_deep() {
        assert!(weight("minecraft:oak_planks") < 1.0 && weight("minecraft:iron_block") > 1.0);
        assert!(rated("minecraft:oak_planks") < rated("minecraft:glass") && rated("minecraft:iron_block") < rated(PLATING));
        assert!(is_open("minecraft:kelp_plant") && is_land("minecraft:sand") && !is_land("minecraft:oak_planks"));
    }
}
