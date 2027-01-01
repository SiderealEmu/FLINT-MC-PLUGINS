//! How fast the game goes: its ticks, counted against the clock on the wall.
//!
//! The count is `game_time`, which goes on by one with each tick of the world. (Not `current_tick`: that one is worked out
//! from the clock, 50 ms each, and would say 20 a second however slow the game is.)

use std::collections::VecDeque;

/// So many seconds are remembered.
const KEPT: usize = 300;

/// What was counted up to the end of a second.
#[derive(Clone, Copy, Debug)]
struct Mark {
    /// Seconds by the clock, and ticks of the game.
    at: f64,
    ticks: u64,
    /// The longest time from one tick to the next since the mark before, in seconds.
    gap: f64,
}

#[derive(Default)]
pub struct Pace {
    marks: VecDeque<Mark>,
    /// The last tick, and the longest gap since the last mark.
    last: Option<(f64, u64)>,
    gap: f64,
    /// Since when we are called and the world stands still all the same.
    still: Option<f64>,
}

/// So many seconds of that, and the world is stopped on purpose. (A server that is only slow doesn't call us either.)
const STOPPED: f64 = 1.0;

impl Pace {
    /// A tick: what the clock says, in seconds, and what the game has counted.
    pub fn tick(&mut self, at: f64, ticks: u64) {
        if let Some((was, before)) = self.last {
            if ticks == before {
                self.still.get_or_insert(was);
                return;
            }
            // (Stopped is not slow: that time doesn't count.)
            if self.still.take().is_some_and(|since| at - since >= STOPPED) {
                self.forget();
                return self.tick(at, ticks);
            }
            // (The game may have done two between two calls, when it catches up.)
            self.gap = self.gap.max((at - was) / ticks.saturating_sub(before).max(1) as f64);
        }
        self.last = Some((at, ticks));
        if self.marks.back().is_none_or(|m| at - m.at >= 1.0) {
            self.marks.push_back(Mark { at, ticks, gap: std::mem::take(&mut self.gap) });
            if self.marks.len() > KEPT + 1 {
                self.marks.pop_front();
            }
        }
    }

    /// Nobody was here and the game slept: what was before says nothing any more.
    pub fn forget(&mut self) {
        *self = Pace::default();
    }

    /// Somebody froze the game.
    pub fn stopped(&self, at: f64) -> bool {
        self.still.is_some_and(|since| at - since >= STOPPED)
    }

    /// The marks of the last so many seconds, the one they begin at among them.
    fn since(&self, seconds: usize) -> impl Iterator<Item = &Mark> {
        let end = self.marks.back().map_or(0.0, |m| m.at);
        let begin = self.marks.iter().rposition(|m| end - m.at >= seconds as f64 - 0.5).unwrap_or(0);
        self.marks.range(begin..)
    }

    /// Ticks a second over the last so many seconds, or over all there are if they are fewer. None: too early to say.
    pub fn rate(&self, seconds: usize) -> Option<f64> {
        let (first, last) = (self.since(seconds).next()?, self.marks.back()?);
        (last.at > first.at).then(|| last.ticks.saturating_sub(first.ticks) as f64 / (last.at - first.at))
    }

    /// The longest time from one tick to the next in that while, in milliseconds.
    pub fn longest(&self, seconds: usize) -> Option<f64> {
        self.since(seconds).skip(1).map(|m| m.gap * 1000.0).reduce(f64::max)
    }

    /// How many seconds it looks back.
    pub fn seconds(&self) -> usize {
        self.marks.back().zip(self.marks.front()).map_or(0, |(b, a)| (b.at - a.at).round() as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game whose ticks are so many milliseconds apart.
    fn game(p: &mut Pace, from: &mut (f64, u64), ticks: usize, ms: f64) {
        for _ in 0..ticks {
            *from = (from.0 + ms / 1000.0, from.1 + 1);
            p.tick(from.0, from.1);
        }
    }

    #[test]
    fn what_is_slow_is_said_to_be_slow() {
        let (mut p, mut at) = (Pace::default(), (100.0, 7000));
        assert_eq!((p.rate(5), p.longest(5), p.seconds()), (None, None, 0));
        game(&mut p, &mut at, 1200, 50.0);
        assert!((p.rate(5).unwrap() - 20.0).abs() < 0.01 && (p.rate(300).unwrap() - 20.0).abs() < 0.01);
        assert!((p.longest(60).unwrap() - 50.0).abs() < 0.01);
        // Ten seconds at half the speed: the short look sees only them, the long one both.
        game(&mut p, &mut at, 100, 100.0);
        assert!((p.rate(5).unwrap() - 10.0).abs() < 0.01, "{:?}", p.rate(5));
        assert!((p.rate(60).unwrap() - 18.33).abs() < 0.2, "{:?}", p.rate(60));
        assert!((p.longest(5).unwrap() - 100.0).abs() < 0.01);
    }

    #[test]
    fn a_single_stall_is_not_lost() {
        let (mut p, mut at) = (Pace::default(), (0.0, 0));
        game(&mut p, &mut at, 200, 50.0);
        game(&mut p, &mut at, 1, 400.0);
        // The game makes up for it: the rate recovers, the gap stays in sight.
        game(&mut p, &mut at, 7, 2.0);
        game(&mut p, &mut at, 60, 50.0);
        assert!((p.longest(60).unwrap() - 400.0).abs() < 0.01);
        assert!(p.longest(2).unwrap() < 51.0);
        assert!(p.rate(60).unwrap() > 19.5);
        // Two ticks between two calls are two.
        p.tick(at.0 + 0.1, at.1 + 2);
        assert!((p.gap - 0.05).abs() < 1e-6);
    }

    #[test]
    fn frozen_is_not_slow() {
        let (mut p, mut at) = (Pace::default(), (0.0, 0));
        game(&mut p, &mut at, 200, 50.0);
        for _ in 0..100 {
            at.0 += 0.05;
            p.tick(at.0, at.1);
        }
        assert!(p.stopped(at.0));
        game(&mut p, &mut at, 100, 50.0);
        assert!(!p.stopped(at.0) && p.longest(300).unwrap() < 51.0);
        assert!((p.rate(300).unwrap() - 20.0).abs() < 0.01);
    }

    #[test]
    fn it_remembers_five_minutes() {
        let (mut p, mut at) = (Pace::default(), (0.0, 0));
        game(&mut p, &mut at, 10_000, 50.0);
        assert!(p.marks.len() <= KEPT + 1 && p.seconds() >= KEPT);
        p.forget();
        assert_eq!(p.rate(5), None);
    }
}
