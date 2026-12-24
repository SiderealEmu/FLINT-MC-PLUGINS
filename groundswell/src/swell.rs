//! How high the sea is where and when. It is a sum of swells, each running its own way at its own
//! speed, longer ones faster, as on a real sea: where their crests meet a wave builds up, and as
//! they part it sinks again.

/// One swell: blocks from crest to crest, degrees off the east it runs to, how strong it is, and
/// where it begins.
const SWELLS: [(f64, f64, f64, f64); 8] = [
    (64.0, 4.0, 1.0, 0.0),
    (49.0, -9.0, 0.95, 1.7),
    (40.0, 12.0, 0.75, 4.1),
    (33.0, -16.0, 0.5, 2.9),
    (27.0, 8.0, 0.35, 5.3),
    // Across, and some that come back: these make crests rise and fall on the spot.
    (60.0, 97.0, 0.5, 0.6),
    (42.0, -84.0, 0.35, 3.3),
    (55.0, 176.0, 0.55, 2.2),
];

/// What pulls on the water, in blocks and ticks: a real sea is about twice as quick.
const PULL: f64 = 0.015;

struct Swell {
    kx: f64,
    kz: f64,
    pace: f64,
    strong: f64,
    begin: f64,
}

/// The sea at one moment.
pub struct Moment {
    /// Each swell, where it is by now.
    now: [(f64, f64, f64, f64); SWELLS.len()],
}

fn swells() -> impl Iterator<Item = Swell> {
    SWELLS.iter().map(|&(long, turn, strong, begin)| {
        let k = std::f64::consts::TAU / long;
        let (s, c) = turn.to_radians().sin_cos();
        Swell { kx: k * c, kz: k * s, pace: (PULL * k).sqrt(), strong, begin }
    })
}

impl Moment {
    pub fn at(tick: f64) -> Moment {
        let mut all = swells().map(|s| (s.kx, s.kz, (s.begin - s.pace * tick) % std::f64::consts::TAU, s.strong));
        Moment { now: std::array::from_fn(|_| all.next().unwrap_or_default()) }
    }

    /// From about 0 in the deepest trough to about 1 on the highest crest.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let sum: f64 = self.now.iter().map(|(kx, kz, begin, strong)| strong * (kx * x + kz * z + begin).cos()).sum();
        // Many together make it hardly higher than a few. Crests are sharper than troughs.
        let t = 0.5 + 0.5 * (sum / 2.2).tanh();
        0.03 + 0.97 * t.powf(1.2)
    }
}

/// How a flat tile lies that joins its neighbours: the height of its middle, and by how much it
/// rises to the east and to the south for each block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lie {
    pub up: f64,
    pub east: f64,
    pub south: f64,
}

impl Lie {
    /// From the heights of its corners: north-west, north-east, south-west, south-east.
    pub fn of([nw, ne, sw, se]: [f64; 4], wide: f64) -> Lie {
        Lie { up: (nw + ne + sw + se) / 4.0, east: (ne + se - nw - sw) / 2.0 / wide, south: (sw + se - nw - ne) / 2.0 / wide }
    }

    /// The turn as a quaternion (x, y, z, w), and how much longer it has to be drawn from west to
    /// east and from north to south to cover the same ground.
    pub fn tilt(&self) -> ([f64; 4], f64, f64) {
        // Down toward the north is a turn about x, up toward the east one about z.
        let (sx, cx) = (-self.south.atan() / 2.0).sin_cos();
        let (sz, cz) = (self.east.atan() / 2.0).sin_cos();
        ([sx * cz, -sx * sz, cx * sz, cx * cz], self.east.hypot(1.0), self.south.hypot(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heights(tick: f64) -> Vec<f64> {
        let m = Moment::at(tick);
        (0..400).map(|i| m.height((i % 20) as f64 * 17.0, (i / 20) as f64 * 23.0)).collect()
    }

    #[test]
    fn it_is_high_and_low_at_every_moment() {
        for tick in [0.0, 1234.0, 5e6] {
            let h = heights(tick);
            let (low, high) = h.iter().fold((9.0f64, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
            assert!((0.03..0.2).contains(&low) && (0.85..1.0).contains(&high), "{low} {high}");
        }
    }

    #[test]
    fn a_wave_does_not_keep_its_height() {
        // Goes along with a crest, and looks how high it is.
        let (mut x, mut z) = (0.0, 0.0);
        let mut seen = Vec::new();
        for tick in 0..1200 {
            let m = Moment::at(tick as f64);
            for _ in 0..4 {
                let (dx, dz) = (m.height(x + 0.1, z) - m.height(x - 0.1, z), m.height(x, z + 0.1) - m.height(x, z - 0.1));
                (x, z) = (x + dx * 20.0, z + dz * 20.0);
            }
            seen.push(m.height(x, z));
        }
        let (low, high) = seen[60..].iter().fold((9.0f64, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(high - low > 0.25, "{low} {high}");
        assert!(x > 60.0, "and it runs east: {x}");
    }

    #[test]
    fn every_place_goes_up_and_down() {
        for i in 0..50 {
            let h: Vec<f64> = (0..1200).step_by(10).map(|t| Moment::at(t as f64).height(i as f64 * 31.0, i as f64 * 13.0)).collect();
            let (low, high) = h.iter().fold((9.0f64, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
            assert!(high - low > 0.3, "{i}: {low} {high}");
        }
    }

    #[test]
    fn a_tile_reaches_its_corners() {
        // A level slope: the turned and stretched tile ends where the corners are.
        let lie = Lie::of([1.0, 3.0, 2.0, 4.0], 8.0);
        assert_eq!((lie.up, lie.east, lie.south), (2.5, 0.25, 0.125));
        let ([x, y, z, w], sx, sz) = lie.tilt();
        let turn = |v: [f64; 3]| {
            let t = [2.0 * (y * v[2] - z * v[1]), 2.0 * (z * v[0] - x * v[2]), 2.0 * (x * v[1] - y * v[0])];
            [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]
        };
        for (a, b, h) in [(-4.0, -4.0, 1.0), (4.0, -4.0, 3.0), (-4.0, 4.0, 2.0), (4.0, 4.0, 4.0)] {
            let p = turn([a * sx, 0.0, b * sz]);
            assert!((p[0] - a).abs() < 0.2 && (p[2] - b).abs() < 0.2 && (p[1] + 2.5 - h).abs() < 0.06, "{p:?}");
        }
    }

    /// The gap between tiles, as each is flat and four corners are not.
    #[test]
    fn tiles_join_closely() {
        for (wide, most) in [(8.0, 0.2), (16.0, 0.8)] {
            let m = Moment::at(777.0);
            let mut gap = 0.0f64;
            for i in 0..400 {
                let (x, z) = ((i % 20) as f64 * wide, (i / 20) as f64 * wide);
                let h = |a: f64, b: f64| 4.0 * m.height(x + a, z + b);
                gap = gap.max((h(0.0, 0.0) - h(wide, 0.0) - h(0.0, wide) + h(wide, wide)).abs() / 4.0);
            }
            assert!(gap < most, "{wide}: {gap}");
        }
    }
}
