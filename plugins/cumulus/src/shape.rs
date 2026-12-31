//! What clouds look like: heaps of round puffs on a flat underside, cut into cubes, and the cubes
//! put together to as few boxes as possible.

use std::fmt::Write;

/// A model spans three blocks at most, 48 of its units, and one unit is one cube of a cloud.
pub const WIDEST: usize = 48;
/// Cubes from a model's lowest place it uses (its y 0) to its top.
pub const TALLEST: usize = 32;
/// Boxes Flint takes for one model.
pub const MOST_BOXES: usize = 256;

/// How far from its entity a cloud is drawn at most, in blocks: a Flint that knows of this keeps Bedrock
/// from leaving out a cloud whose entity is off the screen.
const REACH: u32 = 1024;

/// A kind of cloud: how many cubes wide, high and deep, and how many puffs it is heaped of.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub name: &'static str,
    pub size: [usize; 3],
    pub puffs: usize,
    seed: u32,
}

/// Fair weather's, from small to large, then the storm's towers, then what covers the whole sky.
pub const KINDS: [Kind; 10] = [
    Kind { name: "wisp", size: [16, 3, 11], puffs: 4, seed: 11 },
    Kind { name: "tuft", size: [20, 6, 15], puffs: 6, seed: 23 },
    Kind { name: "puff", size: [26, 8, 19], puffs: 9, seed: 35 },
    Kind { name: "heap", size: [32, 10, 24], puffs: 12, seed: 47 },
    Kind { name: "bank", size: [42, 9, 26], puffs: 16, seed: 59 },
    Kind { name: "mound", size: [36, 14, 30], puffs: 14, seed: 61 },
    Kind { name: "tower", size: [40, 26, 36], puffs: 18, seed: 73 },
    Kind { name: "anvil", size: [48, 32, 44], puffs: 18, seed: 89 },
    Kind { name: "sheet", size: [48, 8, 48], puffs: 0, seed: 97 },
    Kind { name: FLOOR, size: [48, 8, 48], puffs: 0, seed: 113 },
];
/// How many of `KINDS` are fair weather's.
pub const FAIR: usize = 6;
/// The first of the two that cover the sky. The other one has a flat top, `FLOOR_TOP` cubes up, for a tower to stand on.
pub const SHEETS: usize = 8;
const FLOOR: &str = "floor";
pub const FLOOR_TOP: f64 = 5.0;

/// A number in 0..1 that looks like chance, the same every time for the same things.
pub fn chance(seed: u32, a: i32, b: i32) -> f64 {
    let mut n = seed ^ (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77).rotate_left(13);
    for _ in 0..2 {
        n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
        n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    }
    (n ^ (n >> 15)) as f64 / 4294967296.0
}

/// The cubes of a cloud.
pub struct Cubes {
    pub size: [usize; 3],
    full: Vec<bool>,
}

impl Cubes {
    fn at(&self, [x, y, z]: [usize; 3]) -> usize {
        (y * self.size[2] + z) * self.size[0] + x
    }
    pub fn has(&self, p: [i32; 3]) -> bool {
        let inside = (0..3).all(|i| p[i] >= 0 && (p[i] as usize) < self.size[i]);
        inside && self.full[self.at(p.map(|v| v as usize))]
    }
    pub fn count(&self) -> usize {
        self.full.iter().filter(|f| **f).count()
    }
}

/// A square piece of a closed cover, which fits its neighbours without a gap: a layer two cubes thick, with round
/// heaps that hang from it and, but for the one towers stand on, others that rise from it.
fn sheet(k: &Kind) -> Cubes {
    let [w, h, d] = k.size;
    let mut c = Cubes { size: k.size, full: vec![false; w * h * d] };
    let pick = |n: usize, what: i32| chance(k.seed, n as i32, what);
    // (Middle, radius and height of the heaps on one side, all of them inside the piece.)
    let heaps = |side: i32| -> Vec<[f64; 4]> {
        (0..16)
            .map(|n| {
                let r = 4.5 + 4.0 * pick(n, side);
                let at = |of: usize, what: i32| ((of as f64 + 0.15 + 0.7 * pick(n, side + what)) * w as f64 / 4.0).clamp(r, w as f64 - r);
                [at(n % 4, 1), at(n / 4, 2), r, 1.6 + 2.2 * pick(n, side + 3)]
            })
            .collect()
    };
    let (below, above) = (heaps(10), heaps(20));
    let high = |all: &[[f64; 4]], x: usize, z: usize| {
        // (In steps of two cubes, so that it stays few boxes.)
        let [x, z] = [x, z].map(|v| (v / 2) as f64 * 2.0 + 1.0);
        let one = |[a, b, r, tall]: &[f64; 4]| tall * (1.0 - ((x - a).powi(2) + (z - b).powi(2)) / (r * r)).max(0.0).sqrt();
        (all.iter().map(one).fold(0.0, f64::max).round() as usize).min(3)
    };
    for z in 0..d {
        for x in 0..w {
            let up = if k.name == FLOOR { 0 } else { high(&above, x, z) };
            for y in 3 - high(&below, x, z)..5 + up {
                let i = c.at([x, y, z]);
                c.full[i] = true;
            }
        }
    }
    c
}

pub fn cubes(k: &Kind) -> Cubes {
    if k.puffs == 0 {
        return sheet(k);
    }
    let [w, h, d] = k.size.map(|v| v as f64);
    let pick = |n: usize, what: i32| chance(k.seed, n as i32, what);
    // (Middle and radii.)
    let mut puffs: Vec<([f64; 3], [f64; 3])> = Vec::new();
    for n in 0..k.puffs {
        // The first ones make the middle, and the further out the smaller.
        let out = (n as f64 / k.puffs as f64).sqrt() * 0.78;
        let turn = n as f64 * 2.4 + pick(n, 1);
        let (x, z) = (w / 2.0 * (1.0 + out * turn.cos()), d / 2.0 * (1.0 + out * turn.sin()));
        let r = (w.min(d) / 2.0) * (0.62 - 0.32 * out) * (0.8 + 0.4 * pick(n, 2));
        let up = h * (1.0 - 0.75 * out) * (0.72 + 0.28 * pick(n, 3));
        puffs.push(([x, up * 0.18, z], [r, up * 0.82, r]));
    }
    if k.name == "tower" || k.name == "anvil" {
        // It grows upwards in heaps, each beside the one below.
        for n in 0..7 {
            let y = h * (0.2 + 0.1 * n as f64);
            let r = w.min(d) * (0.27 - 0.013 * n as f64);
            let (x, z) = (w * (0.42 + 0.16 * pick(n, 4)), d * (0.42 + 0.16 * pick(n, 5)));
            puffs.push(([x, y, z], [r, h * 0.17, r]));
        }
    }
    if k.name == "anvil" {
        puffs.push(([w * 0.5, h * 0.9, d * 0.5], [w * 0.5, h * 0.09, d * 0.48]));
    }
    let mut c = Cubes { size: k.size, full: vec![false; k.size.iter().product()] };
    for y in 0..k.size[1] {
        for z in 0..k.size[2] {
            for x in 0..k.size[0] {
                // (The storm's are so large that they are cut twice as coarsely.)
                let grain = if h > 20.0 { 2 } else { 1 };
                let cell = [x, y, z].map(|v| v / grain);
                let p = cell.map(|v| (v as f64 + 0.5) * grain as f64);
                let deep = |(m, r): &([f64; 3], [f64; 3])| 1.0 - (0..3).map(|i| ((p[i] - m[i]) / r[i]).powi(2)).sum::<f64>();
                let most = puffs.iter().map(deep).fold(f64::MIN, f64::max);
                // Uneven in lumps of two, so that it stays few boxes.
                let [a, b, e] = cell.map(|v| (v / 2) as i32);
                let lump = chance(k.seed, a + b * 97, e) - 0.5;
                let i = c.at([x, y, z]);
                c.full[i] = most + lump * 0.22 > 0.0;
            }
        }
    }
    c
}

/// The cloud as boxes, `from` and `to` in cubes: always the largest one that is left.
pub fn boxes(c: &Cubes) -> Vec<[[usize; 3]; 2]> {
    let mut left = Cubes { size: c.size, full: c.full.clone() };
    let mut out = Vec::new();
    let [w, h, d] = c.size;
    loop {
        let mut best: Option<(usize, [[usize; 3]; 2])> = None;
        for y in 0..h {
            for z in 0..d {
                for x in 0..w {
                    let here = |x: usize, y: usize, z: usize| left.full[left.at([x, y, z])];
                    // (A larger one begins further west or north.)
                    if !here(x, y, z) || (x > 0 && here(x - 1, y, z) && z > 0 && here(x, y, z - 1)) {
                        continue;
                    }
                    let mut wide = w - x;
                    for z2 in z..d {
                        let run = (x..x + wide).take_while(|&x2| here(x2, y, z2)).count();
                        if run == 0 {
                            break;
                        }
                        wide = run;
                        let floor = |y2: usize| (z..=z2).all(|z3| (x..x + wide).all(|x2| here(x2, y2, z3)));
                        let tall = if best.is_some_and(|(b, _)| wide * (d - z) * (h - y) <= b) { 1 } else { 1 + (y + 1..h).take_while(|&y2| floor(y2)).count() };
                        let size = wide * tall * (z2 - z + 1);
                        if best.is_none_or(|(b, _)| size > b) {
                            best = Some((size, [[x, y, z], [x + wide, y + tall, z2 + 1]]));
                        }
                    }
                }
            }
        }
        let Some((_, b)) = best else { return out };
        for y in b[0][1]..b[1][1] {
            for z in b[0][2]..b[1][2] {
                for x in b[0][0]..b[1][0] {
                    let i = left.at([x, y, z]);
                    left.full[i] = false;
                }
            }
        }
        out.push(b);
    }
}

/// As many boxes as a model takes, without the cubes that are left over.
fn enough(c: &mut Cubes) -> Vec<[[usize; 3]; 2]> {
    let mut b = boxes(c);
    for [from, to] in b.drain(MOST_BOXES.min(b.len())..) {
        for (y, z) in (from[1]..to[1]).flat_map(|y| (from[2]..to[2]).map(move |z| (y, z))) {
            let row = c.at([from[0], y, z])..c.at([to[0] - 1, y, z]) + 1;
            c.full[row].fill(false);
        }
    }
    b
}

/// The cloud as a Java block model. It stands on the model's y 0, its middle over the model's. The
/// picture (`#cloud`) runs from the underside's colour at its foot to the top's.
pub fn model(k: &Kind) -> String {
    let mut c = cubes(k);
    let parts = enough(&mut c);
    let shift = [8 - (k.size[0] / 2) as i32, 0, 8 - (k.size[2] / 2) as i32];
    let mut out = format!("{{\"flint:reach\":{REACH},\"elements\":[");
    for [from, to] in parts {
        let [f, t] = [from, to].map(|p| p.map(|v| v as i32));
        // Where in the picture a height is.
        let v = |y: i32| 16.0 - 16.0 * y as f32 / k.size[1] as f32;
        let side = format!("[0,{},16,{}]", v(t[1]), v(f[1]));
        let flat = |y: i32| format!("[0,{},16,{}]", v(y), (v(y) + 0.25).min(16.0));
        // A face nobody can see, as the cloud goes on behind all of it, is left out.
        let open = |axis: usize, at: i32| {
            let [a, b] = [(axis + 1) % 3, (axis + 2) % 3];
            (f[a]..t[a]).any(|i| {
                (f[b]..t[b]).any(|j| {
                    let mut p = [0; 3];
                    (p[axis], p[a], p[b]) = (at, i, j);
                    !c.has(p)
                })
            })
        };
        let faces = [
            ("west", open(0, f[0] - 1), side.clone()),
            ("east", open(0, t[0]), side.clone()),
            ("down", open(1, f[1] - 1), flat(f[1])),
            ("up", open(1, t[1]), flat(t[1])),
            ("north", open(2, f[2] - 1), side.clone()),
            ("south", open(2, t[2]), side),
        ];
        let faces: Vec<String> = faces.iter().filter(|(_, open, _)| *open).map(|(name, _, uv)| format!("\"{name}\":{{\"uv\":{uv},\"texture\":\"#cloud\"}}")).collect();
        // (Deep inside. The Java game takes no box without a face.)
        if faces.is_empty() {
            continue;
        }
        let p = |p: [i32; 3]| format!("[{},{},{}]", p[0] + shift[0], p[1] + shift[1], p[2] + shift[2]);
        let _ = write!(out, "{}{{\"from\":{},\"to\":{},\"faces\":{{{}}}}}", if out.ends_with('[') { "" } else { "," }, p(f), p(t), faces.join(","));
    }
    out + "]}"
}

/// A picture of 16 by 16 that goes from one colour at its foot to another at its top, as a PNG.
pub fn picture(foot: [u8; 3], top: [u8; 3]) -> Vec<u8> {
    let mut rows = Vec::new();
    for y in 0..16 {
        // (Most of a cloud is as bright as its top, only the lowest part lies in its own shade.)
        let up = (1.0 - (y as f64 / 15.0)).powf(0.6);
        let colour: [u8; 3] = std::array::from_fn(|i| (foot[i] as f64 + (top[i] as f64 - foot[i] as f64) * up).round() as u8);
        rows.push(0);
        rows.extend((0..16).flat_map(|_| colour));
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &[0, 0, 0, 16, 0, 0, 0, 16, 8, 2, 0, 0, 0]);
    chunk(&mut out, b"IDAT", &stored(&rows));
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The picture the game takes its own clouds from, with nothing in it.
pub fn no_clouds() -> Vec<u8> {
    let side = 256usize;
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &[0, 0, 1, 0, 0, 0, 1, 0, 8, 6, 0, 0, 0]);
    chunk(&mut out, b"IDAT", &stored(&vec![0; side * (side * 4 + 1)]));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let from = out.len();
    out.extend(kind);
    out.extend(data);
    let mut crc = !0u32;
    for b in &out[from..] {
        crc ^= *b as u32;
        for _ in 0..8 {
            crc = crc >> 1 ^ if crc & 1 == 1 { 0xEDB8_8320 } else { 0 };
        }
    }
    out.extend((!crc).to_be_bytes());
}

/// Bytes as a zlib stream that packs nothing (the server's pack does).
fn stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let blocks = data.chunks(65535);
    let last = blocks.len() - 1;
    for (n, b) in blocks.enumerate() {
        out.push((n == last) as u8);
        out.extend((b.len() as u16).to_le_bytes());
        out.extend((!(b.len() as u16)).to_le_bytes());
        out.extend(b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for v in data {
        a = (a + *v as u32) % 65521;
        b = (b + a) % 65521;
    }
    out.extend((b << 16 | a).to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clouds_fit_into_a_model() {
        for k in &KINDS {
            assert!(k.size[0] <= WIDEST && k.size[2] <= WIDEST && k.size[1] <= TALLEST, "{}", k.name);
            let mut c = cubes(k);
            let all = boxes(&c);
            let (n, size) = (all.len(), |b: &[[usize; 3]; 2]| (0..3).map(|i| b[1][i] - b[0][i]).product::<usize>());
            assert_eq!(all.iter().map(size).sum::<usize>(), c.count(), "{}: the boxes are the cloud", k.name);
            let lost = c.count() - enough(&mut c).iter().map(size).sum::<usize>();
            println!("{:6} {:5} cubes, {n:3} boxes, {lost} cubes left out, {} bytes", k.name, c.count(), model(k).len());
            assert!(lost * 50 <= c.count() + lost, "{}: {lost} of {} cubes are left out", k.name, c.count());
        }
    }
}
