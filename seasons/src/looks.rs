//! What grass and leaves look like in each part of the year: a biome's own colours, drawn some way
//! toward those of the season. In summer a biome looks as it always has.

use crate::biomes::{Biome, Kind};
use crate::calendar::Phase;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub grass: u32,
    pub leaves: u32,
}

/// Leaves in the middle of autumn. Each biome has one of them, so that a wood is not like the next.
const AUTUMN: [u32; 5] = [0xd8761f, 0xc4502a, 0xd99a26, 0xb8432b, 0xcf8a22];

fn mix(from: u32, to: u32, much: f64) -> u32 {
    [16, 8, 0].iter().fold(0, |c, s| {
        let (a, b) = ((from >> s & 0xff) as f64, (to >> s & 0xff) as f64);
        c | ((a + (b - a) * much).round() as u32) << s
    })
}

fn pick(id: &str) -> u32 {
    let h = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    AUTUMN[(h >> 32) as usize % AUTUMN.len()]
}

pub fn colors(b: &Biome, phase: Phase) -> Colors {
    let (grass, much) = match phase {
        Phase::Summer => (0, 0.0),
        Phase::Thaw => (0x9c9a5e, 0.6),
        Phase::Spring => (0x7fd34e, 0.35),
        Phase::LateSummer => (0xb9b04e, 0.35),
        Phase::Turning => (0xb5a64a, 0.5),
        Phase::Autumn => (0xb8964a, 0.65),
        Phase::LateAutumn => (0x8f7f52, 0.75),
        Phase::Winter => (0x8a8a68, 0.8),
    };
    let (leaves, turn) = match phase {
        Phase::Summer => (0, 0.0),
        Phase::Thaw => (0x8a9a58, 0.5),
        Phase::Spring => (0x8ee05a, 0.4),
        Phase::LateSummer => (0xa9b040, 0.3),
        Phase::Turning => (0xd9a52e, 0.75),
        Phase::Autumn => (pick(b.id), 0.92),
        Phase::LateAutumn => (0x8a5a32, 0.85),
        Phase::Winter => (0x7a6a55, 0.8),
    };
    // Needles stay green, and what little else grows between them turns.
    let (much, turn) = match b.kind {
        Kind::Evergreen => (much * 0.7, turn * 0.25),
        _ => (much, turn),
    };
    Colors { grass: mix(b.grass, grass, much), leaves: mix(b.leaves, leaves, turn) }
}

/// The look's name within this plugin: `winter/minecraft/plains`.
pub fn name(b: &Biome, phase: Phase) -> String {
    format!("{}/{}", phase.id(), b.id.replace(':', "/"))
}

pub fn hex(c: u32) -> String {
    format!("#{c:06x}")
}

/// What the look changes in the biome's file. `cold`: winter brings snow.
pub fn changes(b: &Biome, phase: Phase, cold: bool) -> String {
    let c = colors(b, phase);
    let climate = if phase == Phase::Winter && cold { "\"temperature\":0.0,\"has_precipitation\":true," } else { "" };
    // (A swamp and a dark forest darken their grass once more otherwise. These colours are the darkened ones.)
    format!("{{{climate}\"effects\":{{\"grass_color\":\"{}\",\"foliage_color\":\"{}\",\"grass_color_modifier\":\"none\"}}}}", hex(c.grass), hex(c.leaves))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biomes::{ALL, named};

    #[test]
    fn colours_go_with_the_year() {
        let forest = named("forest").unwrap();
        assert_eq!(colors(forest, Phase::Summer), Colors { grass: forest.grass, leaves: forest.leaves });
        let red = |c: u32| (c >> 16) as i32 - (c >> 8 & 0xff) as i32;
        for b in ALL.iter().filter(|b| b.kind == Kind::Leafy) {
            assert!(red(colors(b, Phase::Autumn).leaves) > 30, "{} is not golden or red", b.id);
        }
        let taiga = named("taiga").unwrap();
        assert!(red(colors(taiga, Phase::Autumn).leaves) < 0, "needles stay green");
        assert_eq!(mix(0x000000, 0xff8000, 0.5), 0x804000);
    }

    #[test]
    fn only_winter_is_cold() {
        let p = named("plains").unwrap();
        assert!(changes(p, Phase::Winter, true).contains("\"temperature\":0.0"));
        assert!(!changes(p, Phase::Winter, false).contains("temperature") && !changes(p, Phase::Thaw, true).contains("temperature"));
        assert_eq!(name(p, Phase::LateAutumn), "late_autumn/minecraft/plains");
    }
}
