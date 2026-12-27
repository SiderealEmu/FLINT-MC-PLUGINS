//! What colour blocks are: tables of numbers made by `tools/block_colors.py`.

use std::collections::HashMap;
use std::sync::OnceLock;

pub const BLOCKS: &str = include_str!("../assets/blocks.txt");
pub const BIOMES: &str = include_str!("../assets/biomes.txt");

pub type Rgb = [u8; 3];

/// A block's look: the colour of its top and its side, what tints each (`g`rass, `f`oliage,
/// `d`ry foliage, `w`ater or `-`), and how much of a side its picture covers, in percent.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub top: Rgb,
    pub side: Rgb,
    pub tint: [u8; 2],
    pub cover: u8,
}

/// The tints of a biome.
#[derive(Clone, Copy, Debug)]
pub struct Biome {
    pub grass: Rgb,
    pub foliage: Rgb,
    pub dry: Rgb,
    pub water: Rgb,
}

pub fn hex(s: &str) -> Option<Rgb> {
    let n = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?;
    Some(rgb(n))
}

pub fn rgb(n: u32) -> Rgb {
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

pub fn number(c: Rgb) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// `minecraft:oak_log[axis=y]` to `oak_log`; other plugins' blocks keep their namespace.
pub fn base_name(state: &str) -> &str {
    let name = state.split('[').next().unwrap_or(state);
    name.strip_prefix("minecraft:").unwrap_or(name)
}

pub fn look(name: &str) -> Option<&'static Look> {
    static T: OnceLock<HashMap<&'static str, Look>> = OnceLock::new();
    let table = T.get_or_init(|| {
        let line = |l: &'static str| {
            let mut w = l.split(' ');
            let name = w.next()?;
            let (top, side, tint, cover) = (hex(w.next()?)?, hex(w.next()?)?, w.next()?.as_bytes(), w.next()?.parse().ok()?);
            Some((name, Look { top, side, tint: [*tint.first()?, *tint.get(1)?], cover }))
        };
        BLOCKS.lines().filter_map(line).collect()
    });
    table.get(name)
}

pub fn biome(name: &str) -> &'static Biome {
    static T: OnceLock<HashMap<&'static str, Biome>> = OnceLock::new();
    const PLAINS: Biome = Biome { grass: [0x91, 0xbd, 0x59], foliage: [0x77, 0xab, 0x2f], dry: [0xa3, 0x75, 0x46], water: [0x3f, 0x76, 0xe4] };
    static OTHER: Biome = PLAINS;
    let table = T.get_or_init(|| {
        let line = |l: &'static str| {
            let mut w = l.split(' ');
            Some((w.next()?, Biome { grass: hex(w.next()?)?, foliage: hex(w.next()?)?, dry: hex(w.next()?)?, water: hex(w.next()?)? }))
        };
        BIOMES.lines().filter_map(line).collect()
    });
    table.get(name.strip_prefix("minecraft:").unwrap_or(name)).unwrap_or(&OTHER)
}

pub fn dye(c: Rgb, by: Rgb) -> Rgb {
    std::array::from_fn(|i| (c[i] as u32 * by[i] as u32 / 255) as u8)
}

/// One colour with a tint of a biome.
pub fn tinted(c: Rgb, tint: u8, b: &Biome) -> Rgb {
    match tint {
        b'g' => dye(c, b.grass),
        b'f' => dye(c, b.foliage),
        b'd' => dye(c, b.dry),
        b'w' => dye(c, b.water),
        _ => c,
    }
}

pub fn shade(c: Rgb, percent: u32) -> Rgb {
    c.map(|v| (v as u32 * percent / 100).min(255) as u8)
}

/// `t` hundredths of the way from one colour to another.
pub fn mix(a: Rgb, b: Rgb, t: u32) -> Rgb {
    let t = t.min(100);
    std::array::from_fn(|i| ((a[i] as u32 * (100 - t) + b[i] as u32 * t) / 100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_read() {
        assert_eq!(BLOCKS.lines().count(), BLOCKS.lines().filter(|l| look(l.split(' ').next().unwrap()).is_some()).count());
        assert_eq!(look("grass_block").unwrap().tint, [b'g', b'-']);
        assert_eq!(biome("minecraft:swamp").grass, [0x6a, 0x70, 0x39]);
        assert_eq!(biome("nope:nope").water, biome("plains").water);
        assert_eq!((base_name("minecraft:oak_log[axis=x]"), base_name("create:shaft")), ("oak_log", "create:shaft"));
        let green = tinted(look("grass_block").unwrap().top, b'g', biome("plains"));
        assert!(green[1] > green[0] && green[1] > green[2] + 30, "{green:?}");
    }
}
