//! The sign that says when somebody can roll again, beside the hotbar on both editions:
//! three chevrons that are dark after a roll and fill up with colour while they rest, one after the
//! other and each from below. Once all are full they stay for a moment, and go.

use flint_plugin::prelude::*;
use std::collections::HashMap;

/// The chevrons it is made of, in pixels: how many, how high, how wide their stroke is, and how far apart.
const CHEVRONS: usize = 3;
const HIGH: usize = 13;
const STROKE: usize = 8;
const APART: usize = 9;
/// With a dark edge around them.
const WIDTH: usize = STROKE + HIGH / 2 + APART * (CHEVRONS - 1) + 2;
const HEIGHT: usize = HIGH + 2;
/// How many rows fill up, one by one.
const ROWS: usize = HIGH * CHEVRONS;
/// Ticks between two pictures of it, and how long it is lit.
const EVERY: u64 = 3;
const SHINES: u64 = 8;
const ID: &str = "roll";

struct Sign {
    from: u64,
    until: u64,
    /// What was shown last, and when.
    filled: usize,
    at: u64,
}

#[derive(Debug, PartialEq)]
enum Next {
    Wait,
    Show(usize),
    Gone,
}

impl Sign {
    fn next(&self, now: u64) -> Next {
        if now >= self.until + SHINES {
            return Next::Gone;
        }
        let filled = if now >= self.until { ROWS } else { filled(now - self.from, self.until - self.from) };
        // (That they are ready does not wait.)
        if filled == self.filled || (filled < ROWS && now < self.at + EVERY) { Next::Wait } else { Next::Show(filled) }
    }
}

/// How many rows are filled after so many ticks of a rest. Not all of them before its end.
fn filled(ticks: u64, rest: u64) -> usize {
    (ticks as usize * ROWS / rest.max(1) as usize).min(ROWS - 1)
}

/// A colour between two, `at` of `of` on the way.
fn between(from: [u32; 3], to: [u32; 3], at: usize, of: usize) -> u32 {
    let part = |i: usize| (from[i] * (of - at) as u32 + to[i] * at as u32) / of as u32;
    0xff00_0000 | part(0) << 16 | part(1) << 8 | part(2)
}

/// The colour of a chevron's pixel, so far from its left in this row.
fn colour(x: usize, y: usize, lit: bool) -> u32 {
    let edge = [0, STROKE - 1].contains(&x) || [0, HIGH - 1].contains(&y);
    let half = HIGH / 2;
    match lit {
        true if edge => 0xffff_ffff,
        // Light above, strong below.
        true if y < half => between([120, 190, 255], [190, 230, 255], y, half),
        true if y == half => 0xffde_f6ff,
        true => between([22, 72, 224], [112, 182, 255], y - half - 1, half),
        false if edge => 0xff3a_3a3c,
        false => 0xff52_5256,
    }
}

fn picture(filled: usize) -> ScreenPicture {
    let mut pixels = vec![0; WIDTH * HEIGHT];
    // Where the stroke of a chevron begins in each row, counted with the edge.
    let left = |n: usize, y: usize| 1 + n * APART + y.min(HIGH - 1 - y);
    for y in 0..HIGH {
        for (dx, dy) in (0..3).flat_map(|dy| (0..3).map(move |dx| (dx, dy))) {
            let from = left(0, y) + dx - 1;
            pixels[(y + dy) * WIDTH..][from..from + APART * (CHEVRONS - 1) + STROKE].fill(0xff1e_1e20);
        }
    }
    for (n, y) in (0..CHEVRONS).flat_map(|n| (0..HIGH).map(move |y| (n, y))) {
        let lit = y + filled.saturating_sub(n * HIGH) >= HIGH;
        for x in 0..STROKE {
            pixels[(y + 1) * WIDTH + left(n, y) + x] = colour(x, y, lit);
        }
    }
    ScreenPicture { width: WIDTH as u8, height: HEIGHT as u8, pixels, corner: ScreenCorner::BesideHotbar, x: 0, y: 0 }
}

#[derive(Default)]
pub struct Signs(HashMap<i32, Sign>);

impl Signs {
    /// Somebody rolled, and can do so again at `until`.
    pub fn begin(&mut self, p: &Player, now: u64, until: u64) {
        // (Others cannot be hurt. And without the server's pack nobody sees pictures.)
        if matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && server::show_picture(p.id, ID, &picture(0)).is_ok() {
            self.0.insert(p.id, Sign { from: now, until, filled: 0, at: now });
        }
    }

    pub fn tick(&mut self, now: u64) {
        self.0.retain(|id, sign| match sign.next(now) {
            Next::Wait => true,
            Next::Show(filled) => {
                (sign.filled, sign.at) = (filled, now);
                server::show_picture(*id, ID, &picture(filled)).is_ok()
            }
            Next::Gone => {
                let _ = server::hide_picture(*id, ID);
                false
            }
        });
    }

    pub fn end(&mut self, id: i32) {
        if self.0.remove(&id).is_some() {
            let _ = server::hide_picture(id, ID);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that is shown of a rest: when, and how much is filled.
    fn shown(rest: u64) -> Vec<(u64, usize)> {
        let mut sign = Sign { from: 100, until: 100 + rest, filled: 0, at: 100 };
        let mut all = Vec::new();
        for now in 101.. {
            match sign.next(now) {
                Next::Wait => {}
                Next::Show(filled) => {
                    (sign.filled, sign.at) = (filled, now);
                    all.push((now - 100, filled));
                }
                Next::Gone => break,
            }
        }
        all
    }

    #[test]
    fn it_fills_up_and_is_full_when_the_rest_is_over() {
        let all = shown(34);
        assert!(all.len() > 8 && all.windows(2).all(|w| w[0].1 < w[1].1));
        assert_eq!(all.last(), Some(&(34, ROWS)));
    }

    #[test]
    fn a_long_rest_sends_no_picture_twice() {
        assert_eq!(shown(1210).len(), ROWS);
    }

    #[test]
    fn it_has_room_beside_the_hotbar() {
        for filled in [0, 6, ROWS] {
            let p = picture(filled);
            assert_eq!(p.pixels.len(), WIDTH * HEIGHT);
            assert!(p.x + i32::from(p.width) <= 34 && p.y + p.height <= 16);
        }
    }
}
