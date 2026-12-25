//! How high the sea is where and when. It is a sum of swells, each running its own way at its own
//! speed, longer ones faster, as on a real sea: where their crests meet a wave builds up, and as
//! they part it sinks again.

use std::sync::LazyLock;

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

/// What pulls on the water, in blocks and ticks: a real sea is about three times as quick.
const PULL: f64 = 0.007;

/// So strong together they come near to the highest there is.
const FULL: f64 = 2.2;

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
    /// The same as a cosine and a sine, as strong as it is.
    turned: Turns,
}

/// A cosine and a sine for each swell.
type Turns = [(f32, f32); SWELLS.len()];

/// Where each swell is at the corner of a chunk when time begins. That never changes.
pub struct Spot(Turns);

impl Spot {
    pub fn new(x: i32, z: i32) -> Spot {
        let mut all = swells().map(|s| (s.kx * x as f64 + s.kz * z as f64).sin_cos());
        Spot(std::array::from_fn(|_| all.next().map_or((1.0, 0.0), |(s, c)| (c as f32, s as f32))))
    }
}

/// Blocks between the places of a grid, and how many are along its side: a chunk with its edges.
pub const STEP: i32 = 4;
pub const GRID: usize = 5;

/// The heights that the strengths of all swells together come to, from `-MOST` to `MOST`.
static HEIGHTS: LazyLock<Vec<f32>> = LazyLock::new(|| (0..=2 * MOST * FINE).map(|i| rise((i as f64 / FINE as f64) - MOST as f64) as f32).collect());
/// The cosine and the sine of each swell at every place of a grid, counted from its corner.
static WAYS: LazyLock<Vec<[[f32; GRID * GRID]; 2]>> = LazyLock::new(|| {
    let at = |s: &Swell, i: usize| s.kx * ((i % GRID) as i32 * STEP) as f64 + s.kz * ((i / GRID) as i32 * STEP) as f64;
    swells().map(|s| [std::array::from_fn(|i| at(&s, i).cos() as f32), std::array::from_fn(|i| at(&s, i).sin() as f32)]).collect()
});
const MOST: usize = 5;
const FINE: usize = 64;

/// How high the sea is where the swells together are so strong. Many together make it hardly
/// higher than a few. Crests are sharper than troughs.
fn rise(sum: f64) -> f64 {
    0.03 + 0.97 * (0.5 + 0.5 * (sum / FULL).tanh()).powf(1.2)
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
        let now: [_; SWELLS.len()] = std::array::from_fn(|_| all.next().unwrap_or_default());
        let turned = now.map(|(_, _, begin, strong)| ((begin.cos() * strong) as f32, (begin.sin() * strong) as f32));
        Moment { now, turned }
    }

    /// The heights of a chunk at every fourth block and at its far edges, by x and then z from its
    /// corner. (Much quicker than one by one: there is no sine to work out.)
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn grid(&self, spot: &Spot) -> [f32; GRID * GRID] {
        let mut sums = [0.0f32; GRID * GRID];
        for ((now, spot), [cos, sin]) in self.turned.iter().zip(&spot.0).zip(&**WAYS) {
            let (c, s) = (now.0 * spot.0 - now.1 * spot.1, now.0 * spot.1 + now.1 * spot.0);
            for i in 0..GRID * GRID {
                sums[i] += c * cos[i] - s * sin[i];
            }
        }
        let heights = &**HEIGHTS;
        sums.map(|sum| {
            let at = ((sum + MOST as f32) * FINE as f32).clamp(0.0, (2 * MOST * FINE) as f32 - 0.01);
            let i = at as usize;
            heights[i] + (heights[i + 1] - heights[i]) * (at - i as f32)
        })
    }

    /// From about 0 in the deepest trough to about 1 on the highest crest.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        self.slope(x, z).0
    }

    /// The height, and by how much it rises to the east and to the south for each block.
    pub fn slope(&self, x: f64, z: f64) -> (f64, f64, f64) {
        let (mut sum, mut east, mut south) = (0.0, 0.0, 0.0);
        for (kx, kz, begin, strong) in &self.now {
            let (s, c) = (kx * x + kz * z + begin).sin_cos();
            sum += strong * c;
            east -= strong * kx * s;
            south -= strong * kz * s;
        }
        let flat = (sum / FULL).tanh();
        let t = 0.5 + 0.5 * flat;
        let steep = 0.97 * 1.2 * t.powf(0.2) * 0.5 * (1.0 - flat * flat) / FULL;
        (rise(sum), east * steep, south * steep)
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
    fn the_slope_is_that_of_the_height() {
        let m = Moment::at(500.0);
        for (x, z) in [(3.0, 8.0), (90.0, -41.0), (-300.0, 12.0)] {
            let (_, east, south) = m.slope(x, z);
            assert!((east - (m.height(x + 0.01, z) - m.height(x - 0.01, z)) / 0.02).abs() < 1e-6);
            assert!((south - (m.height(x, z + 0.01) - m.height(x, z - 0.01)) / 0.02).abs() < 1e-6);
        }
    }

    #[test]
    fn a_grid_has_the_same_heights() {
        let m = Moment::at(123_456.0);
        for (x, z) in [(0, 0), (-1744, 1760), (90_000, -16)] {
            for (i, h) in m.grid(&Spot::new(x, z)).into_iter().enumerate() {
                let (i, j) = (i % GRID, i / GRID);
                let one = m.height((x + i as i32 * STEP) as f64, (z + j as i32 * STEP) as f64);
                assert!((h as f64 - one).abs() < 1e-3, "{x} {z} {i} {j}: {h} {one}");
            }
        }
    }

    #[test]
    fn every_place_goes_up_and_down() {
        for i in 0..50 {
            let h: Vec<f64> = (0..1200).step_by(10).map(|t| Moment::at(t as f64).height(i as f64 * 31.0, i as f64 * 13.0)).collect();
            let (low, high) = h.iter().fold((9.0f64, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
            assert!(high - low > 0.3, "{i}: {low} {high}");
        }
    }
}
