//! The minimap: the land around a player drawn into a small picture, on the screen of Java
//! players (with the server's resource pack) and on a map in the hand for everyone else.

use crate::colors::{self, Rgb};
use crate::scan::{self, Chunk, Column, Cut};
use crate::tile::{SIDE, Tile};
use flint_plugin::ScreenCorner;
use std::collections::HashMap;

/// See-through, the dark of what was not made or drawn yet, and black.
pub const NOTHING: u32 = 0xff14_161a;
pub const FRAME: u32 = 0xff0c_0d10;
pub const EDGE: u32 = 0xffc9_ccd1;
pub const WHITE: u32 = 0xffff_ffff;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Small,
    Medium,
    Large,
}

pub const SIZES: [(&str, Size); 3] = [("small", Size::Small), ("medium", Size::Medium), ("large", Size::Large)];
pub const CORNERS: [(&str, ScreenCorner); 3] = [("top-right", ScreenCorner::TopRight), ("top-left", ScreenCorner::TopLeft), ("top", ScreenCorner::Top)];
/// Blocks to a pixel.
pub const ZOOMS: [(&str, i32); 3] = [("Close (1x)", 1), ("Medium (2x)", 2), ("Far (4x)", 4)];

impl Size {
    pub fn named(n: &str) -> Option<Size> {
        SIZES.iter().find(|s| s.0 == n).map(|s| s.1)
    }
    /// Pixels of the land shown, each way.
    pub fn pixels(self) -> i32 {
        match self {
            Size::Small => 52,
            Size::Medium => 68,
            Size::Large => 84,
        }
    }
}

/// Effects Java shows in its second row of icons (`MobEffect.isBeneficial` is false).
const SECOND_ROW: [&str; 21] = [
    "slowness", "mining_fatigue", "instant_damage", "nausea", "blindness", "hunger", "weakness", "poison", "wither", "glowing", "levitation", "unluck", "darkness",
    "bad_omen", "wind_charged", "weaving", "oozing", "infested", "trial_omen", "raid_omen", "freezing",
];

/// How far from the side and from the top the minimap stands. Both games show the icons of a
/// player's effects at the top right: Bedrock in a column down the side, so there it stands
/// beside them.
pub fn place<'a>(corner: ScreenCorner, bedrock: bool, mut effects: impl Iterator<Item = &'a str>) -> (i32, u8) {
    match corner {
        ScreenCorner::Top => (0, 3),
        ScreenCorner::TopRight if bedrock => (if effects.next().is_some() { 31 } else { 3 }, 3),
        _ => (3, down(corner, effects)),
    }
}

/// Java's icons are 24 pixels high in two rows (at 1 and at 27): it goes below them.
fn down<'a>(corner: ScreenCorner, effects: impl Iterator<Item = &'a str>) -> u8 {
    if corner != ScreenCorner::TopRight {
        return 3;
    }
    effects.map(|id| if SECOND_ROW.contains(&id.trim_start_matches("minecraft:")) { 53 } else { 27 }).max().unwrap_or(3)
}

pub fn corner_named(n: &str) -> Option<ScreenCorner> {
    CORNERS.iter().find(|c| c.0 == n).map(|c| c.1)
}

/// The letters of the compass, 5 by 5 pixels.
const COMPASS: [(char, [u8; 5]); 4] = [
    ('N', [0b10001, 0b11001, 0b10101, 0b10011, 0b10001]), ('E', [0b11110, 0b10000, 0b11100, 0b10000, 0b11110]),
    ('S', [0b01111, 0b10000, 0b01110, 0b00001, 0b11110]), ('W', [0b10001, 0b10001, 0b10101, 0b11011, 0b10001]),
];

/// Letters of 3 by 5 pixels, a row to three bits, top row first.
const FONT: [(char, [u8; 5]); 14] = [
    ('0', [7, 5, 5, 5, 7]), ('1', [2, 6, 2, 2, 7]), ('2', [7, 1, 7, 4, 7]), ('3', [7, 1, 7, 1, 7]), ('4', [5, 5, 7, 1, 1]), ('5', [7, 4, 7, 1, 7]),
    ('6', [7, 4, 7, 5, 7]), ('7', [7, 1, 1, 1, 1]), ('8', [7, 5, 7, 5, 7]), ('9', [7, 5, 7, 1, 7]), ('-', [0, 0, 7, 0, 0]), (' ', [0; 5]),
    (',', [0, 0, 0, 2, 4]), ('.', [0, 0, 0, 0, 2]),
];

/// Small signs of markers, 7 by 7, a row to seven bits.
fn sign(icon: &str) -> [u8; 7] {
    match icon {
        "house" => [0b0001000, 0b0011100, 0b0111110, 0b1111111, 0b0111110, 0b0110110, 0b0110110],
        "star" => [0b0001000, 0b0001000, 0b1111111, 0b0111110, 0b0011100, 0b0110110, 0b0100010],
        "flag" => [0b0110000, 0b0111100, 0b0111111, 0b0111100, 0b0110000, 0b0100000, 0b0100000],
        "skull" => [0b0111110, 0b1111111, 0b1001001, 0b1111111, 0b0110110, 0b0111110, 0b0101010],
        "portal" => [0b0111110, 0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b0111110],
        "waystone" => [0b0011100, 0b0011100, 0b0011100, 0b0011100, 0b0011100, 0b0111110, 0b1111111],
        "shop" => [0b1111111, 0b1010101, 0b1111111, 0b0111110, 0b0100010, 0b0100010, 0b0111110],
        "sword" => [0b0000011, 0b0000111, 0b0001110, 0b1011100, 0b0111000, 0b0110000, 0b1101000],
        "tower" => [0b1010101, 0b1111111, 0b0111110, 0b0110110, 0b0111110, 0b0110110, 0b1110111],
        "mine" => [0b0011110, 0b0000111, 0b0001101, 0b0011001, 0b0110001, 0b1100000, 0b1000000],
        "dot" => [0, 0b0011100, 0b0111110, 0b0111110, 0b0111110, 0b0011100, 0],
        _ => [0b0011100, 0b0111110, 0b0110110, 0b0111110, 0b0011100, 0b0011100, 0b0001000],
    }
}

/// Something on the map besides the land.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// Blocks from the middle of the map.
    pub dx: i32,
    pub dz: i32,
    pub color: Rgb,
    /// A sign (see `markers::ICONS`), or a player's dot.
    pub icon: Option<String>,
    /// Out of the picture it stays at its edge, to show the way.
    pub stays: bool,
}

/// A picture being drawn.
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

impl Picture {
    pub fn new(width: i32, height: i32, fill: u32) -> Picture {
        Picture { width, height, pixels: vec![fill; (width * height) as usize] }
    }

    pub fn set(&mut self, x: i32, y: i32, c: u32) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            self.pixels[(y * self.width + x) as usize] = c;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x0, x1) = (x.clamp(0, self.width) as usize, (x + w).clamp(0, self.width) as usize);
        if x0 < x1 {
            let rows = self.pixels.chunks_exact_mut(self.width as usize).take((y + h).max(0) as usize).skip(y.max(0) as usize);
            rows.for_each(|row| row[x0..x1].fill(c));
        }
    }

    /// Letters with their left top at a place.
    fn text(&mut self, x: i32, y: i32, text: &str, c: u32) {
        for (n, ch) in text.chars().enumerate() {
            let Some((_, rows)) = FONT.iter().find(|f| f.0 == ch) else { continue };
            for (r, bits) in rows.iter().enumerate() {
                (0..3).filter(|b| bits >> (2 - b) & 1 == 1).for_each(|b| self.set(x + n as i32 * 4 + b, y + r as i32, c));
            }
        }
    }

    /// A letter of the compass around its middle, with a dark edge, readable over any land.
    fn letter(&mut self, x: i32, y: i32, ch: char) {
        let Some((_, rows)) = COMPASS.iter().find(|c| c.0 == ch) else { return };
        for ((dx, dy), c) in [((-1, 0), FRAME), ((1, 0), FRAME), ((0, -1), FRAME), ((0, 1), FRAME), ((0, 0), WHITE)] {
            for (r, bits) in rows.iter().enumerate() {
                (0..5).filter(|b| bits >> (4 - b) & 1 == 1).for_each(|b| self.set(x + dx - 2 + b, y + dy - 2 + r as i32, c));
            }
        }
    }
}

fn argb(c: Rgb) -> u32 {
    0xff00_0000 | colors::number(c)
}

/// The land of a minimap: a square of `n` by `n` pixels around a block.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub x: i32,
    pub z: i32,
    /// Blocks to a pixel.
    pub scale: i32,
    /// Pixels each way.
    pub n: i32,
    /// Which way is up: north, turned to the right by so many of `TURNS` steps.
    pub turn: i32,
}

/// The steps a map that turns with its player has for a whole turn, 2.8 degrees each.
pub const TURNS: i32 = 128;

/// The step for a direction. It stays what it was until one has clearly left it, so that a hand
/// that is not quite still does not send a picture again and again.
pub fn turn(yaw: f32, was: Option<i32>) -> i32 {
    // Yaw 180 looks north.
    let steps = (yaw - 180.0).rem_euclid(360.0) * TURNS as f32 / 360.0;
    match was {
        Some(w) if ((steps - w as f32 + TURNS as f32 * 1.5).rem_euclid(TURNS as f32) - TURNS as f32 / 2.0).abs() < 0.75 => w,
        _ => steps.round() as i32 % TURNS,
    }
}

impl View {
    /// The land needed to turn this view any way: the same middle and north up, out to its corners.
    pub fn around(&self) -> View {
        let half = (self.n as f32 / 2.0 * std::f32::consts::SQRT_2).ceil() as i32 + 1;
        View { n: 2 * half, turn: 0, ..*self }
    }

    /// The way to the right in the picture: so much to the east, so much to the south.
    fn right(&self) -> (f64, f64) {
        let (s, c) = (self.turn as f64 * std::f64::consts::TAU / TURNS as f64).sin_cos();
        (c, s)
    }

    /// Pixels east and south of the middle as pixels to the right and down.
    fn turned(&self, x: i32, z: i32) -> (i32, i32) {
        let ((c, s), x, z) = (self.right(), x as f64, z as f64);
        ((x * c + z * s).round() as i32, (z * c - x * s).round() as i32)
    }

    /// This view's pixels out of the land `around` it.
    pub fn cut(&self, land: &[u32]) -> Vec<u32> {
        let (big, half) = (self.around().n, self.n / 2);
        // In parts of 65536, with a half more to round.
        let (c, s) = self.right();
        let (c, s) = ((c * 65536.0).round() as i32, (s * 65536.0).round() as i32);
        let middle = big / 2 * 65536 + 32768;
        let mut out = Vec::with_capacity((self.n * self.n) as usize);
        for y in -half..self.n - half {
            let (mut x0, mut z0) = (middle - half * c - y * s, middle - half * s + y * c);
            for _ in 0..self.n {
                out.push(land[((z0 >> 16) * big + (x0 >> 16)) as usize]);
                x0 += c;
                z0 += s;
            }
        }
        out
    }

    /// The block at the north west corner; pixels stand on whole multiples of the scale, so
    /// the land does not flicker as one walks.
    pub fn corner(&self) -> (i32, i32) {
        let half = self.n / 2;
        ((self.x.div_euclid(self.scale) - half) * self.scale, (self.z.div_euclid(self.scale) - half) * self.scale)
    }
}

/// All that a minimap on the screen is made of, to see whether it would be the same again.
#[derive(Clone, PartialEq, Debug)]
pub struct Made {
    /// The view, the direction of the arrow and the height that are written on it.
    pub view: View,
    pub heading: i32,
    pub y: i32,
    pub marks: Vec<Mark>,
    /// The land, as one number (`sum`).
    pub land: u64,
    /// Where it stands.
    pub corner: u8,
    pub away: (i32, u8),
}

/// Many colours as one number: with other colours it is, as good as always, another one.
pub fn sum(land: &[u32]) -> u64 {
    let mut pairs = land.chunks_exact(2);
    let all = pairs.by_ref().fold(land.len() as u64, |h, p| (h.rotate_left(23) ^ (p[0] as u64 | (p[1] as u64) << 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    pairs.remainder().iter().fold(all, |h, c| (h.rotate_left(23) ^ *c as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

/// Draw a minimap: the land with a frame, marks, the player's arrow, the points of the
/// compass and, under it, where they are. Two pixels wider than the land, nine higher.
/// `land`: the colours of the view, row by row.
pub fn draw(v: &View, yaw: f32, y: i32, marks: &[Mark], land: &[u32]) -> Picture {
    let side = v.n + 2;
    let mut p = Picture::new(side, side + 7, 0);
    p.rect(0, 0, side, side, FRAME);
    for (to, from) in p.pixels.chunks_exact_mut(side as usize).skip(1).zip(land.chunks_exact(v.n as usize)) {
        to[1..=v.n as usize].copy_from_slice(from);
    }
    draw_marks(&mut p, v, 1, marks);
    compass(&mut p, v, side);
    arrow(&mut p, 1 + v.n / 2, 1 + v.n / 2, yaw);
    // Corners cut, for a softer look.
    for (x, y) in [(0, 0), (side - 1, 0), (0, side - 1), (side - 1, side - 1)] {
        p.set(x, y, 0);
    }
    let text = format!("{} {} {}", v.x, y, v.z);
    let w = text.len() as i32 * 4 - 1;
    let left = (side - w) / 2;
    p.rect(left - 2, side, w + 4, 7, FRAME);
    p.text(left, side + 1, &text, EDGE);
    p
}

/// The points of the compass along the edge of a picture `side` wide.
pub fn compass(p: &mut Picture, v: &View, side: i32) {
    let (mid, (c, s)) = (side / 2, v.right());
    // How far they are from the middle: up and to the left, and down and to the right.
    let (near, far) = (mid - 4, side - 5 - mid);
    for (ch, x, y) in [('N', -s, -c), ('S', s, c), ('W', -c, s), ('E', c, -s)] {
        let most = x.abs().max(y.abs());
        let at = |d: f64| mid + (d / most * if d < 0.0 { near } else { far } as f64).round() as i32;
        p.letter(at(x), at(y), ch);
    }
}

/// Where a mark is in a view, in pixels from its middle, how far marks may be, and whether it is
/// within that.
fn within(v: &View, m: &Mark) -> ((i32, i32), (i32, i32), bool) {
    let half = v.n / 2;
    let (x, z) = v.turned(m.dx.div_euclid(v.scale), m.dz.div_euclid(v.scale));
    let (lo, hi) = (3 - half, v.n - half - 4);
    ((x, z), (lo, hi), (lo..=hi).contains(&x) && (lo..=hi).contains(&z))
}

/// The marks one sees in a view: those in it, and those that stay at its edge.
pub fn seen(v: &View, marks: Vec<Mark>) -> Vec<Mark> {
    marks.into_iter().filter(|m| m.stays || within(v, m).2).collect()
}

pub fn draw_marks(p: &mut Picture, v: &View, frame: i32, marks: &[Mark]) {
    let half = v.n / 2;
    for m in marks {
        let ((mut x, mut z), (lo, hi), inside) = within(v, m);
        if !inside {
            if !m.stays {
                continue;
            }
            // Along the line to it, to the edge.
            let far = (x.abs().max(z.abs())).max(1);
            (x, z) = ((x * hi / far).clamp(lo, hi), (z * hi / far).clamp(lo, hi));
        }
        let (cx, cy) = (x + half + frame, z + half + frame);
        sign_at(p, cx, cy, m.icon.as_deref(), argb(m.color));
    }
}

/// A sign with a dark edge, or a player's dot, around its middle.
pub fn sign_at(p: &mut Picture, cx: i32, cy: i32, icon: Option<&str>, c: u32) {
    let Some(icon) = icon else {
        p.rect(cx - 2, cy - 1, 5, 3, FRAME);
        p.rect(cx - 1, cy - 2, 3, 5, FRAME);
        return p.rect(cx - 1, cy - 1, 3, 3, c);
    };
    let rows = sign(icon);
    let on = |x: i32, y: i32| (0..7).contains(&x) && (0..7).contains(&y) && rows[y as usize] >> (6 - x) & 1 == 1;
    for y in -1..8 {
        for x in -1..8 {
            if on(x, y) {
                p.set(cx - 3 + x, cy - 3 + y, c);
            } else if on(x - 1, y) || on(x + 1, y) || on(x, y - 1) || on(x, y + 1) {
                p.set(cx - 3 + x, cy - 3 + y, FRAME);
            }
        }
    }
}

/// The player: an arrow that points where they look, in one of 16 directions.
pub fn arrow(p: &mut Picture, cx: i32, cy: i32, yaw: f32) {
    let turn = heading(yaw) as f32 * std::f32::consts::TAU / 16.0;
    // Yaw 0 looks south (down the picture), 90 west.
    let (fx, fy) = (-turn.sin(), turn.cos());
    let inside = |x: f32, y: f32, grow: f32| {
        let (along, across) = (x * fx + y * fy, (x * -fy + y * fx).abs());
        // A dart: wide at the back, with a notch.
        along <= 4.2 + grow && along >= -3.4 - grow && across <= (4.2 + grow - along) * 0.45 + grow * 0.4 && !(along < -1.6 - grow && across < (-1.6 - along) * 0.9 - grow)
    };
    for y in -7..=7 {
        for x in -7..=7 {
            let (px, py) = (x as f32, y as f32);
            if inside(px, py, 0.0) {
                p.set(cx + x, cy + y, WHITE);
            } else if inside(px, py, 1.0) {
                p.set(cx + x, cy + y, 0xffb0_2030);
            }
        }
    }
}

/// A direction as one of 16.
pub fn heading(yaw: f32) -> i32 {
    ((yaw.rem_euclid(360.0) / 22.5).round() as i32) & 15
}

/// The colours of a tile's columns in daylight, shaded by the shape of the land the way the
/// game's own maps are: lighter where it rises to the south, darker where it falls. Few
/// colours, so that there is little to send.
pub fn colored(t: &Tile) -> Vec<u32> {
    let mut out = vec![NOTHING; t.cells.len()];
    recolor(t, &mut out, (0, SIDE), (0, SIDE));
    out
}

/// The same for a part of a tile, after a chunk was drawn into it.
pub fn recolor(t: &Tile, out: &mut [u32], (x0, x1): (usize, usize), (z0, z1): (usize, usize)) {
    let mut known: HashMap<(u16, u8, u8), Rgb> = HashMap::new();
    for i in (z0..z1.min(SIDE)).flat_map(|z| (x0..x1).map(move |x| z * SIDE + x)) {
        let c = &t.cells[i];
        let north = if i >= SIDE { t.cells[i - SIDE] } else { t.cells[i + SIDE] };
        let rise = if i >= SIDE { c.height - north.height } else { north.height - c.height };
        out[i] = pixel(c, if north.block == 0 { 0 } else { rise }, &mut known, &t.blocks, &t.biomes);
    }
}

fn pixel(c: &Column, rise: i16, known: &mut HashMap<(u16, u8, u8), Rgb>, blocks: &[String], biomes: &[String]) -> u32 {
    if c.block == 0 {
        return NOTHING;
    }
    // Water in steps of depth.
    let depth = match c.depth {
        0 => 0,
        1..=2 => 1,
        3..=5 => 4,
        6..=9 => 7,
        _ => 12,
    };
    let base = *known.entry((c.block, depth, c.biome)).or_insert_with(|| {
        let c = scan::color(&blocks[c.block as usize], depth, colors::biome(biomes.get(c.biome as usize).map_or("", String::as_str)));
        // Close colours become one.
        c.map(|v| (v as u32 + 6).min(255) as u8 / 12 * 12)
    });
    let shade = match rise {
        _ if depth > 0 => 100,
        ..=-1 => 82,
        0 => 95,
        1.. => 108,
    };
    argb(colors::shade(base, shade))
}

/// The same for one chunk cut at a height, for caves.
pub fn cave(chunk: &Chunk, feet: i32) -> Vec<u32> {
    let cols = chunk.columns(Cut::At(feet));
    let blocks: Vec<String> = std::iter::once(String::new())
        .chain(chunk.data.palette.iter().zip(&chunk.data.map_colors).map(|(s, c)| format!("{}|{c:06x}", colors::base_name(s))))
        .collect();
    let biomes: Vec<String> = chunk.data.biomes.clone();
    let mut known = HashMap::new();
    (0..256)
        .map(|i| {
            let c = &cols[i];
            let base = pixel(c, 0, &mut known, &blocks, &biomes);
            // What lies deeper is darker.
            let down = (feet - 1 - c.height as i32).max(0) as u32;
            if c.block == 0 { base } else { argb(colors::shade(colors::rgb(base), 104 - (down / 3 * 12).min(60))) }
        })
        .collect()
}

/// More different colours than this are not kept apart.
const MANY: usize = 1024;

/// The different colours of a picture, if there are no more than `MANY`.
fn different(pixels: impl Iterator<Item = u32>) -> Option<Vec<u32>> {
    // Each colour at its place in a table, or at the next free one. 0 is a free place, so that
    // colour is looked after by itself.
    const PLACES: usize = MANY * 4;
    let mut table = [0u32; PLACES];
    let (mut all, mut nothing) = (Vec::new(), false);
    for c in pixels {
        nothing |= c == 0;
        let mut at = (c.wrapping_mul(0x9e37_79b1) >> 16) as usize % PLACES;
        // (Nearly always it is there already, so no shorter way is tried before.)
        while table[at] != c && table[at] != 0 {
            at = (at + 1) % PLACES;
        }
        if table[at] != c {
            if all.len() == MANY {
                return None;
            }
            table[at] = c;
            all.push(c);
        }
    }
    all.extend(nothing.then_some(0));
    Some(all)
}

/// A colour without its lowest bits. White and see-through stay.
fn coarse(c: u32, bits: u32) -> u32 {
    if c >> 24 == 0 || c == WHITE {
        return c;
    }
    let keep = (0xffu32 << bits & 0xff) * 0x01_0101;
    let half = (1u32 << (bits - 1)) * 0x01_0101;
    0xff00_0000 | c & keep | half
}

/// Bring a picture down to so many colours: ever coarser steps until they fit.
pub fn few_colors(p: &mut Picture, most: usize) {
    // What becomes of the colours is found out without going over the picture for each step.
    let colors = different(p.pixels.iter().copied());
    let fits = |bits: u32| match &colors {
        Some(all) if bits < 3 => all.len() <= most,
        Some(all) => different(all.iter().map(|c| coarse(*c, bits))).is_some_and(|d| d.len() <= most),
        None => bits >= 3 && different(p.pixels.iter().map(|c| coarse(*c, bits))).is_some_and(|d| d.len() <= most),
    };
    if fits(0) {
        return;
    }
    let bits = (3..7).find(|b| fits(*b)).unwrap_or(7);
    p.pixels.iter_mut().for_each(|c| *c = coarse(*c, bits));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(p: &Picture) -> String {
        (0..p.height).map(|y| (0..p.width).map(|x| match p.pixels[(y * p.width + x) as usize] {
            0 => ' ', WHITE => '#', FRAME => '.', EDGE => '+', 0xffb0_2030 => 'o', _ => ':',
        }).collect::<String>() + "\n").collect()
    }

    /// The land of a view, from the colour of each block.
    fn view(v: &View, land: impl Fn(i32, i32) -> u32) -> Vec<u32> {
        let (x0, z0) = v.corner();
        (0..v.n * v.n).map(|i| land(x0 + i % v.n * v.scale, z0 + i / v.n * v.scale)).collect()
    }

    #[test]
    fn it_stands_below_the_icons_of_effects() {
        let down = |c, e: &[&str]| down(c, e.iter().copied());
        assert_eq!(down(ScreenCorner::TopRight, &[]), 3);
        assert_eq!(down(ScreenCorner::TopRight, &["minecraft:speed", "minecraft:night_vision"]), 27);
        assert_eq!(down(ScreenCorner::TopRight, &["minecraft:poison", "minecraft:speed"]), 53);
        assert_eq!(down(ScreenCorner::TopLeft, &["minecraft:poison"]), 3);
        let place = |corner, bedrock, ids: &[&str]| super::place(corner, bedrock, ids.iter().copied());
        assert_eq!([place(ScreenCorner::TopRight, false, &["minecraft:speed"]), place(ScreenCorner::Top, false, &["minecraft:speed"])], [(3, 27), (0, 3)]);
        assert_eq!([place(ScreenCorner::TopRight, true, &["minecraft:speed"]), place(ScreenCorner::TopRight, true, &[]), place(ScreenCorner::TopLeft, true, &["minecraft:speed"])], [(31, 3), (3, 3), (3, 3)]);
    }

    #[test]
    fn a_minimap_has_the_land_the_marks_and_the_player() {
        let v = View { x: -100, z: 7, scale: 2, n: 52, turn: 0 };
        assert_eq!(v.corner(), (-50 * 2 - 52, 3 * 2 - 52));
        let marks = [
            Mark { dx: 20, dz: -20, color: [1, 2, 3], icon: None, stays: false },
            Mark { dx: 5000, dz: 0, color: [9, 9, 9], icon: Some("house".into()), stays: true },
            Mark { dx: 5000, dz: 0, color: [8, 8, 8], icon: None, stays: false },
        ];
        let land = view(&v, |x, z| if x < -100 { 0xff00_ff00 } else if z == 6 { 0xff00_00ff } else { 0xff00_8800 });
        let p = draw(&v, 0.0, 64, &marks, &land);
        println!("{}", show(&p));
        assert_eq!((p.width, p.height), (54, 61));
        let at = |x: i32, y: i32| p.pixels[(y * p.width + x) as usize];
        assert_eq!((at(0, 0), at(1, 1), at(40, 27)), (0, 0xff00_ff00, 0xff00_00ff));
        assert_eq!(at(1 + 26 + 10, 1 + 26 - 10), argb([1, 2, 3]));
        assert!(p.pixels.contains(&argb([9, 9, 9])) && !p.pixels.contains(&argb([8, 8, 8])), "waypoints stay at the edge, players do not");
        assert_eq!(at(27, 30), WHITE, "the arrow points south");
        let few = seen(&v, marks.to_vec());
        assert_eq!(few.len(), 2, "a player far away changes nothing");
        assert!(draw(&v, 0.0, 64, &few, &land).pixels == p.pixels);
        // No higher and wider than the screen takes.
        let v = View { n: Size::Large.pixels(), ..v };
        let big = draw(&v, 0.0, -64, &[], &view(&v, |_, _| NOTHING));
        assert!(big.width <= 96 && big.height <= 96);
    }

    #[test]
    fn a_map_turns_with_its_player() {
        assert_eq!([180.0, -180.0, -90.0, 0.0, 90.0, 178.0].map(|y| turn(y, None)), [0, 0, 32, 64, 96, 127]);
        // A little to and fro at the border of two steps is none.
        assert_eq!([turn(181.5, Some(0)), turn(178.5, Some(0)), turn(182.5, Some(0)), turn(178.5, Some(127))], [0, 0, 1, 127]);
        // Each block has a colour of its own.
        let north = View { x: -100, z: 7, scale: 1, n: 52, turn: 0 };
        let color = |x: i32, z: i32| 0xff00_0000 | ((x + 500) << 12 | (z + 500)) as u32;
        let land = view(&north.around(), color);
        assert!(north.cut(&land) == view(&north, color), "north up it is the same as ever");
        // Up is where they look, and to the right what is to their right.
        for (yaw, up, right) in [(180.0, (0, -1), (1, 0)), (-90.0, (1, 0), (0, 1)), (0.0, (0, 1), (-1, 0)), (90.0, (-1, 0), (0, -1))] {
            let v = View { turn: turn(yaw, None), ..north };
            let cut = v.cut(&land);
            let at = |x: i32, y: i32| cut[((26 + y) * 52 + 26 + x) as usize];
            assert_eq!([at(0, 0), at(0, -10), at(7, 0)], [color(-100, 7), color(-100 + 10 * up.0, 7 + 10 * up.1), color(-100 + 7 * right.0, 7 + 7 * right.1)], "{yaw}");
            // A mark stands on its land.
            let mark = Mark { dx: 10 * up.0, dz: 10 * up.1, color: [1, 2, 3], icon: None, stays: false };
            assert_eq!(within(&v, &mark).0, (0, -10));
        }
        // In every direction the land reaches into the corners, for all sizes.
        for n in SIZES.map(|s| s.1.pixels()).into_iter().chain([128]) {
            for turn in 0..TURNS {
                let v = View { n, turn, ..north };
                let land = vec![EDGE; (v.around().n * v.around().n) as usize];
                assert_eq!(v.cut(&land).len(), (n * n) as usize);
                let mut p = Picture::new(n + 2, n + 2, 0);
                compass(&mut p, &v, n + 2);
                assert!((0..n + 2).all(|i| p.pixels[i as usize] == 0), "the letters stay inside");
            }
        }
        println!("{}", show(&draw(&View { turn: 20, ..north }, 180.0, 64, &[], &vec![EDGE; 52 * 52])));
    }

    #[test]
    fn a_change_of_the_land_is_seen() {
        let mut land: Vec<u32> = (0..68 * 68 + 1).map(|i| 0xff00_0000 | i % 7 * 12).collect();
        let (n, before) = (land.len(), sum(&land));
        assert_eq!(before, sum(&land.clone()));
        for i in 0..n {
            let was = std::mem::replace(&mut land[i], NOTHING);
            assert_ne!(sum(&land), before, "{i}");
            land[i] = was;
        }
        // Two that changed places, too.
        land.swap(0, 1);
        assert_ne!(sum(&land), before);
        land.swap(0, 1);
        land.swap(10, 13);
        assert_ne!(sum(&land), before);
    }

    #[test]
    fn arrows_differ_by_direction() {
        let of = |yaw| {
            let mut p = Picture::new(15, 15, 0);
            arrow(&mut p, 7, 7, yaw);
            p.pixels
        };
        let all: std::collections::HashSet<Vec<u32>> = (0..16).map(|i| of(i as f32 * 22.5)).collect();
        assert_eq!(all.len(), 16);
        assert_eq!(of(-90.0), of(270.0));
        assert_eq!((heading(359.0), heading(-91.0)), (0, 12));
    }

    #[test]
    fn colours_can_be_brought_down() {
        let mut p = Picture::new(90, 90, 0);
        p.pixels.iter_mut().enumerate().for_each(|(i, c)| *c = 0xff00_0000 | (i as u32 * 7919) & 0xff_ffff);
        let count = |of: &[u32]| different(of.iter().copied()).map(|d| d.len());
        assert_eq!([count(&[1, 2, 1, 3, 3]), count(&[0, 0, 1, 0, 2]), count(&[1, 0]), count(&p.pixels)], [Some(3), Some(3), Some(2), None]);
        few_colors(&mut p, 128);
        let mut c = p.pixels.clone();
        c.sort_unstable();
        c.dedup();
        assert!(c.len() <= 128);
        // As it would be step by step.
        for (colors, most) in [(100, 120), (300, 120), (900, 120), (5000, 30), (5000, 1)] {
            let mut p = Picture::new(90, 90, 0);
            p.pixels.iter_mut().enumerate().for_each(|(i, c)| *c = match i % 50 { 0 => 0, 1 => WHITE, _ => 0xff00_0000 | (i as u32 % colors * 52_711) & 0xff_ffff });
            let mut want = p.pixels.clone();
            for bits in 3..8 {
                if want.iter().collect::<std::collections::HashSet<_>>().len() <= most {
                    break;
                }
                want.iter_mut().for_each(|c| *c = coarse(*c, bits));
            }
            few_colors(&mut p, most);
            assert!(p.pixels == want, "{colors} {most}");
        }
    }
}
