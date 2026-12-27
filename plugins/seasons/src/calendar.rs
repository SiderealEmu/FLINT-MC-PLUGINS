//! The year: four seasons of the same length, counted in days of the game.

/// Ticks of a day.
pub const DAY: u64 = 24_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    /// As other plugins and commands know it.
    pub fn id(self) -> &'static str {
        ["spring", "summer", "autumn", "winter"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["Spring", "Summer", "Autumn", "Winter"][self as usize]
    }

    /// The colour of its name.
    pub fn color(self) -> &'static str {
        ["§a", "§e", "§6", "§b"][self as usize]
    }

    /// What people read when it begins.
    pub fn greeting(self) -> &'static str {
        [
            "The snow melts and the grass comes back",
            "Long, green days",
            "The leaves turn",
            "The first snow settles",
        ][self as usize]
    }

    pub fn named(word: &str) -> Option<Season> {
        let word = word.to_lowercase();
        if word == "fall" {
            return Some(Season::Autumn);
        }
        Season::ALL.into_iter().find(|s| s.id() == word)
    }
}

/// How the grass and the leaves are, through the year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Phase {
    Thaw,
    Spring,
    /// As the biome is without this plugin.
    Summer,
    LateSummer,
    Turning,
    Autumn,
    LateAutumn,
    Winter,
}

impl Phase {
    /// Those with a look of their own.
    pub const LOOKS: [Phase; 7] = [Phase::Thaw, Phase::Spring, Phase::LateSummer, Phase::Turning, Phase::Autumn, Phase::LateAutumn, Phase::Winter];

    pub fn id(self) -> &'static str {
        ["thaw", "spring", "summer", "late_summer", "turning", "autumn", "late_autumn", "winter"][self as usize]
    }
}

/// A moment of the year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The first year is 1.
    pub year: u64,
    pub season: Season,
    /// How much of the season is over, 0 to 1.
    pub progress: f64,
    /// The day of the season, from 1.
    pub day: u32,
    pub days: u32,
}

impl Moment {
    /// `ticks` after the first morning of the first spring, with seasons of so many days.
    pub fn at(ticks: u64, days: u32) -> Moment {
        let long = days as u64 * DAY;
        let gone = ticks / long;
        let left = ticks % long;
        Moment {
            year: gone / 4 + 1,
            season: Season::ALL[(gone % 4) as usize],
            progress: left as f64 / long as f64,
            day: (left / DAY) as u32 + 1,
            days,
        }
    }

    /// When a season of a year begins, or has gone on for some of its length.
    pub fn ticks(year: u64, season: Season, progress: f64, days: u32) -> u64 {
        let long = days as u64 * DAY;
        ((year - 1) * 4 + season as u64) * long + ((long as f64 * progress.clamp(0.0, 1.0)) as u64).min(long - 1)
    }

    pub fn phase(&self) -> Phase {
        let p = self.progress;
        match self.season {
            Season::Spring if p < 0.25 => Phase::Thaw,
            Season::Spring => Phase::Spring,
            Season::Summer if p < 0.7 => Phase::Summer,
            Season::Summer => Phase::LateSummer,
            Season::Autumn if p < 0.25 => Phase::Turning,
            Season::Autumn if p < 0.75 => Phase::Autumn,
            Season::Autumn => Phase::LateAutumn,
            Season::Winter => Phase::Winter,
        }
    }

    /// How many of a hundred places under the open sky have snow. It comes and goes in steps.
    pub fn snow(&self) -> u8 {
        match (self.season, self.progress) {
            (Season::Winter, p) if p < 0.07 => 30,
            (Season::Winter, p) if p < 0.14 => 65,
            (Season::Winter, _) => 100,
            (Season::Spring, p) if p < 0.08 => 60,
            (Season::Spring, p) if p < 0.16 => 25,
            _ => 0,
        }
    }
}

/// The first morning of a new world: that of the first day in spring without snow.
pub fn beginning(days: u32) -> u64 {
    (0..days as u64).map(|d| d * DAY).find(|t| Moment::at(*t, days).snow() == 0).unwrap_or(0)
}

/// How long it is from one time of day to a later one. It only ever goes forward: a night slept
/// through counts, and so does a time an operator sets.
pub fn since(was: u32, now: u32) -> u64 {
    (now as u64 + DAY - was as u64 % DAY) % DAY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_year_goes_round() {
        let at = |day: u64| Moment::at(day * DAY, 8);
        assert_eq!((at(0).season, at(0).day, at(0).year), (Season::Spring, 1, 1));
        assert_eq!((at(7).season, at(7).day), (Season::Spring, 8));
        assert_eq!((at(8).season, at(16).season, at(24).season), (Season::Summer, Season::Autumn, Season::Winter));
        assert_eq!((at(32).season, at(32).year), (Season::Spring, 2));
        for s in Season::ALL {
            let m = Moment::at(Moment::ticks(3, s, 0.5, 8), 8);
            assert_eq!((m.year, m.season, m.day), (3, s, 5));
            assert_eq!(Moment::at(Moment::ticks(3, s, 1.0, 8), 8).season, s);
        }
    }

    #[test]
    fn snow_comes_and_goes_once() {
        let snow: Vec<u8> = (0..400).map(|i| Moment::at(i * DAY * 32 / 400, 8).snow()).collect();
        let winter = snow.iter().position(|s| *s == 30).unwrap();
        assert!(snow[winter..].is_sorted(), "it only grows in winter");
        assert!(snow[..winter].iter().rev().is_sorted(), "it only melts after");
        assert!(snow[50..winter].iter().all(|s| *s == 0));
        // The cold is there as long as snow is added.
        assert!((0..400).map(|i| Moment::at(i * DAY * 32 / 400, 8)).all(|m| m.phase() != Phase::Winter || m.snow() > 0));
    }

    #[test]
    fn a_world_does_not_begin_in_snow() {
        for days in [2, 3, 8, 30, 365] {
            let m = Moment::at(beginning(days), days);
            assert!(m.snow() == 0 && m.season == Season::Spring && m.progress <= 0.5, "{m:?}");
        }
        assert_eq!(beginning(1), 0);
    }

    #[test]
    fn time_goes_forward() {
        assert_eq!((since(100, 300), since(23_900, 100), since(13_000, 0), since(5, 5)), (200, 200, 11_000, 0));
        assert_eq!((Season::named("Fall"), Season::named("winter"), Season::named("x")), (Some(Season::Autumn), Some(Season::Winter), None));
    }
}
