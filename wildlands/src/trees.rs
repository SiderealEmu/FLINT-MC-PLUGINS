//! The trees: any trunk with any leaves in any of the game's tree shapes, by name.

use crate::json::{between, full, pick, state};
use serde_json::{Value, json};

/// How a trunk stands.
#[derive(Clone, Copy)]
enum Trunk {
    /// Lowest height, and two amounts it may be taller by.
    Straight(i32, i32, i32),
    /// The same, that many blocks thick.
    Thick(i32, i32, i32, i32),
    /// Two blocks thick.
    Giant(i32, i32, i32),
    Fancy(i32, i32),
    Forked(i32, i32, i32),
    DarkOak(i32),
    Cherry(i32),
    Poplar(i32, i32),
    Bent(i32, i32),
    Jungle(i32, i32, i32),
}

/// How the leaves lie.
#[derive(Clone, Copy)]
enum Crown {
    Blob(i32, i32),
    Bush,
    Fancy(i32),
    Spruce(i32, i32),
    Pine(i32),
    MegaPine(i32, i32),
    Flat(i32),
    Jungle(i32),
    DarkOak,
    Cherry,
    Poplar(i32),
    /// Leaves strewn around the ends.
    Loose(i32, i32),
}

fn trunk(t: Trunk) -> Value {
    let make = |ty: &str, h: i32, a: i32, b: i32| json!({"type": format!("minecraft:{ty}_trunk_placer"), "base_height": h, "height_rand_a": a, "height_rand_b": b});
    match t {
        Trunk::Straight(h, a, b) => make("straight", h, a, b),
        Trunk::Thick(w, h, a, b) => {
            let mut v = make("straight", h, a, b);
            v["trunk_width"] = Value::from(w);
            v
        }
        Trunk::Giant(h, a, b) => make("giant", h, a, b),
        Trunk::Fancy(h, a) => make("fancy", h, a, 0),
        Trunk::Forked(h, a, b) => make("forking", h, a, b),
        Trunk::DarkOak(h) => make("dark_oak", h, 2, 1),
        Trunk::Jungle(h, a, b) => make("mega_jungle", h, a, b),
        Trunk::Cherry(h) => {
            let mut v = make("cherry", h, 1, 0);
            v["branch_count"] = between(1, 3);
            v["branch_horizontal_length"] = between(2, 4);
            v["branch_start_offset_from_top"] = json!({"min_inclusive": -4, "max_inclusive": -3});
            v["branch_end_offset_from_top"] = between(-1, 0);
            v
        }
        Trunk::Poplar(h, a) => {
            let mut v = make("poplar", h, a, 0);
            v["branch_amount"] = between(1, 4);
            v["trunk_height_above_branches"] = Value::from(4);
            v
        }
        Trunk::Bent(h, a) => {
            let mut v = make("bending", h, a, 0);
            v["bend_length"] = between(1, 2);
            v["min_height_for_leaves"] = Value::from(3);
            v
        }
    }
}

fn crown(c: Crown) -> Value {
    let make = |ty: &str, radius: i32, offset: i32| json!({"type": format!("minecraft:{ty}_foliage_placer"), "radius": radius, "offset": offset});
    let with = |mut v: Value, more: Value| {
        for (k, x) in more.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    match c {
        Crown::Blob(r, h) => with(make("blob", r, 0), json!({"height": h})),
        Crown::Bush => with(make("bush", 2, 1), json!({"height": 2})),
        Crown::Fancy(r) => with(make("fancy", r, 4), json!({"height": 4})),
        Crown::Spruce(lo, hi) => with(make("spruce", 2, 0), json!({"radius": between(lo, hi), "offset": between(0, 2), "trunk_height": between(1, 2)})),
        Crown::Pine(h) => with(make("pine", 1, 1), json!({"height": between(h, h + 1)})),
        Crown::MegaPine(lo, hi) => with(make("mega_pine", 0, 0), json!({"crown_height": between(lo, hi)})),
        Crown::Flat(r) => make("acacia", r, 0),
        Crown::Jungle(r) => with(make("jungle", r, 0), json!({"height": 2})),
        Crown::DarkOak => make("dark_oak", 0, 0),
        Crown::Cherry => with(
            make("cherry", 4, 0),
            json!({"height": 5, "corner_hole_chance": 0.25, "wide_bottom_layer_hole_chance": 0.25, "hanging_leaves_chance": 0.2, "hanging_leaves_extension_chance": 0.4}),
        ),
        Crown::Poplar(r) => with(make("poplar", 0, 0), json!({"radius": between(r, r + 1), "height": between(5, 6), "side_hole_chance": 0.15})),
        Crown::Loose(r, tries) => with(make("random_spread", r, 0), json!({"foliage_height": 2, "leaf_placement_attempts": tries})),
    }
}

/// What a grown tree gets besides wood and leaves.
#[derive(Clone, Copy)]
enum Extra {
    /// Vines hanging from the leaves, with this chance.
    Vines(f32),
    TrunkVines,
    Bees(f32),
    /// Podzol around the foot.
    Podzol,
    /// Ground with this block around the foot.
    Ground(&'static str),
    Cocoa,
    Shelves,
    /// Fallen leaves below.
    Litter,
    PaleMoss,
    /// Something hanging under the leaves.
    Hanging(&'static str, f32),
}

fn extra(e: Extra) -> Value {
    match e {
        Extra::Vines(p) => json!({"type": "minecraft:leave_vine", "probability": p}),
        Extra::TrunkVines => json!({"type": "minecraft:trunk_vine"}),
        Extra::Bees(p) => json!({"type": "minecraft:beehive", "probability": p}),
        Extra::Podzol => json!({"type": "minecraft:alter_ground", "provider": "minecraft:podzol_beneath_tree"}),
        Extra::Ground(b) => json!({"type": "minecraft:alter_ground", "provider": {"type": "minecraft:rule_based", "rules": [
            {"if_true": {"type": "minecraft:matching_block_tag", "tag": "minecraft:beneath_tree_podzol_replaceable"}, "then": state(b)}]}}),
        Extra::Cocoa => json!({"type": "minecraft:cocoa", "probability": 0.2}),
        Extra::Shelves => json!({"type": "minecraft:shelf_mushroom", "probability": 0.4}),
        Extra::Litter => json!({"type": "minecraft:place_on_ground", "block_state_provider": pick(&[("leaf_litter", 1)]), "tries": 96, "radius": 4, "height": 2}),
        Extra::PaleMoss => json!({"type": "minecraft:pale_moss", "ground_probability": 0.8, "leaves_probability": 0.15, "trunk_probability": 0.4}),
        Extra::Hanging(b, p) => json!({"type": "minecraft:attached_to_leaves", "block_provider": state(b), "directions": ["down"],
            "exclusion_radius_xz": 1, "exclusion_radius_y": 0, "probability": p, "required_empty_blocks": 2}),
    }
}

fn leaves(blocks: &[(&str, i32)]) -> Value {
    let named: Vec<(String, i32)> = blocks.iter().map(|(b, w)| (format!("{b}_leaves[distance=7,persistent=false,waterlogged=false]"), *w)).collect();
    pick(&named.iter().map(|(b, w)| (b.as_str(), *w)).collect::<Vec<_>>())
}

fn grow(log: &str, t: Trunk, c: Crown, leaf: &[(&str, i32)], extras: &[Extra]) -> Value {
    let size = match t {
        Trunk::Giant(..) | Trunk::Jungle(..) => json!({"type": "minecraft:two_layers_feature_size", "limit": 1, "lower_size": 1, "upper_size": 2}),
        Trunk::DarkOak(..) => json!({"type": "minecraft:three_layers_feature_size", "upper_size": 2}),
        Trunk::Fancy(..) => json!({"type": "minecraft:two_layers_feature_size", "limit": 0, "lower_size": 0, "upper_size": 0, "min_clipped_height": 4}),
        _ => json!({"type": "minecraft:two_layers_feature_size", "limit": 1, "lower_size": 0, "upper_size": 1}),
    };
    json!({
        "type": "minecraft:tree",
        "below_trunk_provider": "minecraft:soil_beneath_tree",
        "decorators": extras.iter().map(|&e| extra(e)).collect::<Vec<_>>(),
        "foliage_placer": crown(c),
        "foliage_provider": leaves(leaf),
        "ignore_vines": true,
        "minimum_size": size,
        "trunk_placer": trunk(t),
        "trunk_provider": state(&format!("{log}[axis=y]")),
    })
}

/// A log on the ground, with what grows on it.
fn fallen(log: &str, lo: i32, hi: i32, on_top: &[(&str, i32)]) -> Value {
    json!({"type": "minecraft:fallen_tree", "log_length": between(lo, hi), "stump_decorators": [],
        "log_decorators": [{"type": "minecraft:attached_to_logs", "block_provider": pick(on_top), "directions": ["up"], "probability": 0.25}],
        "trunk_provider": state(&format!("{log}[axis=y]"))})
}

fn poplar(leaf: &str) -> Value {
    grow("poplar_log", Trunk::Poplar(8, 5), Crown::Poplar(5), &[(leaf, 1)], &[Extra::Shelves, Extra::Litter])
}

/// The tree of a name. A name with a colon is one of the game's own features.
pub fn tree(name: &str) -> Value {
    use Extra::*;
    if name.contains(':') {
        return Value::from(full(name));
    }
    match name {
        "oak" => grow("oak_log", Trunk::Straight(4, 2, 0), Crown::Blob(2, 3), &[("oak", 1)], &[]),
        "big_oak" => grow("oak_log", Trunk::Fancy(5, 9), Crown::Fancy(2), &[("oak", 1)], &[Bees(0.01)]),
        "old_oak" => grow("oak_log", Trunk::DarkOak(8), Crown::DarkOak, &[("oak", 1)], &[TrunkVines, Litter]),
        "giant_oak" => grow("oak_log", Trunk::Jungle(12, 3, 6), Crown::Jungle(3), &[("oak", 1)], &[TrunkVines, Vines(0.1), Litter]),
        "oak_shrub" => grow("oak_log", Trunk::Straight(1, 0, 0), Crown::Bush, &[("oak", 1)], &[]),
        "apple" => grow("oak_log", Trunk::Fancy(4, 3), Crown::Fancy(2), &[("oak", 5), ("cherry", 3), ("flowering_azalea", 2)], &[Bees(0.05)]),
        "birch" => grow("birch_log", Trunk::Straight(5, 2, 0), Crown::Blob(2, 3), &[("birch", 1)], &[Bees(0.002)]),
        "tall_birch" => grow("birch_log", Trunk::Straight(7, 3, 5), Crown::Blob(2, 4), &[("birch", 1)], &[Litter]),
        "silver_birch" => grow("birch_log", Trunk::Straight(8, 3, 4), Crown::Blob(2, 5), &[("pale_oak", 3), ("birch", 1)], &[]),
        "yellow_birch" => grow("birch_log", Trunk::Straight(6, 2, 3), Crown::Blob(2, 4), &[("yellow_poplar", 1)], &[Litter]),
        "spruce" => grow("spruce_log", Trunk::Straight(6, 3, 1), Crown::Spruce(2, 3), &[("spruce", 1)], &[]),
        "tall_spruce" => grow("spruce_log", Trunk::Straight(11, 4, 3), Crown::Spruce(2, 3), &[("spruce", 1)], &[Podzol]),
        "pine" => grow("spruce_log", Trunk::Straight(7, 4, 0), Crown::Pine(4), &[("spruce", 1)], &[]),
        "scots_pine" => grow("spruce_log", Trunk::Forked(7, 2, 2), Crown::Flat(2), &[("spruce", 1)], &[]),
        "mega_spruce" => grow("spruce_log", Trunk::Giant(14, 2, 14), Crown::MegaPine(13, 17), &[("spruce", 1)], &[Podzol]),
        "mega_pine" => grow("spruce_log", Trunk::Giant(14, 2, 12), Crown::MegaPine(3, 7), &[("spruce", 1)], &[Podzol]),
        "spruce_shrub" => grow("spruce_log", Trunk::Straight(1, 0, 0), Crown::Bush, &[("spruce", 1)], &[]),
        "redwood" => grow("mangrove_log", Trunk::Giant(26, 6, 14), Crown::MegaPine(12, 20), &[("spruce", 1)], &[Podzol]),
        "young_redwood" => grow("mangrove_log", Trunk::Straight(12, 5, 4), Crown::Spruce(2, 3), &[("spruce", 1)], &[]),
        "larch" => grow("spruce_log", Trunk::Straight(8, 3, 3), Crown::Spruce(2, 3), &[("yellow_poplar", 5), ("orange_poplar", 1)], &[]),
        "red_maple" => grow("dark_oak_log", Trunk::Fancy(5, 7), Crown::Fancy(2), &[("red_poplar", 1)], &[Litter]),
        "orange_maple" => grow("dark_oak_log", Trunk::Fancy(5, 7), Crown::Fancy(2), &[("orange_poplar", 1)], &[Litter]),
        "yellow_maple" => grow("oak_log", Trunk::Fancy(5, 6), Crown::Fancy(2), &[("yellow_poplar", 1)], &[Litter]),
        "small_red_maple" => grow("dark_oak_log", Trunk::Straight(4, 2, 0), Crown::Blob(2, 3), &[("red_poplar", 3), ("orange_poplar", 1)], &[]),
        "yellow_poplar" => poplar("yellow_poplar"),
        "orange_poplar" => poplar("orange_poplar"),
        "red_poplar" => poplar("red_poplar"),
        "cherry" => grow("cherry_log", Trunk::Cherry(7), Crown::Cherry, &[("cherry", 1)], &[Bees(0.02)]),
        "white_cherry" => grow("pale_oak_log", Trunk::Cherry(7), Crown::Cherry, &[("cherry", 1), ("pale_oak", 4)], &[]),
        "amethyst_tree" => grow("cherry_log", Trunk::Cherry(8), Crown::Cherry, &[("cherry", 1)], &[]),
        "olive" => grow("oak_log", Trunk::Bent(3, 1), Crown::Loose(3, 60), &[("mangrove", 1)], &[]),
        "azalea" => grow("oak_log", Trunk::Bent(4, 2), Crown::Loose(3, 60), &[("azalea", 3), ("flowering_azalea", 1)], &[Ground("rooted_dirt")]),
        "flowering_azalea" => grow("oak_log", Trunk::Bent(5, 2), Crown::Loose(3, 70), &[("azalea", 1), ("flowering_azalea", 2)], &[]),
        "dark_oak" => grow("dark_oak_log", Trunk::DarkOak(6), Crown::DarkOak, &[("dark_oak", 1)], &[Litter]),
        "gloom_oak" => grow("dark_oak_log", Trunk::DarkOak(10), Crown::DarkOak, &[("dark_oak", 6), ("mangrove", 1)], &[Vines(0.12), Hanging("pale_hanging_moss[tip=true]", 0.08)]),
        "pale_oak" => grow("pale_oak_log", Trunk::DarkOak(6), Crown::DarkOak, &[("pale_oak", 1)], &[PaleMoss]),
        "acacia" => grow("acacia_log", Trunk::Forked(5, 2, 2), Crown::Flat(2), &[("acacia", 1)], &[]),
        "umbrella" => grow("acacia_log", Trunk::Forked(8, 2, 3), Crown::Flat(3), &[("acacia", 1)], &[]),
        "baobab" => grow("acacia_wood", Trunk::Thick(3, 9, 3, 2), Crown::Flat(5), &[("acacia", 1)], &[]),
        "acacia_shrub" => grow("acacia_log", Trunk::Straight(1, 0, 0), Crown::Bush, &[("acacia", 1)], &[]),
        "willow" => grow("mangrove_log", Trunk::Straight(6, 2, 1), Crown::Blob(4, 4), &[("mangrove", 1)], &[Vines(0.6)]),
        "bog_oak" => grow("dark_oak_log", Trunk::Straight(5, 3, 0), Crown::Blob(3, 2), &[("oak", 1)], &[Vines(0.3)]),
        "jungle" => grow("jungle_log", Trunk::Straight(5, 6, 0), Crown::Blob(2, 3), &[("jungle", 1)], &[Cocoa, TrunkVines, Vines(0.25)]),
        "mega_jungle" => grow("jungle_log", Trunk::Jungle(14, 4, 19), Crown::Jungle(2), &[("jungle", 1)], &[TrunkVines, Vines(0.25)]),
        "flowering_jungle" => grow("jungle_log", Trunk::Jungle(11, 3, 12), Crown::Jungle(2), &[("jungle", 6), ("flowering_azalea", 3), ("cherry", 1)], &[TrunkVines, Vines(0.2)]),
        "jungle_shrub" => grow("jungle_log", Trunk::Straight(1, 0, 0), Crown::Bush, &[("jungle", 1)], &[]),
        "flowering_shrub" => grow("oak_log", Trunk::Straight(1, 0, 0), Crown::Bush, &[("azalea", 1), ("flowering_azalea", 2)], &[]),
        "fallen_oak" => fallen("oak_log", 4, 7, &[("red_mushroom", 1), ("brown_mushroom", 2), ("moss_carpet", 6)]),
        "fallen_birch" => fallen("birch_log", 5, 8, &[("brown_mushroom", 2), ("moss_carpet", 4)]),
        "fallen_spruce" => fallen("spruce_log", 5, 9, &[("brown_mushroom", 1), ("moss_carpet", 5)]),
        "fallen_redwood" => fallen("mangrove_log", 8, 12, &[("brown_mushroom", 1), ("moss_carpet", 5), ("fern", 2)]),
        "fallen_jungle" => fallen("jungle_log", 5, 9, &[("moss_carpet", 5)]),
        "fallen_dark" => fallen("dark_oak_log", 5, 8, &[("red_mushroom", 2), ("brown_mushroom", 3), ("moss_carpet", 3)]),
        "red_mushroom" => Value::from("minecraft:huge_red_mushroom"),
        "brown_mushroom" => Value::from("minecraft:huge_brown_mushroom"),
        _ => panic!("no tree is called {name}"),
    }
}
