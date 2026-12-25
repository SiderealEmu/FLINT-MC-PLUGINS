//! Which of all the lights a player is told of. Every light is work for their game, which lights the
//! land around it anew each time one moves, so those that would show nothing are left out.

use flint_plugin::{BlockPos, Dimension, Location, Turn, Vec3};
use std::cmp::Reverse;

/// A light in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub pos: BlockPos,
    pub level: u8,
    /// The player who carries it, whom not everybody may see.
    pub of: Option<i32>,
}

/// Any order of dimensions.
fn dimension(d: Dimension) -> u64 {
    match d {
        Dimension::Overworld => 0,
        Dimension::Nether => 1,
        Dimension::TheEnd => 2,
        Dimension::Other(n) => 3 + n as u64,
    }
}

/// One light for each place, and none beside another that is brighter there anyway: a heap of
/// torches is one light. (A player's own light counts for nobody else, who may not see them.)
pub fn thin(mut lights: Vec<Light>) -> Vec<Light> {
    const NEAR: i32 = 3;
    let place = |l: &Light| (l.pos.x, l.pos.y, l.pos.z, l.of, dimension(l.pos.dimension));
    lights.sort_unstable_by_key(|l| (place(l), Reverse(l.level)));
    // (The first of a place is its brightest.)
    lights.dedup_by_key(|l| place(l));
    let all = lights;
    let outshone = |i: usize| {
        let l = all[i];
        let back = all[..i].iter().rev().take_while(|o| l.pos.x - o.pos.x <= NEAR);
        let ahead = all[i + 1..].iter().take_while(|o| o.pos.x - l.pos.x <= NEAR);
        back.chain(ahead).any(|o| {
            let far = (o.pos.x - l.pos.x).abs() + (o.pos.y - l.pos.y).abs() + (o.pos.z - l.pos.z).abs();
            o.of.is_none() && far > 0 && far <= NEAR && o.pos.dimension == l.pos.dimension && o.level as i32 >= l.level as i32 + far
        })
    };
    (0..all.len()).filter(|&i| !outshone(i)).map(|i| all[i]).collect()
}

/// What one player is shown: within `reach`, at most `most`, their own light first and then the nearest.
/// In the order of their places, in which `thin` gives them, so that the same lights are the same list.
pub fn for_player(lights: &[Light], me: i32, eye: &Location, reach: f64, most: usize, sees: impl Fn(i32) -> bool) -> Vec<(BlockPos, u8)> {
    let far = |l: &Light| {
        let d = [l.pos.x as f64 + 0.5 - eye.x, l.pos.y as f64 + 0.5 - eye.y, l.pos.z as f64 + 0.5 - eye.z];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    };
    // How far away, and the which of `lights`.
    let mut near: Vec<(f64, usize)> = Vec::with_capacity(lights.len());
    for (i, l) in lights.iter().enumerate().filter(|(_, l)| l.pos.dimension == eye.dimension) {
        let d = if l.of == Some(me) { -1.0 } else { far(l) };
        if d <= reach * reach && l.of.is_none_or(|p| p == me || sees(p)) {
            near.push((d, i));
        }
    }
    if near.len() > most {
        near.select_nth_unstable_by(most, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        near.truncate(most);
        near.sort_unstable_by_key(|n| n.1);
    }
    near.into_iter().map(|(_, i)| (lights[i].pos, lights[i].level)).collect()
}

/// A lamp of a ship, where it is before any turn.
pub type Lamp = ([i32; 3], u8);

/// The lamps that stand for all of a ship's: the brightest, and none close to another. At most `most`.
pub fn lamps(mut all: Vec<Lamp>, most: usize) -> Vec<Lamp> {
    all.sort_by_key(|(at, level)| (Reverse(*level), *at));
    let mut apart = 2;
    loop {
        let mut out: Vec<Lamp> = Vec::new();
        for l in &all {
            if out.len() <= most && out.iter().all(|o| (0..3).map(|a| (o.0[a] - l.0[a]).abs()).sum::<i32>() > apart) {
                out.push(*l);
            }
        }
        if out.len() <= most {
            return out;
        }
        apart += 2;
    }
}

/// Where a point of something that is turned round `at` is.
pub fn turned(at: &Location, t: &Turn, p: [i32; 3]) -> Vec3 {
    let v = p.map(f64::from);
    let q = [t.x, t.y, t.z];
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let u = cross(q, v).map(|c| c * 2.0);
    let w = cross(q, u);
    let r: [f64; 3] = std::array::from_fn(|i| v[i] + t.w * u[i] + w[i]);
    Vec3 { x: at.x + r[0], y: at.y + r[1], z: at.z + r[2] }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(x: i32, level: u8) -> Light {
        Light { pos: BlockPos::new(x, 64, 0), level, of: None }
    }

    fn eye(x: f64) -> Location {
        Location { dimension: Dimension::Overworld, x, y: 64.0, z: 0.0, yaw: 0.0, pitch: 0.0 }
    }

    #[test]
    fn a_heap_is_one_light() {
        let heap = vec![light(0, 14), light(0, 9), light(1, 13), light(2, 13), light(9, 3)];
        assert_eq!(thin(heap), [light(0, 14), light(2, 13), light(9, 3)]);
        // Not beside somebody who may be hidden from the one who looks.
        let of = Light { of: Some(7), ..light(0, 14) };
        assert_eq!(thin(vec![of, light(1, 9)]).len(), 2);
        assert_eq!(thin(vec![Light { level: 9, ..of }, light(1, 14)]), [light(1, 14)]);
        // Another dimension is another place.
        let there = Light { pos: BlockPos { dimension: Dimension::Nether, ..light(1, 5).pos }, ..light(1, 5) };
        assert_eq!(thin(vec![light(0, 14), there]).len(), 2);
    }

    #[test]
    fn the_nearest_come_first_and_hidden_players_stay_hidden() {
        let mut all: Vec<Light> = (0..10).map(|x| light(x * 5, 10)).collect();
        all.push(Light { of: Some(1), ..light(-1, 14) });
        all.push(Light { of: Some(2), ..light(-3, 14) });
        let all = thin(all);
        let xs = |most, reach, sees: bool| for_player(&all, 1, &eye(20.0), reach, most, |_| sees).iter().map(|(p, _)| p.x).collect::<Vec<_>>();
        assert_eq!(xs(3, 48.0, true), [-1, 15, 20]);
        assert_eq!(xs(50, 6.0, true), [-1, 15, 20, 25]);
        assert_eq!(xs(50, 48.0, true).len(), 12);
        assert_eq!(xs(50, 48.0, false).len(), 11);
        assert!(for_player(&all, 3, &Location { dimension: Dimension::Nether, ..eye(20.0) }, 48.0, 9, |_| true).is_empty());
    }

    #[test]
    fn a_ship_shows_a_few_of_many_lamps() {
        let hull: Vec<Lamp> = (0..60).map(|x| ([x, 0, 0], if x == 30 { 15 } else { 10 })).collect();
        let few = lamps(hull, 8);
        assert!(few.len() <= 8 && few.len() >= 4 && few[0] == ([30, 0, 0], 15), "{few:?}");
        assert_eq!(lamps(vec![([0, 0, 0], 9), ([9, 0, 0], 9)], 8).len(), 2);
    }

    #[test]
    fn a_ship_turns_its_lamps() {
        // A quarter turn round the upright axis: anticlockwise from above, so east goes north.
        let half = std::f64::consts::FRAC_PI_4;
        let t = Turn { x: 0.0, y: half.sin(), z: 0.0, w: half.cos() };
        let p = turned(&eye(10.0), &t, [2, 1, 0]);
        assert!((p.x - 10.0).abs() < 1e-9 && (p.y - 65.0).abs() < 1e-9 && (p.z + 2.0).abs() < 1e-9, "{p:?}");
    }
}
