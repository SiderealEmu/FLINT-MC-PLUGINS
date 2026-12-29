//! What the plugin adds to the game: blocks, items, recipes, loot and models. Flint builds
//! both editions' resource packs from this.

use crate::assets::png;
use flint_plugin::prelude::*;

/// Waystone styles: (name, what players call it, the block it is made from).
pub const STYLES: [(&str, &str, &str); 10] = [
    ("stone", "Waystone", "minecraft:stone_bricks"),
    ("mossy", "Mossy Waystone", "minecraft:mossy_stone_bricks"),
    ("sandstone", "Sandstone Waystone", "minecraft:cut_sandstone"),
    ("deepslate", "Deepslate Waystone", "minecraft:deepslate_bricks"),
    ("blackstone", "Blackstone Waystone", "minecraft:polished_blackstone_bricks"),
    ("end", "End Stone Waystone", "minecraft:end_stone_bricks"),
    ("nether", "Nether Brick Waystone", "minecraft:nether_bricks"),
    ("purpur", "Purpur Waystone", "minecraft:purpur_block"),
    ("prismarine", "Prismarine Waystone", "minecraft:prismarine_bricks"),
    ("mud", "Mud Brick Waystone", "minecraft:mud_bricks"),
];

pub const DYES: [(&str, &str, &str); 16] = [
    ("white", "White", "§f"),
    ("orange", "Orange", "§6"),
    ("magenta", "Magenta", "§d"),
    ("light_blue", "Light Blue", "§b"),
    ("yellow", "Yellow", "§e"),
    ("lime", "Lime", "§a"),
    ("pink", "Pink", "§d"),
    ("gray", "Gray", "§8"),
    ("light_gray", "Light Gray", "§7"),
    ("cyan", "Cyan", "§3"),
    ("purple", "Purple", "§5"),
    ("blue", "Blue", "§9"),
    ("brown", "Brown", "§6"),
    ("green", "Green", "§2"),
    ("red", "Red", "§c"),
    ("black", "Black", "§8"),
];

pub const WARP_STONE: &str = "waystones:warp_stone";
pub const WARP_DUST: &str = "waystones:warp_dust";
pub const DORMANT_SHARD: &str = "waystones:dormant_shard";
pub const ATTUNED_SHARD: &str = "waystones:attuned_shard";
pub const BLANK_SCROLL: &str = "waystones:blank_scroll";
pub const BOUND_SCROLL: &str = "waystones:bound_scroll";
pub const RETURN_SCROLL: &str = "waystones:return_scroll";
pub const WARP_SCROLL: &str = "waystones:warp_scroll";
pub const PORTAL_SCROLL: &str = "waystones:portal_scroll";
pub const TETHER_FEATHER: &str = "waystones:tether_feather";
pub const MEMORIAL_CHARM: &str = "waystones:memorial_charm";
pub const WARP_PLATE: &str = "waystones:warp_plate";
pub const PORTAL_MODEL: &str = "waystones:portal";
pub const MEMORIAL_MODEL: &str = "waystones:memorial";

/// The items `/waystones give` hands out besides the blocks.
pub const ITEMS: [&str; 11] = [
    "warp_stone",
    "warp_dust",
    "dormant_shard",
    "attuned_shard",
    "blank_scroll",
    "bound_scroll",
    "return_scroll",
    "warp_scroll",
    "portal_scroll",
    "tether_feather",
    "memorial_charm",
];

/// A block of this plugin, by what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A waystone of a style (its place in `STYLES`); `top` is the upper half.
    Way { style: u8, top: bool },
    /// A sharestone of a colour (its place in `DYES`).
    Share { color: u8, top: bool },
    /// A portstone: plain, or of a colour.
    Port(Option<u8>),
    Plate,
}

impl Part {
    pub fn parse(block: &str) -> Option<Part> {
        let name = block.split('[').next()?.strip_prefix("waystones:")?;
        if name == "warp_plate" {
            return Some(Part::Plate);
        }
        if name == "portstone" {
            return Some(Part::Port(None));
        }
        let (name, top) = name.strip_suffix("_top").map_or((name, false), |n| (n, true));
        let dye = |c: &str| DYES.iter().position(|d| d.0 == c).map(|i| i as u8);
        if let Some(c) = name.strip_suffix("_portstone") {
            return dye(c).map(|c| Part::Port(Some(c)));
        }
        if let Some(c) = name.strip_suffix("_sharestone") {
            return dye(c).map(|color| Part::Share { color, top });
        }
        let style = if name == "waystone" { "stone" } else { name.strip_suffix("_waystone")? };
        STYLES.iter().position(|s| s.0 == style).map(|i| Part::Way { style: i as u8, top })
    }

    /// Its block id (and its item's).
    pub fn id(self) -> String {
        let name = match self {
            Part::Way { style: 0, .. } => "waystone".to_string(),
            Part::Way { style, .. } => format!("{}_waystone", STYLES[style as usize].0),
            Part::Share { color, .. } => format!("{}_sharestone", DYES[color as usize].0),
            Part::Port(None) => "portstone".to_string(),
            Part::Port(Some(c)) => format!("{}_portstone", DYES[c as usize].0),
            Part::Plate => "warp_plate".to_string(),
        };
        format!("waystones:{name}{}", if self.is_top() { "_top" } else { "" })
    }

    pub fn is_top(self) -> bool {
        matches!(self, Part::Way { top: true, .. } | Part::Share { top: true, .. })
    }

    /// The same stone's lower or upper half.
    pub fn half(self, top: bool) -> Part {
        match self {
            Part::Way { style, .. } => Part::Way { style, top },
            Part::Share { color, .. } => Part::Share { color, top },
            p => p,
        }
    }

    /// It stands two blocks tall.
    pub fn tall(self) -> bool {
        matches!(self, Part::Way { .. } | Part::Share { .. })
    }

    /// What players call it.
    pub fn title(self) -> String {
        match self {
            Part::Way { style, .. } => STYLES[style as usize].1.to_string(),
            Part::Share { color, .. } => format!("{} Sharestone", DYES[color as usize].1),
            Part::Port(None) => "Portstone".into(),
            Part::Port(Some(c)) => format!("{} Portstone", DYES[c as usize].1),
            Part::Plate => "Warp Plate".into(),
        }
    }

    /// The model that floats over it.
    pub fn crystal(self) -> Option<String> {
        match self {
            Part::Way { .. } => Some("waystones:crystal".into()),
            Part::Share { color, .. } => Some(format!("waystones:crystal_{}", DYES[color as usize].0)),
            _ => None,
        }
    }

    pub fn every() -> Vec<Part> {
        let mut all = Vec::new();
        for style in 0..STYLES.len() as u8 {
            all.push(Part::Way { style, top: false });
        }
        for color in 0..DYES.len() as u8 {
            all.push(Part::Share { color, top: false });
        }
        all.push(Part::Port(None));
        all.extend((0..DYES.len() as u8).map(|c| Part::Port(Some(c))));
        all.push(Part::Plate);
        all
    }
}

fn block(part: Part) -> CustomBlock {
    let (side, cap) = match part {
        Part::Way { style, top } => {
            let s = STYLES[style as usize].0;
            (format!("{s}_{}", if top { "head" } else { "foot" }), format!("{s}_cap"))
        }
        Part::Share { color, top } => {
            let c = DYES[color as usize].0;
            (format!("share_{c}_{}", if top { "head" } else { "foot" }), format!("share_{c}_cap"))
        }
        Part::Port(c) => {
            let c = c.map_or("plain", |c| DYES[c as usize].0);
            (format!("port_{c}_side"), format!("port_{c}_cap"))
        }
        Part::Plate => ("plate_side".into(), "plate_top".into()),
    };
    let id = part.id();
    let b = CustomBlock::new(id.trim_start_matches("waystones:"), &part.title(), png(&side)).top(png(&cap)).bottom(png(if part == Part::Plate { "plate_side" } else { &cap }));
    // The plugin drops waystones, sharestones and plates itself, with their names on.
    match part {
        Part::Port(_) => b.hardness(3.0).blast_resistance(1200.0).light(7),
        Part::Plate => b.hardness(2.5).blast_resistance(1200.0).light(5).drops_nothing(),
        _ => b.hardness(5.0).blast_resistance(1200.0).light(if part.is_top() { 10 } else { 4 }).drops_nothing(),
    }
}

fn item(name: &str, title: &str) -> CustomItem {
    CustomItem::new(name, title, png(name))
}

macro_rules! icons {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../assets/icons/", $name, ".png")) as &[u8])),*]
    };
}

/// The plugin's own pictures on its pages (`tools/gen_panel_icons.py` draws them).
pub const ICONS: [(&str, &[u8]); 6] = icons!["waystone" "sharestone" "portstone" "plate" "soul" "go"];

pub fn content() -> Content {
    let c = feats::content(Content::new(), "waystones", "minecraft:block/polished_blackstone_bricks", &crate::advancements::all());
    let mut c = panels::content(c, "waystones", &ICONS, &panels::looks::STONE)
        .item(item("warp_stone", "Warp Stone").max_stack(1).glint())
        .item(item("warp_dust", "Warp Dust"))
        .item(item("dormant_shard", "Dormant Shard"))
        .item(item("attuned_shard", "Attuned Shard").max_stack(16).glint())
        .item(item("blank_scroll", "Blank Scroll").max_stack(16))
        .item(item("bound_scroll", "Bound Scroll").max_stack(16))
        .item(item("return_scroll", "Return Scroll").max_stack(16))
        .item(item("warp_scroll", "Warp Scroll").max_stack(16))
        .item(item("portal_scroll", "Portal Scroll").max_stack(16))
        .item(item("tether_feather", "Tether Feather").max_stack(1))
        .item(item("memorial_charm", "Memorial Charm").max_stack(1));
    for part in Part::every() {
        c = c.block(block(part));
        if part.tall() {
            c = c.block(block(part.half(true)));
        }
    }
    let crystal = include_str!("../assets/crystal.json");
    c = c.model(CustomModel::new("crystal", crystal).texture("c", png("crystal_waystone")));
    for (dye, _, _) in DYES {
        c = c.model(CustomModel::new(&format!("crystal_{dye}"), crystal).texture("c", png(&format!("crystal_{dye}"))));
    }
    c = c
        .model(CustomModel::new("portal", include_str!("../assets/portal.json")).texture("ring", png("portal_ring")).texture("pane", png("portal_pane")))
        .model(CustomModel::new("memorial", include_str!("../assets/memorial.json")).texture("stone", png("memorial_stone")).texture("light", png("memorial_light")));

    // ----- recipes -----
    c = c
        .recipe(CustomRecipe::shapeless("warp_dust", &["minecraft:ender_pearl", "minecraft:amethyst_shard"]).makes(WARP_DUST, 4))
        .recipe(
            CustomRecipe::shaped("warp_stone", &["APA", "PEP", "APA"])
                .key('A', "minecraft:amethyst_shard")
                .key('P', "minecraft:ender_pearl")
                .key('E', "minecraft:emerald")
                .makes(WARP_STONE, 1),
        )
        .recipe(CustomRecipe::shapeless("dormant_shard", &["minecraft:flint", WARP_DUST, WARP_DUST]).makes(DORMANT_SHARD, 1))
        .recipe(
            CustomRecipe::shaped("warp_plate", &["SWS", "WDW", "SWS"])
                .key('S', "minecraft:stone_bricks")
                .key('W', WARP_DUST)
                .key('D', DORMANT_SHARD)
                .makes(WARP_PLATE, 1),
        )
        .recipe(
            CustomRecipe::shaped("portstone", &["SWS", "SPS", "SOS"])
                .key('S', "minecraft:smooth_stone")
                .key('W', WARP_DUST)
                .key('P', "minecraft:ender_pearl")
                .key('O', "minecraft:obsidian")
                .makes("waystones:portstone", 1),
        )
        .recipe(CustomRecipe::shaped("blank_scroll", &["GFG", "PPP"]).key('G', "minecraft:gold_nugget").key('F', "minecraft:feather").key('P', "minecraft:paper").makes(BLANK_SCROLL, 3))
        .recipe(CustomRecipe::shaped("return_scroll", &["GIG", "PPP"]).key('G', "minecraft:gold_nugget").key('I', "minecraft:ink_sac").key('P', "minecraft:paper").makes(RETURN_SCROLL, 3))
        .recipe(
            CustomRecipe::shaped("warp_scroll", &["GEG", "GIG", "PPP"])
                .key('G', "minecraft:gold_nugget")
                .key('E', "minecraft:ender_pearl")
                .key('I', "minecraft:ink_sac")
                .key('P', "minecraft:paper")
                .makes(WARP_SCROLL, 3),
        )
        .recipe(
            CustomRecipe::shaped("portal_scroll", &["AEA", "AIA", "PPP"])
                .key('A', "minecraft:amethyst_shard")
                .key('E', "minecraft:ender_pearl")
                .key('I', "minecraft:ink_sac")
                .key('P', "minecraft:paper")
                .makes(PORTAL_SCROLL, 3),
        )
        .recipe(
            CustomRecipe::shapeless("tether_feather", &["minecraft:feather", "minecraft:amethyst_shard", "minecraft:gold_nugget", "minecraft:ink_sac"])
                .makes(TETHER_FEATHER, 1),
        )
        .recipe(
            CustomRecipe::shaped("memorial_charm", &["GGG", "ADA", "GGG"])
                .key('G', "minecraft:gold_nugget")
                .key('A', "minecraft:amethyst_shard")
                .key('D', "minecraft:deepslate")
                .makes(MEMORIAL_CHARM, 1),
        );
    for (i, (style, _, from)) in STYLES.iter().enumerate() {
        c = c.recipe(
            CustomRecipe::shaped(&format!("{style}_waystone"), &[" S ", "SWS", "OOO"])
                .key('S', from)
                .key('W', WARP_STONE)
                .key('O', "minecraft:obsidian")
                .makes(&Part::Way { style: i as u8, top: false }.id(), 1),
        );
    }
    for (i, (dye, _, _)) in DYES.iter().enumerate() {
        let dye_item = format!("minecraft:{dye}_dye");
        c = c
            .recipe(
                CustomRecipe::shaped(&format!("{dye}_sharestone"), &["SDS", "SWS", "OOO"])
                    .key('S', "minecraft:smooth_stone")
                    .key('D', &dye_item)
                    .key('W', WARP_STONE)
                    .key('O', "minecraft:obsidian")
                    .makes(&Part::Share { color: i as u8, top: false }.id(), 1),
            )
            .recipe(CustomRecipe::shapeless(&format!("{dye}_portstone"), &["waystones:portstone", &dye_item]).makes(&Part::Port(Some(i as u8)).id(), 1));
    }

    // ----- loot -----
    for (table, chance) in [
        ("minecraft:chests/simple_dungeon", 0.3),
        ("minecraft:chests/abandoned_mineshaft", 0.25),
        ("minecraft:chests/stronghold_library", 0.5),
        ("minecraft:chests/village/village_cartographer", 0.4),
        ("minecraft:chests/desert_pyramid", 0.2),
        ("minecraft:chests/end_city_treasure", 0.3),
    ] {
        c = c.loot(
            LootChange::table(table).add(
                LootPool::new().item(RETURN_SCROLL, 1..=3, 4).item(WARP_SCROLL, 1..=2, 3).item(WARP_DUST, 1..=4, 3).item(DORMANT_SHARD, 1..=1, 1).chance(chance),
            ),
        );
    }
    c
}

/// What an item put into a stone does to everyone who arrives there.
pub enum Arrival {
    /// An effect, its seconds and level.
    Give(&'static str, u32, u8),
    /// Takes every effect away.
    Cleanse,
    Feed,
}

pub const MODIFIERS: [(&str, &str, Arrival); 17] = [
    ("minecraft:feather", "Slow Falling", Arrival::Give("minecraft:slow_falling", 10, 0)),
    ("minecraft:sugar", "Speed", Arrival::Give("minecraft:speed", 15, 0)),
    ("minecraft:rabbit_foot", "Jump Boost", Arrival::Give("minecraft:jump_boost", 15, 1)),
    ("minecraft:magma_cream", "Fire Resistance", Arrival::Give("minecraft:fire_resistance", 20, 0)),
    ("minecraft:turtle_scute", "Resistance", Arrival::Give("minecraft:resistance", 10, 0)),
    ("minecraft:ghast_tear", "Regeneration", Arrival::Give("minecraft:regeneration", 8, 0)),
    ("minecraft:golden_carrot", "Night Vision", Arrival::Give("minecraft:night_vision", 30, 0)),
    ("minecraft:pufferfish", "Water Breathing", Arrival::Give("minecraft:water_breathing", 30, 0)),
    ("minecraft:blaze_powder", "Strength", Arrival::Give("minecraft:strength", 10, 0)),
    ("minecraft:glow_berries", "Glowing", Arrival::Give("minecraft:glowing", 15, 0)),
    ("minecraft:milk_bucket", "Clears effects", Arrival::Cleanse),
    ("minecraft:cake", "Feeds", Arrival::Feed),
    ("minecraft:ink_sac", "Blindness", Arrival::Give("minecraft:blindness", 5, 0)),
    ("minecraft:cobweb", "Slowness", Arrival::Give("minecraft:slowness", 10, 1)),
    ("minecraft:poisonous_potato", "Poison", Arrival::Give("minecraft:poison", 5, 0)),
    ("minecraft:wither_rose", "Wither", Arrival::Give("minecraft:wither", 5, 0)),
    ("minecraft:fermented_spider_eye", "Weakness", Arrival::Give("minecraft:weakness", 15, 0)),
];

pub fn modifier(item: &str) -> Option<&'static (&'static str, &'static str, Arrival)> {
    MODIFIERS.iter().find(|m| m.0 == item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_reads_back() {
        for p in Part::every() {
            assert_eq!(Part::parse(&p.id()), Some(p));
            assert_eq!(Part::parse(&p.half(true).id()), Some(p.half(true)));
        }
        assert_eq!(Part::parse("minecraft:stone"), None);
        assert_eq!(Part::parse("waystones:odd_waystone"), None);
    }

    #[test]
    fn content_has_what_it_names() {
        let c = content();
        let mut names: Vec<String> = c.items.iter().map(|i| i.name.clone()).chain(c.blocks.iter().map(|b| b.name.clone())).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "a name is used twice");
        for i in ITEMS {
            assert!(names.iter().any(|n| n == i), "{i}");
        }
        for r in &c.recipes {
            assert!(names.iter().any(|n| format!("waystones:{n}") == r.output), "{}", r.output);
        }
    }
}
