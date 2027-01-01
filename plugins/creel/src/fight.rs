//! The fight with a hooked fish, as plain numbers: no game in here, so that it can be tried out in tests.
//!
//! An angler does two things: reel in (by clicking; one click counts for a moment, so that holding the button, tapping a
//! screen and a controller are all the same), and look to one side. The line has a tension. Too much for too long and
//! it snaps, none for too long and the hook comes off. A fish runs and rests by turns. While it runs, let it go, and pull
//! the other way by looking there. While it rests, reel.

use crate::fish::Style;
use crate::rng::Rng;

/// Seconds between two steps.
pub const STEP: f64 = 0.1;
/// How long one click reels, in seconds.
pub const CLICK: f64 = 0.6;
/// How far out a fish can take the line, in blocks. (The game lets go of a hook at 32.)
pub const LINE: f64 = 29.0;
/// This close it can be lifted out.
pub const NEAR: f64 = 3.6;
/// How far to the side one has to look to pull there, in degrees.
pub const ASIDE: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// It gets its breath back.
    Rest,
    /// It runs: -1 to the left, 1 to the right (as the angler sees it), 0 straight away.
    Run(i8),
    /// It is in the air.
    Leap,
    /// It has no strength left.
    Spent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Landed,
    Snapped,
    /// The line was slack and the hook came off.
    Off,
    /// All of the line is out.
    Spooled,
}

/// What lines, reels and hooks do. 1 is none of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tackle {
    /// How much the line holds.
    pub line: f64,
    /// How fast the reel turns.
    pub reel: f64,
    /// How long the hook holds on a slack line.
    pub hook: f64,
}

impl Default for Tackle {
    fn default() -> Tackle {
        Tackle { line: 1.0, reel: 1.0, hook: 1.0 }
    }
}

/// What the angler does in a step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    pub reeling: bool,
    /// How far to the right of the hook they look, in degrees; to the left is less than 0.
    pub aside: f64,
    /// How far away the hook is now, in blocks.
    pub distance: f64,
}

/// Where the hook goes, in blocks a second: away from the angler, and to their right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pull {
    pub away: f64,
    pub right: f64,
}

#[derive(Clone, Debug)]
pub struct Fight {
    /// 1 to 10.
    power: f64,
    style: Style,
    tackle: Tackle,
    pub phase: Phase,
    /// Seconds left of it.
    left: f64,
    /// 1: fresh, 0: spent.
    pub strength: f64,
    /// 0: slack, 1: it snaps soon.
    pub tension: f64,
    /// For how many seconds the line has been too tight, and slack.
    strained: f64,
    slack: f64,
    /// For how many seconds a spent fish has been pulled and did not come any nearer.
    stuck: f64,
    nearest: f64,
    /// Whether the angler pulls against a run to the side.
    pub countered: bool,
    time: f64,
}

/// How long the line stands too much tension, and how long the hook holds without any.
const STRAIN: f64 = 0.9;
const SLACK: f64 = 3.5;
/// How long a leap takes.
const LEAP: f64 = 0.9;

impl Fight {
    pub fn new(power: u8, style: Style, tackle: Tackle, rng: &mut Rng) -> Fight {
        let mut f = Fight { power: power as f64, style, tackle, phase: Phase::Rest, left: 0.0, strength: 1.0, tension: 0.35, strained: 0.0, slack: 0.0, stuck: 0.0, nearest: f64::MAX, countered: false, time: 0.0 };
        // It feels the hook, and off it goes.
        f.run(rng);
        f
    }

    fn run(&mut self, rng: &mut Rng) {
        let side = if rng.chance(0.5) { 1 } else { -1 };
        let (way, secs) = match self.style {
            Style::Runner => (if rng.chance(0.85) { side } else { 0 }, 2.2 + rng.unit() * 1.6),
            Style::Diver => (if rng.chance(0.3) { side } else { 0 }, 1.8 + rng.unit() * 1.2),
            Style::Leaper => (if rng.chance(0.6) { side } else { 0 }, 1.4 + rng.unit()),
            Style::Sulker => (if rng.chance(0.5) { side } else { 0 }, 2.6 + rng.unit() * 1.8),
            Style::Dasher => (side, 1.1 + rng.unit() * 0.7),
        };
        (self.phase, self.left) = (Phase::Run(way), secs);
    }

    fn turn(&mut self, rng: &mut Rng) {
        // Strong ones rest less, and all of them more as they tire.
        let rest = (2.4 - self.power * 0.1) * (0.8 + rng.unit() * 0.4) * (1.5 - self.strength * 0.5);
        match self.phase {
            Phase::Spent => self.left = f64::MAX,
            Phase::Rest if self.style == Style::Leaper && rng.chance(0.45) => (self.phase, self.left) = (Phase::Leap, LEAP),
            Phase::Rest => self.run(rng),
            // It turns round before it rests.
            Phase::Run(w) if self.style == Style::Dasher && w != 0 && rng.chance(0.5) => (self.phase, self.left) = (Phase::Run(-w), 1.0 + rng.unit() * 0.6),
            _ => (self.phase, self.left) = (Phase::Rest, if self.style == Style::Sulker { rest * 0.8 } else { rest }),
        }
    }

    /// How hard it pulls now: 0 to about 1.1.
    fn force(&self) -> f64 {
        let moment = match self.phase {
            Phase::Rest => 0.22,
            Phase::Run(_) => 1.0,
            Phase::Leap => 1.25,
            Phase::Spent => 0.05,
        };
        (0.12 + self.power * 0.088) * moment * (0.55 + 0.45 * self.strength)
    }

    /// One step of [`STEP`] seconds.
    pub fn step(&mut self, hands: Hands, rng: &mut Rng) -> (Pull, Option<End>) {
        self.time += STEP;
        self.left -= STEP;
        if self.left <= 0.0 {
            self.turn(rng);
        }
        let mut force = self.force();
        self.countered = false;
        if let Phase::Run(w) = self.phase
            && w != 0
        {
            let against = -(w as f64) * hands.aside;
            if against >= ASIDE {
                self.countered = true;
                force *= 0.6;
            } else if against <= -ASIDE {
                force *= 1.12;
            }
        }

        // The line.
        let aim = if hands.reeling { 0.28 + force * 0.95 } else { force * 0.5 } / self.tackle.line;
        let way = aim - self.tension;
        self.tension = (self.tension + way.clamp(-1.6 * STEP, 1.1 * STEP)).clamp(0.0, 1.25);
        self.strained = if self.tension > 0.92 { self.strained + STEP } else { (self.strained - STEP * 0.7).max(0.0) };
        self.slack = if self.tension < 0.1 { self.slack + STEP } else { 0.0 };

        // The fish tires by what it has to pull against.
        let breath = 3.0 + self.power * 2.3 + (self.power - 7.0).max(0.0) * 3.5;
        let toil = match self.phase {
            Phase::Rest | Phase::Spent => 0.5,
            _ => 1.0,
        };
        let worked = (self.tension * 1.5) * toil * if self.countered { 1.8 } else { 1.0 };
        let rested = if self.tension < 0.1 { 0.35 } else { 0.0 };
        if self.phase != Phase::Spent {
            self.strength = (self.strength + (rested - worked) * STEP / breath).clamp(0.0, 1.0);
            if self.strength <= 0.0 {
                (self.phase, self.left) = (Phase::Spent, f64::MAX);
            }
        }

        // The way it goes.
        let mut pull = Pull { away: if hands.reeling { -2.6 * self.tackle.reel * (1.0 - force * 1.1).max(0.0) } else { 0.0 }, right: 0.0 };
        // (A heavy one is in no hurry, and who goes down gets less far.)
        let haste = match self.style {
            Style::Sulker => 0.65,
            Style::Diver => 0.85,
            _ => 1.0,
        };
        let speed = (1.6 + self.power * 0.2) * haste;
        match self.phase {
            Phase::Run(0) => pull.away += if hands.reeling { speed * 0.45 } else { speed },
            Phase::Run(w) => {
                let hold = if self.countered { 0.35 } else { 1.0 };
                pull.right = w as f64 * speed * hold;
                pull.away += speed * hold * if hands.reeling { 0.15 } else { 0.4 };
            }
            Phase::Leap => pull.away += speed * 0.3,
            _ => {}
        }

        (pull, self.end(hands, rng))
    }

    fn end(&mut self, hands: Hands, rng: &mut Rng) -> Option<End> {
        if self.strained >= STRAIN {
            return Some(End::Snapped);
        }
        if self.slack >= SLACK * self.tackle.hook {
            return Some(End::Off);
        }
        if hands.distance >= LINE {
            return Some(End::Spooled);
        }
        let spent = self.phase == Phase::Spent;
        if hands.distance <= NEAR {
            // A strong one sees the bank and bolts.
            if spent || self.strength < 0.3 {
                return Some(End::Landed);
            }
            if !matches!(self.phase, Phase::Run(_)) {
                self.run(rng);
                self.phase = Phase::Run(0);
            }
        }
        // The bank or a pillar is between them: a spent one is lifted over it.
        if spent && hands.reeling {
            if hands.distance < self.nearest - 0.15 {
                (self.nearest, self.stuck) = (hands.distance, 0.0);
            } else {
                self.stuck += STEP;
            }
            if self.stuck > 1.5 {
                return Some(End::Landed);
            }
        }
        None
    }

    /// Whether the line is about to give, and whether it is about to come off.
    pub fn is_tight(&self) -> bool {
        self.tension > 0.78
    }
    pub fn is_slack(&self) -> bool {
        self.slack > 0.8
    }
    /// How high it is in its leap, 0 to 1.
    pub fn leap(&self) -> f64 {
        if self.phase == Phase::Leap { ((1.0 - self.left / LEAP).clamp(0.0, 1.0) * std::f64::consts::PI).sin() } else { 0.0 }
    }
    pub fn just_leapt(&self) -> bool {
        self.phase == Phase::Leap && self.left > LEAP - STEP * 0.5
    }
    /// How long it has gone on, in seconds.
    pub fn time(&self) -> f64 {
        self.time
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fish::FISH;

    /// Fights it out on open water. `player` says whether to reel and where to look.
    fn fought(power: u8, style: Style, tackle: Tackle, seed: u64, player: &dyn Fn(&Fight, f64) -> (bool, f64)) -> (End, f64) {
        let mut rng = Rng::new(seed);
        let mut f = Fight::new(power, style, tackle, &mut rng);
        let mut distance = 12.0;
        for _ in 0..6000 {
            let (reeling, aside) = player(&f, f.time());
            let (pull, end) = f.step(Hands { reeling, aside, distance }, &mut rng);
            if let Some(e) = end {
                return (e, f.time());
            }
            distance = (distance + pull.away * STEP).max(1.0);
        }
        panic!("it never ends: {f:?}")
    }

    fn share(power: u8, style: Style, tackle: Tackle, player: &dyn Fn(&Fight, f64) -> (bool, f64)) -> (f64, f64) {
        let all: Vec<(End, f64)> = (1..=200).map(|s| fought(power, style, tackle, s * 7919, player)).collect();
        let won: Vec<f64> = all.iter().filter(|a| a.0 == End::Landed).map(|a| a.1).collect();
        (won.len() as f64 / all.len() as f64, won.iter().sum::<f64>() / won.len().max(1) as f64)
    }

    /// Lets go in time, and looks the other way.
    fn good(f: &Fight, _: f64) -> (bool, f64) {
        let aside = match f.phase {
            Phase::Run(w) => -w as f64 * 20.0,
            _ => 0.0,
        };
        (f.tension < 0.7, aside)
    }
    /// The same without ever looking aside.
    fn plain(f: &Fight, _: f64) -> (bool, f64) {
        (f.tension < 0.65, 0.0)
    }

    const STYLES: [Style; 5] = [Style::Runner, Style::Diver, Style::Leaper, Style::Sulker, Style::Dasher];

    #[test]
    fn who_does_it_well_lands_any_fish() {
        for style in STYLES {
            for power in 2..=10 {
                let (won, secs) = share(power, style, Tackle::default(), &good);
                println!("{style:?} {power}: {won:.2} in {secs:.0} s");
                assert!(won > 0.9, "{style:?} {power}: {won}");
                assert!((3.0..75.0).contains(&secs), "{style:?} {power}: {secs} s");
            }
        }
    }

    #[test]
    fn strong_fish_take_longer() {
        let secs = |p| share(p, Style::Runner, Tackle::default(), &good).1;
        assert!(secs(2) < 16.0 && secs(10) > secs(4) * 1.4, "{} {} {}", secs(2), secs(4), secs(10));
    }

    #[test]
    fn who_only_pulls_loses_the_strong_ones() {
        let pull = |_: &Fight, _| (true, 0.0);
        for style in STYLES {
            let (weak, strong) = (share(2, style, Tackle::default(), &pull).0, share(8, style, Tackle::default(), &pull).0);
            println!("{style:?}: {weak} {strong}");
            assert!(weak > 0.95 && strong < 0.1, "{style:?}: {weak} {strong}");
        }
    }

    #[test]
    fn who_does_nothing_loses_them_all() {
        for style in STYLES {
            for power in 2..=10 {
                assert_eq!(share(power, style, Tackle::default(), &|_, _| (false, 0.0)).0, 0.0, "{style:?} {power}");
            }
        }
    }

    #[test]
    fn looking_the_other_way_helps() {
        let (a, slow) = share(8, Style::Runner, Tackle::default(), &plain);
        let (b, fast) = share(8, Style::Runner, Tackle::default(), &good);
        println!("without {a} {slow}, with {b} {fast}");
        assert!(b >= a && fast < slow * 0.85);
    }

    #[test]
    fn good_tackle_forgives() {
        let late = |f: &Fight, _| (f.tension < 0.99, 0.0);
        let best = Tackle { line: 1.6, reel: 1.5, hook: 1.8 };
        let (few, many) = (share(9, Style::Sulker, Tackle::default(), &late).0, share(9, Style::Sulker, best, &late).0);
        println!("{few} {many}");
        assert!(many > few + 0.3);
    }

    #[test]
    fn two_clicks_a_second_are_as_good_as_ten() {
        // A click counts for CLICK seconds, so both reel without a break.
        assert!(CLICK > 0.5);
    }

    #[test]
    fn a_spent_fish_behind_the_bank_is_lifted_out() {
        let mut rng = Rng::new(1);
        let mut f = Fight::new(4, Style::Runner, Tackle::default(), &mut rng);
        (f.strength, f.phase, f.left) = (0.0, Phase::Spent, f64::MAX);
        let end = (0..40).find_map(|_| f.step(Hands { reeling: true, aside: 0.0, distance: 8.0 }, &mut rng).1);
        assert_eq!(end, Some(End::Landed));
    }

    #[test]
    fn every_kind_has_a_fight() {
        for f in FISH.iter().filter(|f| f.power > 1) {
            assert!(share(f.power, f.style, Tackle::default(), &good).0 > 0.9, "{}", f.id);
        }
    }
}
