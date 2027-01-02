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
use crate::kinetics::{Dir, Kind, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashSet;

pub const BEARING: &str = "create:mechanical_bearing";
pub const WINDMILL: &str = "create:windmill_bearing";
pub const CLOCKWORK: &str = "create:clockwork_bearing";
/// The clock hands' modes (`ClockHands`): which hand shows what.
const MODES: [&str; 3] = ["hour hand first", "minute hand first", "hour hand first, 24-hour"];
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
    /// What the wind of the plugin Tempest makes of its speed: 1.0 on a usual day, and without that plugin.
    pub wind: f32,
    /// A clockwork bearing: its minute hand (the structure beyond the hour hand) and how
    /// far that is turned, and its mode.
    pub clock: bool,
    pub minute: Option<i32>,
    pub minute_angle: f32,
    pub mode: u8,
    /// Saved by a version that lost the glue of what turns when the server was restarted: whoever
    /// built it is asked where that was (adopt.rs).
    pub old: bool,
}

pub fn is_bearing(id: &str) -> bool {
    id == BEARING || id == WINDMILL || id == CLOCKWORK
}

impl Bearing {
    /// One of its structures came back under another number. It may have turned on a little
    /// by itself, so it is put where it is to be and driven anew.
    pub fn renumber(&mut self, old: i32, new: i32) {
        let to = |a: f32| Turn::about(axis(self.facing), a as f64);
        if let Some(r) = self.run.as_mut().filter(|r| r.id == old) {
            (r.id, r.rate) = (new, f32::NAN);
            let _ = server::move_structure(new, Vec3::new(r.at.x, r.at.y, r.at.z), to(self.angle), 0);
        }
        if self.minute == Some(old) {
            self.minute = Some(new);
        }
    }
}

fn save(c: &Create, k: &Key) {
    if let Some(b) = c.bearings.get(k) {
        let uuid = b.run.as_ref().map(|r| contraption::uuid(r.id)).unwrap_or_default();
        let sails = b.run.as_ref().map(|r| r.sails).unwrap_or(0);
        let minute = b.minute.map(contraption::uuid).unwrap_or_default();
        save_thing(k, "bearing", format!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}", b.facing.name(), b.windmill as u8, b.clockwise as u8, b.on as u8, sails, uuid, b.clock as u8, b.mode, minute, !b.old as u8));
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
        wind: 1.0,
        clock: p.get(6) == Some(&"1"),
        minute: None,
        minute_angle: 0.0,
        mode: p.get(7).and_then(|s| s.parse().ok()).unwrap_or(0) % 3,
        old: p.get(9) != Some(&"1"),
    };
    let sails: u32 = p.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    if let Some(uuid) = p.get(5).filter(|s| !s.is_empty()) {
        c.bearing_orphans.push((k, uuid.to_string(), sails));
    }
    if let Some(uuid) = p.get(8).filter(|s| !s.is_empty()) {
        c.bearing_orphans.push((k, uuid.to_string(), u32::MAX));
    }
    c.bearings.insert(k, b);
}

/// After a restart the structures are found again by their uuid and keep turning.
fn restore(c: &mut Create) {
    for (k, uuid, sails) in std::mem::take(&mut c.bearing_orphans) {
        let minute = sails == u32::MAX;
        let Some(id) = contraption::find(&uuid) else {
            if crate::away::wait_for(&k, &uuid) {
                c.bearing_orphans.push((k, uuid, sails));
            } else if let Some(b) = c.bearings.get_mut(&k).filter(|b| b.clock) {
                // The world is from before a crash. What is left of the two goes down as well, and
                // they start together.
                b.tried = f32::NAN;
            }
            // (A windmill picks up its sails once more, or finds them gone.)
            continue;
        };
        let st = server::get_structure(id);
        let Some(b) = c.bearings.get_mut(&k) else { continue };
        let angle = st.as_ref().map_or(0.0, |s| turned(&s.turn, b.facing));
        if minute {
            (b.minute, b.minute_angle) = (Some(id), angle);
        } else {
            let at = st.map(|s| s.at).unwrap_or_else(|| state::block_pos(&k).center());
            b.angle = angle;
            b.run = Some(Spin { id, at, sails, rate: f32::NAN });
        }
    }
    let torn: Vec<Key> = c.bearings.iter().filter(|(k, b)| b.clock && b.tried.is_nan() && !c.bearing_orphans.iter().any(|o| o.0 == **k)).map(|(k, _)| *k).collect();
    for k in torn {
        start_over(c, k);
    }
}

/// Puts down what it turns where that was picked up, for it to begin anew. False if something is
/// in the way.
fn start_over(c: &mut Create, k: Key) -> bool {
    let Some(b) = c.bearings.get(&k).cloned() else { return false };
    for id in b.run.iter().map(|r| r.id).chain(b.minute) {
        let _ = server::drive_structure(id, StructureMotion::STILL);
        if let Some(at) = server::get_structure(id).map(|s| s.at) {
            let _ = server::move_structure(id, Vec3::new(at.x, at.y, at.z), Turn::NONE, 0);
        }
        if !contraption::land(c, id) {
            return false;
        }
        if let Some(b) = c.bearings.get_mut(&k) {
            if b.minute == Some(id) {
                b.minute = None;
            } else {
                b.run = None;
            }
        }
    }
    if let Some(b) = c.bearings.get_mut(&k) {
        (b.angle, b.minute_angle, b.tried) = (0.0, 0.0, 0.0);
    }
    save(c, &k);
    true
}

/// Bearings in play that an older version may have robbed of their glue.
pub fn without_glue(c: &Create) -> Vec<Key> {
    c.bearings
        .iter()
        .filter(|(k, b)| {
            b.old && world::loaded(k) && world::in_play(&state::block_pos(k).center()) && !c.bearing_orphans.iter().any(|o| o.0 == **k) && !crate::away::any(b.run.iter().map(|r| r.id).chain(b.minute))
        })
        .map(|(k, _)| *k)
        .collect()
}

/// Gives a bearing the glue back that an older version lost, in the boxes `glue`. Once only, and
/// not where somebody has glued anew. Without any, it was not ours to mend.
pub fn mend(c: &mut Create, k: Key, glue: &[(Pos, Pos)]) {
    let Some(b) = c.bearings.get(&k).cloned().filter(|b| b.old) else { return };
    if !without_glue(c).contains(&k) {
        return;
    }
    let within = |p: &Pos, (a, z): &(Pos, Pos)| (a.x..=z.x).contains(&p.x) && (a.y..=z.y).contains(&p.y) && (a.z..=z.z).contains(&p.z);
    let glued = c.glue.iter().any(|g| g.dim == k.0 && glue.iter().any(|(a, z)| g.min.x <= z.x && g.max.x >= a.x && g.min.y <= z.y && g.max.y >= a.y && g.min.z <= z.z && g.max.z >= a.z));
    // What it turns, and where that was picked up.
    let mut turning: Vec<(i32, Pos, Vec<Pos>)> = Vec::new();
    for id in b.run.iter().map(|r| r.id).chain(b.minute) {
        let Some(st) = server::get_structure(id) else { return };
        let m = Pos::new(st.at.x.floor() as i32, st.at.y.floor() as i32, st.at.z.floor() as i32);
        turning.push((id, m, server::structure_blocks(id).iter().map(|b| m.add(b.x, b.y, b.z)).collect()));
    }
    let ours = turning.iter().flat_map(|t| &t.2).all(|p| glue.iter().any(|g| within(p, g)));
    let knows = turning.iter().any(|t| c.carried.get(&contraption::uuid(t.0)).is_some_and(|w| !w.glue.is_empty()));
    if !glue.is_empty() && !glued && ours && !knows {
        let left = glue.iter().any(|(a, z)| {
            (a.x..=z.x).any(|x| (a.y..=z.y).any(|y| (a.z..=z.z).any(|zz| contraption::needs_moving(&contraption::block(k.0, Pos::new(x, y, zz))))))
        });
        if left || turning.is_empty() {
            // Some of it was left behind: all of it starts anew.
            if !start_over(c, k) {
                return;
            }
            glue.iter().for_each(|(a, z)| contraption::add_glue(c, k.0, *a, *z));
        } else {
            // It turns as a whole, and only would not do so a second time.
            for (id, m, cells) in turning {
                let back = |p: &Pos| p.add(-m.x, -m.y, -m.z);
                let of_it = glue.iter().filter(|g| cells.iter().any(|p| within(p, g))).map(|(a, z)| (back(a), back(z))).collect();
                let uuid = contraption::uuid(id);
                let mut was = crate::carried::of(c, &uuid);
                was.glue = of_it;
                crate::carried::lifted(c, uuid, was);
            }
        }
        flint_plugin::info!("The glue of a bearing at {} {} {} is back.", k.1.x, k.1.y, k.1.z);
    }
    if let Some(b) = c.bearings.get_mut(&k) {
        b.old = false;
    }
    save(c, &k);
}

/// How far a structure has been turned about the way a bearing faces, in degrees.
fn turned(t: &Turn, f: Dir) -> f32 {
    let a = axis(f);
    (2.0 * (t.x * a.x + t.y * a.y + t.z * a.z).atan2(t.w).to_degrees()) as f32
}

/// Whether it is turned about that way and no other.
fn only_about(t: &Turn, f: Dir) -> bool {
    let a = axis(f);
    let d = t.x * a.x + t.y * a.y + t.z * a.z;
    (d * d + t.w * t.w - 1.0).abs() < 1e-3
}

/// Bearings whose structure still hangs on their face although they know of none: until 0.1.3
/// a restart with nobody near made them forget it. They take it up again as it is.
fn find_lost(c: &mut Create) {
    let bare: Vec<Key> = c
        .bearings
        .iter()
        .filter(|(k, b)| b.run.is_none() && !c.bearing_orphans.iter().any(|o| o.0 == **k))
        .map(|(k, _)| *k)
        .filter(|k| world::in_play(&state::block_pos(k).center()) && world::loaded(k))
        .collect();
    if bare.is_empty() {
        return;
    }
    let taken = crate::away::owned(c);
    let mut free: Vec<(i32, _)> = server::structures().into_iter().filter(|id| !taken.contains(id)).filter_map(|id| Some((id, server::get_structure(id)?))).collect();
    for k in bare {
        if free.is_empty() {
            return;
        }
        let Some(b) = c.bearings.get(&k).cloned() else { continue };
        // The structure whose middle is `n` blocks in front of the bearing.
        let mut take = |n: i32| {
            let (x, y, z) = b.facing.normal();
            let p = (k.0, k.1.add(x * n, y * n, z * n));
            let at = state::block_pos(&p).center();
            let i = free.iter().position(|(id, s)| {
                s.at.dimension == at.dimension
                    && s.at.distance(&at) < 0.01
                    && only_about(&s.turn, b.facing)
                    && !contraption::needs_moving(&contraption::block(p.0, p.1))
                    && server::structure_blocks(*id).iter().any(|b| (b.x, b.y, b.z) == (0, 0, 0))
            })?;
            Some(free.swap_remove(i))
        };
        let Some((id, s)) = take(1) else { continue };
        let minute = if b.clock { (2..=17).find_map(&mut take) } else { None };
        let sails = server::structure_blocks(id).iter().filter(|b| is_sail(world::id(&b.block))).count() as u32;
        // (If it was put down and a crash took that back, its glue is with it again.)
        for id in std::iter::once(id).chain(minute.as_ref().map(|m| m.0)) {
            crate::carried::of(c, &contraption::uuid(id));
        }
        if let Some(b) = c.bearings.get_mut(&k) {
            b.angle = turned(&s.turn, b.facing);
            b.run = Some(Spin { id, at: s.at, sails, rate: f32::NAN });
            b.minute_angle = minute.as_ref().map_or(0.0, |(_, s)| turned(&s.turn, b.facing));
            b.minute = minute.map(|(id, _)| id);
            b.on = b.windmill;
            b.problem = None;
        }
        save(c, &k);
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
                if let Some(m) = b.minute {
                    let mb = Bearing { angle: b.minute_angle, ..b.clone() };
                    snap_and_land(c, &mb, &Spin { id: m, at: r.at, sails: 0, rate: 0.0 });
                }
            }
        }
        delete_thing(&k);
    }
    if is_bearing(n) && !c.bearings.contains_key(&k) {
        let facing = world::prop(new, "facing").and_then(Dir::from_name).unwrap_or(Dir::Up);
        c.bearings.insert(k, Bearing {
            facing,
            windmill: n == WINDMILL,
            angle: 0.0,
            run: None,
            tried: 0.0,
            problem: None,
            clockwise: true,
            on: false,
            wind: 1.0,
            clock: n == CLOCKWORK,
            minute: None,
            minute_angle: 0.0,
            mode: 0,
            old: false,
        });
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
    if let Some(m) = b.minute {
        let mb = Bearing { angle: b.minute_angle, ..b.clone() };
        snap_and_land(c, &mb, &Spin { id: m, at: r.at, sails: 0, rate: 0.0 });
    }
    if let Some(b) = c.bearings.get_mut(&k) {
        b.run = None;
        b.angle = 0.0;
        b.minute = None;
        b.minute_angle = 0.0;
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

/// The windmill's speed for its sails in this wind, its way round.
fn windmill_rpm(b: &Bearing, sails: u32) -> i32 {
    let made = (sails / SAILS_PER_RPM).clamp(1, 16) as f32 * b.wind;
    (made.round() as i32).max(1) * if b.clockwise { 1 } else { -1 }
}

/// What a wind (0 is dead calm, 0.3 a usual day, 1 the worst storm) makes of a windmill's speed: half of it in a calm, as
/// no mill should ever stand still, and half as much again in a storm. It goes in quarters, and only once the wind has
/// clearly changed, since every step sets a whole network turning at another speed.
fn wind_step(strength: f32, was: f32) -> f32 {
    let now = if strength < 0.3 { 0.5 + strength / 0.6 } else { 1.0 + (strength.min(1.0) - 0.3) / 1.4 };
    if (now - was).abs() > 0.17 { (now * 4.0).round() / 4.0 } else { was }
}

/// Every few seconds: how the wind blows at each windmill. True in the overworld only; elsewhere, and without Tempest,
/// they turn as they always did.
fn feel_wind(c: &mut Create) {
    let now = c.tick;
    for (k, b) in c.bearings.iter_mut().filter(|(_, b)| b.windmill) {
        let wind = if state::dimension(k.0) == Dimension::Overworld { c.winds.at(k.1.x as f64, k.1.z as f64, now) } else { None };
        b.wind = wind.map_or(1.0, |w| wind_step(w[0].hypot(w[1]) as f32, b.wind));
    }
}

pub fn tick(c: &mut Create) {
    if !c.bearing_orphans.is_empty() && c.tick > 40 {
        restore(c);
    }
    if c.tick > 40 && c.tick % 40 == 0 {
        find_lost(c);
    }
    if c.tick % 100 == 75 {
        crate::adopt::ask(c);
    }
    if c.tick % 60 == 0 {
        feel_wind(c);
    }
    let keys: Vec<Key> = c.bearings.keys().copied().collect();
    for k in keys {
        if !world::loaded(&k) {
            continue;
        }
        let Some(b) = c.bearings.get(&k).cloned() else { continue };
        if crate::away::any(b.run.iter().map(|r| r.id).chain(b.minute)) || c.bearing_orphans.iter().any(|o| o.0 == k) {
            continue;
        }
        let part = c.parts.get(&k).is_some_and(|e| matches!(e.part.kind, Kind::Bearing | Kind::Windmill | Kind::Clockwork));
        let speed = if part { c.speed_at(&k) } else { 0.0 };
        if b.clock {
            clock_tick(c, k, &b, speed);
            continue;
        }
        if b.windmill {
            match &b.run {
                None if b.on => {
                    // Start (after a right-click, or again after a restart).
                    match assemble(c, k) {
                        Ok(spin) => {
                            crate::advancements::note(&k, "windmill");
                            if spin.sails >= 16 * SAILS_PER_RPM {
                                crate::advancements::note(&k, "windmill_maxed");
                            }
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

/// `ClockworkContraption.assembleClockworkAt`: the hour hand is what is on the bearing's
/// face; the minute hand is what is on the hour hand's far end without being part of it.
fn assemble_clock(c: &mut Create, k: Key) -> Result<(Spin, Option<i32>), String> {
    let b = c.bearings.get(&k).cloned().ok_or("gone")?;
    let front = k.1.offset(b.facing);
    let hour = contraption::gather(c, k.0, &[front], None, &HashSet::from([k.1]))?;
    if hour.is_empty() {
        return Err("nothing on its face".into());
    }
    let set: HashSet<crate::kinetics::Pos> = hour.iter().copied().collect();
    let mut n = 0;
    let mut q = front;
    while n < 16 && set.contains(&q) {
        n += 1;
        q = q.offset(b.facing);
    }
    let mut minute = Vec::new();
    if n > 0 && contraption::needs_moving(&contraption::block(k.0, q)) {
        let mut anchors = set.clone();
        anchors.insert(k.1);
        minute = contraption::gather(c, k.0, &[q], None, &anchors)?;
    }
    let id = contraption::lift(c, k.0, &hour, front)?;
    let m = if minute.is_empty() { None } else { Some(contraption::lift(c, k.0, &minute, q)?) };
    let at = state::block_pos(&(k.0, front)).center();
    Ok((Spin { id, at, sails: 0, rate: 0.0 }, m))
}

/// The hands' targets, in degrees about the way the bearing faces (`getHourTarget`,
/// `getMinuteTarget`): clockwise seen from the front, twelve where the hand started.
pub fn clock_targets(time: u32, mode: u8) -> (f32, f32) {
    let day = (time % 24000) as i32;
    let hours = (day / 1000 + 6) % 24;
    let minutes = (day % 1000) * 60 / 1000;
    let hour12 = -360.0 / 12.0 * (hours % 12) as f32;
    let hour24 = -360.0 / 24.0 * hours as f32;
    let minute = -360.0 / 60.0 * minutes as f32;
    match mode {
        1 => (minute, hour12),
        2 => (hour24, minute),
        _ => (hour12, minute),
    }
}

/// A hand's speed this tick: towards its target the short way, no faster than `most`.
fn toward(angle: f32, target: f32, most: f32) -> f32 {
    let mut d = (target - angle) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d.clamp(-most, most)
}

fn clock_tick(c: &mut Create, k: Key, b: &Bearing, speed: f32) {
    let Some(r) = b.run.clone() else {
        if speed != 0.0 && speed != b.tried {
            let res = assemble_clock(c, k);
            if let Some(bb) = c.bearings.get_mut(&k) {
                bb.tried = speed;
                match res {
                    Ok((spin, m)) => {
                        crate::advancements::note(&k, "clockwork_bearing");
                        bb.run = Some(spin);
                        bb.minute = m;
                        bb.angle = 0.0;
                        bb.minute_angle = 0.0;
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
        return;
    };
    if speed == 0.0 {
        stop(c, k);
        return;
    }
    // `getAngularSpeed`; the hour hand goes at half of it.
    let most = (speed * 3.0 / 10.0).abs();
    let (ht, mt) = clock_targets(server::time_of_day(), b.mode);
    let hr = toward(b.angle, ht, most / 2.0);
    turn(c, k, b, &r, hr);
    if let Some(m) = b.minute {
        let mr = toward(b.minute_angle, mt, most);
        if mr == 0.0 {
            return;
        }
        let a = match c.bearings.get_mut(&k) {
            Some(bb) => {
                bb.minute_angle = (bb.minute_angle + mr) % 360.0;
                bb.minute_angle
            }
            None => return,
        };
        if let Some(at) = server::get_structure(m).map(|s| s.at) {
            let _ = server::move_structure(m, Vec3::new(at.x, at.y, at.z), Turn::about(axis(b.facing), a as f64), 1);
        }
    }
}

/// Keeps the structure turning at `rate` degrees a tick.
fn turn(c: &mut Create, k: Key, b: &Bearing, r: &Spin, rate: f32) {
    if rate != r.rate {
        let _ = server::drive_structure(r.id, StructureMotion::turning(axis(b.facing), rate as f64));
    }
    if rate != 0.0 && c.tick % 2 == 0 {
        contraption::act(r.id);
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
    if b.clock && held.is_empty() && player.sneaking {
        b.mode = (b.mode + 1) % 3;
        server::send_action_bar(player.id, &format!("§6Clockwork Bearing§7: §f{}", MODES[b.mode as usize]));
        save(c, &k);
        return true;
    }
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

/// Sets a windmill bearing going, as an empty hand does.
pub fn set_going(c: &mut Create, k: Key) {
    if let Some(b) = c.bearings.get_mut(&k).filter(|b| b.windmill) {
        b.on = true;
        b.problem = None;
        save(c, &k);
    }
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
        (Some(r), _) if b.windmill => format!("§aturning §7with §f{} §7sails ({} RPM{})", r.sails, windmill_rpm(b, r.sails).abs(), match b.wind {
            w if w < 0.9 => ", light wind",
            w if w > 1.1 => ", strong wind",
            _ => "",
        }),
        (Some(_), _) if b.clock => format!("§ashowing the time §7({}, {} hand{})", MODES[b.mode as usize], if b.minute.is_some() { 2 } else { 1 }, if b.minute.is_some() { "s" } else { "" }),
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
        let b = Bearing { facing: Dir::Up, windmill: true, angle: 0.0, run: None, tried: 0.0, problem: None, clockwise: false, on: true, wind: 1.0, clock: false, minute: None, minute_angle: 0.0, mode: 0, old: false };
        assert_eq!(windmill_rpm(&b, 8), -1);
        assert_eq!(windmill_rpm(&b, 200), -16);
        let rpm = |wind| windmill_rpm(&Bearing { wind, ..b.clone() }, 64);
        assert_eq!((rpm(0.5), rpm(1.0), rpm(1.5)), (-4, -8, -12));
        assert_eq!(windmill_rpm(&Bearing { wind: 0.5, ..b.clone() }, 8), -1);
    }

    #[test]
    fn the_wind_turns_mills_in_steps() {
        assert_eq!((wind_step(0.0, 1.0), wind_step(0.3, 1.0), wind_step(1.0, 1.0)), (0.5, 1.0, 1.5));
        // A wind that swings a little changes nothing.
        assert!((0..20).all(|i| wind_step(0.27 + 0.05 * (i % 3) as f32, 1.0) == 1.0));
        // Each step holds where it was taken.
        for i in 0..=100 {
            let w = i as f32 / 100.0;
            let b = wind_step(w, 1.0);
            assert_eq!(wind_step(w, b), b, "{w}");
        }
    }

    #[test]
    fn a_turn_is_read_back() {
        for f in Dir::ALL {
            for a in [0.0, 6.0, 90.0, 149.0, -120.0] {
                let t = Turn::about(axis(f), a);
                assert!((turned(&t, f) - a as f32).abs() < 0.01 && only_about(&t, f), "{f:?} {a}");
            }
        }
    }

    #[test]
    fn clock() {
        // Dawn (time 0) is six o'clock: the hour hand half way round, the minute hand up.
        assert_eq!(clock_targets(0, 0), (-180.0, 0.0));
        // Noon (6000), 12:30 (6500).
        assert_eq!(clock_targets(6000, 0), (0.0, 0.0));
        assert_eq!(clock_targets(6500, 0), (0.0, -180.0));
        assert_eq!(clock_targets(6000, 2), (-180.0, 0.0));
        assert_eq!(toward(0.0, -180.0, 4.0), -4.0);
        assert_eq!(toward(-178.0, -180.0, 4.0), -2.0);
        assert_eq!(toward(-350.0, 0.0, 4.0), -4.0);
        assert_eq!(toward(-10.0, -350.0, 4.0), 4.0);
    }
}
