//! What is drawn over the hunger bar and the hearts: ten signs each, 9 by 9 pixels and 8 apart.

use crate::meal::{Belly, Food};
use flint_plugin::{ScreenCorner, ScreenPicture};

pub const WIDTH: usize = 81;
pub const HEIGHT: usize = 9;
const SIGNS: usize = 10;

/// `#` its edge, `o` what is in it.
type Sign = [&'static [u8; 9]; HEIGHT];

const DRUMSTICK: Sign = [b"..##.....", b".#oo#....", b"#oooo#...", b"#ooooo#..", b".#oooo#..", b"..#ooo#..", b"...###o##", b"......#o#", b"......##."];
const HEART: Sign = [b"..##.##..", b".#oo#oo#.", b"#ooooooo#", b"#ooooooo#", b"#ooooooo#", b".#ooooo#.", b"..#ooo#..", b"...#o#...", b"....#...."];

const GOLD: u32 = 0xffffc81e;
/// Saturation that is not there yet.
const PALE_GOLD: u32 = 0xffa07c1c;
const DRUMSTICK_TO_COME: u32 = 0xff9a6c48;
const HEART_TO_COME: u32 = 0xffb05058;

/// What the picture over the hunger bar says: hunger in half drumsticks, saturation in quarters of its points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hunger {
    pub food: u8,
    pub saturation: u8,
    /// With the food in hand.
    pub food_then: u8,
    pub saturation_then: u8,
}

/// What the picture over the hearts says, in half hearts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hearts {
    pub now: u8,
    pub then: u8,
}

/// The parts of a drumstick's edge there are: four, two points of saturation each.
fn quarters(points: f32) -> u8 {
    (points.max(0.0) * 2.0).ceil() as u8
}

impl Hunger {
    /// None if there is nothing to show.
    pub fn of(b: Belly, held: Option<Food>) -> Option<Hunger> {
        let then = held.and_then(|f| b.after(f)).unwrap_or(b);
        let h = Hunger { food: b.food, saturation: quarters(b.saturation), food_then: then.food, saturation_then: quarters(then.saturation) };
        (h.saturation_then > 0 || h.food_then > h.food).then_some(h)
    }

    pub fn picture(&self) -> ScreenPicture {
        let mut pixels = vec![0; WIDTH * HEIGHT];
        // The first is at the right.
        for i in 0..SIGNS {
            let left = (SIGNS - 1 - i) * 8;
            let (from, to) = (half(self.food, i), half(self.food_then, i));
            sign(&mut pixels, left, &DRUMSTICK, |x, what| {
                // (Half a drumstick is its right part.)
                let part = if x >= 4 { 1 } else { 2 };
                (what == b'o' && from < part && part <= to).then_some(DRUMSTICK_TO_COME)
            });
            let (from, to) = (quarter(self.saturation, i), quarter(self.saturation_then, i));
            sign(&mut pixels, left, &DRUMSTICK, |x, what| {
                let part = match x {
                    7.. => 1,
                    5.. => 2,
                    3.. => 3,
                    _ => 4,
                };
                (what == b'#').then_some(())?;
                if part <= from { Some(GOLD) } else { (part <= to).then_some(PALE_GOLD) }
            });
        }
        over(pixels, ScreenCorner::HungerBar)
    }
}

impl Hearts {
    /// What the food in hand would heal, by itself and because it fills. `alone`: the game lets a full belly heal.
    pub fn of(health: f32, max: f32, b: Belly, held: Option<Food>, alone: bool) -> Option<Hearts> {
        let food = held?;
        let then = b.after(food)?;
        let gain = food.heals + if alone { then.heals() } else { 0.0 };
        // Only the lowest row has a place we know.
        let shown = |h: f32| h.min(max).min(20.0).ceil() as u8;
        let h = Hearts { now: shown(health), then: shown(health + gain) };
        (h.then > h.now).then_some(h)
    }

    pub fn picture(&self) -> ScreenPicture {
        let mut pixels = vec![0; WIDTH * HEIGHT];
        for i in 0..SIGNS {
            let (from, to) = (half(self.now, i), half(self.then, i));
            sign(&mut pixels, i * 8, &HEART, |x, what| {
                let part = if x < 5 { 1 } else { 2 };
                (what == b'o' && from < part && part <= to).then_some(HEART_TO_COME)
            });
        }
        over(pixels, ScreenCorner::Hearts)
    }
}

/// How many halves of the sign `i` are full.
fn half(points: u8, i: usize) -> u8 {
    points.saturating_sub(i as u8 * 2).min(2)
}

fn quarter(points: u8, i: usize) -> u8 {
    points.saturating_sub(i as u8 * 4).min(4)
}

fn sign(pixels: &mut [u32], left: usize, sign: &Sign, colour: impl Fn(usize, u8) -> Option<u32>) {
    for (y, row) in sign.iter().enumerate() {
        for (x, &what) in row.iter().enumerate() {
            if let Some(c) = colour(x, what) {
                pixels[y * WIDTH + left + x] = c;
            }
        }
    }
}

fn over(pixels: Vec<u32>, corner: ScreenCorner) -> ScreenPicture {
    ScreenPicture { width: WIDTH as u8, height: HEIGHT as u8, pixels, corner, x: 0, y: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HUNGRY: Belly = Belly { food: 13, saturation: 0.0, exhaustion: 0.0 };
    const BREAD: Food = Food { nutrition: 5, saturation: 6.0, always: false, heals: 0.0 };

    fn columns(p: &ScreenPicture, colour: u32) -> Vec<usize> {
        (0..WIDTH).filter(|x| (0..HEIGHT).any(|y| p.pixels[y * WIDTH + x] == colour)).collect()
    }

    #[test]
    fn nothing_to_say_draws_nothing() {
        assert_eq!(Hunger::of(HUNGRY, None), None);
        assert_eq!(Hunger::of(Belly { food: 20, ..HUNGRY }, Some(BREAD)), None);
        assert_eq!(Hearts::of(20.0, 20.0, HUNGRY, Some(BREAD), true), None);
        assert_eq!(Hearts::of(10.0, 20.0, HUNGRY, None, true), None);
    }

    #[test]
    fn saturation_goes_round_the_drumsticks_from_the_right() {
        let one = Hunger::of(Belly { saturation: 2.0, ..HUNGRY }, None).unwrap().picture();
        assert_eq!(columns(&one, GOLD), (72..81).collect::<Vec<_>>());
        let quarter = Hunger::of(Belly { saturation: 0.3, ..HUNGRY }, None).unwrap().picture();
        assert_eq!(columns(&quarter, GOLD), [79, 80]);
        let all = Hunger::of(Belly { food: 20, saturation: 20.0, ..HUNGRY }, None).unwrap().picture();
        assert_eq!(columns(&all, GOLD).len(), WIDTH);
    }

    #[test]
    fn the_bite_comes_after_what_is_there() {
        let p = Hunger::of(HUNGRY, Some(BREAD)).unwrap();
        assert_eq!((p.food, p.food_then, p.saturation, p.saturation_then), (13, 18, 0, 12));
        // 13 halves: six whole ones and the right part of the seventh, which begins at 24.
        let shown = columns(&p.picture(), DRUMSTICK_TO_COME);
        assert!(shown.iter().all(|x| (8..28).contains(x)), "{shown:?}");
        assert!(shown.contains(&25) && shown.contains(&9));
    }

    #[test]
    fn hearts_fill_from_the_left() {
        let apple = Food { heals: 4.0, always: true, ..BREAD };
        let h = Hearts::of(5.0, 20.0, HUNGRY, Some(apple), false).unwrap();
        assert_eq!(h, Hearts { now: 5, then: 9 });
        let shown = columns(&h.picture(), HEART_TO_COME);
        assert_eq!((shown[0], *shown.last().unwrap()), (21, 36));
    }
}
