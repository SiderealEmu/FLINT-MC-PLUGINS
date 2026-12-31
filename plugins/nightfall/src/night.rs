//! Which night it is. It follows from the world's seed and the day alone, so nothing has to be saved and a
//! restart changes nothing.

use crate::config::Config;

pub const DAY: u32 = 24_000;
/// Days from one full moon to the next.
pub const MONTH: u64 = 8;
/// The day of the month without a moon. The red moon's picture lies in its place.
pub const NEW: u64 = 4;
/// By the day of the month, how much light the moon gives: 1 the most, -1 none.
const MOONLIGHT: [f64; MONTH as usize] = [0.85, 0.55, 0.1, -0.45, -0.85, -0.45, 0.1, 0.55];
/// The red moon rises and sets below the horizon at these times.
const RISES: u32 = 11_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Of this brightness, from -1 (black air all around) to 1 (clear, as the game has its nights).
    Plain(f64),
    Red,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Red => "red",
            Kind::Plain(v) if v >= 0.3 => "bright",
            Kind::Plain(v) if v <= -0.3 => "dark",
            Kind::Plain(_) => "plain",
        }
    }
}

/// How much of a night a player has before their eyes, each from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shades {
    pub dark: f64,
    pub red: f64,
}

/// A number from 0 to 1 that is always the same for a day of a world.
fn dice(seed: i64, day: u64, which: u64) -> f64 {
    let mut x = (seed as u64) ^ day.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ which.wrapping_mul(0xD1B5_4A32_D192_ED03);
    for _ in 0..2 {
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
    }
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// The night that begins on a day.
pub fn of(cfg: &Config, seed: i64, day: u64) -> Kind {
    let month = day % MONTH;
    if month == 0 && day >= cfg.red.first_day && dice(seed, day, 1) < cfg.red.often {
        return Kind::Red;
    }
    let moon = MOONLIGHT[month as usize];
    let air = dice(seed, day, 2) * 2.0 - 1.0;
    Kind::Plain(1.0 - (1.0 - (moon + air * cfg.chance).clamp(-1.0, 1.0)) * cfg.contrast)
}

/// The next day whose night is red, today's too, if one comes in the next hundred full moons.
pub fn next_red(cfg: &Config, seed: i64, day: u64) -> Option<u64> {
    (day.div_ceil(MONTH)..).take(100).map(|m| m * MONTH).find(|d| of(cfg, seed, *d) == Kind::Red)
}

/// How far the night has come at a time of the day, from 0 to 1 and back.
pub fn depth(time: u32) -> f64 {
    let t = time as f64;
    ((t - 11_900.0) / 1_400.0).min((23_800.0 - t) / 1_100.0).clamp(0.0, 1.0)
}

/// Monsters are at it.
pub fn is_night(time: u32) -> bool {
    (12_500..23_400).contains(&time)
}

pub fn shades(kind: Kind, time: u32) -> Shades {
    let d = depth(time);
    match kind {
        Kind::Red => Shades { red: d, ..Shades::default() },
        Kind::Plain(v) => Shades { dark: (1.0 - v) / 2.0 * d, red: 0.0 },
    }
}

/// What moon the sky shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moon {
    /// The game's, of a day of the month.
    Day(u64),
    /// None, as at a new moon: the picture that belongs there is the red one.
    None,
    Red,
}

pub fn moon(kind: Kind, day: u64, time: u32) -> Moon {
    if kind == Kind::Red && time >= RISES {
        return Moon::Red;
    }
    // (By day it is below the horizon anyway.)
    match day % MONTH {
        NEW => Moon::None,
        n => Moon::Day(n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nights_follow_the_moon() {
        let c = Config::default();
        for day in 0..400 {
            let v = of(&c, 77, day);
            assert_eq!(v, of(&c, 77, day));
            match day % MONTH {
                0 => assert!(matches!(v, Kind::Red) || v.id() == "bright"),
                NEW => assert_eq!(v.id(), "dark"),
                _ => assert_ne!(v, Kind::Red),
            }
        }
        let still = Config { contrast: 0.0, ..c };
        assert!((1..5).all(|d| of(&still, 5, d) == Kind::Plain(1.0)));
    }

    #[test]
    fn some_full_moons_are_red_and_never_the_first() {
        let c = Config::default();
        let red = |seed, days: u64| (0..days).filter(|d| of(&c, seed, *d) == Kind::Red).count();
        assert!((400..600).contains(&red(1, 8000)), "{}", red(1, 8000));
        assert!((0..200).all(|s| of(&c, s, 0) != Kind::Red));
        let next = next_red(&c, 1, 3).unwrap();
        assert!(next >= 8 && of(&c, 1, next) == Kind::Red && next_red(&c, 1, next) == Some(next));
        let mut never = c.clone();
        never.red.often = 0.0;
        assert_eq!(next_red(&never, 1, 3), None);
        never.red.often = 1.0;
        assert_eq!(next_red(&never, 1, 3), Some(8));
    }

    #[test]
    fn it_comes_and_goes_with_the_sun() {
        assert_eq!((depth(6000), depth(18_000), depth(23_900), depth(0)), (0.0, 1.0, 0.0, 0.0));
        assert!((11_900..13_300).all(|t| depth(t) <= depth(t + 1)) && (22_700..23_800).all(|t| depth(t) >= depth(t + 1)));
        assert_eq!((shades(Kind::Plain(0.0), 18_000).dark, shades(Kind::Plain(1.0), 18_000).dark), (0.5, 0.0));
        assert_eq!((moon(Kind::Red, 8, 6000), moon(Kind::Red, 8, 18_000), moon(Kind::Plain(-1.0), 12, 1)), (Moon::Day(0), Moon::Red, Moon::None));
    }
}
