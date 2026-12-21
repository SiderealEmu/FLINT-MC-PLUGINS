//! What the port adds to the game: items, blocks (one per orientation, see `blocks`) and
//! recipes. Flint builds the resource packs for both editions from this.

use crate::blocks::{self, DEFS, Style};
use crate::data;
use crate::kinetics::{Axis, Dir, Kind, Orient, Part};
use crate::recipes::Craft;
use flint_plugin::prelude::*;

macro_rules! tex {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png")) as &'static [u8]
    };
}

/// The pictures of a block: its sides, top and bottom.
struct Faces {
    side: &'static [u8],
    top: &'static [u8],
    bottom: &'static [u8],
}

/// Textures of a part that turns about an axis: its end (the hub) and its sides with the
/// rod running across (`h`) or up and down (`v`).
struct AxisTex {
    end: &'static [u8],
    side_h: &'static [u8],
    side_v: &'static [u8],
}

/// Textures of a part that faces a way.
struct FacingTex {
    front: &'static [u8],
    back: &'static [u8],
    side: &'static [u8],
}

fn axis_tex(kind: Kind) -> AxisTex {
    match kind {
        Kind::Shaft => AxisTex { end: tex!("shaft_end"), side_h: tex!("shaft_side_h"), side_v: tex!("shaft_side_v") },
        Kind::Cogwheel => AxisTex { end: tex!("cogwheel_face"), side_h: tex!("cogwheel_side_h"), side_v: tex!("cogwheel_side_v") },
        Kind::LargeCogwheel => {
            AxisTex { end: tex!("large_cogwheel_face"), side_h: tex!("large_cogwheel_side_h"), side_v: tex!("large_cogwheel_side_v") }
        }
        Kind::EncasedShaft => AxisTex { end: tex!("encased_shaft_end"), side_h: tex!("encased_shaft_side"), side_v: tex!("encased_shaft_side") },
        Kind::Gearbox => AxisTex { end: tex!("gearbox_top"), side_h: tex!("gearbox_side"), side_v: tex!("gearbox_side") },
        Kind::Clutch => AxisTex { end: tex!("clutch_end"), side_h: tex!("clutch_side"), side_v: tex!("clutch_side") },
        Kind::Gearshift => AxisTex { end: tex!("gearshift_end"), side_h: tex!("gearshift_side"), side_v: tex!("gearshift_side") },
        Kind::WaterWheel => AxisTex { end: tex!("water_wheel_face"), side_h: tex!("water_wheel_side"), side_v: tex!("water_wheel_side") },
        Kind::Speedometer => AxisTex { end: tex!("machine_back"), side_h: tex!("speedometer_face"), side_v: tex!("speedometer_face") },
        Kind::Stressometer => AxisTex { end: tex!("machine_back"), side_h: tex!("stressometer_face"), side_v: tex!("stressometer_face") },
        Kind::Press => AxisTex { end: tex!("press_end"), side_h: tex!("press_side"), side_v: tex!("press_side") },
        _ => unreachable!("not an axis part"),
    }
}

fn facing_tex(kind: Kind) -> FacingTex {
    match kind {
        Kind::Drill => FacingTex { front: tex!("drill_front"), back: tex!("machine_back"), side: tex!("machine_side") },
        Kind::Saw => FacingTex { front: tex!("saw_front"), back: tex!("machine_back"), side: tex!("machine_side") },
        Kind::Fan => FacingTex { front: tex!("fan_front"), back: tex!("machine_back"), side: tex!("machine_side") },
        Kind::HandCrank => FacingTex { front: tex!("crank_front"), back: tex!("machine_back"), side: tex!("crank_side") },
        Kind::CreativeMotor => FacingTex { front: tex!("motor_front"), back: tex!("motor_side"), side: tex!("motor_side") },
        _ => unreachable!("not a facing part"),
    }
}

/// The faces of a part in an orientation. Flint blocks show one picture on all four
/// sides, so a part lying down shows its hub on every side (right for two of them).
fn faces(part: Part) -> Faces {
    match (part.kind, part.orient) {
        (Kind::Millstone, _) => Faces { side: tex!("millstone_side"), top: tex!("millstone_top"), bottom: tex!("millstone_bottom") },
        (Kind::Press, Orient::Axis(a)) => {
            let t = axis_tex(Kind::Press);
            let _ = a;
            Faces { side: t.side_h, top: tex!("andesite_casing"), bottom: tex!("press_bottom") }
        }
        (k, Orient::Axis(Axis::Y)) => {
            let t = axis_tex(k);
            Faces { side: t.side_v, top: t.end, bottom: t.end }
        }
        (Kind::Gearbox, Orient::Axis(_)) => {
            let t = axis_tex(Kind::Gearbox);
            Faces { side: t.side_h, top: t.side_h, bottom: t.side_h }
        }
        (k, Orient::Axis(Axis::X)) => {
            let t = axis_tex(k);
            Faces { side: t.end, top: t.side_h, bottom: t.side_h }
        }
        (k, Orient::Axis(Axis::Z)) => {
            let t = axis_tex(k);
            Faces { side: t.end, top: t.side_v, bottom: t.side_v }
        }
        (k, Orient::Facing(d)) => {
            let t = facing_tex(k);
            match d {
                Dir::Up => Faces { side: t.side, top: t.front, bottom: t.back },
                Dir::Down => Faces { side: t.side, top: t.back, bottom: t.front },
                _ => Faces { side: t.front, top: t.side, bottom: t.side },
            }
        }
        (_, Orient::Fixed) => unreachable!(),
    }
}

/// What a part's block is made of (its sounds, the tool that digs it fast).
fn material(kind: Kind) -> BlockMaterial {
    match kind {
        Kind::Cogwheel | Kind::LargeCogwheel | Kind::HandCrank | Kind::WaterWheel => BlockMaterial::Wood,
        Kind::EncasedShaft | Kind::Gearbox | Kind::Clutch | Kind::Gearshift | Kind::Fan | Kind::Speedometer | Kind::Stressometer => {
            BlockMaterial::Wood
        }
        Kind::Millstone => BlockMaterial::Stone,
        Kind::Shaft | Kind::Press | Kind::Drill | Kind::Saw | Kind::CreativeMotor => BlockMaterial::Metal,
    }
}

pub fn content() -> Content {
    let mut c = Content::new()
        // Materials.
        .item(CustomItem::new("andesite_alloy", "Andesite Alloy", tex!("andesite_alloy")))
        .item(CustomItem::new("iron_sheet", "Iron Sheet", tex!("iron_sheet")))
        .item(CustomItem::new("golden_sheet", "Golden Sheet", tex!("golden_sheet")))
        .item(CustomItem::new("copper_sheet", "Copper Sheet", tex!("copper_sheet")))
        .item(CustomItem::new("wheat_flour", "Wheat Flour", tex!("wheat_flour")))
        .item(CustomItem::new("dough", "Dough", tex!("dough")))
        .item(CustomItem::new("propeller", "Propeller", tex!("propeller")))
        // Tools.
        .item(CustomItem::new("wrench", "Wrench", tex!("wrench")).max_stack(1).handheld())
        .item(
            CustomItem::new("goggles", "Engineer's Goggles", tex!("goggles"))
                .armour(ArmourSpec::new(ArmourPiece::Helmet, ArmourLook::Leather).protection(0)),
        )
        // Plain blocks.
        .block(CustomBlock::new("andesite_casing", "Andesite Casing", tex!("andesite_casing")).material(BlockMaterial::Wood))
        .block(
            CustomBlock::new("andesite_alloy_block", "Block of Andesite Alloy", tex!("andesite_alloy_block"))
                .material(BlockMaterial::Stone)
                .needs(ToolLevel::Wood),
        );

    // Kinetic blocks: one per orientation, each dropping the base item.
    for d in DEFS {
        for o in blocks::orients(d.style) {
            let part = Part::new(d.kind, o);
            let f = faces(part);
            let name = blocks::block_name(part);
            let mut b = CustomBlock::new(&name, d.display, f.side).top(f.top).bottom(f.bottom).material(material(d.kind));
            if name != d.name {
                b = b.drops(&blocks::item_id(d.kind), 1, 1);
            }
            c = c.block(b);
        }
        let _ = Style::Fixed;
    }

    for r in data::CRAFTING {
        c = c.recipe(match r {
            Craft::Shaped { name, pattern, keys, result, count } => {
                let mut cr = CustomRecipe::shaped(name, pattern);
                for (k, v) in keys.iter() {
                    cr = cr.key(k.chars().next().unwrap(), v);
                }
                cr.makes(result, *count)
            }
            Craft::Shapeless { name, ingredients, result, count } => CustomRecipe::shapeless(name, ingredients).makes(result, *count),
        });
    }
    // Create's own furnace recipe: dough bakes into bread.
    c.recipe(
        CustomRecipe::cooking("bread", "create:dough")
            .stations(&[CookingStation::Furnace, CookingStation::Smoker])
            .cook_ticks(200)
            .experience(0.0)
            .makes("minecraft:bread", 1),
    )
}
