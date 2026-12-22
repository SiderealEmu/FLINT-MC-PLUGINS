//! The port's kinetic blocks: their ids, and how a block id says which part it is and
//! which way it sits.
//!
//! Each part is one block that turns (plugin API 0.14+), with vanilla's property for the
//! way it sits, as Create's own blocks have: `create:shaft[axis=x]`,
//! `create:mechanical_drill[facing=up]`, `create:mechanical_press[facing=east]`. A state
//! left out is the block's first way: axis `y`, or facing `north`.

use crate::kinetics::{Axis, Dir, Kind, Orient, Part};
use flint_plugin::prelude::BlockTurn;

/// How a kind of part can sit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Any of the three axes (`axis`, y by default).
    Axis,
    /// Lying down only, axis x or z (`facing` one of four ways: east or west is axis x).
    Horizontal,
    /// Any of six facings (`facing`, north by default).
    Facing,
    /// One way only.
    Fixed,
    /// Facing one of the four horizontal ways (`facing`, north by default).
    HorizontalFacing,
}

/// One kind of kinetic block.
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub kind: Kind,
    /// Create's id for it (`create:<name>`).
    pub name: &'static str,
    pub display: &'static str,
    pub style: Style,
}

pub const DEFS: &[Def] = &[
    Def { kind: Kind::Shaft, name: "shaft", display: "Shaft", style: Style::Axis },
    Def { kind: Kind::Cogwheel, name: "cogwheel", display: "Cogwheel", style: Style::Axis },
    Def { kind: Kind::LargeCogwheel, name: "large_cogwheel", display: "Large Cogwheel", style: Style::Axis },
    Def { kind: Kind::EncasedShaft, name: "andesite_encased_shaft", display: "Andesite Encased Shaft", style: Style::Axis },
    Def { kind: Kind::GirderShaft, name: "metal_girder_encased_shaft", display: "Metal Girder Encased Shaft", style: Style::Horizontal },
    Def { kind: Kind::Gearbox, name: "gearbox", display: "Gearbox", style: Style::Axis },
    Def { kind: Kind::Clutch, name: "clutch", display: "Clutch", style: Style::Axis },
    Def { kind: Kind::Gearshift, name: "gearshift", display: "Gearshift", style: Style::Axis },
    Def { kind: Kind::HandCrank, name: "hand_crank", display: "Hand Crank", style: Style::Facing },
    Def { kind: Kind::ValveHandle(0), name: "copper_valve_handle", display: "Copper Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(1), name: "white_valve_handle", display: "White Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(2), name: "orange_valve_handle", display: "Orange Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(3), name: "magenta_valve_handle", display: "Magenta Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(4), name: "light_blue_valve_handle", display: "Light Blue Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(5), name: "yellow_valve_handle", display: "Yellow Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(6), name: "lime_valve_handle", display: "Lime Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(7), name: "pink_valve_handle", display: "Pink Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(8), name: "gray_valve_handle", display: "Gray Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(9), name: "light_gray_valve_handle", display: "Light Gray Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(10), name: "cyan_valve_handle", display: "Cyan Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(11), name: "purple_valve_handle", display: "Purple Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(12), name: "blue_valve_handle", display: "Blue Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(13), name: "brown_valve_handle", display: "Brown Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(14), name: "green_valve_handle", display: "Green Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(15), name: "red_valve_handle", display: "Red Valve Handle", style: Style::Facing },
    Def { kind: Kind::ValveHandle(16), name: "black_valve_handle", display: "Black Valve Handle", style: Style::Facing },
    Def { kind: Kind::WaterWheel, name: "water_wheel", display: "Water Wheel", style: Style::Axis },
    Def { kind: Kind::LargeWaterWheel, name: "large_water_wheel", display: "Large Water Wheel", style: Style::Axis },
    Def { kind: Kind::Flywheel, name: "flywheel", display: "Flywheel", style: Style::Axis },
    Def { kind: Kind::ChainConveyor, name: "chain_conveyor", display: "Chain Conveyor", style: Style::Fixed },
    Def { kind: Kind::CuckooClock, name: "cuckoo_clock", display: "Cuckoo Clock", style: Style::HorizontalFacing },
    Def { kind: Kind::MysteriousCuckooClock, name: "mysterious_cuckoo_clock", display: "Cuckoo Clock", style: Style::HorizontalFacing },
    Def { kind: Kind::CreativeMotor, name: "creative_motor", display: "Creative Motor", style: Style::Facing },
    Def { kind: Kind::Millstone, name: "millstone", display: "Millstone", style: Style::Fixed },
    Def { kind: Kind::Press, name: "mechanical_press", display: "Mechanical Press", style: Style::Horizontal },
    Def { kind: Kind::Fan, name: "encased_fan", display: "Encased Fan", style: Style::Facing },
    Def { kind: Kind::Drill, name: "mechanical_drill", display: "Mechanical Drill", style: Style::Facing },
    Def { kind: Kind::Saw, name: "mechanical_saw", display: "Mechanical Saw", style: Style::Facing },
    Def { kind: Kind::Speedometer, name: "speedometer", display: "Speedometer", style: Style::Axis },
    Def { kind: Kind::Stressometer, name: "stressometer", display: "Stressometer", style: Style::Axis },
    Def { kind: Kind::CrushingWheel, name: "crushing_wheel", display: "Crushing Wheel", style: Style::Axis },
    Def { kind: Kind::Mixer, name: "mechanical_mixer", display: "Mechanical Mixer", style: Style::Fixed },
    Def { kind: Kind::Deployer, name: "deployer", display: "Deployer", style: Style::Facing },
    Def { kind: Kind::Ejector, name: "weighted_ejector", display: "Weighted Ejector", style: Style::HorizontalFacing },
    Def { kind: Kind::Belt, name: "belt", display: "Mechanical Belt", style: Style::HorizontalFacing },
    Def { kind: Kind::BeltPulley, name: "belt_pulley", display: "Mechanical Belt", style: Style::HorizontalFacing },
    Def { kind: Kind::SideBelt, name: "sideways_belt", display: "Mechanical Belt", style: Style::HorizontalFacing },
    Def { kind: Kind::SideBeltPulley, name: "sideways_belt_pulley", display: "Mechanical Belt", style: Style::HorizontalFacing },
    Def { kind: Kind::Arm, name: "mechanical_arm", display: "Mechanical Arm", style: Style::Fixed },
    Def { kind: Kind::BrassEncasedShaft, name: "brass_encased_shaft", display: "Brass Encased Shaft", style: Style::Axis },
    Def { kind: Kind::AndesiteEncasedCogwheel, name: "andesite_encased_cogwheel", display: "Andesite Encased Cogwheel", style: Style::Axis },
    Def { kind: Kind::BrassEncasedCogwheel, name: "brass_encased_cogwheel", display: "Brass Encased Cogwheel", style: Style::Axis },
    Def {
        kind: Kind::AndesiteEncasedLargeCogwheel,
        name: "andesite_encased_large_cogwheel",
        display: "Andesite Encased Large Cogwheel",
        style: Style::Axis,
    },
    Def { kind: Kind::BrassEncasedLargeCogwheel, name: "brass_encased_large_cogwheel", display: "Brass Encased Large Cogwheel", style: Style::Axis },
    Def { kind: Kind::ChainDrive, name: "encased_chain_drive", display: "Encased Chain Drive", style: Style::Axis },
    Def { kind: Kind::ChainGearshift, name: "adjustable_chain_gearshift", display: "Adjustable Chain Gearshift", style: Style::Axis },
    Def { kind: Kind::Pump, name: "mechanical_pump", display: "Mechanical Pump", style: Style::Facing },
    Def { kind: Kind::Valve, name: "fluid_valve", display: "Fluid Valve", style: Style::Facing },
    Def { kind: Kind::HosePulley, name: "hose_pulley", display: "Hose Pulley", style: Style::HorizontalFacing },
    Def { kind: Kind::PoweredShaft, name: "powered_shaft", display: "Shaft", style: Style::Axis },
    Def { kind: Kind::SpeedController, name: "rotation_speed_controller", display: "Rotation Speed Controller", style: Style::Horizontal },
    Def { kind: Kind::Turntable, name: "turntable", display: "Turntable", style: Style::Fixed },
    Def { kind: Kind::Crafter, name: "mechanical_crafter", display: "Mechanical Crafter", style: Style::HorizontalFacing },
    Def { kind: Kind::SequencedGearshift, name: "sequenced_gearshift", display: "Sequenced Gearshift", style: Style::Axis },
    Def { kind: Kind::Piston, name: "mechanical_piston", display: "Mechanical Piston", style: Style::Facing },
    Def { kind: Kind::StickyPiston, name: "sticky_mechanical_piston", display: "Sticky Mechanical Piston", style: Style::Facing },
    Def { kind: Kind::GantryShaft, name: "gantry_shaft", display: "Gantry Shaft", style: Style::Facing },
    Def { kind: Kind::GantryCarriage, name: "gantry_carriage", display: "Gantry Carriage", style: Style::Facing },
    Def { kind: Kind::RopePulley, name: "rope_pulley", display: "Rope Pulley", style: Style::Horizontal },
    Def { kind: Kind::ElevatorPulley, name: "elevator_pulley", display: "Elevator Pulley", style: Style::Horizontal },
    Def { kind: Kind::Backtank, name: "copper_backtank_block", display: "Copper Backtank", style: Style::Fixed },
    Def { kind: Kind::NetheriteBacktank, name: "netherite_backtank_block", display: "Netherite Backtank", style: Style::Fixed },
    Def { kind: Kind::Bearing, name: "mechanical_bearing", display: "Mechanical Bearing", style: Style::Facing },
    Def { kind: Kind::Windmill, name: "windmill_bearing", display: "Windmill Bearing", style: Style::Facing },
    Def { kind: Kind::Clockwork, name: "clockwork_bearing", display: "Clockwork Bearing", style: Style::Facing },
];

pub fn def(kind: Kind) -> &'static Def {
    DEFS.iter().find(|d| d.kind == kind).expect("every kind has a definition")
}

/// The orientations a style allows, in the order a wrench steps through them.
pub fn orients(style: Style) -> Vec<Orient> {
    match style {
        Style::Axis => vec![Orient::Axis(Axis::Y), Orient::Axis(Axis::X), Orient::Axis(Axis::Z)],
        Style::Horizontal => vec![Orient::Axis(Axis::X), Orient::Axis(Axis::Z)],
        Style::Facing => vec![
            Orient::Facing(Dir::Up),
            Orient::Facing(Dir::Down),
            Orient::Facing(Dir::North),
            Orient::Facing(Dir::South),
            Orient::Facing(Dir::West),
            Orient::Facing(Dir::East),
        ],
        Style::Fixed => vec![Orient::Fixed],
        Style::HorizontalFacing => vec![
            Orient::Facing(Dir::North),
            Orient::Facing(Dir::East),
            Orient::Facing(Dir::South),
            Orient::Facing(Dir::West),
        ],
    }
}

/// How the block turns in the game.
pub fn turn(style: Style) -> BlockTurn {
    match style {
        Style::Axis => BlockTurn::Axis,
        Style::Horizontal => BlockTurn::Horizontal,
        Style::Facing => BlockTurn::Facing,
        Style::Fixed => BlockTurn::Fixed,
        Style::HorizontalFacing => BlockTurn::Horizontal,
    }
}

/// The block state of a part: its id and the way it sits.
pub fn block_id(part: Part) -> String {
    let d = def(part.kind);
    match (d.style, part.orient) {
        (Style::Horizontal, Orient::Axis(a)) => format!("create:{}[facing={}]", d.name, if a == Axis::Z { "south" } else { "east" }),
        (_, Orient::Axis(a)) => format!("create:{}[axis={}]", d.name, a.name()),
        (_, Orient::Facing(f)) => format!("create:{}[facing={}]", d.name, f.name()),
        (_, Orient::Fixed) => format!("create:{}", d.name),
    }
}

/// What a casing was put around, for the encased parts (`EncasingHandler`).
pub fn encased_inner(kind: Kind) -> Option<Kind> {
    match kind {
        Kind::EncasedShaft | Kind::BrassEncasedShaft | Kind::GirderShaft => Some(Kind::Shaft),
        Kind::AndesiteEncasedCogwheel | Kind::BrassEncasedCogwheel => Some(Kind::Cogwheel),
        Kind::AndesiteEncasedLargeCogwheel | Kind::BrassEncasedLargeCogwheel => Some(Kind::LargeCogwheel),
        _ => None,
    }
}

pub const GIRDER: &str = "create:metal_girder";

/// The encased part a casing makes of a bare one (a girder only takes a lying shaft).
pub fn encase(kind: Kind, casing: &str) -> Option<Kind> {
    if casing == GIRDER {
        return (kind == Kind::Shaft).then_some(Kind::GirderShaft);
    }
    let brass = match casing {
        "create:andesite_casing" => false,
        "create:brass_casing" => true,
        _ => return None,
    };
    Some(match (kind, brass) {
        (Kind::Shaft, false) => Kind::EncasedShaft,
        (Kind::Shaft, true) => Kind::BrassEncasedShaft,
        (Kind::Cogwheel, false) => Kind::AndesiteEncasedCogwheel,
        (Kind::Cogwheel, true) => Kind::BrassEncasedCogwheel,
        (Kind::LargeCogwheel, false) => Kind::AndesiteEncasedLargeCogwheel,
        (Kind::LargeCogwheel, true) => Kind::BrassEncasedLargeCogwheel,
        _ => return None,
    })
}

/// The item a part is placed from (the block's own id).
pub fn item_id(kind: Kind) -> String {
    format!("create:{}", def(kind).name)
}

/// Which part a block state is, if it is one of the port's kinetic blocks.
pub fn parse(block: &str) -> Option<Part> {
    let rest = block.strip_prefix("create:")?;
    let (name, props) = match rest.split_once('[') {
        Some((n, p)) => (n, p.trim_end_matches(']')),
        None => (rest, ""),
    };
    let prop = |key: &str| props.split(',').filter_map(|kv| kv.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim());
    let d = DEFS.iter().find(|d| d.name == name)?;
    let orient = match d.style {
        Style::Fixed => Orient::Fixed,
        Style::Axis => Orient::Axis(match prop("axis").unwrap_or("y") {
            "x" => Axis::X,
            "z" => Axis::Z,
            _ => Axis::Y,
        }),
        Style::Horizontal => Orient::Axis(match prop("facing").unwrap_or("north") {
            "east" | "west" => Axis::X,
            _ => Axis::Z,
        }),
        Style::Facing => Orient::Facing(prop("facing").and_then(Dir::from_name).unwrap_or(Dir::North)),
        Style::HorizontalFacing => Orient::Facing(prop("facing").and_then(Dir::from_name).filter(|d| !matches!(d, Dir::Up | Dir::Down)).unwrap_or(Dir::North)),
    };
    Some(Part::new(d.kind, orient))
}

/// The orientation after `o` when a wrench turns it.
pub fn next_orient(style: Style, o: Orient) -> Orient {
    let all = orients(style);
    let i = all.iter().position(|&x| x == o).unwrap_or(0);
    all[(i + 1) % all.len()]
}

/// The direction a player looks most along (`getNearestLookingDirection`), from Minecraft
/// yaw (0 faces south, 90 west) and pitch (positive looks down).
pub fn look_dir(yaw: f32, pitch: f32) -> Dir {
    let (yr, pr) = (yaw.to_radians(), pitch.to_radians());
    let x = -yr.sin() * pr.cos();
    let y = -pr.sin();
    let z = yr.cos() * pr.cos();
    let (ax, ay, az) = (x.abs(), y.abs(), z.abs());
    if ay >= ax && ay >= az {
        if y < 0.0 { Dir::Down } else { Dir::Up }
    } else if ax >= az {
        if x < 0.0 { Dir::West } else { Dir::East }
    } else if z < 0.0 {
        Dir::North
    } else {
        Dir::South
    }
}

/// The horizontal direction a player looks most along.
pub fn horizontal_look(yaw: f32) -> Dir {
    look_dir(yaw, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for d in DEFS {
            for o in orients(d.style) {
                let p = Part::new(d.kind, o);
                assert_eq!(parse(&block_id(p)), Some(p), "{}", block_id(p));
            }
        }
        assert_eq!(block_id(Part::new(Kind::Shaft, Orient::Axis(Axis::Y))), "create:shaft[axis=y]");
        assert_eq!(block_id(Part::new(Kind::Drill, Orient::Facing(Dir::East))), "create:mechanical_drill[facing=east]");
        // A state left out is the block's first way; the press's facing gives its axis.
        assert_eq!(parse("create:shaft"), Some(Part::new(Kind::Shaft, Orient::Axis(Axis::Y))));
        assert_eq!(parse("create:encased_fan"), Some(Part::new(Kind::Fan, Orient::Facing(Dir::North))));
        assert_eq!(parse("create:mechanical_press[facing=west]"), Some(Part::new(Kind::Press, Orient::Axis(Axis::X))));
        assert_eq!(parse("create:millstone"), Some(Part::new(Kind::Millstone, Orient::Fixed)));
        assert_eq!(parse("create:andesite_alloy"), None);
        assert_eq!(parse("minecraft:stone"), None);
    }

    #[test]
    fn looking() {
        assert_eq!(look_dir(0.0, 0.0), Dir::South);
        assert_eq!(look_dir(90.0, 0.0), Dir::West);
        assert_eq!(look_dir(180.0, 0.0), Dir::North);
        assert_eq!(look_dir(-90.0, 0.0), Dir::East);
        assert_eq!(look_dir(10.0, 80.0), Dir::Down);
        assert_eq!(look_dir(10.0, -80.0), Dir::Up);
    }
}
