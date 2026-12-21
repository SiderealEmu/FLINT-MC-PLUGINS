//! The port's kinetic blocks: their ids, and how a block id says which part it is and
//! which way it sits.
//!
//! Flint's plugin blocks cannot yet turn or carry block states, so each orientation of a
//! part is a block of its own, with the base id for one orientation and a suffix for the
//! others: `create:shaft` stands upright (axis y), `create:shaft_x` and `create:shaft_z`
//! lie along x and z. Parts that face a way use `create:mechanical_drill` for "up" and
//! `create:mechanical_drill_north` and so on for the rest. Every variant drops the base
//! item, so players only ever hold `create:shaft`. When Flint gains rotatable blocks the
//! variants fold back into one block with a state (see docs/API-GAPS.md).

use crate::kinetics::{Axis, Dir, Kind, Orient, Part};

/// How a kind of part can sit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Any of the three axes; the base id is axis y.
    Axis,
    /// Lying down only (x or z); the base id is axis x.
    Horizontal,
    /// Any of six facings; the base id faces up.
    Facing,
    /// One way only.
    Fixed,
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
    Def { kind: Kind::Gearbox, name: "gearbox", display: "Gearbox", style: Style::Axis },
    Def { kind: Kind::Clutch, name: "clutch", display: "Clutch", style: Style::Axis },
    Def { kind: Kind::Gearshift, name: "gearshift", display: "Gearshift", style: Style::Axis },
    Def { kind: Kind::HandCrank, name: "hand_crank", display: "Hand Crank", style: Style::Facing },
    Def { kind: Kind::WaterWheel, name: "water_wheel", display: "Water Wheel", style: Style::Axis },
    Def { kind: Kind::CreativeMotor, name: "creative_motor", display: "Creative Motor", style: Style::Facing },
    Def { kind: Kind::Millstone, name: "millstone", display: "Millstone", style: Style::Fixed },
    Def { kind: Kind::Press, name: "mechanical_press", display: "Mechanical Press", style: Style::Horizontal },
    Def { kind: Kind::Fan, name: "encased_fan", display: "Encased Fan", style: Style::Facing },
    Def { kind: Kind::Drill, name: "mechanical_drill", display: "Mechanical Drill", style: Style::Facing },
    Def { kind: Kind::Saw, name: "mechanical_saw", display: "Mechanical Saw", style: Style::Facing },
    Def { kind: Kind::Speedometer, name: "speedometer", display: "Speedometer", style: Style::Axis },
    Def { kind: Kind::Stressometer, name: "stressometer", display: "Stressometer", style: Style::Axis },
];

pub fn def(kind: Kind) -> &'static Def {
    DEFS.iter().find(|d| d.kind == kind).expect("every kind has a definition")
}

/// The orientations a style allows, base first.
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
    }
}

/// The block name (without `create:`) of a part in an orientation.
pub fn block_name(part: Part) -> String {
    let d = def(part.kind);
    let base = orients(d.style)[0];
    if part.orient == base {
        return d.name.to_string();
    }
    match part.orient {
        Orient::Axis(a) => format!("{}_{}", d.name, a.name()),
        Orient::Facing(f) => format!("{}_{}", d.name, f.name()),
        Orient::Fixed => d.name.to_string(),
    }
}

pub fn block_id(part: Part) -> String {
    format!("create:{}", block_name(part))
}

/// The base item a part's block drops and is placed from.
pub fn item_id(kind: Kind) -> String {
    format!("create:{}", def(kind).name)
}

/// Which part a block id is, if it is one of the port's kinetic blocks.
pub fn parse(block: &str) -> Option<Part> {
    let name = block.strip_prefix("create:")?;
    // Block ids come back with no state; be safe if one ever has `[...]`.
    let name = name.split('[').next()?;
    for d in DEFS {
        for o in orients(d.style) {
            let p = Part::new(d.kind, o);
            if block_name(p) == name {
                return Some(p);
            }
        }
    }
    None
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
        assert_eq!(block_id(Part::new(Kind::Shaft, Orient::Axis(Axis::Y))), "create:shaft");
        assert_eq!(block_id(Part::new(Kind::Drill, Orient::Facing(Dir::East))), "create:mechanical_drill_east");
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
