//! What the port adds to the game: items, blocks (that turn, see `blocks`) and
//! recipes. Flint builds the resource packs for both editions from this.

use crate::blocks::{self, DEFS, Style};
use crate::data;
use crate::kinetics::Kind;
use crate::recipes::Craft;
use flint_plugin::prelude::*;

/// How sand paper is held while it polishes (`SandPaperItem.getUseDuration`).
fn sanding() -> HeldSpec {
    HeldSpec::new(HeldPose::Brush).lasts(crate::sandpaper::TIME).speed(0.2).durability(crate::sandpaper::USES)
}

macro_rules! tex {
    ($name:literal) => {
        include_bytes!(concat!("../assets/", $name, ".png")) as &'static [u8]
    };
}

/// The pictures of a block: its sides, top and bottom, and a front for one that faces.
struct Faces {
    side: &'static [u8],
    top: &'static [u8],
    bottom: &'static [u8],
    front: Option<&'static [u8]>,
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
        Kind::Shaft | Kind::PoweredShaft => AxisTex { end: tex!("shaft_end"), side_h: tex!("shaft_side_h"), side_v: tex!("shaft_side_v") },
        Kind::Cogwheel => AxisTex { end: tex!("cogwheel_face"), side_h: tex!("cogwheel_side_h"), side_v: tex!("cogwheel_side_v") },
        Kind::LargeCogwheel => {
            AxisTex { end: tex!("large_cogwheel_face"), side_h: tex!("large_cogwheel_side_h"), side_v: tex!("large_cogwheel_side_v") }
        }
        Kind::EncasedShaft => AxisTex { end: tex!("encased_shaft_end"), side_h: tex!("encased_shaft_side"), side_v: tex!("encased_shaft_side") },
        Kind::Gearbox => AxisTex { end: tex!("gearbox_top"), side_h: tex!("gearbox_side"), side_v: tex!("gearbox_side") },
        Kind::BrassEncasedShaft => AxisTex { end: tex!("brass_encased_shaft_end"), side_h: tex!("brass_casing"), side_v: tex!("brass_casing") },
        Kind::AndesiteEncasedCogwheel | Kind::AndesiteEncasedLargeCogwheel => {
            AxisTex { end: tex!("encased_shaft_end"), side_h: tex!("andesite_encased_cog_side"), side_v: tex!("andesite_encased_cog_side") }
        }
        Kind::BrassEncasedCogwheel | Kind::BrassEncasedLargeCogwheel => {
            AxisTex { end: tex!("brass_encased_shaft_end"), side_h: tex!("brass_encased_cog_side"), side_v: tex!("brass_encased_cog_side") }
        }
        Kind::ChainDrive => AxisTex { end: tex!("encased_shaft_end"), side_h: tex!("chain_drive_side"), side_v: tex!("chain_drive_side") },
        Kind::ChainGearshift => AxisTex { end: tex!("encased_shaft_end"), side_h: tex!("chain_gearshift_side"), side_v: tex!("chain_gearshift_side") },
        Kind::Clutch => AxisTex { end: tex!("clutch_end"), side_h: tex!("clutch_side"), side_v: tex!("clutch_side") },
        Kind::SequencedGearshift => AxisTex { end: tex!("shaft_end"), side_h: tex!("sequencer_side"), side_v: tex!("sequencer_side") },
        Kind::Gearshift => AxisTex { end: tex!("gearshift_end"), side_h: tex!("gearshift_side"), side_v: tex!("gearshift_side") },
        Kind::WaterWheel => AxisTex { end: tex!("water_wheel_face"), side_h: tex!("water_wheel_side"), side_v: tex!("water_wheel_side") },
        Kind::LargeWaterWheel => AxisTex { end: tex!("large_water_wheel_face"), side_h: tex!("large_water_wheel_side"), side_v: tex!("large_water_wheel_side") },
        Kind::Flywheel => AxisTex { end: tex!("flywheel_face"), side_h: tex!("flywheel_side"), side_v: tex!("flywheel_side") },
        Kind::Speedometer => AxisTex { end: tex!("machine_back"), side_h: tex!("speedometer_face"), side_v: tex!("speedometer_face") },
        Kind::Stressometer => AxisTex { end: tex!("machine_back"), side_h: tex!("stressometer_face"), side_v: tex!("stressometer_face") },
        Kind::Press => AxisTex { end: tex!("press_end"), side_h: tex!("press_side"), side_v: tex!("press_side") },
        Kind::CrushingWheel => {
            AxisTex { end: tex!("crushing_wheel_face"), side_h: tex!("crushing_wheel_side"), side_v: tex!("crushing_wheel_side") }
        }
        _ => unreachable!("not an axis part"),
    }
}

fn facing_tex(kind: Kind) -> FacingTex {
    match kind {
        Kind::Drill => FacingTex { front: tex!("drill_front"), back: tex!("machine_back"), side: tex!("machine_side") },
        Kind::Saw => FacingTex { front: tex!("saw_front"), back: tex!("machine_back"), side: tex!("machine_side") },
        Kind::Fan => FacingTex { front: tex!("fan_front"), back: tex!("machine_back"), side: tex!("machine_side") },
        Kind::HandCrank => FacingTex { front: tex!("crank_front"), back: tex!("machine_back"), side: tex!("crank_side") },
        Kind::ValveHandle(0) => FacingTex { front: tex!("valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(1) => FacingTex { front: tex!("white_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(2) => FacingTex { front: tex!("orange_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(3) => FacingTex { front: tex!("magenta_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(4) => FacingTex { front: tex!("light_blue_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(5) => FacingTex { front: tex!("yellow_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(6) => FacingTex { front: tex!("lime_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(7) => FacingTex { front: tex!("pink_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(8) => FacingTex { front: tex!("gray_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(9) => FacingTex { front: tex!("light_gray_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(10) => FacingTex { front: tex!("cyan_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(11) => FacingTex { front: tex!("purple_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(12) => FacingTex { front: tex!("blue_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(13) => FacingTex { front: tex!("brown_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(14) => FacingTex { front: tex!("green_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(15) => FacingTex { front: tex!("red_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(16) => FacingTex { front: tex!("black_valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::ValveHandle(_) => FacingTex { front: tex!("valve_handle_front"), back: tex!("machine_back"), side: tex!("valve_handle_side") },
        Kind::CreativeMotor => FacingTex { front: tex!("motor_front"), back: tex!("motor_side"), side: tex!("motor_side") },
        Kind::Deployer => FacingTex { front: tex!("deployer_front"), back: tex!("deployer_back"), side: tex!("deployer_side") },
        Kind::Ejector => FacingTex { front: tex!("ejector_front"), back: tex!("andesite_casing"), side: tex!("deployer_side") },
        Kind::Pump => FacingTex { front: tex!("pump_front"), back: tex!("fluid_pipe_end"), side: tex!("pump_side") },
        Kind::Valve => FacingTex { front: tex!("valve_front"), back: tex!("valve_front"), side: tex!("valve_side") },
        Kind::HosePulley => FacingTex { front: tex!("hose_pulley_front"), back: tex!("hose_pulley_side"), side: tex!("hose_pulley_side") },
        Kind::Crafter => FacingTex { front: tex!("crafter_front"), back: tex!("crafter_back"), side: tex!("crafter_side") },
        Kind::Piston => FacingTex { front: tex!("piston_front"), back: tex!("piston_back"), side: tex!("piston_side") },
        Kind::GantryCarriage => FacingTex { front: tex!("gantry_carriage_front"), back: tex!("gantry_carriage_back"), side: tex!("gantry_carriage_side") },
        Kind::GantryShaft => FacingTex { front: tex!("gantry_shaft_end"), back: tex!("gantry_shaft_end"), side: tex!("gantry_shaft_side") },
        Kind::Bearing => FacingTex { front: tex!("bearing_front"), back: tex!("machine_back"), side: tex!("bearing_side") },
        Kind::Clockwork => FacingTex { front: tex!("clockwork_front"), back: tex!("machine_back"), side: tex!("clockwork_side") },
        Kind::Windmill => FacingTex { front: tex!("windmill_front"), back: tex!("machine_back"), side: tex!("bearing_side") },
        Kind::StickyPiston => FacingTex { front: tex!("sticky_piston_front"), back: tex!("piston_back"), side: tex!("piston_side") },
        _ => unreachable!("not a facing part"),
    }
}

/// The faces of a part's block, as it stands its first way (axis y, or facing north);
/// Flint turns them with the block.
fn faces(kind: Kind, style: Style) -> Faces {
    match (kind, style) {
        (Kind::Millstone, _) => Faces { side: tex!("millstone_side"), top: tex!("millstone_top"), bottom: tex!("millstone_bottom"), front: None },
        (Kind::ChainConveyor, _) => Faces { side: tex!("chain_conveyor_side"), top: tex!("chain_conveyor_top"), bottom: tex!("chain_conveyor_top"), front: None },
        (Kind::CuckooClock, _) => Faces { side: tex!("clock_side"), top: tex!("clock_top"), bottom: tex!("clock_side"), front: Some(tex!("clock_front")) },
        (Kind::MysteriousCuckooClock, _) => Faces { side: tex!("clock_side"), top: tex!("clock_top"), bottom: tex!("clock_side"), front: Some(tex!("mysterious_clock_front")) },
        (Kind::Ejector, _) => Faces { side: tex!("deployer_side"), top: tex!("ejector_top"), bottom: tex!("andesite_casing"), front: Some(tex!("ejector_front")) },
        (Kind::Belt, _) => Faces { side: tex!("belt_side"), top: tex!("belt_top"), bottom: tex!("belt_top"), front: Some(tex!("belt_side")) },
        (Kind::BeltPulley, _) => Faces { side: tex!("belt_pulley_side"), top: tex!("belt_top"), bottom: tex!("belt_top"), front: Some(tex!("belt_side")) },
        // On its side: the belt's face looks sideways, its edges up and down.
        (Kind::SideBelt, _) => Faces { side: tex!("belt_top"), top: tex!("belt_side"), bottom: tex!("belt_side"), front: Some(tex!("belt_side")) },
        (Kind::SideBeltPulley, _) => Faces { side: tex!("belt_top"), top: tex!("shaft_end"), bottom: tex!("shaft_end"), front: Some(tex!("belt_side")) },
        (Kind::Mixer, _) => Faces { side: tex!("mixer_side"), top: tex!("mixer_top"), bottom: tex!("mixer_bottom"), front: None },
        (Kind::Arm, _) => Faces { side: tex!("arm_side"), top: tex!("arm_top"), bottom: tex!("brass_casing"), front: None },
        (Kind::Turntable, _) => Faces { side: tex!("turntable_side"), top: tex!("turntable_top"), bottom: tex!("shaft_end"), front: None },
        (Kind::SpeedController, _) => Faces { side: tex!("speed_controller_side"), top: tex!("speed_controller_top"), bottom: tex!("brass_casing"), front: None },
        (Kind::RopePulley, _) => Faces { side: tex!("pulley_side"), top: tex!("andesite_casing"), bottom: tex!("rope"), front: Some(tex!("pulley_end")) },
        (Kind::Backtank, _) => Faces { side: tex!("backtank_side"), top: tex!("backtank_top"), bottom: tex!("andesite_casing"), front: None },
        (Kind::NetheriteBacktank, _) => Faces { side: tex!("netherite_backtank_side"), top: tex!("netherite_backtank_top"), bottom: tex!("andesite_casing"), front: None },
        (Kind::ElevatorPulley, _) => Faces { side: tex!("elevator_pulley_side"), top: tex!("brass_casing"), bottom: tex!("elevator_belt"), front: Some(tex!("elevator_pulley_end")) },
        (Kind::GirderShaft, _) => Faces { side: tex!("girder_side"), top: tex!("girder_side"), bottom: tex!("girder_shaft_end"), front: Some(tex!("girder_shaft_end")) },
        (Kind::Press, _) => {
            let t = axis_tex(Kind::Press);
            Faces { side: t.side_h, top: tex!("andesite_casing"), bottom: tex!("press_bottom"), front: None }
        }
        (k, Style::Axis) => {
            let t = axis_tex(k);
            Faces { side: t.side_v, top: t.end, bottom: t.end, front: None }
        }
        (k, _) => {
            let t = facing_tex(k);
            Faces { side: t.side, top: t.side, bottom: t.back, front: Some(t.front) }
        }
    }
}

/// Create's wooden parts and casings: an axe digs them and they sound like wood, but they
/// never burn (every wooden block of ours is made `fireproof` at the end of `content`), so
/// a fan blowing through fire does not set itself alight.
const WOODEN: BlockMaterial = BlockMaterial::Wood;

/// What a part's block is made of (its sounds, the tool that digs it fast).
fn material(kind: Kind) -> BlockMaterial {
    match kind {
        Kind::Cogwheel | Kind::LargeCogwheel | Kind::HandCrank | Kind::WaterWheel | Kind::LargeWaterWheel => WOODEN,
        Kind::EncasedShaft | Kind::Gearbox | Kind::Clutch | Kind::Gearshift | Kind::Fan | Kind::Speedometer | Kind::Stressometer => {
            WOODEN
        }
        Kind::Millstone | Kind::CrushingWheel => BlockMaterial::Stone,
        Kind::GantryCarriage | Kind::Mixer | Kind::Deployer | Kind::Ejector | Kind::Piston | Kind::StickyPiston | Kind::Bearing | Kind::Windmill | Kind::RopePulley => WOODEN,
        Kind::Clockwork | Kind::ElevatorPulley | Kind::Backtank | Kind::NetheriteBacktank => BlockMaterial::Metal,
        Kind::GantryShaft | Kind::Flywheel | Kind::ChainConveyor | Kind::ValveHandle(_) => BlockMaterial::Metal,
        Kind::CuckooClock | Kind::MysteriousCuckooClock => WOODEN,
        Kind::Belt | Kind::BeltPulley | Kind::SideBelt | Kind::SideBeltPulley => BlockMaterial::Wool,
        Kind::Shaft | Kind::Press | Kind::Drill | Kind::Saw | Kind::CreativeMotor | Kind::Arm | Kind::GirderShaft => BlockMaterial::Metal,
        Kind::BrassEncasedShaft
        | Kind::AndesiteEncasedCogwheel
        | Kind::BrassEncasedCogwheel
        | Kind::AndesiteEncasedLargeCogwheel
        | Kind::BrassEncasedLargeCogwheel
        | Kind::ChainDrive
        | Kind::ChainGearshift => WOODEN,
        Kind::Pump | Kind::Valve => BlockMaterial::Metal,
        Kind::HosePulley => WOODEN,
        Kind::PoweredShaft => BlockMaterial::Metal,
        Kind::SpeedController | Kind::SequencedGearshift | Kind::Turntable => WOODEN,
        Kind::Crafter => BlockMaterial::Metal,
    }
}

/// Plain items of Create's that only take part in recipes: id, name.
pub const MATERIALS: &[(&str, &str)] = &[
    ("crushed_raw_iron", "Crushed Iron Ore"),
    ("crushed_raw_gold", "Crushed Gold Ore"),
    ("crushed_raw_copper", "Crushed Copper Ore"),
    ("crushed_raw_zinc", "Crushed Zinc Ore"),
    ("raw_zinc", "Raw Zinc"),
    ("pulp", "Pulp"),
    ("transmitter", "Transmitter"),
    ("cardboard", "Cardboard"),
    ("zinc_ingot", "Zinc Ingot"),
    ("zinc_nugget", "Zinc Nugget"),
    ("copper_nugget", "Copper Nugget"),
    ("brass_ingot", "Brass Ingot"),
    ("brass_nugget", "Brass Nugget"),
    ("brass_sheet", "Brass Sheet"),
    ("cinder_flour", "Cinder Flour"),
    ("powdered_obsidian", "Powdered Obsidian"),
    ("whisk", "Whisk"),
    ("blaze_cake_base", "Blaze Cake Base"),
    ("brass_hand", "Brass Hand"),
    ("electron_tube", "Electron Tube"),
    ("precision_mechanism", "Precision Mechanism"),
    ("incomplete_precision_mechanism", "Incomplete Precision Mechanism"),
    ("incomplete_track", "Incomplete Track"),
    ("unprocessed_obsidian_sheet", "Unprocessed Obsidian Sheet"),
    ("sturdy_sheet", "Sturdy Sheet"),
    ("crafter_slot_cover", "Crafter Slot Cover"),
    ("rose_quartz", "Rose Quartz"),
    ("polished_rose_quartz", "Polished Rose Quartz"),
];

/// Plain blocks: id, name, material, the tool level digging needs (None: any), hardness.
pub const PLAIN_BLOCKS: &[(&str, &str, BlockMaterial, Option<ToolLevel>, f32)] = &[
    ("zinc_ore", "Zinc Ore", BlockMaterial::Stone, Some(ToolLevel::Stone), 3.0),
    ("cardboard_block", "Cardboard Block", BlockMaterial::Wool, None, 0.5),
    ("bound_cardboard_block", "Bound Block of Cardboard", BlockMaterial::Wool, None, 0.5),
    ("rose_quartz_block", "Block of Rose Quartz", BlockMaterial::Stone, Some(ToolLevel::Wood), 0.8),
    ("rose_quartz_tiles", "Rose Quartz Tiles", BlockMaterial::Stone, Some(ToolLevel::Wood), 0.8),
    ("small_rose_quartz_tiles", "Small Rose Quartz Tiles", BlockMaterial::Stone, Some(ToolLevel::Wood), 0.8),
    ("deepslate_zinc_ore", "Deepslate Zinc Ore", BlockMaterial::Stone, Some(ToolLevel::Stone), 4.5),
    ("raw_zinc_block", "Block of Raw Zinc", BlockMaterial::Stone, Some(ToolLevel::Stone), 5.0),
    ("zinc_block", "Block of Zinc", BlockMaterial::Metal, Some(ToolLevel::Stone), 5.0),
    ("brass_block", "Block of Brass", BlockMaterial::Metal, Some(ToolLevel::Stone), 5.0),
    ("experience_block", "Block of Experience", BlockMaterial::Metal, None, 0.5),
    ("asurine", "Asurine", BlockMaterial::Stone, Some(ToolLevel::Wood), 1.25),
    ("crimsite", "Crimsite", BlockMaterial::Stone, Some(ToolLevel::Wood), 1.25),
    ("limestone", "Limestone", BlockMaterial::Stone, Some(ToolLevel::Wood), 1.25),
    ("ochrum", "Ochrum", BlockMaterial::Stone, Some(ToolLevel::Wood), 1.25),
    ("scorchia", "Scorchia", BlockMaterial::Stone, Some(ToolLevel::Wood), 1.25),
    ("scoria", "Scoria", BlockMaterial::Stone, Some(ToolLevel::Wood), 1.25),
    ("veridium", "Veridium", BlockMaterial::Stone, Some(ToolLevel::Wood), 1.25),
];

fn seat_texture(color: &str) -> &'static [u8] {
    match color {
        "white" => tex!("white_seat"),
        "orange" => tex!("orange_seat"),
        "magenta" => tex!("magenta_seat"),
        "light_blue" => tex!("light_blue_seat"),
        "yellow" => tex!("yellow_seat"),
        "lime" => tex!("lime_seat"),
        "pink" => tex!("pink_seat"),
        "gray" => tex!("gray_seat"),
        "light_gray" => tex!("light_gray_seat"),
        "cyan" => tex!("cyan_seat"),
        "purple" => tex!("purple_seat"),
        "blue" => tex!("blue_seat"),
        "brown" => tex!("brown_seat"),
        "green" => tex!("green_seat"),
        "red" => tex!("red_seat"),
        _ => tex!("black_seat"),
    }
}

fn sail_texture(color: &str) -> &'static [u8] {
    match color {
        "white" => tex!("white_sail"),
        "orange" => tex!("orange_sail"),
        "magenta" => tex!("magenta_sail"),
        "light_blue" => tex!("light_blue_sail"),
        "yellow" => tex!("yellow_sail"),
        "lime" => tex!("lime_sail"),
        "pink" => tex!("pink_sail"),
        "gray" => tex!("gray_sail"),
        "light_gray" => tex!("light_gray_sail"),
        "cyan" => tex!("cyan_sail"),
        "purple" => tex!("purple_sail"),
        "blue" => tex!("blue_sail"),
        "brown" => tex!("brown_sail"),
        "green" => tex!("green_sail"),
        "red" => tex!("red_sail"),
        _ => tex!("black_sail"),
    }
}

fn texture(name: &str) -> &'static [u8] {
    match name {
        "crushed_raw_iron" => tex!("crushed_raw_iron"),
        "crushed_raw_gold" => tex!("crushed_raw_gold"),
        "crushed_raw_copper" => tex!("crushed_raw_copper"),
        "crushed_raw_zinc" => tex!("crushed_raw_zinc"),
        "raw_zinc" => tex!("raw_zinc"),
        "zinc_ingot" => tex!("zinc_ingot"),
        "zinc_nugget" => tex!("zinc_nugget"),
        "copper_nugget" => tex!("copper_nugget"),
        "brass_ingot" => tex!("brass_ingot"),
        "brass_nugget" => tex!("brass_nugget"),
        "brass_sheet" => tex!("brass_sheet"),
        "cinder_flour" => tex!("cinder_flour"),
        "powdered_obsidian" => tex!("powdered_obsidian"),
        "whisk" => tex!("whisk"),
        "blaze_cake_base" => tex!("blaze_cake_base"),
        "brass_hand" => tex!("brass_hand"),
        "electron_tube" => tex!("electron_tube"),
        "precision_mechanism" => tex!("precision_mechanism"),
        "incomplete_precision_mechanism" => tex!("incomplete_precision_mechanism"),
        "incomplete_track" => tex!("incomplete_track"),
        "unprocessed_obsidian_sheet" => tex!("unprocessed_obsidian_sheet"),
        "sturdy_sheet" => tex!("sturdy_sheet"),
        "crafter_slot_cover" => tex!("crafter_slot_cover"),
        "rose_quartz" => tex!("rose_quartz"),
        "polished_rose_quartz" => tex!("polished_rose_quartz"),
        "zinc_ore" => tex!("zinc_ore"),
        "deepslate_zinc_ore" => tex!("deepslate_zinc_ore"),
        "raw_zinc_block" => tex!("raw_zinc_block"),
        "zinc_block" => tex!("zinc_block"),
        "brass_block" => tex!("brass_block"),
        "experience_block" => tex!("experience_block"),
        "asurine" => tex!("asurine"),
        "crimsite" => tex!("crimsite"),
        "limestone" => tex!("limestone"),
        "ochrum" => tex!("ochrum"),
        "scorchia" => tex!("scorchia"),
        "scoria" => tex!("scoria"),
        "veridium" => tex!("veridium"),
        "pulp" => tex!("pulp"),
        "transmitter" => tex!("transmitter"),
        "cardboard" => tex!("cardboard"),
        "cardboard_block" => tex!("cardboard_block"),
        "bound_cardboard_block" => tex!("bound_cardboard_block"),
        "rose_quartz_block" => tex!("rose_quartz_block"),
        "rose_quartz_tiles" => tex!("rose_quartz_tiles"),
        "small_rose_quartz_tiles" => tex!("small_rose_quartz_tiles"),
        _ => unreachable!("no texture for {name}"),
    }
}

pub fn content() -> Content {
    let mut c = panels::content(Content::new(), "create", &[], &panels::looks::MACHINE)
        // Materials.
        .item(CustomItem::new("andesite_alloy", "Andesite Alloy", tex!("andesite_alloy")))
        .item(CustomItem::new("copper_backtank", "Copper Backtank", tex!("copper_backtank")).armour(ArmourSpec::new(ArmourPiece::Chestplate, ArmourLook::Copper).worn(tex!("worn_copper"))))
        .item(CustomItem::new("copper_diving_helmet", "Copper Diving Helmet", tex!("copper_diving_helmet")).armour(ArmourSpec::new(ArmourPiece::Helmet, ArmourLook::Copper).worn(tex!("worn_copper")).view(tex!("view_copper"))))
        .item(CustomItem::new("copper_diving_boots", "Copper Diving Boots", tex!("copper_diving_boots")).armour(ArmourSpec::new(ArmourPiece::Boots, ArmourLook::Copper).worn(tex!("worn_copper"))))
        .item(CustomItem::new("netherite_backtank", "Netherite Backtank", tex!("netherite_backtank")).armour(ArmourSpec::new(ArmourPiece::Chestplate, ArmourLook::Netherite).worn(tex!("worn_netherite"))))
        .item(CustomItem::new("netherite_diving_helmet", "Netherite Diving Helmet", tex!("netherite_diving_helmet")).armour(ArmourSpec::new(ArmourPiece::Helmet, ArmourLook::Netherite).worn(tex!("worn_netherite")).view(tex!("view_netherite"))))
        .item(CustomItem::new("netherite_diving_boots", "Netherite Diving Boots", tex!("netherite_diving_boots")).armour(ArmourSpec::new(ArmourPiece::Boots, ArmourLook::Netherite).worn(tex!("worn_netherite"))))
        .item(CustomItem::new("extendo_grip", "Extendo Grip", tex!("extendo_grip")).max_stack(1).handheld())
        .item(CustomItem::new("empty_schematic", "Empty Schematic", tex!("empty_schematic")))
        .item(CustomItem::new("schematic", "Schematic", tex!("schematic")).max_stack(1))
        .item(CustomItem::new("schematic_and_quill", "Schematic and Quill", tex!("schematic_and_quill")).max_stack(1))
        .item(CustomItem::new("clipboard", "Clipboard", tex!("clipboard")).max_stack(1))
        .item(CustomItem::new("shopping_list", "Shopping List", tex!("clipboard")).max_stack(1))
        .item(CustomItem::new("schedule", "Train Schedule", tex!("schedule")))
        .item(CustomItem::new("minecart_coupling", "Minecart Coupling", tex!("minecart_coupling")))
        .item(CustomItem::new("crafting_blueprint", "Crafting Blueprint", tex!("crafting_blueprint")))
        .item(CustomItem::new("cardboard_sword", "Cardboard Sword", tex!("cardboard_sword")).max_stack(1).handheld().tool(ToolSpec::new(ToolKind::Sword, ToolTier::Wood).durability(59).attack_damage(1.0).attack_speed(1.6)).repaired_by(&["create:cardboard"]))
        .item(CustomItem::new("minecart_contraption", "Minecart Contraption", tex!("minecart_contraption")).max_stack(1))
        // Cardboard armour (`CardboardArmorItem`, `AllArmorMaterials.CARDBOARD`): one point each.
        .item(CustomItem::new("cardboard_helmet", "Cardboard Helmet", tex!("cardboard_helmet")).armour(ArmourSpec::new(ArmourPiece::Helmet, ArmourLook::Leather).protection(1).worn(tex!("worn_cardboard"))))
        .item(CustomItem::new("cardboard_chestplate", "Cardboard Chestplate", tex!("cardboard_chestplate")).armour(ArmourSpec::new(ArmourPiece::Chestplate, ArmourLook::Leather).protection(1).worn(tex!("worn_cardboard"))))
        .item(CustomItem::new("cardboard_leggings", "Cardboard Leggings", tex!("cardboard_leggings")).armour(ArmourSpec::new(ArmourPiece::Leggings, ArmourLook::Leather).protection(1).worn(tex!("worn_cardboard_legs"))))
        .item(CustomItem::new("cardboard_boots", "Cardboard Boots", tex!("cardboard_boots")).armour(ArmourSpec::new(ArmourPiece::Boots, ArmourLook::Leather).protection(1).worn(tex!("worn_cardboard"))))
        .item(CustomItem::new("filter", "List Filter", tex!("filter")).max_stack(1))
        .item(CustomItem::new("attribute_filter", "Attribute Filter", tex!("attribute_filter")).max_stack(1))
        .item(CustomItem::new("linked_controller", "Linked Controller", tex!("linked_controller")).max_stack(1))
        .item(CustomItem::new("wand_of_symmetry", "Wand of Symmetry", tex!("wand_of_symmetry")).max_stack(1).handheld())
        .item(CustomItem::new("potato_cannon", "Potato Cannon", tex!("potato_cannon")).max_stack(1).handheld())
        .item(CustomItem::new("iron_sheet", "Iron Sheet", tex!("iron_sheet")))
        .item(CustomItem::new("belt_connector", "Mechanical Belt", tex!("belt_connector")))
        .item(CustomItem::new("golden_sheet", "Golden Sheet", tex!("golden_sheet")))
        .item(CustomItem::new("copper_sheet", "Copper Sheet", tex!("copper_sheet")))
        .item(CustomItem::new("wheat_flour", "Wheat Flour", tex!("wheat_flour")))
        .item(CustomItem::new("dough", "Dough", tex!("dough")))
        .item(CustomItem::new("propeller", "Propeller", tex!("propeller")))
        // Tools.
        .item(CustomItem::new("wrench", "Wrench", tex!("wrench")).max_stack(1).handheld())
        .item(
            CustomItem::new("goggles", "Engineer's Goggles", tex!("goggles"))
                .armour(ArmourSpec::new(ArmourPiece::Helmet, ArmourLook::Leather).protection(0).worn(tex!("worn_goggles"))),
        )
        // Plain blocks.
        .block(CustomBlock::new("andesite_casing", "Andesite Casing", tex!("andesite_casing")).material(WOODEN))
        .block(CustomBlock::new("brass_casing", "Brass Casing", tex!("brass_casing")).material(WOODEN))
        .block(
            CustomBlock::new("andesite_alloy_block", "Block of Andesite Alloy", tex!("andesite_alloy_block"))
                .material(BlockMaterial::Stone)
                .needs(ToolLevel::Wood),
        );

    for (id, name) in MATERIALS {
        c = c.item(CustomItem::new(id, name, texture(id)));
    }
    // Experience nuggets give their experience when used (`ExperienceNuggetItem`).
    c = c.item(CustomItem::new("experience_nugget", "Nugget of Experience", tex!("experience_nugget")));
    // The blaze cake is a burner's fuel (it superheats).
    c = c.item(CustomItem::new("blaze_cake", "Blaze Cake", tex!("blaze_cake")));
    // The metal girder (`GirderBlock`): an iron beam lying along the way it was placed,
    // open between its flanges.
    c = c.block(
        CustomBlock::new("metal_girder", "Metal Girder", tex!("girder_side"))
            .top(tex!("girder_end"))
            .bottom(tex!("girder_end"))
            .material(BlockMaterial::Metal)
            .hardness(2.0)
            .see_through()
            .turns(BlockTurn::Axis),
    );
    // A linked controller set down on a lectern (`LecternControllerBlock`).
    c = c.block(
        CustomBlock::new("lectern_controller", "Lectern Controller", tex!("lectern_controller_side"))
            .top(tex!("lectern_controller_top"))
            .bottom(tex!("lectern_controller_bottom"))
            .material(WOODEN)
            .hardness(2.5)
            .turns(BlockTurn::Horizontal)
            .drops("minecraft:lectern", 1, 1),
    );
    c = c.item(CustomItem::new("creative_blaze_cake", "Creative Blaze Cake", tex!("creative_blaze_cake")));
    // The creative crate and fluid tank: endless supplies for testing builds.
    c = c
        .block(CustomBlock::new("creative_crate", "Creative Crate", tex!("creative_crate_side")).top(tex!("creative_crate_top")).bottom(tex!("creative_crate_top")).material(BlockMaterial::Metal).hardness(-1.0))
        .block(CustomBlock::new("creative_fluid_tank", "Creative Fluid Tank", tex!("creative_fluid_tank_side")).top(tex!("creative_fluid_tank_top")).bottom(tex!("creative_fluid_tank_top")).material(BlockMaterial::Metal).hardness(-1.0));
    // Sand paper polishes what the other hand holds when held in use for a moment, and
    // scrapes copper (8 uses, `SandPaperItem`).
    c = c
        .item(CustomItem::new("sand_paper", "Sand Paper", tex!("sand_paper")).max_stack(1).held(sanding()))
        .item(CustomItem::new("red_sand_paper", "Red Sand Paper", tex!("red_sand_paper")).max_stack(1).held(sanding()));
    // The stone palettes: cut, polished, bricks, small bricks, layered and pillar blocks of
    // fourteen stones, and slabs (`AllPaletteBlockPatterns`).
    for &(id, name, side, top, shape) in crate::palette::BLOCKS {
        let mut b = CustomBlock::new(id, name, side).top(top).bottom(top).material(BlockMaterial::Stone).hardness(1.25).needs(ToolLevel::Wood);
        match shape {
            "slab" => b = b.shape(BlockShape::Halves).waterlogs(),
            "stairs" => b = b.shape(BlockShape::Stairs).waterlogs(),
            _ => {}
        }
        if id.ends_with("_pillar") {
            b = b.turns(BlockTurn::Axis);
        }
        c = c.block(b);
    }
    // Create's own stones are plugin items, which the stonecutter cannot take: the saw cuts
    // those (`recipes::cutting`).
    for &(name, stone, result, count) in crate::palette::CUTTING.iter().filter(|r| r.1.starts_with("minecraft:")) {
        c = c.recipe(CustomRecipe::stonecutting(name, stone).makes(result, count));
    }
    for &(name, block, slab) in crate::palette::SLABS {
        c = c.recipe(CustomRecipe::shaped(name, &["XXX"]).key('X', block).makes(slab, 6));
    }
    for &(name, block, stairs) in crate::palette::STAIRS {
        c = c.recipe(CustomRecipe::shaped(name, &["X  ", "XX ", "XXX"]).key('X', block).makes(stairs, 4));
    }
    // Windows and framed glass (`AllPaletteBlocks`): see-through, cut or framed from glass.
    for &(id, name, pic, frame) in crate::palette::WINDOWS {
        c = c.block(CustomBlock::new(id, name, pic).material(BlockMaterial::Stone).hardness(0.3).see_through());
        match frame {
            Some(f) => c = c.recipe(CustomRecipe::shaped(id, &[" # ", "#X#"]).key('#', f).key('X', "minecraft:glass").makes(&format!("create:{id}"), 2)),
            None => c = c.recipe(CustomRecipe::stonecutting(&format!("{id}_from_glass_stonecutting"), "minecraft:glass").makes(&format!("create:{id}"), 1)),
        }
    }
    for &(id, name, pic) in crate::palette::COPPER {
        if id == "copper_shingles" || id == "copper_tiles" {
            c = c.recipe(CustomRecipe::stonecutting(&format!("{id}_from_ingots_copper_stonecutting"), "minecraft:copper_ingot").makes(&format!("create:{id}"), 2));
        }
        c = c.block(CustomBlock::new(id, name, pic).material(BlockMaterial::Metal).hardness(3.0).needs(ToolLevel::Stone));
    }
    for &(id, name, pic) in crate::palette::IRON_BLOCKS {
        c = c
            .block(CustomBlock::new(id, name, pic).material(BlockMaterial::Metal).hardness(5.0).needs(ToolLevel::Stone))
            .recipe(CustomRecipe::stonecutting(&format!("{id}_from_ingots_iron_stonecutting"), "minecraft:iron_ingot").makes(&format!("create:{id}"), 2));
    }
    for &(id, name, material, needs, hardness) in PLAIN_BLOCKS {
        let mut b = CustomBlock::new(id, name, texture(id)).material(material).hardness(hardness);
        if let Some(level) = needs {
            b = b.needs(level);
        }
        if id == "zinc_ore" || id == "deepslate_zinc_ore" {
            b = b.drops("create:raw_zinc", 1, 1);
        }
        c = c.block(b);
    }
    // The basin and the blaze burner: blocks the processing machines work with.
    c = c
        .block(CustomBlock::new("andesite_funnel", "Andesite Funnel", tex!("andesite_funnel_side")).front(tex!("andesite_funnel_front")).material(WOODEN).hardness(1.0).turns(BlockTurn::Facing))
        .block(CustomBlock::new("brass_funnel", "Brass Funnel", tex!("brass_funnel_side")).front(tex!("brass_funnel_front")).material(BlockMaterial::Metal).hardness(1.0).turns(BlockTurn::Facing))
        .block(
            CustomBlock::new("item_vault", "Item Vault", tex!("item_vault_side"))
                .top(tex!("item_vault_top"))
                .bottom(tex!("item_vault_top"))
                .front(tex!("item_vault_end"))
                .material(BlockMaterial::Metal)
                .hardness(5.0)
                .needs(ToolLevel::Wood)
                .turns(BlockTurn::Horizontal),
        )
        .block(CustomBlock::new("andesite_tunnel", "Andesite Tunnel", tex!("andesite_tunnel_side")).top(tex!("andesite_tunnel_top")).bottom(tex!("andesite_tunnel_top")).material(WOODEN).hardness(1.0))
        .block(CustomBlock::new("brass_tunnel", "Brass Tunnel", tex!("brass_tunnel_side")).top(tex!("brass_tunnel_top")).bottom(tex!("brass_tunnel_top")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::new("chute", "Chute", tex!("chute_side")).top(tex!("chute_top")).bottom(tex!("chute_top")).material(BlockMaterial::Metal).hardness(2.5))
        .block(CustomBlock::new("smart_chute", "Smart Chute", tex!("smart_chute_side")).top(tex!("chute_top")).bottom(tex!("chute_top")).material(BlockMaterial::Metal).hardness(2.5))
        .block(CustomBlock::new("depot", "Depot", tex!("depot_side")).top(tex!("depot_top")).bottom(tex!("andesite_casing")).material(BlockMaterial::Stone).hardness(1.5))
        .block(CustomBlock::new("basin", "Basin", tex!("basin_side")).top(tex!("basin_top")).bottom(tex!("basin_side")).material(BlockMaterial::Stone).hardness(1.5))
        .block(
            CustomBlock::new("empty_blaze_burner", "Empty Blaze Burner", tex!("blaze_burner_empty"))
                .material(BlockMaterial::Metal)
                .hardness(1.5),
        );
    for (state, name, light) in [("smouldering", "Blaze Burner", 0), ("kindled", "Blaze Burner (Kindled)", 12), ("seething", "Blaze Burner (Seething)", 15)] {
        let tex = match state {
            "smouldering" => tex!("blaze_burner_smouldering"),
            "kindled" => tex!("blaze_burner_kindled"),
            _ => tex!("blaze_burner_seething"),
        };
        let id = if state == "smouldering" { "blaze_burner".to_string() } else { format!("blaze_burner_{state}") };
        let mut b = CustomBlock::new(&id, name, tex).material(BlockMaterial::Metal).hardness(1.5).light(light);
        if state != "smouldering" {
            b = b.drops("create:blaze_burner", 1, 1);
        }
        c = c.block(b);
    }

    // A blaze burner lit with flint and steel, no blaze in it (`LitBlazeBurnerBlock`), with
    // a regular or soul flame.
    for (id, name, tex, light) in [("lit_blaze_burner", "Lit Blaze Burner", tex!("blaze_burner_lit"), 13), ("lit_blaze_burner_soul", "Lit Blaze Burner (Soul)", tex!("blaze_burner_lit_soul"), 10)] {
        c = c.block(CustomBlock::new(id, name, tex).material(BlockMaterial::Metal).hardness(1.5).light(light).drops("create:empty_blaze_burner", 1, 1));
    }

    // Kinetic blocks: one per part, turning the way Create's does.
    // Fluids: copper casing, pipes, tanks, the spout and the item drain.
    c = c
        .block(CustomBlock::new("copper_casing", "Copper Casing", tex!("copper_casing")).material(WOODEN))
        .block(CustomBlock::new("steam_engine", "Steam Engine", tex!("steam_engine_side")).front(tex!("steam_engine_front")).material(BlockMaterial::Metal).hardness(2.0).turns(BlockTurn::Facing))
        .block(CustomBlock::new("encased_fluid_pipe", "Encased Fluid Pipe", tex!("encased_pipe")).material(WOODEN).hardness(1.5).drops("create:fluid_pipe", 1, 1))
        .block(
            CustomBlock::new("smart_fluid_pipe", "Smart Fluid Pipe", tex!("smart_pipe_side"))
                .front(tex!("smart_pipe_end"))
                .material(BlockMaterial::Metal)
                .hardness(1.0)
                .turns(BlockTurn::Facing),
        )
        .block(CustomBlock::new("fluid_pipe", "Fluid Pipe", tex!("fluid_pipe_side")).top(tex!("fluid_pipe_end")).bottom(tex!("fluid_pipe_end")).material(BlockMaterial::Metal).hardness(1.0))
        .block(
            CustomBlock::new("glass_fluid_pipe", "Glass Fluid Pipe", tex!("glass_fluid_pipe_side"))
                .top(tex!("fluid_pipe_end"))
                .bottom(tex!("fluid_pipe_end"))
                .material(BlockMaterial::Metal)
                .hardness(1.0)
                .drops("create:fluid_pipe", 1, 1)
                .turns(BlockTurn::Axis),
        )
        .block(
            CustomBlock::new("fluid_tank", "Fluid Tank", tex!("fluid_tank_side"))
                .top(tex!("fluid_tank_top"))
                .bottom(tex!("fluid_tank_top"))
                .material(BlockMaterial::Metal)
                .hardness(1.5),
        )
        .block(CustomBlock::new("spout", "Spout", tex!("spout_side")).top(tex!("spout_top")).bottom(tex!("spout_bottom")).material(BlockMaterial::Metal).hardness(1.5))
        .block(CustomBlock::new("item_drain", "Item Drain", tex!("item_drain_side")).top(tex!("item_drain_top")).bottom(tex!("copper_casing")).material(BlockMaterial::Metal).hardness(1.5));

    // Redstone: links, the analog lever, the threshold switch and the smart observer, each
    // facing away from the block it is on.
    for (id, name, front, side, material) in [
        ("redstone_link", "Redstone Link", tex!("redstone_link_front"), tex!("redstone_link_side"), BlockMaterial::Metal),
        ("analog_lever", "Analog Lever", tex!("analog_lever_front"), tex!("andesite_casing"), WOODEN),
        ("stockpile_switch", "Threshold Switch", tex!("threshold_switch_front"), tex!("brass_casing"), BlockMaterial::Metal),
        ("content_observer", "Smart Observer", tex!("smart_observer_front"), tex!("brass_casing"), BlockMaterial::Metal),
    ] {
        c = c.block(CustomBlock::new(id, name, side).front(front).material(material).hardness(1.0).turns(BlockTurn::Facing).emits_redstone());
    }
    for color in crate::bearing::COLORS {
        let name = format!("{color}_sail");
        let display = format!("{} Sail", color.split('_').map(|w| { let mut ch = w.chars(); ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" "));
        let display = if color == "white" { "Windmill Sail".to_string() } else { display };
        c = c.block(CustomBlock::new(&name, &display, sail_texture(color)).material(BlockMaterial::Wool).hardness(0.8).turns(BlockTurn::Facing));
    }
    for color in crate::bearing::COLORS {
        let name = format!("{color}_toolbox");
        let words = color.split('_').map(|w| { let mut ch = w.chars(); ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
        c = c.block(
            CustomBlock::new(&name, &format!("{words} Toolbox"), tex!("toolbox_side")).top(sail_texture(color)).front(tex!("toolbox_front")).material(BlockMaterial::Metal).hardness(1.0).turns(BlockTurn::Horizontal).holds(BlockHolds::chest(1)),
        );
    }
    for color in crate::bearing::COLORS {
        let name = format!("{color}_seat");
        let words = color.split('_').map(|w| { let mut ch = w.chars(); ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
        c = c.block(CustomBlock::new(&name, &format!("{words} Seat"), seat_texture(color)).top(sail_texture(color)).material(BlockMaterial::Wool).hardness(0.8).shape(BlockShape::Slab));
        c = c.block(CustomBlock::new(&format!("{color}_table_cloth"), &format!("{words} Table Cloth"), sail_texture(color)).top(sail_texture(color)).material(BlockMaterial::Wool).hardness(0.5));
        c = c.block(
            CustomBlock::new(&format!("{color}_postbox"), &format!("{words} Postbox"), sail_texture(color))
                .front(tex!("postbox_front"))
                .top(tex!("postbox_top"))
                .material(BlockMaterial::Metal)
                .hardness(1.5)
                .turns(BlockTurn::Horizontal),
        );
    }
    c = c
        .block(CustomBlock::new("steam_whistle", "Steam Whistle", tex!("whistle_side")).front(tex!("whistle_front")).top(tex!("whistle_top")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("steam_whistle_extension", "Steam Whistle Extension", tex!("whistle_side")).top(tex!("whistle_top")).bottom(tex!("whistle_top")).material(BlockMaterial::Metal).hardness(1.5).drops_nothing())
        .block(CustomBlock::new("piston_extension_pole", "Piston Extension Pole", tex!("pole_side")).front(tex!("pole_end")).bottom(tex!("pole_end")).material(WOODEN).hardness(1.0).turns(BlockTurn::Facing))
        .block(CustomBlock::new("mechanical_piston_head", "Mechanical Piston Head", tex!("pole_side")).front(tex!("piston_head")).bottom(tex!("pole_end")).material(WOODEN).hardness(1.0).turns(BlockTurn::Facing).drops_nothing())
        // Slime on a chassis's side shows (`AbstractChassisBlock`'s sticky_<side> properties,
        // here named by the side of the block's own picture: see contraption::show_sticky).
        .block(linear_sticky(CustomBlock::new("linear_chassis", "Linear Chassis", tex!("linear_chassis_side")).top(tex!("linear_chassis_end")).bottom(tex!("linear_chassis_end")).material(WOODEN).hardness(2.0).turns(BlockTurn::Axis)))
        .block(linear_sticky(CustomBlock::new("secondary_linear_chassis", "Secondary Linear Chassis", tex!("secondary_chassis_side")).top(tex!("linear_chassis_end")).bottom(tex!("linear_chassis_end")).material(WOODEN).hardness(2.0).turns(BlockTurn::Axis)))
        .block(radial_sticky(CustomBlock::new("radial_chassis", "Radial Chassis", tex!("radial_chassis_side")).top(tex!("radial_chassis_end")).bottom(tex!("radial_chassis_end")).material(WOODEN).hardness(2.0).turns(BlockTurn::Axis)))
        .block(CustomBlock::new("track", "Train Track", tex!("track_side")).top(tex!("track_top")).material(BlockMaterial::Metal).hardness(0.8).shape(BlockShape::Slab).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("track_station", "Train Station", tex!("station_side")).top(tex!("station_top")).material(BlockMaterial::Metal).hardness(1.5))
        .block(CustomBlock::new("small_bogey", "Small Bogey", tex!("bogey_side")).top(tex!("railway_casing")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal).drops("create:railway_casing", 1, 1))
        .block(CustomBlock::new("large_bogey", "Large Bogey", tex!("large_bogey_side")).top(tex!("railway_casing")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal).drops("create:railway_casing", 1, 1))
        .block(CustomBlock::new("controls", "Train Controls", tex!("controls_side")).front(tex!("controls_front")).top(tex!("controls_top")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal))
        .block(
            CustomBlock::new("track_signal", "Train Signal", tex!("signal_side")).front(tex!("signal_green")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal)
                .property("state", [BlockValue::new("green").front(tex!("signal_green")), BlockValue::new("red").front(tex!("signal_red"))]),
        )
        .block(CustomBlock::new("track_observer", "Train Observer", tex!("track_observer_side")).top(tex!("track_observer_top")).material(BlockMaterial::Metal).hardness(1.5).emits_redstone())
        .block(
            CustomBlock::new("sticker", "Sticker", tex!("andesite_casing")).front(tex!("sticker_in")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Facing)
                .property("extended", [BlockValue::new("false").front(tex!("sticker_in")), BlockValue::new("true").front(tex!("sticker_out"))]),
        )
        .block(CustomBlock::new("schematic_table", "Schematic Table", tex!("schematic_table_side")).top(tex!("schematic_table_top")).material(WOODEN).hardness(2.0).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("schematicannon", "Schematicannon", tex!("schematicannon_side")).top(tex!("schematicannon_top")).material(BlockMaterial::Metal).hardness(2.0))
        .block(CustomBlock::new("railway_casing", "Train Casing", tex!("railway_casing")).material(BlockMaterial::Metal).hardness(2.0))
        // Sliding doors (`SlidingDoorBlock`): two blocks high, opened by hand and by redstone,
        // and on a train by the station it stops at (`train::doors`). Train and framed glass
        // trapdoors (`TrainTrapdoorBlock`).
        .block(CustomBlock::door("andesite_door", "Andesite Door", tex!("andesite_door_bottom"), tex!("andesite_door_top")).material(BlockMaterial::Metal).hardness(3.0))
        .block(CustomBlock::door("brass_door", "Brass Door", tex!("brass_door_bottom"), tex!("brass_door_top")).material(BlockMaterial::Metal).hardness(3.0))
        .block(CustomBlock::door("copper_door", "Copper Door", tex!("copper_door_bottom"), tex!("copper_door_top")).material(BlockMaterial::Metal).hardness(3.0))
        .block(CustomBlock::door("train_door", "Train Door", tex!("train_door_bottom"), tex!("train_door_top")).material(BlockMaterial::Metal).hardness(3.0))
        .block(CustomBlock::door("framed_glass_door", "Framed Glass Door", tex!("framed_glass_door_bottom"), tex!("framed_glass_door_top")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::trapdoor("train_trapdoor", "Train Trapdoor", tex!("train_trapdoor")).material(BlockMaterial::Metal).hardness(3.0))
        .block(CustomBlock::trapdoor("framed_glass_trapdoor", "Framed Glass Trapdoor", tex!("framed_glass_trapdoor")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::new("display_link", "Display Link", tex!("display_link_side")).front(tex!("display_link_front")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Facing))
        .block(CustomBlock::new("display_board", "Display Board", tex!("display_board_side")).front(tex!("display_board_front")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("cart_assembler", "Cart Assembler", tex!("cart_assembler_side")).top(tex!("cart_assembler_top")).material(BlockMaterial::Metal).hardness(1.5))
        .block(CustomBlock::new("redstone_contact", "Redstone Contact", tex!("contact_side")).front(tex!("contact_front")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Facing).emits_redstone())
        .block(CustomBlock::new("elevator_contact", "Elevator Contact", tex!("elevator_contact_side")).front(tex!("elevator_contact_front")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Facing).emits_redstone())
        .block(CustomBlock::new("mechanical_harvester", "Mechanical Harvester", tex!("harvester_side")).front(tex!("harvester_front")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("mechanical_roller", "Mechanical Roller", tex!("roller_side")).front(tex!("roller_front")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("mechanical_plough", "Mechanical Plough", tex!("plough_side")).front(tex!("plough_front")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("rope", "Rope", tex!("rope")).material(BlockMaterial::Wool).hardness(0.5).drops_nothing())
        .block(CustomBlock::new("pulley_magnet", "Pulley Magnet", tex!("pulley_magnet_side")).top(tex!("rope")).bottom(tex!("pulley_magnet_bottom")).material(BlockMaterial::Metal).hardness(0.5).drops_nothing())
        .block(CustomBlock::new("portable_storage_interface", "Portable Storage Interface", tex!("psi_side")).front(tex!("psi_front")).material(BlockMaterial::Metal).hardness(2.0).turns(BlockTurn::Facing))
        .block(CustomBlock::new("portable_fluid_interface", "Portable Fluid Interface", tex!("pfi_side")).front(tex!("pfi_front")).material(BlockMaterial::Metal).hardness(2.0).turns(BlockTurn::Facing))
        .block(CustomBlock::new("pulse_repeater", "Pulse Repeater", tex!("brass_casing")).top(tex!("pulse_repeater_top")).material(BlockMaterial::Metal).hardness(0.5).emits_redstone().turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("pulse_extender", "Pulse Extender", tex!("brass_casing")).top(tex!("pulse_extender_top")).material(BlockMaterial::Metal).hardness(0.5).emits_redstone().turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("pulse_timer", "Pulse Timer", tex!("brass_casing")).top(tex!("pulse_timer_top")).material(BlockMaterial::Metal).hardness(0.5).emits_redstone().turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("powered_latch", "Powered Latch", tex!("andesite_casing")).top(tex!("powered_latch_top")).material(BlockMaterial::Metal).hardness(0.5).emits_redstone().turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("powered_toggle_latch", "Powered Toggle Latch", tex!("andesite_casing")).top(tex!("toggle_latch_top")).material(BlockMaterial::Metal).hardness(0.5).emits_redstone().turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("rose_quartz_lamp", "Rose Quartz Lamp", tex!("rose_quartz_lamp")).material(BlockMaterial::Stone).hardness(0.3).emits_redstone())
        .block(CustomBlock::new("rose_quartz_lamp_lit", "Rose Quartz Lamp", tex!("rose_quartz_lamp_lit")).material(BlockMaterial::Stone).hardness(0.3).emits_redstone().light(15).drops("create:rose_quartz_lamp", 1, 1))
        .block(CustomBlock::new("contraption_controls", "Contraption Controls", tex!("andesite_casing")).front(tex!("controls_on")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal))
        .block(CustomBlock::new("contraption_controls_off", "Contraption Controls", tex!("andesite_casing")).front(tex!("controls_off")).material(BlockMaterial::Metal).hardness(1.5).turns(BlockTurn::Horizontal).drops("create:contraption_controls", 1, 1))
        .block(CustomBlock::new("nozzle", "Nozzle", tex!("nozzle_side")).front(tex!("nozzle_front")).material(BlockMaterial::Metal).hardness(1.5).see_through().turns(BlockTurn::Facing))
        .block(CustomBlock::new("repackager", "Repackager", tex!("repackager_side")).front(tex!("packager_front")).material(BlockMaterial::Metal).hardness(2.0).turns(BlockTurn::Facing))
        .block(CustomBlock::new("packager", "Packager", tex!("packager_side")).front(tex!("packager_front")).material(BlockMaterial::Metal).hardness(2.0).turns(BlockTurn::Facing))
        .item(CustomItem::new("cardboard_package", "Package", tex!("cardboard_package")).max_stack(1))
        .item(CustomItem::new("package_filter", "Package Filter", tex!("package_filter")))
        .block(CustomBlock::new("package_frogport", "Package Frogport", tex!("frogport_side")).top(tex!("frogport_top")).material(BlockMaterial::Metal).hardness(1.5))
        .block(CustomBlock::new("andesite_table_cloth", "Andesite Table Cover", tex!("andesite_casing")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::new("brass_table_cloth", "Brass Table Cover", tex!("brass_casing")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::new("copper_table_cloth", "Copper Table Cover", tex!("copper_casing")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::new("factory_gauge", "Factory Gauge", tex!("factory_gauge_side")).front(tex!("factory_gauge_front")).material(BlockMaterial::Metal).hardness(1.0).see_through().turns(BlockTurn::Facing))
        .block(CustomBlock::new("stock_link", "Stock Link", tex!("stock_link")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::new("stock_ticker", "Stock Ticker", tex!("stock_ticker_side")).top(tex!("stock_ticker_top")).material(BlockMaterial::Metal).hardness(1.5))
        .block(CustomBlock::new("redstone_requester", "Redstone Requester", tex!("requester_side")).top(tex!("requester_top")).material(BlockMaterial::Metal).hardness(1.5))
        .block(CustomBlock::new("desk_bell", "Desk Bell", tex!("desk_bell_side")).top(tex!("desk_bell_top")).material(BlockMaterial::Metal).hardness(0.8).emits_redstone())
        .block(CustomBlock::new("peculiar_bell", "Peculiar Bell", tex!("peculiar_bell")).material(BlockMaterial::Metal).hardness(1.0))
        .block(CustomBlock::new("haunted_bell", "Haunted Bell", tex!("haunted_bell")).material(BlockMaterial::Metal).hardness(1.0).light(4))
        .block(CustomBlock::new("placard", "Placard", tex!("placard")).material(BlockMaterial::Metal).hardness(0.5).see_through().emits_redstone())
        .block(CustomBlock::new("item_hatch", "Item Hatch", tex!("item_hatch")).material(BlockMaterial::Metal).hardness(1.5))
        .item(CustomItem::new("vertical_gearbox", "Vertical Gearbox", tex!("vertical_gearbox")))
        .item(CustomItem::new("tree_fertilizer", "Tree Fertilizer", tex!("tree_fertilizer")))
        .block(
            CustomBlock::new("water_wheel_structure", "Large Water Wheel", tex!("water_wheel_structure"))
                .material(WOODEN)
                .hardness(2.0)
                .drops_nothing()
                // Hidden while the wheel's turning model stands over it.
                .property(crate::visuals::TURNING, [BlockValue::new("still"), BlockValue::new("turning").model("blank")]),
        )
        .block(CustomBlock::new("sail_frame", "Windmill Sail Frame", tex!("sail_frame")).material(BlockMaterial::Wool).hardness(0.8).turns(BlockTurn::Facing))
        .item(CustomItem::new("super_glue", "Super Glue", tex!("super_glue")).max_stack(1))
        .block(CustomBlock::new("nixie_tube", "Nixie Tube", tex!("nixie_side")).front(tex!("nixie_front")).material(BlockMaterial::Metal).hardness(1.0).turns(BlockTurn::Horizontal).light(4));
    // Foods the spout makes (`AllFoods`): nutrition, and saturation as nutrition x modifier x 2.
    c = c
        .item(CustomItem::new("honeyed_apple", "Honeyed Apple", tex!("honeyed_apple")).food(FoodSpec::new(8, 12.8)))
        .item(CustomItem::new("sweet_roll", "Sweet Roll", tex!("sweet_roll")).food(FoodSpec::new(6, 9.6)))
        .item(CustomItem::new("chocolate_glazed_berries", "Chocolate Glazed Berries", tex!("chocolate_glazed_berries")).food(FoodSpec::new(7, 11.2)))
        .item(CustomItem::new("bar_of_chocolate", "Bar of Chocolate", tex!("bar_of_chocolate")).food(FoodSpec::new(6, 3.6)))
        .item(
            CustomItem::new("builders_tea", "Builder's Tea", tex!("builders_tea"))
                .max_stack(16)
                .food(FoodSpec::new(1, 1.2).drink().always_edible().effect(Effect::new("minecraft:haste", 180, 0), 1.0)),
        );
    for m in crate::visuals::models() {
        c = c.model(m);
    }
    for d in DEFS {
        let f = faces(d.kind, d.style);
        let mut b = CustomBlock::new(d.name, d.display, f.side).top(f.top).bottom(f.bottom).material(material(d.kind)).turns(blocks::turn(d.style));
        if let Some(front) = f.front {
            b = b.front(front);
        }
        // Parts drawn with a model of their shape, which turns while they do (`visuals`).
        if let Some(look) = crate::visuals::look_of(d.kind) {
            if let Some(m) = look.block {
                b = b.model(m);
            }
            b = b.property(crate::visuals::TURNING, [BlockValue::new("still"), BlockValue::new("turning").model("blank")]);
            if d.kind == Kind::Shaft {
                b = b.shape(BlockShape::Rod);
            }
        }
        if d.kind == Kind::Drill {
            b = b.model("drill_block");
        }
        if matches!(d.kind, Kind::Belt | Kind::BeltPulley | Kind::SideBelt | Kind::SideBeltPulley) {
            // A belt comes from (and gives back) the belt item, laid between two shafts.
            b = b.hardness(0.8).drops(crate::belt::CONNECTOR, 1, 1);
            if matches!(d.kind, Kind::Belt | Kind::BeltPulley) {
                // (Its underside goes the other way, and is seen from the other side: the same picture.)
                let (ahead, back) = (tex!("belt_top_ahead"), tex!("belt_top_back"));
                b = b.moves(PictureMoves::every(1)).property(
                    crate::belt::MOVING,
                    [BlockValue::new("still"), BlockValue::new("ahead").top(ahead).bottom(ahead), BlockValue::new("back").top(back).bottom(back)],
                );
            }
        }
        // Encased shafts and cogwheels give back what was encased (`encasedBase`'s loot).
        // A backtank set down gives back the worn backtank, with its air (`diving`).
        if matches!(d.kind, Kind::Backtank | Kind::NetheriteBacktank) {
            b = b.drops_nothing();
        }
        if d.kind == Kind::PoweredShaft {
            b = b.drops("create:shaft", 1, 1);
        }
        if let Some(inner) = blocks::encased_inner(d.kind) {
            b = b.drops(&blocks::item_id(inner), 1, 1);
        }
        c = c.block(b);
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
    // Create's own furnace recipes (crushed ores, dough) and blast furnace ones.
    for &(name, input, result, count, ticks, xp) in data::CREATE_SMELTING {
        let stations: &[CookingStation] = if input == "create:dough" { &[CookingStation::Furnace, CookingStation::Smoker] } else { &[CookingStation::Furnace] };
        c = c.recipe(CustomRecipe::cooking(name, input).stations(stations).cook_ticks(ticks).experience(xp).makes(result, count));
    }
    for &(name, input, result, count, ticks, xp) in data::CREATE_BLASTING {
        c = c.recipe(
            CustomRecipe::cooking(&format!("{name}_blasting"), input)
                .stations(&[CookingStation::BlastFurnace])
                .cook_ticks(ticks)
                .experience(xp)
                .makes(result, count),
        );
    }
    for b in c.blocks.iter_mut() {
        if b.material == BlockMaterial::Wood {
            b.fireproof = true;
        }
    }
    crate::shine::add(crate::advancements::files(crate::worldgen::land(c)))
}

fn linear_sticky(b: CustomBlock) -> CustomBlock {
    let s = tex!("linear_chassis_end_sticky");
    b.property("sticky_top", [BlockValue::new("false"), BlockValue::new("true").top(s)])
        .property("sticky_bottom", [BlockValue::new("false"), BlockValue::new("true").bottom(s)])
}

fn radial_sticky(b: CustomBlock) -> CustomBlock {
    // A block that lies along an axis can't have a picture for one side only: slime shows on
    // all four when every side is sticky, as spots when only some are.
    b.property(
        "sticky",
        [
            BlockValue::new("none"),
            BlockValue::new("some").texture(tex!("radial_chassis_side_spotted")),
            BlockValue::new("all").texture(tex!("radial_chassis_side_sticky")),
        ],
    )
}
