//! How large each item is on the ground, how it lies there, and how a stack is piled up.
//! The numbers are the game's own, in blocks (`tools/gen_item_shapes.py`).

use std::collections::HashMap;
use std::sync::OnceLock;

/// As an item display draws the item in its `ground` way: where its middle is, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub middle: [f32; 3],
    pub size: [f32; 3],
}

const FLAT: Shape = Shape { middle: [0.0, 0.125, 0.0], size: [0.5, 0.5, 0.03125] };
const CUBE: Shape = Shape { middle: [0.0, 0.1875, 0.0], size: [0.25, 0.25, 0.25] };

/// How an item is laid down: turned (a quaternion) about its middle, which then is `up` over
/// what it lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub turn: [f32; 4],
    /// Moves the item's middle to the display's own place.
    pub shift: [f32; 3],
    /// Half its height, lying.
    pub up: f32,
    /// How far it reaches from its middle along the ground.
    pub wide: f32,
}

fn known() -> &'static HashMap<&'static str, Shape> {
    static T: OnceLock<HashMap<&'static str, Shape>> = OnceLock::new();
    T.get_or_init(|| {
        let mut all = HashMap::new();
        for line in include_str!("../data/shapes.txt").lines() {
            let Some((numbers, names)) = line.split_once(" | ") else { continue };
            let n: Vec<f32> = numbers.split(' ').filter_map(|v| v.parse::<f32>().ok()).map(|v| v / 16.0).collect();
            let &[a, b, c, x, y, z] = &n[..] else { continue };
            for name in names.split(' ') {
                all.insert(name, Shape { middle: [a, b, c], size: [x, y, z] });
            }
        }
        all
    })
}

/// The shape of an item. `is_block` is asked for a plugin's items only.
pub fn of(id: &str, is_block: impl FnOnce() -> bool) -> Shape {
    match id.strip_prefix("minecraft:") {
        Some(name) => known().get(name.split('#').next().unwrap_or(name)).copied().unwrap_or(FLAT),
        None if is_block() => CUBE,
        None => FLAT,
    }
}

fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [x, y, z, w] = q;
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross([x, y, z], v).map(|c| 2.0 * c);
    let u = cross([x, y, z], t);
    [0, 1, 2].map(|i| v[i] + w * t[i] + u[i])
}

impl Shape {
    /// Things that are thin lie on their flat side; everything else stands as it is placed.
    pub fn lying(&self) -> Lying {
        const H: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let [x, y, z] = self.size;
        let thin = x.min(z);
        let (turn, up, wide) = if thin > y * 0.45 {
            ([0.0, 0.0, 0.0, 1.0], y / 2.0, x.max(z) / 2.0)
        } else if z <= x {
            ([H, 0.0, 0.0, H], z / 2.0, x.max(y) / 2.0)
        } else {
            ([0.0, 0.0, H, H], x / 2.0, y.max(z) / 2.0)
        };
        Lying { turn, shift: turned(turn, self.middle).map(|c| -c), up, wide }
    }
}

/// How many pieces a stack is drawn as (as the plain game does it, but `most` at the most).
pub fn pieces(count: u32, most: usize) -> usize {
    (match count {
        0 | 1 => 1,
        2..=16 => 2,
        17..=32 => 3,
        33..=48 => 4,
        _ => 5,
    })
    .min(most)
}

/// Where piece `i` of `n` lies: (sideways, up from the ground to its middle, sideways) before
/// the pile is turned, and its own turn in degrees.
pub fn piled(i: usize, n: usize, l: &Lying) -> ([f32; 3], f32) {
    if n <= 1 {
        return ([0.0, l.up, 0.0], 0.0);
    }
    if l.up < 0.05 {
        // Flat things: on top of one another, not neatly.
        const AT: [([f32; 2], f32); 5] = [([-0.35, -0.2], 0.0), ([0.3, 0.1], 55.0), ([-0.05, 0.35], -40.0), ([0.2, -0.35], 110.0), ([-0.3, 0.25], 160.0)];
        let ([x, z], turn) = AT[i % 5];
        return ([x * l.wide, l.up * (1.0 + 2.05 * i as f32), z * l.wide], turn);
    }
    // Others: up to three beside each other, the rest on top.
    let below = if n <= 3 { 2 } else { 3 };
    const BESIDE: [([f32; 2], f32); 3] = [([-1.12, -0.25], 8.0), ([1.12, 0.2], -14.0), ([-0.1, 1.95], 24.0)];
    if i < below {
        let ([x, z], turn) = BESIDE[i];
        ([x * l.wide, l.up, z * l.wide], turn)
    } else {
        const ABOVE: [([f32; 2], f32); 2] = [([0.0, 0.0], 35.0), ([-0.4, 1.7], -20.0)];
        let ([x, z], turn) = ABOVE[(i - below) % 2];
        ([x * l.wide, l.up * 3.0, z * l.wide], turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lying(id: &str) -> Lying {
        of(id, || false).lying()
    }

    #[test]
    fn flat_things_lie_and_blocks_stand() {
        // A picture: a thirty-second of a block thick.
        assert!((lying("minecraft:iron_sword").up - 0.015625).abs() < 1e-6);
        assert!((lying("minecraft:stone").up - 0.125).abs() < 1e-6);
        assert!((lying("minecraft:stone_slab").up - 0.0625).abs() < 1e-6);
        assert!(lying("minecraft:white_carpet").up < 0.01);
        assert_eq!(lying("minecraft:anvil").turn, [0.0, 0.0, 0.0, 1.0], "an anvil stands");
        assert_eq!(of("create:cogwheel", || true), CUBE);
        assert_eq!(of("create:wrench", || false), FLAT);
    }

    #[test]
    fn the_middle_comes_to_the_displays_place() {
        for id in ["minecraft:stone", "minecraft:feather", "minecraft:oak_fence", "minecraft:oak_stairs", "minecraft:white_banner", "minecraft:chest"] {
            let shape = of(id, || false);
            let l = shape.lying();
            let at = turned(l.turn, shape.middle);
            assert!((0..3).all(|i| (at[i] + l.shift[i]).abs() < 1e-6), "{id}");
            // Lying, it is as high as it says.
            let up = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| turned(l.turn, e)[1].abs());
            let high: f32 = (0..3).map(|i| up[i] * shape.size[i]).sum();
            assert!((high / 2.0 - l.up).abs() < 1e-5, "{id}: {high} {l:?}");
        }
    }

    #[test]
    fn piles_rest_on_the_ground_and_on_themselves() {
        for id in ["minecraft:stone", "minecraft:feather", "minecraft:oak_slab"] {
            let l = lying(id);
            for n in 1..=5 {
                let low = (0..n).map(|i| piled(i, n, &l).0[1]).fold(f32::MAX, f32::min);
                assert!((low - l.up).abs() < 1e-3, "{id} {n}: {low}");
            }
        }
        assert_eq!([1, 2, 16, 17, 40, 64].map(|c| pieces(c, 3)), [1, 2, 2, 3, 3, 3]);
        assert_eq!(pieces(64, 5), 5);
    }
}
