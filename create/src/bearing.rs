//! Bearings (`content/contraptions/bearing`): the mechanical bearing turns what is fixed to
//! its face with its shaft; the windmill bearing turns its sails in the wind and drives the
//! shaft behind it.
//!
//! A mechanical bearing picks up the blocks on its face once it starts turning
//! (`BearingContraption`: the block in front and all glued, stuck or chassis-held to it) and
//! turns them at `speed * 3 / 10` degrees a tick about its axis; when the shaft stops it puts
//! them down turned the nearest quarter. A windmill bearing is started and stopped with an
//! empty hand; with eight or more sails (Create's sails, or wool) it makes one RPM for every
//! eight sails, up to 16, with 512 SU of capacity for each RPM.

use crate::contraption;
use crate::kinetics::{Dir, Kind};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const BEARING: &str = "create:mechanical_bearing";
pub const WINDMILL: &str = "create:windmill_bearing";
/// `windmillSailsPerRPM`, `minimumWindmillSails`.
const SAILS_PER_RPM: u32 = 8;
const MIN_SAILS: u32 = 8;

pub const COLORS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black",
];

/// `AllBlockTags.WINDMILL_SAILS`: Create's sails, and wool.
pub fn is_sail(id: &str) -> bool {
    id == "create:sail_frame" || (id.starts_with("create:") && id.ends_with("_sail")) || (id.starts_with("minecraft:") && id.ends_with("_wool"))
}

#[derive(Clone, Debug)]
pub struct Spin {
    pub id: i32,
    /// The block it turns round (the one in front of the bearing).
    pub at: Location,
    pub sails: u32,
    /// Degrees a tick it turns now.
    pub rate: f32,
}

#[derive(Clone, Debug)]
pub struct Bearing {
    pub facing: Dir,
    pub windmill: bool,
    /// Degrees turned since it picked its blocks up.
    pub angle: f32,
    pub run: Option<Spin>,
    pub tried: f32,
    pub problem: Option<String>,
    /// A windmill's way round (`RotationDirection`), and whether it is set going.
    pub clockwise: bool,
    pub on: bool,
}

pub fn is_bearing(id: &str) -> bool {
    id == BEARING || id == WINDMILL
}

fn save(c: &Create, k: &Key) {
    if let Some(b) = c.bearings.get(k) {
        let uuid = b.run.as_ref().map(|r| contraption::uuid(r.id)).unwrap_or_default();
        let sails = b.run.as_ref().map(|r| r.sails).unwrap_or(0);
        save_thing(k, "bearing", format!("{}|{}|{}|{}|{}|{}", b.facing.name(), b.windmill as u8, b.clockwise as u8, b.on as u8, sails, uuid));
    }
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let p: Vec<&str> = data.split('|').collect();
    let Some(facing) = p.first().and_then(|s| Dir::from_name(s)) else { return };
    let b = Bearing {
        facing,
        windmill: p.get(1) == Some(&"1"),
        angle: 0.0,
        run: None,
        tried: 0.0,
        problem: None,
        clockwise: p.get(2) != Some(&"0"),
        on: p.get(3) == Some(&"1"),
    };
    let sails: u32 = p.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    if let Some(uuid) = p.get(5).filter(|s| !s.is_empty()) {
        c.bearing_orphans.push((k, uuid.to_string(), sails));
    }
    c.bearings.insert(k, b);
}

/// After a restart the structures are found again by their uuid and keep turning.
fn restore(c: &mut Create) {
    for (k, uuid, sails) in std::mem::take(&mut c.bearing_orphans) {
        let Some(id) = contraption::find(&uuid) else {
            if let Some(b) = c.bearings.get_mut(&k) {
                b.on = false;
            }
            continue;
        };
        let at = server::get_structure(id).map(|s| s.at).unwrap_or_else(|| state::block_pos(&k).center());
        if let Some(b) = c.bearings.get_mut(&k) {
            b.run = Some(Spin { id, at, sails, rate: f32::NAN });
        }
    }
}

/// A block changed: bearings come and go (one broken while it turns puts its blocks down).
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if is_bearing(o) && !is_bearing(n) {
        if let Some(b) = c.bearings.remove(&k) {
            if let Some(r) = &b.run {
                snap_and_land(c, &b, r);
            }
        }
        delete_thing(&k);
    }
    if is_bearing(n) && !c.bearings.contains_key(&k) {
        let facing = world::prop(new, "facing").and_then(Dir::from_name).unwrap_or(Dir::Up);
        c.bearings.insert(k, Bearing { facing, windmill: n == WINDMILL, angle: 0.0, run: None, tried: 0.0, problem: None, clockwise: true, on: false });
        save(c, &k);
    }
}

fn axis(f: Dir) -> Vec3 {
    let (x, y, z) = f.normal();
    Vec3::new(x as f64, y as f64, z as f64)
}

/// `BearingContraption.assemble`: picks up what is on its face.
fn assemble(c: &mut Create, k: Key) -> Result<Spin, String> {
    let b = c.bearings.get(&k).cloned().ok_or("gone")?;
    let front = k.1.offset(b.facing);
    let anchors = HashSet::from([k.1]);
    let blocks = contraption::gather(c, k.0, &[front], None, &anchors)?;
    if blocks.is_empty() {
        return Err("nothing on its face".into());
    }
    let sails = blocks.iter().filter(|p| is_sail(world::id(&contraption::block(k.0, **p)))).count() as u32;
    if b.windmill && sails < MIN_SAILS {
        return Err(format!("{sails} sails, needs {MIN_SAILS}"));
    }
    let id = contraption::lift(c, k.0, &blocks, front)?;
    let at = state::block_pos(&(k.0, front)).center();
    Ok(Spin { id, at, sails, rate: 0.0 })
}

/// Stops it turned the nearest quarter round and puts its blocks down (`disassemble`).
fn snap_and_land(c: &mut Create, b: &Bearing, r: &Spin) -> bool {
    let _ = server::drive_structure(r.id, StructureMotion::STILL);
    let quarter = (b.angle / 90.0).round() * 90.0;
    let at = server::get_structure(r.id).map(|s| s.at).unwrap_or(r.at);
    let _ = server::move_structure(r.id, Vec3::new(at.x, at.y, at.z), Turn::about(axis(b.facing), quarter as f64), 0);
    contraption::land(c, r.id)
}

fn stop(c: &mut Create, k: Key) -> bool {
    let Some(b) = c.bearings.get(&k).cloned() else { return true };
    let Some(r) = b.run.clone() else { return true };
    if !snap_and_land(c, &b, &r) {
        return false;
    }
    if let Some(b) = c.bearings.get_mut(&k) {
        b.run = None;
        b.angle = 0.0;
    }
    if b.windmill {
        set_generated(c, k, 0);
    }
    save(c, &k);
    true
}

/// The speed a windmill bearing makes (`getGeneratedSpeed`), kept as its part's motor
/// setting.
fn set_generated(c: &mut Create, k: Key, rpm: i32) {
    if let Some(e) = c.parts.get_mut(&k) {
        if e.st.motor_speed != rpm {
            e.st.motor_speed = rpm;
            c.dirty.insert(k);
        }
    }
}

/// The windmill's speed for its sails, its way round.
fn windmill_rpm(b: &Bearing, sails: u32) -> i32 {
    (sails / SAILS_PER_RPM).clamp(1, 16) as i32 * if b.clockwise { 1 } else { -1 }
}

pub fn tick(c: &mut Create) {
    if !c.bearing_orphans.is_empty() && c.tick > 40 {
        restore(c);
    }
    let keys: Vec<Key> = c.bearings.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let Some(b) = c.bearings.get(&k).cloned() else { continue };
        let part = c.parts.get(&k).is_some_and(|e| matches!(e.part.kind, Kind::Bearing | Kind::Windmill));
        let speed = if part { c.speed_at(&k) } else { 0.0 };
        if b.windmill {
            match &b.run {
                None if b.on => {
                    // Start (after a right-click, or again after a restart).
                    match assemble(c, k) {
                        Ok(spin) => {
                            let rpm = windmill_rpm(&b, spin.sails);
                            if let Some(bb) = c.bearings.get_mut(&k) {
                                bb.run = Some(spin);
                                bb.problem = None;
                            }
                            set_generated(c, k, rpm);
                            save(c, &k);
                        }
                        Err(e) => {
                            if let Some(bb) = c.bearings.get_mut(&k) {
                                bb.on = false;
                                bb.problem = Some(e);
                            }
                            save(c, &k);
                        }
                    }
                }
                None => {}
                Some(r) if !b.on => {
                    let _ = r;
                    stop(c, k);
                }
                Some(r) => {
                    // `getAngularSpeed`: the speed it makes, unless the network is overstressed.
                    let made = windmill_rpm(&b, r.sails);
                    set_generated(c, k, made);
                    let rate = if speed == 0.0 { 0.0 } else { made as f32 * 3.0 / 10.0 };
                    turn(c, k, &b, r, rate);
                }
            }
            continue;
        }
        match &b.run {
            None => {
                if speed != 0.0 && speed != b.tried {
                    let res = assemble(c, k);
                    if let Some(bb) = c.bearings.get_mut(&k) {
                        bb.tried = speed;
                        match res {
                            Ok(spin) => {
                                bb.run = Some(spin);
                                bb.problem = None;
                            }
                            Err(e) => bb.problem = Some(e),
                        }
                    }
                    save(c, &k);
                } else if speed == 0.0 {
                    if let Some(bb) = c.bearings.get_mut(&k) {
                        bb.tried = 0.0;
                    }
                }
            }
            Some(r) => {
                if speed == 0.0 {
                    stop(c, k);
                    continue;
                }
                turn(c, k, &b, r, speed * 3.0 / 10.0);
            }
        }
    }
}

/// Keeps the structure turning at `rate` degrees a tick.
fn turn(c: &mut Create, k: Key, b: &Bearing, r: &Spin, rate: f32) {
    if rate != r.rate {
        let _ = server::drive_structure(r.id, StructureMotion::turning(axis(b.facing), rate as f64));
    }
    if let Some(bb) = c.bearings.get_mut(&k) {
        bb.angle = (bb.angle + rate) % 360.0;
        if let Some(run) = bb.run.as_mut() {
            run.rate = rate;
        }
    }
}

/// Right-click on a windmill bearing with an empty hand: start or stop it; sneaking turns
/// the way it goes round. True when it was used.
pub fn interact(c: &mut Create, player: &Player, k: Key, held: &str) -> bool {
    let Some(b) = c.bearings.get_mut(&k) else { return false };
    if !b.windmill || !held.is_empty() {
        return false;
    }
    if player.sneaking {
        b.clockwise = !b.clockwise;
        let word = if b.clockwise { "clockwise" } else { "counter-clockwise" };
        server::send_action_bar(player.id, &format!("§6Windmill Bearing§7: turns §f{word}"));
    } else {
        b.on = !b.on;
        b.problem = None;
    }
    save(c, &k);
    true
}

/// Use a dye on a sail to colour it, or on a frame to give it canvas
/// (`SailBlock.applyDye`); shears take the canvas off again.
pub fn dye_sail(player: &Player, pos: BlockPos, here: &str, held: &str) -> bool {
    let id = world::id(here);
    if !(id == "create:sail_frame" || (id.starts_with("create:") && id.ends_with("_sail"))) {
        return false;
    }
    let facing = world::prop(here, "facing").unwrap_or("north").to_string();
    let to = if held == "minecraft:shears" && id != "create:sail_frame" {
        "create:sail_frame".to_string()
    } else if let Some(color) = held.strip_prefix("minecraft:").and_then(|h| h.strip_suffix("_dye")).filter(|c| COLORS.contains(c)) {
        format!("create:{color}_sail")
    } else {
        return false;
    };
    if to == id {
        return true;
    }
    let _ = server::set_block(pos, &format!("{to}[facing={facing}]"));
    server::play_sound("minecraft:block.wool.place", pos.center(), 0.6, 1.0, None);
    let _ = player;
    true
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let b = c.bearings.get(k)?;
    let state = match (&b.run, &b.problem) {
        (Some(r), _) if b.windmill => format!("§aturning §7with §f{} §7sails ({} RPM)", r.sails, windmill_rpm(b, r.sails).abs()),
        (Some(_), _) => "§aturning".to_string(),
        (None, Some(e)) => format!("§c{e}"),
        (None, None) if b.windmill => "§fstopped §7(use with an empty hand to start)".to_string(),
        _ => "§fidle".to_string(),
    };
    Some(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sails() {
        assert!(is_sail("create:white_sail") && is_sail("create:sail_frame") && is_sail("minecraft:red_wool"));
        assert!(!is_sail("minecraft:stone"));
        let b = Bearing { facing: Dir::Up, windmill: true, angle: 0.0, run: None, tried: 0.0, problem: None, clockwise: false, on: true };
        assert_eq!(windmill_rpm(&b, 8), -1);
        assert_eq!(windmill_rpm(&b, 200), -16);
    }
}
