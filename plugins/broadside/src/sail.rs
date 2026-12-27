//! Which way to steer, as plain numbers. A heading is in degrees, 0 north, 90 east. Places are (x, z).

pub type Flat = [f64; 2];

/// Nearer than this a ship turns away, and farther than `FAR` she closes in. Between them she shows her side.
const CLOSE: f64 = 15.0;
const FAR: f64 = 36.0;
/// The distance she likes for a broadside.
const LIKED: f64 = 23.0;
/// How far ahead a way has to be open.
pub const AHEAD: f64 = 40.0;

/// An angle from -180 to 180.
pub fn norm(a: f64) -> f64 {
    let a = a.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

pub fn distance(a: Flat, b: Flat) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The heading from one place to another.
pub fn bearing(from: Flat, to: Flat) -> f64 {
    let (x, z) = (to[0] - from[0], to[1] - from[1]);
    x.atan2(-z).to_degrees()
}

/// So far along a heading.
pub fn along(from: Flat, heading: f64, far: f64) -> Flat {
    let (sin, cos) = heading.to_radians().sin_cos();
    [from[0] + sin * far, from[1] - cos * far]
}

/// `v` turned clockwise, seen from above.
pub fn turned(v: Flat, yaw: f64) -> Flat {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos]
}

/// The heading of a ship that fights: to where the other will be when she is far, beside her in range, away when she is
/// about to run into her. `stay`: a place she must not get far from; beside the other she goes the way that leads there.
pub fn attack(me: Flat, yaw: f64, foe: Flat, moves: Flat, stay: Option<Flat>) -> f64 {
    let far = distance(me, foe);
    if far > FAR {
        let soon = (far / 0.5).min(160.0);
        return bearing(me, [foe[0] + moves[0] * soon * 0.6, foe[1] + moves[1] * soon * 0.6]);
    }
    let to = bearing(me, foe);
    // The side she shows already is the one she keeps.
    let side = match stay {
        Some(p) if norm(bearing(me, p) - to) >= 0.0 => 1.0,
        Some(_) => -1.0,
        None if norm(yaw - to) >= 0.0 => 1.0,
        None => -1.0,
    };
    let off = if far < CLOSE { 130.0 } else { 90.0 - (far - LIKED) * 3.0 };
    norm(to + side * off)
}

/// The heading of one that runs away.
pub fn flee(me: Flat, foe: Flat) -> f64 {
    bearing(foe, me)
}

/// The nearest heading to the one wanted that has open sea ahead. `open` says how far one is open. The second is how far
/// that is.
pub fn choose(wanted: f64, mut open: impl FnMut(f64) -> f64) -> (f64, f64) {
    let mut best = (wanted, -1.0);
    for off in [0.0, 25.0, -25.0, 50.0, -50.0, 75.0, -75.0, 105.0, -105.0, 140.0, -140.0, 180.0] {
        let h = norm(wanted + off);
        let far = open(h);
        if far >= AHEAD {
            return (h, far);
        }
        if far > best.1 + 4.0 {
            best = (h, far);
        }
    }
    best
}

/// What to do at the wheel to come round to a heading: throttle (of `most`) and turn. `spin` is how fast she turns
/// already, in degrees a tick.
pub fn wheel(yaw: f64, wanted: f64, spin: f64, most: f64, open: f64) -> (f64, f64) {
    let off = norm(wanted - yaw);
    let turn = ((off - spin * 12.0) / 18.0).clamp(-1.0, 1.0);
    let turn = if off.abs() < 2.0 && spin.abs() < 0.05 { 0.0 } else { turn };
    // She comes round before she runs on.
    let throttle = if open < 12.0 { 0.0 } else if off.abs() > 70.0 { most * 0.45 } else { most };
    (throttle, turn)
}

/// Whether a gun that points `out` on a ship with this heading can be laid on a place, and how many degrees it is off.
pub fn bears(gun: Flat, out: Flat, yaw: f64, to: Flat, arc: f64) -> Option<f64> {
    let way = turned(out, yaw);
    let off = norm(bearing(gun, to) - bearing([0.0, 0.0], way)).abs();
    (off <= arc).then_some(off)
}

const POINTS: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];

pub fn compass(heading: f64) -> &'static str {
    POINTS[(norm(heading).rem_euclid(360.0) / 45.0).round() as usize % 8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_go_round() {
        assert_eq!(bearing([0.0, 0.0], [0.0, -5.0]).round(), 0.0);
        assert_eq!(bearing([0.0, 0.0], [5.0, 0.0]).round(), 90.0);
        assert_eq!(norm(270.0), -90.0);
        assert_eq!(compass(-44.0), "north-west");
        assert_eq!(compass(359.0), "north");
        let p = along([1.0, 1.0], 90.0, 4.0);
        assert!((p[0] - 5.0).abs() < 1e-9 && (p[1] - 1.0).abs() < 1e-9);
        // Ahead is north before any turn.
        let v = turned([0.0, -1.0], 90.0);
        assert!((v[0] - 1.0).abs() < 1e-9);
    }

    /// Two ships by these rules, one of them running straight on: the other gets beside her and stays there.
    #[test]
    fn a_chase_ends_side_by_side() {
        for start in [[-90.0, 60.0], [70.0, 70.0], [0.0, -100.0], [30.0, 5.0]] {
            let (mut me, mut yaw, mut spin) = (start, 0.0, 0.0);
            let mut foe = [0.0, 0.0];
            let moves = [0.12, 0.0];
            let (mut beside, mut nearest) = (0, f64::MAX);
            for t in 0..6000 {
                let (throttle, turn) = wheel(yaw, attack(me, yaw, foe, moves, None), spin, 1.0, 99.0);
                spin += (turn * 1.2 - spin) * 0.1;
                yaw = norm(yaw + spin);
                me = along(me, yaw, throttle * 0.3);
                foe = [foe[0] + moves[0], foe[1] + moves[1]];
                let far = distance(me, foe);
                nearest = f64::min(nearest, far);
                if t > 3000 && (12.0..42.0).contains(&far) && (norm(bearing(me, foe) - yaw).abs() - 90.0).abs() < 25.0 {
                    beside += 1;
                }
            }
            assert!(beside > 1200, "{start:?} beside {beside}");
            assert!(nearest > 6.0 || distance(start, [0.0, 0.0]) < 10.0, "{start:?} rams: {nearest}");
        }
    }

    #[test]
    fn land_is_gone_round() {
        // Land to the north and north-east.
        let (h, far) = choose(0.0, |h| if (-10.0..80.0).contains(&h) { 8.0 } else { 60.0 });
        assert_eq!((h, far), (-25.0, 60.0));
        // Shut in: the longest way there is.
        let (h, _) = choose(90.0, |h| if h == -90.0 { 30.0 } else { 5.0 });
        assert_eq!(h, -90.0);
    }

    #[test]
    fn guns_bear_to_their_side() {
        let starboard = [1.0, 0.0];
        assert!(bears([0.0, 0.0], starboard, 0.0, [20.0, 3.0], 18.0).is_some());
        assert!(bears([0.0, 0.0], starboard, 0.0, [-20.0, 3.0], 75.0).is_none());
        assert!(bears([0.0, 0.0], starboard, 90.0, [0.0, 20.0], 5.0).is_some());
    }
}
