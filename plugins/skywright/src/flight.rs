//! How a ship flies: weight against lift, thrust against drag, and the helm.
//!
//! Units are blocks, ticks and plank weights. Forces are given as the weight they could
//! hold up, times `GRAVITY` where they accelerate the ship.

use crate::blocks;
use crate::hull::{self, Block, Cell};

pub const GRAVITY: f64 = 0.04;
/// Weight one cell of hot air holds up.
const CELL_LIFT: f64 = 1.0;
/// Weight one buoystone holds up, itself included.
const STONE_LIFT: f64 = 8.0;
/// Push of one airscrew at full power.
const SCREW_FORCE: f64 = 0.25;
/// Weight one upright airscrew holds up at full power.
const SCREW_LIFT: f64 = SCREW_FORCE / GRAVITY;
/// Airscrews one running engine or unwinding mainspring can drive.
pub const SCREWS_PER_DRIVE: f64 = 4.0;
/// Fuel a box or engine uses each tick at full heat: a piece of coal lasts over five
/// minutes.
const BURN: f64 = 0.25;
pub const SPRING_FULL: f64 = 12_000.0;

/// No wind up to this shoves a ship sideways.
const FAIR: f64 = 0.45;
/// How hard the worst storm shoves one of 80 weight, in blocks a tick, each tick: about 1.6 blocks a second of drift.
const SHOVE: f64 = 0.0075;
/// The share of her airscrews' push that the strongest wind adds or takes.
const WIND: f64 = 0.45;

const CLIMB: f64 = 0.25;
const SINK: f64 = 0.22;
/// The fastest a ship falls.
const FALL: f64 = 0.6;
/// Weight one wheel carries at full speed.
pub const WHEEL_CARRY: f64 = 30.0;
/// Wheels one engine or spring turns at full power.
pub const WHEELS_PER_DRIVE: f64 = 8.0;
/// Blocks a tick on wheels, at most.
const ROAD_SPEED: f64 = 0.45;
/// How fast a ship on wheels gets up to speed, and how fast she brakes.
const PULL: f64 = 0.015;
const BRAKE: f64 = 0.04;

/// What the parts of a ship add up to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    pub weight: f64,
    /// Weight the hot air holds up at full heat.
    pub hot_lift: f64,
    pub stone_lift: f64,
    /// Airscrews along the way the ship faces, across it, and upright.
    pub along: f64,
    pub across: f64,
    pub upright: f64,
    pub fins: f64,
    /// Wheels that can roll the ship ahead: at her very bottom, with their axles across her.
    pub wheels: f64,
    /// Wheels that cannot.
    pub idle_wheels: f64,
    /// How many blocks the wind meets head on, and from the side.
    pub front: f64,
    pub side: f64,
    /// The way the helm looks ahead, as the ship was launched.
    pub ahead: [f64; 2],
}

fn way(facing: &str) -> [f64; 2] {
    match facing {
        "south" => [0.0, 1.0],
        "west" => [-1.0, 0.0],
        "east" => [1.0, 0.0],
        _ => [0.0, -1.0],
    }
}

impl Rig {
    pub fn of(hull: &[Block]) -> Rig {
        let mut r = Rig { ahead: [0.0, -1.0], ..Rig::default() };
        if let Some(h) = hull.iter().find(|b| blocks::id(&b.state) == blocks::HELM) {
            // The helm's face looks at whoever stands at it, so ahead is the other way.
            let [x, z] = way(blocks::prop(&h.state, "facing").unwrap_or("north"));
            r.ahead = [-x, -z];
        }
        let mut faces: [std::collections::HashSet<(i32, i32)>; 2] = Default::default();
        let bottom = hull.iter().map(|b| b.at[1]).min();
        for b in hull {
            r.weight += blocks::weight(&b.state);
            faces[0].insert((b.at[1], b.at[2]));
            faces[1].insert((b.at[1], b.at[0]));
            match blocks::id(&b.state) {
                blocks::BUOYSTONE => r.stone_lift += STONE_LIFT,
                blocks::FIN => r.fins += 1.0,
                blocks::WHEEL => {
                    let w = way(blocks::prop(&b.state, "facing").unwrap_or("north"));
                    let across = w[0] * r.ahead[0] + w[1] * r.ahead[1] == 0.0;
                    if across && Some(b.at[1]) == bottom { r.wheels += 1.0 } else { r.idle_wheels += 1.0 }
                }
                blocks::AIRSCREW => match blocks::prop(&b.state, "facing").unwrap_or("north") {
                    "up" | "down" => r.upright += 1.0,
                    f => {
                        let w = way(f);
                        if w[0] * r.ahead[0] + w[1] * r.ahead[1] != 0.0 { r.along += 1.0 } else { r.across += 1.0 }
                    }
                },
                _ => {}
            }
        }
        // Seen from the east or west, and from the north or south.
        let (from_x, from_z) = (faces[0].len() as f64, faces[1].len() as f64);
        (r.front, r.side) = if r.ahead[0] != 0.0 { (from_x, from_z) } else { (from_z, from_x) };
        r.hot_lift = hull::heated_cells(hull) as f64 * CELL_LIFT;
        r
    }

    pub fn screws(&self) -> f64 {
        self.along + self.across + self.upright
    }

    /// Whether she can get about at all: in the air or on her wheels.
    pub fn can_go(&self) -> bool {
        self.wheels > 0.0 || self.can_fly()
    }

    /// Whether the ship could leave the ground with everything lit and running.
    pub fn can_fly(&self) -> bool {
        self.hot_lift + self.stone_lift + self.upright * SCREW_LIFT > self.weight
    }

    pub fn most_lift(&self) -> f64 {
        self.hot_lift + self.stone_lift + self.upright * SCREW_LIFT
    }
}

/// What the helm asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Helm {
    /// -1 to 1: astern or ahead, port or starboard, down or up.
    pub throttle: f64,
    pub turn: f64,
    pub climb: f64,
}

/// Where a ship is and how it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// The middle of the helm's block.
    pub pos: [f64; 3],
    /// Degrees the ship has turned since it was launched, clockwise seen from above.
    pub yaw: f64,
    pub vel: [f64; 3],
    pub spin: f64,
}

/// What a tick of flying used: shares (0 to 1) of full heat and full drive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Used {
    pub heat: f64,
    pub drive: f64,
}

/// `v` turned with the ship (x, z).
pub fn turned(v: [f64; 2], yaw: f64) -> [f64; 2] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos]
}

/// Where the middle of a cell of the ship is in the world.
pub fn place(m: &Motion, c: Cell) -> [f64; 3] {
    Placing::of(m).place(c)
}

/// Where a ship is, ready to place many of her cells.
pub struct Placing {
    pos: [f64; 3],
    sin: f64,
    cos: f64,
}

impl Placing {
    pub fn of(m: &Motion) -> Placing {
        let (sin, cos) = m.yaw.to_radians().sin_cos();
        Placing { pos: m.pos, sin, cos }
    }

    /// `v` turned with the ship (x, z).
    pub fn turn(&self, v: [f64; 2]) -> [f64; 2] {
        [v[0] * self.cos - v[1] * self.sin, v[0] * self.sin + v[1] * self.cos]
    }

    pub fn place(&self, c: Cell) -> [f64; 3] {
        let [x, z] = self.turn([c[0] as f64, c[2] as f64]);
        [self.pos[0] + x, self.pos[1] + c[1] as f64, self.pos[2] + z]
    }
}

/// One tick: new speeds from the forces (the caller moves the ship and stops it where
/// something is in the way). `hot` is the share of ember boxes that have fuel, `drives` how
/// many engines and springs can run.
pub fn steer(rig: &Rig, m: &mut Motion, helm: Helm, hot: f64, drives: f64) -> Used {
    let mut used = Used::default();
    let weight = rig.weight.max(1.0);
    let wanted = rig.screws();
    let power = if wanted > 0.0 { (drives * SCREWS_PER_DRIVE / wanted).min(1.0) } else { 0.0 };

    // Up and down: the crew trims the lift to hold height, climb or sink.
    let goal = if helm.climb > 0.0 { CLIMB * helm.climb } else { SINK * helm.climb };
    let need = (weight + (goal - m.vel[1]) * 0.2 * weight / GRAVITY).max(0.0);
    let stones = need.min(rig.stone_lift);
    let screws = (need - stones).min(rig.upright * SCREW_LIFT * power);
    let hot_most = rig.hot_lift * hot;
    let air = (need - stones - screws).min(hot_most);
    if rig.hot_lift > 0.0 && hot > 0.0 {
        used.heat = air / hot_most;
    }
    m.vel[1] += GRAVITY * (stones + screws + air - weight) / weight;
    m.vel[1] = (m.vel[1] * 0.98).clamp(-FALL, CLIMB * 1.5);
    if rig.upright > 0.0 {
        used.drive = used.drive.max(screws / (rig.upright * SCREW_LIFT));
    }

    // Ahead and astern along the keel; the hull slips sideways only slowly.
    let ahead = turned(rig.ahead, m.yaw);
    let beam = [-ahead[1], ahead[0]];
    let mut along = m.vel[0] * ahead[0] + m.vel[2] * ahead[1];
    let mut across = m.vel[0] * beam[0] + m.vel[2] * beam[1];
    let throttle = if helm.throttle < 0.0 { helm.throttle * 0.6 } else { helm.throttle };
    along += throttle * rig.along * SCREW_FORCE * power / weight;
    along -= along * along.abs() * 0.15 * rig.front.max(4.0) / weight;
    across -= across * across.abs() * 0.45 * rig.side.max(4.0) / weight;
    along = (along * 0.995).clamp(-1.0, 1.0);
    across *= 0.92;
    m.vel[0] = along * ahead[0] + across * beam[0];
    m.vel[2] = along * ahead[1] + across * beam[1];

    // Turning: airscrews push the stern round, fins bite as the ship moves.
    let light = (80.0 / weight).sqrt().clamp(0.4, 1.5);
    let push = if rig.along + rig.across > 0.0 { (0.6 + 0.25 * rig.across.min(6.0)) * power } else { 0.0 };
    let bite = 0.5 * rig.fins.min(6.0) * (along.abs() / 0.3).min(1.0);
    let most = ((0.2 + push + bite) * light).min(3.5);
    m.spin += (helm.turn * most - m.spin) * 0.15;
    if m.spin.abs() < 0.002 {
        m.spin = 0.0;
    }
    if power > 0.0 && rig.along + rig.across > 0.0 {
        used.drive = used.drive.max(helm.throttle.abs()).max(helm.turn.abs() * 0.5);
    }
    used
}

/// After `steer`: a wind from behind helps her airscrews, one from ahead holds her up, by a fifth in the worst storm.
/// It never pushes her off the way she points, so ships that fly by themselves still find their harbours, and one that
/// hovers stays where she is.
pub fn blow(rig: &Rig, m: &mut Motion, helm: Helm, drives: f64, wind: [f64; 2]) {
    let wanted = rig.screws();
    if wanted == 0.0 || helm.throttle == 0.0 {
        return;
    }
    let power = (drives * SCREWS_PER_DRIVE / wanted).min(1.0);
    let ahead = turned(rig.ahead, m.yaw);
    let with = (wind[0] * ahead[0] + wind[1] * ahead[1]).clamp(-1.0, 1.0);
    let push = helm.throttle.abs() * rig.along * SCREW_FORCE * power / rig.weight.max(1.0) * with * WIND;
    m.vel[0] += push * ahead[0];
    m.vel[2] += push * ahead[1];
}

/// After `steer`: a storm shoves her sideways, off her course, the more the lighter she is. Winds of fair weather don't.
/// Who points her into it, or away from it, holds her course. (Only for a ship with somebody at the helm: one that
/// hovers by herself is to be there when her crew comes back, and a tour is to find its piers.)
pub fn shove(rig: &Rig, m: &mut Motion, wind: [f64; 2]) {
    let strength = wind[0].hypot(wind[1]);
    let t = ((strength - FAIR) / (1.0 - FAIR)).clamp(0.0, 1.0);
    if t == 0.0 {
        return;
    }
    let ahead = turned(rig.ahead, m.yaw);
    let beam = [-ahead[1], ahead[0]];
    let light = (80.0 / rig.weight.max(1.0)).sqrt().clamp(0.4, 1.5);
    let push = (wind[0] * beam[0] + wind[1] * beam[1]) / strength * t * SHOVE * light;
    m.vel[0] += push * beam[0];
    m.vel[2] += push * beam[1];
}

/// One tick with the wheels on the ground, after `steer`: they pull or brake her along the way
/// she points, keep her from sliding sideways and steer her. Returns the share of full drive
/// this took.
pub fn roll(rig: &Rig, m: &mut Motion, helm: Helm, drives: f64) -> f64 {
    let power = (drives * WHEELS_PER_DRIVE / rig.wheels).min(1.0);
    let laden = (rig.wheels * WHEEL_CARRY / rig.weight.max(1.0)).min(1.0);
    let ahead = turned(rig.ahead, m.yaw);
    let beam = [-ahead[1], ahead[0]];
    let mut along = m.vel[0] * ahead[0] + m.vel[2] * ahead[1];
    let across = (m.vel[0] * beam[0] + m.vel[2] * beam[1]) * 0.5;
    let throttle = if helm.throttle < 0.0 { helm.throttle * 0.5 } else { helm.throttle };
    let goal = throttle * ROAD_SPEED * power * laden;
    if throttle * along < 0.0 {
        // Brakes need no engine.
        along -= along.signum() * BRAKE.min(along.abs());
    } else if goal == 0.0 || along.abs() > goal.abs() {
        along *= 0.96;
    } else {
        along += (goal - along).clamp(-PULL, PULL);
    }
    m.vel[0] = along * ahead[0] + across * beam[0];
    m.vel[2] = along * ahead[1] + across * beam[1];
    // She turns best under way, and slowly on the spot if something drives her wheels.
    let most = (0.8 * power + 2.7 * (along.abs() / 0.2).min(1.0)) * (0.5 + 0.5 * laden);
    m.spin += (helm.turn * most - m.spin) * 0.3;
    if m.spin.abs() < 0.002 {
        m.spin = 0.0;
    }
    if power > 0.0 { helm.throttle.abs().max(helm.turn.abs() * 0.3) } else { 0.0 }
}

/// How fast a wheel (at a cell, facing the way it did when she was launched) is seen to turn
/// round the model's z axis so that it rolls over the ground, in degrees a tick. In steps,
/// because each change is sent to everyone near.
pub fn wheel_spin(rig: &Rig, m: &Motion, at: Cell, facing: &str) -> f32 {
    let ahead = turned(rig.ahead, m.yaw);
    let along = m.vel[0] * ahead[0] + m.vel[2] * ahead[1];
    // As she turns to the right, the wheels on her left go faster.
    let right = at[2] as f64 * rig.ahead[0] - at[0] as f64 * rig.ahead[1];
    let speed = along - m.spin.to_radians() * right;
    let out = way(facing);
    // Which side of her it is on: its outer face looks to the right (1) or the left (-1).
    let side = out[1] * rig.ahead[0] - out[0] * rig.ahead[1];
    // Half a block is the wheel's radius.
    let degrees = side * (speed / 0.5).to_degrees();
    ((degrees / 8.0).round() * 8.0) as f32
}

/// Takes what a tick used out of the boxes, engines and springs, which are at `works` in the
/// hull.
pub fn burn(hull: &mut [Block], works: &[usize], used: Used) {
    let engines = works.iter().any(|&i| blocks::id(&hull[i].state) == blocks::CLATTER_ENGINE && hull[i].charge > 0.0);
    for &i in works {
        let b = &mut hull[i];
        if b.charge <= 0.0 {
            continue;
        }
        let spent = match blocks::id(&b.state) {
            blocks::EMBER_BOX => BURN * used.heat,
            blocks::CLATTER_ENGINE => BURN * used.drive,
            // Springs unwind only when no engine runs.
            blocks::MAINSPRING if !engines => used.drive,
            _ => 0.0,
        };
        b.charge = (b.charge - spent).max(0.0);
    }
}

/// How fast the airscrews are seen to turn, in degrees a tick: idling while something can
/// drive them, faster the harder they work, and backwards when she goes astern. In steps,
/// because each change is sent to everyone near.
pub fn screw_spin(used: Used, helm: Helm, drives: f64) -> f32 {
    if drives <= 0.0 {
        return 0.0;
    }
    let speed = 6.0 + 10.0 * (used.drive.clamp(0.0, 1.0) * 3.0).ceil() as f32;
    if helm.throttle < 0.0 { -speed } else { speed }
}

/// The share of ember boxes with fuel, and how many drives can run.
pub fn supplies<'a>(hull: impl IntoIterator<Item = &'a Block>) -> (f64, f64) {
    let (mut boxes, mut lit, mut engines, mut springs) = (0.0, 0.0, 0.0, 0.0);
    for b in hull {
        let full = if b.charge > 0.0 { 1.0 } else { 0.0 };
        match blocks::id(&b.state) {
            blocks::EMBER_BOX => {
                boxes += 1.0;
                lit += full;
            }
            blocks::CLATTER_ENGINE => engines += full,
            blocks::MAINSPRING => springs += full,
            _ => {}
        }
    }
    (if boxes > 0.0 { lit / boxes } else { 0.0 }, if engines > 0.0 { engines } else { springs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hull::tests::{balloon, block};

    fn still() -> Motion {
        Motion { pos: [0.5, 64.5, 0.5], yaw: 0.0, vel: [0.0; 3], spin: 0.0 }
    }

    fn fly(rig: &Rig, m: &mut Motion, helm: Helm, hot: f64, drives: f64, ticks: usize) -> Used {
        let mut u = Used::default();
        for _ in 0..ticks {
            u = steer(rig, m, helm, hot, drives);
            for i in 0..3 {
                m.pos[i] += m.vel[i];
            }
            m.yaw += m.spin;
        }
        u
    }

    fn airship() -> Vec<Block> {
        let mut b = balloon(5);
        b.push(block([1, 0, 1], "skywright:clatter_engine[facing=north]"));
        b.push(block([-1, 0, 1], "skywright:airscrew[facing=south]"));
        b.push(block([0, -1, 2], "skywright:airscrew[facing=south]"));
        b
    }

    #[test]
    fn a_balloon_climbs_holds_and_sinks_without_heat() {
        let rig = Rig::of(&balloon(5));
        assert!(rig.can_fly(), "{rig:?}");
        let mut m = still();
        fly(&rig, &mut m, Helm { climb: 1.0, ..Helm::default() }, 1.0, 0.0, 100);
        assert!(m.pos[1] > 75.0, "{m:?}");
        fly(&rig, &mut m, Helm::default(), 1.0, 0.0, 100);
        let held = m.pos[1];
        let u = fly(&rig, &mut m, Helm::default(), 1.0, 0.0, 200);
        assert!((m.pos[1] - held).abs() < 0.5, "holds its height: {held} {m:?}");
        assert!(u.heat > 0.1 && u.heat < 1.0);
        fly(&rig, &mut m, Helm::default(), 0.0, 0.0, 100);
        assert!(m.vel[1] < -0.3, "cold, it falls: {m:?}");
    }

    #[test]
    fn a_ship_too_heavy_for_its_air_stays_down() {
        let mut b = balloon(3);
        b.extend((0..40).map(|x| block([x, -2, 0], "minecraft:stone_bricks")));
        let rig = Rig::of(&b);
        assert!(!rig.can_fly());
        let mut m = still();
        fly(&rig, &mut m, Helm { climb: 1.0, ..Helm::default() }, 1.0, 0.0, 50);
        assert!(m.vel[1] < 0.0);
    }

    #[test]
    fn airscrews_drive_it_the_way_the_helm_looks_and_only_with_power() {
        let rig = Rig::of(&airship());
        assert_eq!((rig.along, rig.across), (2.0, 0.0));
        // The helm faces south at its pilot: ahead is north.
        assert_eq!(rig.ahead, [0.0, -1.0]);
        let ahead = Helm { throttle: 1.0, ..Helm::default() };
        let mut m = still();
        fly(&rig, &mut m, ahead, 1.0, 1.0, 400);
        assert!(m.vel[2] < -0.2 && m.vel[0].abs() < 1e-6, "{m:?}");
        let mut m = still();
        fly(&rig, &mut m, ahead, 1.0, 0.0, 400);
        assert!(m.vel[2].abs() < 1e-9);
    }

    #[test]
    fn the_wind_helps_or_hinders_but_never_carries_her_off() {
        let rig = Rig::of(&airship());
        let ahead = Helm { throttle: 1.0, ..Helm::default() };
        let speed = |helm: Helm, wind: [f64; 2]| {
            let mut m = still();
            for _ in 0..600 {
                steer(&rig, &mut m, helm, 1.0, 1.0);
                blow(&rig, &mut m, helm, 1.0, wind);
            }
            (-m.vel[2], m.vel[0])
        };
        // (Ahead is north.)
        let (calm, with, against, aside) = (speed(ahead, [0.0; 2]), speed(ahead, [0.0, -1.0]), speed(ahead, [0.0, 1.0]), speed(ahead, [1.0, 0.0]));
        assert!(with.0 > calm.0 * 1.1 && with.0 < calm.0 * 1.3, "{calm:?} {with:?}");
        assert!(against.0 < calm.0 * 0.9 && against.0 > calm.0 * 0.65, "{calm:?} {against:?}");
        assert!((aside.0 - calm.0).abs() < 1e-9 && aside.1.abs() < 1e-9);
        assert!(speed(Helm::default(), [0.0, 1.0]).0.abs() < 1e-9);
    }

    #[test]
    fn a_storm_shoves_her_sideways_but_not_when_she_points_into_it() {
        let rig = Rig::of(&airship());
        let drift = |helm: Helm, wind: [f64; 2]| {
            let mut m = still();
            for _ in 0..400 {
                steer(&rig, &mut m, helm, 1.0, 1.0);
                shove(&rig, &mut m, wind);
            }
            (m.vel[0], m.vel[2])
        };
        let hover = Helm::default();
        // (Ahead is north, so a wind to the east comes from her side.)
        let (side, _) = drift(hover, [1.0, 0.0]);
        assert!(side > 0.04 && side < 0.16, "{side}");
        assert!((drift(hover, [-1.0, 0.0]).0 + side).abs() < 1e-9);
        assert_eq!(drift(hover, [0.0, 1.0]), (0.0, 0.0));
        assert_eq!(drift(hover, [0.4, 0.0]), (0.0, 0.0));
        let ahead = Helm { throttle: 1.0, ..Helm::default() };
        assert!((drift(ahead, [1.0, 0.0]).1 - drift(ahead, [0.0; 2]).1).abs() < 1e-9);
    }

    #[test]
    fn it_turns_and_then_flies_where_it_points() {
        let rig = Rig::of(&airship());
        let mut m = still();
        while m.yaw < 90.0 {
            fly(&rig, &mut m, Helm { turn: 1.0, ..Helm::default() }, 1.0, 1.0, 1);
        }
        m.yaw = 90.0;
        m.spin = 0.0;
        fly(&rig, &mut m, Helm { throttle: 1.0, ..Helm::default() }, 1.0, 1.0, 300);
        // North turned a quarter clockwise is east.
        assert!(m.vel[0] > 0.2 && m.vel[2].abs() < 0.01, "{m:?}");
        let p = place(&Motion { pos: [0.0; 3], ..m }, [0, 0, -3]);
        assert!((p[0] - 3.0).abs() < 1e-9 && p[2].abs() < 1e-9);
    }

    #[test]
    fn buoystones_float_for_free_and_springs_wait_for_the_engine() {
        let mut b = vec![block([0; 3], "skywright:helm"), block([1, 0, 0], blocks::BUOYSTONE)];
        let rig = Rig::of(&b);
        assert!(rig.can_fly());
        let mut m = still();
        assert_eq!(fly(&rig, &mut m, Helm { climb: 1.0, ..Helm::default() }, 0.0, 0.0, 50).heat, 0.0);
        assert!(m.pos[1] > 68.0);
        b.push(Block { charge: 100.0, ..block([2, 0, 0], blocks::MAINSPRING) });
        b.push(Block { charge: 1.0, ..block([3, 0, 0], blocks::CLATTER_ENGINE) });
        burn(&mut b, &[2, 3], Used { heat: 0.0, drive: 1.0 });
        assert_eq!((b[2].charge, b[3].charge), (100.0, 0.75));
        b[3].charge = 0.0;
        assert_eq!(supplies(&b), (0.0, 1.0));
        burn(&mut b, &[2, 3], Used { heat: 0.0, drive: 1.0 });
        assert_eq!(b[2].charge, 99.0);
    }

    #[test]
    fn airscrews_are_seen_to_work() {
        let (idle, full) = (Used::default(), Used { heat: 0.0, drive: 1.0 });
        let ahead = Helm { throttle: 1.0, ..Helm::default() };
        let astern = Helm { throttle: -1.0, ..Helm::default() };
        assert_eq!(screw_spin(full, ahead, 0.0), 0.0, "nothing drives them");
        assert_eq!(screw_spin(idle, Helm::default(), 1.0), 6.0);
        assert_eq!(screw_spin(full, ahead, 1.0), 36.0);
        assert_eq!(screw_spin(full, astern, 1.0), -36.0);
    }

    /// A cart that points north: a helm on a deck of nine planks on four wheels.
    fn cart(more: &[Block]) -> Vec<Block> {
        let mut b = vec![block([0; 3], "skywright:helm[facing=south]")];
        for x in -1..=1 {
            for z in -1..=1 {
                b.push(block([x, -1, z], "minecraft:oak_planks"));
            }
        }
        for z in [-1, 1] {
            b.push(block([-1, -2, z], "skywright:road_wheel[facing=west]"));
            b.push(block([1, -2, z], "skywright:road_wheel[facing=east]"));
        }
        b.extend_from_slice(more);
        b
    }

    fn drive(rig: &Rig, m: &mut Motion, helm: Helm, drives: f64, ticks: usize) -> f64 {
        let mut used = 0.0;
        for _ in 0..ticks {
            used = roll(rig, m, helm, drives);
            (m.pos[0], m.pos[2], m.yaw) = (m.pos[0] + m.vel[0], m.pos[2] + m.vel[2], m.yaw + m.spin);
        }
        used
    }

    const GO: Helm = Helm { throttle: 1.0, turn: 0.0, climb: 0.0 };

    #[test]
    fn wheels_count_at_the_bottom_and_along_her_sides() {
        let r = Rig::of(&cart(&[]));
        assert_eq!((r.wheels, r.idle_wheels), (4.0, 0.0));
        assert!(!r.can_fly());
        let r = Rig::of(&cart(&[block([0, -2, 1], "skywright:road_wheel[facing=south]"), block([2, -1, 0], "skywright:road_wheel[facing=east]")]));
        assert_eq!((r.wheels, r.idle_wheels), (4.0, 2.0));
        // Something hangs lower: the wheels are off the ground.
        let r = Rig::of(&cart(&[block([0, -2, 0], "minecraft:oak_planks"), block([0, -3, 0], "minecraft:oak_planks")]));
        assert_eq!((r.wheels, r.idle_wheels), (0.0, 4.0));
    }

    #[test]
    fn a_cart_drives_brakes_and_turns() {
        let r = Rig::of(&cart(&[]));
        let mut m = still();
        assert_eq!(drive(&r, &mut m, GO, 1.0, 60), 1.0);
        assert!((m.vel[2] + ROAD_SPEED).abs() < 0.01 && m.vel[0].abs() < 1e-9, "{m:?}");
        let z = m.pos[2];
        drive(&r, &mut m, Helm { throttle: -1.0, ..GO }, 0.0, 14);
        assert!(m.vel[2].abs() < 1e-9 && z - m.pos[2] < 4.0, "brakes without an engine: {m:?}");
        let mut m = still();
        assert_eq!(drive(&r, &mut m, Helm { turn: 1.0, ..GO }, 0.0, 60), 0.0);
        assert_eq!((m.pos, m.yaw), (still().pos, 0.0), "nothing drives her");
        drive(&r, &mut m, Helm { throttle: 0.0, turn: 1.0, climb: 0.0 }, 1.0, 20);
        assert!(m.yaw > 5.0 && m.yaw < 20.0, "slowly on the spot: {m:?}");
        // Coasting she comes to rest.
        drive(&r, &mut m, GO, 1.0, 60);
        drive(&r, &mut m, Helm::default(), 1.0, 200);
        assert!(m.vel[0].hypot(m.vel[2]) < 1e-3);
    }

    #[test]
    fn too_much_weight_slows_wheels() {
        let load: Vec<Block> = (0..60).map(|i| block([i % 3 - 1, i / 9, i / 3 % 3 + 2], "minecraft:iron_block")).collect();
        let r = Rig::of(&cart(&load));
        let mut m = still();
        drive(&r, &mut m, GO, 1.0, 100);
        assert!(-m.vel[2] < 0.2 && -m.vel[2] > 0.05, "{m:?}");
    }

    #[test]
    fn wheels_are_seen_to_roll_the_way_she_goes() {
        let r = Rig::of(&cart(&[]));
        let mut m = Motion { vel: [0.0, 0.0, -0.4], ..still() };
        // Going north, the top of a wheel moves north. Seen from the east (her right side) that
        // is clockwise; the model's front is its -z end, so about its +z axis it is positive.
        let (left, right) = (wheel_spin(&r, &m, [-1, -2, 0], "west"), wheel_spin(&r, &m, [1, -2, 0], "east"));
        assert_eq!((left, right), (-48.0, 48.0));
        m = Motion { vel: [0.0; 3], spin: 3.5, ..still() };
        let (left, right) = (wheel_spin(&r, &m, [-3, -2, 0], "west"), wheel_spin(&r, &m, [3, -2, 0], "east"));
        assert_eq!((left, right), (-24.0, -24.0), "on the spot they turn against each other");
    }
}
