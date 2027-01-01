//! Where everything stands. Flint draws the items (`show_item`), and the numbers below all of them are one picture of ours.
//!
//! Beside the minimap, always in its corner: below it, in the middle, or to its side where there is no room below. Without a
//! minimap in the corner itself. What is worn is a row, what is held the next one.

use crate::config::Numbers;
use crate::gear::{Says, Thing};
use corner::{Corner, Place};
use flint_plugin::{ScreenCorner, ScreenPicture};

/// From one item to the next: four digits below each do not touch.
const STEP: i32 = 18;
const ITEM: i32 = 16;
/// Between the minimap and us.
const GAP: i32 = 3;
/// Where a picture of Flint's may begin, and how high it may be.
const PICTURE_TOP: i32 = 64;
const PICTURE_HIGH: i32 = 96;
/// Nothing reaches lower: no picture can, and the hearts begin at 200 in the lowest window the game makes.
const LOWEST: i32 = PICTURE_TOP + PICTURE_HIGH;
/// The numbers are five pixels high, with a dark edge.
const NUMBER: i32 = 7;

const EDGE: u32 = 0xff14_161a;
const WHITE: u32 = 0xffff_ffff;
const YELLOW: u32 = 0xffff_d83a;
const ORANGE: u32 = 0xffff_9a2e;
const RED: u32 = 0xffff_5048;

/// Letters of 3 by 5 pixels, a row to three bits.
const FONT: [(char, [u8; 5]); 11] = [
    ('0', [7, 5, 5, 5, 7]), ('1', [2, 6, 2, 2, 7]), ('2', [7, 1, 7, 4, 7]), ('3', [7, 1, 7, 1, 7]), ('4', [5, 5, 7, 1, 1]), ('5', [7, 4, 7, 1, 7]),
    ('6', [7, 4, 7, 5, 7]), ('7', [7, 1, 1, 1, 1]), ('8', [7, 5, 7, 5, 7]), ('9', [7, 5, 7, 1, 7]), ('%', [5, 1, 2, 4, 5]),
];

/// Where the items are, from the left top of a sheet of this size.
struct Laid {
    at: Vec<(i32, i32)>,
    width: i32,
    height: i32,
}

/// What a player is shown: each item's place, and the picture with the numbers.
#[derive(Debug)]
pub struct Sheet {
    pub corner: ScreenCorner,
    /// As `show_item` counts them.
    pub items: Vec<(i32, u8)>,
    pub numbers: Option<ScreenPicture>,
}

fn row(numbers: Numbers) -> i32 {
    if numbers == Numbers::Bar { ITEM + 2 } else { ITEM + 1 + NUMBER + 1 }
}

/// Rows of so many, the worn ones and the held ones apart.
fn lay(things: &[Thing], across: usize, numbers: Numbers) -> Laid {
    let (worn, held): (Vec<&Thing>, Vec<&Thing>) = things.iter().partition(|t| t.worn);
    let rows: Vec<usize> = [worn.len(), held.len()].into_iter().flat_map(|n| (0..n).step_by(across).map(move |at| across.min(n - at))).collect();
    let most = rows.iter().copied().max().unwrap_or(0) as i32;
    let width = most * STEP - (STEP - ITEM);
    let mut at = Vec::new();
    for (y, n) in rows.iter().enumerate() {
        // Each row is in the middle.
        let left = (width - (*n as i32 * STEP - (STEP - ITEM))) / 2;
        at.extend((0..*n as i32).map(|x| (left + x * STEP, y as i32 * row(numbers))));
    }
    Laid { at, width, height: rows.len() as i32 * row(numbers) }
}

/// The words below an item, and their colour.
fn words(says: Says, numbers: Numbers) -> Option<(String, u32)> {
    match says {
        Says::Nothing => None,
        Says::Count(n) => Some((n.min(9999).to_string(), if n == 0 { RED } else { WHITE })),
        Says::Left(left, all) => {
            let percent = (left as u64 * 100).div_ceil(all.max(1) as u64);
            let colour = match percent {
                0..=10 => RED,
                11..=25 => ORANGE,
                26..=50 => YELLOW,
                _ => WHITE,
            };
            match numbers {
                Numbers::Left => Some((left.min(9999).to_string(), colour)),
                Numbers::Percent => Some((format!("{percent}%"), colour)),
                Numbers::Bar => None,
            }
        }
    }
}

/// The left top of a sheet, as a picture of this width in that corner has it.
fn place(map: Option<Place>, home: Place, things: &[Thing], numbers: Numbers) -> (Corner, i32, i32, Laid) {
    let wide = lay(things, 5, numbers);
    let Some(map) = map else { return (home.corner, home.x, home.y, wide) };
    let below = map.y + map.height + GAP;
    if below + wide.height <= LOWEST {
        let x = match map.corner {
            Corner::Top => map.x,
            // (Not out of the screen where the map is the narrower one.)
            _ => (map.x + (map.width - wide.width) / 2).max(2),
        };
        return (map.corner, x, below, wide);
    }
    let slim = lay(things, 2, numbers);
    let x = match map.corner {
        Corner::Top => map.x + map.width / 2 + GAP + slim.width / 2,
        _ => map.x + map.width + GAP,
    };
    (map.corner, x, map.y, slim)
}

/// `home`: where it stands without a minimap (its size does not matter).
pub fn sheet(things: &[Thing], map: Option<Place>, home: Place, numbers: Numbers) -> Sheet {
    let (corner, x, y, laid) = place(map, home, things, numbers);
    let on = match corner {
        Corner::Left => ScreenCorner::TopLeft,
        Corner::Top => ScreenCorner::Top,
        Corner::Right => ScreenCorner::TopRight,
    };
    let items = laid.at.iter().map(|(ix, iy)| {
        let x = match corner {
            Corner::Left => x + ix,
            Corner::Top => x - laid.width / 2 + ix + ITEM / 2,
            Corner::Right => x + laid.width - ix - ITEM,
        };
        (x, (y + iy) as u8)
    });
    Sheet { corner: on, items: items.collect(), numbers: draw(things, &laid, numbers).and_then(|p| put(p, on, x, y)) }
}

struct Picture {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

impl Picture {
    fn set(&mut self, x: i32, y: i32, c: u32) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            self.pixels[(y * self.width + x) as usize] = c;
        }
    }
}

/// The numbers alone, on a sheet with a pixel more on both sides.
fn draw(things: &[Thing], laid: &Laid, numbers: Numbers) -> Option<Picture> {
    let (width, height) = (laid.width + 2, laid.height);
    let mut p = Picture { width, height, pixels: vec![0; (width * height).max(0) as usize] };
    for (t, (ix, iy)) in things.iter().zip(&laid.at) {
        let Some((text, colour)) = words(t.says, numbers) else { continue };
        let long = text.chars().count() as i32 * 4 - 1;
        // (Without a row for numbers, how many arrows there are is written over their foot, as in a slot.)
        let (left, top) = if numbers == Numbers::Bar { (1 + ix + ITEM - long, iy + ITEM - 5) } else { (1 + ix + (ITEM - long + 1) / 2, iy + ITEM + 2) };
        let dots: Vec<(i32, i32)> = text
            .chars()
            .enumerate()
            .filter_map(|(n, ch)| Some((n as i32 * 4, FONT.iter().find(|f| f.0 == ch)?.1)))
            .flat_map(|(at, rows)| (0..15).filter(move |i| rows[*i as usize / 3] >> (2 - i % 3) & 1 == 1).map(move |i| (left + at + i % 3, top + i / 3)))
            .collect();
        for (x, y) in &dots {
            (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).for_each(|(dx, dy)| p.set(x + dx, y + dy, EDGE));
        }
        dots.iter().for_each(|(x, y)| p.set(*x, *y, colour));
    }
    p.pixels.iter().any(|c| *c != 0).then_some(p)
}

/// The picture at its place. One that stands lower than pictures may begin gets clear rows above it.
fn put(mut p: Picture, corner: ScreenCorner, x: i32, y: i32) -> Option<ScreenPicture> {
    // The rows with nothing in them are left out at the top and below.
    let drawn = |y: &i32| (0..p.width).any(|x| p.pixels[(y * p.width + x) as usize] != 0);
    let (first, last) = ((0..p.height).find(drawn)?, (0..p.height).rev().find(drawn)?);
    p.pixels = p.pixels[(first * p.width) as usize..((last + 1) * p.width) as usize].to_vec();
    let (top, mut height) = (y + first, last + 1 - first);
    let more = (top - PICTURE_TOP).max(0);
    p.pixels.splice(0..0, vec![0; (more * p.width) as usize]);
    height += more;
    if height > PICTURE_HIGH || p.width > PICTURE_HIGH {
        return None;
    }
    // (It is a pixel wider on both sides than the sheet. `Top` counts from the middle.)
    let x = if matches!(corner, ScreenCorner::Top) { x } else { x - 1 };
    Some(ScreenPicture { width: p.width as u8, height: height as u8, pixels: p.pixels, corner, x, y: (top - more) as u8 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flint_plugin::ItemStack;

    const HOME: Place = Place { corner: Corner::Right, x: 3, y: 3, width: 0, height: 0 };

    fn things(worn: usize, held: usize) -> Vec<Thing> {
        let thing = |worn| Thing { item: ItemStack::new("minecraft:iron_helmet", 1), worn, says: Says::Left(1561, 2031) };
        (0..worn).map(|_| thing(true)).chain((0..held).map(|_| thing(false))).collect()
    }

    fn map(corner: Corner, y: i32, side: i32) -> Option<Place> {
        Some(Place { corner, x: if corner == Corner::Top { 0 } else { 3 }, y, width: side + 2, height: side + 9 })
    }

    /// Where a picture's columns are on a screen 427 wide.
    fn left(corner: ScreenCorner, x: i32, width: i32) -> i32 {
        match corner {
            ScreenCorner::TopLeft => x,
            ScreenCorner::TopRight => 427 - x - width,
            _ => 213 + x - width / 2,
        }
    }

    #[test]
    fn it_never_covers_the_minimap_and_stays_on_the_screen() {
        for corner in [Corner::Left, Corner::Top, Corner::Right] {
            for (y, side) in [3, 27, 53].into_iter().flat_map(|y| [52, 68, 84].map(|s| (y, s))) {
                for (worn, held) in (0..5).flat_map(|w| (0..4).map(move |h| (w, h))).filter(|n| *n != (0, 0)) {
                    for numbers in [Numbers::Left, Numbers::Percent, Numbers::Bar] {
                        let m = map(corner, y, side).unwrap();
                        let s = sheet(&things(worn, held), Some(m), HOME, numbers);
                        assert_eq!(s.items.len(), worn + held);
                        let map_left = left(s.corner, m.x, m.width);
                        let free = |x: i32, top: i32, w: i32, h: i32| {
                            assert!(x >= 0 && x + w <= 427 && top + h <= 200, "{corner:?} {y} {side} {worn} {held}: {x} {top}");
                            assert!(x >= map_left + m.width || x + w <= map_left || top >= m.y + m.height, "{corner:?} {y} {side} {worn} {held}: {x} {top}");
                        };
                        s.items.iter().for_each(|(x, top)| free(left(s.corner, *x, 16), *top as i32, 16, 16));
                        assert_eq!(s.numbers.is_some(), numbers != Numbers::Bar, "{corner:?} {y} {side} {worn} {held}");
                        if let Some(n) = &s.numbers {
                            assert!(n.y <= 64 && n.height <= 96 && n.width <= 96);
                            let first = n.pixels.iter().position(|c| *c != 0).unwrap() as i32 / n.width as i32;
                            free(left(s.corner, n.x, n.width as i32), n.y as i32 + first, n.width as i32, n.height as i32 - first);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn numbers_stand_in_the_middle_below_their_items() {
        for (corner, m) in [(Corner::Right, map(Corner::Right, 3, 68)), (Corner::Left, map(Corner::Left, 3, 68)), (Corner::Top, map(Corner::Top, 3, 68)), (Corner::Right, None)] {
            let s = sheet(&things(4, 0), m, HOME, Numbers::Left);
            let n = s.numbers.unwrap();
            let at = left(s.corner, n.x, n.width as i32);
            for (x, y) in &s.items {
                let ix = left(s.corner, *x, 16);
                let under = (0..n.pixels.len() as i32).filter(|i| n.pixels[*i as usize] == WHITE).map(|i| (at + i % n.width as i32, n.y as i32 + i / n.width as i32));
                let under: Vec<(i32, i32)> = under.filter(|(px, _)| (ix..ix + 16).contains(px)).collect();
                let (a, b) = (under.iter().map(|p| p.0).min().unwrap(), under.iter().map(|p| p.0).max().unwrap());
                assert!((a - ix - (ix + 15 - b)).abs() <= 1, "{corner:?} {ix} {a} {b}");
                assert_eq!(under.iter().map(|p| p.1).min().unwrap(), *y as i32 + 18);
            }
        }
    }

    #[test]
    fn what_is_nearly_gone_is_red() {
        let w = |left, numbers| words(Says::Left(left, 200), numbers).map(|(t, c)| (t, c));
        assert_eq!(w(200, Numbers::Left), Some(("200".into(), WHITE)));
        assert_eq!([w(100, Numbers::Percent), w(50, Numbers::Percent), w(1, Numbers::Percent)], [Some(("50%".into(), YELLOW)), Some(("25%".into(), ORANGE)), Some(("1%".into(), RED))]);
        assert_eq!((w(3, Numbers::Bar), words(Says::Nothing, Numbers::Left)), (None, None));
        assert_eq!(words(Says::Count(0), Numbers::Bar), Some(("0".into(), RED)));
    }
}
