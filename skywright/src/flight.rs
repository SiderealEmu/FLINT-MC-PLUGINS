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

const CLIMB: f64 = 0.25;
const SINK: f64 = 0.22;
/// The fastest a ship falls.
const FALL: f64 = 0.6;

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
        for b in hull {
            r.weight += blocks::weight(&b.state);
            faces[0].insert((b.at[1], b.at[2]));
            faces[1].insert((b.at[1], b.at[0]));
            match blocks::id(&b.state) {
                blocks::BUOYSTONE => r.stone_lift += STONE_LIFT,
                blocks::FIN => r.fins += 1.0,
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
    let [x, z] = turned([c[0] as f64, c[2] as f64], m.yaw);
    [m.pos[0] + x, m.pos[1] + c[1] as f64, m.pos[2] + z]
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

/// Takes what a tick used out of the boxes, engines and springs.
pub fn burn(hull: &mut [Block], used: Used) {
    let engines = hull.iter().any(|b| blocks::id(&b.state) == blocks::CLATTER_ENGINE && b.charge > 0.0);
    for b in hull.iter_mut().filter(|b| b.charge > 0.0) {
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
pub fn supplies(hull: &[Block]) -> (f64, f64) {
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
        burn(&mut b, Used { heat: 0.0, drive: 1.0 });
        assert_eq!((b[2].charge, b[3].charge), (100.0, 0.75));
        b[3].charge = 0.0;
        assert_eq!(supplies(&b), (0.0, 1.0));
        burn(&mut b, Used { heat: 0.0, drive: 1.0 });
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
}
