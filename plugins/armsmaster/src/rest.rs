//! The line that says when somebody can roll again: along the foot of the hunger bar, on both editions.
//! It fills up while they rest, shines for a moment when they are ready, and goes.
//!
//! (The corners of the screen are others': a Bedrock game shows one of them at a time, and the map is there.)

use flint_plugin::prelude::*;
use std::collections::HashMap;

/// As wide as the ten drumsticks.
const WIDTH: usize = 81;
const HEIGHT: usize = 2;
/// Its lower edge is the drumsticks'.
const DOWN: u8 = 7;
const TRACK: u32 = 0xff1c_2430;
const FILLED: u32 = 0xff6c_d0ff;
const READY: u32 = 0xffff_ffff;
/// Ticks between two pictures of it, and how long it shines.
const EVERY: u64 = 4;
const SHINES: u64 = 6;
const ID: &str = "roll";

struct Line {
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

impl Line {
    fn next(&self, now: u64) -> Next {
        if now >= self.until + SHINES {
            return Next::Gone;
        }
        let filled = if now >= self.until { WIDTH } else { filled(now - self.from, self.until - self.from) };
        // (That they are ready does not wait.)
        if filled == self.filled || (filled < WIDTH && now < self.at + EVERY) { Next::Wait } else { Next::Show(filled) }
    }
}

/// How many pixels are filled after so many ticks of a rest. Not all of them before its end.
fn filled(ticks: u64, rest: u64) -> usize {
    (ticks as usize * WIDTH / rest.max(1) as usize).min(WIDTH - 1)
}

fn picture(filled: usize) -> ScreenPicture {
    let colour = |x: usize| if filled >= WIDTH { READY } else if x < filled { FILLED } else { TRACK };
    let pixels = (0..WIDTH * HEIGHT).map(|i| colour(i % WIDTH)).collect();
    ScreenPicture { width: WIDTH as u8, height: HEIGHT as u8, pixels, corner: ScreenCorner::HungerBar, x: 0, y: DOWN }
}

#[derive(Default)]
pub struct Lines(HashMap<i32, Line>);

impl Lines {
    /// Somebody rolled, and can do so again at `until`.
    pub fn begin(&mut self, p: &Player, now: u64, until: u64) {
        // (Others have no hunger bar. And without the server's pack nobody sees pictures.)
        if matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && server::show_picture(p.id, ID, &picture(0)).is_ok() {
            self.0.insert(p.id, Line { from: now, until, filled: 0, at: now });
        }
    }

    pub fn tick(&mut self, now: u64) {
        self.0.retain(|id, line| match line.next(now) {
            Next::Wait => true,
            Next::Show(filled) => {
                (line.filled, line.at) = (filled, now);
                server::show_picture(*id, ID, &picture(filled)).is_ok()
            }
            Next::Gone => {
                server::hide_picture(*id, ID);
                false
            }
        });
    }

    pub fn end(&mut self, id: i32) {
        if self.0.remove(&id).is_some() {
            server::hide_picture(id, ID);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that is shown of a rest: when, and how much is filled.
    fn shown(rest: u64) -> Vec<(u64, usize)> {
        let mut line = Line { from: 100, until: 100 + rest, filled: 0, at: 100 };
        let mut all = Vec::new();
        for now in 101.. {
            match line.next(now) {
                Next::Wait => {}
                Next::Show(filled) => {
                    (line.filled, line.at) = (filled, now);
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
        assert_eq!(all.len(), 9);
        assert!(all.windows(2).all(|w| w[0].1 < w[1].1));
        assert_eq!(all.last(), Some(&(34, WIDTH)));
    }

    #[test]
    fn a_long_rest_sends_no_picture_twice() {
        assert_eq!(shown(1210).len(), WIDTH);
    }

    #[test]
    fn it_lies_within_the_hunger_bar() {
        for filled in [0, 40, WIDTH] {
            let p = picture(filled);
            assert_eq!((p.pixels.len(), p.x, p.y + p.height), (WIDTH * HEIGHT, 0, 9));
            assert_eq!(p.pixels.iter().filter(|c| **c != TRACK).count(), filled * HEIGHT);
        }
    }
}
