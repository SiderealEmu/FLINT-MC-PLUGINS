//! How a ship floats, dives and is driven.
//!
//! Lengths are blocks, times ticks. A block of water weighs 1, and so does the force that
//! holds it up.

use crate::blocks;
use crate::hull::{Cell, Hull};
use crate::known::QuickBuild;
use std::collections::{HashMap, HashSet};

const GRAVITY: f64 = 0.04;
/// What a ballast tank takes in when it is full.
pub const TANK_HOLDS: f64 = 8.0;
/// How fast a ship under water goes up or down for her pilot.
const RISE: f64 = 0.16;
/// Push of one screw at 64 RPM, one oar, and one block of canvas in a fair wind.
const SCREW_PUSH: f64 = 2.0;
const OAR_PUSH: f64 = 0.15;
const CANVAS_PUSH: f64 = 0.045;
const MOST_OARS: f64 = 8.0;
const DRAG: f64 = 1.1;
const TOP_SPEED: f64 = 0.7;
/// Stress units a screw takes for each RPM it turns at.
pub const SCREW_IMPACT: f64 = 8.0;
/// How far the sea has to rise over a rim to come in.
const LAP: f64 = 0.15;

/// The way a block's front looks.
pub fn way(facing: &str) -> [f64; 2] {
    match facing {
        "south" => [0.0, 1.0],
        "west" => [-1.0, 0.0],
        "east" => [1.0, 0.0],
        "north" => [0.0, -1.0],
        _ => [0.0, 0.0],
    }
}

/// `v` (x, z) turned clockwise seen from above.
pub fn turned(v: [f64; 2], yaw: f64) -> [f64; 2] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos]
}

/// What the parts of a ship add up to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    /// With empty tanks and dry rooms.
    pub weight: f64,
    pub tanks: f64,
    /// Water pushed aside by each layer of blocks alone, and with all its rooms dry.
    layers: Vec<(i32, f64)>,
    /// Blocks the water meets head on, for each layer.
    front: HashMap<i32, f64>,
    /// Screws that push her along her keel (true: the block's front looks astern).
    pub screws: Vec<(Cell, bool)>,
    /// Screws that point any other way.
    pub idle: usize,
    pub oars: Vec<Cell>,
    pub canvas: Vec<Cell>,
    pub rudders: usize,
    pub pumps: usize,
    pub lamps: usize,
    pub sounders: usize,
    pub ahead: [f64; 2],
}

impl Rig {
    pub fn of(hull: &Hull) -> Rig {
        let mut r = Rig { ahead: [0.0, -1.0], ..Rig::default() };
        if let Some(s) = hull.blocks.values().find(|s| blocks::id(s) == blocks::HELM) {
            // The helm's face looks at whoever stands at it, so ahead is the other way.
            let [x, z] = way(blocks::prop(s, "facing").unwrap_or("south"));
            r.ahead = [-x, -z];
        }
        let mut layers: HashMap<i32, f64> = HashMap::new();
        let mut faces: HashSet<(i32, i32)> = HashSet::new();
        // (She has only a few kinds of blocks, and what one is stands in its name, which takes long to read.)
        let mut kinds: HashMap<&str, (f64, f64, bool), QuickBuild> = HashMap::default();
        let mut kind = |s| *kinds.entry(s).or_insert_with(|| (blocks::weight(s), blocks::volume(s), blocks::is_canvas(s)));
        for (c, s) in &hull.blocks {
            let (weight, volume, canvas) = kind(s.as_str());
            r.weight += weight;
            *layers.entry(c[1]).or_default() += volume;
            faces.insert((c[1], if r.ahead[0] != 0.0 { c[2] } else { c[0] }));
            match blocks::id(s) {
                blocks::TANK => r.tanks += 1.0,
                blocks::SCREW | blocks::SCREW_HOUSING => {
                    let w = way(blocks::prop(s, "facing").unwrap_or("up"));
                    match w[0] * r.ahead[0] + w[1] * r.ahead[1] {
                        0.0 => r.idle += 1,
                        d => r.screws.push((*c, d < 0.0)),
                    }
                }
                blocks::OAR => r.oars.push(*c),
                blocks::RUDDER => r.rudders += 1,
                blocks::PUMP => r.pumps += 1,
                blocks::LAMP => r.lamps += 1,
                blocks::SOUNDER => r.sounders += 1,
                _ if canvas => r.canvas.push(*c),
                _ => {}
            }
        }
        for (y, _) in faces {
            *r.front.entry(y).or_default() += 1.0;
        }
        // An empty place inside pushes its water aside; blocks that stand in one were counted
        // with only what they fill.
        for c in hull.rooms.iter().flat_map(|r| &r.cells) {
            *layers.entry(c[1]).or_default() += 1.0 - hull.blocks.get(c).map_or(0.0, |s| kind(s.as_str()).1);
        }
        r.layers = layers.into_iter().collect();
        r.layers.sort_by_key(|l| l.0);
        r.screws.sort_unstable();
        r
    }

    /// The weight of the water she pushes aside when the sea stands `up` blocks over the
    /// middle of layer 0.
    pub fn lift(&self, up: f64) -> f64 {
        self.layers.iter().map(|(y, v)| v * (up - *y as f64 + 0.5).clamp(0.0, 1.0)).sum()
    }

    pub fn most_lift(&self) -> f64 {
        self.layers.iter().map(|l| l.1).sum()
    }

    /// How high the sea stands on her (as for `lift`) when she floats with this weight. None:
    /// she goes down.
    pub fn floats(&self, weight: f64) -> Option<f64> {
        if weight > self.most_lift() {
            return None;
        }
        let (mut low, mut high) = (self.layers.first()?.0 as f64 - 0.5, self.layers.last()?.0 as f64 + 0.5);
        for _ in 0..40 {
            let mid = (low + high) / 2.0;
            if self.lift(mid) < weight { low = mid } else { high = mid }
        }
        Some(high)
    }

    /// Tanks she still needs before she can dive.
    pub fn tanks_missing(&self) -> f64 {
        ((self.most_lift() * 1.06 - self.weight) / TANK_HOLDS - self.tanks).ceil().max(0.0)
    }

    pub fn dives(&self) -> bool {
        self.tanks > 0.0 && self.tanks_missing() == 0.0 && self.weight <= self.most_lift()
    }

    fn breadth(&self, up: f64) -> f64 {
        self.front.iter().map(|(y, n)| n * (up - *y as f64 + 0.5).clamp(0.0, 1.0)).sum::<f64>().max(1.0)
    }
}

/// The highest layer of the hull whose places the sea can come into.
pub fn line(up: f64) -> i32 {
    (up + 0.5 - LAP).floor().clamp(-1e6, 1e6) as i32
}

/// What the helm asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Helm {
    /// -1 to 1: astern or ahead, port or starboard, down or up.
    pub throttle: f64,
    pub turn: f64,
    pub climb: f64,
    /// Somebody is there to row and to trim the sails.
    pub manned: bool,
}

/// What drives her this tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    /// The RPM of each of `Rig::screws`.
    pub rpm: Vec<f64>,
    /// Where the wind blows to, and how hard (1: a fair breeze). None below deck of the sea.
    pub wind: [f64; 2],
}

/// Where a ship is and how she moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub pos: [f64; 3],
    /// Degrees she has turned since she was launched, clockwise seen from above.
    pub yaw: f64,
    pub vel: [f64; 3],
    pub spin: f64,
}

/// What her tanks are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trim {
    pub ballast: f64,
    /// She keeps this height under water. None: she floats on top.
    pub hold: Option<f64>,
}

/// Where a ship lies, made ready for asking about many of her points.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    pub pos: [f64; 3],
    sin: f64,
    cos: f64,
}

impl Lie {
    pub fn of(m: &Motion) -> Lie {
        let (sin, cos) = m.yaw.to_radians().sin_cos();
        Lie { pos: m.pos, sin, cos }
    }

    /// Where a point of the ship is in the world.
    pub fn place(&self, p: [f64; 3]) -> [f64; 3] {
        [self.pos[0] + (p[0] * self.cos - p[2] * self.sin), self.pos[1] + p[1], self.pos[2] + (p[0] * self.sin + p[2] * self.cos)]
    }

    /// And back.
    pub fn aboard(&self, at: [f64; 3]) -> [f64; 3] {
        let (x, z) = (at[0] - self.pos[0], at[2] - self.pos[2]);
        [x * self.cos + z * self.sin, at[1] - self.pos[1], z * self.cos - x * self.sin]
    }
}

/// Where a point of the ship is in the world.
pub fn place(m: &Motion, p: [f64; 3]) -> [f64; 3] {
    Lie::of(m).place(p)
}

/// And back.
pub fn aboard(m: &Motion, at: [f64; 3]) -> [f64; 3] {
    Lie::of(m).aboard(at)
}

pub fn cell(p: [f64; 3]) -> Cell {
    p.map(|v| v.round() as i32)
}

/// How the waves carry her: how far they have lifted her, and how fast in the last tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swell {
    pub up: f64,
    pub speed: f64,
}

impl Swell {
    /// One tick of `steer` on a sea that wants to lift her by `goal`. She goes up and down along with
    /// it and bobs only as on still water, or a low boat would dip under each wave and fill.
    pub fn carry(&mut self, m: &mut Motion, goal: f64, steer: impl FnOnce(&mut Motion)) {
        m.vel[1] -= self.speed;
        m.pos[1] -= self.up;
        steer(m);
        m.pos[1] += self.up;
        self.speed = ((goal - self.up) * 0.3).clamp(-0.45, 0.45);
        self.up += self.speed;
        m.vel[1] += self.speed;
    }
}

/// One tick: new speeds from the forces. `surface` is the height of the sea's top here, if
/// there is any. `flooded` is the water in her rooms.
pub fn steer(rig: &Rig, m: &mut Motion, trim: &mut Trim, helm: Helm, drive: &Drive, surface: Option<f64>, flooded: f64) {
    let weight = (rig.weight + flooded).max(0.5);
    let Some(surface) = surface else {
        // High and dry.
        trim.hold = None;
        trim.ballast = 0.0;
        m.vel = [m.vel[0] * 0.6, ((m.vel[1] - GRAVITY) * 0.98).max(-1.0), m.vel[2] * 0.6];
        m.spin *= 0.5;
        return;
    };
    let up = surface - m.pos[1];
    let lift = rig.lift(up);

    // Up and down.
    let top = rig.layers.last().map_or(0.0, |l| l.0 as f64 + 0.5);
    let most = rig.tanks * TANK_HOLDS;
    if rig.tanks > 0.0 {
        if helm.climb < 0.0 {
            trim.hold = Some(m.pos[1]);
        } else if helm.climb > 0.0 && trim.hold.is_some() {
            trim.hold = if up < top { None } else { Some(m.pos[1]) };
        }
    } else {
        trim.hold = None;
    }
    if helm.climb == 0.0 {
        // She keeps the height at which she comes to rest, not the one where the key was let go.
        trim.hold = trim.hold.map(|h| if m.vel[1].abs() > 0.02 && (h - m.pos[1]) * m.vel[1] < 0.0 { m.pos[1] } else { h });
    }
    let goal = match trim.hold {
        Some(_) if helm.climb != 0.0 => Some(RISE * helm.climb),
        Some(h) => Some(((h - m.pos[1]) * 0.08).clamp(-RISE, RISE)),
        None => None,
    };
    let mass = (weight + trim.ballast) * 1.3;
    let wanted = match goal {
        // What it takes to get to that speed soon.
        Some(v) => lift - (v - m.vel[1]) * 0.12 * mass / GRAVITY - weight,
        None => 0.0,
    };
    // Air blown into the tanks lifts her more than empty ones would, as long as she is under.
    let least = if trim.hold.is_some() { -0.2 * rig.most_lift() } else { 0.0 };
    let step = (most / 30.0).max(0.4);
    trim.ballast = (trim.ballast + (wanted - trim.ballast).clamp(-step, step)).clamp(least, most);
    m.vel[1] += GRAVITY * (lift - weight - trim.ballast) / mass;
    // Once she is under, her planes do the rest: a dive must not take for ever because her
    // tanks are only just big enough.
    if let (Some(v), true) = (goal, helm.climb != 0.0 && up > top && rig.dives() && flooded < 0.05 * rig.most_lift()) {
        m.vel[1] += (v - m.vel[1]) * 0.06;
    }
    // Water slows her, the air does not.
    let wet = (lift / rig.most_lift().max(0.1)).clamp(0.0, 1.0);
    let slows = if trim.hold.is_some() || flooded > 1.0 { 0.05 } else { 0.14 };
    m.vel[1] = (m.vel[1] * (0.99 - slows * wet)).clamp(-0.6, 0.35);

    // Ahead and astern along the keel; she slips sideways only a little.
    let ahead = turned(rig.ahead, m.yaw);
    let beam = [-ahead[1], ahead[0]];
    let mut along = m.vel[0] * ahead[0] + m.vel[2] * ahead[1];
    let across = (m.vel[0] * beam[0] + m.vel[2] * beam[1]) * 0.8;
    let throttle = if helm.throttle < 0.0 { helm.throttle * 0.6 } else { helm.throttle };
    let in_water = |c: &Cell| up >= c[1] as f64 - 0.1;
    let screws: f64 = rig.screws.iter().zip(&drive.rpm).filter(|((c, _), _)| in_water(c)).map(|(_, rpm)| rpm.abs() / 64.0 * SCREW_PUSH).sum();
    let oars = if helm.manned { (rig.oars.iter().filter(|c| (c[1] as f64 - up).abs() < 1.6).count() as f64).min(MOST_OARS) * OAR_PUSH } else { 0.0 };
    let wind = drive.wind[0].hypot(drive.wind[1]);
    let sails = if helm.manned && wind > 0.0 {
        let with = (drive.wind[0] * ahead[0] + drive.wind[1] * ahead[1]) / wind;
        rig.canvas.iter().filter(|c| c[1] as f64 > up).count() as f64 * CANVAS_PUSH * wind * (0.35 + 0.65 * (with + 1.0) / 2.0)
    } else {
        0.0
    };
    along += (throttle * (screws + oars) + throttle.max(0.0) * sails) / mass;
    along -= along * along.abs() * DRAG * rig.breadth(up) / mass;
    along = (along * if throttle == 0.0 { 0.985 } else { 0.995 }).clamp(-TOP_SPEED, TOP_SPEED);
    m.vel[0] = along * ahead[0] + across * beam[0];
    m.vel[2] = along * ahead[1] + across * beam[1];

    // Turning: oars and screws push her round slowly, a rudder bites as she moves.
    let light = (60.0 / mass).sqrt().clamp(0.35, 1.3);
    let push = if screws + oars > 0.0 { 0.7 } else if sails > 0.0 { 0.35 } else { 0.0 };
    let bite = (0.6 + 0.8 * (rig.rudders as f64).min(3.0)) * (along.abs() / 0.2).min(1.0);
    let goal = helm.turn * ((push + bite) * light).min(3.0);
    m.spin += (goal - m.spin) * 0.12;
    if m.spin.abs() < 0.01 && helm.turn == 0.0 {
        m.spin = 0.0;
    }
}

/// How many blocks of the skin are deeper than they can bear, the worst of them, and how much
/// water a tick they let in all together.
pub fn strain(hull: &Hull, up: f64) -> (usize, Option<Cell>, f64) {
    let (mut n, mut worst, mut most, mut leak) = (0, None, 0.0, 0.0);
    for (c, bears) in &hull.bears {
        let over = up - c[1] as f64 - bears;
        if over > 0.0 {
            n += 1;
            leak += 0.002 + 0.0005 * over;
            if over > most {
                (most, worst) = (over, Some(*c));
            }
        }
    }
    (n, worst, f64::min(leak, 0.6))
}

/// The pull of sails in a dead calm.
const CALM: f64 = 0.35;

/// How deep her weakest block lets her go, and which kind that is.
pub fn depth_limit(hull: &Hull) -> Option<(f64, String)> {
    let weak = hull.skin.iter().map(|c| &hull.blocks[c]).filter(|s| blocks::is_tight(s) && !blocks::is_canvas(s));
    weak.map(|s| (blocks::rated(s), blocks::name(s))).min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)))
}

/// The wind at a time of the world, in ticks: where it blows to, and how hard. It goes slowly
/// round and freshens in the rain.
pub fn wind(time: f64, rain: bool) -> [f64; 2] {
    let angle = time / 96_000.0 * std::f64::consts::TAU + (time / 7000.0).sin() * 0.7;
    let hard = (1.0 + 0.3 * (time / 4100.0).sin()) * if rain { 1.4 } else { 1.0 };
    [angle.sin() * hard, -angle.cos() * hard]
}

/// What sails get from the wind of the plugin Tempest, whose strength goes from 0 over 0.3 on a usual day to 1. A breath
/// of air is always left, or a ship without oars would lie becalmed for good.
pub fn breeze(wind: [f64; 2]) -> [f64; 2] {
    let strong = wind[0].hypot(wind[1]);
    if strong < 1e-6 {
        return [0.0, -CALM];
    }
    let hard = if strong < 0.3 { CALM + (1.0 - CALM) * strong / 0.3 } else { 1.0 + (strong.min(1.0) - 0.3) / 0.7 * 0.8 };
    wind.map(|v| v / strong * hard)
}

/// Eight points of the compass, for a way that is not nothing.
pub fn compass(v: [f64; 2]) -> &'static str {
    const POINTS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let a = v[0].atan2(-v[1]).to_degrees().rem_euclid(360.0);
    POINTS[(a / 45.0).round() as usize % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hull::tests::shell;

    #[test]
    fn sails_pull_as_hard_as_the_wind_blows() {
        let hard = |s: f64| breeze([0.6 * s, -0.8 * s]);
        let long = |v: [f64; 2]| v[0].hypot(v[1]);
        assert!([(0.0, 0.35), (0.15, 0.675), (0.3, 1.0), (1.0, 1.8), (3.0, 1.8)].iter().all(|(s, l)| (long(hard(*s)) - l).abs() < 1e-9));
        assert_eq!(compass(hard(0.5)), compass([0.6, -0.8]));
    }

    fn sub(of: &str, tanks: i32) -> Hull {
        let mut b = shell([-2, 0, -4], [2, 4, 4], of);
        b.insert([0, 1, 0], "tidewright:helm[facing=south]".into());
        for i in 0..tanks {
            b.insert([i % 3 - 1, 1, 1 + i / 3], blocks::TANK.into());
        }
        b.insert([0, 2, 4], "tidewright:screw_housing[facing=south]".into());
        Hull::of(b)
    }

    const SEA: f64 = 62.89;

    fn go(r: &Rig, m: &mut Motion, t: &mut Trim, h: Helm, rpm: f64, ticks: usize, flooded: f64) {
        let d = Drive { rpm: vec![rpm; r.screws.len()], wind: [0.0; 2] };
        for _ in 0..ticks {
            steer(r, m, t, h, &d, Some(SEA), flooded);
            for i in 0..3 {
                m.pos[i] += m.vel[i];
            }
            m.yaw += m.spin;
        }
    }

    fn afloat(y: f64) -> Motion {
        Motion { pos: [0.5, y, 0.5], ..Motion::default() }
    }

    #[test]
    fn a_raft_and_a_boat_float_and_stone_goes_down() {
        let raft = Rig::of(&Hull::of((0..25).map(|i| ([i % 5, 0, i / 5], "minecraft:oak_planks".to_string()))));
        assert!((raft.floats(raft.weight).unwrap() - 0.1).abs() < 0.01, "three fifths under");
        let rock = Rig::of(&Hull::of((0..25).map(|i| ([i % 5, 0, i / 5], "minecraft:stone_bricks".to_string()))));
        assert_eq!(rock.floats(rock.weight), None);
        let mut m = afloat(66.0);
        go(&raft, &mut m, &mut Trim::default(), Helm::default(), 0.0, 400, 0.0);
        assert!((m.pos[1] - (SEA - 0.1)).abs() < 0.05 && m.vel[1].abs() < 1e-3, "{m:?}");
    }

    #[test]
    fn a_low_boat_goes_with_the_waves() {
        let mut m = Motion::default();
        let raft = Rig::of(&Hull::of((0..25).map(|i| ([i % 5, 0, i / 5], "minecraft:oak_planks".to_string()))));
        let (mut trim, mut swell) = (Trim::default(), Swell::default());
        let mut off = Vec::new();
        for t in 0..1200 {
            // The sea goes from 0 to 5 and back in 5 seconds, and is told every three ticks.
            let goal = 2.5 - 2.5 * (f64::from(t / 3 * 3) / 100.0 * std::f64::consts::TAU).cos();
            swell.carry(&mut m, goal, |m| steer(&raft, m, &mut trim, Helm::default(), &Drive::default(), Some(0.0), 0.0));
            m.pos[1] += m.vel[1];
            if t > 200 {
                off.push(m.pos[1] - goal);
            }
        }
        let (low, high) = off.iter().fold((9.0f64, -9.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(low > -0.9 && high < 0.7, "{low} to {high}");
        // And comes to rest on still water.
        for _ in 0..400 {
            swell.carry(&mut m, 0.0, |m| steer(&raft, m, &mut trim, Helm::default(), &Drive::default(), Some(0.0), 0.0));
            m.pos[1] += m.vel[1];
        }
        assert!((m.pos[1] + raft.floats(raft.weight).unwrap()).abs() < 0.1, "{m:?}");
    }

    #[test]
    fn a_submarine_dives_holds_and_comes_up() {
        let r = Rig::of(&sub("create:copper_casing", 6));
        assert!(r.dives(), "{} of {}, {} tanks missing", r.weight, r.most_lift(), r.tanks_missing());
        let (mut m, mut t) = (afloat(60.0), Trim::default());
        go(&r, &mut m, &mut t, Helm::default(), 0.0, 400, 0.0);
        assert!(m.pos[1] + 4.5 > SEA, "she floats: {m:?}");
        go(&r, &mut m, &mut t, Helm { climb: -1.0, ..Helm::default() }, 0.0, 200, 0.0);
        assert!(m.pos[1] < 48.0, "{m:?} {t:?}");
        go(&r, &mut m, &mut t, Helm::default(), 0.0, 100, 0.0);
        let held = m.pos[1];
        go(&r, &mut m, &mut t, Helm::default(), 0.0, 400, 0.0);
        assert!((m.pos[1] - held).abs() < 0.3 && m.vel[1].abs() < 0.01, "{held} {m:?} {t:?}");
        go(&r, &mut m, &mut t, Helm { climb: 1.0, ..Helm::default() }, 0.0, 300, 0.0);
        go(&r, &mut m, &mut t, Helm::default(), 0.0, 300, 0.0);
        assert!(t.hold.is_none() && t.ballast == 0.0 && m.pos[1] + 4.5 > SEA && m.pos[1] < SEA, "{m:?} {t:?}");
    }

    #[test]
    fn one_without_tanks_cannot_dive_and_one_full_of_water_sinks() {
        let r = Rig::of(&sub("create:copper_casing", 0));
        assert!(!r.dives() && r.tanks_missing() > 0.0);
        let (mut m, mut t) = (afloat(60.0), Trim::default());
        go(&r, &mut m, &mut t, Helm { climb: -1.0, ..Helm::default() }, 0.0, 300, 0.0);
        assert!(m.pos[1] + 4.5 > SEA);
        go(&r, &mut m, &mut t, Helm { climb: 1.0, ..Helm::default() }, 0.0, 300, 62.0);
        assert!(m.pos[1] < 45.0, "{m:?}");
    }

    #[test]
    fn screws_drive_her_the_way_the_helm_looks() {
        let r = Rig::of(&sub("create:copper_casing", 6));
        assert_eq!((r.ahead, r.screws.len(), r.idle), ([0.0, -1.0], 1, 0));
        let ahead = Helm { throttle: 1.0, ..Helm::default() };
        let mut m = afloat(50.0);
        let mut t = Trim { ballast: 40.0, hold: Some(50.0) };
        go(&r, &mut m, &mut t, ahead, 64.0, 400, 0.0);
        assert!(m.vel[2] < -0.12 && m.vel[2] > -0.4 && m.vel[0].abs() < 1e-9, "{m:?}");
        go(&r, &mut m, &mut t, ahead, 256.0, 400, 0.0);
        assert!(m.vel[2] < -0.3, "faster shafts, faster ship: {m:?}");
        go(&r, &mut m, &mut t, Helm { turn: 1.0, ..ahead }, 256.0, 40, 0.0);
        assert!(m.yaw > 5.0, "{m:?}");
        go(&r, &mut m, &mut t, Helm::default(), 0.0, 600, 0.0);
        assert!(m.vel[0].hypot(m.vel[2]) < 0.01, "she comes to rest: {m:?}");
        let mut m = afloat(50.0);
        go(&r, &mut m, &mut t, ahead, 0.0, 100, 0.0);
        assert_eq!(m.vel[2], 0.0);
    }

    #[test]
    fn oars_and_sails_need_hands() {
        let mut b: HashMap<Cell, String> = (0..15).map(|i| ([i % 3 - 1, 0, i / 3], "minecraft:oak_planks".to_string())).collect();
        b.insert([0, 1, 4], "tidewright:helm[facing=south]".into());
        b.insert([-1, 1, 2], "tidewright:oar[facing=west]".into());
        b.insert([1, 1, 2], "tidewright:oar[facing=east]".into());
        let r = Rig::of(&Hull::of(b.clone()));
        let row = |manned| {
            let mut m = afloat(62.8);
            go(&r, &mut m, &mut Trim::default(), Helm { throttle: 1.0, manned, ..Helm::default() }, 0.0, 200, 0.0);
            -m.vel[2]
        };
        assert!(row(true) > 0.15 && row(true) < 0.45, "{}", row(true));
        assert_eq!(row(false), 0.0);
        for y in 2..6 {
            b.insert([0, y, 2], blocks::CANVAS.into());
        }
        b.retain(|_, s| !s.contains("oar"));
        let r = Rig::of(&Hull::of(b));
        let mut speeds = Vec::new();
        for wind in [[0.0, -1.0], [0.0, 1.0]] {
            let (mut m, mut t) = (afloat(62.8), Trim::default());
            for _ in 0..200 {
                steer(&r, &mut m, &mut t, Helm { throttle: 1.0, manned: true, ..Helm::default() }, &Drive { rpm: vec![], wind }, Some(SEA), 0.0);
                m.pos[1] += m.vel[1];
            }
            speeds.push(-m.vel[2]);
        }
        assert!(speeds[0] > speeds[1] * 1.4 && speeds[1] > 0.05, "{speeds:?}");
    }

    #[test]
    fn hulls_leak_below_their_depth() {
        let h = sub("minecraft:oak_planks", 6);
        assert_eq!(strain(&h, 10.0).0, 0);
        let (n, worst, leak) = strain(&h, 40.0);
        assert!(n > 50 && worst.is_some_and(|c| c[1] == 0) && leak > 0.1, "{n} {worst:?} {leak}");
        assert_eq!(depth_limit(&h), Some((18.0, "Oak Planks".into())));
    }

    #[test]
    fn places_on_the_ship_and_in_the_world_match() {
        let m = Motion { pos: [10.5, 60.0, -4.5], yaw: 37.0, ..Motion::default() };
        let p = aboard(&m, place(&m, [2.0, 1.0, -3.0]));
        assert!((p[0] - 2.0).abs() < 1e-9 && (p[1] - 1.0).abs() < 1e-9 && (p[2] + 3.0).abs() < 1e-9);
        // North turned a quarter clockwise is east.
        assert!(turned([0.0, -1.0], 90.0)[0] > 0.999);
        assert_eq!((compass([0.0, -1.0]), compass([1.0, 0.0]), compass([-1.0, 1.0])), ("N", "E", "SW"));
    }
}
