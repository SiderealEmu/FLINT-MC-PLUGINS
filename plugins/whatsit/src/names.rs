//! What blocks and mobs are called. A server is not told their names, but nearly every name
//! is its id in words; the tables hold the others.

/// Blocks of the game whose name is not their id in words.
const BLOCKS: &[(&str, &str)] = &[
    ("bamboo_sapling", "Bamboo Shoot"),
    ("big_dripleaf_stem", "Big Dripleaf"),
    ("comparator", "Redstone Comparator"),
    ("deepslate_lapis_ore", "Deepslate Lapis Lazuli Ore"),
    ("hay_block", "Hay Bale"),
    ("jack_o_lantern", "Jack o'Lantern"),
    ("jigsaw", "Jigsaw Block"),
    ("lapis_block", "Block of Lapis Lazuli"),
    ("lapis_ore", "Lapis Lazuli Ore"),
    ("potted_azalea_bush", "Potted Azalea"),
    ("potted_flowering_azalea_bush", "Potted Flowering Azalea"),
    ("redstone_wire", "Redstone Dust"),
    ("repeater", "Redstone Repeater"),
    ("smooth_quartz", "Smooth Quartz Block"),
    ("spawner", "Monster Spawner"),
    ("stripped_bamboo_block", "Block of Stripped Bamboo"),
    ("tnt", "TNT"),
    ("vine", "Vines"),
    ("waxed_copper_block", "Waxed Block of Copper"),
    ("wheat", "Wheat Crops"),
];

/// `iron_block` is a "Block of Iron"; `slime_block` is a "Slime Block".
const BLOCK_OF: &[&str] = &["amethyst", "bamboo", "coal", "copper", "diamond", "emerald", "gold", "iron", "netherite", "quartz", "raw_copper", "raw_gold", "raw_iron", "redstone", "resin"];

const ENTITIES: &[(&str, &str)] = &[
    ("chest_minecart", "Minecart with Chest"),
    ("command_block_minecart", "Minecart with Command Block"),
    ("furnace_minecart", "Minecart with Furnace"),
    ("hopper_minecart", "Minecart with Hopper"),
    ("spawner_minecart", "Minecart with Monster Spawner"),
    ("tnt", "Primed TNT"),
    ("tnt_minecart", "Minecart with TNT"),
];

/// The same for blocks of our own plugins. A test holds this against their sources.
const OURS: &[(&str, &str)] = &[
    ("create:andesite_alloy_block", "Block of Andesite Alloy"),
    ("create:andesite_table_cloth", "Andesite Table Cover"),
    ("create:belt", "Mechanical Belt"),
    ("create:belt_pulley", "Mechanical Belt"),
    ("create:blaze_burner_kindled", "Blaze Burner (Kindled)"),
    ("create:blaze_burner_seething", "Blaze Burner (Seething)"),
    ("create:bound_cardboard_block", "Bound Block of Cardboard"),
    ("create:brass_block", "Block of Brass"),
    ("create:brass_table_cloth", "Brass Table Cover"),
    ("create:content_observer", "Smart Observer"),
    ("create:contraption_controls_off", "Contraption Controls"),
    ("create:controls", "Train Controls"),
    ("create:copper_backtank_block", "Copper Backtank"),
    ("create:copper_table_cloth", "Copper Table Cover"),
    ("create:experience_block", "Block of Experience"),
    ("create:lit_blaze_burner_soul", "Lit Blaze Burner (Soul)"),
    ("create:mysterious_cuckoo_clock", "Cuckoo Clock"),
    ("create:netherite_backtank_block", "Netherite Backtank"),
    ("create:powered_shaft", "Shaft"),
    ("create:railway_casing", "Train Casing"),
    ("create:raw_zinc_block", "Block of Raw Zinc"),
    ("create:rose_quartz_block", "Block of Rose Quartz"),
    ("create:rose_quartz_lamp_lit", "Rose Quartz Lamp"),
    ("create:sail_frame", "Windmill Sail Frame"),
    ("create:sideways_belt", "Mechanical Belt"),
    ("create:sideways_belt_pulley", "Mechanical Belt"),
    ("create:stockpile_switch", "Threshold Switch"),
    ("create:track", "Train Track"),
    ("create:track_observer", "Train Observer"),
    ("create:track_signal", "Train Signal"),
    ("create:track_station", "Train Station"),
    ("create:water_wheel_structure", "Large Water Wheel"),
    ("create:white_sail", "Windmill Sail"),
    ("create:zinc_block", "Block of Zinc"),
    ("lastlight:dust", "Pale Dust"),
    ("lastlight:starmetal_block", "Block of Starmetal"),
    ("skywright:bench", "Crew Bench"),
    ("skywright:telegraph", "Order Telegraph"),
    ("threshold:veil", "Far Sky"),
    ("tidewright:helm", "Ship's Wheel"),
    ("tidewright:plating", "Pressure Plating"),
    ("tidewright:screw", "Ship's Screw"),
    ("tidewright:sounder", "Echo Sounder"),
    ("waystones:end_waystone", "End Stone Waystone"),
    ("waystones:mud_waystone", "Mud Brick Waystone"),
    ("waystones:nether_waystone", "Nether Brick Waystone"),
];

fn find(table: &[(&'static str, &'static str)], id: &str) -> Option<String> {
    table.iter().find(|n| n.0 == id).map(|n| n.1.to_string())
}

/// `lily_of_the_valley`: "Lily of the Valley".
pub fn in_words(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for (n, word) in id.split(['_', '/']).filter(|w| !w.is_empty()).enumerate() {
        if n > 0 {
            out.push(' ');
        }
        if n > 0 && matches!(word, "of" | "the" | "on" | "a" | "with" | "and") {
            out.push_str(word);
        } else {
            let mut letters = word.chars();
            out.extend(letters.next().map(|c| c.to_ascii_uppercase()));
            out.push_str(letters.as_str());
        }
    }
    out
}

/// What a plugin is called: most go by their id, which has no capitals.
pub fn plugin(name: &str) -> String {
    match name {
        "uniquemobs" => "Unique Mobs".to_string(),
        "biometitles" => "Biome Titles".to_string(),
        n if n.contains(|c: char| c.is_uppercase()) => n.to_string(),
        n => in_words(&n.replace('-', "_")),
    }
}

/// The namespace and the rest of an id.
pub fn split(id: &str) -> (&str, &str) {
    id.split_once(':').unwrap_or(("minecraft", id))
}

/// What a block is called, by its id without the state.
pub fn block(id: &str) -> String {
    let (space, name) = split(id);
    if space != "minecraft" {
        // Waystones are two blocks high.
        let id = if space == "waystones" { id.trim_end_matches("_top") } else { id };
        let name = split(id).1;
        return find(OURS, id).unwrap_or_else(|| in_words(name));
    }
    if let Some(n) = find(BLOCKS, name) {
        return n;
    }
    if let Some(of) = name.strip_suffix("_block").filter(|n| BLOCK_OF.contains(n)) {
        return format!("Block of {}", in_words(of));
    }
    if let Some(candle) = name.strip_suffix("_cake").filter(|n| n.ends_with("candle")) {
        return format!("Cake with {}", in_words(candle));
    }
    // Silverfish hide in blocks that look like others, and this does not give them away.
    let name = name.strip_prefix("infested_").unwrap_or(name);
    // The same thing on a wall: `oak_wall_sign`, `wall_torch`.
    let name = if name.ends_with("_wall") { name.to_string() } else { name.replacen("wall_", "", 1) };
    // The lower parts of vines and kelp.
    let name = match name.strip_suffix("_plant") {
        Some(n @ ("kelp" | "cave_vines" | "twisting_vines" | "weeping_vines")) => n,
        _ => &name,
    };
    in_words(name)
}

/// What a kind of mob or vehicle is called.
pub fn entity(id: &str) -> String {
    let (space, name) = split(id);
    if space == "minecraft" {
        if let Some(n) = find(ENTITIES, name) {
            return n;
        }
        for vehicle in ["boat", "raft"] {
            if let Some(wood) = name.strip_suffix(vehicle).and_then(|n| n.strip_suffix("_chest_")) {
                return format!("{} {} with Chest", in_words(wood), in_words(vehicle));
            }
        }
    }
    in_words(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_the_games_own() {
        for (id, name) in [
            ("minecraft:stone", "Stone"),
            ("minecraft:lily_of_the_valley", "Lily of the Valley"),
            ("minecraft:iron_block", "Block of Iron"),
            ("minecraft:raw_iron_block", "Block of Raw Iron"),
            ("minecraft:slime_block", "Slime Block"),
            ("minecraft:light_blue_candle_cake", "Cake with Light Blue Candle"),
            ("minecraft:candle_cake", "Cake with Candle"),
            ("minecraft:oak_wall_sign", "Oak Sign"),
            ("minecraft:wall_torch", "Torch"),
            ("minecraft:cobblestone_wall", "Cobblestone Wall"),
            ("minecraft:infested_stone_bricks", "Stone Bricks"),
            ("minecraft:cave_vines_plant", "Cave Vines"),
            ("minecraft:chorus_plant", "Chorus Plant"),
            ("minecraft:tnt", "TNT"),
            ("create:track_station", "Train Station"),
            ("waystones:mossy_waystone", "Mossy Waystone"),
        ] {
            assert_eq!(block(id), name);
        }
        assert_eq!((plugin("create"), plugin("my-shop"), plugin("BigShop")), ("Create".into(), "My Shop".into(), "BigShop".into()));
        assert_eq!(entity("minecraft:zombie"), "Zombie");
        assert_eq!(entity("minecraft:dark_oak_chest_boat"), "Dark Oak Boat with Chest");
        assert_eq!(entity("minecraft:bamboo_chest_raft"), "Bamboo Raft with Chest");
    }

    /// Every block another plugin here adds with its name written out is called that.
    #[test]
    fn blocks_of_our_plugins_have_their_own_names() {
        let mut seen = 0;
        for plugin in std::fs::read_dir("..").unwrap().flatten() {
            let space = plugin.file_name().into_string().unwrap();
            let Ok(files) = std::fs::read_dir(plugin.path().join("src")) else { continue };
            for file in files.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "rs")) {
                let text = std::fs::read_to_string(file.path()).unwrap();
                for part in text.split("CustomBlock::new(").skip(1) {
                    let mut words = part.trim_start().splitn(5, '"');
                    if let (Some(""), Some(id), Some(", "), Some(name)) = (words.next(), words.next(), words.next(), words.next()) {
                        assert_eq!(block(&format!("{space}:{id}")), name, "{space}:{id}");
                        seen += 1;
                    }
                }
            }
        }
        assert!(seen > 50, "only {seen} blocks found");
    }

    /// The same for every block there is, those with a name put together too: held against the
    /// names in the pack a server with all the plugins makes for Bedrock (`texts/en_US.lang`;
    /// `tools/join_test.sh` keeps the pack), when WHATSIT_LANG names that file.
    #[test]
    fn blocks_have_the_names_in_the_pack() {
        let Ok(file) = std::env::var("WHATSIT_LANG") else { return };
        let text = std::fs::read_to_string(file).unwrap();
        let all: Vec<(&str, &str)> = text.lines().filter_map(|l| l.strip_prefix("tile.")?.split_once(".name=")).collect();
        let wrong: Vec<String> = all.iter().filter(|(id, name)| block(id) != name.trim()).map(|(id, name)| format!("{id}: {name}")).collect();
        assert!(!all.is_empty() && wrong.is_empty(), "{} of {} are called something else: {wrong:#?}", wrong.len(), all.len());
    }
}
