//! Rock formations and other shapes too special for the game's own features. They are drawn
//! here block by block and saved as structure templates, which a `template` feature then
//! puts into the land. Where a shape has no block, the land stays as it is.

use crate::json::{far_up, full};
use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;

/// The data version of the game Flint speaks (26.4.1), which templates have to name.
const DATA_VERSION: i32 = 5141;

/// The materials of a shape: the first where nothing else is said, the others mixed in.
pub type Mix = &'static [(&'static str, u32)];

#[derive(Clone, Copy)]
pub enum Shape {
    /// A round rock of about this radius.
    Boulder(i32),
    /// A pointed rock: height and radius at the foot.
    Spire(i32, i32),
    /// Several leaning points from one foot.
    Shards(i32),
    /// A natural arch: how far it spans and how high.
    Arch(i32, i32),
    /// A pillar with a wide top, in layers.
    Hoodoo(i32),
    /// A cluster of six-sided looking columns.
    Columns(i32, i32),
    /// Land that floats: its radius. The mix is soil top, soil, rock.
    Island(i32),
    /// Standing stones in a ring.
    Circle(i32),
    /// One tall standing stone, or a pile of stones.
    Cairn(i32),
    /// Terraces of pools; the mix is rim, pool floor.
    Terraces(i32),
    /// A low cone with a pit of lava.
    Vent(i32),
    /// A palm of this height: trunk, leaves.
    Palm(i32),
    /// A tree without leaves.
    Snag(i32),
    /// A hollow log to walk through: bark.
    HollowLog(i32),
    /// The stump of a giant.
    Stump(i32),
    /// The ribs of something very large.
    Ribs(i32),
    /// A pond: rim, floor, and what grows on the water.
    Pond(i32),
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: i32) -> i32 {
        (self.next() % n.max(1) as u64) as i32
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

fn hash(seed: u64, x: i32, y: i32, z: i32) -> f32 {
    let mut r = Rng(seed ^ (x as u32 as u64) ^ ((y as u32 as u64) << 21) ^ ((z as u32 as u64) << 42));
    r.next();
    r.unit()
}

/// Smooth noise, 0 to 1, that changes over `scale` blocks.
fn noise(seed: u64, x: f32, y: f32, z: f32, scale: f32) -> f32 {
    let (x, y, z) = (x / scale, y / scale, z / scale);
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy, fz) = (ease(x - xi), ease(y - yi), ease(z - zi));
    let mut sum = 0.0;
    for (dx, dy, dz) in (0..8).map(|i| (i & 1, i >> 1 & 1, i >> 2 & 1)) {
        let w = |d: i32, f: f32| if d == 1 { f } else { 1.0 - f };
        sum += w(dx, fx) * w(dy, fy) * w(dz, fz) * hash(seed, xi as i32 + dx, yi as i32 + dy, zi as i32 + dz);
    }
    sum
}

/// What is being drawn: blocks by place, y 0 being the first layer above the ground.
struct Canvas {
    blocks: BTreeMap<(i32, i32, i32), String>,
    seed: u64,
    mix: Mix,
}

impl Canvas {
    /// The mix's block for a place: each kind in patches rather than at random.
    fn rock(&self, x: i32, y: i32, z: i32) -> &'static str {
        let total: u32 = self.mix.iter().map(|m| m.1).sum();
        // The middle of the noise is far likelier than its ends; spread it out.
        let n = ((noise(self.seed ^ 77, x as f32, y as f32, z as f32, 2.6) - 0.5) * 1.7 + 0.5).clamp(0.0, 0.999);
        let mut at = (n * total as f32) as u32;
        for &(b, w) in self.mix {
            if at < w {
                return b;
            }
            at -= w;
        }
        self.mix[0].0
    }

    fn put(&mut self, x: i32, y: i32, z: i32) {
        let b = self.rock(x, y, z);
        self.set(x, y, z, b);
    }

    fn set(&mut self, x: i32, y: i32, z: i32, b: &str) {
        self.blocks.insert((x, y, z), b.to_string());
    }

    fn has(&self, x: i32, y: i32, z: i32) -> bool {
        self.blocks.contains_key(&(x, y, z))
    }

    /// A rough ball.
    fn ball(&mut self, cx: f32, cy: f32, cz: f32, r: f32, rough: f32) {
        let n = r.ceil() as i32 + 1;
        for x in cx as i32 - n..=cx as i32 + n {
            for y in cy as i32 - n..=cy as i32 + n {
                for z in cz as i32 - n..=cz as i32 + n {
                    let (dx, dy, dz) = (x as f32 - cx, y as f32 - cy, z as f32 - cz);
                    let bump = (noise(self.seed, x as f32, y as f32, z as f32, 3.0) - 0.5) * 2.0 * rough;
                    if (dx * dx + dy * dy + dz * dz).sqrt() < r + bump {
                        self.put(x, y, z);
                    }
                }
            }
        }
    }
}

/// How far below the ground each shape's foot reaches, so that none floats on a slope.
fn foot(s: Shape) -> i32 {
    match s {
        Shape::Boulder(r) => r / 2 + 2,
        Shape::Spire(_, r) => r + 3,
        Shape::Shards(_) | Shape::Hoodoo(_) => 5,
        Shape::Arch(..) => 7,
        Shape::Columns(..) => 6,
        Shape::Island(_) | Shape::Palm(_) | Shape::Snag(_) => 0,
        Shape::Circle(_) | Shape::Cairn(_) => 3,
        Shape::Terraces(_) | Shape::Vent(_) => 4,
        Shape::HollowLog(_) => 1,
        Shape::Stump(_) => 3,
        Shape::Ribs(_) => 4,
        Shape::Pond(_) => 4,
    }
}

fn draw(s: Shape, mix: Mix, seed: u64) -> Canvas {
    let mut c = Canvas { blocks: BTreeMap::new(), seed, mix };
    let mut r = Rng(seed);
    let down = -foot(s);
    match s {
        Shape::Boulder(size) => {
            let size = size as f32 * r.range(0.8, 1.15);
            c.ball(0.0, size * 0.25, 0.0, size, size * 0.35);
            for _ in 0..2 {
                let (a, d) = (r.range(0.0, 6.28), size * r.range(0.6, 1.0));
                c.ball(a.cos() * d, 0.0, a.sin() * d, size * r.range(0.4, 0.65), size * 0.25);
            }
            c.blocks.retain(|k, _| k.1 >= down);
        }
        Shape::Spire(h, rad) => {
            let h = (h as f32 * r.range(0.75, 1.2)) as i32;
            let (lean_x, lean_z) = (r.range(-0.12, 0.12), r.range(-0.12, 0.12));
            for y in down..h {
                let t = (y.max(0)) as f32 / h as f32;
                let wide = rad as f32 * (1.0 - t).powf(0.8) * (0.8 + 0.45 * noise(seed ^ 5, 0.0, y as f32, 0.0, 4.0)) + 0.4;
                slice(&mut c, y, lean_x * y as f32, lean_z * y as f32, wide, 0.9);
            }
        }
        Shape::Shards(h) => {
            for i in 0..5 {
                let a = i as f32 * 1.256 + r.range(-0.3, 0.3);
                let (len, lean) = if i == 0 { (h as f32, 0.08) } else { (h as f32 * r.range(0.35, 0.75), r.range(0.3, 0.75)) };
                for y in down..len as i32 {
                    let t = y.max(0) as f32 / len;
                    let off = 0.8 + lean * y as f32;
                    slice(&mut c, y, a.cos() * off, a.sin() * off, (1.0 - t) * h as f32 * 0.13 + 0.55, 0.15);
                }
            }
        }
        Shape::Arch(span, high) => {
            let half = span as f32 / 2.0;
            let skew = r.range(-2.5, 2.5);
            for i in 0..=160 {
                let a = std::f32::consts::PI * i as f32 / 160.0;
                let (x, y) = (a.cos() * half, a.sin().powf(0.75) * high as f32);
                let thick = 1.5 + 1.5 * (a.cos()).abs() + 0.9 * noise(seed ^ 9, x, y, 0.0, 4.0);
                c.ball(x, y, skew * a.sin(), thick, 0.8);
            }
            for side in [-half, half] {
                for y in down..=1 {
                    slice(&mut c, y, side, 0.0, 3.4, 0.9);
                }
            }
            c.blocks.retain(|k, _| k.1 >= down);
        }
        Shape::Hoodoo(h) => {
            let h = (h as f32 * r.range(0.7, 1.25)) as i32;
            for y in down..=h {
                let t = y.max(0) as f32 / h as f32;
                let mut wide = 2.1 - 1.1 * t + 0.7 * noise(seed ^ 3, 0.0, y as f32, 0.0, 2.0);
                if y > h - 3 {
                    wide = [2.3, 2.9, 2.6][(y - h + 2) as usize];
                }
                slice(&mut c, y, 0.0, 0.0, wide, 0.4);
            }
        }
        Shape::Columns(h, rad) => {
            for x in -rad..=rad {
                for z in -rad..=rad {
                    // Neighbours two by two stand equally high, which reads as columns.
                    let (gx, gz) = ((x + (z.div_euclid(2) & 1)).div_euclid(2), z.div_euclid(2));
                    let d = ((x * x + z * z) as f32).sqrt() / rad as f32;
                    if d > 1.0 {
                        continue;
                    }
                    let top = (h as f32 * (1.0 - d * d) * (0.55 + 0.6 * hash(seed, gx, 0, gz))) as i32;
                    let b = mix[(hash(seed, gx, 9, gz) * mix.len() as f32) as usize % mix.len()].0;
                    for y in down..=top {
                        c.set(x, y, z, b);
                    }
                }
            }
        }
        Shape::Island(size) => {
            let size = size as f32;
            let n = size as i32 + 2;
            for x in -n..=n {
                for z in -n..=n {
                    let d = ((x * x + z * z) as f32).sqrt() / size + (noise(seed, x as f32, 0.0, z as f32, 5.0) - 0.5) * 0.55;
                    if d >= 1.0 {
                        continue;
                    }
                    let top = ((1.0 - d) * 3.0 * noise(seed ^ 1, x as f32, 0.0, z as f32, 6.0)) as i32;
                    let deep = (size * 1.05 * (1.0 - d).powf(0.85) * (0.6 + 0.8 * noise(seed ^ 2, x as f32, 0.0, z as f32, 3.0))) as i32 + 1;
                    for y in -deep..=top {
                        let b = if y == top {
                            mix[0].0
                        } else if y > top - 3 {
                            mix[1].0
                        } else {
                            let i = 2 + (hash(seed, x / 2, y / 2, z / 2) * (mix.len() - 2) as f32) as usize;
                            mix[i.min(mix.len() - 1)].0
                        };
                        c.set(x, y, z, b);
                    }
                }
            }
        }
        Shape::Circle(rad) => {
            let n = 7 + r.below(3);
            for i in 0..n {
                let a = i as f32 / n as f32 * 6.283;
                let (x, z) = ((a.cos() * rad as f32).round() as i32, (a.sin() * rad as f32).round() as i32);
                let h = if r.below(5) == 0 { 1 } else { 3 + r.below(2) };
                for y in down..h {
                    c.put(x, y, z);
                    if a.cos().abs() > 0.7 {
                        c.put(x, y, z + 1);
                    } else {
                        c.put(x + 1, y, z);
                    }
                }
            }
            c.ball(0.0, -0.4, 0.0, 1.4, 0.2);
        }
        Shape::Cairn(h) => {
            for y in down..h {
                let wide = 1.9 * (1.0 - y.max(0) as f32 / h as f32) + 0.3;
                slice(&mut c, y, 0.0, 0.0, wide, 0.4);
            }
        }
        Shape::Terraces(size) => {
            // Rings of pools, each a step above the next.
            let steps = 3;
            for step in 0..steps {
                let rad = size as f32 * (1.0 - step as f32 * 0.3);
                let y = step;
                let n = size + 2;
                for x in -n..=n {
                    for z in -n..=n {
                        let d = ((x * x + z * z) as f32).sqrt() + (noise(seed ^ step as u64, x as f32, 0.0, z as f32, 4.0) - 0.5) * 3.2;
                        if d > rad {
                            continue;
                        }
                        for deep in (if step == 0 { down } else { 0 })..y {
                            if !c.has(x, deep, z) || deep == y - 1 {
                                c.set(x, deep, z, mix[1].0);
                            }
                        }
                        let rim = d > rad - 1.3;
                        c.set(x, y, z, if rim { mix[0].0 } else { "water[level=0]" });
                    }
                }
            }
            for y in down + 1..steps - 1 {
                c.set(0, y, 0, mix[2].0);
            }
        }
        Shape::Vent(size) => {
            let size_f = size as f32;
            let high = size_f * 0.7;
            for x in -size..=size {
                for z in -size..=size {
                    let d = ((x * x + z * z) as f32).sqrt() + (noise(seed, x as f32, 0.0, z as f32, 3.0) - 0.5) * 2.0;
                    if d > size_f {
                        continue;
                    }
                    let pit = size_f * 0.33;
                    let top = ((1.0 - (d - pit).max(0.0) / (size_f - pit)) * high) as i32;
                    for y in down..=top {
                        if d < pit {
                            // The lava stands below the rim, on a floor.
                            let level = high as i32 - 2;
                            match y {
                                y if y > level => {}
                                y if y >= level - 1 => c.set(x, y, z, "lava[level=0]"),
                                _ => c.set(x, y, z, "magma_block"),
                            }
                        } else {
                            c.put(x, y, z);
                        }
                    }
                }
            }
        }
        Shape::Palm(h) => {
            let h = h + r.below(3) - 1;
            let (a, bend) = (r.range(0.0, 6.28), r.range(0.02, 0.05));
            let at = |y: i32| ((a.cos() * bend * (y * y) as f32).round() as i32, (a.sin() * bend * (y * y) as f32).round() as i32);
            for y in -2..h {
                let (x, z) = if y < 0 { (0, 0) } else { at(y) };
                c.set(x, y, z, mix[0].0);
                if y > 0 && at(y) != at(y - 1) {
                    let (px, pz) = at(y - 1);
                    c.set(px, y, pz, mix[0].0);
                }
            }
            let (tx, tz) = at(h - 1);
            c.set(tx, h, tz, mix[1].0);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let long = if dx != 0 && dz != 0 { 2 } else { 4 };
                for i in 1..=long {
                    let y = h - (i * i) / if long == 2 { 3 } else { 6 };
                    c.set(tx + dx * i, y, tz + dz * i, mix[1].0);
                    if i == long {
                        c.set(tx + dx * i, y - 1, tz + dz * i, mix[1].0);
                    }
                }
            }
        }
        Shape::Snag(h) => {
            let h = h + r.below(4) - 1;
            for y in -1..h {
                c.set(0, y, 0, mix[0].0);
            }
            for _ in 0..2 + r.below(3) {
                let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][r.below(4) as usize];
                let y = h / 2 + r.below((h / 2).max(1));
                let axis = if dx != 0 { "x" } else { "z" };
                let log = mix[0].0.split('[').next().unwrap();
                let len = 1 + r.below(3);
                for i in 1..=len {
                    c.set(dx * i, y + i / 2, dz * i, &format!("{log}[axis={}]", if i % 2 == 0 { "y" } else { axis }));
                }
            }
        }
        Shape::HollowLog(len) => {
            let log = mix[0].0;
            for x in -len / 2..=len / 2 {
                for y in -1..=4 {
                    for z in -3..=3i32 {
                        let d = ((z * z) as f32 + (y as f32 - 1.5).powi(2)).sqrt();
                        if (2.0..3.1).contains(&d) && (hash(seed, x, y, z) > 0.07 || y < 2) {
                            c.set(x, y, z, &format!("{log}[axis=x]"));
                        }
                    }
                }
                for z in -1..=1 {
                    if hash(seed, x, 20, z) < 0.55 {
                        c.set(x, 5, z, "moss_carpet");
                    }
                }
            }
            // What lies on the bark needs the bark.
            let bare: Vec<_> = c.blocks.keys().filter(|k| k.1 == 5 && !c.has(k.0, 4, k.2)).copied().collect();
            for k in bare {
                c.blocks.remove(&k);
            }
        }
        Shape::Stump(rad) => {
            let log = mix[0].0;
            for x in -rad - 2..=rad + 2 {
                for z in -rad - 2..=rad + 2 {
                    let d = ((x * x + z * z) as f32).sqrt();
                    let root = hash(seed, (z as f32).atan2(x as f32).mul_add(2.0, 9.0) as i32, 0, 0) > 0.45 && d <= rad as f32 + 1.9;
                    let high = if d <= rad as f32 + 0.3 { 2 + (3.0 * noise(seed, x as f32, 0.0, z as f32, 2.0)) as i32 } else if root { 0 } else { continue };
                    for y in down..=high {
                        if d > rad as f32 - 1.2 || y < 1 {
                            c.set(x, y, z, &format!("{log}[axis=y]"));
                        }
                    }
                }
            }
        }
        Shape::Ribs(n) => {
            for i in 0..n {
                let x = i * 3 - n * 3 / 2;
                let size = 4.2 - (i as f32 - n as f32 / 2.0).abs() * 0.7;
                if size < 1.5 {
                    continue;
                }
                for k in 0..=40 {
                    let a = std::f32::consts::PI * (k as f32 / 40.0 * 1.3 - 0.15);
                    // Open at the top, as if the spine lay below.
                    if (a.sin() > 0.93) && r.below(4) > 0 {
                        continue;
                    }
                    let (z, y) = ((a.cos() * size).round() as i32, (a.sin() * size).round() as i32);
                    c.set(x, y, z, if y > 2 { "bone_block[axis=z]" } else { "bone_block[axis=y]" });
                }
            }
            for x in -n * 3 / 2..=n * 3 / 2 {
                c.set(x, -1, 0, "bone_block[axis=x]");
            }
            c.blocks.retain(|k, _| k.1 >= down);
        }
        Shape::Pond(size) => {
            for x in -size - 1..=size + 1 {
                for z in -size - 1..=size + 1 {
                    let d = ((x * x + z * z) as f32).sqrt() + (noise(seed, x as f32, 0.0, z as f32, 4.0) - 0.5) * 3.0;
                    if d > size as f32 {
                        continue;
                    }
                    let rim = d > size as f32 - 1.4;
                    if rim {
                        for y in down..=-1 {
                            c.set(x, y, z, mix[0].0);
                        }
                        continue;
                    }
                    let deep = if d < size as f32 * 0.5 { -3 } else { -2 };
                    for y in down..deep {
                        c.set(x, y, z, mix[1].0);
                    }
                    for y in deep..0 {
                        c.set(x, y, z, "water[level=0]");
                    }
                    if mix.len() > 2 && hash(seed, x, 3, z) < 0.16 {
                        c.set(x, 0, z, mix[2].0);
                    }
                }
            }
        }
    }
    c
}

/// One layer of a rock, with a rough edge.
fn slice(c: &mut Canvas, y: i32, cx: f32, cz: f32, rad: f32, rough: f32) {
    let n = rad.ceil() as i32 + 2;
    let (ox, oz) = (cx.round() as i32, cz.round() as i32);
    for x in ox - n..=ox + n {
        for z in oz - n..=oz + n {
            let (dx, dz) = (x as f32 - cx, z as f32 - cz);
            let bump = (noise(c.seed, x as f32, y as f32, z as f32, 3.0) - 0.5) * 2.0 * rough;
            if (dx * dx + dz * dz).sqrt() <= rad + bump {
                c.put(x, y, z);
            }
        }
    }
}

// ----- the file -----

fn name(out: &mut Vec<u8>, tag: u8, s: &str) {
    out.push(tag);
    text(out, s);
}

fn text(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_be_bytes());
    out.extend(s.as_bytes());
}

fn ints(out: &mut Vec<u8>, key: &str, v: [i32; 3]) {
    name(out, 9, key);
    out.push(3);
    out.extend(3i32.to_be_bytes());
    v.iter().for_each(|n| out.extend(n.to_be_bytes()));
}

/// The canvas as a structure template, and how far below the ground its first layer lies.
fn save(c: &Canvas) -> Vec<u8> {
    let span = |f: fn(&(i32, i32, i32)) -> i32| {
        let (lo, hi) = c.blocks.keys().map(f).fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        // Even around the middle, so that the shape stands where it is put, turned or not.
        (lo, hi)
    };
    let (_, y1) = span(|k| k.1);
    let (y0, _) = span(|k| k.1);
    let reach = c.blocks.keys().map(|k| k.0.abs().max(k.2.abs())).max().unwrap_or(0);
    let mut palette: Vec<&str> = Vec::new();
    let mut blocks = Vec::new();
    for (&(x, y, z), b) in &c.blocks {
        let i = palette.iter().position(|p| p == b).unwrap_or_else(|| {
            palette.push(b);
            palette.len() - 1
        });
        ints(&mut blocks, "pos", [x + reach, y - y0, z + reach]);
        name(&mut blocks, 3, "state");
        blocks.extend((i as i32).to_be_bytes());
        blocks.push(0);
    }
    let mut out = Vec::new();
    name(&mut out, 10, "");
    name(&mut out, 3, "DataVersion");
    out.extend(DATA_VERSION.to_be_bytes());
    ints(&mut out, "size", [reach * 2 + 1, y1 - y0 + 1, reach * 2 + 1]);
    name(&mut out, 9, "palette");
    out.push(10);
    out.extend((palette.len() as i32).to_be_bytes());
    for p in &palette {
        let (id, props) = p.split_once('[').map_or((*p, ""), |(a, b)| (a, b.trim_end_matches(']')));
        name(&mut out, 8, "id");
        text(&mut out, &full(id));
        if !props.is_empty() {
            name(&mut out, 10, "properties");
            for (k, v) in props.split(',').filter_map(|p| p.split_once('=')) {
                name(&mut out, 8, k);
                text(&mut out, v);
            }
            out.push(0);
        }
        out.push(0);
    }
    name(&mut out, 9, "blocks");
    out.push(10);
    out.extend((c.blocks.len() as i32).to_be_bytes());
    out.extend(blocks);
    name(&mut out, 9, "entities");
    out.push(0);
    out.extend(0i32.to_be_bytes());
    out.push(0);
    gzip(&out)
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut out = GzEncoder::new(Vec::new(), Compression::best());
    out.write_all(data).and_then(|()| out.finish()).expect("memory does not fail")
}

/// The lowest layer drawn, which is where the template begins.
fn lowest(c: &Canvas) -> i32 {
    c.blocks.keys().map(|k| k.1).min().unwrap_or(0)
}

/// `variants` drawings of a shape: their files by name, and the feature that places one of
/// them on the ground it is given.
pub fn formation(id: &str, shape: Shape, mix: Mix, variants: u32) -> (Vec<(String, Vec<u8>)>, Value) {
    let seed = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let drawn: Vec<Canvas> = (0..variants as u64).map(|n| draw(shape, mix, seed.wrapping_add(n * 7919))).collect();
    let mut files = Vec::new();
    let mut options = Vec::new();
    for (n, c) in drawn.iter().enumerate() {
        let file = format!("{id}_{}", n + 1);
        files.push((file.clone(), save(c)));
        // Each drawing has its own depth, so each is a feature with an offset of its own.
        options.push(json!({
            "feature": {"type": "minecraft:template", "templates": [{"data": {"id": format!("wildlands:{file}")}, "weight": 1}]},
            "placement": far_up(lowest(c))
        }));
    }
    (files, json!({"type": "minecraft:simple_random_selector", "features": options}))
}

/// The feature between `lo` and `hi` blocks higher up, each height as likely as the others. An
/// offset can't choose among so many, but a choice between features can, with the one random
/// number an offset would take: no island in anyone's world moves.
pub fn lifted(feature: &Value, lo: i32, hi: i32) -> Value {
    let options: Vec<Value> = (lo..=hi).map(|y| json!({"feature": feature, "placement": far_up(y)})).collect();
    json!({"type": "minecraft:simple_random_selector", "features": options})
}

#[cfg(test)]
mod tests {
    use super::*;

    const STONE: Mix = &[("stone", 3), ("andesite", 1), ("tuff", 1), ("dirt", 1)];

    /// A feature may only write within a chunk of its own, so no shape reaches further than
    /// 16 blocks from its middle.
    #[test]
    fn shapes_stay_within_reach() {
        for s in [Shape::Boulder(4), Shape::Spire(24, 5), Shape::Arch(20, 14), Shape::Island(13), Shape::Shards(16), Shape::Ribs(7)] {
            for seed in 0..20 {
                let c = draw(s, STONE, seed);
                assert!(!c.blocks.is_empty());
                assert!(c.blocks.keys().all(|k| k.0.abs() <= 16 && k.2.abs() <= 16));
            }
        }
    }

    #[test]
    fn the_same_every_time() {
        assert_eq!(formation("x", Shape::Boulder(3), STONE, 2).0, formation("x", Shape::Boulder(3), STONE, 2).0);
    }
}
