//! Who has a boss's bar on the screen. Bedrock has room for one bar, and a plugin is not told of the
//! bars of others. So every plugin that shows one says so, and whoever wants the same place for
//! something less important (the line of `whatsit`) leaves it to the boss.
//!
//! It does not know the server, so that plugins built for any Flint interface can share it.
//!
//! ```text
//! // Wherever bars came or went:
//! if let Some(said) = self.told.news(now, self.bars.iter().map(|b| (b.0, Some(b.1)))) {
//!     server::publish(bars::TOPIC, &said);
//! }
//! ```
//!
//! What is said is always all bars of a kind, and it is said again while there are any: who starts
//! later hears of them too, and bars that nobody speaks of any more are forgotten.

use std::collections::{BTreeSet, HashMap};

/// The first line is a name for this kind of bar, for plugins with more than one. Then a line
/// `<player's entity id> <boss's entity id, or ->` for every bar.
pub const TOPIC: &str = "bars:up";
/// After so many ticks it is said again.
const AGAIN: u64 = 100;
/// What was not said again for so many ticks is over.
const HOLDS: u64 = 300;

type Shown = BTreeSet<(i32, Option<i32>)>;

/// For the plugin that shows the bars.
pub struct Told {
    kind: &'static str,
    last: Shown,
    at: u64,
}

impl Default for Told {
    fn default() -> Told {
        Told::new("boss")
    }
}

impl Told {
    /// For a plugin with more than one kind of bar; else `default` will do.
    pub fn new(kind: &'static str) -> Told {
        Told { kind, last: Shown::new(), at: 0 }
    }

    /// What there is to say, if anything, now that these players see bars of these mobs.
    pub fn news(&mut self, now: u64, shown: impl IntoIterator<Item = (i32, Option<i32>)>) -> Option<String> {
        let shown: Shown = shown.into_iter().collect();
        if shown == self.last && (shown.is_empty() || now < self.at + AGAIN) {
            return None;
        }
        let mut said = self.kind.to_string();
        for (player, mob) in &shown {
            said += &match mob {
                Some(m) => format!("\n{player} {m}"),
                None => format!("\n{player} -"),
            };
        }
        (self.last, self.at) = (shown, now);
        Some(said)
    }
}

/// For the plugin that gives way.
#[derive(Default)]
pub struct Up {
    /// By plugin and kind: when it was said, and what.
    of: HashMap<(String, String), (u64, Shown)>,
}

impl Up {
    pub fn hear(&mut self, now: u64, from: &str, said: &str) {
        let mut lines = said.lines();
        let kind = lines.next().unwrap_or("").to_string();
        let shown: Shown = lines
            .filter_map(|l| {
                let (player, mob) = l.split_once(' ')?;
                Some((player.parse().ok()?, mob.parse().ok()))
            })
            .collect();
        if shown.is_empty() {
            self.of.remove(&(from.to_string(), kind));
        } else {
            self.of.insert((from.to_string(), kind), (now, shown));
        }
    }

    /// A plugin stopped, and its bars are gone.
    pub fn stopped(&mut self, plugin: &str) {
        self.of.retain(|k, _| k.0 != plugin);
    }

    pub fn forget_old(&mut self, now: u64) {
        self.of.retain(|_, s| now < s.0 + HOLDS);
    }

    /// Whether a player has any of them.
    pub fn any(&self, player: i32) -> bool {
        self.of.values().any(|s| s.1.iter().any(|b| b.0 == player))
    }

    /// Whether a player has the bar of this mob.
    pub fn of_mob(&self, player: i32, mob: i32) -> bool {
        self.of.values().any(|s| s.1.contains(&(player, Some(mob))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changes_is_said_once_and_again_while_it_lasts() {
        let mut t = Told::new("boss");
        assert_eq!(t.news(0, []), None);
        assert_eq!(t.news(10, [(2, None), (1, Some(7))]).as_deref(), Some("boss\n1 7\n2 -"));
        assert_eq!(t.news(20, [(1, Some(7)), (2, None)]), None);
        assert!(t.news(110, [(1, Some(7)), (2, None)]).is_some());
        assert_eq!(t.news(120, []).as_deref(), Some("boss"));
        assert_eq!(t.news(900, []), None);
    }

    #[test]
    fn who_gives_way_knows_whose_bars_are_up() {
        let mut up = Up::default();
        up.hear(0, "saga", "finale\n1 7\nnonsense\nx 3");
        up.hear(0, "saga", "stand\n2 -");
        up.hear(0, "fathoms", "boss\n1 8\n-5 9");
        assert!(up.any(1) && up.any(2) && up.any(-5) && !up.any(3));
        assert!(up.of_mob(1, 7) && up.of_mob(1, 8) && !up.of_mob(2, 7));
        up.hear(5, "saga", "finale");
        assert!(!up.of_mob(1, 7) && up.any(1) && up.any(2));
        up.stopped("fathoms");
        assert!(!up.any(1) && up.any(2));
        up.forget_old(HOLDS);
        assert!(!up.any(2));
    }
}
