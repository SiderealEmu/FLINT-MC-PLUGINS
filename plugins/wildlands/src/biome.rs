//! What a biome is made of, and the words `list.rs` describes one with.

use crate::json::*;
use crate::shapes::{self, Mix, Shape};
use crate::trees::tree;
use serde_json::{Map, Value, json};

/// The generation steps things are put in at (vanilla's `GenerationStep.Decoration`).
pub mod step {
    pub const LAKES: usize = 1;
    pub const ROCKS: usize = 2;
    pub const ORES: usize = 6;
    pub const CAVES: usize = 7;
    pub const PLANTS: usize = 9;
    pub const COUNT: usize = 11;
}

/// The animals and monsters of a biome.
#[derive(Clone, Copy, PartialEq)]
pub enum Mobs {
    Plains,
    Forest,
    Taiga,
    Snow,
    SnowForest,
    Desert,
    Savanna,
    Jungle,
    Swamp,
    Meadow,
    Mountain,
    SnowPeak,
    Beach,
    Mushroom,
    Ocean,
    ColdOcean,
    WarmOcean,
    Cave,
    WetCave,
    SpiderCave,
}

/// The ground of a biome. Each entry is a block, or `block:low..high` for where a noise is
/// between the two (`block@noise:low..high` names one of vanilla's noises; it is `surface`
/// otherwise). The first that fits is the ground.
#[derive(Clone, Default)]
pub struct Ground {
    pub top: Vec<&'static str>,
    pub under: &'static str,
    /// Further down, below `under`.
    pub deep: Option<&'static str>,
    /// Where the land is steep.
    pub steep: Option<&'static str>,
    /// The ground below water.
    pub wet: Option<&'static str>,
}

#[derive(Clone)]
pub struct Biome {
    pub id: &'static str,
    /// The vanilla biome it is most like: it gets that one's tags (structures, villages,
    /// mob variants), and stands in for it where the owner turns this one off.
    pub like: &'static str,
    pub temperature: f32,
    pub downfall: f32,
    pub mobs: Mobs,
    pub grass: Option<&'static str>,
    pub foliage: Option<&'static str>,
    pub water: &'static str,
    /// How many blocks one sees under water.
    pub sight: f32,
    pub fog: Option<&'static str>,
    pub sky: Option<&'static str>,
    pub music: Option<&'static str>,
    pub ground: Option<Ground>,
    /// A cave biome's rock: blocks where a 3D noise is between two values.
    pub rock: Vec<(&'static str, f32, f32)>,
    pub mountain: bool,
    /// Placed features: step, name within the biome, content.
    pub features: Vec<(usize, String, Value)>,
    /// Structure templates the features use.
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn biome(id: &'static str, like: &'static str, temperature: f32, downfall: f32, mobs: Mobs) -> Biome {
    Biome {
        id,
        like,
        temperature,
        downfall,
        mobs,
        grass: None,
        foliage: None,
        water: "#3f76e4",
        sight: 72.0,
        fog: None,
        sky: None,
        music: None,
        ground: None,
        rock: Vec::new(),
        mountain: false,
        features: Vec::new(),
        files: Vec::new(),
    }
}

/// Plants that need no soil checked by a sapling: what trees may stand on in dry places.
const DRY_SOIL: [&str; 12] =
    ["sand", "red_sand", "coarse_dirt", "gravel", "grass_block", "dirt", "podzol", "terracotta", "sandstone", "red_sandstone", "mud", "moss_block"];

/// Plants that are whole blocks: no rule of the game keeps them on the ground.
pub const FRUIT: [&str; 2] = ["pumpkin", "melon"];

const FRUIT_SOIL: [&str; 6] = ["grass_block", "dirt", "coarse_dirt", "podzol", "mud", "moss_block"];

impl Biome {
    /// Grass and leaves in this colour.
    pub fn green(mut self, grass: &'static str, foliage: &'static str) -> Self {
        (self.grass, self.foliage) = (Some(grass), Some(foliage));
        self
    }

    pub fn water(mut self, color: &'static str) -> Self {
        self.water = color;
        self
    }

    /// How many blocks one sees under water: 96 is the game's own, less is murky.
    pub fn sight(mut self, blocks: f32) -> Self {
        self.sight = blocks;
        self
    }

    pub fn fog(mut self, color: &'static str) -> Self {
        self.fog = Some(color);
        self
    }

    pub fn sky(mut self, color: &'static str) -> Self {
        self.sky = Some(color);
        self
    }

    pub fn music(mut self, name: &'static str) -> Self {
        self.music = Some(name);
        self
    }

    /// Emeralds and silverfish below, as in vanilla's mountains.
    pub fn mountain(mut self) -> Self {
        self.mountain = true;
        self
    }

    pub fn ground(mut self, top: &[&'static str], under: &'static str) -> Self {
        self.ground = Some(Ground { top: top.to_vec(), under, ..Default::default() });
        self
    }

    pub fn deep(mut self, block: &'static str) -> Self {
        self.ground.as_mut().expect("ground first").deep = Some(block);
        self
    }

    pub fn steep(mut self, block: &'static str) -> Self {
        let g = self.ground.get_or_insert_with(|| Ground { top: vec!["grass_block"], under: "dirt", ..Default::default() });
        g.steep = Some(block);
        self
    }

    pub fn wet(mut self, block: &'static str) -> Self {
        self.ground.as_mut().expect("ground first").wet = Some(block);
        self
    }

    pub fn rock(mut self, bands: &[(&'static str, f32, f32)]) -> Self {
        self.rock = bands.to_vec();
        self
    }

    fn place(mut self, step: usize, label: &str, feature: Value, placement: Vec<Value>) -> Self {
        let n = self.features.iter().filter(|f| f.0 == step).count();
        self.features.push((step, format!("{}{n}_{label}", ["a", "lake", "rock", "c", "d", "e", "ore", "cave", "i", "plant", "k"][step]), json!({"feature": feature, "placement": placement})));
        self
    }

    fn trees_on(self, per_chunk: f32, trees: &[(&str, i32)], soil: Value) -> Self {
        let feature = if let [(one, _)] = trees {
            tree(one)
        } else {
            let options: Vec<Value> = trees.iter().map(|(t, w)| json!({"data": {"feature": tree(t), "placement": []}, "weight": w})).collect();
            json!({"type": "minecraft:weighted_random_selector", "features": options})
        };
        self.place(step::PLANTS, "trees", feature, vec![rate(per_chunk), square(), dry(), heightmap("OCEAN_FLOOR"), soil, here()])
    }

    /// Trees by weight, so many a chunk, on soil.
    pub fn trees(self, per_chunk: f32, trees: &[(&str, i32)]) -> Self {
        self.trees_on(per_chunk, trees, only(json!({"type": "minecraft:would_survive", "state": state("oak_sapling[stage=0]")})))
    }

    /// Trees that also stand on sand, gravel and the like.
    pub fn dry_trees(self, per_chunk: f32, trees: &[(&str, i32)]) -> Self {
        self.trees_on(per_chunk, trees, on(&DRY_SOIL))
    }

    /// Trees that also stand in water this deep.
    pub fn wet_trees(self, per_chunk: f32, trees: &[(&str, i32)], deep: i32) -> Self {
        let options: Vec<Value> = trees.iter().map(|(t, w)| json!({"data": {"feature": tree(t), "placement": []}, "weight": w})).collect();
        let feature = json!({"type": "minecraft:weighted_random_selector", "features": options});
        let filter = json!({"type": "minecraft:surface_water_depth_filter", "max_water_depth": deep});
        self.place(step::PLANTS, "trees", feature, vec![rate(per_chunk), square(), filter, heightmap("OCEAN_FLOOR"), on(&DRY_SOIL), here()])
    }

    /// Patches of small plants by weight: patches a chunk, tries in each, how wide.
    pub fn plants(self, per_chunk: f32, tries: i32, spread: i32, plants: &[(&str, i32)]) -> Self {
        let mut p = vec![rate(per_chunk), square(), heightmap("MOTION_BLOCKING"), here()];
        p.extend(scatter(tries, spread, 3));
        p.push(only(air()));
        // The game lets these stand on anything, and on nothing.
        if plants.iter().any(|(plant, _)| FRUIT.contains(plant)) {
            p.push(on(&FRUIT_SOIL));
        }
        self.place(step::PLANTS, "plants", json!({"type": "minecraft:simple_block", "to_place": pick(plants)}), p)
    }

    /// The same, with flowers of one kind side by side: a field that changes from place to
    /// place.
    pub fn field(self, per_chunk: f32, tries: i32, flowers: &[&str]) -> Self {
        let mut p = vec![rate(per_chunk), square(), heightmap("MOTION_BLOCKING"), here()];
        p.extend(scatter(tries, 7, 3));
        p.push(only(air()));
        let provider = json!({"type": "minecraft:noise", "noise": {"base_amplitude": 0.955388882960065, "base_octave": 0}, "scale": 0.02, "seed": 2345,
            "states": flowers.iter().map(|f| state(f)).collect::<Vec<_>>()});
        self.place(step::PLANTS, "field", json!({"type": "minecraft:simple_block", "to_place": provider}), p)
    }

    /// Plants that grow upward block by block (sugar cane, cactus, bamboo).
    pub fn stalks(self, per_chunk: f32, tries: i32, block: &str, lo: i32, hi: i32) -> Self {
        let mut p = vec![rate(per_chunk), square(), heightmap("MOTION_BLOCKING"), here()];
        p.extend(scatter(tries, 6, 2));
        p.push(only(json!({"type": "minecraft:all_of", "predicates": [air(), {"type": "minecraft:would_survive", "state": state(block)}]})));
        let feature = json!({"type": "minecraft:block_column", "direction": "up", "allowed_placement": air(), "prioritize_tip": false,
            "layers": [{"height": between(lo, hi), "provider": state(block)}]});
        self.place(step::PLANTS, "stalks", feature, p)
    }

    /// Lily pads.
    pub fn lilies(self, per_chunk: f32) -> Self {
        let mut p = vec![rate(per_chunk), square(), heightmap("WORLD_SURFACE_WG"), here()];
        p.extend(scatter(10, 7, 3));
        p.push(only(air()));
        self.place(step::PLANTS, "lilies", json!({"type": "minecraft:simple_block", "to_place": state("lily_pad")}), p)
    }

    /// Plants on the bottom of the water.
    pub fn sea(self, tries: i32, feature: &str) -> Self {
        self.place(step::PLANTS, "sea", Value::from(full(feature)), vec![rate(tries as f32), square(), heightmap("OCEAN_FLOOR"), here()])
    }

    /// Round patches of ground that change the soil (and stay where water and rock are).
    pub fn patch(self, per_chunk: f32, block: &str, lo: i32, hi: i32, of: &[&str]) -> Self {
        let of: Vec<String> = of.iter().map(|b| full(b)).collect();
        let feature = json!({"type": "minecraft:disk", "half_height": 1, "radius": between(lo, hi), "state_provider": state(block),
            "target": {"type": "minecraft:matching_blocks", "blocks": of}});
        self.place(step::ROCKS, "patch", feature, vec![rate(per_chunk), square(), heightmap("OCEAN_FLOOR_WG"), up(-1), here()])
    }

    /// A shape of rock on the ground: one in so many chunks, or so many a chunk.
    pub fn shape(self, per_chunk: f32, name: &str, shape: Shape, mix: Mix) -> Self {
        self.shape_at(per_chunk, name, shape, mix, "OCEAN_FLOOR_WG", vec![dry()])
    }

    /// The same on the sea floor.
    pub fn sunken(self, per_chunk: f32, name: &str, shape: Shape, mix: Mix) -> Self {
        self.shape_at(per_chunk, name, shape, mix, "OCEAN_FLOOR_WG", vec![])
    }

    /// Land high above the ground.
    pub fn floating(self, per_chunk: f32, name: &str, shape: Shape, mix: Mix, lo: i32, hi: i32) -> Self {
        let mut b = self.shape_at(per_chunk, name, shape, mix, "WORLD_SURFACE_WG", vec![]);
        let feature = &mut b.features.last_mut().expect("just placed").2["feature"];
        *feature = shapes::lifted(feature, lo, hi);
        b
    }

    fn shape_at(mut self, per_chunk: f32, name: &str, shape: Shape, mix: Mix, map: &str, then: Vec<Value>) -> Self {
        let (files, feature) = shapes::formation(&format!("{}/{name}", self.id), shape, mix, 4);
        self.files.extend(files);
        let mut p = vec![rate(per_chunk), square(), heightmap(map)];
        p.splice(2..2, then.iter().filter(|v| v["type"] == "minecraft:surface_water_depth_filter").cloned());
        if let Shape::Pond(r) | Shape::Terraces(r) = shape {
            p.push(level(r));
        }
        p.push(here());
        p.extend(then.into_iter().filter(|v| v["type"] != "minecraft:surface_water_depth_filter"));
        self.place(step::ROCKS, name, feature, p)
    }

    /// Palms and other trees that are drawn rather than grown.
    pub fn drawn_trees(mut self, per_chunk: f32, name: &str, shape: Shape, mix: Mix) -> Self {
        let (files, feature) = shapes::formation(&format!("{}/{name}", self.id), shape, mix, 4);
        self.files.extend(files);
        self.place(step::PLANTS, name, feature, vec![rate(per_chunk), square(), dry(), heightmap("OCEAN_FLOOR"), on(&DRY_SOIL), here()])
    }

    /// One of the game's own features on the ground.
    pub fn game(self, step: usize, per_chunk: f32, feature: &str) -> Self {
        let label = feature.replace('/', "_");
        self.place(step, &label, Value::from(full(feature)), vec![rate(per_chunk), square(), heightmap("MOTION_BLOCKING"), here()])
    }

    /// Points of ice or rock as in the ice spikes, of another block.
    pub fn spikes(self, per_chunk: f32, block: &str, on: &[&str]) -> Self {
        let on: Vec<String> = on.iter().map(|b| full(b)).collect();
        let feature = json!({"type": "minecraft:spike", "state": state(block), "can_place_on": {"type": "minecraft:matching_blocks", "blocks": on},
            "can_replace": {"type": "minecraft:any_of", "predicates": [air(), {"type": "minecraft:matching_blocks", "blocks": on}]}});
        self.place(step::ROCKS, "spikes", feature, vec![rate(per_chunk), square(), heightmap("MOTION_BLOCKING"), here()])
    }

    // ----- caves -----

    /// Patches of ground on a cave's floor or ceiling, with plants on them.
    pub fn cave_patch(self, tries: i32, floor: bool, ground: &str, plants: &[(&str, i32)], chance: f32) -> Self {
        let feature = json!({"type": "minecraft:vegetation_patch", "surface": if floor { "floor" } else { "ceiling" }, "ground_state": state(ground), "depth": between(1, 2),
            "replaceable": "#minecraft:lush_ground_replaceable", "vertical_range": 5, "xz_radius": between(4, 7), "extra_bottom_block_chance": 0.0, "extra_edge_column_chance": 0.3,
            "vegetation_chance": chance, "vegetation_feature": {"feature": {"type": "minecraft:simple_block", "to_place": pick(plants)}, "placement": []}});
        self.place(step::CAVES, "patch", feature, cave(tries, floor))
    }

    /// Single blocks on a cave's floor or ceiling.
    pub fn cave_blocks(self, tries: i32, floor: bool, blocks: &[(&str, i32)]) -> Self {
        self.place(step::CAVES, "blocks", json!({"type": "minecraft:simple_block", "to_place": pick(blocks)}), cave(tries, floor))
    }

    /// Something of the game's own in a cave.
    pub fn cave_game(self, tries: i32, floor: bool, feature: &str) -> Self {
        let label = feature.replace('/', "_");
        self.place(step::CAVES, &label, Value::from(full(feature)), cave(tries, floor))
    }

    /// Any feature in a cave.
    pub fn cave_feature(self, tries: i32, floor: bool, label: &str, feature: Value) -> Self {
        self.place(step::CAVES, label, feature, cave(tries, floor))
    }

    /// Large blobs of another rock.
    pub fn veins(self, per_chunk: i32, block: &str, size: i32) -> Self {
        let feature = json!({"type": "minecraft:ore", "size": size, "discard_chance_on_air_exposure": 0.0, "targets": [
            {"state": state(block), "target": {"predicate_type": "minecraft:tag_match", "tag": "minecraft:base_stone_overworld"}}]});
        self.place(step::ORES, "veins", feature, vec![
            rate(per_chunk as f32),
            square(),
            json!({"type": "minecraft:height_range", "height": {"type": "minecraft:uniform", "min_inclusive": {"above_bottom": 0}, "max_inclusive": {"absolute": 160}}}),
            here(),
        ])
    }

    // ----- the file -----

    /// The biome as a data pack holds it.
    pub fn json(&self) -> Value {
        let mut effects = Map::new();
        effects.insert("water_color".into(), self.water.into());
        for (k, v) in [("grass_color", self.grass), ("foliage_color", self.foliage)] {
            if let Some(v) = v {
                effects.insert(k.into(), v.into());
            }
        }
        let mut attributes = Map::new();
        attributes.insert("minecraft:visual/sky_color".into(), self.sky.map_or_else(|| sky(self.temperature).into(), Value::from));
        attributes.insert("minecraft:gameplay/natural_mob_spawns".into(), json!({"modifier": "overlay", "argument": {"spawn_costs": {}, "spawns_by_category": spawns(self.mobs)}}));
        // Under water all fades into a darker shade of its colour. (Daybreak's shaders go by the fog's
        // start, as the game makes the end nearer for eyes that are new to the water.)
        attributes.insert("minecraft:visual/water_fog_color".into(), darker(self.water).into());
        attributes.insert("minecraft:visual/water_fog_start_distance".into(), json!(-self.sight / 12.0));
        attributes.insert("minecraft:visual/water_fog_end_distance".into(), json!(self.sight));
        if let Some(f) = self.fog {
            attributes.insert("minecraft:visual/fog_color".into(), f.into());
        }
        if let Some(m) = self.music {
            let track = json!({"sound": format!("minecraft:music.overworld.{m}"), "min_delay": 12000, "max_delay": 24000});
            attributes.insert("minecraft:audio/background_music".into(), json!({"default": track}));
        }
        if self.temperature > 1.0 {
            attributes.insert("minecraft:gameplay/snow_golem_melts".into(), true.into());
        }
        json!({
            "temperature": self.temperature,
            "downfall": self.downfall,
            "has_precipitation": self.temperature < 1.0 || self.downfall > 0.0,
            "effects": effects,
            "attributes": attributes,
            "carvers": ["minecraft:cave", "minecraft:cave_extra_underground", "minecraft:canyon"],
            "features": self.steps(),
        })
    }

    /// The features by step: vanilla's in vanilla's order, then the biome's own, which no
    /// other biome has. So the lists of any two biomes agree on an order, as they must.
    fn steps(&self) -> Vec<Vec<String>> {
        let mut s: Vec<Vec<String>> = vec![Vec::new(); step::COUNT];
        let game = |l: &[&str]| l.iter().map(|f| format!("minecraft:{f}")).collect::<Vec<_>>();
        s[1] = game(&["lake_lava_underground", "lake_lava_surface"]);
        s[2] = game(&["amethyst_geode"]);
        s[3] = game(&["monster_room", "monster_room_deep"]);
        s[6] = game(&[
            "ore_dirt", "ore_gravel", "ore_granite_upper", "ore_granite_lower", "ore_diorite_upper", "ore_diorite_lower", "ore_andesite_upper", "ore_andesite_lower", "ore_tuff",
            "ore_coal_upper", "ore_coal_lower", "ore_iron_upper", "ore_iron_middle", "ore_iron_small", "ore_gold", "ore_gold_lower", "ore_redstone", "ore_redstone_lower",
            "ore_diamond", "ore_diamond_medium", "ore_diamond_large", "ore_diamond_buried", "ore_lapis", "ore_lapis_buried", "ore_copper", "underwater_magma", "disk_sand",
            "disk_clay", "disk_gravel",
        ]);
        if self.mountain {
            s[6].push("minecraft:ore_emerald".into());
            s[7].push("minecraft:ore_infested".into());
        }
        s[8] = game(&["spring_water", "spring_lava"]);
        s[9] = game(&["glow_lichen"]);
        s[10] = game(&["freeze_top_layer"]);
        for (step, name, _) in &self.features {
            s[*step].push(format!("wildlands:{}/{name}", self.id));
        }
        s
    }
}

/// The sky's colour: bluer where it is warm, as in vanilla.
fn sky(temperature: f32) -> String {
    let t = (temperature / 3.0).clamp(-1.0, 1.0);
    let (h, s) = (0.62222224 - t * 0.05, 0.5 + t * 0.1);
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        (255.0 * (1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0))) as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(5.0), f(3.0), f(1.0))
}

/// A colour (`#rrggbb`) at two thirds of its brightness.
fn darker(color: &str) -> String {
    let c = u32::from_str_radix(&color[1..], 16).unwrap();
    let [_, r, g, b] = c.to_be_bytes().map(|x| (x as u32 * 2 / 3) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The mobs that spawn, by category: name, weight, and how many together.
fn spawns(m: Mobs) -> Value {
    use Mobs::*;
    type List = Vec<(&'static str, i32, i32, i32)>;
    let farm: List = vec![("sheep", 12, 4, 4), ("pig", 10, 4, 4), ("chicken", 10, 4, 4), ("cow", 8, 4, 4)];
    let farm_and = |more: &[(&'static str, i32, i32, i32)]| [farm.clone(), more.to_vec()].concat();
    let creature: List = match m {
        Plains => farm_and(&[("horse", 5, 2, 6), ("donkey", 1, 1, 3)]),
        Forest => farm_and(&[("wolf", 5, 4, 4), ("rabbit", 3, 2, 3)]),
        Taiga | SnowForest => farm_and(&[("wolf", 8, 4, 4), ("rabbit", 4, 2, 3), ("fox", 8, 2, 4)]),
        Snow => vec![("rabbit", 10, 2, 3), ("polar_bear", 1, 1, 2)],
        Desert => vec![("rabbit", 12, 2, 3), ("camel", 1, 1, 1)],
        Savanna => farm_and(&[("horse", 1, 2, 6), ("donkey", 1, 1, 1), ("armadillo", 10, 2, 3)]),
        Jungle => farm_and(&[("parrot", 40, 1, 2), ("panda", 1, 1, 2)]),
        Swamp => farm_and(&[("frog", 10, 2, 5)]),
        Meadow => vec![("donkey", 1, 1, 2), ("rabbit", 2, 2, 6), ("sheep", 2, 2, 4)],
        Mountain => farm_and(&[("llama", 5, 4, 6), ("goat", 6, 1, 3)]),
        SnowPeak => vec![("goat", 5, 1, 3)],
        Beach => vec![("turtle", 5, 2, 5)],
        Mushroom => vec![("mooshroom", 8, 4, 8)],
        Ocean | ColdOcean | WarmOcean | Cave | WetCave | SpiderCave => vec![],
    };
    let common: List = vec![("creeper", 100, 4, 4), ("slime", 100, 4, 4), ("enderman", 10, 1, 4), ("witch", 5, 1, 1)];
    let mut monster: List = match m {
        Mushroom => vec![],
        Desert => vec![("spider", 100, 4, 4), ("zombie", 19, 4, 4), ("zombie_villager", 1, 1, 1), ("skeleton", 50, 4, 4), ("husk", 80, 4, 4), ("parched", 50, 4, 4)],
        Snow | SnowPeak => vec![("spider", 100, 4, 4), ("zombie", 95, 4, 4), ("zombie_villager", 5, 1, 1), ("skeleton", 20, 4, 4), ("stray", 80, 4, 4), ("frostbite", 10, 4, 4)],
        Swamp => vec![("spider", 100, 4, 4), ("zombie", 95, 4, 4), ("zombie_villager", 5, 1, 1), ("skeleton", 70, 4, 4), ("bogged", 30, 4, 4)],
        SpiderCave => vec![("cave_spider", 60, 2, 4), ("spider", 160, 4, 4), ("zombie", 50, 4, 4), ("skeleton", 60, 4, 4)],
        Ocean | ColdOcean | WarmOcean => vec![("drowned", 5, 1, 1), ("spider", 100, 4, 4), ("zombie", 95, 4, 4), ("zombie_villager", 5, 1, 1), ("skeleton", 100, 4, 4)],
        _ => vec![("spider", 100, 4, 4), ("zombie", 95, 4, 4), ("zombie_villager", 5, 1, 1), ("skeleton", 100, 4, 4)],
    };
    if m != Mushroom {
        monster.extend(common);
    }
    if m == Jungle {
        monster.push(("ocelot", 2, 1, 3));
    }
    let fish: List = match m {
        Ocean => vec![("cod", 10, 3, 6)],
        ColdOcean => vec![("cod", 15, 3, 6), ("salmon", 15, 1, 5)],
        WarmOcean => vec![("pufferfish", 15, 1, 3), ("tropical_fish", 25, 8, 8)],
        WetCave => vec![("tropical_fish", 25, 8, 8)],
        _ => vec![],
    };
    let water: List = match m {
        Ocean => vec![("squid", 1, 1, 4), ("dolphin", 1, 1, 2), ("nautilus", 5, 1, 1)],
        ColdOcean => vec![("squid", 3, 1, 4), ("nautilus", 2, 1, 1)],
        WarmOcean => vec![("squid", 10, 4, 4), ("dolphin", 2, 1, 2), ("nautilus", 5, 1, 1)],
        _ => vec![],
    };
    let axolotls: List = if m == WetCave { vec![("axolotl", 10, 4, 6)] } else { vec![] };
    let list = |l: List| l.into_iter().map(|(t, w, lo, hi)| json!({"type": format!("minecraft:{t}"), "weight": w, "count": between(lo, hi)})).collect::<Vec<_>>();
    let mut out = Map::new();
    for (k, l) in [
        ("ambient", vec![("bat", 10, 8, 8)]),
        ("creature", creature),
        ("monster", monster),
        ("underground_water_creature", vec![("glow_squid", 10, 4, 6)]),
        ("water_ambient", fish),
        ("water_creature", water),
        ("axolotls", axolotls),
    ] {
        if !l.is_empty() {
            out.insert(k.into(), list(l).into());
        }
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sky_colours_are_vanillas() {
        assert_eq!(super::sky(0.8), "#78a7ff");
        assert_eq!(super::sky(2.0), "#6eb1ff");
        assert_eq!(super::sky(-0.7), "#859dff");
    }
}
